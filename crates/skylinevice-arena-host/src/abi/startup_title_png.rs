//! Opt-in readback of the real regular title primary (swapchain image, or the
//! offscreen title-extent primary in windowed mode), no layer required.
//! SKYLINEVICE_CAPTURE_TITLE_PNG_COUNT defaults to one. For later frames touch
//! the numbered sibling triggers in order (frame.2.trigger writes frame.2.png).
use crate::frame_primary::{PrimarySubmission, RecordedPrimary};
use crate::startup_frame_commands::{FrameCommands, RecordingFrame};
use crate::startup_frame_output::{AcquiredOutput, PresentResult};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

pub(super) struct Request {
    shots: Vec<Shot>,
    next: AtomicUsize,
}

struct Shot {
    path: PathBuf,
    trigger: PathBuf,
    rejected: AtomicBool,
}

static REQUEST: OnceLock<Option<Request>> = OnceLock::new();

fn capture_count(value: Option<&std::ffi::OsStr>) -> Result<usize> {
    let Some(value) = value else { return Ok(1) };
    value.to_str()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| (1..=16).contains(n))
        .context("SKYLINEVICE_CAPTURE_TITLE_PNG_COUNT must be an integer from 1 to 16")
}

fn numbered(path: &Path, number: usize) -> PathBuf {
    if number == 1 {
        return path.to_owned();
    }
    let mut name = path.file_stem().expect("validated file name").to_owned();
    name.push(format!(".{number}"));
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    path.with_file_name(name)
}

impl Request {
    fn new(path: &Path, trigger: &Path, count: usize) -> Result<Self> {
        let mut shots = Vec::with_capacity(count);
        let mut names = std::collections::HashSet::new();
        for number in 1..=count {
            let path = numbered(path, number);
            let trigger = numbered(trigger, number);
            for name in [&path, &trigger] {
                ensure!(
                    names.insert(name.to_string_lossy().to_lowercase()),
                    "overlapping PNG output and trigger paths at {}", name.display()
                );
                ensure!(!name.try_exists()?, "PNG output or trigger already exists: {}", name.display());
            }
            shots.push(Shot { path, trigger, rejected: AtomicBool::new(false) });
        }
        Ok(Self { shots, next: AtomicUsize::new(0) })
    }

    fn claim(&self, index: usize) -> Option<&Shot> {
        let shot = self.shots.get(index)?;
        self.next.compare_exchange(index, index + 1, Ordering::AcqRel, Ordering::Acquire).ok()?;
        Some(shot)
    }
}

fn parse_request() -> Result<Option<Request>> {
    let Some(path) = std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_PNG") else {
        return Ok(None);
    };
    let path = PathBuf::from(path);
    ensure!(
        path.is_absolute()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png")),
        "expected a fresh absolute .png path"
    );
    let trigger = PathBuf::from(
        std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE")
            .context("set SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE for the title PNG")?,
    );
    ensure!(
        trigger.is_absolute() && trigger.file_name().is_some(),
        "expected an absolute PNG trigger file path"
    );
    let count = capture_count(std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_PNG_COUNT").as_deref())?;
    Ok(Some(Request::new(&path, &trigger, count)?))
}

pub(super) fn request() -> Option<&'static Request> {
    REQUEST
        .get_or_init(|| match parse_request() {
            Ok(request) => request,
            Err(error) => {
                eprintln!("SkylineVice title PNG disabled: {error:#}");
                None
            }
        })
        .as_ref()
}

pub(super) struct Capture {
    request: &'static Request,
    memory: vk::PhysicalDeviceMemoryProperties,
    extent: vk::Extent2D,
    format: vk::Format,
    bgra: bool,
}

impl Capture {
    pub(super) fn new(
        request: &'static Request,
        memory: vk::PhysicalDeviceMemoryProperties,
        extent: vk::Extent2D,
        format: vk::Format,
    ) -> Result<Self> {
        let bgra = match format {
            vk::Format::R8G8B8A8_UNORM | vk::Format::R8G8B8A8_SRGB => false,
            vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB => true,
            _ => anyhow::bail!("unsupported title PNG surface format {format:?}"),
        };
        Ok(Self {
            request,
            memory,
            extent,
            format,
            bgra,
        })
    }

    pub(super) fn armed(&self, generation: u64) {
        eprintln!(
            "SkylineVice armed title PNG (waiting for operator), count={} output_generation={generation}",
            self.request.shots.len()
        );
    }

    /// The caller has validated the exact active acquired image and closed all rendering.
    pub(super) unsafe fn record(
        &self,
        device: &Device,
        commands: &mut FrameCommands,
        frame: RecordingFrame,
        primary: &RecordedPrimary,
        finish: (vk::ImageLayout, vk::PipelineStageFlags2, vk::AccessFlags2),
    ) -> Option<Pending> {
        let index = self.request.next.load(Ordering::Acquire);
        let shot = self.request.shots.get(index)?;
        let mut label = String::new();
        File::open(&shot.trigger)
            .ok()?
            .take(257)
            .read_to_string(&mut label)
            .ok()?;
        let Some(label) = trigger_label(&label, &shot.trigger) else {
            if !shot.rejected.swap(true, Ordering::AcqRel) {
                eprintln!(
                    "SkylineVice title PNG trigger {} ignored: label must be at most 256 printable ASCII bytes",
                    shot.trigger.display()
                );
            }
            return None;
        };
        let label = label.as_str();
        // Claim before allocation/recording. Even failure cannot recapture later frames.
        let shot = self.request.claim(index)?;
        let lease = primary.lease;
        match (|| -> Result<Pending> {
            let byte_len = (self.extent.width as usize)
                .checked_mul(self.extent.height as usize)
                .and_then(|pixels| pixels.checked_mul(4))
                .filter(|&bytes| bytes != 0 && bytes <= isize::MAX as usize)
                .context("title PNG byte count overflow")?;
            let buffer = Arc::new(Readback::new(device, &self.memory, byte_len)?);
            commands.retain(frame.key(), buffer.clone())?;
            // Nothing fallible after recording starts; stock present transition is replaced.
            unsafe { buffer.record(device, frame.command_buffer(), primary, self.extent, finish) };
            Ok(Pending {
                shot,
                lease,
                extent: self.extent,
                format: self.format,
                bgra: self.bgra,
                buffer,
                label: label.to_owned(),
            })
        })() {
            Ok(pending) => {
                eprintln!("SkylineVice recorded title PNG: {} {lease:?} label={label:?}", shot.path.display());
                Some(pending)
            }
            Err(error) => {
                eprintln!("SkylineVice title PNG capture failed for {} {lease:?}: {error:#}", shot.path.display());
                None
            }
        }
    }
}

pub(super) struct Pending {
    shot: &'static Shot,
    lease: AcquiredOutput,
    extent: vk::Extent2D,
    format: vk::Format,
    bgra: bool,
    buffer: Arc<Readback>,
    label: String,
}

impl Pending {
    pub(super) fn finish(
        self,
        commands: &mut FrameCommands,
        lease: AcquiredOutput,
        receipt: &PrimarySubmission,
    ) {
        let submitted = receipt.submitted();
        let shot = self.shot;
        let path = shot.path.display();
        let fenced = (|| -> Result<()> {
            ensure!(
                self.lease == lease && submitted.key() == self.lease.frame(),
                "title PNG receipt mismatch"
            );
            ensure!(
                matches!(receipt.present(), Ok(PresentResult::Presented)),
                "title PNG present not accepted: {:?}",
                receipt.present()
            );
            // The per-frame fence covers the buffer write; WSI completion is not needed.
            ensure!(
                commands.wait_complete(submitted, 5_000_000_000)?,
                "title PNG frame fence timed out"
            );
            Ok(())
        })();
        if let Err(error) = fenced {
            eprintln!("SkylineVice title PNG capture failed for {path} {lease:?}: {error:#}");
            return;
        }
        // Reading the mapping, encoding and the file write stay off the frame thread: together
        // they held the title's frame-end clock long enough to trip its 30 s watchdog. The
        // readback buffer is written once by this fenced frame and kept alive by `self.buffer`.
        let lease_text = format!("{lease:?}");
        let submitted_text = format!("{submitted:?}");
        let (generation, image_index) = (lease.generation(), lease.image_index());
        let spawned = std::thread::Builder::new()
            .name("sv-title-png".into())
            .spawn(move || {
                let result = self
                    .buffer
                    .read_rgb(self.bgra)
                    .and_then(|rgb| self.write_png(&rgb));
                match result {
                    Ok(()) => eprintln!(
                        "SkylineVice saved title PNG: {} submission={submitted_text} output_generation={generation} image_index={image_index} extent={}x{} format={:?} label={:?}",
                        self.shot.path.display(),
                        self.extent.width,
                        self.extent.height,
                        self.format,
                        self.label,
                    ),
                    Err(error) => eprintln!(
                        "SkylineVice title PNG capture failed for {} {lease_text}: {error:#}", self.shot.path.display()
                    ),
                }
            });
        if let Err(error) = spawned {
            eprintln!("SkylineVice title PNG capture failed for {path}: writer thread: {error}");
        }
    }

    fn write_png(&self, rgb: &[u8]) -> Result<()> {
        let path = &self.shot.path;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .with_context(|| format!("create title PNG {}", path.display()))?;
        let result = (|| -> Result<()> {
            let mut file = BufWriter::new(file);
            let mut encoder = png::Encoder::new(&mut file, self.extent.width, self.extent.height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(rgb)?;
            writer.finish()?;
            file.flush()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(path);
        }
        result
    }
}

struct Readback {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
    byte_len: usize,
}

impl Readback {
    fn new(
        device: &Device,
        properties: &vk::PhysicalDeviceMemoryProperties,
        byte_len: usize,
    ) -> Result<Self> {
        let mut readback = Self {
            device: device.clone(),
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            coherent: false,
            byte_len,
        };
        unsafe {
            readback.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(byte_len as u64)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            let req = device.get_buffer_memory_requirements(readback.buffer);
            let (index, memory) = properties
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .filter(|(index, memory)| {
                    req.memory_type_bits & (1 << index) != 0
                        && memory
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
                })
                .max_by_key(|(_, memory)| readback_memory_rank(memory.property_flags))
                .context("no host-visible title PNG readback memory")?;
            readback.coherent = memory
                .property_flags
                .contains(vk::MemoryPropertyFlags::HOST_COHERENT);
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(readback.buffer);
            readback.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index as u32)
                    .push_next(&mut dedicated),
                None,
            )?;
            device.bind_buffer_memory(readback.buffer, readback.memory, 0)?;
        }
        Ok(readback)
    }

    unsafe fn record(
        &self,
        device: &Device,
        cmd: vk::CommandBuffer,
        primary: &RecordedPrimary,
        extent: vk::Extent2D,
        // Final layout and first consumer: PRESENT_SRC for the legacy swapchain
        // primary, or the window blit's transfer read for an offscreen primary.
        (final_layout, dst_stage, dst_access): (vk::ImageLayout, vk::PipelineStageFlags2, vk::AccessFlags2),
    ) {
        let image_barrier = vk::ImageMemoryBarrier2::default()
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(primary.image)
            .subresource_range(primary.range);
        let copy = image_barrier
            .old_layout(primary.layout)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(primary.access)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ);
        let region = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            });
        let present = image_barrier
            .old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .new_layout(final_layout)
            .dst_stage_mask(dst_stage)
            .dst_access_mask(dst_access)
            .src_stage_mask(
                vk::PipelineStageFlags2::COPY | vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            )
            .src_access_mask(vk::AccessFlags2::TRANSFER_READ | primary.access);
        let host = vk::BufferMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(self.buffer)
            .size(vk::WHOLE_SIZE);
        unsafe {
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[copy]),
            );
            device.cmd_copy_image_to_buffer(
                cmd,
                primary.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.buffer,
                &[region],
            );
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&[present])
                    .buffer_memory_barriers(&[host]),
            );
        }
    }

    fn read_rgb(&self, bgra: bool) -> Result<Vec<u8>> {
        // Caller proved the submitted frame fence signalled. The dedicated
        // allocation is mapped in full for atom-aligned invalidation.
        // One block copy out of the mapping first: the per-pixel loop below must not
        // read the mapping itself (uncached or device-local pages make that very slow).
        let mut raw = vec![0u8; self.byte_len];
        let mut rgb = Vec::with_capacity(self.byte_len / 4 * 3);
        unsafe {
            let ptr = self.device.map_memory(
                self.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;
            let visible = if self.coherent {
                Ok(())
            } else {
                self.device
                    .invalidate_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(self.memory)
                        .size(vk::WHOLE_SIZE)])
            };
            if visible.is_ok() {
                std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), raw.as_mut_ptr(), self.byte_len);
            }
            self.device.unmap_memory(self.memory);
            visible.context("invalidate title PNG readback")?;
        }
        for pixel in raw.chunks_exact(4) {
            let (r, b) = if bgra {
                (pixel[2], pixel[0])
            } else {
                (pixel[0], pixel[2])
            };
            rgb.extend_from_slice(&[r, pixel[1], b]);
        }
        Ok(rgb)
    }
}

impl Drop for Readback {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

/// Readback memory preference: host-cached system memory first. A device-local host-visible
/// type is mapped video memory, and an uncached type is write-combined; reading either back
/// on the CPU is slow (seconds for a 3840x2160 frame).
fn readback_memory_rank(flags: vk::MemoryPropertyFlags) -> u32 {
    u32::from(flags.contains(vk::MemoryPropertyFlags::HOST_CACHED)) * 4
        + u32::from(!flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)) * 2
        + u32::from(flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT))
}

/// r91b: the label of a present trigger file. An operator `touch` leaves it
/// empty, which is a valid request labelled by the trigger's file stem; text
/// that is too long or not printable ASCII is refused.
fn trigger_label(content: &str, trigger: &std::path::Path) -> Option<String> {
    let label = content.trim();
    let label = if label.is_empty() {
        trigger.file_stem().and_then(|stem| stem.to_str()).unwrap_or("trigger")
    } else {
        label
    };
    (label.len() <= 256 && label.bytes().all(|b| b.is_ascii_graphic() || b == b' ')).then(|| label.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{Request, capture_count, numbered, readback_memory_rank, trigger_label};
    use ash::vk::MemoryPropertyFlags as F;
    use std::ffi::OsStr;
    use std::path::Path;

    #[test]
    fn title_png_count_defaults_to_one_and_is_bounded() {
        assert_eq!(capture_count(None).unwrap(), 1);
        assert_eq!(capture_count(Some(OsStr::new("16"))).unwrap(), 16);
        for value in ["", "0", "17", "-1", "1.5", "many"] {
            assert!(capture_count(Some(OsStr::new(value))).is_err());
        }
    }

    #[test]
    fn title_png_numbering_preserves_the_original_siblings() {
        let path = Path::new("shots/city.frame.png");
        assert_eq!(numbered(path, 1), path);
        assert_eq!(numbered(path, 2), Path::new("shots/city.frame.2.png"));
        assert_eq!(numbered(Path::new("city-frame.trigger"), 2), Path::new("city-frame.2.trigger"));
        assert_eq!(numbered(Path::new("trigger"), 16), Path::new("trigger.16"));
    }

    #[test]
    fn title_png_claim_is_ordered_and_does_not_change_previous_destinations() {
        let dir = std::env::temp_dir().join(format!("sv-png-claim-{}", std::process::id()));
        let path = dir.join("city-frame.png");
        let trigger = dir.join("city-frame.trigger");
        assert!(Request::new(&path, &dir.join("city-frame.2.png"), 2).is_err());
        let request = Request::new(&path, &trigger, 2).unwrap();
        assert!(request.claim(1).is_none());
        let first = request.claim(0).unwrap();
        assert!(request.claim(0).is_none());
        let second = request.claim(1).unwrap();
        assert_eq!(first.path, path);
        assert_eq!(first.trigger, trigger);
        assert_eq!(second.path, dir.join("city-frame.2.png"));
        assert_eq!(second.trigger, dir.join("city-frame.2.trigger"));
        assert!(request.claim(1).is_none());
        assert!(request.claim(2).is_none());
    }

    #[test]
    fn readback_prefers_cached_system_memory() {
        let cached = F::HOST_VISIBLE | F::HOST_COHERENT | F::HOST_CACHED;
        let uncached = F::HOST_VISIBLE | F::HOST_COHERENT;
        let device_local = F::DEVICE_LOCAL | F::HOST_VISIBLE | F::HOST_COHERENT;
        assert!(readback_memory_rank(cached) > readback_memory_rank(uncached));
        assert!(readback_memory_rank(uncached) > readback_memory_rank(device_local));
        assert!(readback_memory_rank(cached) > readback_memory_rank(device_local | F::HOST_CACHED));
    }

    #[test]
    fn touched_trigger_is_a_request() {
        let trigger = Path::new("D:/x/menu.trigger");
        assert_eq!(trigger_label("", trigger).as_deref(), Some("menu"));
        assert_eq!(trigger_label(" \r\n", trigger).as_deref(), Some("menu"));
        assert_eq!(trigger_label("main menu\n", trigger).as_deref(), Some("main menu"));
        assert_eq!(trigger_label("bad\u{7}label", trigger), None);
        assert_eq!(trigger_label(&"x".repeat(257), trigger), None);
    }
}
