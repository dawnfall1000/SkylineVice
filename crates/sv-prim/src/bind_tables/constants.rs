//! S3 CN-A / CN-C / CN-D / CN-F / CN-G: constants published into the frame ring.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::vk;

use super::ring::{FrameRing, RingSlice};
use super::table::{BindTables, Route, SlotClass, TexelView, TransientConst, TransientSlice, slot_of};
use crate::startup_reader_draws::BufferSlice;

/// Opaque token `00090520` returns (only ever fed to `Replace*ConstantSlotRef`): `generation << 1 | 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConstToken(NonZeroU64);

impl ConstToken {
    fn of_gen(generation: u64) -> Self {
        ConstToken(NonZeroU64::new((generation << 1) | 1).expect("odd value is nonzero"))
    }

    pub fn raw(self) -> u64 {
        self.0.get()
    }

    pub fn generation(self) -> u64 {
        self.0.get() >> 1
    }

    pub fn from_raw(raw: u64) -> Option<Self> {
        (raw & 1 == 1).then(|| ConstToken(NonZeroU64::new(raw).expect("odd value is nonzero")))
    }
}

/// CN-A `publish_transient`: `00090520(ctx, id, src, bytes)` / `000B4DF0` (gfx) / `000E70B0`,
/// `003EDA30` (compute).
///
/// * `src.is_empty()`: a bound class-3 slot is cleared (dirty `0x1000 << lane`, pending cell 0);
///   an already null slot is untouched; returns `None` (stock returns 0).
/// * otherwise the bytes are copied **now** into one ring slice (the title passes stack
///   temporaries), shared by every routed domain; `c3[id >> 2]` becomes `Transient`, the record
///   cell gets `vec4 = bytes >> 4`, `flags = old & 0xF000 | 0x10`, dirty `0x1000 << lane`.
///   The slice range is the byte count rounded up to 16 (a vec4 read of the last row stays in
///   range). Returns the token. No id-0 skip: stock publishes whatever slot it is given.
pub fn publish_transient(tables: &mut BindTables, route: Route, ring: &mut FrameRing, id: u16, src: &[u8]) -> Result<Option<ConstToken>> {
    ensure!(slot_of(id) < SlotClass::C3.slots(), "constant semantic id {id:#x} is outside the class-3 table");
    if src.is_empty() {
        for d in tables.domains_mut(route)? {
            d.unpublish_c3(id)?;
        }
        return Ok(None);
    }
    let bytes = u32::try_from(src.len()).context("constant publish larger than 4 GiB")?;
    let slice = ring.write(src, u64::from(bytes).div_ceil(16) * 16)?;
    let generation = slice.generation;
    let t = Arc::new(TransientConst { slice: TransientSlice::Ring(slice), vec4: bytes >> 4, bytes, generation, view: None });
    for d in tables.domains_mut(route)? {
        d.publish_c3(id, t.clone())?;
    }
    Ok(Some(ConstToken::of_gen(generation)))
}

/// Shared preflight at producer and apply, so a failed range cannot be deferred past NATIVE.
pub fn validate_recording_c3_slice(slice: &BufferSlice, bytes: u32) -> Result<()> {
    ensure!(slice.buffer != vk::Buffer::null() && bytes != 0
        && slice.range == u64::from(bytes).div_ceil(16) * 16
        && slice.offset.checked_add(slice.range).is_some(), "invalid recording C3 slice range or buffer");
    Ok(())
}

/// CN-A publication into exactly the compute domain, backed by an immutable upload already
/// retained on the producer's recording. No ring pages, CPU pointers or pending lengths.
pub fn publish_recording_c3(tables: &mut BindTables, id: u16, upload: Option<(BufferSlice, u32, u64)>) -> Result<()> {
    publish_recording_c3_to(tables, Route::ComputeOnly, id, upload)
}

/// Shared token space for compute uploads and leased graphics uniforms.
pub fn next_recording_generation() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1 << 62);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Publish an existing recording lease to the domains selected by the engine.
pub fn publish_recording_c3_to(tables: &mut BindTables, route: Route, id: u16, upload: Option<(BufferSlice, u32, u64)>) -> Result<()> {
    let domains = tables.domains_mut(route)?;
    for domain in domains {
        match &upload {
            None => { domain.unpublish_c3(id)?; }
            Some((slice, bytes, generation)) => {
                validate_recording_c3_slice(slice, *bytes)?;
                domain.publish_c3(id, Arc::new(TransientConst {
                    slice: TransientSlice::Recording(slice.clone()), vec4: bytes >> 4,
                    bytes: *bytes, generation: *generation, view: None,
                }))?;
                domain.clear_pending(SlotClass::C3, slot_of(id))?;
            }
        }
    }
    Ok(())
}

/// The callers' `Replace*ConstantSlotRef(ctx, slot, tok); len_b[slot] = 0` after a publish:
/// no refcount, only the pending cell. A token that is not the slot's current publish is
/// logged once (the title kept an older token) and still clears the cell, as stock does.
pub fn retain_slot_token(tables: &mut BindTables, route: Route, slot: usize, token: Option<ConstToken>) -> Result<()> {
    for d in tables.domains_mut(route)? {
        if let Some(tok) = token {
            let current = d.record(slot).map(|r| r.generation);
            if current != Some(tok.generation()) {
                sv_core::startup_guard_log::observe_once("bind-tables stale constant token", slot as u64, || {
                    format!("SkylineVice bind tables: constant slot {slot} retains token {:#x} but holds publish {current:?}; continues", tok.raw())
                });
            }
        }
        d.clear_pending(SlotClass::C3, slot)?;
    }
    Ok(())
}

/// What [`finalize_slot_ref`] did on the routed domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRefFinal {
    /// Pending CPU metadata cleared; the binding is unchanged.
    Cleared,
    /// At least one domain holds `Bound::PendingCpu`, whose pending length is how its consumer
    /// reads the CPU bytes: kept as is on that domain (the others were cleared).
    KeptPendingCpu,
    /// At least one domain holds another publish than the receipt's generation: nothing was
    /// cleared there, the binding and its pending metadata are kept (t_e36e5291).
    KeptOtherPublish,
}

/// Null-context continuation of a publication (t_38861195, contract
/// `null-ctx-constants-and-release.md` section 2): the stock callers'
/// `Replace*SlotRef(ctx, slot, receipt); pending[slot] = 0` on the native table the publication
/// went to. The publication already replaced the slot binding (the replaced binding's lease went
/// with the swap; recorded work keeps its own clones), so this clears the pending CPU metadata
/// only and the new binding survives. `generation` = the publication's own generation when it
/// has one: a domain whose slot holds a different publish is the receipt of another
/// publication, so nothing is cleared there (logged once; binding and pending metadata kept).
/// Class 1/2 (`C12`) has no pending cell.
pub fn finalize_slot_ref(tables: &mut BindTables, route: Route, class: SlotClass, slot: usize, generation: Option<u64>) -> Result<SlotRefFinal> {
    ensure!(class != SlotClass::C12, "class 1/2 slots have no pending cell");
    ensure!(slot < class.slots(), "slot {slot} outside the {class:?} table");
    let mut outcome = SlotRefFinal::Cleared;
    for d in tables.domains_mut(route)? {
        if let Some(expected) = generation {
            let current = match (class, d.get(class, slot)) {
                (_, Some(super::table::Bound::Transient(t))) => Some(t.generation),
                (SlotClass::C3, _) => d.record(slot).map(|r| r.generation).filter(|&g| g != 0),
                _ => None,
            };
            if current != Some(expected) {
                sv_core::startup_guard_log::observe_once("bind-tables slot-ref continuation of another publish", slot as u64, || {
                    format!("SkylineVice bind tables: {class:?} slot {slot} continuation of publish {expected} finds {current:?}; nothing cleared, binding kept")
                });
                outcome = SlotRefFinal::KeptOtherPublish;
                continue;
            }
        }
        if matches!(d.get(class, slot), Some(super::table::Bound::PendingCpu { .. })) {
            if outcome == SlotRefFinal::Cleared {
                outcome = SlotRefFinal::KeptPendingCpu;
            }
            continue;
        }
        d.clear_pending(class, slot)?;
    }
    Ok(outcome)
}

// ------------------------------------------------------------------ CN-G typed buffer views

/// Engine format code of a raw buffer (`0x27`).
pub const ENGINE_FORMAT_RAW: u8 = 0x27;
/// The format switch of `00090C10` / `0135FE50` (besides raw 0x27).
/// Case labels of the 00090C10 format switch (pseudoc/00/00090C10.c lines 424-620).
pub const CN_G_FORMAT_CODES: &[u8] = &[
    0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x10, 0x11, 0x12, 0x14, 0x15, 0x16,
    0x18, 0x19, 0x1A, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2A,
];

/// `(stride, native format)` of a CN-G view: raw = stride as given (1 when 0), no format;
/// typed = `vk_formats` (identity swizzle only: a texel buffer view cannot route lanes),
/// `stride == 0` derives the element size from the format.
pub fn typed_view(fmt: u8, stride: u32) -> Result<TexelView> {
    if fmt == ENGINE_FORMAT_RAW {
        return Ok(TexelView { stride: stride.max(1), format: None });
    }
    ensure!(CN_G_FORMAT_CODES.contains(&fmt), "engine buffer format {fmt:#x} is not an arm of the 00090C10 format switch");
    let native = sv_vkcore::vk_formats::engine_format_to_vk(fmt, 0).with_context(|| format!("engine buffer format {fmt:#x} has no native format"))?;
    let id = vk::ComponentSwizzle::IDENTITY;
    let sw = native.swizzle;
    ensure!(
        [sw.r, sw.g, sw.b, sw.a] == [id; 4],
        "engine buffer format {fmt:#x} needs lane route {sw:?}, which a texel buffer view cannot express"
    );
    let stride = if stride == 0 { native.bytes_per_block } else { stride };
    Ok(TexelView { stride, format: Some(native.format) })
}

/// The view `00090C10` builds, in stock order (pseudo-C 398-413): `fmt == 0x27` is raw (stride
/// ignored beyond the element size), **otherwise `stride != 0` is a structured view
/// `{num_records = bytes / stride, stride}` and the format is ignored**; only `stride == 0` reaches
/// the format switch.
pub fn publish_view(fmt: u8, stride: u32) -> Result<TexelView> {
    if fmt != ENGINE_FORMAT_RAW && stride != 0 {
        return Ok(TexelView { stride, format: None });
    }
    typed_view(fmt, stride)
}

/// CN-G `00090C10(ctx, id, src, bytes, stride, fmt)` (six arguments, no seventh): copy now, bind
/// at class 0 as a transient slice with its view. Empty `src` is the stock `bytes == 0` path
/// (clears the slot, never reads the format). A `stride == 0` format without a texel-buffer
/// route is the entry's named refusal (the stock continuation would reach the console
/// descriptor packer). The stock return value (a ring-block address, or 0) is not minted: the
/// entry returns 0 and the companion `0092E0D0` release treats 0 as "no ref".
pub fn publish_typed_view(tables: &mut BindTables, route: Route, ring: &mut FrameRing, id: u16, src: &[u8], stride: u32, fmt: u8) -> Result<()> {
    if id == 0 {
        return Ok(());
    }
    if src.is_empty() {
        tables.bind_null(route, SlotClass::C0, id)?;
        return Ok(());
    }
    let view = publish_view(fmt, stride)?;
    let bytes = u32::try_from(src.len()).context("typed view publish larger than 4 GiB")?;
    let slice = ring.write(src, u64::from(bytes).div_ceil(16) * 16)?;
    let generation = slice.generation;
    let t = Arc::new(TransientConst { slice: TransientSlice::Ring(slice), vec4: bytes >> 4, bytes, generation, view: Some(view) });
    tables.bind(route, SlotClass::C0, id, super::table::Bound::Transient(t))?;
    Ok(())
}

// ------------------------------------------------------------------ CN-C SH user data

/// User dwords kept per domain (the shadow `ctx+0x1E248`; 64 covers every stage table).
pub const USER_DWORDS: usize = 64;

/// CN-C sticky scalar arguments: values survive a pipeline switch and are re-pushed.
#[derive(Clone, Debug)]
pub struct UserDataShadow {
    words: [u32; USER_DWORDS],
    valid: u64,
}

impl Default for UserDataShadow {
    fn default() -> Self {
        UserDataShadow { words: [0; USER_DWORDS], valid: 0 }
    }
}

impl UserDataShadow {
    /// `001537B0(ctx, values, count, base)`: `limit` = the stage table's user dword count
    /// (`P+264 -> +7`); writes past it are refused (original failure path).
    pub fn set_scalars(&mut self, base: u32, values: &[u32], limit: u32) -> Result<()> {
        let end = u64::from(base) + values.len() as u64;
        ensure!(end <= u64::from(limit.min(USER_DWORDS as u32)), "user data {base}+{} exceeds the stage's {limit} user dwords", values.len());
        for (i, v) in values.iter().enumerate() {
            let at = base as usize + i;
            self.words[at] = *v;
            self.valid |= 1 << at;
        }
        Ok(())
    }

    pub fn get(&self, dword: u32) -> Option<u32> {
        let i = dword as usize;
        (i < USER_DWORDS && self.valid & (1 << i) != 0).then(|| self.words[i])
    }

    /// Push-constant bytes for a pass: `reads` = (user dword, push byte offset) from the
    /// reflection join. A read dword never written is refused; `push_size` bounds the block.
    pub fn push_block(&self, reads: &[(u32, u32)], push_size: u32) -> Result<Vec<u8>> {
        let mut out = vec![0u8; push_size as usize];
        for &(dword, offset) in reads {
            let v = self.get(dword).with_context(|| format!("lowered program reads user dword {dword}, which no scalar write set"))?;
            let o = offset as usize;
            ensure!(o % 4 == 0 && o + 4 <= out.len(), "push offset {offset} of user dword {dword} is outside the {push_size}-byte block");
            out[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        Ok(out)
    }
}

/// CN-C on a routed domain set.
pub fn set_scalars(tables: &mut BindTables, route: Route, base: u32, values: &[u32], limit: u32) -> Result<()> {
    for d in tables.domains_mut(route)? {
        d.user_data.set_scalars(base, values, limit)?;
    }
    Ok(())
}

// ------------------------------------------------------------------ CN-D frame constant rows

/// `01208090`: one rotating row is `memcpy(dst, src, 2044)` (`g_ambientCameraConstantPool`, stride 0x7FC).
pub const FRAME_ROW_BYTES: usize = 0x7FC;

/// `SelectRotatingRootChildByLiveSerial`: `serial % 3`.
pub const fn rotating_lane(serial: u64) -> u8 {
    (serial % 3) as u8
}

struct RowCell {
    bytes: Box<[u8; FRAME_ROW_BYTES]>,
    slice: RingSlice,
    frame: u64,
}

/// Frame-constant row registry (`(root, serial % 3) -> slice`). A row whose bytes are
/// unchanged reuses its slice within the same recording; a new recording copies it again
/// (ring slices retire with their recording).
#[derive(Default)]
pub struct FrameRows {
    rows: HashMap<(u32, u8), RowCell>,
}

impl FrameRows {
    /// Returns the slice and whether bytes were uploaded.
    pub fn publish_row(&mut self, ring: &mut FrameRing, frame: u64, root: u32, serial: u64, row: &[u8]) -> Result<(RingSlice, bool)> {
        ensure!(row.len() == FRAME_ROW_BYTES, "frame constant row of {} bytes (rows are {FRAME_ROW_BYTES:#x})", row.len());
        let key = (root, rotating_lane(serial));
        if let Some(cell) = self.rows.get(&key) {
            if cell.frame == frame && cell.bytes[..] == row[..] {
                return Ok((cell.slice.clone(), false));
            }
        }
        let slice = ring.write(row, FRAME_ROW_BYTES.div_ceil(16) as u64 * 16)?;
        let mut bytes = Box::new([0u8; FRAME_ROW_BYTES]);
        bytes.copy_from_slice(row);
        self.rows.insert(key, RowCell { bytes, slice: slice.clone(), frame });
        Ok((slice, true))
    }

    pub fn row(&self, root: u32, serial: u64) -> Option<&RingSlice> {
        self.rows.get(&(root, rotating_lane(serial))).map(|c| &c.slice)
    }
}

/// CN-D row publish into the class-3 slot of `id` (the row copy the title published as a record).
pub fn publish_frame_row(
    tables: &mut BindTables,
    route: Route,
    ring: &mut FrameRing,
    rows: &mut FrameRows,
    frame: u64,
    root: u32,
    serial: u64,
    id: u16,
    row: &[u8],
) -> Result<ConstToken> {
    let (slice, _) = rows.publish_row(ring, frame, root, serial, row)?;
    let generation = slice.generation;
    let t = Arc::new(TransientConst { slice: TransientSlice::Ring(slice), vec4: (FRAME_ROW_BYTES >> 4) as u32, bytes: FRAME_ROW_BYTES as u32, generation, view: None });
    for d in tables.domains_mut(route)? {
        // Unchanged row: same generation → the change filter keeps dirty clear.
        if d.record(slot_of(id)).map(|r| r.generation) == Some(generation) {
            continue;
        }
        d.publish_c3(id, t.clone())?;
    }
    Ok(ConstToken::of_gen(generation))
}
