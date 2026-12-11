//! Terrain descriptor-table bank (r56-a2): the native owner of PS 6100 binding 1
//! (`USER[0]{0x10}+0x0[]`, the engine's global descriptor table `[0E7911F8]`) and its count
//! binding 6, for the terrain virtual-texture page draw (`0354C8BE -> 011ED3A0 -> 00074A50`).
//! Mounted as `startup_terrain_raster::bank`.
//!
//! # Evidence (static; PS 6100 `PS_VirtualTextureWrite`, family 1, blob `40000-1-6100-b744088a9bc3def3`)
//!
//! Disassembly `target/wk-r53-g5/ps6100.txt` (r53-g5 lowering input). `s[16:19]` is the V# loaded
//! from `USER[0]+0x10` (the global bank); every T# is `s_buffer_load_dwordx8 s[16], soff = index << 5`,
//! so the array index is the stock heap index `(T# address - [0E7911F8]) >> 5`
//! (`startup_default_slots::stock_heap_index`). The index dwords come from exactly two buffers:
//!
//! | source | byte | PCs (load .. T# fetch) | use |
//! |---|---|---|---|
//! | constants `USER[4]+0x0` (`s[32:35]`) | `+0x144` | `0x024 .. 0x03C`, sample_l `0x09C` | indirection texture (tile-row selector) |
//! | constants | `+0x14C` | `0x2D4 .. 0x2FC`, sample_a `0x318` | lane-uniform layer sample (r53-g5 `lane_uniform`) |
//! | constants | `+0x140` | `0x3F0 .. 0x424`, sample_l `0x42C..0x444` | three explicit-LOD samples |
//! | constants | `+0x150` | `0x454 .. 0x48C`, sample_a `0x9B0` | blend sample |
//! | tile rows `USER[4]+0x20` (`s[20:23]`, `idxen`) | `+0x78` | `0x0C8`/`0x150`/`0x1D8`/`0x260` .. waterfalls `0x120`/`0x1A8`/`0x230`/`0x2B8` | per-channel tile layer |
//! | tile rows | `+0x70` | `0x9D4`/`0xB98`/`0xD50`/`0xF08` .. waterfalls | per-channel tile layer |
//! | tile rows | `+0x74` | `0xA18`/`0xBDC`/`0xD94`/`0xF4C` .. waterfalls | per-channel tile layer |
//!
//! The four constant dwords are scalar loads on the unconditional path, so every one is read. The
//! tile-row index is `v_cvt_u32_f32(255.0 * indirection sample)` (`0x0AC..0x0B4` and its three
//! siblings): which rows a page reads is GPU data, so every row in the bound range is treated as
//! readable. No other dword of either buffer reaches a T# offset.
//!
//! # Native contract
//!
//! sv-shader lowers binding 1 as `RuntimeSampledImageArray { entry_bytes: 32, dim: D2 }` (element `i` = the
//! engine view of table slot `i`) and binding 6 as `RuntimeSampledImageCount` (indices `>= count`
//! select element 0 and are not live; `mem/bindless.rs::select_image`). Stock heap indices of
//! native views are registry tokens `>> 5` (r53-z1), far beyond any descriptor array. The bank
//! therefore replaces only the console half: it collects every index the program can read, resolves
//! each one to its native view with the caller's resolver (`slots::resolve_heap_index`), assigns
//! dense array positions in first-read order, and returns copies of the two CPU buffers with each
//! index dword rewritten to its dense position. The engine's CPU bytes are never written.
//!
//! An index the resolver does not know is a typed refusal naming the buffer, row and byte; it is
//! never mapped to a default view or to a non-live position.
#![allow(dead_code)]

use anyhow::{Result, bail, ensure};
use ash::vk;
use sv_shader::{BindingDetail, DescKind, Descriptor};

use crate::startup_reader_draws::SlotKey;
use crate::startup_sv_pixel_binding::binder::{BindPlan, Class, PassUserData, Source};

/// Constant-block dwords that hold stock heap indices (byte offsets, PCs in the module docs).
pub(crate) const CONSTANT_INDEX_BYTES: [u32; 4] = [0x144, 0x14C, 0x140, 0x150];
/// Tile-row dwords that hold stock heap indices.
pub(crate) const ROW_INDEX_BYTES: [u32; 3] = [0x78, 0x70, 0x74];
/// Smallest constant block that covers every index dword.
pub(crate) const CONSTANT_MIN_BYTES: usize = 0x154;
/// Smallest tile row that covers every dword the program loads (`+0x78`, dword).
pub(crate) const ROW_MIN_BYTES: usize = 0x7C;
/// Byte of the constant-block V# and of the tile-row V# inside the `USER[k]` block (`0x008`, `0x044`).
pub(crate) const CONSTANT_FIELD_BYTE: u32 = 0x00;
pub(crate) const ROW_FIELD_BYTE: u32 = 0x20;
/// The global table V# inside the bank block (`0x010`: `s_load_dwordx4 s16, s[0], off 0x10`).
pub(crate) const TABLE_HOP: u32 = 0x10;

/// Where one index dword was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Site {
    Constant { byte: u32 },
    Row { row: u32, byte: u32 },
    /// Any tile row `>= rows` (reads 0 on the console: heap slot 0). Not a byte of either buffer.
    OutOfRangeRow { rows: u32 },
}

impl std::fmt::Display for Site {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Site::Constant { byte } => write!(f, "constants+{byte:#x}"),
            Site::Row { row, byte } => write!(f, "tile row {row} +{byte:#x}"),
            Site::OutOfRangeRow { rows } => write!(f, "tile row >= {rows} (structured range check reads 0)"),
        }
    }
}

fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

/// Check the tile-row range shape: whole rows of a stride that covers every loaded dword.
pub(crate) fn row_count(rows: &[u8], stride: usize) -> Result<u32> {
    ensure!(
        stride >= ROW_MIN_BYTES && stride % 4 == 0,
        "tile-row stride {stride:#x} does not cover the PS 6100 row loads (+0x0..+0x7C, dword aligned)"
    );
    ensure!(
        !rows.is_empty() && rows.len() % stride == 0,
        "tile-row range of {} bytes is not a whole number of {stride:#x}-byte rows",
        rows.len()
    );
    u32::try_from(rows.len() / stride).map_err(|_| anyhow::anyhow!("tile-row count overflow"))
}

/// Every stock heap index PS 6100 can read, in first-read order (constants first, then rows).
pub(crate) fn heap_indices(constants: &[u8], rows: &[u8], stride: usize) -> Result<Vec<(Site, u32)>> {
    ensure!(
        constants.len() >= CONSTANT_MIN_BYTES,
        "terrain constant block has {} bytes; PS 6100 reads index dwords up to +0x150",
        constants.len()
    );
    let count = row_count(rows, stride)?;
    let mut out = Vec::with_capacity(CONSTANT_INDEX_BYTES.len() + ROW_INDEX_BYTES.len() * count as usize);
    for byte in CONSTANT_INDEX_BYTES {
        out.push((Site::Constant { byte }, dword(constants, byte as usize)));
    }
    for row in 0..count {
        let base = row as usize * stride;
        for byte in ROW_INDEX_BYTES {
            out.push((Site::Row { row, byte }, dword(rows, base + byte as usize)));
        }
    }
    Ok(out)
}

/// The dense bank of one draw: native views by array position, and the CPU buffers with every index
/// dword rewritten to that position.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DenseBank<T> {
    /// Array element `i` (descriptor array binding 1).
    pub views: Vec<T>,
    /// Stock heap index of each element (diagnostics and witness lines).
    pub stock: Vec<u32>,
    pub constants: Vec<u8>,
    pub rows: Vec<u8>,
}

impl<T> DenseBank<T> {
    /// Contents of the count binding 6 (`RuntimeSampledImageCount`: one u32).
    pub(crate) fn count_bytes(&self) -> [u8; 4] {
        (self.views.len() as u32).to_le_bytes()
    }
}

/// Build the dense bank. `resolve(index)` must return the exact native view the stock index names
/// (`resolve_heap_index`); `None` refuses the draw. Positions follow first-read order only; see
/// [`plan_out_of_range`] for the bank a draw binds.
pub(crate) fn plan<T: Clone>(
    constants: &[u8],
    rows: &[u8],
    stride: usize,
    resolve: impl FnMut(u32) -> Option<T>,
) -> Result<DenseBank<T>> {
    plan_seeded(None, constants, rows, stride, resolve)
}

/// Stock heap index an out-of-range tile row names. `00936560` writes the rows V# with
/// `num_records = size / stride` and dword 3 `0x5204` (structured range check), so an `idxen` load of a
/// row `>= num_records` returns 0 for every dword: its index dwords name heap slot 0 of `[0E7911F8]`.
pub(crate) const OUT_OF_RANGE_INDEX: u32 = 0;

/// The bank a draw binds: dense position 0 is stock heap slot 0, then the read indices in first-read
/// order. A GPU-selected row index (`v_cvt_u32_f32(255.0 * sample)`) is not bounded by the live row
/// count. The lowered loads return 0 past the bound range (`sv-shader mem/lower.rs`, `access`: `word <
/// arrayLength` else 0), and the rows buffer is exactly the engine's `size`, so such a row reads
/// position 0 and must find the view of heap slot 0 there, as on the console. An index `>= count`
/// in the array also selects element 0 (`bindless::select_image`). If slot 0 has no native view the
/// draw is refused (it is reachable from engine data).
pub(crate) fn plan_out_of_range<T: Clone>(
    constants: &[u8],
    rows: &[u8],
    stride: usize,
    resolve: impl FnMut(u32) -> Option<T>,
) -> Result<DenseBank<T>> {
    plan_seeded(Some(OUT_OF_RANGE_INDEX), constants, rows, stride, resolve)
}

fn plan_seeded<T: Clone>(
    seed: Option<u32>,
    constants: &[u8],
    rows: &[u8],
    stride: usize,
    mut resolve: impl FnMut(u32) -> Option<T>,
) -> Result<DenseBank<T>> {
    let reads = heap_indices(constants, rows, stride)?;
    let mut bank = DenseBank { views: vec![], stock: vec![], constants: constants.to_vec(), rows: rows.to_vec() };
    let mut dense: std::collections::HashMap<u32, u32> = Default::default();
    let mut missing: Vec<(Site, u32)> = vec![];
    if let Some(index) = seed {
        match resolve(index) {
            Some(view) => {
                bank.views.push(view);
                bank.stock.push(index);
                dense.insert(index, 0);
            }
            None => missing.push((Site::OutOfRangeRow { rows: row_count(rows, stride)? }, index)),
        }
    }
    for (site, index) in reads {
        let position = match dense.get(&index) {
            Some(&p) => p,
            None => match resolve(index) {
                Some(view) => {
                    let p = u32::try_from(bank.views.len()).map_err(|_| anyhow::anyhow!("bank overflow"))?;
                    bank.views.push(view);
                    bank.stock.push(index);
                    dense.insert(index, p);
                    p
                }
                None => {
                    missing.push((site, index));
                    continue;
                }
            },
        };
        let (buffer, at) = match site {
            Site::Constant { byte } => (&mut bank.constants, byte as usize),
            Site::Row { row, byte } => (&mut bank.rows, row as usize * stride + byte as usize),
            Site::OutOfRangeRow { .. } => unreachable!("not a read site"),
        };
        buffer[at..at + 4].copy_from_slice(&position.to_le_bytes());
    }
    if !missing.is_empty() {
        let shown: Vec<String> = missing.iter().take(8).map(|(s, i)| format!("{s} = {i:#x}")).collect();
        bail!(
            "terrain descriptor-table bank: {} index dword(s) name no live native view ({}{}); \
             PS 6100 reads every constant index and, for a GPU-selected tile row, every row index",
            missing.len(),
            shown.join(", "),
            if missing.len() > shown.len() { ", ..." } else { "" }
        );
    }
    Ok(bank)
}

/// Resolve only the four constant indices (the rows' stride may still be unknown): early, exact
/// refusal for a constant block whose indices have no native view.
pub(crate) fn resolve_constants<T>(constants: &[u8], mut resolve: impl FnMut(u32) -> Option<T>) -> Result<Vec<(u32, T)>> {
    ensure!(constants.len() >= CONSTANT_MIN_BYTES, "terrain constant block has {} bytes", constants.len());
    CONSTANT_INDEX_BYTES
        .iter()
        .map(|&byte| {
            let index = dword(constants, byte as usize);
            let view = resolve(index).ok_or_else(|| {
                anyhow::anyhow!("terrain constants+{byte:#x} = heap index {index:#x} names no live native view")
            })?;
            Ok((index, view))
        })
        .collect()
}

// ------------------------------------------------------------------ binder join

/// What the terrain owner serves in a PS 6100 / VS 6341 bind plan.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TerrainClaims {
    /// Planned bindings of the descriptor array and its count (binder owner claims served here).
    pub array_binding: u32,
    pub count_binding: u32,
    /// Engine slots whose bytes the bank rewrites (constant block, tile rows).
    pub constants: SlotKey,
    pub rows: SlotKey,
    /// Owner claims of the plan the bank does not serve (left for the caller to refuse).
    pub unclaimed: Vec<(vk::ShaderStageFlags, String)>,
}

fn planned(plan: &BindPlan, flags: vk::ShaderStageFlags, sv_binding: u32) -> Result<u32> {
    let stage = plan.stage(flags)?;
    stage
        .remap
        .iter()
        .find(|(old, _)| *old == sv_binding)
        .map(|&(_, new)| new)
        .ok_or_else(|| anyhow::anyhow!("{flags:?} binding {sv_binding} has no planned binding"))
}

/// Join the bank to a binder plan of the terrain pass. `pixel` are the reflected descriptors of PS 6100.
/// Every check is on reflection and the linked user layout; nothing is inferred from binding order.
pub(crate) fn claim(plan: &BindPlan, user: &PassUserData, pixel: &[Descriptor]) -> Result<TerrainClaims> {
    let fs = vk::ShaderStageFlags::FRAGMENT;
    let global = user.global.map(u16::from);
    let global_dword = global.ok_or_else(|| anyhow::anyhow!("terrain pass links no global descriptor bank (pass+0x54 = FF)"))?;
    let mut arrays = pixel.iter().filter(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }));
    let array = arrays.next().ok_or_else(|| anyhow::anyhow!("PS 6100 has no runtime sampled-image array"))?;
    ensure!(arrays.next().is_none(), "PS 6100 has more than one runtime sampled-image array");
    ensure!(
        array.detail == (BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: sv_shader::ImageDim::D2 })
            && matches!(array.kind, DescKind::SampledImage { .. })
            && array.source.user_sgpr == global_dword
            && array.source.chain.as_slice() == [(TABLE_HOP, true)]
            && array.source.byte == 0,
        "PS 6100 array {} is not the 32-byte T# table at USER[{global_dword}]{{{TABLE_HOP:#x}}}",
        array.source.key()
    );
    let mut counts = pixel.iter().filter(|d| d.detail == (BindingDetail::RuntimeSampledImageCount { array_binding: array.binding }));
    let count = counts.next().ok_or_else(|| anyhow::anyhow!("PS 6100 array has no count binding"))?;
    ensure!(counts.next().is_none(), "PS 6100 array has two count bindings");
    ensure!(matches!(count.kind, DescKind::StorageBuffer), "PS 6100 count binding is {:?}", count.kind);

    let block = |byte: u32| -> Result<(&Descriptor, SlotKey)> {
        let mut found = pixel.iter().filter(|d| {
            d.detail == BindingDetail::Single
                && matches!(d.kind, DescKind::StorageBuffer)
                && d.source.chain.is_empty()
                && d.source.byte == byte
                && Some(d.source.user_sgpr) != global
        });
        let d = found.next().ok_or_else(|| anyhow::anyhow!("PS 6100 has no V# buffer at block byte {byte:#x}"))?;
        ensure!(found.next().is_none(), "PS 6100 has two V# buffers at block byte {byte:#x}");
        let binding = planned(plan, fs, d.binding)?;
        let b = plan.bindings.iter().find(|b| b.binding == binding).ok_or_else(|| anyhow::anyhow!("planned binding {binding} missing"))?;
        let Source::Block { dword, field, class: Class::Buffer16 } = b.source else {
            bail!("PS 6100 {} is not served by a V# pass-table field ({:?})", d.source.key(), b.source)
        };
        ensure!(dword == d.source.user_sgpr && u32::from(field) * 8 == byte, "planned source {:?} does not match {}", b.source, d.source.key());
        let slot = b.slot.ok_or_else(|| anyhow::anyhow!("PS 6100 {} has no engine slot", d.source.key()))?;
        Ok((d, slot))
    };
    let (constants_desc, constants) = block(CONSTANT_FIELD_BYTE)?;
    let (rows_desc, rows) = block(ROW_FIELD_BYTE)?;
    ensure!(
        constants_desc.source.user_sgpr == rows_desc.source.user_sgpr,
        "PS 6100 constants USER[{}] and tile rows USER[{}] are in different blocks",
        constants_desc.source.user_sgpr,
        rows_desc.source.user_sgpr
    );

    let array_binding = planned(plan, fs, array.binding)?;
    let count_binding = planned(plan, fs, count.binding)?;
    for b in [array_binding, count_binding] {
        let pb = plan.bindings.iter().find(|p| p.binding == b).ok_or_else(|| anyhow::anyhow!("planned binding {b} missing"))?;
        ensure!(matches!(pb.source, Source::Owner(_)) && pb.slot.is_none(), "planned binding {b} is not an owner claim ({:?})", pb.source);
    }
    let served = [format!("binding {}:", array.binding), format!("binding {}:", count.binding)];
    let unclaimed = plan
        .owner_claims
        .iter()
        .filter(|(flags, what)| !(*flags == fs && served.iter().any(|p| what.starts_with(p.as_str()))))
        .cloned()
        .collect();
    Ok(TerrainClaims { array_binding, count_binding, constants, rows, unclaimed })
}

#[cfg(test)]
#[path = "startup_terrain_bank_tests.rs"]
mod tests;
