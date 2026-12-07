//! Row 180 post-hair geometry. Native records are side-owned by the renderer;
//! no GPU backing, Vulkan token or invented console handle is returned to ELF.
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use crate::{
    sched::renderer_banks::with_startup_row180_ph_g2, vk_buffers::OwnedBuffer,
    startup_guard_log::effect_bridge_result,
};
use crate::startup_targets::StartupClear;
use sv_vkcore::startup_default_textures::DefaultTexture;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::{collections::BTreeMap, sync::Arc};

#[path = "startup_row180_billboard_blas.rs"]
mod billboard_blas;
use billboard_blas::{BillboardBlasInput, PositionStream};

const PE: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const FAILURE: u32 = 2;
const TRAP: u32 = 3;
#[cfg(test)]
const TEST_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::TRANSFER_SRC;
#[cfg(not(test))]
const TEST_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::empty();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Vertex,
    Index,
    Storage,
}
impl Kind {
    fn usage(self) -> vk::BufferUsageFlags {
        match self {
            Self::Vertex => vk::BufferUsageFlags::VERTEX_BUFFER,
            Self::Index => vk::BufferUsageFlags::INDEX_BUFFER,
            Self::Storage => vk::BufferUsageFlags::STORAGE_BUFFER,
        }
    }
    fn visibility(self) -> (vk::PipelineStageFlags2, vk::AccessFlags2) {
        match self {
            Self::Vertex => (
                vk::PipelineStageFlags2::VERTEX_ATTRIBUTE_INPUT,
                vk::AccessFlags2::VERTEX_ATTRIBUTE_READ,
            ),
            Self::Index => (
                vk::PipelineStageFlags2::INDEX_INPUT,
                vk::AccessFlags2::INDEX_READ,
            ),
            Self::Storage => (
                vk::PipelineStageFlags2::ALL_COMMANDS,
                vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
            ),
        }
    }
}
enum UploadSource<'a> {
    Staged(&'a OwnedBuffer),
    Refresh(&'a [u8]),
}
struct InFlight {
    value: u64,
    command: vk::CommandBuffer,
    _staging: Option<OwnedBuffer>,
    _destination: Arc<OwnedBuffer>,
}

struct Uploader {
    device: Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    timeline: vk::Semaphore,
    submitted: u64,
    atom: vk::DeviceSize,
    in_flight: Vec<InFlight>,
}

impl Uploader {
    unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        family: u32,
    ) -> Result<Self> {
        unsafe {
            let atom = instance
                .get_physical_device_properties(physical)
                .limits
                .non_coherent_atom_size
                .max(1);
            let pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .flags(vk::CommandPoolCreateFlags::TRANSIENT)
                        .queue_family_index(family),
                    None,
                )
                .context("create row 180 G2 upload pool")?;
            let mut kind = vk::SemaphoreTypeCreateInfo::default()
                .semaphore_type(vk::SemaphoreType::TIMELINE)
                .initial_value(0);
            let timeline = match device.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(&mut kind),
                None,
            ) {
                Ok(timeline) => timeline,
                Err(error) => {
                    device.destroy_command_pool(pool, None);
                    return Err(error).context("create row 180 G2 upload timeline");
                }
            };
            Ok(Self {
                device: device.clone(),
                // The renderer lock held by the accessor serializes this queue.
                queue: device.get_device_queue(family, 0),
                pool,
                timeline,
                submitted: 0,
                atom,
                in_flight: Vec::new(),
            })
        }
    }

    fn reap(&mut self) -> Result<u64> {
        let done = unsafe { self.device.get_semaphore_counter_value(self.timeline) }
            .context("query row 180 G2 upload timeline")?;
        let device = &self.device;
        let pool = self.pool;
        self.in_flight.retain(|flight| {
            if flight.value > done {
                return true;
            }
            // SAFETY: the timeline proves the command buffer finished executing.
            unsafe { device.free_command_buffers(pool, &[flight.command]) };
            false
        });
        Ok(done)
    }

    /// Copy `bytes` into a new device-local geometry or companion buffer. `Ok(None)` is a
    /// native allocation failure with nothing published and nothing in flight.
    unsafe fn upload(
        &mut self,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        bytes: &[u8],
        kind: Kind,
    ) -> Result<Option<(Arc<OwnedBuffer>, u64)>> {
        self.reap()?;
        let size = bytes.len() as vk::DeviceSize;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let staged = (|| -> Result<(OwnedBuffer, OwnedBuffer)> {
            unsafe {
                let destination = OwnedBuffer::allocate(
                    &self.device,
                    &memory,
                    size,
                    kind.usage() | vk::BufferUsageFlags::TRANSFER_DST | TEST_USAGE,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )?;
                // Whole atoms, so the non-coherent flush of the mapped range
                // never splits an atom shared with unrelated data.
                let padded = size.div_ceil(self.atom) * self.atom;
                let mut staging = OwnedBuffer::allocate(
                    &self.device,
                    &memory,
                    padded,
                    vk::BufferUsageFlags::TRANSFER_SRC,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )?;
                staging.write_prefix(bytes)?;
                Ok((destination, staging))
            }
        })();
        let (destination, staging) = match staged {
            Ok(pair) => pair,
            Err(error) if is_allocation_failure(&error) => {
                eprintln!("SkylineVice row 180 G2: allocation/staging failed: {error:#}");
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let command = match unsafe {
            self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(self.pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
        } {
            Ok(commands) => commands[0],
            Err(
                error @ (vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY),
            ) => {
                eprintln!("SkylineVice row 180 G2: command allocation failed: {error}");
                return Ok(None);
            }
            Err(error) => return Err(error).context("allocate row 180 G2 upload command"),
        };
        let destination = Arc::new(destination);
        let value = self.submitted + 1;
        let submitted = unsafe {
            self.record_and_submit(
                command,
                UploadSource::Staged(&staging),
                &destination,
                size,
                value,
                kind,
            )
        };
        match submitted {
            Ok(()) => {
                self.submitted = value;
                self.in_flight.push(InFlight {
                    value,
                    command,
                    _staging: Some(staging),
                    _destination: destination.clone(),
                });
                Ok(Some((destination, value)))
            }
            Err(error) => {
                // A failed vkQueueSubmit2 leaves every referenced object
                // unaffected (and device loss permits destruction), so the
                // command buffer, staging and destination are dropped here.
                unsafe { self.device.free_command_buffers(self.pool, &[command]) };
                if is_allocation_failure(&error) {
                    eprintln!("SkylineVice row 180 G2: upload submission failed: {error:#}");
                    Ok(None)
                } else {
                    Err(error)
                }
            }
        }
    }

    fn refresh(&mut self, destination: Arc<OwnedBuffer>, bytes: &[u8]) -> Result<u64> {
        self.reap()?;
        let size = bytes.len() as u64;
        ensure!(size == 0x5000, "G2 C28 invalid refresh span");
        let command = unsafe {
            self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(self.pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?
        }[0];
        let value = self.submitted + 1;
        if let Err(error) = unsafe {
            self.record_and_submit(
                command,
                UploadSource::Refresh(bytes),
                &destination,
                size,
                value,
                Kind::Storage,
            )
        } {
            unsafe { self.device.free_command_buffers(self.pool, &[command]) };
            return Err(error);
        }
        self.submitted = value;
        self.in_flight.push(InFlight {
            value,
            command,
            _staging: None,
            _destination: destination,
        });
        Ok(value)
    }

    unsafe fn record_and_submit(
        &self,
        command: vk::CommandBuffer,
        source: UploadSource<'_>,
        destination: &OwnedBuffer,
        size: vk::DeviceSize,
        value: u64,
        kind: Kind,
    ) -> Result<()> {
        unsafe {
            let device = &self.device;
            device.begin_command_buffer(
                command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let transfer_stage = match source {
                UploadSource::Staged(_) => vk::PipelineStageFlags2::COPY,
                UploadSource::Refresh(_) => vk::PipelineStageFlags2::ALL_TRANSFER,
            };
            match source {
                UploadSource::Staged(staging) => device.cmd_copy_buffer(
                    command,
                    staging.handle(),
                    destination.handle(),
                    &[vk::BufferCopy::default().size(size)],
                ),
                UploadSource::Refresh(bytes) => {
                    // The resource already exists. Order this overwrite after
                    // all prior uses on the owning graphics queue.
                    let before = [vk::BufferMemoryBarrier2::default()
                        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                        .src_access_mask(
                            vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
                        )
                        .dst_stage_mask(transfer_stage)
                        .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .buffer(destination.handle())
                        .size(size)];
                    device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&before),
                    );
                    device.cmd_update_buffer(command, destination.handle(), 0, bytes);
                }
            }
            let barrier = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(transfer_stage)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(kind.visibility().0)
                .dst_access_mask(kind.visibility().1)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(destination.handle())
                .offset(0)
                .size(vk::WHOLE_SIZE)];
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
            );
            device.end_command_buffer(command)?;
            let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(command)];
            let signals = [vk::SemaphoreSubmitInfo::default()
                .semaphore(self.timeline)
                .value(value)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            device.queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default()
                    .command_buffer_infos(&commands)
                    .signal_semaphore_infos(&signals)],
                vk::Fence::null(),
            )?;
            Ok(())
        }
    }
}

impl Drop for Uploader {
    fn drop(&mut self) {
        // Reached from VertexOwners::clear after renderer device idle.
        unsafe {
            if self.submitted != 0 {
                let semaphores = [self.timeline];
                let values = [self.submitted];
                let wait = vk::SemaphoreWaitInfo::default()
                    .semaphores(&semaphores)
                    .values(&values);
                if !matches!(
                    self.device.wait_semaphores(&wait, u64::MAX),
                    Ok(()) | Err(vk::Result::ERROR_DEVICE_LOST)
                ) {
                    std::mem::forget(std::mem::take(&mut self.in_flight));
                    return;
                }
            }
            self.in_flight.clear();
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_semaphore(self.timeline, None);
        }
    }
}

fn is_allocation_failure(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
                | vk::Result::ERROR_MEMORY_MAP_FAILED
        )
    )
}

#[derive(Clone, Copy)]
struct Recipe {
    cell: usize, // ELF cell: for heap records this is the owner publication cell
    lane: u8,
    guest: usize, // address of the root slot, not the CPU shell
    source: usize,
    count: u32,
    stride: u32,
    kind: Kind,
}

struct Publication {
    _buffer: Arc<OwnedBuffer>,
    _count: u32,
    _stride: u32,
    _upload_value: u64,
    _generation: u64,
    guest: usize,
    /// Immutable authored bytes of the BB4/BB32 lanes, kept for the native BLAS
    /// input (r32-y3). The upload is a one-way snapshot, so this is the only
    /// CPU copy once the stock builder's temporary source is gone.
    cpu: Option<Arc<[u8]>>,
}

#[derive(Default)]
pub(crate) struct G2Owners {
    // One active generation per (image, owner cell, stream). Duplicate live
    // publication is refused; only a verified retirement permits replacement.
    roots: BTreeMap<(usize, usize, u8), Publication>,
    generation: u64,
    uploader: Option<Uploader>,
    images: BTreeMap<(usize, usize), (usize, u64)>,
    billboards: BTreeMap<(usize, usize), BillboardBank>,
    layouts: BTreeMap<(usize, usize), BillboardLayout>,
    finalized: BTreeMap<(usize, usize), u64>,
    /// Decoded native BLAS input per billboard cell, or the decoder refusal.
    blas: BTreeMap<(usize, usize), std::result::Result<BillboardBlasInput, String>>,
}

impl G2Owners {
    /// Native BLAS input for BB4 / BB32 (`cell`), valid from the finalizer
    /// (035095D4/035095E0) until retirement (0699E640/0699E677).
    pub(crate) fn billboard_blas_input(&self, image: usize, cell: usize) -> Result<&BillboardBlasInput> {
        match self.blas.get(&(image, cell)) {
            Some(Ok(input)) => Ok(input),
            Some(Err(why)) => anyhow::bail!("billboard BLAS input refused: {why}"),
            None => anyhow::bail!("billboard cell {cell:#x} has no finalized native geometry"),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty()
            && self.uploader.is_none()
            && self.images.is_empty()
            && self.billboards.is_empty()
    }

    // RendererPool calls this at device idle. The uploader also retains each
    // destination until its own copy receipt, including after title retirement.
    pub(crate) fn clear(&mut self) {
        self.uploader = None;
        self.layouts.clear();
        self.finalized.clear();
        self.blas.clear();
        for (_, owner) in std::mem::take(&mut self.billboards) {
            owner.retire();
        }
        for ((image, _), (backing, _)) in std::mem::take(&mut self.images) {
            if let Err(error) = retire_transient_texture(image as *const u8, backing) {
                eprintln!("SkylineVice G2 C21 retirement: {error:#}");
            }
        }
        self.roots.clear();
    }

    fn publish(
        &mut self,
        image: usize,
        recipe: Recipe,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        family: u32,
    ) -> Result<u32> {
        let key = (image, recipe.cell, recipe.lane);
        ensure!(
            !self.roots.contains_key(&key),
            "duplicate G2 publication {key:x?}"
        );
        let len = span(recipe.count, recipe.stride)?;
        ensure!(
            recipe.source > 0 && recipe.source.checked_add(len).is_some(),
            "invalid source span"
        );
        if recipe.kind == Kind::Storage {
            let max = unsafe {
                instance
                    .get_physical_device_properties(physical)
                    .limits
                    .max_storage_buffer_range
            };
            ensure!(len <= max as usize, "G2 storage range exceeds limit");
        }
        let generation = self
            .generation
            .checked_add(1)
            .context("G2 generation overflow")?;
        if self.uploader.is_none() {
            match unsafe { Uploader::new(instance, physical, device, family) } {
                Ok(upload) => self.uploader = Some(upload),
                Err(e) if is_allocation_failure(&e) => return Ok(FAILURE),
                Err(e) => return Err(e),
            }
        }
        // SAFETY: admission derives the span from the original CPU builder
        // and compares its descriptor before borrowing the synchronous input.
        let bytes = unsafe { std::slice::from_raw_parts(recipe.source as *const u8, len) };
        let Some((buffer, value)) = (unsafe {
            self.uploader
                .as_mut()
                .context("missing G2 uploader")?
                .upload(instance, physical, bytes, recipe.kind)?
        }) else {
            return Ok(FAILURE);
        };
        self.generation = generation;
        self.roots.insert(
            key,
            Publication {
                _buffer: buffer,
                _count: recipe.count,
                _stride: recipe.stride,
                _upload_value: value,
                _generation: generation,
                guest: recipe.guest,
                cpu: ([*BB4, *BB32].contains(&recipe.cell) && len <= 0x1_0000)
                    .then(|| Arc::from(bytes)),
            },
        );
        eprintln!(
            "SkylineVice row 180 G2 {:#010x}/{}: {} x {}, generation {}",
            recipe.cell, recipe.lane, recipe.count, recipe.stride, generation
        );
        Ok(NATIVE)
    }
}

fn span(count: u32, stride: u32) -> Result<usize> {
    let n = (count as usize)
        .checked_mul(stride as usize)
        .context("G2 byte count overflow")?;
    ensure!(
        n != 0 && n <= 64 * 1024 * 1024,
        "G2 byte count outside startup bounds"
    );
    Ok(n)
}

static BOX: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2Box0BDB7D40"));
static QUAD: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2Quad0BDB7DB8"));
static MESH864: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2Mesh8640BDB7E30"));
static SEEDED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2Seeded0BF1FBB0"));
static GENERATED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2Generated0BED1EE8"));
// Cells by retail stores, not by name order: 0350956E/035095A1 publish the
// shell that 035095BC passes to the 32-vertex builder 02C1CA30 (edi=0x20 at
// 02C1CC94, 48 indices) in 0BF2B008; 035095B5 publishes the shell that
// 035095C8 passes to the 4-vertex builder 02C1CDB0 (edi=4, 6 indices) in
// 0BF2B000. Both builders store their RDI shell at [rbx+18h] (02C1CB02,
// 02C1CE6C). r28 refused 'billboard CPU shell differs' with these swapped.
static BB32: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_RetailBillboard32VertexShell"));
static BB4: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_RetailBillboard4VertexShell"));

// A checked x64 detour gives us mapped retail code and its real frame, not
// caller-supplied arbitrary data. Values are borrowed only during the call.
fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

fn write<T>(p: usize, value: T) {
    unsafe {
        (p as *mut T).write_unaligned(value);
    }
}

#[derive(Clone, Copy)]
struct Guest {
    image: usize,
    frame: usize,
    spill: usize,
    rbx: usize,
    r15: usize,
}
impl Guest {
    fn pe(self, va: usize) -> usize {
        self.image + PE + va
    }
    fn ancestry(self, chain: &[usize]) -> bool {
        let mut frame = self.frame;
        for (i, &ret) in chain.iter().enumerate() {
            if frame == 0 || read::<usize>(frame + 8) != self.pe(ret) {
                return false;
            }
            if i + 1 != chain.len() {
                frame = read(frame);
            }
        }
        true
    }
    fn set_rax(self, value: usize) {
        write(self.spill + 0x40, value);
    }
    fn saved(self, off: usize) -> usize {
        read(self.spill + off)
    }
    fn rdi(self) -> usize {
        self.saved(32)
    }
    fn rsi(self) -> usize {
        self.saved(40)
    }
    fn rdx(self) -> usize {
        self.saved(48)
    }
    fn rcx(self) -> usize {
        self.saved(56)
    }
    fn r8(self) -> usize {
        self.saved(24)
    }
    fn r9(self) -> usize {
        self.saved(16)
    }
    fn stack(self, ordinal: usize) -> usize {
        self.saved(0xd0 + ordinal * 8)
    }
    fn stack_u32(self, ordinal: usize) -> u32 {
        read(self.spill + 0xd0 + ordinal * 8)
    }
}

fn descriptor(ptr: usize, bytes: usize) -> Result<usize> {
    ensure!(
        ptr != 0 && read::<usize>(ptr + 8) == bytes,
        "G2 descriptor length differs from stock arguments"
    );
    ensure!(
        (0x10..0x25).all(|i| read::<u8>(ptr + i) == 0),
        "G2 descriptor carries non-CPU flags"
    );
    Ok(read(ptr))
}

// 02C20216..02C20281 and the split-layout arm 02C20341..03F2.
// This helper computes the original *packed stream span*, not logicalCount*12:
// the source also contains layout bytes that must not be dropped. Stock then
// presents the span to 02C1F370 as dwords. Never round or pad the source.
fn packed_span(g: Guest, layout: usize, logical: u32) -> Result<u32> {
    let prefix = read::<u32>(layout);
    let flags = read::<u32>(layout + 0x138);
    let payload = if flags & 1 == 0 {
        ((flags >> 2) & 0xff)
            .checked_mul(logical)
            .context("G2 packed span overflow")?
    } else {
        (0x104..0x138).try_fold(0u32, |sum, i| {
            let selector = read::<i8>(layout + i);
            let width = if selector > 0 {
                // Engine's format-to-bit-width table used at 02C2036F.
                read::<u32>(
                    g.pe(sv_core::sym!("RetailEngineSelectorStrideBits"))
                        + 4 * (selector as usize - 1),
                ) >> 3
            } else {
                0
            };
            let raw = width
                .checked_mul(logical)
                .context("G2 split span overflow")?;
            ensure!(raw <= 0x3fffc, "G2 split span wraps original field");
            sum.checked_add((raw + 3) & 0x3fffc)
                .context("G2 split sum overflow")
        })?
    };
    let total = prefix
        .checked_add(payload)
        .context("G2 packed total overflow")?;
    ensure!(
        total != 0 && total % 4 == 0,
        "G2 packed descriptor is not dword sized"
    );
    span(total / 4, 4)?;
    Ok(total / 4)
}

/// C14 companion uploads at 02C211DE / 02C21235. 02C21100 never writes either
/// seed: stock memcpy (14C9C70) reads the frame locals `[S+0x480,+0x80)` and
/// `[S+0x40,+0x440)`, S being the post-prologue RSP (`((RBP-0x20)&-0x20)-0x1560`).
/// The bytes are original-frame residue: nothing in 02C21100 initializes them
/// and the consumers (065054A0, 06491615) only register/bind the buffers.
/// Native upload reads the same live addresses at the same call site, which is
/// the stock behaviour. Content is indeterminate, not PS5-reproducible; do not
/// zero-fill. Returns (count, stride, source address).
fn c14_companion(
    g: Guest,
    site: usize,
    first_native: impl FnOnce() -> bool,
) -> Result<(u32, u32, usize)> {
    let first = site == sv_core::sym!("Row180PhG2Pointer7");
    let (count, stride, seed_off) = if first {
        (8u32, 16u32, 0x480)
    } else {
        (8, 136, 0x40)
    };
    let frame_base = (g.frame.wrapping_sub(0x20) & !0x1f).wrapping_sub(0x1560);
    ensure!(
        g.rdi() == count as usize
            && g.rsi() == stride as usize
            && g.rdx() == 1
            && g.r8() == 0x108
            && g.r9() == 0
            && g.stack(0) == 0x2d
            && g.stack(1) == 0
            && g.stack(2) == 0,
        "G2 C14 companion arguments changed"
    );
    ensure!(
        g.rcx() == frame_base + 0x518 && read::<usize>(g.rcx()) == frame_base + seed_off,
        "G2 C14 companion seed is not the 02C21100 frame local"
    );
    // Native pair only: the second companion requires the first to be native.
    ensure!(
        first || first_native(),
        "G2 C14 second companion without the first"
    );
    Ok((count, stride, descriptor(g.rcx(), span(count, stride)?)?))
}

// C21: caller-owned planner keys from 0386A0E0. The loop's R15 byte
// displacement is 0,8,...,32; record a distinct owner for every iteration.
struct KeyedCut {
    site: usize,
    cell: usize,
    alias: Option<(usize, usize)>, // (ordinary alias call, guest cell)
    key: u32,
    format: u8,
    options: [u8; 3],
    flags: u32,
    extent: ExtentSource,
}
#[derive(Clone, Copy)]
enum ExtentSource {
    Owner,
    Pyramid,
    Shared,
}
use ExtentSource::{Owner, Pyramid, Shared};

static C21: std::sync::LazyLock<[KeyedCut; 10]> = std::sync::LazyLock::new(|| {
    [
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor14"),
            sv_core::sym!("Row180PhG2C2120D6FF320"),
            Some((
                sv_core::sym!("Row180PhG2Pointer16"),
                sv_core::sym!("Row180PhG2C2140BED1CA0"),
            )),
            0x920083,
            0x1c,
            0x13,
            Owner,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor15"),
            sv_core::sym!("Row180PhG2C2160BF6DD28"),
            Some((
                sv_core::sym!("Row180PhG2Pointer17"),
                sv_core::sym!("Row180PhG2C2180BED1CA8"),
            )),
            0xaa0083,
            0x31,
            0x13,
            Owner,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor16"),
            sv_core::sym!("Row180PhG2C21100BED1CB0"),
            Some((
                sv_core::sym!("Row180PhG2Pointer18"),
                sv_core::sym!("Row180PhG2C21120BED1CB8"),
            )),
            0x840083,
            0x1c,
            0x13,
            Owner,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor17"),
            sv_core::sym!("Row180PhG2C21140BED1CC0"),
            Some((
                sv_core::sym!("Row180PhG2Pointer19"),
                sv_core::sym!("Row180PhG2C21160BED1CF0"),
            )),
            0x840083,
            0x1c,
            0x10,
            Pyramid,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor18"),
            sv_core::sym!("Row180PhG2C21180BED1D20"),
            Some((
                sv_core::sym!("Row180PhG2Pointer20"),
                sv_core::sym!("Row180PhG2C21200BED1D50"),
            )),
            0x840083,
            0x31,
            0x10,
            Pyramid,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor19"),
            sv_core::sym!("Row180PhG2C21220BED1D80"),
            Some((
                sv_core::sym!("Row180PhG2Pointer21"),
                sv_core::sym!("Row180PhG2C21240BED1DB0"),
            )),
            0x840083,
            0x36,
            0x10,
            Pyramid,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor20"),
            sv_core::sym!("Row180PhG2C21260BF6DF20"),
            Some((
                sv_core::sym!("Row180PhG2Pointer22"),
                sv_core::sym!("Row180PhG2C21280BF6DF28"),
            )),
            0xac0091,
            0x1c,
            0x10,
            Shared,
        ),
        keyed(
            sv_core::sym!("Row180PhG2ProducersAnchor21"),
            sv_core::sym!("Row180PhG2C21300BF6DF30"),
            Some((
                sv_core::sym!("Row180PhG2Pointer23"),
                sv_core::sym!("Row180PhG2C21320BF6DF38"),
            )),
            0xac0091,
            0x31,
            0x10,
            Shared,
        ),
        KeyedCut {
            site: sv_core::sym!("Row180PhG2ProducersAnchor22"),
            cell: sv_core::sym!("Row180PhG2C21340D6FF328"),
            alias: None,
            key: 0xac0083,
            format: 0x14,
            options: [1, 1, 2],
            flags: 0x148,
            extent: Owner,
        },
        KeyedCut {
            site: sv_core::sym!("Row180PhG2ProducersAnchor23"),
            cell: sv_core::sym!("Row180PhG2C21360BF6DD48"),
            alias: None,
            key: 0x840083,
            format: 0x3d,
            options: [0; 3],
            flags: 0x28,
            extent: Owner,
        },
    ]
});

const fn keyed(
    site: usize,
    cell: usize,
    alias: Option<(usize, usize)>,
    key: u32,
    format: u8,
    option: u8,
    extent: ExtentSource,
) -> KeyedCut {
    KeyedCut {
        site,
        cell,
        alias,
        key,
        format,
        options: [0, 0, option],
        flags: 0xa8,
        extent,
    }
}

fn c21_offset(g: Guest, row: &KeyedCut) -> Result<usize> {
    if matches!(row.extent, Pyramid) {
        ensure!(
            g.r15 <= 32 && g.r15 % 8 == 0,
            "G2 C21 invalid mip iteration"
        );
        return Ok(g.r15);
    }
    Ok(0)
}

#[derive(Clone, Copy)]
struct C21Spec {
    extent: vk::Extent2D,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    range: vk::ImageSubresourceRange,
    clear: StartupClear,
}

fn c21_recipe(g: Guest, row: &KeyedCut, off: usize) -> Result<C21Spec> {
    let depth = row.flags == 0x148;
    let desc = g.frame
        - if matches!(row.extent, Pyramid) {
            0x6c
        } else {
            0x5e
        };
    ensure!(
        g.rdi() == row.key as usize && g.rdx() == desc && g.rcx() == g.frame - 0x50,
        "G2 C21 keyed arguments changed at {:08x}",
        row.site
    );
    if depth {
        ensure!(g.r8() == 0x100, "G2 C21 depth helper usage changed");
    } else {
        ensure!(
            g.r8() == 1
                && g.r9() == 0
                && g.stack(0) == row.flags as usize
                && g.stack(1) == 0
                && g.stack(2) == 0,
            "G2 C21 keyed usage changed"
        );
    }
    let (wi, hi) = if matches!(row.extent, Shared) {
        (0x7c, 0x78)
    } else {
        (0x74, 0x70)
    };
    let shift = if matches!(row.extent, Pyramid) {
        off / 8 + 1
    } else {
        0
    };
    let w = read::<i32>(g.frame - wi) >> shift;
    let h = read::<i32>(g.frame - hi) >> shift;
    let bits = read::<[u8; 14]>(desc);
    ensure!(
        w > 0
            && h > 0
            && w <= u16::MAX as i32
            && h <= u16::MAX as i32
            && read::<u16>(desc) as i32 == w
            && read::<u16>(desc + 2) as i32 == h
            && bits[4..11] == [1, 0, 1, row.format, 0xff, 0, 1]
            && bits[11..14] == row.options,
        "G2 C21 descriptor differs: {bits:02x?} ({w}x{h})"
    );
    let format = match row.format {
        0x1c => vk::Format::R8G8B8A8_UNORM,
        0x31 => vk::Format::R8G8_UNORM,
        0x36 => vk::Format::R16_SFLOAT,
        0x14 => vk::Format::D32_SFLOAT_S8_UINT,
        0x3d => vk::Format::R8_UNORM,
        _ => unreachable!("checked C21 table"),
    };
    let (aspect, attachment_usage, clear) = if depth {
        (
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            StartupClear::Depth(read(g.rcx())),
        )
    } else {
        (
            vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
            StartupClear::Color(read(g.rcx())),
        )
    };
    let mut usage = attachment_usage | vk::ImageUsageFlags::SAMPLED;
    if row.flags & 0x80 != 0 {
        usage |= vk::ImageUsageFlags::STORAGE;
    }
    Ok(C21Spec {
        extent: vk::Extent2D {
            width: w as u32,
            height: h as u32,
        },
        format,
        usage,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(aspect)
            .level_count(1)
            .layer_count(1),
        clear,
    })
}

struct C21View(Device, vk::ImageView);
impl Drop for C21View {
    fn drop(&mut self) {
        unsafe { self.0.destroy_image_view(self.1, None) };
    }
}

struct C21Image {
    // Additional views must drop before their shared texture.
    attachment_view: C21View,
    storage: Option<C21View>,
    texture: DefaultTexture,
    _clear: StartupClear,
}

fn build_c21(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    spec: C21Spec,
) -> Result<Arc<C21Image>> {
    let primary = spec.usage
        & (vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
    let sampled_aspect = if spec.range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH) {
        vk::ImageAspectFlags::DEPTH
    } else {
        vk::ImageAspectFlags::COLOR
    };
    let features = unsafe { instance.get_physical_device_format_properties(physical, spec.format) }
        .optimal_tiling_features;
    ensure!(
        !spec.usage.contains(vk::ImageUsageFlags::STORAGE)
            || features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE),
        "G2 C21 format {:?} does not support storage images",
        spec.format
    );
    let info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(spec.format)
        .extent(vk::Extent3D {
            width: spec.extent.width,
            height: spec.extent.height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(spec.usage)
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED);
    let properties = unsafe {
        instance.get_physical_device_image_format_properties(
            physical,
            spec.format,
            info.image_type,
            info.tiling,
            info.usage,
            info.flags,
        )
    }
    .context("G2 C21 image format properties")?;
    ensure!(
        properties.sample_counts.contains(info.samples)
            && spec.extent.width <= properties.max_extent.width
            && spec.extent.height <= properties.max_extent.height,
        "G2 C21 extent or sample count exceeds format limits"
    );
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let view = vk::ImageViewCreateInfo::default()
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(spec.format);
    let mut sampled_usage =
        vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
    let texture = unsafe {
        DefaultTexture::create_sampled(
            device,
            &memory,
            &info,
            view.subresource_range(spec.range.aspect_mask(sampled_aspect))
                .push_next(&mut sampled_usage),
        )
    }?;
    let make = |usage| -> Result<C21View> {
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
        let info = view
            .image(texture.image())
            .subresource_range(spec.range)
            .push_next(&mut usage);
        Ok(C21View(device.clone(), unsafe {
            device.create_image_view(&info, None)
        }?))
    };
    let attachment_view = make(primary)?;
    let storage = spec
        .usage
        .contains(vk::ImageUsageFlags::STORAGE)
        .then(|| make(vk::ImageUsageFlags::STORAGE))
        .transpose()?;
    Ok(Arc::new(C21Image {
        attachment_view,
        storage,
        texture,
        _clear: spec.clear,
    }))
}

fn c21_backing(wrapper: usize, row: &KeyedCut, spec: &C21Spec) -> Result<usize> {
    ensure!(
        wrapper != 0 && wrapper % 8 == 0,
        "G2 C21 invalid planner wrapper"
    );
    let backing = read::<usize>(wrapper + 8);
    ensure!(
        backing != 0 && backing % 8 == 0 && read::<u16>(backing + 0x10) == 0x0981,
        "G2 C21 not a transient planner backing"
    );
    let link = read::<usize>(backing + 0x30);
    let node = link
        .checked_sub(0x18)
        .context("G2 C21 missing planner node")?;
    ensure!(
        node != 0
            && node % 8 == 0
            && read::<usize>(link) & 7 == 2
            && read::<usize>(node + 0x10) == backing
            && read::<u32>(node + 0x20) == row.key & 0xffff
            && read::<u32>(node + 0x24) == row.key >> 16
            && read::<u16>(backing + 0x12) != 0,
        "G2 C21 wrong planner key {:#x}",
        row.key
    );
    ensure!(
        read::<u16>(backing + 0x38) as u32 == spec.extent.width
            && read::<u16>(backing + 0x3a) as u32 == spec.extent.height
            && read::<u16>(backing + 0x3c) == 1
            && read::<[u8; 2]>(backing + 0x3e) == [1, row.format]
            && read::<u8>(wrapper + 0x13) == row.format,
        "G2 C21 planner shape changed"
    );
    Ok(backing)
}

fn c21_publish(image: usize, row: &KeyedCut, backing: usize, lease: Arc<C21Image>) -> Result<()> {
    let views = TransientViews {
        sampled: Some(lease.texture.sampled_view()),
        storage: lease.storage.as_ref().map(|view| view.1),
        attachment: Some(lease.attachment_view.1),
    };
    unsafe {
        publish_transient_texture(
            image as *const u8,
            backing,
            row.key as u16,
            (row.key >> 16) as u16,
            lease.texture.image(),
            views,
            lease,
        )
    }
}

fn c21_target(g: Guest, row: &KeyedCut) -> Result<u32> {
    if !g.ancestry(&[sv_core::sym!("Row180NamedScopesRow180NamedScopesSite74")]) {
        return Ok(STOCK);
    }
    let off = c21_offset(g, row)?;
    let cell = row.cell + off;
    let slot = (g.image, cell);
    let prior = read::<usize>(g.pe(cell));
    if prior != 0 || g.rsi() != 0 {
        // Warm/unrelated producers keep stock behavior. Do not mix a warm guest
        // slot with a side-owned generation whose retirement is not yet proven.
        let owned =
            with_startup_row180_ph_g2(|_, _, _, _, bank| Ok(bank.images.contains_key(&slot)))?
                .unwrap_or(false);
        ensure!(
            !owned,
            "G2 C21 warm native replay needs verified retirement"
        );
        return Ok(STOCK);
    }
    let spec = c21_recipe(g, row, off)?;
    let lease = with_startup_row180_ph_g2(|instance, physical, device, _, bank| {
        ensure!(
            !bank.images.contains_key(&slot),
            "G2 C21 duplicate live owner"
        );
        build_c21(instance, physical, device, spec)
    });
    let lease = match lease {
        Ok(Some(lease)) => lease,
        Ok(None) => anyhow::bail!("G2 C21 no renderer"),
        Err(e) if is_allocation_failure(&e) => return Ok(FAILURE),
        Err(e) => return Err(e),
    };
    // Same cold keyed path as G4: title produces only planner shells/links.
    // Do not call into title while the renderer pool lock is held. The real
    // wrapper (not a Vulkan token) is required by the stock alias registration.
    type Factory =
        unsafe extern "sysv64" fn(u32, usize, usize, usize, u32, u32, usize, usize, usize) -> usize;
    let wrapper = unsafe {
        let factory: Factory = std::mem::transmute(g.pe(sv_core::sym!("PrimKeyedtargetTexture")));
        factory(row.key, 0, g.rdx(), g.rcx(), 1, 0, row.flags as usize, 0, 0)
    };
    if wrapper == 0 {
        return Ok(FAILURE);
    }
    let backing = c21_backing(wrapper, row, &spec)?;
    with_startup_row180_ph_g2(|_, _, _, _, bank| {
        ensure!(
            !bank.images.contains_key(&slot),
            "G2 C21 duplicate planner publication"
        );
        c21_publish(g.image, row, backing, lease)?;
        bank.generation += 1;
        bank.images.insert(slot, (backing, bank.generation));
        Ok(())
    })?
    .context("G2 C21 renderer lost before publication")?;
    g.set_rax(wrapper);
    Ok(NATIVE)
}

fn c21_alias(g: Guest, row: &KeyedCut, alias: usize) -> Result<u32> {
    if !g.ancestry(&[sv_core::sym!("Row180NamedScopesRow180NamedScopesSite74")]) {
        return Ok(STOCK);
    }
    let off = c21_offset(g, row)?;
    // Stock creates the real transient *CPU planner* alias on successful roots.
    // Its color helper dereferences RDI unconditionally, unlike the depth call
    // (whose stock failure goes through INT41). No alias can exist for null.
    if g.rdi() == 0
        && g.rsi() == 0
        && read::<usize>(g.pe(row.cell + off)) == 0
        && read::<usize>(g.pe(alias + off)) == 0
    {
        return Ok(FAILURE);
    }
    Ok(STOCK)
}

static BB_BANK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2BbBank0BF2AF40"));
static BB_CAPACITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2BbCapacity0BF2AF84"));

struct BillboardSelection {
    context: usize,
    lane: usize,
    selector_state: u32,
    supplemental: Option<BufferRange>,
}

struct BufferRange {
    root: Arc<OwnedBuffer>,
    info: vk::DescriptorBufferInfo,
}
struct BillboardBank {
    shell: usize,
    _generation: u64,
    count: u32,
    roots: Option<[Arc<OwnedBuffer>; 3]>,
    aliases: Option<[BufferRange; 3]>,
    selections: [Option<BillboardSelection>; 2],
}
impl BillboardBank {
    fn publish_aliases(&mut self) {
        if let Some(roots) = &self.roots {
            self.aliases = Some(roots.each_ref().map(|root| {
                BufferRange {
                    root: root.clone(),
                    info: vk::DescriptorBufferInfo::default()
                        .buffer(root.handle())
                        .offset(0)
                        .range(self.count as u64 * 8),
                }
            }));
        }
    }
    fn retire(mut self) {
        // No nonempty submission consumes this bank yet. Once lowered, that
        // submission must retain the selected alias Arc to its completion.
        self.selections = [None, None];
        self.aliases = None;
        self.roots = None;
    }
}

fn assert_cold_billboard(shell: usize) -> Result<()> {
    ensure!(
        shell != 0
            && shell % 8 == 0
            && [0, 8, 0x10, 0x58, 0x60, 0x68, 0x70]
                .into_iter()
                .all(|off| read::<usize>(shell + off) == 0),
        "G2 C28 shell GPU slots not cold"
    );
    Ok(())
}

fn allocate_billboard(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    count: u32,
) -> Result<Option<[Arc<OwnedBuffer>; 3]>> {
    if count == 0 {
        return Ok(None);
    }
    let range = count as u64 * 8;
    let max_range = unsafe { instance.get_physical_device_properties(physical) }
        .limits
        .max_storage_buffer_range as u64;
    ensure!(
        range <= max_range,
        "G2 C28 storage range exceeds Vulkan limit"
    );
    let mem = unsafe { instance.get_physical_device_memory_properties(physical) };
    let alloc = || unsafe {
        OwnedBuffer::allocate(
            device,
            &mem,
            range,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )
        .map(Arc::new)
    };
    Ok(Some([alloc()?, alloc()?, alloc()?]))
}

fn billboard_inline(
    g: Guest,
    site: usize,
    bank: &mut G2Owners,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
) -> Result<Option<u32>> {
    let read_shell = || read::<usize>(g.pe(*BB_BANK));
    let slot = (g.image, *BB_BANK);
    let status = match site {
        value if value == sv_core::sym!("Row180PhG2InlineAnchor103") => {
            if !g.ancestry(&[
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn035099E3"),
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
            ]) {
                return Ok(Some(STOCK));
            }
            let shell = read_shell();
            ensure!(
                shell == g.rbx && !bank.billboards.contains_key(&slot),
                "G2 C28 wrong or duplicate shell"
            );
            assert_cold_billboard(shell)?;
            let count = read::<u32>(g.pe(*BB_CAPACITY)).wrapping_add(1) & !1;
            let roots = match allocate_billboard(instance, physical, device, count) {
                Ok(result) => result,
                Err(error) if is_allocation_failure(&error) => {
                    eprintln!("SkylineVice row 180 G2: C28 roots failed: {error:#}");
                    None // Original shell fields stay null and subsequent TLS path still runs.
                }
                Err(error) => return Err(error),
            };
            bank.generation += 1;
            bank.billboards.insert(
                slot,
                BillboardBank {
                    shell,
                    _generation: bank.generation,
                    count,
                    roots,
                    aliases: None,
                    selections: [None, None],
                },
            );
            // Exactly the CPU write at 025D33DE. The original 025D3490+
            // initializes +40..+4B and writes +4C/+50, then checks TLS again.
            write(shell + 0x54, 0u32);
            NATIVE
        }
        value if value == sv_core::sym!("Row180PhG2InlineAnchor105") => {
            if !g.ancestry(&[
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn035099E3"),
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
            ]) {
                return Ok(Some(STOCK));
            }
            let Some(owner) = bank.billboards.get_mut(&slot) else {
                return Ok(Some(STOCK));
            };
            ensure!(
                owner.shell == g.rbx && owner.shell == read_shell(),
                "G2 C28 alias owner changed"
            );
            assert_cold_billboard(owner.shell)?;
            owner.publish_aliases();
            NATIVE
        }
        value if value == sv_core::sym!("Row180PhG2InlineAnchor113") => {
            if !g.ancestry(&[sv_core::sym!("DefaultReadersEmitReaderSite10")]) {
                return Ok(Some(STOCK));
            }
            let Some(root) = bank.roots.get_mut(&(
                g.image,
                sv_core::sym!("Row180PhG2BillboardSupplementalIndexRoot0BF2AF10"),
                0,
            )) else {
                return Ok(Some(STOCK));
            };
            let caller = read::<usize>(g.frame);
            let destination = g.rsi();
            let source = g.rdx();
            ensure!(
                caller != 0 && destination == caller - 0x60 && source == caller - 0xa0,
                "G2 C28 refresh descriptor frame changed"
            );
            let bytes = 0x5000usize;
            let payload = read::<usize>(source + 8);
            ensure!(
                root._count == 0x1400
                    && root._stride == 4
                    && read::<usize>(root.guest) == 0
                    && read::<u32>(destination) == 0
                    && read::<usize>(destination + 8) == 0
                    && read::<usize>(destination + 0x10) == 0
                    && read::<usize>(destination + 0x18) == usize::MAX
                    && read::<u32>(source) == 1
                    && read::<usize>(source + 0x10) == bytes
                    && read::<usize>(source + 0x18) == 0
                    && (payload
                        == g.pe(sv_core::sym!("Row180PhG2BillboardIndexSeedPayload0BF20EF0"))
                        || payload
                            == g.pe(sv_core::sym!("Row180PhG2BillboardIndexSeedPayload0BF25EF0"))),
                "G2 C28 refresh source or destination shape changed"
            );
            let bytes = unsafe { std::slice::from_raw_parts(payload as *const u8, bytes) };
            root._upload_value = bank
                .uploader
                .as_mut()
                .context("missing G2 C28 uploader")?
                .refresh(root._buffer.clone(), bytes)?;
            NATIVE
        }
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor97") => {
            if let Some(owner) = bank.billboards.get(&slot) {
                ensure!(owner.shell == read_shell(), "G2 C28 teardown owner changed");
                assert_cold_billboard(owner.shell)?;
                bank.billboards.remove(&slot).unwrap().retire();
            }
            STOCK
        }
        value
            if [
                sv_core::sym!("SelectFrameFeedbackMappedRoot"),
                sv_core::sym!("Row180PhG2InlineAnchor109"),
                sv_core::sym!("Row180PhG2InlineAnchor115"),
                sv_core::sym!("Row180PhG2InlineAnchor111"),
            ]
            .contains(&value) =>
        {
            let shell = if [
                sv_core::sym!("Row180PhG2InlineAnchor115"),
                sv_core::sym!("Row180PhG2InlineAnchor111"),
            ]
            .contains(&site)
            {
                g.rsi()
            } else {
                g.rdi()
            };
            let Some(owner) = bank
                .billboards
                .get_mut(&slot)
                .filter(|owner| owner.shell == shell)
            else {
                return Ok(Some(STOCK));
            };
            ensure!(
                read_shell() == shell && g.rdx() < 3,
                "G2 C28 stale shell or selector"
            );
            if site == sv_core::sym!("SelectFrameFeedbackMappedRoot") {
                if !g.ancestry(&[sv_core::sym!(
                    "Row180PhG2StreamingFeedbackInitReturn0134F789"
                )]) {
                    return Ok(Some(TRAP));
                }
                // No GPU producer has written a range; there is no completed
                // CPU-readable payload. Preserve the stock selector and return
                // its existing false/no-copy continuation.
                NATIVE
            } else if site == sv_core::sym!("Row180PhG2InlineAnchor115") {
                // Actual GPU work: nonzero admitted dispatch count at 024A257E
                // and nonzero semantic at 024A25E7. Never use AF70 as this
                // gate: 03DD340D publishes hash-table capacity there.
                TRAP
            } else {
                // These two state setup paths can run before nonempty work.
                // Keep the command context, original ring selection and exact
                // backing range in native state, not the console cache.
                let lane = g.rdx();
                let supplemental = if site == sv_core::sym!("Row180PhG2InlineAnchor111") {
                    bank.roots
                        .get(&(
                            g.image,
                            sv_core::sym!("Row180PhG2BillboardSupplementalVertexRoot0BF2AF00"),
                            0,
                        ))
                        .map(|root| BufferRange {
                            root: root._buffer.clone(),
                            info: vk::DescriptorBufferInfo::default()
                                .buffer(root._buffer.handle())
                                .offset(0)
                                .range(u64::from(root._count) * u64::from(root._stride)),
                        })
                } else {
                    None
                };
                if let Some(aliases) = &owner.aliases {
                    let alias = &aliases[lane];
                    ensure!(
                        alias.info.buffer == alias.root.handle()
                            && alias.info.range == owner.count as u64 * 8,
                        "G2 C28 stale alias range"
                    );
                }
                owner.selections[usize::from(site == sv_core::sym!("Row180PhG2InlineAnchor111"))] =
                    Some(BillboardSelection {
                        context: g.rbx,
                        lane,
                        selector_state: read(shell + 0x50),
                        supplemental,
                    });
                NATIVE
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(status))
}

struct BillboardLayout {
    bytes: [u8; 0x140],
    logical: u32,
    streams: Vec<BillboardStream>,
}
struct BillboardStream {
    _selector: usize,
    _format_code: u8,
    offset: u32,
    _stride: u32,
    bytes: u32,
}

fn billboard_layout(g: Guest, layout: usize, logical: u32) -> Result<BillboardLayout> {
    let bytes = read::<[u8; 0x140]>(layout);
    let prefix = read::<u32>(layout);
    let flags = read::<u32>(layout + 0x138);
    let mut streams = Vec::new();
    if flags & 1 == 0 {
        let stride = (flags >> 2) & 0xff;
        streams.push(BillboardStream {
            _selector: 0,
            _format_code: 0,
            offset: prefix,
            _stride: stride,
            bytes: logical * stride,
        });
    } else {
        let mut offset = prefix;
        for (selector, &format) in bytes[0x104..0x138].iter().enumerate() {
            if (format as i8) <= 0 {
                continue;
            }
            let stride = read::<u32>(
                g.pe(sv_core::sym!("RetailEngineSelectorStrideBits")) + 4 * (format as usize - 1),
            ) >> 3;
            let bytes = (stride * logical + 3) & !3;
            streams.push(BillboardStream {
                _selector: selector,
                _format_code: format,
                offset,
                _stride: stride,
                bytes,
            });
            offset += bytes;
        }
    }
    Ok(BillboardLayout {
        bytes,
        logical,
        streams,
    })
}

fn finalize_billboard(g: Guest, cell: usize, bank: &mut G2Owners) -> Result<u32> {
    let k = (g.image, cell);
    let vertex = bank.roots.get(&(g.image, cell, 0));
    let index = bank.roots.get(&(g.image, cell, 1));
    let Some(vertex) = vertex else {
        // On stock vertex allocation failure the finalizer returns immediately
        // on null shell+8, regardless of the index result.
        return Ok(STOCK);
    };
    let shell = g.rdi();
    ensure!(
        shell != 0
            && shell == read::<usize>(g.pe(cell))
            && vertex.guest == shell + 8
            && [8, 0x10, 0x20, 0x28]
                .iter()
                .all(|&off| read::<usize>(shell + off) == 0),
        "G2 C28 mixed vertex/fetch records"
    );
    if let Some(index) = index {
        ensure!(index.guest == shell + 0x10, "G2 C28 mixed index owner");
    }
    let layout = bank
        .layouts
        .get(&k)
        .context("G2 C28 no original packed layout")?;
    let limit = vertex._count * vertex._stride;
    ensure!(
        layout.logical == if cell == *BB4 { 4 } else { 32 }
            && layout
                .streams
                .iter()
                .all(|stream| stream.offset + stream.bytes <= limit),
        "G2 C28 vertex fetch range exceeds upload"
    );
    // Native draws consume the immutable vertex fetch recipe rather than
    // compiling Sony fetch programs / additional split-regime console streams.
    // No dispatch is implied: the draw callsites remain guarded.
    bank.finalized.insert(k, vertex._generation);
    let decoded = decode_billboard_blas(g.image, cell, bank);
    bank.blas.insert(k, decoded);
    Ok(NATIVE)
}

/// Engine-meaning decode of the finalized shell: the position stream of the
/// original packed layout and the 16-bit index lane become canonical BLAS
/// input. A decoder refusal is stored, not raised, so it only stops the RT
/// consumer (06401496), never the raster finalizer.
fn decode_billboard_blas(
    image: usize,
    cell: usize,
    bank: &G2Owners,
) -> std::result::Result<BillboardBlasInput, String> {
    let k = (image, cell);
    let run = || -> Result<BillboardBlasInput> {
        let layout = bank.layouts.get(&k).context("no packed layout")?;
        let vertex = bank.roots.get(&(image, cell, 0)).context("no vertex root")?;
        let index = bank.roots.get(&(image, cell, 1)).context("no index root")?;
        let vbytes = vertex.cpu.as_deref().context("vertex bytes not retained")?;
        let ibytes = index.cpu.as_deref().context("index bytes not retained")?;
        let flags = u32::from_le_bytes(layout.bytes[0x138..0x13c].try_into()?);
        let stream = if flags & 1 == 0 {
            let s = layout.streams.first().context("packed layout has no stream")?;
            PositionStream { format: 0, offset: s.offset as usize, stride: s._stride as usize }
        } else {
            let s = layout
                .streams
                .iter()
                .find(|s| s._selector == 0)
                .context("split layout has no slot-0 position stream")?;
            PositionStream {
                format: s._format_code,
                offset: s.offset as usize,
                stride: s._stride as usize,
            }
        };
        let (logical, indices) = if cell == *BB4 { (4, 6) } else { (32, 48) };
        billboard_blas::build(vertex._generation, vbytes, ibytes, stream, logical, indices)
    };
    run().map_err(|e| format!("{e:#}"))
}

fn billboard_geometry_edge(g: Guest, site: usize, bank: &G2Owners) -> Result<Option<u32>> {
    let (shell, role) = match site {
        value if value == sv_core::sym!("EmitBillboardMaterialModePacket") => {
            (g.rdi(), "material packet")
        }
        value if value == sv_core::sym!("EmitBillboardMeshDraw") => (g.rdi(), "mesh draw"),
        value if value == sv_core::sym!("ReadBillboard32BlasGeometryChildren") => {
            (g.rdx(), "BLAS geometry input")
        }
        _ => return Ok(None),
    };
    if shell == 0 {
        return Ok(Some(STOCK));
    }
    let cells: &[usize] = if site == sv_core::sym!("ReadBillboard32BlasGeometryChildren") {
        &[*BB32]
    } else {
        &[*BB32, *BB4]
    };
    for &cell in cells {
        for (lane, offset) in [(0, 8), (1, 0x10)] {
            let Some(root) = bank.roots.get(&(g.image, cell, lane)) else {
                continue;
            };
            if shell.checked_add(offset) != Some(root.guest) {
                continue;
            }
            ensure!(
                read::<usize>(g.pe(cell)) == shell && read::<usize>(root.guest) == 0,
                "G2 {role} at {site:#x} has a stale or mixed geometry owner for {cell:#x}"
            );
            let blas = if site == sv_core::sym!("ReadBillboard32BlasGeometryChildren") {
                match bank.billboard_blas_input(g.image, cell) {
                    Ok(input) => format!(
                        "; native BLAS input ready ({} positions, {} triangles, generation {}), \
                         RT scene registry not wired at 064019E5",
                        input.positions.len(),
                        input.triangles.len(),
                        input.generation
                    ),
                    Err(why) => format!("; {why:#}"),
                }
            } else {
                String::new()
            };
            anyhow::bail!(
                "G2 {role} at {site:#x} needs a native consumer{blas}: shell {shell:#x}, cell {cell:#x}, \
                 ctx/caller RBX {:#x}, RSI {:#x}, RDX {:#x}, RCX {:#x}, R8 {:#x}, generation {}",
                g.rbx, g.rsi(), g.rdx(), g.rcx(), g.r8(), root._generation,
            );
        }
    }
    Ok(Some(STOCK))
}

fn edge(g: Guest, site: usize, bank: &mut G2Owners) -> Result<Option<u32>> {
    if let Some(result) = billboard_geometry_edge(g, site, bank)? {
        return Ok(Some(result));
    }
    if site == sv_core::sym!("Row180PhG2Retire") {
        // 064E1AD7/064E1B05 read the companion cells next, and stock sees null
        // there (the destructor 00C95770 tests RDI). Retire both before that.
        for cell in [
            sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF0"),
            sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF8"),
        ] {
            if let Some(owner) = bank.roots.get(&(g.image, cell, 0)) {
                ensure!(
                    read::<usize>(owner.guest) == 0,
                    "G2 C14 companion slot overwritten"
                );
            }
            bank.roots.remove(&(g.image, cell, 0));
        }
    }
    let (cell, lane, retire) = match site {
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor42") => (*MESH864, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor43") => (*MESH864, 1, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor44") => (*MESH864, 0, false),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor45") => (*MESH864, 1, false),
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor46"),
                sv_core::sym!("Row180PhG2ReadersAnchor48"),
            ]
            .contains(&value) =>
        {
            (
                sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF0"),
                0,
                false,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor47"),
                sv_core::sym!("Row180PhG2ReadersAnchor49"),
            ]
            .contains(&value) =>
        {
            (
                sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF8"),
                0,
                false,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor50"),
                sv_core::sym!("Row180PhG2ReadersAnchor51"),
            ]
            .contains(&value) =>
        {
            (
                sv_core::sym!("Row180PhG2BillboardStructuredRoot0BF2B158"),
                0,
                false,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor90"),
                sv_core::sym!("Row180PhG2ReadersAnchor91"),
            ]
            .contains(&value) =>
        {
            (
                sv_core::sym!("Row180PhG2BillboardStructuredRoot0BF2B158"),
                0,
                true,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor52"),
                sv_core::sym!("Row180PhG2ReadersAnchor53"),
                sv_core::sym!("Row180PhG2ReadersAnchor54"),
                sv_core::sym!("Row180PhG2ReadersAnchor55"),
                sv_core::sym!("Row180PhG2ReadersAnchor56"),
                sv_core::sym!("Row180PhG2ReadersAnchor57"),
                sv_core::sym!("Row180PhG2ReadersAnchor60"),
                sv_core::sym!("Row180PhG2ReadersAnchor61"),
                sv_core::sym!("Row180PhG2ReadersAnchor63"),
                sv_core::sym!("Row180PhG2ReadersAnchor64"),
            ]
            .contains(&value) =>
        {
            (*BOX, 0, false)
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor58"),
                sv_core::sym!("Row180PhG2ReadersAnchor59"),
                sv_core::sym!("Row180PhG2ReadersAnchor62"),
            ]
            .contains(&value) =>
        {
            (*QUAD, 0, false)
        }
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor65") => (*BOX, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor66") => (*BOX, 1, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor67") => (*QUAD, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor68") => (*QUAD, 1, true),
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor69"),
                sv_core::sym!("Row180PhG2ReadersAnchor72"),
            ]
            .contains(&value) =>
        {
            (*GENERATED, 0, false)
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor70"),
                sv_core::sym!("Row180PhG2ReadersAnchor71"),
                sv_core::sym!("Row180PhG2ReadersAnchor73"),
                sv_core::sym!("Row180PhG2ReadersAnchor74"),
            ]
            .contains(&value) =>
        {
            (*GENERATED, 1, false)
        }
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor75") => (*GENERATED, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor76") => (*GENERATED, 1, true),
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor77"),
                sv_core::sym!("Row180PhG2ReadersAnchor78"),
                sv_core::sym!("Row180PhG2ReadersAnchor79"),
                sv_core::sym!("Row180PhG2ReadersAnchor80"),
                sv_core::sym!("Row180PhG2ReadersAnchor81"),
                sv_core::sym!("Row180PhG2ReadersAnchor82"),
                sv_core::sym!("Row180PhG2ReadersAnchor83"),
                sv_core::sym!("Row180PhG2ReadersAnchor84"),
                sv_core::sym!("Row180PhG2ReadersAnchor85"),
                sv_core::sym!("Row180PhG2ReadersAnchor86"),
                sv_core::sym!("Row180PhG2ReadersAnchor87"),
                sv_core::sym!("Row180PhG2ReadersAnchor88"),
                sv_core::sym!("Row180PhG2ReadersAnchor89"),
            ]
            .contains(&value) =>
        {
            (*SEEDED, 0, false)
        }
        value if value == sv_core::sym!("Row180PhG2Retire") => (*SEEDED, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor92") => (*BB32, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor93") => (*BB4, 0, true),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor94") => (
            sv_core::sym!("Row180PhG2BillboardSupplementalVertexRoot0BF2AF00"),
            0,
            true,
        ),
        value if value == sv_core::sym!("Row180PhG2ReadersAnchor95") => (
            sv_core::sym!("Row180PhG2BillboardSupplementalIndexRoot0BF2AF10"),
            0,
            true,
        ),
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor96"),
                sv_core::sym!("Row180PhG2ReadersAnchor101"),
                sv_core::sym!("Row180PhG2ReadersAnchor102"),
            ]
            .contains(&value) =>
        {
            (
                sv_core::sym!("Row180PhG2BillboardSupplementalVertexRoot0BF2AF00"),
                0,
                false,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2ReadersAnchor98"),
                sv_core::sym!("Row180PhG2ReadersAnchor99"),
                sv_core::sym!("Row180PhG2ReadersAnchor100"),
            ]
            .contains(&value) =>
        {
            (
                sv_core::sym!("Row180PhG2BillboardSupplementalIndexRoot0BF2AF10"),
                0,
                false,
            )
        }
        _ => return Ok(None),
    };
    if [*BB4, *BB32, *QUAD, *BOX].contains(&cell) && !retire {
        return Ok(Some(
            if (0..=1).any(|lane| bank.roots.contains_key(&(g.image, cell, lane))) {
                TRAP
            } else {
                STOCK
            },
        ));
    }
    if [*BB4, *BB32].contains(&cell) && retire {
        bank.finalized.remove(&(g.image, cell));
        bank.layouts.remove(&(g.image, cell));
        bank.blas.remove(&(g.image, cell));
        for lane in 0..=1 {
            if let Some(owner) = bank.roots.get(&(g.image, cell, lane)) {
                ensure!(
                    read::<usize>(owner.guest) == 0,
                    "G2 billboard native slot overwritten"
                );
            }
        }
        for lane in 0..=1 {
            bank.roots.remove(&(g.image, cell, lane));
        }
        if let Some(upload) = &mut bank.uploader {
            upload.reap()?;
        }
        return Ok(Some(STOCK));
    }
    let key = (g.image, cell, lane);
    let Some(owner) = bank.roots.get(&key) else {
        return Ok(Some(STOCK));
    };
    ensure!(
        read::<usize>(owner.guest) == 0,
        "G2 native slot overwritten"
    );
    if [
        sv_core::sym!("Row180PhG2ReadersAnchor98"),
        sv_core::sym!("Row180PhG2ReadersAnchor99"),
        sv_core::sym!("Row180PhG2ReadersAnchor100"),
    ]
    .contains(&site)
    {
        // Optional Sony descriptor barriers test the null slot. The middle
        // load prepares a payload descriptor caught at 026AA1C, after the
        // original pending-transfer flush, before its first GPU dereference.
        return Ok(Some(STOCK));
    }
    if retire {
        bank.roots.remove(&key);
        if let Some(upload) = &mut bank.uploader {
            upload.reap()?;
        }
        Ok(Some(STOCK))
    } else {
        Ok(Some(TRAP))
    }
}

fn operate(
    g: Guest,
    site: usize,
    bank: &mut G2Owners,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    family: u32,
) -> Result<u32> {
    if let Some(status) = billboard_inline(g, site, bank, instance, physical, device)? {
        return Ok(status);
    }
    if site == sv_core::sym!("Row180PhG2InlineAnchor116") {
        return Ok(
            if bank.roots.contains_key(&(
                g.image,
                sv_core::sym!("Row180PhG2BillboardStructuredRoot0BF2B158"),
                0,
            )) {
                NATIVE
            } else {
                STOCK
            },
        );
    }
    if let Some(status) = edge(g, site, bank)? {
        return Ok(status);
    }
    let (cell, lane, offset, chain): (usize, u8, usize, &[usize]) = match site {
        value if value == sv_core::sym!("Row180PhG2Pointer9") => (
            *BOX,
            0,
            0x68,
            &[sv_core::sym!("Row180PhG2BoxInitReturn064D4628")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer10") => (
            *BOX,
            1,
            0x70,
            &[sv_core::sym!("Row180PhG2BoxInitReturn064D4628")],
        ),
        value if value == sv_core::sym!("Row180PhG2Void") => (
            *BOX,
            0,
            0,
            &[sv_core::sym!("Row180PhG2BoxInitReturn064D4628")],
        ),
        value if value == sv_core::sym!("Row180PhG2ProducersAnchor4") => (
            *QUAD,
            0,
            0x68,
            &[sv_core::sym!("Row180PhG2QuadInitReturn064D4667")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer24") => (
            *QUAD,
            1,
            0x70,
            &[sv_core::sym!("Row180PhG2QuadInitReturn064D4667")],
        ),
        value if value == sv_core::sym!("Row180PhG2Void5") => (
            *QUAD,
            0,
            0,
            &[sv_core::sym!("Row180PhG2QuadInitReturn064D4667")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer") => (
            *MESH864,
            0,
            0,
            &[sv_core::sym!("Row180PhG2MeshInitReturn064D46A3")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer2") => (
            *MESH864,
            1,
            8,
            &[sv_core::sym!("Row180PhG2MeshInitReturn064D46A3")],
        ),
        value if value == sv_core::sym!("Row180PhG2Bool") => (
            *SEEDED,
            0,
            0x18,
            &[sv_core::sym!("Row180PhG2SeededInitReturn064D6ACF")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer7") => (
            sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF0"),
            0,
            0,
            &[sv_core::sym!("Row180PhG2SeededInitReturn064D6ACF")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer8") => (
            sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF8"),
            0,
            0,
            &[sv_core::sym!("Row180PhG2SeededInitReturn064D6ACF")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer11") => (
            *GENERATED,
            0,
            0,
            &[
                sv_core::sym!("Row180PhG2GeneratedInitReturn02F34024"),
                sv_core::sym!("Row180NamedScopesRow180NamedScopesSite74"),
            ],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer12") => (
            *GENERATED,
            1,
            8,
            &[
                sv_core::sym!("Row180PhG2GeneratedInitReturn02F34024"),
                sv_core::sym!("Row180NamedScopesRow180NamedScopesSite74"),
            ],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer13") => (
            sv_core::sym!("Row180PhG2BillboardStructuredRoot0BF2B158"),
            0,
            0,
            &[sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer3") => (
            *BB32,
            0,
            8,
            &[
                sv_core::sym!("Row180PhG2Billboard32InitReturn035095C1"),
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
            ],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer4") => (
            *BB32,
            1,
            16,
            &[
                sv_core::sym!("Row180PhG2Billboard32InitReturn035095C1"),
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
            ],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer5") => (
            *BB4,
            0,
            8,
            &[
                sv_core::sym!("Row180PhG2Billboard4InitReturn035095CD"),
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
            ],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer6") => (
            *BB4,
            1,
            16,
            &[
                sv_core::sym!("Row180PhG2Billboard4InitReturn035095CD"),
                sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
            ],
        ),
        // 035095CD loads 0BF2B008 (32), 035095D9 loads 0BF2B000 (4).
        value if value == sv_core::sym!("Row180PhG2Void2") => (
            *BB32,
            0,
            0,
            &[sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C")],
        ),
        value if value == sv_core::sym!("Row180PhG2Void3") => (
            *BB4,
            0,
            0,
            &[sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer14") => (
            sv_core::sym!("Row180PhG2BillboardSupplementalIndexRoot0BF2AF10"),
            0,
            0,
            &[sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C")],
        ),
        value if value == sv_core::sym!("Row180PhG2Pointer15") => (
            sv_core::sym!("Row180PhG2BillboardSupplementalVertexRoot0BF2AF00"),
            0,
            0,
            &[sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C")],
        ),
        value if value == sv_core::sym!("Row180PhG2Void4") => (
            sv_core::sym!("Row180PhG2BbBank0BF2AF40"),
            0,
            0,
            &[sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C")],
        ),
        _ => return Ok(TRAP),
    };
    if !g.ancestry(chain) {
        return Ok(STOCK);
    }
    let any = |lane| bank.roots.contains_key(&(g.image, cell, lane));
    match site {
        value
            if [
                sv_core::sym!("Row180PhG2Void"),
                sv_core::sym!("Row180PhG2Void5"),
            ]
            .contains(&value) =>
        {
            // Legacy finalizer builds a console GPU fetch record from the
            // guest backing pointers. Both already-null roots are instead
            // represented by the native mesh recipe; CPU record copy is stock.
            if any(0) && any(1) {
                ensure!(
                    read::<usize>(g.rdi() + 0x68) == 0
                        && read::<usize>(g.rdi() + 0x70) == 0
                        && read::<usize>(g.rdi() + 0x18) == 0
                        && read::<usize>(g.rdi() + 0x28) == 0,
                    "G2 unit-mesh finalizer saw mixed stock/native state"
                );
                return Ok(NATIVE);
            }
            return Ok(if any(0) || any(1) { TRAP } else { STOCK });
        }
        value if value == sv_core::sym!("Row180PhG2Void4") => {
            ensure!(
                g.rdi() == read::<usize>(g.pe(*BB_BANK)),
                "G2 C28 wrong stock shell"
            );
            assert_cold_billboard(g.rdi())?;
            if g.rsi() != 0
                || g.rdx() != (read::<u32>(g.pe(*BB_CAPACITY)).wrapping_add(1) & !1) as usize
                || g.rcx() != 8
                || g.r8() != 1
                || g.r9() != 0
                || [g.stack(0), g.stack(1), g.stack(2), g.stack(3)] != [2, 0x2d, 0, 0]
            {
                anyhow::bail!("G2 C28 bank ABI changed");
            }
            // Replay original 025D3360 from this call. The branch-local cuts
            // retain its TLS, shell flags and CPU selector publications.
            return Ok(STOCK);
        }
        value
            if [
                sv_core::sym!("Row180PhG2Void2"),
                sv_core::sym!("Row180PhG2Void3"),
            ]
            .contains(&value) =>
        {
            return finalize_billboard(g, cell, bank);
        }
        _ => {}
    }
    let paired = match cell {
        value if [*BOX, *QUAD].contains(&value) => Some(g.pe(cell + 0x68)),
        value if [*MESH864, *GENERATED].contains(&value) => Some(g.pe(cell)),
        value if [*BB32, *BB4].contains(&value) => {
            let owner = read::<usize>(g.pe(cell));
            ensure!(
                owner != 0 && read::<usize>(g.rbx + 0x18) == owner,
                "billboard CPU shell differs"
            );
            Some(owner + 8)
        }
        _ => None,
    };
    let guest = paired.map_or_else(|| g.pe(cell + offset), |p| p + lane as usize * 8);
    let warm = paired.map_or_else(
        || read::<usize>(guest) != 0,
        |p| read::<usize>(p) != 0 || read::<usize>(p + 8) != 0,
    );
    if warm {
        ensure!(
            !any(lane) && !any(1 - lane),
            "G2 stock root replaced a native owner"
        );
        return Ok(STOCK);
    }
    let (count, stride, source, kind) = match site {
        value
            if [
                sv_core::sym!("Row180PhG2Pointer9"),
                sv_core::sym!("Row180PhG2Pointer11"),
            ]
            .contains(&value) =>
        {
            let count = if cell == *BOX { 8 } else { 145 };
            ensure!(
                g.rdi() == count && g.rsi() == 12,
                "G2 authored vertex arguments changed"
            );
            (
                count as u32,
                12,
                descriptor(g.rdx(), count * 12)?,
                Kind::Vertex,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2ProducersAnchor4"),
                sv_core::sym!("Row180PhG2Bool"),
            ]
            .contains(&value) =>
        {
            let (count, stride, mode, flags) = if cell == *QUAD {
                (4, 12, 0, 9)
            } else {
                (259, 16, 1, 0x104)
            };
            ensure!(
                g.rsi() == count
                    && g.rdx() == stride
                    && g.rcx() == mode
                    && g.r9() == flags
                    && g.stack_u32(0) == 0,
                "G2 vertex arguments changed"
            );
            if cell == *QUAD {
                ensure!(
                    g.rdi() != 0
                        && read::<usize>(g.rdi())
                            == g.pe(sv_core::sym!("Row180PhG2QuadShellVtable0A3DB270"))
                        && read::<u32>(g.rdi() + 8) == 0,
                    "G2 quad temporary shell differs"
                );
            } else {
                ensure!(
                    g.rdi() == g.pe(*SEEDED) && read::<u32>(g.rdi() + 8) == 0,
                    "G2 seeded backing is not cold"
                );
            }
            (
                count as u32,
                stride as u32,
                descriptor(g.r8(), count * stride)?,
                Kind::Vertex,
            )
        }
        value
            if [
                sv_core::sym!("Row180PhG2Pointer10"),
                sv_core::sym!("Row180PhG2Pointer24"),
                sv_core::sym!("Row180PhG2Pointer2"),
                sv_core::sym!("Row180PhG2Pointer12"),
                sv_core::sym!("Row180PhG2Pointer4"),
                sv_core::sym!("Row180PhG2Pointer6"),
            ]
            .contains(&value) =>
        {
            let count = match cell {
                value if value == *BOX => 36,
                value if [*QUAD, *BB4].contains(&value) => 6,
                value if value == *MESH864 => 864,
                value if value == *GENERATED => 858,
                _ => 48,
            };
            ensure!(g.rdi() == count, "G2 index count changed");
            let source = if cell == *GENERATED {
                descriptor(g.rsi(), count * 2)?
            } else {
                g.rsi()
            };
            (count as u32, 2, source, Kind::Index)
        }
        value
            if [
                sv_core::sym!("Row180PhG2Pointer"),
                sv_core::sym!("Row180PhG2Pointer3"),
                sv_core::sym!("Row180PhG2Pointer5"),
            ]
            .contains(&value) =>
        {
            let (logical, layout_off) = match cell {
                value if value == *MESH864 => (864, 0x714),
                value if value == *BB32 => (32, 0x54),
                _ => (4, 0x30),
            };
            let source = match cell {
                value if value == *MESH864 => read(g.rbx + 0x38),
                value if value == *BB32 => read(g.rbx + 0x10),
                _ => g.rdx(),
            };
            ensure!(
                g.rdi() == logical as usize && g.rsi() == g.rbx + layout_off && g.rdx() == source,
                "G2 generated geometry arguments changed"
            );
            (packed_span(g, g.rsi(), logical)?, 4, source, Kind::Vertex)
        }
        value
            if [
                sv_core::sym!("Row180PhG2Pointer7"),
                sv_core::sym!("Row180PhG2Pointer8"),
            ]
            .contains(&value) =>
        {
            let (count, stride, source) = c14_companion(g, site, || {
                bank.roots.contains_key(&(
                    g.image,
                    sv_core::sym!("Row180PhG2SeededCompanionRoot0BF1FBF0"),
                    0,
                ))
            })?;
            (count, stride, source, Kind::Storage)
        }
        value
            if [
                sv_core::sym!("Row180PhG2Pointer13"),
                sv_core::sym!("Row180PhG2Pointer14"),
                sv_core::sym!("Row180PhG2Pointer15"),
            ]
            .contains(&value) =>
        {
            let (stride, mode, usage) = match site {
                value if value == sv_core::sym!("Row180PhG2Pointer13") => (4, 0, 8),
                value if value == sv_core::sym!("Row180PhG2Pointer14") => (4, 1, 0x108),
                _ => (64, 1, 0x108),
            };
            let count = u32::try_from(g.rdi())?;
            ensure!(
                g.rsi() == stride
                    && g.rdx() == mode
                    && g.r8() == usage
                    && g.r9() == 0
                    && g.stack(0) == 0x2d
                    && g.stack(1) == 0
                    && g.stack(2) == 0,
                "G2 billboard stream arguments changed"
            );
            ensure!(
                match site {
                    value if value == sv_core::sym!("Row180PhG2Pointer14") => count == 0x1400,
                    value if value == sv_core::sym!("Row180PhG2Pointer15") => count == 0x400,
                    _ => count > 0,
                },
                "G2 billboard stream count differs"
            );
            (
                count,
                stride as u32,
                descriptor(g.rcx(), span(count, stride as u32)?)?,
                Kind::Storage,
            )
        }
        _ => return Ok(TRAP),
    };
    let layout = match site {
        value
            if [
                sv_core::sym!("Row180PhG2Pointer3"),
                sv_core::sym!("Row180PhG2Pointer5"),
            ]
            .contains(&value) =>
        {
            Some(billboard_layout(
                g,
                g.rsi(),
                if cell == *BB4 { 4 } else { 32 },
            )?)
        }
        _ => None,
    };
    let status = bank.publish(
        g.image,
        Recipe {
            cell,
            lane,
            guest,
            source,
            count,
            stride,
            kind,
        },
        instance,
        physical,
        device,
        family,
    )?;
    if status == NATIVE {
        if let Some(layout) = layout {
            bank.layouts.insert((g.image, cell), layout);
        }
    }
    Ok(status)
}

/// # Safety
/// Installed only at checked retail instruction boundaries. `spill` is the
/// shared detour snapshot, `frame` is retail RBP and `rbx` is retail RBX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g2(
    image: usize,
    site: usize,
    frame: usize,
    spill: usize,
    rbx: usize,
    r15: usize,
) -> u32 {
    effect_bridge_result("row 180 post-hair G2", || {
        ensure!(image != 0 && spill != 0, "missing G2 call snapshot");
        let g = Guest {
            image,
            frame,
            spill,
            rbx,
            r15,
        };
        for row in C21.iter() {
            if row.site == site {
                return c21_target(g, row);
            }
            if let Some((at, alias)) = row.alias {
                if at == site {
                    return c21_alias(g, row, alias);
                }
            }
        }
        with_startup_row180_ph_g2(|instance, physical, device, family, owners| {
            operate(g, site, owners, instance, physical, device, family)
        })?
        .context("no renderer for G2 interception")
    })
    .unwrap_or(TRAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c14_companion_reads_original_frame_seed() -> Result<()> {
        // Synthetic 02C21100 frame: S = frame_base, descriptor at S+0x518.
        let mut big = vec![0u8; 0x2200];
        let b = (big.as_mut_ptr() as usize + 0x1f) & !0x1f;
        let s = b;
        let frame = s + 0x1560 + 0x20;
        assert_eq!(((frame - 0x20) & !0x1f) - 0x1560, s);
        let lead = b - big.as_ptr() as usize;
        for (i, x) in big[lead + 0x40..][..0x440].iter_mut().enumerate() {
            *x = i as u8 ^ 0x5a;
        }
        let desc = s + 0x518;
        unsafe {
            ((desc) as *mut usize).write_unaligned(s + 0x40);
            ((desc + 8) as *mut usize).write_unaligned(0x440);
        }
        let mut spill = vec![0u8; 0x100 + 24 * 8];
        let sp = spill.as_mut_ptr() as usize;
        let put = |off: usize, v: usize| unsafe { ((sp + off) as *mut usize).write_unaligned(v) };
        put(32, 8);
        put(40, 0x88);
        put(48, 1);
        put(56, desc);
        put(24, 0x108);
        put(16, 0);
        put(0xd0, 0x2d);
        let g = Guest {
            image: 0,
            frame,
            spill: sp,
            rbx: 0,
            r15: 0,
        };
        let (count, stride, src) = c14_companion(g, sv_core::sym!("Row180PhG2Pointer8"), || true)?;
        assert_eq!((count, stride, src), (8, 136, s + 0x40));
        assert!(c14_companion(g, sv_core::sym!("Row180PhG2Pointer8"), || false).is_err());
        // Wrong frame (seed not the frame local) is refused.
        unsafe { (desc as *mut usize).write_unaligned(s + 0x41) };
        assert!(c14_companion(g, sv_core::sym!("Row180PhG2Pointer8"), || true).is_err());
        Ok(())
    }

    fn device_c21(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<()> {
        use crate::startup_output::startup_transient_transition::acquire_transient_texture;
        let mut fake = vec![0u8; sv_core::sym!("RetailTransientRendererMode") + PE + 1];
        fake[(sv_core::sym!("RetailTransientRendererMode") + 0x10000)] = 1;
        let image = fake.as_mut_ptr().addr();
        let mut frame = [0u64; 32];
        let f = frame.as_mut_ptr().addr() + 0x80;
        let mut regs = [0usize; 32];
        let mut id = 1u16;
        let mut live = Vec::new();
        for row in C21.iter() {
            for i in 0..if matches!(row.extent, Pyramid) { 5 } else { 1 } {
                let desc = f - if matches!(row.extent, Pyramid) {
                    0x6c
                } else {
                    0x5e
                };
                let shift = if matches!(row.extent, Pyramid) {
                    i + 1
                } else {
                    0
                };
                let (w, h) = if matches!(row.extent, Shared) {
                    (96u16, 64u16)
                } else {
                    (128u16, 96u16)
                };
                let (w, h) = (w >> shift, h >> shift);
                write(f - 0x7c, 96i32);
                write(f - 0x78, 64i32);
                write(f - 0x74, 128i32);
                write(f - 0x70, 96i32);
                write(desc, w);
                write(desc + 2, h);
                write(desc + 4, [1u8, 0, 1, row.format, 0xff, 0, 1]);
                write(desc + 11, row.options);
                regs[4] = row.key as usize;
                regs[6] = desc;
                regs[7] = f - 0x50;
                regs[3] = if row.flags == 0x148 { 0x100 } else { 1 };
                regs[26] = row.flags as usize;
                let guest = Guest {
                    image,
                    frame: f,
                    spill: regs.as_mut_ptr().addr(),
                    rbx: 0,
                    r15: i * 8,
                };
                let spec = c21_recipe(guest, row, c21_offset(guest, row)?)?;
                assert_eq!(
                    (spec.extent.width, spec.extent.height),
                    (w as u32, h as u32)
                );
                write(desc + 7, 0u8);
                assert!(c21_recipe(guest, row, i * 8).is_err());
                let mut wrapper = [0usize; 3];
                let wrapper_ptr = wrapper.as_mut_ptr().addr();
                let mut backing = Box::new([0usize; 12]);
                let backing_ptr = backing.as_mut_ptr().addr();
                let mut node = Box::new([0usize; 6]);
                let node_ptr = node.as_mut_ptr().addr();
                write(wrapper_ptr + 8, backing_ptr);
                write(wrapper_ptr + 0x13, row.format);
                write(backing_ptr + 0x10, [0x0981u16, id]);
                write(backing_ptr + 0x30, node_ptr + 0x18);
                write(backing_ptr + 0x38, [w, h, 1]);
                write(backing_ptr + 0x3e, [1u8, row.format]);
                write(node_ptr + 0x10, backing_ptr);
                write(node_ptr + 0x18, 2usize);
                write(node_ptr + 0x20, row.key & 0xffff);
                write(node_ptr + 0x24, (row.key >> 16) + 1);
                assert!(c21_backing(wrapper_ptr, row, &spec).is_err());
                write(node_ptr + 0x24, row.key >> 16);
                assert_eq!(c21_backing(wrapper_ptr, row, &spec)?, backing_ptr);
                let lease = build_c21(instance, physical, device, spec)?;
                let image_handle = lease.texture.image();
                c21_publish(image, row, backing_ptr, lease)?;
                let tex = unsafe {
                    acquire_transient_texture(image as *const u8, backing_ptr, row.key as u16)?
                };
                assert_eq!(tex.id, id);
                assert_eq!(tex.image, image_handle);
                assert!(tex.views.attachment.is_some() && tex.views.sampled.is_some());
                assert_eq!(tex.views.storage.is_some(), row.flags & 0x80 != 0);
                live.push((backing, node));
                id += 1;
            }
        }
        assert_eq!(live.len(), 22);
        for (mut backing, _) in live {
            let ptr = backing.as_mut_ptr().addr();
            retire_transient_texture(image as *const u8, ptr)?;
            assert!(unsafe { acquire_transient_texture(image as *const u8, ptr, 0x83) }.is_err());
        }
        println!("G2 C21: 22 device images, planner ranges, views and retirement");
        Ok(())
    }

    fn device_c28(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        family: u32,
    ) -> Result<()> {
        let mut fake = vec![0u8; PE + *BB32 + 0x1000];
        let image = fake.as_mut_ptr().addr();
        let mut frame = [0usize; 2];
        let outer = [
            0usize,
            image + PE + sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"),
        ];
        let mut regs = [0usize; 32];
        let mut shell = [0usize; 0x78 / 8];
        let shell_ptr = shell.as_mut_ptr().addr();
        let g = Guest {
            image,
            frame: frame.as_mut_ptr().addr(),
            spill: regs.as_mut_ptr().addr(),
            rbx: shell_ptr,
            r15: 0,
        };
        let mut bank = G2Owners::default();
        let run = |g, site, bank: &mut G2Owners| {
            operate(g, site, bank, instance, physical, device, family)
        };
        write(g.pe(*BB_BANK), shell_ptr);
        write(g.pe(*BB_CAPACITY), 127u32);
        regs[4] = shell_ptr;
        regs[6] = 128;
        regs[7] = 8;
        regs[3] = 1;
        regs[26..30].copy_from_slice(&[2, 0x2d, 0, 0]);
        frame[1] = outer[1];
        assert_eq!(run(g, sv_core::sym!("Row180PhG2Void4"), &mut bank)?, STOCK);
        regs[6] -= 1;
        assert!(run(g, sv_core::sym!("Row180PhG2Void4"), &mut bank).is_err());
        frame[0] = outer.as_ptr().addr();
        frame[1] = g.pe(sv_core::sym!(
            "Row180PhG2WrongBillboardReturnFixture035099E2"
        ));
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor103"), &mut bank)?,
            STOCK
        );
        frame[1] = g.pe(sv_core::sym!("Row180PhG2BillboardIndexInitReturn035099E3"));
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor103"), &mut bank)?,
            NATIVE
        );
        assert_cold_billboard(shell_ptr)?;
        let owner = &bank.billboards[&(image, *BB_BANK)];
        assert_eq!(owner.count, 128);
        assert!(owner.roots.is_some() && owner.aliases.is_none());
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor105"), &mut bank)?,
            NATIVE
        );
        assert_cold_billboard(shell_ptr)?;
        let owner = &bank.billboards[&(image, *BB_BANK)];
        for (alias, root) in owner
            .aliases
            .as_ref()
            .unwrap()
            .iter()
            .zip(owner.roots.as_ref().unwrap())
        {
            assert!(Arc::ptr_eq(&alias.root, root));
            assert_eq!(alias.info.range, 1024);
        }
        // Independent buffers, not three views of one lane.
        let roots = owner.roots.as_ref().unwrap();
        assert_ne!(roots[0].handle(), roots[1].handle());
        assert_ne!(roots[1].handle(), roots[2].handle());
        assert_ne!(roots[2].handle(), roots[0].handle());
        frame[1] = g.pe(sv_core::sym!(
            "Row180PhG2StreamingFeedbackInitReturn0134F789"
        ));
        regs[6] = 2;
        assert_eq!(
            run(g, sv_core::sym!("SelectFrameFeedbackMappedRoot"), &mut bank)?,
            NATIVE
        );
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor109"), &mut bank)?,
            NATIVE
        );
        regs[5] = shell_ptr;
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor111"), &mut bank)?,
            NATIVE
        );
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor115"), &mut bank)?,
            TRAP
        );
        // Allocated hash capacity is not proof of nonempty frame work.
        write(g.pe(sv_core::sym!("Row180PhG2DeviceC28Cell0BF2AF70")), 8u32);
        write(shell_ptr + 0x50, 0x80000022u32);
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor109"), &mut bank)?,
            NATIVE
        );
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2InlineAnchor111"), &mut bank)?,
            NATIVE
        );
        let owner = &bank.billboards[&(image, *BB_BANK)];
        for selection in &owner.selections {
            let selection = selection.as_ref().unwrap();
            assert_eq!(
                (selection.context, selection.lane, selection.selector_state),
                (g.rbx, 2, 0x80000022)
            );
            assert!(selection.supplemental.is_none());
        }
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2ReadersAnchor97"), &mut bank)?,
            STOCK
        );
        assert!(bank.billboards.is_empty());
        let mut mesh = [0usize; 0x200 / 8];
        let mesh_ptr = mesh.as_mut_ptr().addr();
        let mut owned_shell = [0usize; 0x48 / 8];
        let owned_shell_ptr = owned_shell.as_mut_ptr().addr();
        let xy = [0x55u8; 64];
        let indices = [0, 1, 2, 0, 2, 3u16];
        write(g.pe(*BB4), owned_shell_ptr);
        write(mesh_ptr + 0x18, owned_shell_ptr);
        write(mesh_ptr + 0x30 + 0x138, 16u32 << 2);
        frame[1] = g.pe(sv_core::sym!("Row180PhG2Billboard4InitReturn035095CD"));
        regs[4] = 4;
        regs[5] = mesh_ptr + 0x30;
        regs[6] = xy.as_ptr().addr();
        let mesh_guest = Guest { rbx: mesh_ptr, ..g };
        assert_eq!(
            run(mesh_guest, sv_core::sym!("Row180PhG2Pointer5"), &mut bank)?,
            NATIVE
        );
        regs[4] = 6;
        regs[5] = indices.as_ptr().addr();
        assert_eq!(
            run(mesh_guest, sv_core::sym!("Row180PhG2Pointer6"), &mut bank)?,
            NATIVE
        );
        frame[1] = outer[1];
        regs[4] = owned_shell_ptr;
        assert_eq!(run(g, sv_core::sym!("Row180PhG2Void3"), &mut bank)?, NATIVE);
        assert_eq!(bank.layouts[&(image, *BB4)].streams[0].bytes, 64);
        assert_eq!(
            bank.finalized[&(image, *BB4)],
            bank.roots[&(image, *BB4, 0)]._generation
        );
        assert_eq!(owned_shell, [0; 9]);
        assert_eq!(
            run(g, sv_core::sym!("Row180PhG2ReadersAnchor93"), &mut bank)?,
            STOCK
        );
        assert!(bank.layouts.is_empty() && bank.finalized.is_empty());
        bank.clear();
        std::hint::black_box((&frame, &regs, &mesh));
        println!(
            "G2 C28: three exact typed ranges, TLS cuts, empty/readback and guarded nonempty paths, finalizer and retirement"
        );
        Ok(())
    }

    #[test]
    fn copies_and_retires_device_local_streams() -> Result<()> {
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let devices = instance.enumerate_physical_devices()?;
            let physical = devices
                .into_iter()
                .find(|&p| {
                    instance.get_physical_device_properties(p).device_type
                        == vk::PhysicalDeviceType::DISCRETE_GPU
                })
                .context("no discrete Vulkan GPU")?;
            let properties = instance.get_physical_device_properties(physical);
            println!(
                "G2 Vulkan GPU: {}",
                properties.device_name_as_c_str()?.to_string_lossy()
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("no graphics queue")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut v12)
                    .push_next(&mut v13),
                None,
            )?;
            let work = (|| -> Result<()> {
                let mem = instance.get_physical_device_memory_properties(physical);
                let mut bank = G2Owners::default();
                // Synthetic PE image plus stock frame and descriptor. Source
                // bytes are distinct, including the final byte in each span.
                let mut fake = vec![0u8; PE + *BB32 + 0x1000];
                let image = fake.as_mut_ptr().addr();
                let mut frame = [
                    0usize,
                    image + PE + sv_core::sym!("Row180PhG2BoxInitReturn064D4628"),
                ];
                let mut regs = [0usize; 32];
                let mut descriptor = [0usize; 5];
                let mut quad_shell = [0usize; 12];
                quad_shell[0] = image + PE + sv_core::sym!("Row180PhG2QuadShellVtable0A3DB270");
                let mut mesh = [0u64; 0x880 / 8];
                let mesh_ptr = mesh.as_mut_ptr().addr();
                let g = Guest {
                    image,
                    frame: frame.as_mut_ptr().addr(),
                    spill: regs.as_mut_ptr().addr(),
                    rbx: 0,
                    r15: 0,
                };
                let run = |g, site, bank: &mut G2Owners| {
                    operate(g, site, bank, &instance, physical, &device, family)
                };
                let mut data = BTreeMap::new();
                for (site, slot, lane, len) in [
                    (sv_core::sym!("Row180PhG2Pointer9"), *BOX, 0, 96),
                    (sv_core::sym!("Row180PhG2Pointer10"), *BOX, 1, 72),
                    (sv_core::sym!("Row180PhG2ProducersAnchor4"), *QUAD, 0, 48),
                    (sv_core::sym!("Row180PhG2Pointer24"), *QUAD, 1, 12),
                    (sv_core::sym!("Row180PhG2Pointer"), *MESH864, 0, 10464),
                    (sv_core::sym!("Row180PhG2Pointer2"), *MESH864, 1, 1728),
                    (sv_core::sym!("Row180PhG2Pointer11"), *GENERATED, 0, 1740),
                    (sv_core::sym!("Row180PhG2Pointer12"), *GENERATED, 1, 1716),
                    (sv_core::sym!("Row180PhG2Bool"), *SEEDED, 0, 4144),
                    (
                        sv_core::sym!("Row180PhG2Pointer15"),
                        sv_core::sym!("Row180PhG2BillboardSupplementalVertexRoot0BF2AF00"),
                        0,
                        65536,
                    ),
                    (
                        sv_core::sym!("Row180PhG2Pointer14"),
                        sv_core::sym!("Row180PhG2BillboardSupplementalIndexRoot0BF2AF10"),
                        0,
                        0x5000,
                    ),
                ] {
                    let bytes: Vec<u8> = (0..len).map(|i| (i * 193 + site) as u8).collect();
                    descriptor[0] = bytes.as_ptr().addr();
                    descriptor[1] = len;
                    let desc = descriptor.as_ptr().addr();
                    let mut outer = [0usize, 0];
                    frame[0] = 0;
                    regs.fill(0);
                    match site {
                        value if value == sv_core::sym!("Row180PhG2Pointer9") => {
                            regs[4] = 8;
                            regs[5] = 12;
                            regs[6] = desc;
                        }
                        value if value == sv_core::sym!("Row180PhG2Pointer10") => {
                            regs[4] = 36;
                            regs[5] = bytes.as_ptr().addr();
                        }
                        value if value == sv_core::sym!("Row180PhG2ProducersAnchor4") => {
                            frame[1] = g.pe(sv_core::sym!("Row180PhG2QuadInitReturn064D4667"));
                            regs[4] = quad_shell.as_mut_ptr().addr();
                            regs[5] = 4;
                            regs[6] = 12;
                            regs[3] = desc;
                            regs[2] = 9;
                        }
                        value if value == sv_core::sym!("Row180PhG2Pointer24") => {
                            frame[1] = g.pe(sv_core::sym!("Row180PhG2QuadInitReturn064D4667"));
                            regs[4] = 6;
                            regs[5] = bytes.as_ptr().addr();
                        }
                        value if value == sv_core::sym!("Row180PhG2Pointer") => {
                            frame[1] = g.pe(sv_core::sym!("Row180PhG2MeshInitReturn064D46A3"));
                            regs[4] = 864;
                            regs[5] = mesh_ptr + 0x714;
                            regs[6] = bytes.as_ptr().addr();
                            ((mesh_ptr + 0x38) as *mut usize).write_unaligned(regs[6]);
                            (regs[5] as *mut u32).write_unaligned(96);
                            ((regs[5] + 0x138) as *mut u32).write_unaligned(12 << 2);
                        }
                        value if value == sv_core::sym!("Row180PhG2Pointer2") => {
                            frame[1] = g.pe(sv_core::sym!("Row180PhG2MeshInitReturn064D46A3"));
                            regs[4] = 864;
                            regs[5] = bytes.as_ptr().addr();
                        }
                        value
                            if [
                                sv_core::sym!("Row180PhG2Pointer11"),
                                sv_core::sym!("Row180PhG2Pointer12"),
                            ]
                            .contains(&value) =>
                        {
                            outer[1] =
                                g.pe(sv_core::sym!("Row180NamedScopesRow180NamedScopesSite74"));
                            frame[0] = outer.as_ptr().addr();
                            frame[1] = g.pe(sv_core::sym!("Row180PhG2GeneratedInitReturn02F34024"));
                            if site == sv_core::sym!("Row180PhG2Pointer11") {
                                regs[4] = 145;
                                regs[5] = 12;
                                regs[6] = desc;
                            } else {
                                regs[4] = 858;
                                regs[5] = desc;
                            }
                        }
                        value if value == sv_core::sym!("Row180PhG2Bool") => {
                            frame[1] = g.pe(sv_core::sym!("Row180PhG2SeededInitReturn064D6ACF"));
                            regs[4] = g.pe(*SEEDED);
                            regs[5] = 259;
                            regs[6] = 16;
                            regs[7] = 1;
                            regs[3] = desc;
                            regs[2] = 0x104;
                        }
                        value
                            if [
                                sv_core::sym!("Row180PhG2Pointer15"),
                                sv_core::sym!("Row180PhG2Pointer14"),
                            ]
                            .contains(&value) =>
                        {
                            frame[1] =
                                g.pe(sv_core::sym!("Row180PhG2BillboardIndexInitReturn064D899C"));
                            (regs[4], regs[5]) = if site == sv_core::sym!("Row180PhG2Pointer15") {
                                (0x400, 64)
                            } else {
                                (0x1400, 4)
                            };
                            regs[6] = 1;
                            regs[7] = desc;
                            regs[3] = 0x108;
                            regs[26] = 0x2d;
                        }
                        _ => unreachable!(),
                    }
                    if site == sv_core::sym!("Row180PhG2Pointer9") {
                        frame[1] = 0;
                        assert_eq!(run(g, site, &mut bank)?, STOCK);
                        frame[1] = g.pe(sv_core::sym!("Row180PhG2BoxInitReturn064D4628"));
                        descriptor[1] = len - 1;
                        assert!(run(g, site, &mut bank).is_err());
                        descriptor[1] = len;
                    }
                    let fixture = Guest { rbx: mesh_ptr, ..g };
                    std::hint::black_box((&descriptor, &regs, &frame, &outer, &quad_shell, &mesh));
                    assert_eq!(run(fixture, site, &mut bank)?, NATIVE);
                    assert!(run(fixture, site, &mut bank).is_err());
                    assert_eq!(read::<usize>(bank.roots[&(image, slot, lane)].guest), 0);
                    data.insert((image, slot, lane), bytes);
                }
                let mut local = [0usize; 32];
                let caller = local.as_mut_ptr().addr() + 0xa0;
                frame[0] = caller;
                frame[1] = g.pe(sv_core::sym!("DefaultReadersEmitReaderSite10"));
                regs[5] = caller - 0x60;
                regs[6] = caller - 0xa0;
                let payload = g.pe(sv_core::sym!("Row180PhG2BillboardIndexSeedPayload0BF25EF0"));
                let updated: Vec<u8> = (0..0x5000).map(|i| (i * 7 + 0x22) as u8).collect();
                std::ptr::copy_nonoverlapping(updated.as_ptr(), payload as *mut u8, updated.len());
                write(regs[5] + 0x18, usize::MAX);
                write(regs[6], 1u32);
                write(regs[6] + 8, payload);
                write(regs[6] + 0x10, updated.len());
                let key = (
                    image,
                    sv_core::sym!("Row180PhG2BillboardSupplementalIndexRoot0BF2AF10"),
                    0,
                );
                let same_buffer = bank.roots[&key]._buffer.handle();
                assert_eq!(
                    run(g, sv_core::sym!("Row180PhG2InlineAnchor113"), &mut bank)?,
                    NATIVE
                );
                assert_eq!(bank.roots[&key]._buffer.handle(), same_buffer);
                data.insert(key, updated);
                // Reap after the copy timeline, then verify every GPU byte
                // against the original unpadded source using a readback copy.
                device.device_wait_idle()?;
                let upload = bank.uploader.as_mut().unwrap();
                assert_eq!(upload.reap()?, data.len() as u64 + 1);
                assert!(upload.in_flight.is_empty());
                let commands = device.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(upload.pool)
                        .command_buffer_count(1),
                )?;
                let readback = data
                    .iter()
                    .map(|(key, bytes)| {
                        let buffer = OwnedBuffer::allocate(
                            &device,
                            &mem,
                            bytes.len() as u64,
                            vk::BufferUsageFlags::TRANSFER_DST,
                            vk::MemoryPropertyFlags::HOST_VISIBLE
                                | vk::MemoryPropertyFlags::HOST_COHERENT,
                        )?;
                        Ok((key, buffer, bytes))
                    })
                    .collect::<Result<Vec<_>>>()?;
                device.begin_command_buffer(commands[0], &vk::CommandBufferBeginInfo::default())?;
                let barrier = [vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::COPY)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)];
                device.cmd_pipeline_barrier2(
                    commands[0],
                    &vk::DependencyInfo::default().memory_barriers(&barrier),
                );
                for (key, out, bytes) in &readback {
                    device.cmd_copy_buffer(
                        commands[0],
                        bank.roots[*key]._buffer.handle(),
                        out.handle(),
                        &[vk::BufferCopy::default().size(bytes.len() as u64)],
                    );
                }
                let barrier = [vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COPY)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)];
                device.cmd_pipeline_barrier2(
                    commands[0],
                    &vk::DependencyInfo::default().memory_barriers(&barrier),
                );
                device.end_command_buffer(commands[0])?;
                device.queue_submit(
                    upload.queue,
                    &[vk::SubmitInfo::default().command_buffers(&commands)],
                    vk::Fence::null(),
                )?;
                device.queue_wait_idle(upload.queue)?;
                for (_, mut buffer, bytes) in readback {
                    assert_eq!(
                        std::slice::from_raw_parts(buffer.map_coherent()?, bytes.len()),
                        bytes
                    );
                }
                assert_eq!(
                    edge(g, sv_core::sym!("Row180PhG2ReadersAnchor69"), &mut bank)?,
                    Some(TRAP)
                );
                assert_eq!(
                    edge(g, sv_core::sym!("Row180PhG2ReadersAnchor75"), &mut bank)?,
                    Some(STOCK)
                );
                assert_eq!(
                    edge(g, sv_core::sym!("Row180PhG2ReadersAnchor69"), &mut bank)?,
                    Some(STOCK)
                );
                bank.clear();
                assert!(bank.is_empty());
                device_c21(&instance, physical, &device)?;
                device_c28(&instance, physical, &device, family)?;
                Ok(())
            })();
            device.destroy_device(None);
            instance.destroy_instance(None);
            work
        }
    }
}
