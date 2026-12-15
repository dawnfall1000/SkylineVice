//! Row 181 Cut A: the nine generated startup meshes (ELF 02C19A2D, builder
//! 02C18CD0) and the authored 20-vertex mesh (ELF 02C169A7). The title still
//! runs every CPU builder, count/layout store and continuation. Native owners
//! are kept in this side registry keyed by `(image, ordinal)`; no guest object
//! ever holds a Vulkan handle or a synthesized console backing.
//!
//! - Generated ordinals 0..=8 keep the real CPU shell built at 02C199E0. On
//!   native success the bridge returns AL=1 to 02C19A32 so stock 02C19A46/51
//!   publishes that shell at `record+8`. Native allocation failure returns
//!   AL=0, which runs the real shell destructor and publishes null.
//! - Authored ordinal 9 (record 0B4238D8, shell slot 0B4238E0) follows the
//!   authored-index split: native success and native allocation failure both
//!   return RAX=0 to 02C169AC; native ownership tells them apart.
//!
//! Vertex layout comes from the engine's own one-element declaration, passed
//! by the bridge as the element dword (ELF 02C17FC0 encoding: semantic bits
//! 0..6, engine format code bits 7..12, offset bits 13..19, stream bits 20..23)
//! and the declaration's stride word. Generated meshes use the inline
//! declaration stored at 02C18D7F/02C18D86 (element 0x500: format 0x0A, four
//! halves written by 02C1A71D `vcvtps2ph`, stride word 8); the authored mesh
//! uses 02C168B9 (element 0x300: format 0x06, three floats, stride 12). The
//! format maps through `vk_formats::engine_format_to_vk`, whose 09E8DC40
//! stride table the title itself uses for the stride word. The r34-witness-b
//! boot refused ordinal 0 at the old fixed stride-12 guard (EDX was 8).
//!
//! Each upload copies exactly the title's CPU bytes into a host-visible staging
//! buffer, then records `vkCmdCopyBuffer` into a device-local
//! `VERTEX_BUFFER | TRANSFER_DST` buffer followed by a COPY -> VERTEX_ATTRIBUTE
//! buffer barrier, and signals a private timeline. Staging and the command
//! buffer retire when that timeline value completes.

use crate::{
    sched::renderer_banks::with_startup_row181_vertices,
    vk_buffers::OwnedBuffer,
    startup_frame_commands::{FrameCommands, FrameGeneration},
    startup_guard_log::effect_bridge_result,
};
use anyhow::{Context, Result, bail, ensure};
use ash::{
    Device, Instance,
    vk::{self, Handle},
};
use std::{collections::BTreeMap, sync::Arc};

const PE_SHIFT: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOCK_NULL: u32 = 2;
const TRAP: u32 = 3;

/// ELF 0A3DB270: vtable stored at shell+0 by 02C199ED..02C19A04.
fn shell_vtable() -> usize {
    sv_core::sym!("Row181VerticesShellVtable_0A3DB270")
}
/// 02C199F8/FE zero shell+8..+0x40; 02C19A07 rewrites +0x28 with zero.
const SHELL_SIZE: usize = 0x40;
/// First record (count +0, shell +8, layout +0x10); stride 0x18 for all ten.
fn first_record() -> usize {
    sv_core::sym!("Row181VerticesFirstRecord")
}
const RECORD_STRIDE: usize = 0x18;
const AUTHORED: u32 = 9;
/// FNV-1a of the 240 stack bytes stored by ELF 02C1691D..02C1699D, all from
/// read-only title constants (20 unit-cube corner positions).
const AUTHORED_FINGERPRINT: u64 = 0x1bbb_c70a_45ae_a115;

/// Fixture readback only; production buffers are vertex input + copy target.
#[cfg(test)]
const TEST_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::TRANSFER_SRC;
#[cfg(not(test))]
const TEST_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::empty();
#[cfg(test)]
static FAIL_NEXT_UPLOAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Recipe {
    /// `(n, d)` passed to builder 02C18CD0, or `None` for the authored mesh.
    shape: Option<(u32, u32)>,
}

/// Engine format codes the stock declarations carry (see module docs).
const GENERATED_FORMAT: u8 = 0x0a;
const AUTHORED_FORMAT: u8 = 0x06;

/// One decoded vertex-declaration element (ELF 02C17FC0 layout).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VertexElement {
    pub(crate) semantic: u32,
    pub(crate) format: u8,
    pub(crate) offset: u32,
    pub(crate) stream: u32,
}

impl VertexElement {
    fn decode(element: u32) -> Self {
        Self {
            semantic: element & 0x7f,
            format: ((element >> 7) & 0x3f) as u8,
            offset: (element >> 13) & 0x7f,
            stream: (element >> 20) & 0xf,
        }
    }
}

/// Vulkan vertex input for one row 181 mesh, derived from the declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VertexLayout {
    pub(crate) format: vk::Format,
    pub(crate) stride: u32,
}

/// Validate the engine declaration for `ordinal` and map it to Vulkan.
fn vertex_layout(ordinal: u32, element: u32, stride: u32) -> Result<VertexLayout> {
    let decoded = VertexElement::decode(element);
    let expected = if ordinal == AUTHORED { AUTHORED_FORMAT } else { GENERATED_FORMAT };
    ensure!(
        decoded.semantic == 0 && decoded.offset == 0 && decoded.stream == 0 && element >> 24 == 0,
        "row 181 vertex {ordinal} declaration element {element:#x} is not a lone position at offset 0 ({decoded:?})"
    );
    ensure!(
        decoded.format == expected,
        "row 181 vertex {ordinal} declaration format {:#x} != stock {expected:#x} (element {element:#x})",
        decoded.format
    );
    let mapped = crate::vk_formats::engine_format_to_vk(decoded.format, 0).with_context(|| {
        format!("row 181 vertex {ordinal} declaration format {:#x} has no Vulkan mapping", decoded.format)
    })?;
    ensure!(
        mapped.bytes_per_block == stride,
        "row 181 vertex {ordinal} declaration stride word {stride} != {} bytes of {:?}",
        mapped.bytes_per_block,
        mapped.format
    );
    Ok(VertexLayout { format: mapped.format, stride })
}

const RECIPES: [Recipe; 10] = [
    Recipe {
        shape: Some((4, 0)),
    },
    Recipe {
        shape: Some((10, 0)),
    },
    Recipe {
        shape: Some((20, 0)),
    },
    Recipe {
        shape: Some((4, 1)),
    },
    Recipe {
        shape: Some((6, 1)),
    },
    Recipe {
        shape: Some((15, 6)),
    },
    Recipe {
        shape: Some((4, 1)),
    },
    Recipe {
        shape: Some((6, 4)),
    },
    Recipe {
        shape: Some((6, 8)),
    },
    Recipe { shape: None },
];

impl Recipe {
    fn get(ordinal: u32) -> Result<Self> {
        RECIPES
            .get(ordinal as usize)
            .copied()
            .with_context(|| format!("unknown row 181 vertex ordinal {ordinal}"))
    }

    /// ELF 02C18D0A..23 and 02C19A70..7A.
    fn count(self) -> u32 {
        match self.shape {
            Some((n, d)) => {
                let ring = n * (n + 5);
                4 * (ring + if d == 0 { ring } else { (2 * n + 4) * d })
            }
            None => 20,
        }
    }
}

fn record_address(image: usize, ordinal: u32) -> usize {
    image + PE_SHIFT + first_record() + RECORD_STRIDE * ordinal as usize
}

struct Publication {
    buffer: Arc<OwnedBuffer>,
    layout: VertexLayout,
    /// Real guest CPU shell for generated ordinals; zero for authored.
    shell: usize,
    count: u32,
    /// Private timeline value after which the copy and its barrier completed.
    upload_value: u64,
    retired: bool,
}

struct InFlight {
    value: u64,
    command: vk::CommandBuffer,
    _staging: OwnedBuffer,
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
                .context("create row 181 vertex upload pool")?;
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
                    return Err(error).context("create row 181 vertex upload timeline");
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
            .context("query row 181 vertex upload timeline")?;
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

    /// Copy `bytes` into a new device-local vertex buffer. `Ok(None)` is a
    /// native allocation failure with nothing published and nothing in flight.
    unsafe fn upload(
        &mut self,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        bytes: &[u8],
    ) -> Result<Option<(OwnedBuffer, u64)>> {
        self.reap()?;
        #[cfg(test)]
        if FAIL_NEXT_UPLOAD.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Ok(None);
        }
        let size = bytes.len() as vk::DeviceSize;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let staged = (|| -> Result<(OwnedBuffer, OwnedBuffer)> {
            unsafe {
                let destination = OwnedBuffer::allocate(
                    &self.device,
                    &memory,
                    size,
                    vk::BufferUsageFlags::VERTEX_BUFFER
                        | vk::BufferUsageFlags::TRANSFER_DST
                        | TEST_USAGE,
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
                eprintln!("SkylineVice row 181 vertices: allocation/staging failed: {error:#}");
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
                eprintln!("SkylineVice row 181 vertices: command allocation failed: {error}");
                return Ok(None);
            }
            Err(error) => return Err(error).context("allocate row 181 vertex upload command"),
        };
        let value = self.submitted + 1;
        let submitted =
            unsafe { self.record_and_submit(command, &staging, &destination, size, value) };
        match submitted {
            Ok(()) => {
                self.submitted = value;
                self.in_flight.push(InFlight {
                    value,
                    command,
                    _staging: staging,
                });
                Ok(Some((destination, value)))
            }
            Err(error) => {
                // A failed vkQueueSubmit2 leaves every referenced object
                // unaffected (and device loss permits destruction), so the
                // command buffer, staging and destination are dropped here.
                unsafe { self.device.free_command_buffers(self.pool, &[command]) };
                if is_allocation_failure(&error) {
                    eprintln!("SkylineVice row 181 vertices: upload submission failed: {error:#}");
                    Ok(None)
                } else {
                    Err(error)
                }
            }
        }
    }

    unsafe fn record_and_submit(
        &self,
        command: vk::CommandBuffer,
        staging: &OwnedBuffer,
        destination: &OwnedBuffer,
        size: vk::DeviceSize,
        value: u64,
    ) -> Result<()> {
        unsafe {
            let device = &self.device;
            device.begin_command_buffer(
                command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?; #[allow(unused_unsafe)] unsafe { sv_vkcore::vk_diag::mark_begin(command) };
            // Host writes become available to the device at submission.
            device.cmd_copy_buffer(
                command,
                staging.handle(),
                destination.handle(),
                &[vk::BufferCopy::default().size(size)],
            );
            let barrier = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_ATTRIBUTE_INPUT)
                .dst_access_mask(vk::AccessFlags2::VERTEX_ATTRIBUTE_READ)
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

#[derive(Default)]
pub(crate) struct VertexOwners {
    roots: BTreeMap<(usize, u32), Publication>,
    // Replacing a retired root must not free a backing still used by the GPU.
    superseded: Vec<Arc<OwnedBuffer>>,
    uploader: Option<Uploader>,
}

impl VertexOwners {
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty() && self.superseded.is_empty() && self.uploader.is_none()
    }

    /// Clear at renderer teardown, after GPU idle and before device destruction.
    pub(crate) fn clear(&mut self) {
        self.roots.clear();
        self.superseded.clear();
        self.uploader = None;
    }
}

#[allow(dead_code)] // Read by the native draw consumer once 0120E20C is lowered.
pub(crate) struct Row181VertexLease {
    buffer: Arc<OwnedBuffer>,
    pub(crate) vertex_count: u32,
    pub(crate) stride: u32,
    /// Attribute 0 format from the engine declaration (offset 0, binding 0).
    pub(crate) format: vk::Format,
    /// Private upload timeline value; the upload's barrier already orders the
    /// copy before later vertex input on the same queue.
    pub(crate) upload_value: u64,
}

#[allow(dead_code)] // Used by the native draw consumer once 0120E20C is lowered.
impl Row181VertexLease {
    /// Bind at offset zero with `stride` as the binding stride.
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.buffer.handle()
    }

    pub(crate) fn slice(&self) -> crate::startup_reader_draws::BufferSlice {
        crate::startup_reader_draws::BufferSlice {
            buffer: self.buffer(),
            offset: 0,
            range: u64::from(self.vertex_count) * u64::from(self.stride),
            lease: self.buffer.clone(),
        }
    }

    /// Keep the backing alive through abort or submission fence completion.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, Arc::clone(&self.buffer) as Arc<dyn Send + Sync>)
    }
}

/// Only an active native root can be leased; retired roots still fence the
/// legacy consumer but never feed new native commands.
pub(crate) fn row181_vertices(image: usize, ordinal: u32) -> Result<Option<Row181VertexLease>> {
    Ok(with_startup_row181_vertices(|_, _, _, _, owners| {
        Ok(owners
            .roots
            .get(&(image, ordinal))
            .filter(|root| !root.retired)
            .map(|root| Row181VertexLease {
                buffer: Arc::clone(&root.buffer),
                vertex_count: root.count,
                stride: root.layout.stride,
                format: root.layout.format,
                upload_value: root.upload_value,
            }))
    })?
    .flatten())
}

/// # Safety
/// `address` must be readable for `T` in the live mapped title.
unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// # Safety
/// Only the byte-checked cuts call this. Generated (ordinal 0..=8, ELF
/// 02C19A2D): the bridge has matched the exact caller return, relocated record
/// `[RBX+0x30]`, mode-2 ancestry, ECX=0, R9D=1, stack word 0, RDI==R14 and
/// `R8 == RBX+0x1F0`; `shell` is the real CPU shell. Authored (ordinal 9, ELF
/// 02C169A7): `shell` is zero and the bridge checked EDX/R8D/R9D and the source
/// descriptor. `source` is borrowed for `byte_len` bytes for this call only.
/// `stride` is the declaration's stride word and `element` its single
/// element dword. Returns 0 replay stock, 1 native publication, 2 native
/// allocation failure (no publication), 3 trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row181_vertices(
    image: usize,
    ordinal: u32,
    shell: usize,
    source: *const u8,
    count: u32,
    stride: u32,
    byte_len: u64,
    element: u32,
) -> u32 {
    effect_bridge_result("row 181 vertex upload", || {
        let recipe = Recipe::get(ordinal)?;
        ensure!(image != 0, "missing row 181 title image");
        let layout = vertex_layout(ordinal, element, stride)?;
        ensure!(
            count == recipe.count() && byte_len == u64::from(count) * u64::from(stride),
            "row 181 vertex {ordinal} shape changed: count {count} (stock {}), stride {stride}, bytes {byte_len}",
            recipe.count()
        );
        let len = byte_len as usize;
        ensure!(
            !source.is_null() && source.addr().checked_add(len).is_some(),
            "invalid row 181 vertex source span"
        );
        let record = record_address(image, ordinal);
        Ok(with_startup_row181_vertices(|instance, physical, device, family, owners| {
            // SAFETY: the bridge supplies the mapped PE; the stock builder owns
            // the record and shell and is the only writer until it returns.
            let (record_count, published) = unsafe { (read::<u32>(record), read::<usize>(record + 8)) };
            ensure!(record_count == count, "row 181 vertex {ordinal} record count {record_count} != {count}");
            let key = (image, ordinal);
            let live = owners.roots.get(&key).is_some_and(|root| !root.retired);
            if published != 0 {
                ensure!(!live, "row 181 vertex {ordinal} already has native ownership");
                // Not an initial install; leave an existing stock publication to stock.
                return Ok(STOCK);
            }
            ensure!(!live, "duplicate live row 181 vertex publication {ordinal}");
            if ordinal == AUTHORED {
                ensure!(shell == 0, "authored row 181 vertices never carry a guest shell");
            } else {
                ensure!(shell != 0, "missing generated row 181 shell");
                // SAFETY: the stock allocator returned this 0x40-byte shell.
                let vtable = unsafe { read::<usize>(shell) };
                let body = unsafe { std::slice::from_raw_parts((shell + 8) as *const u8, SHELL_SIZE - 8) };
                ensure!(
                    vtable == image + PE_SHIFT + shell_vtable() && body.iter().all(|&byte| byte == 0),
                    "row 181 vertex {ordinal} shell {shell:#x} is not freshly constructed"
                );
            }
            let bytes = unsafe { std::slice::from_raw_parts(source, len) };
            let hash = fingerprint(bytes);
            if ordinal == AUTHORED {
                ensure!(
                    hash == AUTHORED_FINGERPRINT,
                    "authored row 181 vertex fingerprint {hash:016x} != {AUTHORED_FINGERPRINT:016x}"
                );
            }
            if owners.uploader.is_none() {
                owners.uploader = Some(unsafe { Uploader::new(instance, physical, device, family)? });
            }
            let uploader = owners.uploader.as_mut().expect("uploader created above");
            let Some((buffer, upload_value)) = (unsafe { uploader.upload(instance, physical, bytes)? }) else {
                eprintln!("SkylineVice row 181 vertex {ordinal} image {image:#x}: native allocation failed");
                return Ok(STOCK_NULL);
            };
            let handle = buffer.handle().as_raw();
            let publication =
                Publication { buffer: Arc::new(buffer), layout, shell, count, upload_value, retired: false };
            if let Some(previous) = owners.roots.insert(key, publication) {
                owners.superseded.push(previous.buffer);
            }
            eprintln!(
                "SkylineVice row 181 vertex {ordinal} image {image:#x}: published device-local VkBuffer={handle:#x} \
                 shell={shell:#x} {count}x{stride} {:?} upload timeline {upload_value}, FNV1a {hash:016x}",
                layout.format
            );
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// Bridge guard names, indexed by the ids in attach_ps5_row181_vertices.py.
const REFUSALS: [(&str, &str); 17] = [
    ("unknown", ""),
    ("record", "[RBX+0x30] == record of the matched caller return"),
    ("parent_return", "02C17060 frame return 02F34C07"),
    ("row_return", "02F34B00 frame return 0699BF1E (row 181 mode 2)"),
    ("declaration_elements", "declaration element count word == 1"),
    ("mode", "ECX == 0"),
    ("flags", "R9D == 1"),
    ("stack_word", "pushed stack word == 0"),
    ("shell", "saved RDI == R14 (fresh CPU shell)"),
    ("descriptor", "source descriptor == RBX+0x1F0 (authored: RBX+0x18)"),
    ("descriptor_10", "descriptor +0x10 == 0"),
    ("descriptor_18", "descriptor +0x18 == 0"),
    ("host", "prepare status 0, 1 or 2 (host reason logged above)"),
    ("count", "EDI == 20 authored vertices"),
    ("edx", "EDX == 0"),
    ("r8d", "R8D == 1"),
    ("r9d", "R9D == 0"),
];

/// Typed log for a failed row 181 vertex bridge guard; the bridge executes
/// its UD2 after this returns. `cut` 1 = generated (02C19A2D), 2 = authored
/// (02C169A7); `value` is the observed operand.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_refuse_row181_vertices(image: usize, cut: u32, guard: u32, value: u64) {
    let site = match cut {
        1 => "generated mesh bridge 02C19A2D",
        2 => "authored mesh bridge 02C169A7",
        _ => "unknown row 181 vertex bridge",
    };
    let (name, expected) = REFUSALS.get(guard as usize).copied().unwrap_or(REFUSALS[0]);
    eprintln!(
        "SkylineVice row 181 vertex {site} refused (image {image:#x}): guard {guard} {name} observed {value:#x}, expected {expected}"
    );
}

/// Resolve native record 0 by its stock CPU shell identity, without reading
/// the zeroed console fields. A retired shell must never replay stock.
pub(crate) fn draw_stream_zero(image: usize, shell: usize) -> Result<Option<Row181VertexLease>> {
    if shell == 0 {
        return Ok(None);
    }
    Ok(with_startup_row181_vertices(|_, _, _, _, owners| {
        let Some(root) = owners.roots.get(&(image, 0)).filter(|r| r.shell == shell) else {
            return Ok(None);
        };
        ensure!(!root.retired, "draw uses the retired row 181 vertex record 0 shell {shell:#x}");
        Ok(Some(Row181VertexLease {
            buffer: root.buffer.clone(),
            vertex_count: root.count,
            stride: root.layout.stride,
            format: root.layout.format,
            upload_value: root.upload_value,
        }))
    })?.flatten())
}

/// First reader at 0120E17A. 0 replays the original dereference; 1/3 stop;
/// 0x10000 | stride keeps the CPU shell and rejoins before stock stream stores.
/// The bridge only admits record 0, the generated mesh read by 02609760.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_vertices_status(
    image: usize,
    record: usize,
    shell: usize,
) -> u32 {
    effect_bridge_result("guard row 181 vertex consumer", || {
        ensure!(image != 0, "missing row 181 title image");
        let offset = record
            .checked_sub(image + PE_SHIFT + first_record())
            .context("record below row 181 vertex table")?;
        ensure!(
            offset % RECORD_STRIDE == 0 && offset / RECORD_STRIDE < RECIPES.len(),
            "unaligned row 181 vertex record {record:#x}"
        );
        let ordinal = (offset / RECORD_STRIDE) as u32;
        if ordinal == 0 {
            if let Some(lease) = draw_stream_zero(image, shell)? {
                ensure!((1..=0xfff).contains(&lease.stride), "invalid native vertex stride");
                return Ok(0x10000 | lease.stride);
            }
        }
        Ok(with_startup_row181_vertices(|_, _, _, _, owners| {
            Ok(match owners.roots.get(&(image, ordinal)) {
                None => STOCK,
                Some(root) => {
                    eprintln!(
                        "SkylineVice row 181 vertex {ordinal}: legacy draw refused (shell {shell:#x}, native shell {:#x}, retired {})",
                        root.shell, root.retired
                    );
                    NATIVE
                }
            })
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// Retirement loads ELF 0699ED69 + 0x1D*ordinal and 0699EE6E. `shell` is the
/// current guest slot value. Returns 0 stock, 1 native handled (the original
/// load then runs the real CPU shell destructor or skips a null slot), 3 trap.
/// Backings stay alive until renderer teardown: retirement is not GPU last use.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row181_vertices(
    image: usize,
    ordinal: u32,
    shell: usize,
) -> u32 {
    effect_bridge_result("row 181 vertex retire", || {
        Recipe::get(ordinal)?;
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_vertices(|_, _, _, _, owners| {
            let Some(root) = owners.roots.get_mut(&(image, ordinal)) else {
                return Ok(STOCK);
            };
            if root.retired {
                return Ok(if shell == 0 {
                    NATIVE
                } else if shell != root.shell {
                    STOCK
                } else {
                    bail!("retired row 181 vertex {ordinal} shell {shell:#x} is still published")
                });
            }
            ensure!(
                shell == root.shell,
                "row 181 vertex {ordinal} slot {shell:#x} != native shell {:#x}",
                root.shell
            );
            root.retired = true;
            eprintln!(
                "SkylineVice row 181 vertex {ordinal} image {image:#x}: retired VkBuffer={:#x}",
                root.buffer.handle().as_raw()
            );
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// Independent reset stores ELF 062EEEEC..062EEF96 clear every count, shell and
/// layout word without destroying shells. Mark any native owner retired so the
/// registry stops leasing it; keep the backing until renderer teardown.
/// Returns 0 stock (no native owner), 1 native handled, 3 trap.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_reset_row181_vertices(image: usize) -> u32 {
    effect_bridge_result("row 181 vertex reset", || {
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_vertices(|_, _, _, _, owners| {
            let mut native = false;
            for ((owner, ordinal), root) in owners.roots.iter_mut() {
                if *owner != image {
                    continue;
                }
                native = true;
                if !root.retired {
                    root.retired = true;
                    eprintln!("SkylineVice row 181 vertex {ordinal} image {image:#x}: reset store abandoned native root");
                }
            }
            Ok(if native { NATIVE } else { STOCK })
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    const GENERATED_ELEMENT: u32 = 0x500;
    const AUTHORED_ELEMENT: u32 = 0x300;
    const STRIDE: u32 = 8;
    const AUTHORED_STRIDE: u32 = 12;

    #[test]
    fn declarations_map_through_vk_formats() {
        assert_eq!(
            vertex_layout(0, GENERATED_ELEMENT, 8).unwrap(),
            VertexLayout { format: vk::Format::R16G16B16A16_SFLOAT, stride: 8 }
        );
        assert_eq!(
            vertex_layout(AUTHORED, AUTHORED_ELEMENT, 12).unwrap(),
            VertexLayout { format: vk::Format::R32G32B32_SFLOAT, stride: 12 }
        );
        // The r34-witness-b refusal: stride word 8 is right for 0x500.
        assert!(vertex_layout(0, GENERATED_ELEMENT, 12).is_err());
        assert!(vertex_layout(0, AUTHORED_ELEMENT, 12).is_err());
        assert!(vertex_layout(AUTHORED, GENERATED_ELEMENT, 8).is_err());
        assert!(vertex_layout(0, GENERATED_ELEMENT | 1 << 13, 8).is_err());
        assert!(vertex_layout(0, GENERATED_ELEMENT | 1 << 20, 8).is_err());
        assert!(vertex_layout(0, GENERATED_ELEMENT | 1, 8).is_err());
    }

    #[test]
    fn counts_match_handoff_table() {
        let counts: Vec<u32> = (0..10)
            .map(|ordinal| Recipe::get(ordinal).unwrap().count())
            .collect();
        assert_eq!(counts, [288, 1200, 4000, 192, 328, 2016, 192, 520, 776, 20]);
    }

    /// The 20 positions stored by ELF 02C1691D..02C1699D (from read-only
    /// title constants; see target/wk-r181v/authored20.py).
    fn authored_payload() -> Vec<u8> {
        const CORNERS: [[u8; 3]; 20] = [
            [0, 0, 0],
            [0, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
            [0, 1, 1],
            [1, 0, 1],
            [1, 1, 1],
            [1, 0, 0],
            [1, 1, 0],
            [1, 1, 0],
            [0, 0, 1],
            [0, 0, 1],
            [1, 0, 1],
            [0, 0, 0],
            [1, 0, 0],
            [0, 1, 0],
            [1, 1, 0],
            [0, 1, 1],
            [1, 1, 1],
            [1, 1, 1],
        ];
        CORNERS
            .iter()
            .flatten()
            .flat_map(|&axis| f32::from(axis).to_le_bytes())
            .collect()
    }

    unsafe fn readback(lease: &Row181VertexLease) -> Result<Vec<u8>> {
        let len = u64::from(lease.vertex_count * lease.stride);
        Ok(
            with_startup_row181_vertices(|instance, physical, device, family, _| unsafe {
                let memory = instance.get_physical_device_memory_properties(physical);
                let mut host = OwnedBuffer::allocate(
                    device,
                    &memory,
                    len,
                    vk::BufferUsageFlags::TRANSFER_DST,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )?;
                let pool = device.create_command_pool(
                    &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                    None,
                )?;
                let command = device.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )?[0];
                device.begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())?; #[allow(unused_unsafe)] unsafe { sv_vkcore::vk_diag::mark_begin(command) };
                device.cmd_copy_buffer(
                    command,
                    lease.buffer(),
                    host.handle(),
                    &[vk::BufferCopy::default().size(len)],
                );
                let barrier = [vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COPY)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)];
                device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().memory_barriers(&barrier),
                );
                device.end_command_buffer(command)?;
                let fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
                let queue = device.get_device_queue(family, 0);
                device.queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&[command])],
                    fence,
                )?;
                device.wait_for_fences(&[fence], true, u64::MAX)?;
                device.destroy_fence(fence, None);
                device.destroy_command_pool(pool, None);
                let mapped = host.map_coherent()?;
                Ok(std::slice::from_raw_parts(mapped, len as usize).to_vec())
            })?
            .context("missing renderer")?,
        )
    }

    #[test]
    #[ignore = "needs a Vulkan 1.3 device"]
    fn row181_vertices_vulkan() -> Result<()> {
        assert!(crate::renderer_resources::skylinevice_initialize_renderer_pool(256));
        // Lazily zeroed pages; only the record table and vtable are touched.
        let mut fake = vec![0u8; PE_SHIFT + first_record() + 0x200];
        let image = fake.as_mut_ptr().addr();
        let vtable = image + PE_SHIFT + shell_vtable();
        let set_record = |ordinal: u32, count: u32, shell: usize| unsafe {
            let record = record_address(image, ordinal);
            (record as *mut u32).write_unaligned(count);
            ((record + 8) as *mut usize).write_unaligned(shell);
        };
        let mut shells = vec![[0usize; 8]; 9];
        for shell in &mut shells {
            shell[0] = vtable;
        }
        let shell_of =
            |shells: &Vec<[usize; 8]>, ordinal: u32| shells[ordinal as usize].as_ptr().addr();
        unsafe {
            for ordinal in 0..9u32 {
                let count = Recipe::get(ordinal)?.count();
                let source: Vec<u8> = (0..count * STRIDE)
                    .map(|i| (i.wrapping_mul(31) ^ ordinal * 7) as u8)
                    .collect();
                let len = u64::from(count * STRIDE);
                let shell = shell_of(&shells, ordinal);
                set_record(ordinal, count, 0);
                let prepare = |count, stride, len| {
                    skylinevice_prepare_row181_vertices(
                        image,
                        ordinal,
                        shell,
                        source.as_ptr(),
                        count,
                        stride,
                        len,
                        GENERATED_ELEMENT,
                    )
                };
                assert_eq!(prepare(count + 4, STRIDE, len + 48), TRAP);
                assert_eq!(prepare(count, 16, u64::from(count * 16)), TRAP);
                assert_eq!(prepare(count, 12, u64::from(count * 12)), TRAP);
                assert_eq!(prepare(count, STRIDE, len - 1), TRAP);
                if ordinal == 3 {
                    FAIL_NEXT_UPLOAD.store(true, Ordering::SeqCst);
                    assert_eq!(prepare(count, STRIDE, len), STOCK_NULL);
                    assert_eq!(
                        skylinevice_row181_vertices_status(
                            image,
                            record_address(image, ordinal),
                            0
                        ),
                        STOCK
                    );
                    assert!(row181_vertices(image, ordinal)?.is_none());
                }
                assert_eq!(prepare(count, STRIDE, len), NATIVE);
                // Duplicate while live, or with the real shell already published.
                assert_eq!(prepare(count, STRIDE, len), TRAP);
                set_record(ordinal, count, shell);
                assert_eq!(prepare(count, STRIDE, len), TRAP);
                let lease = row181_vertices(image, ordinal)?.context("missing lease")?;
                assert_eq!((lease.vertex_count, lease.stride), (count, STRIDE));
                assert_eq!(lease.format, vk::Format::R16G16B16A16_SFLOAT);
                assert_eq!(readback(&lease)?, source, "ordinal {ordinal}");
                assert_eq!(
                    skylinevice_row181_vertices_status(
                        image,
                        record_address(image, ordinal),
                        shell
                    ),
                    NATIVE
                );
            }
            // A shell that is not freshly constructed is refused.
            let other = vec![0u8; PE_SHIFT + first_record() + 0x200];
            let other_image = other.as_ptr().addr();
            let mut dirty = [0usize; 8];
            dirty[0] = other_image + PE_SHIFT + shell_vtable();
            dirty[3] = 1;
            let record = record_address(other_image, 0);
            ((record) as *mut u32).write_unaligned(288);
            let bytes = vec![0u8; 288 * 8];
            assert_eq!(
                skylinevice_prepare_row181_vertices(
                    other_image,
                    0,
                    dirty.as_ptr().addr(),
                    bytes.as_ptr(),
                    288,
                    8,
                    2304,
                    GENERATED_ELEMENT
                ),
                TRAP
            );
            // Authored: null shell, exact fingerprint, RAX=0 on both outcomes.
            set_record(AUTHORED, 20, 0);
            let mut payload = authored_payload();
            assert_eq!(fingerprint(&payload), AUTHORED_FINGERPRINT);
            payload[0] ^= 1;
            assert_eq!(
                skylinevice_prepare_row181_vertices(
                    image,
                    AUTHORED,
                    0,
                    payload.as_ptr(),
                    20,
                    AUTHORED_STRIDE,
                    240,
                    AUTHORED_ELEMENT
                ),
                TRAP
            );
            payload[0] ^= 1;
            assert_eq!(
                skylinevice_prepare_row181_vertices(
                    image,
                    AUTHORED,
                    0x1000,
                    payload.as_ptr(),
                    20,
                    AUTHORED_STRIDE,
                    240,
                    AUTHORED_ELEMENT
                ),
                TRAP
            );
            assert_eq!(
                skylinevice_prepare_row181_vertices(
                    image,
                    AUTHORED,
                    0,
                    payload.as_ptr(),
                    20,
                    AUTHORED_STRIDE,
                    240,
                    AUTHORED_ELEMENT
                ),
                NATIVE
            );
            let lease = row181_vertices(image, AUTHORED)?.context("missing authored lease")?;
            assert_eq!((lease.stride, lease.format), (AUTHORED_STRIDE, vk::Format::R32G32B32_SFLOAT));
            assert_eq!(readback(&lease)?, payload);
            // Copies are complete, so the private timeline retires staging.
            with_startup_row181_vertices(|_, _, _, _, owners| {
                let uploader = owners.uploader.as_mut().context("no uploader")?;
                let done = uploader.reap()?;
                assert_eq!(done, uploader.submitted);
                assert!(uploader.in_flight.is_empty());
                Ok(())
            })?;
            // Consumer guard: unaligned records trap; unrelated image is stock.
            assert_eq!(
                skylinevice_row181_vertices_status(image, record_address(image, 0) + 8, 0),
                TRAP
            );
            assert_eq!(
                skylinevice_row181_vertices_status(other_image, record_address(other_image, 1), 0),
                STOCK
            );
            // Retirement: mismatched slot traps, matching slot retires once.
            let shell0 = shell_of(&shells, 0);
            assert_eq!(
                skylinevice_retire_row181_vertices(image, 0, shell0 + 8),
                TRAP
            );
            assert_eq!(skylinevice_retire_row181_vertices(image, 0, shell0), NATIVE);
            assert!(row181_vertices(image, 0)?.is_none());
            assert_eq!(
                skylinevice_row181_vertices_status(image, record_address(image, 0), 0),
                NATIVE
            );
            assert_eq!(skylinevice_retire_row181_vertices(image, 0, 0), NATIVE);
            assert_eq!(skylinevice_retire_row181_vertices(image, 0, shell0), TRAP);
            assert_eq!(skylinevice_retire_row181_vertices(image, 0, 0x5000), STOCK);
            assert_eq!(
                skylinevice_retire_row181_vertices(image, AUTHORED, 0x10),
                TRAP
            );
            assert_eq!(
                skylinevice_retire_row181_vertices(image, AUTHORED, 0),
                NATIVE
            );
            assert_eq!(
                skylinevice_retire_row181_vertices(other_image, 1, 0x10),
                STOCK
            );
            // A retired root can be republished; its old backing is superseded.
            set_record(0, 288, 0);
            let fresh = [vtable, 0, 0, 0, 0, 0, 0, 0];
            let bytes = vec![7u8; 288 * 8];
            assert_eq!(
                skylinevice_prepare_row181_vertices(
                    image,
                    0,
                    fresh.as_ptr().addr(),
                    bytes.as_ptr(),
                    288,
                    8,
                    2304,
                    GENERATED_ELEMENT
                ),
                NATIVE
            );
            // Reset stores abandon every native owner of this image.
            assert_eq!(skylinevice_reset_row181_vertices(other_image), STOCK);
            assert_eq!(skylinevice_reset_row181_vertices(image), NATIVE);
            for ordinal in 0..10 {
                assert!(row181_vertices(image, ordinal)?.is_none());
            }
        }
        drop(fake);
        Ok(())
    }
}
