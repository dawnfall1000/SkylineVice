//! CS 1409 Vulkan recorder. A water producer must supply the eight native
//! resource views joined to the exact SRT paths below, plus its ring lease.
//! Recording is not a GPU-completion receipt for the title's CPU reader: the
//! recorder notes its full `FrameGeneration` in the ring's receipts and the
//! `028465B4` cut (`skylinevice_water_readback_receipt`) admits the stock copy
//! only after the frame owner reports that generation retired.
//!
//! Producer (`02846300`, the water readback owner): the entry cut
//! [`skylinevice_water_readback_producer`] opens [`with_readback_scope`] around the
//! stock body only when the selected CS 1409 stage is a published native stage.
//! Inside that interval the eight SRT bind calls (`+B8` x3, `+118`, `+148`, `+140`
//! x2, `+98`) are captured natively by [`skylinevice_water_readback_bind`]; the
//! title's own `+68`/`+168` reach the ctx-interface bridge, and the dispatch
//! records with the full `FrameGeneration` of the active frame.
//!
//! G5 record mapping contract (provider: the G5 / grid-root owner of the three
//! `025D3360` `WATER_READBACK_ROOT` records, return words 025D3426/3458/3483;
//! consumer: this module, see [`RecordMapping`]):
//! * The provider registers [`register_record_mapping`]. Until it does, no native
//!   record is ever written or published (the title keeps its seed and never
//!   stamps `owner+220748h`). Implemented by
//!   `startup_prim_grid_roots::g5_record_mapping`, registered on the first pooled
//!   (`publish_g5_record`) publication, i.e. before any ring record exists.
//! * For a live root, `RecordMapping` must agree with `resolve_root(image, root)`
//!   on `buffer`, `base` (absolute), `size` (logical) and `generation`; `host` is
//!   the persistent mapping of `buffer[base]` and must equal the record `+18h` the
//!   stock `028465E7..028465EE` copy reads; `coherent` must be true
//!   (HOST_COHERENT; this owner refuses non-coherent storage rather than skip an
//!   invalidate). The receipt names `(root, generation)`, so a recycled record at
//!   the same address never matches an older write.
//! * `lease` keeps `buffer[base..base+size]` alive; each CS 1409 recording
//!   retains it until its fence, independent of root retirement.
//!
//! Retirement: a record destroyed by the engine (`002F0BE0` -> grid-root `retire`)
//! no longer resolves, and any later record at that address has a new generation.
//! A record whose backing was dropped by renderer device teardown while the engine
//! record lives on is reported by `startup_prim_grid_roots::retired_g5_record` and
//! resolves [`RecordState::Unmapped`], never `Stock`: its `+18h` points into the
//! destroyed slab, so the stock copy must not run. Ring receipts end with the ring
//! shell (`053B9DD0`, [`retire_ring`]) and with the device ([`retire_device`]).

use super::{ComputeScope, Dispatch, Lane, with_compute_scope};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_menu_emitters::DirectCompute;
use crate::startup_reader_chokes::{self, ImageUse, Lease, NativeBinding, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Stage};

pub(crate) const READBACK: StageId = StageId {
    family: 5,
    ordinal: 1409,
};
const KEY: u64 = 0xe64b_a235_c91c_ace4;
const RETURN: u32 = 0x0284_689a;
const SELECT_RETURN: u32 = 0x0284_687f;
const PUSH_SIZE: u32 = 8;
const BUFFER: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const IMAGE: vk::DescriptorType = vk::DescriptorType::SAMPLED_IMAGE;
const TYPES: [vk::DescriptorType; 8] =
    [BUFFER, IMAGE, BUFFER, BUFFER, BUFFER, IMAGE, IMAGE, BUFFER];
const PATHS: [(Option<u32>, u32); 8] = [
    (Some(0x80), 0),
    (None, 0x30),
    (Some(0x90), 0),
    (Some(0x88), 0),
    (None, 0),
    (None, 0x10),
    (None, 0x50),
    (None, 0x70),
];

/// Stock result ring: `025D35E0` zeroes the 0x78-byte shell at `[owner+220740h]`, whose three
/// CPU-backed records `[ring+0/8/10]` are native engine records (r46-m1 grid-root owner). The
/// selector `0133CA50` picks one (`0133CD12`, `+54` bit 8 clear) and the title copies it at
/// `028465EE`. `028468A1..028469B5` stamp `[ring+40+4*slot] = 2*frame+1` after the CS 1409
/// dispatch; `0133CA50` admits a slot after a frame-count latency, which is not a GPU receipt.
pub(crate) const RING_SLOTS: usize = 3;
/// `028465C8`: `memcpy(owner+220340h, record, 0x400)`.
pub(crate) const RECORD_BYTES: usize = 0x400;

/// Recording identity a receipt is keyed by. Production uses the full
/// [`sv_frame::FrameGeneration`]; `Recording::frame` alone repeats across the
/// three command slots (epochs 0, 1 and 2 are all generation 1).
pub(crate) trait ReceiptKey: Copy + Eq + std::fmt::Debug {
    fn valid(self) -> bool;
    /// `self` was recorded strictly after `previous`.
    fn follows(self, previous: Self) -> bool;
}

impl ReceiptKey for sv_frame::FrameGeneration {
    fn valid(self) -> bool {
        self.generation() != 0
    }

    fn follows(self, previous: Self) -> bool {
        let delta = self.epoch().wrapping_sub(previous.epoch());
        if delta == 0 {
            // A rejected recording retried on the same epoch: same slot, newer generation.
            self.slot() == previous.slot() && self.generation() > previous.generation()
        } else {
            delta < 0x8000_0000
        }
    }
}

/// Fixture keys (plain monotonic generations).
#[cfg(test)]
impl ReceiptKey for u64 {
    fn valid(self) -> bool {
        self != 0
    }

    fn follows(self, previous: Self) -> bool {
        self > previous
    }
}

/// Identity of the engine record a write targeted: its address and the mapping
/// generation of its native backing (a recycled address has a new generation).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RecordId {
    /// Engine record `[ring+8*slot]` (0 = not recorded).
    pub(crate) root: usize,
    pub(crate) generation: u64,
}

#[derive(Clone, Copy)]
struct Encoded<K> {
    key: K,
    record: RecordId,
}

/// Per-ring receipts of the native CS 1409 writes, keyed by ring slot.
pub(crate) struct ResultReceipts<K = sv_frame::FrameGeneration> {
    /// Recording that last encoded a write of each slot.
    slots: [Option<Encoded<K>>; RING_SLOTS],
}

impl<K> Default for ResultReceipts<K> {
    fn default() -> Self {
        Self {
            slots: [None, None, None],
        }
    }
}

impl<K: ReceiptKey> ResultReceipts<K> {
    /// The CS 1409 dispatch writing `slot` was encoded on recording `key`. A later write
    /// of the same slot supersedes the earlier one (same buffer range).
    pub(crate) fn encoded(&mut self, slot: usize, key: K) -> Result<()> {
        self.encoded_record(slot, RecordId::default(), key)
    }

    /// As [`Self::encoded`], also naming the engine record (address and backing
    /// generation) the write targets, so a read of a recycled ring or record never matches it.
    pub(crate) fn encoded_record(&mut self, slot: usize, record: RecordId, key: K) -> Result<()> {
        ensure!(slot < RING_SLOTS, "CS 1409 result ring slot {slot} out of range");
        ensure!(key.valid(), "CS 1409 write without a recording generation");
        if let Some(previous) = self.slots[slot]
            && previous.record == record
        {
            ensure!(
                key.follows(previous.key),
                "CS 1409 ring slot {slot} re-encoded on {key:?} after {:?}",
                previous.key
            );
        }
        self.slots[slot] = Some(Encoded { key, record });
        Ok(())
    }

    /// Gate of the title read of `slot` whose record is `record` (`None` = do not compare).
    /// `complete(k)` answers whether recording `k` retired on the GPU (an aborted or unknown
    /// recording is an error). Returns the receipt key; `None` = not ready.
    ///
    /// Only the recording that last encoded the slot is asked: an earlier, retired write of a
    /// re-encoded slot is superseded (its range is being rewritten), never republished. A
    /// different record identity (recycled address or backing) is never asked at all.
    pub(crate) fn admit(
        &self,
        slot: usize,
        record: Option<RecordId>,
        complete: &mut dyn FnMut(K) -> Result<bool>,
    ) -> Result<Option<K>> {
        ensure!(slot < RING_SLOTS, "CS 1409 result ring slot {slot} out of range");
        let Some(encoded) = self.slots[slot] else {
            return Ok(None);
        };
        if record.is_some_and(|record| record != encoded.record) {
            return Ok(None);
        }
        Ok(complete(encoded.key)?.then_some(encoded.key))
    }

    /// The title read of `slot` (cut at `028465B4`). `complete(g)` answers whether recording
    /// generation `g` retired on the GPU; `copy_result` reads the slot's 0x400 result bytes from
    /// its host-visible range. Returns the published generation; `None` leaves `root` untouched
    /// and the title takes its not-ready branch (`02846600`).
    ///
    /// The GPU range is read only after the receipt; non-coherent memory is invalidated by
    /// `copy_result`. Production does not copy here: [`readback_receipt`] admits and the stock
    /// `028465BD..028465F9` copy and frame stamp run unchanged.
    pub(crate) fn publish(
        &self,
        slot: usize,
        complete: &mut dyn FnMut(K) -> Result<bool>,
        copy_result: &mut dyn FnMut(&mut [u8; RECORD_BYTES]) -> Result<()>,
        root: &mut [u8; RECORD_BYTES],
    ) -> Result<Option<K>> {
        let Some(key) = self.admit(slot, None, complete)? else {
            return Ok(None);
        };
        let mut staged = [0u8; RECORD_BYTES];
        copy_result(&mut staged)?;
        *root = staged;
        Ok(Some(key))
    }
}

type SharedReceipts = Arc<Mutex<ResultReceipts>>;

/// Production receipts, one per live result ring `(PE image, [owner+220740h])`. The CS 1409
/// recorder notes encodes here and the `028465B4` cut admits from here: one owner, no
/// producer-supplied copy. A recycled ring address is told apart by the record roots.
static RING_RECEIPTS: Mutex<Vec<((usize, usize), SharedReceipts)>> = Mutex::new(Vec::new());

pub(crate) fn ring_receipts(image: usize, ring: usize) -> Result<SharedReceipts> {
    ensure!(image != 0 && ring != 0, "null CS 1409 result ring");
    let mut rings = RING_RECEIPTS
        .lock()
        .ok()
        .context("CS 1409 ring receipt registry poisoned")?;
    if let Some((_, receipts)) = rings.iter().find(|(id, _)| *id == (image, ring)) {
        return Ok(receipts.clone());
    }
    let receipts = SharedReceipts::default();
    rings.push(((image, ring), receipts.clone()));
    Ok(receipts)
}

/// The ring shell `ring` is destroyed (stock triple destructor `053B9DD0`, via
/// `skylinevice_row180_ph_g5_retire_shell`): drop its receipts. A later ring at the same
/// address starts empty; its records carry new generations anyway.
pub(crate) fn retire_ring(image: usize, ring: usize) -> bool {
    let mut rings = RING_RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
    let before = rings.len();
    rings.retain(|(id, _)| *id != (image, ring));
    before != rings.len()
}

/// Device teardown: no receipt keyed by the old device's recordings survives.
pub(crate) fn retire_device() -> bool {
    let drained = std::mem::take(&mut *RING_RECEIPTS.lock().unwrap_or_else(|e| e.into_inner()));
    !drained.is_empty()
}

fn existing_ring_receipts(image: usize, ring: usize) -> Result<Option<SharedReceipts>> {
    Ok(RING_RECEIPTS
        .lock()
        .ok()
        .context("CS 1409 ring receipt registry poisoned")?
        .iter()
        .find(|(id, _)| *id == (image, ring))
        .map(|(_, receipts)| receipts.clone()))
}

/// Ring geometry the stock selector `0133CA50` uses: `[ring+54h] & 8` = one slot, else three;
/// the chosen index is `[ring+4Ch] % slots` (stored at `0133CC7B`), the record `[ring+8*i]`.
pub(crate) fn ring_slot_count(flags: u32) -> usize {
    if flags & 8 != 0 { 1 } else { RING_SLOTS }
}

/// CS 1409 write cursor: `02846647..02846679` (and again `028466D9..0284670E`) select ring
/// slot `([ring+50h] & 0xF) % slots` after the per-frame advance at `028469E6`, and bind its
/// raw view `[ring+58h+8*slot]` (built by `025D3360` at `025D351B/3541/3567`).
///
/// # Safety
/// `ring` is the live result ring shell.
pub(crate) unsafe fn ring_write_slot(ring: usize) -> usize {
    let flags = unsafe { super::read::<u32>(ring + 0x54) };
    (unsafe { super::read::<u32>(ring + 0x50) } & 0xf) as usize % ring_slot_count(flags)
}

/// G5 record mapping (provider contract in the module header). Every field is
/// checked against the grid-root owner's `RootBacking` and the engine record.
#[derive(Clone)]
pub(crate) struct RecordMapping {
    pub(crate) buffer: vk::Buffer,
    /// Absolute byte offset of the record data in `buffer` (slab slice base).
    pub(crate) base: vk::DeviceSize,
    /// Logical record bytes (excludes slab base and padding).
    pub(crate) size: vk::DeviceSize,
    /// Backing generation; equals `RootBacking::generation` of the same root.
    pub(crate) generation: u64,
    /// Persistent host address of `buffer[base]`.
    pub(crate) host: usize,
    /// The memory type is HOST_COHERENT (no invalidate needed after the fence).
    pub(crate) coherent: bool,
    /// Keeps `buffer[base..base+size]` alive (a recording retains it to its fence).
    pub(crate) lease: Lease,
}

pub(crate) type RecordMappingProvider = fn(image: usize, root: usize) -> Option<RecordMapping>;

static MAPPING_PROVIDER: Mutex<Option<RecordMappingProvider>> = Mutex::new(None);

/// Called once by the G5 / grid-root owner. A second, different provider is an error.
pub(crate) fn register_record_mapping(provider: RecordMappingProvider) -> Result<()> {
    let mut slot = MAPPING_PROVIDER
        .lock()
        .ok()
        .context("CS 1409 record mapping provider lock poisoned")?;
    match *slot {
        Some(existing) if existing as usize != provider as usize => {
            anyhow::bail!("a different CS 1409 record mapping provider is already registered")
        }
        _ => *slot = Some(provider),
    }
    Ok(())
}

fn record_mapping_provider() -> Result<Option<RecordMappingProvider>> {
    Ok(*MAPPING_PROVIDER
        .lock()
        .ok()
        .context("CS 1409 record mapping provider lock poisoned")?)
}

/// A native result record whose mapping, backing and engine fields agree.
pub(crate) struct VerifiedRecord {
    pub(crate) id: RecordId,
    pub(crate) mapping: RecordMapping,
}

/// Engine fields of a result record the stock copy depends on: `+08h` count, `+0Ch` stride
/// (`& 0xFFF`, `028465CD..028465D7`) and the `+18h` CPU pointer (`0133D28C`, then `028465E7`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RecordFields {
    pub(crate) count: u32,
    pub(crate) stride: u16,
    pub(crate) host: usize,
}

/// Pure contract check between the grid-root backing, the G5 mapping and the engine record.
pub(crate) fn verify_mapping(
    root: usize,
    backing: &crate::startup_prim_rawview::RootBacking,
    mapping: &RecordMapping,
    fields: RecordFields,
) -> Result<()> {
    ensure!(
        mapping.buffer != vk::Buffer::null()
            && mapping.buffer == backing.buffer
            && mapping.base == backing.base
            && mapping.size == backing.size
            && mapping.generation == backing.generation,
        "CS 1409 record {root:#x}: G5 mapping ({:?}+{:#x}, {:#x} bytes, generation {}) is not the \
         grid-root backing ({:?}+{:#x}, {:#x} bytes, generation {})",
        mapping.buffer,
        mapping.base,
        mapping.size,
        mapping.generation,
        backing.buffer,
        backing.base,
        backing.size,
        backing.generation
    );
    ensure!(
        mapping.coherent,
        "CS 1409 record {root:#x} is not HOST_COHERENT; the stock copy has no invalidate"
    );
    let bytes = fields.count as usize * (fields.stride as usize & 0xfff);
    ensure!(
        bytes == RECORD_BYTES && mapping.size >= RECORD_BYTES as u64,
        "CS 1409 record {root:#x}: {} x {:#x} bytes in a {:#x}-byte backing, expected one 0x400 slice",
        fields.count,
        fields.stride & 0xfff,
        mapping.size
    );
    ensure!(
        mapping.host != 0 && fields.host == mapping.host,
        "CS 1409 record {root:#x} +18h {:#x} is not the G5 mapping {:#x} of its backing",
        fields.host,
        mapping.host
    );
    Ok(())
}

/// Outcome of resolving a ring record against the grid-root owner and the G5 provider.
pub(crate) enum RecordState {
    /// Not a native grid root: stock CPU record, stock behaviour.
    Stock,
    /// Native, but no G5 mapping provider is registered (or it does not know the root):
    /// nothing may be written or published for it.
    Unmapped(&'static str),
    Native(VerifiedRecord),
}

/// # Safety
/// `root` is a live engine record of a result ring of `image`.
pub(crate) unsafe fn resolve_record(image: usize, root: usize) -> Result<RecordState> {
    if root == 0 {
        return Ok(RecordState::Stock);
    }
    let Some(backing) = crate::startup_prim_grid_roots::resolve_root(image, root) else {
        if crate::startup_prim_grid_roots::retired_g5_record(image, root) {
            return Ok(RecordState::Unmapped(
                "the record's G5 backing retired with its renderer device",
            ));
        }
        return Ok(RecordState::Stock);
    };
    let Some(provider) = record_mapping_provider()? else {
        return Ok(RecordState::Unmapped("no G5 record mapping provider registered"));
    };
    let Some(mapping) = provider(image, root) else {
        return Ok(RecordState::Unmapped("the G5 record mapping provider does not own this root"));
    };
    let fields = RecordFields {
        count: unsafe { super::read::<u32>(root + 8) },
        stride: unsafe { super::read::<u16>(root + 0xc) },
        host: unsafe { super::read::<usize>(root + 0x18) },
    };
    verify_mapping(root, &backing, &mapping, fields)?;
    Ok(RecordState::Native(VerifiedRecord {
        id: RecordId {
            root,
            generation: mapping.generation,
        },
        mapping,
    }))
}

/// `skylinevice_water_readback_receipt` results (installer `attach_ps5_water_readback`).
pub(crate) const NOT_READY: u32 = 0;
pub(crate) const READY: u32 = 1;
pub(crate) const STOP: u32 = 2;

/// The `028465B4` cut, after the stock `0133CA50` returned ready for `ring` with the selected
/// record at `out+30h` and its data pointer at `out+0`. A stock record keeps the stock
/// decision. A native record is published only when the native CS 1409 write that last
/// targeted its slot retired on the GPU (`frame_generation_retired`); otherwise the title
/// takes its not-ready branch `02846600` (no copy, no `owner+220748h` stamp) as if the stamp
/// latency had not elapsed. On `READY` the stock copy `028465BD..028465F9` runs unchanged,
/// reading the retired bytes through the coherent `+18h` mapping.
///
/// # Safety
/// `image` is the live PE base; `ring` and `out` are the live `0133CA50` arguments.
pub(crate) unsafe fn readback_receipt(
    image: usize,
    ring: usize,
    out: usize,
    complete: &mut dyn FnMut(sv_frame::FrameGeneration) -> Result<bool>,
) -> Result<u32> {
    ensure!(image != 0 && ring != 0 && out != 0, "null CS 1409 readback arguments");
    let flags = unsafe { super::read::<u32>(ring + 0x54) };
    let slot = unsafe { super::read::<u32>(ring + 0x4c) } as usize % ring_slot_count(flags);
    let root = unsafe { super::read::<usize>(out + 0x30) };
    ensure!(
        root == unsafe { super::read::<usize>(ring + 8 * slot) },
        "CS 1409 readback record {root:#x} is not ring slot {slot}"
    );
    let record = match unsafe { resolve_record(image, root)? } {
        RecordState::Stock => return Ok(READY),
        RecordState::Unmapped(reason) => {
            // The seed (or bytes of an unverifiable mapping) is never published as finished.
            note_refusal(ring, reason);
            return Ok(NOT_READY);
        }
        RecordState::Native(record) => record,
    };
    ensure!(
        unsafe { super::read::<usize>(out) } == record.mapping.host,
        "CS 1409 readback source is not the native record mapping"
    );
    let Some(receipts) = existing_ring_receipts(image, ring)? else {
        note_refusal(ring, "no native CS 1409 write encoded for this ring");
        return Ok(NOT_READY);
    };
    let admitted = receipts
        .lock()
        .ok()
        .context("CS 1409 receipt lock poisoned")?
        .admit(slot, Some(record.id), complete)?;
    Ok(match admitted {
        Some(_) => READY,
        None => NOT_READY,
    })
}

/// One line per ring and reason; the read repeats every frame.
fn note_refusal(ring: usize, reason: &'static str) {
    static SEEN: Mutex<Vec<(usize, &'static str)>> = Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.contains(&(ring, reason)) {
        return;
    }
    seen.push((ring, reason));
    drop(seen);
    eprintln!("SkylineVice CS 1409 readback ring {ring:#x} not published: {reason}");
}

/// Cut at `028465B4` (`call 0133CA50; test al, al; je 02846600`): the thunk calls the stock
/// selector, and only when it returned ready asks this owner. 1 = stock copy continuation at
/// `028465BD`, 0 = not-ready branch `02846600`, any other value traps.
///
/// # Safety
/// The installer passes the PE base, the live ring (`r13`) and selector output (`rbp-130h`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_water_readback_receipt(
    image: usize,
    ring: usize,
    out: usize,
) -> u32 {
    let result = std::panic::catch_unwind(|| unsafe {
        readback_receipt(image, ring, out, &mut crate::startup_output::frame_generation_retired)
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice CS 1409 readback receipt refused: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice CS 1409 readback receipt panicked");
            STOP
        }
    }
}

pub(crate) struct Pipeline {
    device: ash::Device,
    sets: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    limits: vk::PhysicalDeviceLimits,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.sets, None);
        }
    }
}

impl Pipeline {
    /// Build once from the exact mounted stage, not from disk-cached title
    /// SPIR-V. The owner retains this pipeline until the last frame retires.
    pub(crate) fn build(db: &EffectReadiness) -> Result<Arc<Self>> {
        let source = db
            .stage(READBACK)
            .context("CS 1409 missing from mounted FXDB")?;
        ensure!(source.key == KEY, "mounted CS 1409 key differs");
        let reflection = &source
            .program
            .as_ref()
            .context("missing mounted CS 1409 program")?
            .reflection;
        ensure!(
            reflection.user_data_dwords == (0..2)
                && reflection.direct_user_dwords[1] == Some(0)
                && reflection
                    .compute
                    .as_ref()
                    .is_some_and(|c| c.dispatch_modifier & 1 != 0),
            "CS 1409 mounted user-data/SRT contract differs"
        );
        let cs = crate::startup_sv_pixel_binding::lower_pass_stage(
            db,
            &PassStages::Compute(READBACK),
            READBACK,
        )?;
        let user = cs
            .push
            .field("user")
            .context("CS 1409 missing user push range")?;
        ensure!(
            cs.stage == Stage::Compute
                && cs.workgroup == Some([1, 1, 1])
                && cs.required_subgroup_size.is_none()
                && cs.push.dwords == 2
                && cs.push.fields.len() == 1
                && user.at == 0
                && user.dwords == 2,
            "CS 1409 compute/push ABI differs"
        );
        ensure!(
            cs.descriptors.len() == TYPES.len(),
            "CS 1409 descriptor count differs"
        );
        for (binding, &(hop, byte)) in PATHS.iter().enumerate() {
            let d = cs
                .descriptors
                .iter()
                .find(|d| d.set == 0 && d.binding == binding as u32)
                .with_context(|| format!("CS 1409 missing descriptor {binding}"))?;
            let kind = if TYPES[binding] == BUFFER {
                DescKind::StorageBuffer
            } else {
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float,
                }
            };
            let chain = hop.map(|h| [(h, false)]);
            let chain = chain.as_ref().map_or(&[][..], |v| v.as_slice());
            ensure!(
                d.detail == BindingDetail::Single
                    && d.kind == kind
                    && d.writable == (binding == 7)
                    && !d.source.dynamic
                    && d.source.user_sgpr == 0
                    && d.source.byte == byte
                    && d.source.chain == chain,
                "CS 1409 binding {binding} differs: {:?}",
                d.source
            );
        }
        crate::vk_device::with_startup_device(|instance, physical, device| unsafe {
            let mut fp = vk::PhysicalDeviceFloatControlsProperties::default();
            let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut fp);
            instance.get_physical_device_properties2(physical, &mut props);
            let limits = props.properties.limits;
            // The fp32 flush mode is declared by the lowering only where the device has it
            // (sv_shader::builder::device_fp32_denorm_flush), so it is not a requirement here.
            ensure!(
                fp.shader_signed_zero_inf_nan_preserve_float32 == vk::TRUE,
                "CS 1409 float32 execution modes unsupported by this device"
            );
            ensure!(
                limits.max_push_constants_size >= PUSH_SIZE
                    && limits.max_compute_shared_memory_size / 4 >= cs.uses_lds_dwords,
                "CS 1409 exceeds device push/shared-memory limits"
            );
            let bindings = descriptor_layout_bindings();
            let sets = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let mut owner = Self {
                device: device.clone(),
                sets,
                layout: vk::PipelineLayout::null(),
                pipeline: vk::Pipeline::null(),
                limits,
            };
            let range = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(PUSH_SIZE)];
            owner.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[sets])
                    .push_constant_ranges(&range),
                None,
            )?;
            let module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&cs.spirv),
                None,
            )?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .module(module)
                .name(c"main")
                .stage(vk::ShaderStageFlags::COMPUTE);
            let info = [vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(owner.layout)];
            let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &info, None);
            device.destroy_shader_module(module, None);
            owner.pipeline = match result {
                Ok(handles) => handles[0],
                Err((partial, err)) => {
                    for p in partial {
                        device.destroy_pipeline(p, None);
                    }
                    return Err(err.into());
                }
            };
            Ok(Arc::new(owner))
        })
    }
}

fn descriptor_layout_bindings() -> [vk::DescriptorSetLayoutBinding<'static>; 8] {
    std::array::from_fn(|i| {
        vk::DescriptorSetLayoutBinding::default()
            .binding(i as u32)
            .descriptor_type(TYPES[i])
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
    })
}

struct SetLease {
    device: ash::Device,
    pool: vk::DescriptorPool,
    _pipeline: Arc<Pipeline>,
    _resources: [NativeBinding; 8],
    /// The G5 record backing binding 7 (kept to this recording's fence, independent of
    /// root retirement).
    _record: Lease,
}

impl Drop for SetLease {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) }
    }
}

/// How the title supplies one CS 1409 input inside `02846300`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BindKind {
    /// `+B8 (wrapper, semantic, bytes, size)`: CPU constant bytes of a fixed size.
    Constants(usize),
    /// `+118 (wrapper, semantic, rows, bytes, stride)`: the query span, stride 0x20.
    Query,
    /// `+140` / `+148 (wrapper, semantic, texture)`: a sampled grid.
    Texture,
    /// `+98 (wrapper, semantic, view)`: the write slot's raw view `[ring+58h+8*slot]`.
    ResultView,
}

/// One semantic bind call in `02846300`. `cell` is the RIP-relative semantic word the title
/// loads into ESI before the call (filled by `0299A290` from the FXDB key `hash`);
/// `binding` is the CS 1409 descriptor that SRT slot feeds.
///
/// Join (static): the mounted CS 1409 resource extension lists, in order, the 0x20-stride
/// query buffer, three textures, the RW result buffer and the 0x70/0x10/0x10 constants
/// (hashes below). Packed in that order with natural sizes (V# 0x10, T# 0x20, constant
/// pointer 8) they land exactly on the reflected `PATHS` (0x00, 0x10, 0x30, 0x50, 0x70,
/// ->0x80, ->0x88, ->0x90). `tools/census/r57_n2_water_producer_checks.py` re-derives it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BindSite {
    pub(crate) elf: u32,
    pub(crate) vslot: u16,
    pub(crate) cell: u32,
    pub(crate) hash: u32,
    pub(crate) binding: usize,
    pub(crate) kind: BindKind,
}

pub(crate) static BIND_SITES: std::sync::LazyLock<[BindSite; 8]> = std::sync::LazyLock::new(|| [
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor15") as u32, vslot: 0xb8, cell: sv_core::sym!("WaterReadbackBindCell0B17760C") as u32, hash: 0xa96b_9cf4, binding: 0, kind: BindKind::Constants(0x70) },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor17") as u32, vslot: 0xb8, cell: sv_core::sym!("WaterReadbackBindCell0B17760E") as u32, hash: 0xf9af_7960, binding: 2, kind: BindKind::Constants(0x10) },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor19") as u32, vslot: 0x148, cell: sv_core::sym!("WaterReadbackBindCell0B177636") as u32, hash: 0x8e0b_d7ce, binding: 1, kind: BindKind::Texture },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor21") as u32, vslot: 0x140, cell: sv_core::sym!("WaterReadbackBindCell0B177658") as u32, hash: 0xee10_59b3, binding: 5, kind: BindKind::Texture },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor23") as u32, vslot: 0x140, cell: sv_core::sym!("WaterReadbackBindCell0B17765A") as u32, hash: 0x97ae_0023, binding: 6, kind: BindKind::Texture },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor25") as u32, vslot: 0x98, cell: sv_core::sym!("WaterReadbackBindCell0B177670") as u32, hash: 0xfd73_2c1b, binding: 7, kind: BindKind::ResultView },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor27") as u32, vslot: 0x118, cell: sv_core::sym!("WaterReadbackBindCell0B177656") as u32, hash: 0x824e_8435, binding: 4, kind: BindKind::Query },
    BindSite { elf: sv_core::sym!("WaterReadbackBindSitesAnchor29") as u32, vslot: 0xb8, cell: sv_core::sym!("WaterReadbackBindCell0B177612") as u32, hash: 0x5cdc_63c0, binding: 3, kind: BindKind::Constants(0x10) },
]);

/// Rows the stock scan `02846734..028467E4` can emit (one per 0x30-byte entry, 0x100 entries).
const MAX_ROWS: u32 = 0x100;
const QUERY_STRIDE: usize = 0x20;

/// Native inputs captured inside one producer interval.
#[derive(Default)]
pub(crate) struct Capture {
    views: [Option<NativeBinding>; 8],
    /// Rows bound at `02846811` (`bytes / 0x20`).
    rows: Option<u32>,
    /// First dword of the count block bound at `02846832` (`0284682D`: `[rdx] = ebx`).
    count: Option<u32>,
    /// Write slot whose raw view was bound at `0284671D`.
    write_slot: Option<usize>,
}

/// One bind as read from the guest registers / memory at the call site.
pub(crate) enum Bound<'a> {
    Bytes(&'a [u8]),
    Query { bytes: &'a [u8], stride: usize },
    Native(NativeBinding),
    ResultView { slot: usize, binding: NativeBinding },
}

impl Capture {
    /// Store one bind; `upload` turns CPU bytes into a frame-owned storage range.
    pub(crate) fn bind(
        &mut self,
        site: &BindSite,
        bound: Bound<'_>,
        upload: &mut dyn FnMut(&[u8]) -> Result<NativeBinding>,
    ) -> Result<()> {
        ensure!(
            self.views[site.binding].is_none(),
            "CS 1409 binding {} bound twice in one interval",
            site.binding
        );
        let binding = match (site.kind, bound) {
            (BindKind::Constants(size), Bound::Bytes(bytes)) => {
                ensure!(
                    bytes.len() == size,
                    "CS 1409 constants at {:#010x}: {:#x} bytes, expected {size:#x}",
                    site.elf,
                    bytes.len()
                );
                if site.binding == 3 {
                    self.count = Some(u32::from_le_bytes(
                        bytes[..4].try_into().expect("16-byte count block"),
                    ));
                }
                upload(bytes)?
            }
            (BindKind::Query, Bound::Query { bytes, stride }) => {
                ensure!(
                    stride == QUERY_STRIDE
                        && bytes.len() % QUERY_STRIDE == 0
                        && bytes.len() <= MAX_ROWS as usize * QUERY_STRIDE,
                    "CS 1409 query span of {:#x} bytes with stride {stride:#x} differs",
                    bytes.len()
                );
                self.rows = Some((bytes.len() / QUERY_STRIDE) as u32);
                if bytes.is_empty() {
                    // Zero rows: the shader reads none, but a descriptor range must be nonempty.
                    upload(&[0u8; QUERY_STRIDE])?
                } else {
                    upload(bytes)?
                }
            }
            (BindKind::Texture, Bound::Native(binding @ NativeBinding::Image { .. })) => binding,
            (
                BindKind::ResultView,
                Bound::ResultView {
                    slot,
                    binding: binding @ NativeBinding::Buffer { .. },
                },
            ) => {
                self.write_slot = Some(slot);
                binding
            }
            _ => anyhow::bail!(
                "CS 1409 bind at {:#010x} resolved to the wrong native resource class",
                site.elf
            ),
        };
        self.views[site.binding] = Some(binding);
        Ok(())
    }

    /// The complete input set at the `+168` dispatch: all eight bindings, a count block that
    /// matches the bound query rows, and the bound write slot.
    pub(crate) fn complete(&self) -> Result<([NativeBinding; 8], u16, usize)> {
        let mut views = Vec::with_capacity(8);
        for (i, view) in self.views.iter().enumerate() {
            let site = BIND_SITES
                .iter()
                .find(|s| s.binding == i)
                .expect("every binding has a bind site");
            views.push(view.clone().with_context(|| {
                format!("CS 1409 binding {i} was not bound natively (site {:#010x})", site.elf)
            })?);
        }
        let rows = self.rows.context("CS 1409 query span not bound")?;
        let count = self.count.context("CS 1409 count block not bound")?;
        ensure!(
            count == rows && count <= MAX_ROWS,
            "CS 1409 count {count} differs from the {rows} bound query rows"
        );
        let slot = self.write_slot.context("CS 1409 result view not bound")?;
        let views: [NativeBinding; 8] = views
            .try_into()
            .map_err(|_| anyhow::anyhow!("CS 1409 needs exactly eight bindings"))?;
        Ok((views, count as u16, slot))
    }
}

pub(crate) struct ReadbackInputs {
    /// Filled by this interval's bind captures, consumed at the dispatch.
    pub(crate) capture: Arc<Mutex<Capture>>,
    /// Active frame at activation: the dispatch must record on exactly this key.
    pub(crate) key: sv_frame::FrameGeneration,
    /// The live result ring shell `[owner+220740h]` (`025D35E0`).
    pub(crate) ring: usize,
}

/// Limit water admission to the exact +68/+168 return words. There is no +90
/// call between the selected readback stage and its dispatch (pass 14 user
/// layout byte 6 is 0xFF, checked by `with_compute_scope` against n1's link).
/// # Safety
/// The producer must fulfill the scope and recorder contracts below, including
/// native ownership of the earlier binds and the later ring receipt.
pub(crate) unsafe fn with_readback_scope<T>(
    binding: ReadbackContext,
    pipeline: Arc<Pipeline>,
    inputs: ReadbackInputs,
    body: impl FnOnce() -> T,
) -> Result<T> {
    let image = binding.image;
    let scope = Arc::new(ComputeScope {
        image,
        wrapper: binding.wrapper,
        context: binding.context,
        lane: binding.lane,
        stage: binding.stage,
        id: READBACK,
        set_return: SELECT_RETURN,
        user_returns: &[],
        dispatch_returns: &[RETURN],
        user_base: None,
        legacy_segments: None,
        dispatch_enabled: true,
        record: Arc::new(move |rec, request| unsafe {
            record(&pipeline, image, rec, request, &inputs)
        }),
    });
    unsafe { with_compute_scope(scope, [0; 16], body) }
}

pub(crate) struct ReadbackContext {
    pub(crate) image: usize,
    pub(crate) wrapper: usize,
    pub(crate) context: usize,
    pub(crate) lane: Lane,
    pub(crate) stage: usize,
}

/// Record the selected resolve dispatch on the native title recorder.
/// # Safety
/// The producer joined each resource to its reflected path (`BIND_SITES`) and
/// only supplies Vulkan views from this logical device and frame. The two
/// mounted push dwords are the SRT root. The descriptors below represent that
/// SRT and the producer must not pass guest address words as Vulkan push data.
/// All previous uses must be on this queue or synchronized by the owning
/// producer. A returned `Ok` proves encoding only: it notes the full recording
/// key and the verified record identity in the ring's receipts, and the
/// `028465B4` cut publishes the slot only after `frame_generation_retired`
/// reports that key retired (aborts refuse).
pub(crate) unsafe fn record(
    pipeline: &Arc<Pipeline>,
    image_base: usize,
    rec: &mut Recording<'_>,
    request: &Dispatch<'_>,
    inputs: &ReadbackInputs,
) -> Result<()> {
    ensure!(
        request.return_elf == RETURN && request.groups == [1, 1, 1],
        "not the water readback dispatch"
    );
    let key = rec
        .key
        .context("CS 1409 write needs the full recording key for its GPU receipt")?;
    ensure!(
        key == inputs.key
            && key.generation() == rec.frame
            && rec.device.handle() == pipeline.device.handle(),
        "CS 1409 recording {key:?} is not the activation frame {:?} on the pipeline device",
        inputs.key
    );
    ensure!(
        request.user[..2] == [0, 0],
        "CS 1409 received guest SRT pointer words"
    );
    let (views, count, write_slot) = inputs
        .capture
        .lock()
        .ok()
        .context("CS 1409 capture lock poisoned")?
        .complete()?;
    // Binding 7 is the raw view of the ring record the title will read: the G5 record
    // `[ring+8*slot]` at its mapping base, covering one 0x400-byte result.
    ensure!(inputs.ring != 0, "CS 1409 write without its result ring");
    let slot = unsafe { ring_write_slot(inputs.ring) };
    ensure!(
        slot == write_slot,
        "CS 1409 write cursor moved from slot {write_slot} to {slot} between bind and dispatch"
    );
    let ring_root = unsafe { super::read::<usize>(inputs.ring + 8 * slot) };
    let target = match unsafe { resolve_record(image_base, ring_root)? } {
        RecordState::Native(record) => record,
        RecordState::Stock => {
            anyhow::bail!("CS 1409 result ring slot {slot} is not a native grid root")
        }
        RecordState::Unmapped(reason) => anyhow::bail!("CS 1409 result ring slot {slot}: {reason}"),
    };
    match &views[7] {
        NativeBinding::Buffer {
            buffer,
            offset,
            range,
            shader_offset,
            ..
        } => ensure!(
            *buffer == target.mapping.buffer
                && *offset == target.mapping.base
                && *shader_offset == 0
                && *range >= RECORD_BYTES as u64
                && *range <= target.mapping.size,
            "CS 1409 binding 7 is not the G5 mapping of ring slot {slot}"
        ),
        _ => anyhow::bail!("CS 1409 binding 7 is not a buffer"),
    }
    let receipts = ring_receipts(image_base, inputs.ring)?;
    let mut bis = [vk::DescriptorBufferInfo::default(); 8];
    let mut iis = [vk::DescriptorImageInfo::default(); 8];
    for (i, view) in views.iter().enumerate() {
        match (TYPES[i], view) {
            (
                BUFFER,
                NativeBinding::Buffer {
                    buffer,
                    offset,
                    range,
                    shader_offset,
                    ..
                },
            ) => {
                ensure!(
                    *buffer != vk::Buffer::null()
                        && *shader_offset == 0
                        && *range >= 4
                        && *range <= u64::from(pipeline.limits.max_storage_buffer_range)
                        && *offset % pipeline.limits.min_storage_buffer_offset_alignment.max(1)
                            == 0,
                    "CS 1409 binding {i} has an invalid native storage buffer range"
                );
                if i == 4 {
                    ensure!(
                        *range >= u64::from(count) * 0x20,
                        "CS 1409 query span is short"
                    );
                }
                if i == 7 {
                    ensure!(*range >= 0x400, "CS 1409 result ring slot is short");
                }
                bis[i] = vk::DescriptorBufferInfo::default()
                    .buffer(*buffer)
                    .offset(*offset)
                    .range(*range);
            }
            (
                IMAGE,
                NativeBinding::Image {
                    image,
                    view,
                    usage,
                    range,
                    extent,
                    ..
                },
            ) => {
                ensure!(
                    *image != vk::Image::null()
                        && *view != vk::ImageView::null()
                        && usage.contains(vk::ImageUsageFlags::SAMPLED)
                        && range.layer_count == 1
                        && extent.depth == 1,
                    "CS 1409 binding {i} is not a sampled 2D grid"
                );
                ensure!(
                    startup_reader_chokes::tracked_upload_layout(image_base, *image)?.is_some(),
                    "CS 1409 grid {i} has no tracked producer"
                );
                iis[i] = vk::DescriptorImageInfo::default()
                    .image_view(*view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            }
            _ => anyhow::bail!("CS 1409 binding {i} has the wrong native resource class"),
        }
    }
    let sizes = [
        vk::DescriptorPoolSize::default()
            .ty(BUFFER)
            .descriptor_count(5),
        vk::DescriptorPoolSize::default()
            .ty(IMAGE)
            .descriptor_count(3),
    ];
    let device = rec.device;
    let pool = unsafe {
        device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )?
    };
    let lease = Arc::new(SetLease {
        device: device.clone(),
        pool,
        _pipeline: pipeline.clone(),
        _resources: views.clone(),
        _record: target.mapping.lease.clone(),
    });
    let sets = unsafe {
        device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&[pipeline.sets]),
        )?
    };
    let push = [0u8; PUSH_SIZE as usize];
    let direct = DirectCompute {
        pipeline: pipeline.pipeline,
        layout: pipeline.layout,
        sets: &sets,
        push: &push,
        limits: pipeline.limits.max_compute_work_group_count,
    };
    direct.validate(rec.command, request.groups)?;
    let writes: [_; 8] = std::array::from_fn(|i| {
        let d = vk::WriteDescriptorSet::default()
            .dst_set(sets[0])
            .dst_binding(i as u32)
            .descriptor_type(TYPES[i]);
        if TYPES[i] == BUFFER {
            d.buffer_info(&bis[i..=i])
        } else {
            d.image_info(&iis[i..=i])
        }
    });
    (rec.retain)(lease)?;
    for &i in &[1, 5, 6] {
        startup_reader_chokes::use_image(
            rec,
            image_base,
            &views[i],
            ImageUse::ComputeSampled,
        )?;
    }
    // Last fallible step before the infallible command encoding below: the
    // slot's receipt now names this recording generation, superseding older writes.
    receipts
        .lock()
        .ok()
        .context("CS 1409 receipt lock poisoned")?
        .encoded_record(slot, target.id, key)?;
    // Buffer dependencies are separate from the per-image layout tracker. This
    // is a same-queue dependency only; it is not a host wait or invalidation.
    let before = [vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE | vk::AccessFlags2::HOST_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .dst_access_mask(
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
        )];
    let after = [vk::BufferMemoryBarrier2::default()
        .buffer(bis[7].buffer)
        .offset(bis[7].offset)
        .size(bis[7].range)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::HOST_READ)];
    unsafe {
        device.update_descriptor_sets(&writes, &[]);
        device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(&before),
        );
        direct.encode(device, rec.command, request.groups);
        device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&after),
        );
    }
    Ok(())
}

// ------------------------------------------------------------------ producer

const PE_BIAS: usize = 0x10000;
/// `02846838`: `mov rax, [0B1775F8]` (ShallowWaterSim effect).
static EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_ShallowWaterSimEffect"));
/// `0284683F`: `movzx ecx, byte [0A8FBB36]` (technique selector).
static SELECTOR_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_ShallowWaterSimTechniqueIndex"));
/// `0284638B..028463A0`: wrapper `[0E3CF390 + 8*[ctx+12110h]]`, `ctx = [fs:0 - 28h]`.
static WRAPPER_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("AmbientComputeRbxAtJoin"));
const CTX_WRAPPER_INDEX: usize = 0x12110;
/// `028465AA`: `r13 = [r14+220740h]`.
const OWNER_RING: usize = 0x0022_0740;
pub(crate) static PRODUCER_ENTRY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CopyRetailWaterReadbackTripleToOwner"));

/// `skylinevice_water_readback_producer` / `_bind` results.
const STOCK_BODY: u32 = 0;
const HANDLED: u32 = 1;

/// `bextr ecx, [techniques + 4*selector], 0x90F` (`02846860`): bits 15..23.
pub(crate) fn technique_base(word: u32) -> usize {
    ((word >> 15) & 0x1ff) as usize
}

/// The stage `0284687C` passes to `+68`:
/// `[[eff+C60h] + 8*byte[[eff+C70h] + 24*base + 155h]]` (`02846838..02846875`).
///
/// # Safety
/// `image` is the live PE base.
unsafe fn selected_stage(image: usize) -> usize {
    unsafe {
        let effect = super::read::<usize>(image + PE_BIAS + *EFFECT_CELL);
        if effect == 0 {
            return 0;
        }
        let selector = super::read::<u8>(image + PE_BIAS + *SELECTOR_CELL) as usize;
        let techniques = super::read::<usize>(effect + 0xc68);
        let stages = super::read::<usize>(effect + 0xc60);
        let passes = super::read::<usize>(effect + 0xc70);
        if techniques == 0 || stages == 0 || passes == 0 {
            return 0;
        }
        let base = technique_base(super::read::<u32>(techniques + 4 * selector));
        let index = super::read::<u8>(passes + 24 * base + 0x155) as usize;
        super::read::<usize>(stages + 8 * index)
    }
}

/// One CS 1409 pipeline per (mounted readiness, logical device). Entries are never dropped
/// here: a `Pipeline` destroys its handles on drop, and a recreated device must not see a
/// stale destroy (device teardown drain is the renderer owner's job).
fn pipeline_for(db: &Arc<EffectReadiness>) -> Result<Arc<Pipeline>> {
    use ash::vk::Handle as _;
    static PIPELINES: Mutex<Vec<((usize, u64), Arc<Pipeline>)>> = Mutex::new(Vec::new());
    let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.handle().as_raw()))?;
    let id = (Arc::as_ptr(db) as usize, device);
    let mut cache = PIPELINES
        .lock()
        .ok()
        .context("CS 1409 pipeline cache poisoned")?;
    if let Some((_, pipeline)) = cache.iter().find(|(key, _)| *key == id) {
        return Ok(pipeline.clone());
    }
    let pipeline = Pipeline::build(db)?;
    cache.push((id, pipeline.clone()));
    Ok(pipeline)
}

/// The proved identity of one `02846300` call, taken before its body runs.
struct Activation {
    context: ReadbackContext,
    ring: usize,
    key: sv_frame::FrameGeneration,
    pipeline: Arc<Pipeline>,
}

/// One open producer interval on this thread (bind cuts consult it).
struct Interval {
    image: usize,
    wrapper: usize,
    ring: usize,
    capture: Arc<Mutex<Capture>>,
}

thread_local! {
    static INTERVAL: std::cell::RefCell<Option<Interval>> = const { std::cell::RefCell::new(None) };
}

/// `None`: the selected stage is not a published native CS 1409 stage, so `02846300` runs
/// stock (its binds, `+68`, `+168` and receipt keep their stock behaviour). `Err`: the stage
/// is native but its identity, frame, ring or G5 records are not proven; nothing runs.
///
/// # Safety
/// `image` is the live PE base and `owner` the live `02846300` RDI on this guest thread.
unsafe fn activate(image: usize, owner: usize) -> Result<Option<Activation>> {
    ensure!(owner != 0, "CS 1409 producer without its owner");
    let stage = unsafe { selected_stage(image) };
    let Some((_, db, id, shell)) =
        crate::startup_output::startup_row180_passtables::native_compute_stage(image, stage)
    else {
        return Ok(None);
    };
    if shell {
        return Ok(None);
    }
    ensure!(
        id == READBACK,
        "02846300 selected native compute stage {}-{}, not CS 1409",
        id.family,
        id.ordinal
    );
    let (tls, ctx) = unsafe {
        crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image)
    };
    ensure!(tls != 0 && ctx != 0, "CS 1409 producer off a bound guest thread");
    let index = unsafe { super::read::<u32>(ctx + CTX_WRAPPER_INDEX) } as usize;
    let wrapper = unsafe { super::read::<usize>(image + PE_BIAS + (*WRAPPER_TABLE) + 8 * index) };
    // A null wrapper takes 02846ADD and never reaches +68.
    if wrapper == 0 {
        return Ok(None);
    }
    let context = unsafe { super::read::<usize>(wrapper + 8) };
    ensure!(
        context == ctx,
        "CS 1409 wrapper {wrapper:#x} wraps {context:#x}, not the thread context {ctx:#x}"
    );
    let vtable = unsafe { super::read::<usize>(wrapper) }.wrapping_sub(image + PE_BIAS);
    let lane = [Lane::Graphics, Lane::Compute]
        .into_iter()
        .find(|lane| lane.vtable() == vtable)
        .with_context(|| format!("CS 1409 wrapper vtable {vtable:#010x} is not a ctx interface"))?;
    let ring = unsafe { super::read::<usize>(owner + OWNER_RING) };
    ensure!(ring != 0, "CS 1409 owner {owner:#x} has no result ring");
    let slots = ring_slot_count(unsafe { super::read::<u32>(ring + 0x54) });
    for slot in 0..slots {
        let root = unsafe { super::read::<usize>(ring + 8 * slot) };
        match unsafe { resolve_record(image, root)? } {
            RecordState::Native(_) => {}
            RecordState::Stock => anyhow::bail!(
                "CS 1409 ring slot {slot} record {root:#x} is stock under a native CS 1409 stage"
            ),
            RecordState::Unmapped(reason) => {
                anyhow::bail!("CS 1409 ring slot {slot} record {root:#x}: {reason}")
            }
        }
    }
    let key = crate::startup_output::active_frame_generation()?;
    let pipeline = pipeline_for(&db)?;
    Ok(Some(Activation {
        context: ReadbackContext {
            image,
            wrapper,
            context,
            lane,
            stage,
        },
        ring,
        key,
        pipeline,
    }))
}

impl Activation {
    /// Run `body` (the stock `02846300` body) inside the readback scope. `Err` only before
    /// `body` ran.
    unsafe fn run(self, body: impl FnOnce()) -> Result<()> {
        let capture = Arc::new(Mutex::new(Capture::default()));
        INTERVAL.with(|cell| {
            let mut cell = cell
                .try_borrow_mut()
                .ok()
                .context("CS 1409 interval borrowed")?;
            ensure!(cell.is_none(), "nested CS 1409 producer interval");
            *cell = Some(Interval {
                image: self.context.image,
                wrapper: self.context.wrapper,
                ring: self.ring,
                capture: capture.clone(),
            });
            Ok::<(), anyhow::Error>(())
        })?;
        struct Close;
        impl Drop for Close {
            fn drop(&mut self) {
                let interval = INTERVAL.with(|cell| cell.borrow_mut().take());
                drop(interval);
            }
        }
        let _close = Close;
        let inputs = ReadbackInputs {
            capture,
            key: self.key,
            ring: self.ring,
        };
        unsafe { with_readback_scope(self.context, self.pipeline, inputs, body) }
    }
}

type StockBody = unsafe extern "sysv64" fn(usize, usize, usize);

/// Entry cut at `02846300` (keyed-target entry ABI: RDI image, ESI entry, RDX `_SAVE` spill,
/// RCX stock trampoline, R8 guest RBP). 0 replays the stock prologue unchanged; 1 = the
/// stock body ran once through `trampoline` inside the CS 1409 scope; anything else traps.
///
/// # Safety
/// The installer passes the live spill and the emitted original-prologue trampoline.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_water_readback_producer(
    image: usize,
    entry: u32,
    spill: usize,
    trampoline: usize,
    _rbp: usize,
) -> u32 {
    if image == 0 || spill == 0 || trampoline == 0 || entry as usize != *PRODUCER_ENTRY {
        return STOP;
    }
    let arg = |at: usize| unsafe { ((spill + at) as *const u64).read_unaligned() } as usize;
    // _SAVE spill: RDI +20h, RSI +28h, RDX +30h.
    let (owner, grid_a, grid_b) = (arg(0x20), arg(0x28), arg(0x30));
    let activation = match std::panic::catch_unwind(|| unsafe { activate(image, owner) }) {
        Ok(Ok(Some(activation))) => activation,
        Ok(Ok(None)) => return STOCK_BODY,
        Ok(Err(error)) => {
            eprintln!("SkylineVice CS 1409 producer refused: {error:#}");
            return STOP;
        }
        Err(_) => {
            eprintln!("SkylineVice CS 1409 producer panicked");
            return STOP;
        }
    };
    let stock: StockBody = unsafe { std::mem::transmute(trampoline) };
    // SAFETY: the trampoline is the original prologue + jump to 02846308; its owner/grid
    // arguments are the live ones. Guest callbacks inside catch their own panics.
    match unsafe { activation.run(|| stock(owner, grid_a, grid_b)) } {
        Ok(()) => HANDLED,
        Err(error) => {
            eprintln!("SkylineVice CS 1409 producer scope refused: {error:#}");
            STOP
        }
    }
}

/// # Safety
/// `spill` is the live `_SAVE` block of a `BIND_SITES` call-site thunk.
unsafe fn bind(image: usize, site: u32, spill: usize) -> Result<u32> {
    let site = BIND_SITES
        .iter()
        .find(|s| s.elf == site)
        .with_context(|| format!("unknown CS 1409 bind site {site:#010x}"))?;
    let Some((wrapper, ring, capture)) = INTERVAL.with(|cell| {
        cell.borrow()
            .as_ref()
            .filter(|interval| interval.image == image)
            .map(|interval| (interval.wrapper, interval.ring, interval.capture.clone()))
    }) else {
        return Ok(STOCK_BODY);
    };
    let reg = |at: usize| unsafe { ((spill + at) as *const u64).read_unaligned() } as usize;
    // _SAVE spill: R8 +18h, RDI +20h, RSI +28h, RDX +30h, RCX +38h.
    let (r8, rdi, rsi, rdx, rcx) = (reg(0x18), reg(0x20), reg(0x28), reg(0x30), reg(0x38));
    ensure!(
        rdi == wrapper,
        "CS 1409 bind {:#010x} on wrapper {rdi:#x}, not the interval's {wrapper:#x}",
        site.elf
    );
    let semantic = unsafe { super::read::<u16>(image + PE_BIAS + site.cell as usize) };
    ensure!(
        rsi as u16 == semantic,
        "CS 1409 bind {:#010x} semantic {:#x} is not cell {:#010x} ({semantic:#x})",
        site.elf,
        rsi as u16,
        site.cell
    );
    let bytes = |len: usize| -> Result<&[u8]> {
        if len == 0 {
            return Ok(&[]);
        }
        ensure!(rdx != 0 && len <= 0x10000, "CS 1409 bind {:#010x} bytes {rdx:#x}+{len:#x}", site.elf);
        // SAFETY: the title passes `len` readable CPU bytes at `rdx` for this call.
        Ok(unsafe { std::slice::from_raw_parts(rdx as *const u8, len) })
    };
    let bound = match site.kind {
        BindKind::Constants(_) => Bound::Bytes(bytes(rcx)?),
        BindKind::Query => Bound::Query {
            bytes: bytes(rcx)?,
            stride: r8 as u32 as usize,
        },
        BindKind::Texture => Bound::Native(
            startup_reader_chokes::resolve_binding(image, rdx)?
                .with_context(|| format!("CS 1409 grid {rdx:#x} has no native owner"))?,
        ),
        BindKind::ResultView => {
            let slot = unsafe { ring_write_slot(ring) };
            let view = unsafe { super::read::<usize>(ring + 0x58 + 8 * slot) };
            ensure!(
                rdx == view,
                "CS 1409 result view {rdx:#x} is not write slot {slot}'s view {view:#x}"
            );
            Bound::ResultView {
                slot,
                binding: startup_reader_chokes::resolve_binding(image, view)?
                    .with_context(|| format!("CS 1409 result view {view:#x} has no native owner"))?,
            }
        }
    };
    capture
        .lock()
        .ok()
        .context("CS 1409 capture lock poisoned")?
        .bind(site, bound, &mut |bytes| {
            let slice = crate::startup_reader_draws::upload(
                image,
                bytes,
                vk::BufferUsageFlags::STORAGE_BUFFER,
            )?;
            Ok(NativeBinding::Buffer {
                owner: "cs1409_inputs",
                buffer: slice.buffer,
                offset: slice.offset,
                range: slice.range,
                element_stride: None,
                shader_offset: 0,
                format: None,
                lease: slice.lease,
            })
        })?;
    Ok(HANDLED)
}

/// Call-site cut at each `BIND_SITES` `call [rax+slot]`: RDI image, ESI site ELF, RDX `_SAVE`
/// spill. 0 = no CS 1409 interval on this thread: replay the stock call. 1 = captured
/// natively, skip the stock bind. Anything else traps.
///
/// # Safety
/// The installer passes the live spill of the checked call site.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_water_readback_bind(
    image: usize,
    site: u32,
    spill: usize,
) -> u32 {
    if image == 0 || spill == 0 {
        return STOP;
    }
    match std::panic::catch_unwind(|| unsafe { bind(image, site, spill) }) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice CS 1409 bind {site:#010x} refused: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice CS 1409 bind {site:#010x} panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `028465B4..028465F9`: the title copies the 0x400-byte CS 1409 record only after the GPU
    /// retired the recording that last wrote that ring slot. Never the seed copy, never an older
    /// generation of a re-encoded slot, and never before the completion of the matching one.
    #[test]
    fn water_readback_waits_for_matching_generation() -> Result<()> {
        let seed = [0xAAu8; RECORD_BYTES]; // 025D35E0's seed copy of owner+220340h
        let first: [u8; RECORD_BYTES] = std::array::from_fn(|i| (i * 7 + 1) as u8);
        let second: [u8; RECORD_BYTES] = std::array::from_fn(|i| (i * 13 + 5) as u8);
        let mut receipts = ResultReceipts::<u64>::default();
        let mut root = seed;
        let mut asked = Vec::new();
        let mut copies = 0;

        // Unwritten slot: no synthetic record, no completion query, no GPU read.
        let got = receipts.publish(
            1,
            &mut |g| {
                asked.push(g);
                Ok(true)
            },
            &mut |_| {
                copies += 1;
                Ok(())
            },
            &mut root,
        )?;
        assert_eq!((got, copies), (None, 0));
        assert!(asked.is_empty() && root == seed);

        // Written on generation 5, not yet retired: nothing is read or published.
        receipts.encoded(1, 5)?;
        let mut done = 4u64;
        let mut gpu = first;
        let read = |receipts: &ResultReceipts<u64>,
                        root: &mut [u8; RECORD_BYTES],
                        done: u64,
                        gpu: &[u8; RECORD_BYTES],
                        asked: &mut Vec<u64>,
                        copies: &mut usize| {
            receipts.publish(
                1,
                &mut |g| {
                    asked.push(g);
                    Ok(g <= done)
                },
                &mut |out| {
                    *copies += 1;
                    *out = *gpu;
                    Ok(())
                },
                root,
            )
        };
        assert_eq!(read(&receipts, &mut root, done, &gpu, &mut asked, &mut copies)?, None);
        assert_eq!((asked.as_slice(), copies), (&[5u64][..], 0));
        assert!(root == seed, "published before generation 5 retired");

        // Generation 5 retired: the real record is published, once per read.
        done = 5;
        assert_eq!(read(&receipts, &mut root, done, &gpu, &mut asked, &mut copies)?, Some(5));
        assert_eq!(copies, 1);
        assert!(root == first);

        // Re-encoded on generation 7 while 6 is the last retired: the slot range is being
        // rewritten, so neither the generation-5 bytes nor partial generation-7 bytes appear.
        receipts.encoded(1, 7)?;
        gpu = second;
        done = 6;
        assert_eq!(read(&receipts, &mut root, done, &gpu, &mut asked, &mut copies)?, None);
        assert_eq!((asked.last(), copies), (Some(&7), 1));
        assert!(root == first, "stale or in-flight record published");

        done = 7;
        assert_eq!(read(&receipts, &mut root, done, &gpu, &mut asked, &mut copies)?, Some(7));
        assert!(root == second);

        // An unknown or failed completion query is a refusal, not a publication.
        receipts.encoded(1, 9)?;
        let err = receipts.publish(
            1,
            &mut |_| anyhow::bail!("unknown frame submission"),
            &mut |_| unreachable!("GPU bytes read without a receipt"),
            &mut root,
        );
        assert!(err.is_err() && root == second);
        // Generations only move forward per slot; other slots are independent.
        assert!(receipts.encoded(1, 9).is_err());
        assert!(receipts.encoded(RING_SLOTS, 10).is_err());
        assert_eq!(
            receipts.publish(0, &mut |_| Ok(true), &mut |_| Ok(()), &mut root)?,
            None
        );
        Ok(())
    }

    use ash::vk::Handle as _;

    /// Ring receipts end with their shell and with the device; other rings keep theirs.
    #[test]
    fn water_ring_receipts_retire_with_shell_and_device() -> Result<()> {
        let (image, a, b) = (0x7700_0000usize, 0x7700_1000usize, 0x7700_2000usize);
        let first = ring_receipts(image, a)?;
        assert!(Arc::ptr_eq(&first, &ring_receipts(image, a)?));
        ring_receipts(image, b)?;
        assert!(retire_ring(image, a));
        assert!(!retire_ring(image, a), "retiring twice is a no-op");
        assert!(existing_ring_receipts(image, a)?.is_none());
        assert!(existing_ring_receipts(image, b)?.is_some());
        assert!(!Arc::ptr_eq(&first, &ring_receipts(image, a)?), "a recycled ring inherited receipts");
        assert!(retire_ring(image, a) && retire_ring(image, b));
        Ok(())
    }

    fn backing(buffer: u64, base: u64, size: u64, generation: u64) -> crate::startup_prim_rawview::RootBacking {
        crate::startup_prim_rawview::RootBacking {
            buffer: vk::Buffer::from_raw(buffer),
            base,
            size,
            generation,
            lease: Arc::new(()),
        }
    }

    fn mapping(buffer: u64, base: u64, size: u64, generation: u64, host: usize) -> RecordMapping {
        RecordMapping {
            buffer: vk::Buffer::from_raw(buffer),
            base,
            size,
            generation,
            host,
            coherent: true,
            lease: Arc::new(()),
        }
    }

    /// The G5 mapping must name the same slice as the grid-root backing (buffer, absolute base,
    /// logical size, generation), be HOST_COHERENT, and be exactly what the engine record's
    /// `+18h` hands the stock `028465EE` copy. Any disagreement refuses.
    #[test]
    fn water_record_mapping_contract_refuses_foreign_or_noncoherent() -> Result<()> {
        let fields = RecordFields { count: 0x100, stride: 4, host: 0x7000_0400 };
        let root = backing(9, 0x400, 0x400, 3);
        verify_mapping(0x1000, &root, &mapping(9, 0x400, 0x400, 3, 0x7000_0400), fields)?;
        // A stride word with high flag bits still counts `& 0xFFF` (028465D1).
        verify_mapping(0x1000, &root, &mapping(9, 0x400, 0x400, 3, 0x7000_0400),
            RecordFields { stride: 0x8004, ..fields })?;
        for bad in [
            mapping(8, 0x400, 0x400, 3, 0x7000_0400),  // other buffer
            mapping(9, 0, 0x400, 3, 0x7000_0400),      // slab base dropped
            mapping(9, 0x400, 0x800, 3, 0x7000_0400),  // other logical size
            mapping(9, 0x400, 0x400, 4, 0x7000_0400),  // recycled backing
            mapping(9, 0x400, 0x400, 3, 0x7000_0000),  // +18h is not buffer[base]
            mapping(9, 0x400, 0x400, 3, 0),            // unmapped
            RecordMapping { coherent: false, ..mapping(9, 0x400, 0x400, 3, 0x7000_0400) },
            mapping(0, 0x400, 0x400, 3, 0x7000_0400),  // null buffer on both sides
        ] {
            let both_null = backing(bad.buffer.as_raw(), bad.base, bad.size, bad.generation);
            let against = if bad.buffer == vk::Buffer::null() { &both_null } else { &root };
            assert!(verify_mapping(0x1000, against, &bad, fields).is_err(), "accepted {:?}+{:#x}", bad.buffer, bad.base);
        }
        // Not one 0x400 slice: refused even with a matching mapping.
        assert!(verify_mapping(0x1000, &root, &mapping(9, 0x400, 0x400, 3, 0x7000_0400),
            RecordFields { count: 0x80, ..fields }).is_err());
        Ok(())
    }

    /// A receipt names the record identity it wrote. The same ring slot read through a recycled
    /// record (same address, new backing generation) or another record is not ready, and the
    /// completion oracle is never asked for it: an old write is never published as its result.
    #[test]
    fn water_receipt_refuses_recycled_record_identity() -> Result<()> {
        let mut receipts = ResultReceipts::<u64>::default();
        let written = RecordId { root: 0x5000, generation: 7 };
        receipts.encoded_record(2, written, 11)?;
        let asked = std::cell::RefCell::new(Vec::new());
        let mut oracle = |k: u64| {
            asked.borrow_mut().push(k);
            Ok(true)
        };
        assert_eq!(receipts.admit(2, Some(RecordId { generation: 8, ..written }), &mut oracle)?, None);
        assert_eq!(receipts.admit(2, Some(RecordId { root: 0x6000, ..written }), &mut oracle)?, None);
        assert_eq!(receipts.admit(1, Some(written), &mut oracle)?, None);
        assert!(asked.borrow().is_empty(), "completion asked for a foreign record");
        assert_eq!(receipts.admit(2, Some(written), &mut oracle)?, Some(11));
        // A recycled record may be written from a fresh key history; the same record may not go back.
        receipts.encoded_record(2, RecordId { generation: 8, ..written }, 3)?;
        assert!(receipts.encoded_record(2, RecordId { generation: 8, ..written }, 3).is_err());
        assert_eq!(receipts.admit(2, Some(written), &mut |_| Ok(true))?, None);
        Ok(())
    }

    /// The eight `02846300` bind sites cover each CS 1409 descriptor exactly once with the
    /// right class, and the FXDB extension order (hash column) packed with natural sizes
    /// reproduces the reflected SRT paths of their bindings.
    #[test]
    fn water_bind_sites_join_srt_paths() {
        let mut seen = [false; 8];
        for site in BIND_SITES.iter() {
            assert!(!std::mem::replace(&mut seen[site.binding], true), "binding {} twice", site.binding);
            let ty = match site.kind {
                BindKind::Texture => IMAGE,
                _ => BUFFER,
            };
            assert_eq!(TYPES[site.binding], ty, "site {:#010x}", site.elf);
            // Constants are reached through an SRT pointer hop; the rest are inline.
            assert_eq!(PATHS[site.binding].0.is_some(), matches!(site.kind, BindKind::Constants(_)));
        }
        assert!(seen.iter().all(|s| *s));
        // Mounted CS 1409 resource extension order (r55_n2_ctx_checks.verify_fxdb).
        let ext = [0x824e_8435u32, 0xee10_59b3, 0x8e0b_d7ce, 0x97ae_0023, 0xfd73_2c1b, 0xa96b_9cf4, 0x5cdc_63c0, 0xf9af_7960];
        let mut inline = 0u32;
        let mut hop = 0x80u32;
        for hash in ext {
            let site = BIND_SITES.iter().find(|s| s.hash == hash).expect("hash has a bind site");
            let path = PATHS[site.binding];
            match site.kind {
                BindKind::Constants(_) => {
                    assert_eq!(path, (Some(hop), 0), "constant {hash:#010x}");
                    hop += 8;
                }
                kind => {
                    assert_eq!(path, (None, inline), "{kind:?} {hash:#010x}");
                    inline += if kind == BindKind::Texture { 0x20 } else { 0x10 };
                }
            }
        }
        assert_eq!((inline, hop), (0x80, 0x98));
        // `bextr ecx, word, 0x90F` (02846860) = bits 15..23.
        assert_eq!(technique_base(0x00ff_8000), 0x1ff);
        assert_eq!(technique_base(0x0100_7fff), 0);
    }

    fn buffer(raw: u64, range: u64) -> NativeBinding {
        NativeBinding::Buffer {
            owner: "test",
            buffer: vk::Buffer::from_raw(raw),
            offset: 0,
            range,
            element_stride: None,
            shader_offset: 0,
            format: None,
            lease: Arc::new(()),
        }
    }

    fn grid(raw: u64) -> NativeBinding {
        NativeBinding::Image {
            owner: "test", dimensions: (1, 1),
            role: startup_reader_chokes::ImageRole::Sampled,
            image: vk::Image::from_raw(raw),
            view: vk::ImageView::from_raw(raw + 100),
            format: vk::Format::R32_SFLOAT,
            extent: vk::Extent3D { width: 64, height: 64, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default(),
            clear: None,
            lease: Arc::new(()),
        }
    }

    fn site(binding: usize) -> &'static BindSite {
        BIND_SITES.iter().find(|s| s.binding == binding).unwrap()
    }

    /// The dispatch only records with all eight natively captured inputs; the count block must
    /// equal the bound query rows; each input is bound once with its own class and size. A
    /// zero-row span still gets a nonempty native range.
    #[test]
    fn water_capture_requires_every_binding_and_matching_count() -> Result<()> {
        let uploads = std::cell::RefCell::new(Vec::new());
        let mut upload = |bytes: &[u8]| {
            uploads.borrow_mut().push(bytes.len());
            Ok(buffer(50 + uploads.borrow().len() as u64, bytes.len() as u64))
        };
        let rows = [0u8; 3 * QUERY_STRIDE];
        let mut count = [0u8; 0x10];
        count[..4].copy_from_slice(&3u32.to_le_bytes());
        let mut capture = Capture::default();
        capture.bind(site(0), Bound::Bytes(&[0; 0x70]), &mut upload)?;
        capture.bind(site(2), Bound::Bytes(&[0; 0x10]), &mut upload)?;
        for b in [1, 5, 6] {
            capture.bind(site(b), Bound::Native(grid(b as u64)), &mut upload)?;
        }
        assert!(capture.complete().is_err(), "dispatched without every binding");
        capture.bind(site(7), Bound::ResultView { slot: 1, binding: buffer(7, 0x400) }, &mut upload)?;
        capture.bind(site(4), Bound::Query { bytes: &rows, stride: QUERY_STRIDE }, &mut upload)?;
        capture.bind(site(3), Bound::Bytes(&count), &mut upload)?;
        let (_, n, slot) = capture.complete()?;
        assert_eq!((n, slot), (3, 1));
        assert_eq!(*uploads.borrow(), [0x70, 0x10, 0x60, 0x10]);
        // Rebinding the same descriptor in one interval refuses.
        assert!(capture.bind(site(1), Bound::Native(grid(9)), &mut upload).is_err());

        let mut mismatch = Capture::default();
        count[..4].copy_from_slice(&2u32.to_le_bytes());
        mismatch.bind(site(4), Bound::Query { bytes: &rows, stride: QUERY_STRIDE }, &mut upload)?;
        mismatch.bind(site(3), Bound::Bytes(&count), &mut upload)?;
        for b in [0usize, 2] {
            let size = if b == 0 { 0x70 } else { 0x10 };
            mismatch.bind(site(b), Bound::Bytes(&vec![0; size]), &mut upload)?;
        }
        for b in [1, 5, 6] {
            mismatch.bind(site(b), Bound::Native(grid(b as u64)), &mut upload)?;
        }
        mismatch.bind(site(7), Bound::ResultView { slot: 0, binding: buffer(7, 0x400) }, &mut upload)?;
        assert!(mismatch.complete().is_err(), "count block 2 accepted with 3 bound rows");

        let mut wrong = Capture::default();
        assert!(wrong.bind(site(0), Bound::Bytes(&[0; 0x10]), &mut upload).is_err());
        assert!(wrong.bind(site(5), Bound::Native(buffer(1, 4)), &mut upload).is_err());
        assert!(wrong.bind(site(7), Bound::ResultView { slot: 0, binding: grid(1) }, &mut upload).is_err());
        assert!(wrong.bind(site(4), Bound::Query { bytes: &rows[..0x18], stride: QUERY_STRIDE }, &mut upload).is_err());
        assert!(wrong.bind(site(4), Bound::Query { bytes: &rows, stride: 0x10 }, &mut upload).is_err());
        let before = uploads.borrow().len();
        wrong.bind(site(4), Bound::Query { bytes: &[], stride: QUERY_STRIDE }, &mut upload)?;
        assert_eq!((uploads.borrow().len() - before, uploads.borrow().last().copied()), (1, Some(QUERY_STRIDE)));
        assert_eq!(wrong.rows, Some(0));
        Ok(())
    }
}
