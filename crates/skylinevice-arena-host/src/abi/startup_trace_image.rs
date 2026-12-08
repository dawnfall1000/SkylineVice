//! r94: native svtrace image dumps. The kyty `image` channel only sees console
//! render targets; native owners have none. While an svtrace capture is
//! active, `dump` records a copy of one colour image at the current point of
//! the recording into a host-visible buffer, retains it with the frame, and
//! writes `<capture>/images/native-<seq>-<label>.png` when the frame's
//! retained owners are released (after its fence, or on abort: the buffer is
//! pre-filled with 0xCD so an aborted recording is recognisable, never black).
//! Off the capture window nothing is recorded.

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::startup_frame_commands::{FrameCommands, RecordingFrame};

/// Layout/stage/access the image is in at the dump point; restored afterwards
/// with the same stage/access as the second synchronization scope, so the
/// owner's next barrier (which uses this state as its source) stays valid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DumpState {
    pub layout: vk::ImageLayout,
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

/// At most this many native images per process (a capture is 2-3 frames).
const LIMIT: u32 = 32;
static DUMPED: AtomicU32 = AtomicU32::new(0);

struct TraceImage {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
    extent: vk::Extent2D,
    bgra: bool,
    path: PathBuf,
}

impl Drop for TraceImage {
    fn drop(&mut self) {
        let result = (|| -> Result<()> {
            let len = 4 * self.extent.width as usize * self.extent.height as usize;
            let rgba = unsafe {
                let ptr = self.device.map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?;
                if !self.coherent {
                    self.device.invalidate_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(self.memory)
                        .offset(0)
                        .size(vk::WHOLE_SIZE)])?;
                }
                let mut bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), len).to_vec();
                self.device.unmap_memory(self.memory);
                if self.bgra {
                    bytes.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                }
                bytes
            };
            let file = std::fs::File::create(&self.path).with_context(|| format!("create {}", self.path.display()))?;
            let mut file = BufWriter::new(file);
            let mut encoder = png::Encoder::new(&mut file, self.extent.width, self.extent.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&rgba)?;
            writer.finish()?;
            file.flush()?;
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("SkylineVice native trace image {} failed: {error:#}", self.path.display());
        }
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

/// The PNG name for one dump (tests use it to check the naming contract).
pub(crate) fn file_name(seq: u64, label: &str) -> String {
    let label: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    format!("native-{seq}-{label}.png")
}

/// Record one dump of `image` (single-mip, single-layer colour, RGBA8/BGRA8)
/// at this point of `frame`. Returns the emitted `image` event's path, or
/// `None` when no capture is active.
///
/// # Safety
/// Call outside a rendering scope on the live recording `frame` of
/// `commands`, with `state` the image's actual current state.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn dump(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    commands: &mut FrameCommands,
    frame: RecordingFrame,
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    extent: vk::Extent2D,
    format: vk::Format,
    state: DumpState,
    target_id: u64,
    label: &str,
) -> Result<Option<String>> {
    if !sv_core::svtrace::on() {
        return Ok(None);
    }
    let Some(dir) = sv_core::svtrace::capture_dir() else { return Ok(None) };
    if DUMPED.fetch_add(1, Ordering::Relaxed) >= LIMIT {
        return Ok(None);
    }
    let bgra = match format {
        vk::Format::R8G8B8A8_UNORM | vk::Format::R8G8B8A8_SRGB => false,
        vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB => true,
        other => anyhow::bail!("native trace image {label}: unsupported format {other:?}"),
    };
    ensure!(
        range.aspect_mask == vk::ImageAspectFlags::COLOR && range.level_count == 1 && range.layer_count == 1,
        "native trace image {label}: not a single colour subresource"
    );
    let images = dir.join("images");
    std::fs::create_dir_all(&images)?;
    let byte_len = 4 * u64::from(extent.width) * u64::from(extent.height);
    let mut dumped = TraceImage {
        device: device.clone(),
        buffer: vk::Buffer::null(),
        memory: vk::DeviceMemory::null(),
        coherent: false,
        extent,
        bgra,
        path: PathBuf::new(),
    };
    unsafe {
        dumped.buffer = device.create_buffer(
            &vk::BufferCreateInfo::default().size(byte_len).usage(vk::BufferUsageFlags::TRANSFER_DST),
            None,
        )?;
        let req = device.get_buffer_memory_requirements(dumped.buffer);
        let (index, kind) = memory
            .memory_types_as_slice()
            .iter()
            .enumerate()
            .filter(|(i, m)| {
                req.memory_type_bits & (1 << i) != 0 && m.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
            })
            .max_by_key(|(_, m)| m.property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT))
            .context("no host-visible trace image memory")?;
        dumped.coherent = kind.property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
        dumped.memory = device.allocate_memory(
            &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index as u32),
            None,
        )?;
        device.bind_buffer_memory(dumped.buffer, dumped.memory, 0)?;
        // Sentinel: an aborted recording leaves 0xCD, not a plausible black frame.
        let ptr = device.map_memory(dumped.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?;
        std::ptr::write_bytes(ptr.cast::<u8>(), 0xCD, byte_len as usize);
        if !dumped.coherent {
            device.flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                .memory(dumped.memory)
                .offset(0)
                .size(vk::WHOLE_SIZE)])?;
        }
        device.unmap_memory(dumped.memory);
    }
    // Copy: current state -> TRANSFER_SRC -> copy -> current state.
    let barrier = vk::ImageMemoryBarrier2::default()
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range);
    let to_copy = barrier
        .old_layout(state.layout)
        .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
        .src_stage_mask(state.stage)
        .src_access_mask(state.access)
        .dst_stage_mask(vk::PipelineStageFlags2::COPY)
        .dst_access_mask(vk::AccessFlags2::TRANSFER_READ);
    let back = barrier
        .old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
        .new_layout(state.layout)
        .src_stage_mask(vk::PipelineStageFlags2::COPY)
        .src_access_mask(vk::AccessFlags2::NONE)
        .dst_stage_mask(state.stage)
        .dst_access_mask(state.access);
    let host = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COPY)
        .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::HOST)
        .dst_access_mask(vk::AccessFlags2::HOST_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(dumped.buffer)
        .offset(0)
        .size(vk::WHOLE_SIZE);
    let command = frame.command_buffer();
    unsafe {
        device.cmd_pipeline_barrier2(command, &vk::DependencyInfo::default().image_memory_barriers(&[to_copy]));
        device.cmd_copy_image_to_buffer(
            command,
            image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            dumped.buffer,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: range.base_mip_level,
                    base_array_layer: range.base_array_layer,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D { width: extent.width, height: extent.height, depth: 1 })],
        );
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().image_memory_barriers(&[back]).buffer_memory_barriers(&[host]),
        );
    }
    let seq = sv_core::svtrace::emit("image", |e| {
        e.owner("native.trace_image").s("label", label).target(target_id, format.as_raw(), extent.width, extent.height);
    });
    let name = file_name(seq, label);
    dumped.path = images.join(&name);
    let path = Some(dumped.path.display().to_string());
    sv_core::svtrace::emit("image.file", |e| {
        e.u("image", seq).s("path", &format!("images/{name}"));
    });
    commands.retain(frame.key(), Arc::new(Sendable(dumped)))?;
    Ok(path)
}

/// `TraceImage` holds only a cloned device handle and raw Vulkan handles that
/// it alone destroys after the owning frame released it.
struct Sendable(TraceImage);
unsafe impl Send for Sendable {}
unsafe impl Sync for Sendable {}

#[cfg(test)]
mod tests {
    #[test]
    fn file_names_are_path_safe() {
        assert_eq!(super::file_name(7, "regular colour/after ui"), "native-7-regular_colour_after_ui.png");
        assert_eq!(super::file_name(0, "primary-after_composite"), "native-0-primary-after_composite.png");
    }
}
