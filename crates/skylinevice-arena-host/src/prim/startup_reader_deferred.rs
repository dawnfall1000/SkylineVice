//! Logical deferred range and depth-clear cuts. Included as a child of
//! startup_reader_chokes so both users publish to the same image state tracker.

use super::{ImageRole, Lease};
use super::{Recording, Tracked, attachment_state, transition};
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use ash::vk::Handle;
use std::panic::{AssertUnwindSafe, catch_unwind};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

// 22DF0 receives normalized 24-byte records (not the initial guest list).
// Low-29-bit 0x20, 0x40 and 0x60 are the address-independent global acquire
// path: 22EE5..22EF8 counts any record with bits 5/6, 23006 tests `r15b & 0x60`,
// 230E7 maps bit 5 to the 0x20380 cache-action mask and bit 6 to GCR 0x20, and
// 23127 issues one AcquireMem (base=0,length=0); 23133 then removes both bits
// from the per-range acquire mask. Bits 8/10 (22EC1/22ECD) request
// EventWrite + ReleaseMem/WaitRegMem on the *same* DCB. The release writes
// the incremented DCB-local sequence (+78) to the DCB-local label (+70),
// and its adjacent wait consumes that exact address and value (22FA4..23002).
// For groups with no other work the event is a same-queue dependency, not
// presentation-acquire, an external semaphore, or a label visible to the CPU.
const ACQUIRE_MASK: u32 = 0x60;
const LOCAL_EVENT_MASK: u32 = (1 << 8) | (1 << 10);
// 22DF0 loads [0x800, 8, 2, 1] from 09C95500; the first lane
// becomes the presentation-safe wait predicate at 22F17..22F2F.
const PRESENT_SAFE_MASK: u32 = 0x800;
// 235DF..235EE extracts bit 7 into the per-range cache action unless the
// bit-8 event already performed it. 235F1..2360A does the same for bits 9/10.
// A conservative device-memory dependency on the active native queue covers
// these range cache actions without mapping the console address to a VkBuffer.
const RANGE_CACHE_MASK: u32 = (1 << 7) | (1 << 9);
// Non-typed records only. Normalization reconstructs range bits 0..3 from
// the active interval counters (23432..23482) and bit 4 from the next
// counter (234C5..23503). Bits 1/2 select group cache acquires at
// 23154..2326B; bit 0 selects a release/wait on the same DCB label at
// 2315A/232CC..23343. Bit 3 selects the address/length cache acquire at
// 3192D..31959; bit 4 marks the last range acquire in the decoder
// (22EB2, 23569, 23681). None selects a draw, transfer, external label, or
// child queue. A same-queue memory dependency conservatively subsumes
// them on the admitted primary.
const LOW_RANGE_MASK: u32 = 0x1f;
const RANGE_BARRIER_MASK: u32 = LOW_RANGE_MASK | ACQUIRE_MASK | LOCAL_EVENT_MASK | RANGE_CACHE_MASK;
const SUPPORTED_RANGE_MASK: u32 = RANGE_BARRIER_MASK | PRESENT_SAFE_MASK;
const RECORD_STRIDE: usize = 0x18;
const LOGICAL_MASK: u32 = 0x1FFF_FFFF;
const OP_RECORD: u32 = 0x2000_0000;
// ELF 000315D6: the op-2 skip and the two DCC-retile branches converge
// on this CPU cache invalidation. It isn't a write into the DCB span.
#[cfg(not(reader_deferred_fixture))]
const CTX_DIRTY: usize = 0x123b8;
#[cfg(not(reader_deferred_fixture))]
const CTX_CACHED_TARGET: usize = 0x18;
#[cfg(not(reader_deferred_fixture))]
const DCB_DEFERRED_CACHE_COUNT: usize = 0xc118;
#[cfg(not(reader_deferred_fixture))]
const RETILE_DIRTY: u64 = 0x0070_0002_f0ff;

#[cfg(not(reader_deferred_fixture))]
mod witness {
    use super::{FrameIdentity, RECORD_STRIDE, guest_thread_context};
    use crate::startup_witness_trace as trace;
    use std::fmt::Write;

    const MAX_RECORDS: usize = 128;
    const SITE: u32 = 0x00022DF0;
    const NORMALIZED: &str = "deferred_normalized_native";
    const BINDING: &str = "deferred_frame_binding";

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcess() -> isize;
        fn ReadProcessMemory(
            process: isize,
            address: *const u8,
            out: *mut u8,
            len: usize,
            read: *mut usize,
        ) -> i32;
    }

    pub(super) fn binding(owner: FrameIdentity) {
        if !trace::enabled() {
            return;
        }
        let tid = unsafe { GetCurrentThreadId() };
        // Sample each owning thread/context pair without logging every epoch.
        let key = trace::key_of(&format!(
            "{tid:x}:{:x}:{:x}",
            owner.guest_tls, owner.guest_ctx
        ));
        if trace::first(BINDING, key) {
            trace::emit(
                "g5",
                0x0113C928,
                BINDING,
                format_args!(
                    "tid={tid:x} image={:x} tls={:x} ctx={:x} epoch={:x} bank={:x} generation={:x}",
                    owner.image,
                    owner.guest_tls,
                    owner.guest_ctx,
                    owner.generation.epoch(),
                    owner.generation.slot(),
                    owner.generation.generation(),
                ),
            );
        }
    }

    fn copy_guest_bytes(address: usize, bytes: &mut [u8]) -> bool {
        let mut read = 0;
        let ok = unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                address as *const u8,
                bytes.as_mut_ptr(),
                bytes.len(),
                &mut read,
            )
        };
        ok != 0 && read == bytes.len()
    }

    fn snapshot(records: usize, count: usize) -> (usize, String, &'static str) {
        let sample = count.min(MAX_RECORDS);
        let len = sample * RECORD_STRIDE;
        let mut bytes = [0u8; MAX_RECORDS * RECORD_STRIDE];
        // Some handlers never read parts of these records. Copy raw bytes,
        // never dereference their operands (which can also be packed keys).
        let complete = copy_guest_bytes(records, &mut bytes[..len]);
        let captured = if complete { sample } else { 0 };
        let unreadable = if complete { "" } else { " unreadable=1" };
        let mut ordered = String::new();
        if complete {
            for row in bytes[..len].chunks_exact(RECORD_STRIDE) {
                let header = u32::from_le_bytes(row[0..4].try_into().expect("header width"));
                let selector = u64::from_le_bytes(row[8..16].try_into().expect("selector width"));
                let backing = u64::from_le_bytes(row[16..24].try_into().expect("backing width"));
                if !ordered.is_empty() {
                    ordered.push(',');
                }
                let _ = write!(ordered, "{header:08x}:{selector:016x}:{backing:016x}");
            }
        }
        (captured, ordered, unreadable)
    }

    pub(super) fn rejected_rollover(ctx: usize, records: usize, count: u32) {
        if !trace::enabled() {
            return;
        }
        let tid = unsafe { GetCurrentThreadId() };
        let (captured, ordered, unreadable) = snapshot(records, count as usize);
        let key = trace::key_of(&format!("{tid:x}:{ctx:x}:{count:x}:{ordered}"));
        if trace::first("deferred_rollover_rejected", key) {
            trace::emit(
                "s6",
                0x011F_7282,
                "deferred_rollover_rejected",
                format_args!(
                    "tid={tid:x} ctx={ctx:x} count={count:x} captured={captured:x} records={ordered}{unreadable}"
                ),
            );
        }
    }

    pub(super) unsafe fn normalized(
        image: usize,
        ctx: usize,
        records: usize,
        count: u32,
        ret: usize,
        locals: usize,
    ) {
        if !trace::enabled() {
            return;
        }
        let tid = unsafe { GetCurrentThreadId() };
        // The thunk passes the current retail PE, not an arbitrary resource owner.
        let (tls, tls_ctx) = unsafe { guest_thread_context(image) };
        let caller = trace::elf_va(image, ret);
        let owner = crate::startup_worker_context::WORKER_CONTEXT.with(|cell| {
            let worker = cell.try_borrow().ok()?;
            let frame = worker.first_frame.as_ref()?;
            let (bound_image, identity) = frame.deferred_identity?;
            let active = frame.commands.active()?.key();
            Some((
                bound_image,
                identity,
                active,
                frame.output_slot,
                frame.primary.is_some(),
            ))
        });
        let identity_key = owner.map(|(bound_image, identity, active, slot, primary)| {
            (
                bound_image,
                identity.guest_ctx,
                active == identity.generation,
                slot,
                primary,
            )
        });
        let (captured, ordered, unreadable) = snapshot(records, count as usize);
        let key = trace::key_of(&format!(
            "{tid:x}:{ctx:x}:{tls_ctx:x}:{caller:x}:{count:x}:{identity_key:?}:{ordered}"
        ));
        if trace::first(NORMALIZED, key) {
            let binding = if let Some((bound_image, identity, active, slot, primary)) = owner {
                format!(
                    "bound_image={bound_image:x} bound_tls={:x} bound_ctx={:x} bound_generation={:x} epoch={:x} bank={:x} generation={:x} slot={slot:x} primary={}",
                    identity.guest_tls,
                    identity.guest_ctx,
                    identity.generation.generation(),
                    active.epoch(),
                    active.slot(),
                    active.generation(),
                    u8::from(primary),
                )
            } else {
                String::from("no_active_binding=1")
            };
            trace::emit(
                "g5",
                SITE,
                NORMALIZED,
                format_args!(
                    "tid={tid:x} ctx={ctx:x} tls={tls:x} tls_ctx={tls_ctx:x} ret={caller:08x} group={key:x} {binding} count={count:x} captured={captured:x} records={ordered}{unreadable}",
                ),
            );
            // Every nonempty normalized result comes through the nonzero raw
            // count edge. 22861 and 22886 save the source span in these locals.
            // Record the first corresponding pre-normalization span, not an
            // alleged raw writer. Only snapshot bytes, never operand pointees.
            let mut raw_count = [0; 4];
            let mut raw = [0; 8];
            let have_locals = locals.checked_add(0x418).is_some()
                && copy_guest_bytes(locals + 0x40, &mut raw_count)
                && copy_guest_bytes(locals + 0x410, &mut raw);
            let raw_count = u32::from_le_bytes(raw_count);
            let raw = u64::from_le_bytes(raw) as usize;
            let (captured, ordered, unreadable) = if have_locals {
                snapshot(raw, raw_count as usize)
            } else {
                (0, String::new(), " unreadable=1")
            };
            trace::emit(
                "g5",
                SITE,
                "deferred_raw_native",
                format_args!(
                    "tid={tid:x} ctx={ctx:x} ret={caller:08x} group={key:x} raw={raw:x} count={raw_count:x} captured={captured:x} records={ordered}{unreadable}",
                ),
            );
        }
    }
}

pub(crate) type DeferredRecorder =
    fn(usize, usize, &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool>;
static DEFERRED_RECORDER: std::sync::OnceLock<DeferredRecorder> = std::sync::OnceLock::new();

/// The recorder must explicitly own `(image, guest context)` and provide an
/// active primary graphics recording outside all render scopes. Return false
/// only for a positively stock context; error for an inactive native owner.
pub(crate) fn register_recorder(recorder: DeferredRecorder) -> Result<()> {
    DEFERRED_RECORDER
        .set(recorder)
        .map_err(|_| anyhow::anyhow!("deferred recorder already registered"))
}

/// Identity captured by the worker at frame begin, never inferred from the
/// first deferred call. A null guest slot is not a wildcard or a stock route.
#[derive(Clone, Copy)]
pub(crate) struct FrameIdentity {
    image: usize,
    guest_tls: usize,
    guest_ctx: usize,
    generation: FrameGeneration,
}

impl FrameIdentity {
    pub(crate) fn matches(
        self, image: usize, tls: usize, ctx: usize, generation: FrameGeneration,
    ) -> bool {
        image != 0 && tls != 0 && ctx != 0 && self.image == image && self.guest_tls == tls
            && self.guest_ctx == ctx && self.generation == generation
    }

    /// Match the context-free ordered UI path without claiming that a null
    /// context owns any deferred records. A context that disappeared after
    /// frame begin is not the context-free path.
    #[cfg(not(reader_deferred_fixture))]
    pub(crate) fn matches_context_free(
        self, image: usize, tls: usize, generation: FrameGeneration,
    ) -> bool {
        image != 0 && tls != 0 && self.image == image && self.guest_tls == tls
            && self.guest_ctx == 0 && self.generation == generation
    }

    pub(crate) fn new(
        image: usize,
        guest_tls: usize,
        guest_ctx: usize,
        generation: FrameGeneration,
    ) -> Self {
        let identity = Self {
            image,
            guest_tls,
            guest_ctx,
            generation,
        };
        #[cfg(not(reader_deferred_fixture))]
        witness::binding(identity);
        identity
    }
}

/// The PE TLS directory owns the loader-assigned index at RVA 0x0F621028.
/// Translated retail reads use GS:[58] → TLS[index] + 0x1340 for FS:[0].
/// SAFETY: `image` is the current mapped retail PE and this is its callback
/// thread. Call only with the worker's independently checked image base.
#[cfg(not(reader_deferred_fixture))]
pub(crate) unsafe fn guest_thread_context(image: usize) -> (usize, usize) {
    let blocks: usize;
    unsafe {
        core::arch::asm!("mov {}, gs:[0x58]", out(reg) blocks, options(nostack, readonly, preserves_flags));
    }
    if blocks == 0 {
        return (0, 0);
    }
    let index = unsafe { ((image + 0x0F621028) as *const u32).read_unaligned() };
    let block = unsafe { (blocks as *const usize).add(index as usize).read() };
    if block == 0 {
        return (0, 0);
    }
    let tls = block + 0x1340;
    let ctx = unsafe { ((tls - 0x28) as *const usize).read_unaligned() };
    (tls, ctx)
}

/// Record only on the owning primary, outside a render scope. In the current
/// frame owner all native render scopes are synchronous under the worker's
/// mutable borrow; never call this from inside one or let a scope span guest
/// code. No independent submit, queue lookup or CPU wait.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_on_frame(
    commands: &mut FrameCommands,
    device: &ash::Device,
    owner: FrameIdentity,
    image: usize,
    ctx: usize,
    live_tls: usize,
    live_ctx: usize,
    rendering_open: bool,
    work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>,
) -> Result<bool> {
    ensure!(
        owner.image == image && image != 0,
        "foreign deferred image {image:#x}"
    );
    ensure!(
        owner.guest_tls != 0 && owner.guest_tls == live_tls,
        "foreign or unbound deferred guest TLS {live_tls:#x}"
    );
    ensure!(
        ctx != 0 && ctx == owner.guest_ctx && ctx == live_ctx,
        "deferred ctx {ctx:#x} is not frame TLS context (captured={:#x}, live={live_ctx:#x})",
        owner.guest_ctx
    );
    ensure!(!rendering_open, "deferred operation inside rendering");
    let active = commands.active().context("inactive deferred frame")?;
    let key = active.key();
    ensure!(key == owner.generation, "stale deferred frame generation");
    let mut retain = |lease| commands.retain(key, lease);
    work(&mut Recording {
        device,
        command: active.command_buffer(),
        frame: key.generation(),
        key: Some(key),
        dynamic_rendering: false,
        retain: &mut retain,
    })?;
    Ok(true)
}

pub(crate) fn record(
    image: usize,
    ctx: usize,
    work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>,
) -> Result<bool> {
    DEFERRED_RECORDER
        .get()
        .context("deferred recorder not installed")?(image, ctx, work)
}

fn memory_barrier(rec: &mut Recording<'_>) {
    // Same queue and active recording. A dependency, not a CPU wait or a
    // substitute for a label/queue-family ownership transfer.
    let barrier = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE);
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(&[barrier]),
        );
    }
}

#[derive(Default)]
struct GroupPlan {
    dependency: bool,
    present_safe: bool,
    retile_primary: bool,
}

/// Validate the entire normalized span before emitting anything. A dependency
/// may be coalesced only because none of the admitted records writes content.
unsafe fn plan_group(records: usize, count: u32) -> Result<GroupPlan> {
    ensure!(
        records != 0 && count != 0,
        "bad normalized deferred record span"
    );
    let len = (count as usize)
        .checked_mul(RECORD_STRIDE)
        .context("record span overflow")?;
    ensure!(
        records.checked_add(len).is_some(),
        "record pointer overflow"
    );
    let mut plan = GroupPlan::default();
    for i in 0..count as usize {
        // SAFETY: stock normalization owns `count` records at the site; only
        // the first dword of each record is read, and may be unaligned.
        let flags = unsafe { ((records + i * RECORD_STRIDE) as *const u32).read_unaligned() };
        let logical = flags & LOGICAL_MASK;
        if flags & OP_RECORD != 0 {
            // 23A54 selects the current output using globals, not either
            // record operand. Enqueue at 23B1C3/246891 attaches the
            // preincrement ordinal (capacity 0x800) at bits 8..18, and
            // the high two bits are the caller's sort group. The decoder
            // copies typed headers verbatim and dispatches on the low byte.
            if logical & !0x0007_ff00 == 2 {
                plan.retile_primary = true;
                continue;
            }
            // The prepass skips all typed records (22E74); 236A0 skips low
            // bytes >6 without reading either operand or mutating state.
            let opcode = flags as u8;
            ensure!(
                opcode > 6,
                "unlowered deferred typed op {opcode} at {i}/{count}, header={flags:#010x}"
            );
            continue;
        }
        ensure!(
            logical & !SUPPORTED_RANGE_MASK == 0,
            "unlowered deferred range {i}/{count}, header={flags:#010x}, unsupported={:#x}",
            logical & !SUPPORTED_RANGE_MASK,
        );
        plan.present_safe |= logical & PRESENT_SAFE_MASK != 0;
        plan.dependency |= logical & RANGE_BARRIER_MASK != 0;
    }
    Ok(plan)
}

/// Snapshot the primary lease before `record` mutably borrows the worker.
#[cfg(not(reader_deferred_fixture))]
fn acquired_primary_slot() -> Option<(FrameGeneration, u32, u32)> {
    crate::startup_worker_context::WORKER_CONTEXT.with(|cell| {
        let worker = cell.try_borrow().ok()?;
        let (owner, _) = worker.binding?;
        let frame = worker.first_frame.as_ref()?;
        let key = frame.commands.active()?.key();
        let (_, primary) = frame.primary.as_ref()?;
        (frame.owner == owner
            && primary.frame == key
            && primary.lease.frame() == key
            && primary.image != vk::Image::null())
        .then_some((key, frame.output_slot, frame.output_count))
    })
}

/// Validate only the ordinary native output slot; do not treat null legacy
/// tables as positive ownership. `record_on_frame` independently checks
/// image, TLS context and active generation before the callback runs.
#[cfg(not(reader_deferred_fixture))]
unsafe fn validate_selected_primary(
    image: usize,
    generation: u64,
    primary_slot: Option<(FrameGeneration, u32, u32)>,
) -> Result<()> {
    let (key, slot, count) = primary_slot.context("retile has no acquired native primary")?;
    // PE RVAs (ELF + 0x10000), not offsets into the acquired image.
    let word = |rva| unsafe { ((image + rva) as *const u32).read_unaligned() };
    let qword = |rva| unsafe { ((image + rva) as *const u64).read_unaligned() };
    let byte = |rva| unsafe { ((image + rva) as *const u8).read() };
    ensure!(
        key.generation() == generation
            && word(0x0e7c_b964) == key.epoch()
            && word(0x0e7c_b968) == slot
            && word(0x0e7c_b96c) == count
            && (2..=3).contains(&count)
            && slot < count,
        "retile output slot or generation changed"
    );
    ensure!(
        qword(0x0e7c_bb58) == 0
            && qword(0x0e7c_bb68) == 0
            && byte(0x0e7c_baac) == 0
            && byte(0x0e7c_bbb4) == 0
            && qword(0x0e3c_ee28 + 32 * slot as usize) == 0,
        "retile selected a legacy or alternate backing"
    );
    Ok(())
}

#[cfg(not(reader_deferred_fixture))]
unsafe fn validate_present_safe(image: usize) -> Result<()> {
    // 00022F1F loads the title VideoOut handle. Require the unopened native
    // value. Native WSI consumes acquire when it submits the first segment;
    // subsequent segments own the same lease and must not wait on it again.
    ensure!(
        unsafe { ((image + 0x0e3c_d530) as *const u32).read_unaligned() } == 0,
        "deferred presentation-safe wait selected a stock VideoOut port"
    );
    Ok(())
}

/// Lower the rollover's engine-owned raw operations whose result is independent
/// of sort/group boundaries. Only cache dependencies, the same primary WSI
/// lease and metadata invalidation are admitted. No content op is admitted.
#[cfg(not(reader_deferred_fixture))]
pub(crate) unsafe fn record_rollover_ranges(image: usize, ctx: usize, count: u32) -> Result<()> {
    // +12690..+1E690 is exactly 0x800 24-byte records (ELF 011F71E8).
    ensure!(
        (1..=0x800).contains(&count),
        "invalid rollover deferred count {count}"
    );
    let records = ctx + 0x12690;
    let plan = match unsafe { plan_group(records, count) } {
        Ok(plan) => plan,
        Err(err) => {
            witness::rejected_rollover(ctx, records, count);
            return Err(err);
        }
    };
    for i in 0..count as usize {
        let entry = (records + i * RECORD_STRIDE) as *const u8;
        let flags = unsafe { entry.cast::<u32>().read_unaligned() };
        if flags & OP_RECORD == 0 {
            // Normalization at 228BC/228D3/228D7 operates on half-open
            // intervals. Only admit nonempty nonwrapping inputs when skipping
            // the interval splitter. The address is never dereferenced.
            let len = unsafe { entry.add(8).cast::<u32>().read_unaligned() };
            let address = unsafe { entry.add(16).cast::<u64>().read_unaligned() };
            ensure!(
                len != 0 && address.checked_add(u64::from(len)).is_some(),
                "invalid raw rollover range {i}/{count}: header={flags:#010x}, len={len:#x}"
            );
        }
    }
    let primary_slot = acquired_primary_slot();
    ensure!(
        record(image, ctx, &mut |rec| {
            if plan.retile_primary || plan.present_safe {
                unsafe { validate_selected_primary(image, rec.frame, primary_slot)? };
            }
            if plan.present_safe {
                unsafe { validate_present_safe(image)? };
            }
            // Stock CPU invalidation runs after prefix acceptance. None of
            // the accepted records inserts a content op between dependencies.
            if plan.dependency {
                memory_barrier(rec);
            }
            Ok(())
        })?,
        "rollover deferred work has no native recorder"
    );
    Ok(())
}

struct DepthRoot {
    image: vk::Image,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    mips: u32,
    layers: u32,
    depth: Option<f32>,
    lease: Lease,
}

#[cfg(not(reader_deferred_fixture))]
unsafe fn resolve_depth_root(image: usize, backing: usize) -> Option<DepthRoot> {
    let root = crate::startup_prim_texfamily::resolve_backing(image, backing)?;
    // The title owns the live CPU backing until this call returns. Only
    // the flags written by TexFamily itself are read after the owner lookup.
    let flags = unsafe { ((backing + 0x0e) as *const u16).read_unaligned() };
    Some(DepthRoot {
        image: root.image.image,
        format: root.image.format,
        usage: root.image.usage,
        mips: root.image.mips,
        layers: root.image.layers,
        depth: (flags & 0x60 != 0).then_some(root.clear[0]),
        lease: root,
    })
}

#[cfg(reader_deferred_fixture)]
static TEST_ROOT: std::sync::Mutex<Option<((usize, usize), DepthRoot)>> =
    std::sync::Mutex::new(None);

#[cfg(reader_deferred_fixture)]
unsafe fn resolve_depth_root(image: usize, backing: usize) -> Option<DepthRoot> {
    let roots = TEST_ROOT.lock().ok()?;
    let (key, root) = roots.as_ref()?;
    (*key == (image, backing)).then(|| DepthRoot {
        lease: root.lease.clone(),
        ..*root
    })
}

#[cfg(reader_deferred_fixture)]
pub(crate) fn fixture_root(image: usize, backing: usize, vk_image: vk::Image, lease: Lease) {
    *TEST_ROOT.lock().unwrap() = Some((
        (image, backing),
        DepthRoot {
            image: vk_image,
            format: vk::Format::D32_SFLOAT,
            usage: vk::ImageUsageFlags::TRANSFER_DST
                | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            mips: 1,
            layers: 1,
            depth: Some(0.375),
            lease,
        },
    ));
}

fn record_depth(rec: &mut Recording<'_>, image: usize, root: &DepthRoot, depth: f32) -> Result<()> {
    let aspect = vk::ImageAspectFlags::DEPTH;
    let key = (image, root.image.as_raw());
    let transfer = Tracked {
        layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        stage: vk::PipelineStageFlags2::CLEAR,
        access: vk::AccessFlags2::TRANSFER_WRITE,
    };
    (rec.retain)(root.lease.clone())?;
    transition(rec, key, root.image, aspect, false, transfer)?;
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(aspect)
        .level_count(1)
        .layer_count(1);
    unsafe {
        rec.device.cmd_clear_depth_stencil_image(
            rec.command,
            root.image,
            transfer.layout,
            &vk::ClearDepthStencilValue { depth, stencil: 0 },
            &[range],
        );
    }
    transition(
        rec,
        key,
        root.image,
        aspect,
        false,
        attachment_state(ImageRole::Depth),
    )
}

fn status(site: u32, work: impl FnOnce() -> Result<u32>) -> u32 {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => {
            eprintln!("[arena-host] deferred reader {site:08X}: {error:#}");
            STOP
        }
        Err(_) => STOP,
    }
}

/// SAFETY: Called only by the 22DF0 thunk. `records` points to the stock
/// decoder's stack-owned normalized array. A present recorder must refuse
/// foreign contexts/queues and calls inside an open rendering scope.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_deferred_ranges(
    image: usize,
    dcb: usize,
    records: usize,
    count: u32,
    _caller_ret: usize,
    _decoder_locals: usize,
) -> u32 {
    status(0x00022DF0, || {
        ensure!(dcb >= 0x12610, "invalid deferred DCB pointer");
        let ctx = dcb - 0x12610;
        ensure!(image != 0, "missing deferred image");
        #[cfg(not(reader_deferred_fixture))]
        if unsafe { ((image + 0x0e3c_f118) as *const u64).read_unaligned() } != 0 {
            // Same positive legacy device discriminator as cmd_recorder_guard.
            // Once the native device registered its recorder, a populated
            // legacy label base is conflicting ownership, not stock fallback.
            ensure!(
                DEFERRED_RECORDER.get().is_none(),
                "legacy labels on a native deferred device"
            );
            return Ok(STOCK);
        }
        #[cfg(not(reader_deferred_fixture))]
        let primary_slot = acquired_primary_slot();
        #[cfg(not(reader_deferred_fixture))]
        unsafe {
            witness::normalized(image, ctx, records, count, _caller_ret, _decoder_locals);
        }
        let active = record(image, ctx, &mut |rec| {
            let plan = unsafe { plan_group(records, count)? };
            if plan.retile_primary || plan.present_safe {
                #[cfg(reader_deferred_fixture)]
                anyhow::bail!("fixture has no acquired native primary");
                #[cfg(not(reader_deferred_fixture))]
                unsafe {
                    validate_selected_primary(image, rec.frame, primary_slot)?;
                    if plan.present_safe {
                        validate_present_safe(image)?;
                    }
                    if plan.retile_primary {
                        // The DCC32/64 arms and their skip paths converge at
                        // 000315C8. Native has no DCC buffers, but must keep
                        // all three stock CPU cache invalidation stores.
                        let dirty = (ctx + CTX_DIRTY) as *mut u64;
                        dirty.write_unaligned(dirty.read_unaligned() | RETILE_DIRTY);
                        ((ctx + CTX_CACHED_TARGET) as *mut u64).write_unaligned(0);
                        ((dcb + DCB_DEFERRED_CACHE_COUNT) as *mut u32).write_unaligned(0);
                    }
                }
            }
            if plan.dependency {
                memory_barrier(rec);
            }
            Ok(())
        })?;
        Ok(if active { NATIVE } else { STOCK })
    })
}

/// SAFETY: Called only after 08534F70 drains its existing list. `backing` is
/// the stock engine pointer, which is not dereferenced before owner admission.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_deferred_depth_clear(
    image: usize,
    ctx: usize,
    backing: usize,
    packed: u32,
) -> u32 {
    status(0x08535088, || {
        let Some(root) = (unsafe { resolve_depth_root(image, backing) }) else {
            return Ok(STOCK);
        };
        ensure!(ctx != 0, "null graphics clear context");
        // Original jumps to the CPU invalidation on zero mip count. Do not
        // run its descriptor setup on a native backing for that no-op case.
        if packed & 0xF0000 == 0 {
            return Ok(NATIVE);
        }
        // First layer=0, one mip and one layer. Bit 20 is not part of the
        // range in this function (085351BA..08535247). No stencil plane,
        // multisample, partial target, or 3D interpretation is admitted.
        ensure!(
            matches!(packed, 0x210000 | 0x310000) && root.mips == 1 && root.layers == 1,
            "unlowered graphics clear range {packed:#010x} for backing {backing:#x}"
        );
        ensure!(
            matches!(root.format, vk::Format::D16_UNORM | vk::Format::D32_SFLOAT),
            "unlowered graphics clear format {:?}",
            root.format
        );
        let depth = root
            .depth
            .context("native backing has no explicit creation clear")?;
        ensure!(
            root.usage.contains(vk::ImageUsageFlags::TRANSFER_DST) && (0.0..=1.0).contains(&depth),
            "invalid native depth clear usage/value"
        );
        ensure!(
            record(image, ctx, &mut |rec| record_depth(
                rec, image, &root, depth
            ))?,
            "native clear on stock recording context {ctx:#x}"
        );
        Ok(NATIVE)
    })
}
