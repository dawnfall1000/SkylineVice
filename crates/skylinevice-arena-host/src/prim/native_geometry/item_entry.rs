//! Native mode-0 item bind and draw for the two E4 entries. Only the current thread's
//! render state block is owned; no stock pass or command encoding runs on that block.

use anyhow::{Context, Result, bail, ensure};
use sv_frame::thread_render_state;
use sv_prim::startup_reader_draws as draws;

use crate::startup_effect_readiness::PassStages;
use crate::startup_output::startup_row180_passtables::native_pass_identity;

use super::draw_ops::GeomOp;
use super::model_items::{ItemDraw, ItemInputs, mode0_item};
use super::title_mem::{ImageMemory, TitleMemory, tls};
use super::{inline_vertex, mesh_route, vis_mode};

const ITEM_TLS: usize = 0xA80;
const SET_TLS: usize = 0xA78;
const DECLARATION: usize = 0x121D0;
const INDEX: usize = 0x124C8;
const PRIMITIVE: usize = 0x1222D;
const DIRTY: usize = thread_render_state::DIRTY_MASK_2;
const STREAMS: usize = 0x122B0;
const STREAM_COUNT: usize = 0x123C0;
const STREAM_WORDS: usize = 0x123C8;
const MAX_STREAMS: usize = 32;
const RAW_ADDR: usize = 0xD9C0;
const RAW_BYTES: usize = 0xD9E0;
const TABLE_A: usize = 0x40;
// 08514DC0: `pass+0x79` is 4 unless both middle (hull/domain) stages are linked.
// FXDB `PassStages::Graphics` contains only the vertex/fragment linkage.
const TRIANGLE_LIST: u8 = 4;

#[derive(Clone, Copy)]
struct Cells {
    path_a_gate: u32,
    remap: u32,
    dummy: u32,
    mesh_semantic: u32,
}

fn cells() -> Cells {
    Cells {
        path_a_gate: sv_core::sym!("RetailMeshletSetLookupEnabled") as u32,
        remap: sv_core::sym!("Row180InternAltTable09E806C0") as u32,
        dummy: sv_core::sym!("RetailDummyVertexLayoutBuffer") as u32,
        mesh_semantic: sv_core::sym!("VisibilityBufferSemanticCell2") as u32,
    }
}

#[derive(Clone, Copy)]
enum PassKind {
    Classic { inputs: u64, raw: bool },
    FastLaunch,
}

enum PassUse {
    WorldItem,
    Proxy,
}

fn pass_kind(image: usize, handle: usize, usage: PassUse) -> Result<PassKind> {
    let (name, ready, effect, ordinal) = native_pass_identity(image, handle)
        .context("world item linked pass is not a native FXDB identity")?;
    let entry = ready.effect(name).filter(|e| e.ordinal == effect).context("world item FXDB effect not mounted")?;
    let pass = entry.passes.get(ordinal).filter(|p| p.ordinal == ordinal).context("world item FXDB pass missing")?;
    let PassStages::Graphics { vertex, .. } = &pass.stages else { bail!("world item pass is not graphics") };
    if matches!(usage, PassUse::WorldItem) {
        let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
        if sv_shader::ngg::is_fast_launch(&input) {
            return Ok(PassKind::FastLaunch);
        }
    }
    let stage = ready.stage(*vertex).context("world item vertex stage missing")?;
    let metadata = ready.catalog().bytes().get(stage.metadata.clone()).context("world item vertex metadata range")?;
    match usage {
        PassUse::Proxy => proxy_inputs(metadata),
        PassUse::WorldItem => classic_inputs(metadata),
    }
}

fn proxy_inputs(metadata: &[u8]) -> Result<PassKind> {
    // 002F4EF0 tests both bits 56 and 57 of program+0x38 before bit 52.
    if metadata.get(15).is_some_and(|byte| byte & 3 == 3) {
        return Ok(PassKind::FastLaunch);
    }
    classic_inputs(metadata)
}

fn classic_inputs(metadata: &[u8]) -> Result<PassKind> {
    // The raw stage metadata copied to program+0x30. Word 0 is the stock input mask;
    // word 1 is the flag word, where bit 52 aliases program[+0x3E] & 0x10.
    let bytes = metadata.get(..16).context("world item vertex input metadata truncated")?;
    let inputs = u64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"));
    let flags = u64::from_le_bytes(bytes[8..16].try_into().expect("eight bytes"));
    Ok(PassKind::Classic { inputs, raw: flags & (1 << 52) != 0 })
}

struct ItemTls<'a, M: TitleMemory> {
    mem: &'a mut M,
    cell: usize,
    previous: u64,
}

impl<'a, M: TitleMemory> ItemTls<'a, M> {
    fn set(mem: &'a mut M, base: usize, item: usize) -> Result<Self> {
        let cell = base - ITEM_TLS;
        let previous = mem.u64_at(cell)?;
        mem.put_u64(cell, item as u64)?;
        Ok(Self { mem, cell, previous })
    }
}

impl<M: TitleMemory> Drop for ItemTls<'_, M> {
    fn drop(&mut self) {
        // Stock leaves zero. A nested native item operation must restore its caller's item.
        if let Err(err) = self.mem.put_u64(self.cell, self.previous) {
            eprintln!("SkylineVice world item TLS restore: {err:#}");
        }
    }
}

fn ptr(mem: &dyn TitleMemory, address: usize) -> Result<usize> {
    ensure!(address >= 0x10000, "null or invalid world item field address {address:#x}");
    Ok(mem.u64_at(address)? as usize)
}

fn bind_ptr(mem: &mut dyn TitleMemory, address: usize, value: usize, dirty: usize, bits: u8) -> Result<()> {
    if ptr(mem, address)? != value {
        mem.put_u64(address, value as u64)?;
        mem.or_u8(dirty, bits)?;
    }
    Ok(())
}

fn bind_primitive(mem: &mut dyn TitleMemory, ctx: usize, primitive: u8) -> Result<()> {
    if mem.u8_at(ctx + PRIMITIVE)? != primitive {
        mem.put_u8(ctx + PRIMITIVE, primitive)?;
        let mask = mem.u64_at(ctx + DIRTY)? & !(1 << 18);
        let changed = primitive != mem.u8_at(ctx + thread_render_state::COMPARE_1229D)?;
        mem.put_u64(ctx + DIRTY, mask | (u64::from(changed) << 18))?;
    }
    Ok(())
}

fn clear_streams(mem: &mut dyn TitleMemory, ctx: usize) -> Result<()> {
    bind_ptr(mem, ctx + DECLARATION, 0, ctx + DIRTY + 2, 0x80)?;
    if mem.u32_at(ctx + STREAM_COUNT)? != 0 {
        mem.write(ctx + STREAMS, &[0; MAX_STREAMS * 8])?;
        mem.write(ctx + STREAM_WORDS, &[0; MAX_STREAMS * 8])?;
        mem.or_u8(ctx + DIRTY + 3, 0x20)?;
    }
    mem.put_u32(ctx + STREAM_COUNT, 0)
}

fn bind_raw(mem: &mut dyn TitleMemory, ctx: usize, vb: usize) -> Result<u64> {
    ensure!(vb != 0, "world item has no raw vertex root");
    // Keep the existing CPU state mirror. The native descriptor uses only the
    // root identity and its logical size, never this console address value.
    let address = mem.u64_at(vb + 0x18)?;
    let stride = u64::from(mem.u16_at(vb + 0xC)? & 0xFFF);
    let size = u64::from(mem.u32_at(vb + 8)?) * stride;
    let mirror_size = u64::from(size as u32); // Stock uses a 32-bit multiply.
    if mem.u64_at(ctx + RAW_ADDR)? != address || mem.u64_at(ctx + RAW_BYTES)? != mirror_size {
        mem.put_u64(ctx + RAW_ADDR, address)?;
        mem.put_u64(ctx + RAW_BYTES, mirror_size)?;
        mem.or_u8(ctx + 0x24, 0x10)?;
    }
    // No legacy pool reference: the native raw-view owner owns placement and lifetime.
    Ok(size)
}

fn bind_meshlet_view(mem: &mut dyn TitleMemory, ctx: usize, wrapper: usize, cells: Cells) -> Result<()> {
    let root = ptr(mem, wrapper)?;
    let view = ptr(mem, root + 0x28)?;
    let word = mem.u16_at(mem.global(cells.mesh_semantic))?;
    let slot = usize::from(word >> 2);
    ensure!(word != 0 && slot < 0x800, "world item meshlet Table A semantic {word:#06x} is unserved");
    let field = ctx + TABLE_A + 8 * slot;
    if ptr(mem, field)? != view {
        mem.put_u64(field, view as u64)?;
        mem.or_u8(ctx + 0x20, 1 << (word & 3))?;
        mem.write(ctx + 0x6200 + 2 * slot, &[0; 2])?;
    }
    Ok(())
}

fn bind_stream(mem: &mut dyn TitleMemory, ctx: usize, slot: usize, object: usize, word: u64) -> Result<()> {
    let object_cell = ctx + STREAMS + 8 * slot;
    let word_cell = ctx + STREAM_WORDS + 8 * slot;
    if ptr(mem, object_cell)? != object || mem.u64_at(word_cell)? != word {
        mem.put_u64(object_cell, object as u64)?;
        mem.put_u64(word_cell, word)?;
        mem.or_u8(ctx + DIRTY + 3, 0x20)?;
    }
    // The stock count is slot+1 for a populated slot, slot for a cleared one.
    mem.put_u32(ctx + STREAM_COUNT, slot as u32 + (object != 0) as u32)
}

fn bind_streams(mem: &mut dyn TitleMemory, ctx: usize, vb: usize, layout: usize, decl: usize, mut pass_mask: u64, cells: Cells) -> Result<()> {
    bind_ptr(mem, ctx + DECLARATION, decl, ctx + DIRTY + 2, 0x80)?;
    let mut decl_mask = mem.u64_at(decl + 8)?;
    if pass_mask == 0 || decl_mask == 0 {
        return Ok(());
    }
    let entries = ptr(mem, decl + 0x118)?;
    let remap = mem.u8_at(decl + 0x55)? & 0x80 != 0;
    let mut bound = 0u32;
    let mut ordinal = 0;
    while pass_mask != 0 && decl_mask != 0 {
        let semantic = (mem.u32_at(entries + 4 * ordinal)? >> 26) as usize;
        let slot = if remap {
            ensure!((0x000F_FFF0_08CC_C0EEu64 >> semantic) & 1 == 0, "world item vertex semantic {semantic} has no remap");
            mem.u32_at(mem.global(cells.remap) + 4 * semantic)? as i32
        } else {
            ordinal as i32
        };
        if slot >= 0 {
            let slot = slot as usize;
            ensure!(slot < MAX_STREAMS && semantic < 52, "world item vertex slot {slot} or semantic {semantic} outside layout");
            if mem.u8_at(layout + 260 + semantic)? != 0 {
                let format = u64::from(mem.u8_at(layout + 208 + semantic)?);
                let offset = u64::from(mem.u32_at(layout + 4 * semantic)?);
                bind_stream(mem, ctx, slot, vb, (offset << 32) | format)?;
            } else {
                bind_stream(mem, ctx, slot, 0, 0)?;
            }
            bound |= 1 << slot;
        }
        let shift = decl_mask.trailing_zeros() + 1;
        pass_mask = pass_mask.checked_shr(shift).unwrap_or(0);
        decl_mask = decl_mask.checked_shr(shift).unwrap_or(0);
        ordinal += 1;
    }
    if remap {
        let count = u32::BITS - bound.leading_zeros();
        for slot in 0..count {
            if bound & (1 << slot) == 0 {
                let dummy = ptr(mem, mem.global(cells.dummy))?;
                ensure!(dummy != 0, "world item remap dummy vertex root is unserved");
                bind_stream(mem, ctx, slot as usize, dummy, 4)?;
            }
        }
        mem.put_u32(ctx + STREAM_COUNT, count)?;
    }
    Ok(())
}

/// 002F4EF0 receives the item directly. The caller still owns the eventual
/// draw and must acquire its raw upload there, never across stock code.
fn proxy_mode(mem: &mut dyn TitleMemory, ctx: usize, item: usize, kind: PassKind, cells: Cells) -> Result<u32> {
    bind_primitive(mem, ctx, TRIANGLE_LIST)?;
    match kind {
        PassKind::FastLaunch => {
            let wrapper = ptr(mem, item + 0x40)?;
            if wrapper == 0 {
                return Ok(0);
            }
            clear_streams(mem, ctx)?;
            let vb = ptr(mem, item + 8)?;
            bind_raw(mem, ctx, vb)?;
            if mem.u16_at(mem.global(cells.mesh_semantic))? != 0 {
                bind_meshlet_view(mem, ctx, wrapper, cells)?;
            }
            Ok(2)
        }
        PassKind::Classic { inputs, raw } => {
            // CloseAndSubmitRetailTlsSharedBatch only drains a console batch.
            // A native state block has none.
            let ib = ptr(mem, item + 0x10)?;
            bind_ptr(mem, ctx + INDEX, ib, ctx + DIRTY + 3, 1)?;
            let vb = ptr(mem, item + 8)?;
            let layout = ptr(mem, vb + 0x40)?;
            if raw {
                if mem.u32_at(layout)? == 0 {
                    return Ok(0);
                }
                clear_streams(mem, ctx)?;
                bind_raw(mem, ctx, vb)?;
            } else {
                let decl = ptr(mem, item + 0x20)?;
                bind_streams(mem, ctx, vb, layout, decl, inputs, cells)?;
            }
            Ok(1)
        }
    }
}

/// 0/1/2 are the retail mode result, 3 replays stock, 4 refuses a stale draw.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_proxy_draw_mode(image: usize, item: usize, tls: usize) -> u32 {
    let Some(ctx) = thread_render_state::current() else { return 3 };
    let result = ImageMemory::live().and_then(|mut mem| {
        let field = tls.checked_sub(tls::CTX).context("proxy draw guest TLS unavailable")?;
        let observed = ptr(&mem, field)?;
        if observed != ctx {
            ensure!(!thread_render_state::is_state_block(observed), "proxy draw TLS points at a different native block");
            return Ok(3);
        }
        let kind = pass_kind(image, ptr(&mem, ctx + draws::CTX_PASS)?, PassUse::Proxy)?;
        proxy_mode(&mut mem, ctx, item, kind, cells())
    });
    result.unwrap_or_else(|err| {
        eprintln!("SkylineVice SelectAndPrepareProxyDrawMode 002F4EF0 refused item={item:#x} ctx={ctx:#x}: {err:#}");
        4
    })
}

fn hash_meshlet_set(key: usize) -> u32 {
    let h = key as u64;
    let h = (h ^ (h >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    let h = (h ^ (h >> 33)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    (h ^ (h >> 33)) as u32
}

fn find_set_entry(mem: &dyn TitleMemory, table: usize, set: usize) -> Result<Option<usize>> {
    let groups = mem.u32_at(table)?;
    if groups == 0 {
        return Ok(None);
    }
    // Each group has 16 control bytes followed by 16 48-byte entries. The
    // low 7 hash bits are the tag; the group probe ends at an empty (0x80) byte.
    ensure!(groups.is_power_of_two(), "world item Path A meshlet-set table has invalid group count {groups}");
    let buckets = ptr(mem, table + 8)?;
    ensure!(buckets != 0, "world item Path A meshlet-set table has no buckets");
    let hash = hash_meshlet_set(set);
    let tag = hash as u8 & 0x7F;
    for i in 0..groups {
        let group = (hash >> 7).wrapping_add(i) & (groups - 1);
        let bucket = buckets + 784 * group as usize;
        let mut ctrl = [0; 16];
        mem.read(bucket, &mut ctrl)?;
        for (slot, &byte) in ctrl.iter().enumerate() {
            if byte == tag {
                let entry = bucket + 16 + 48 * slot;
                if ptr(mem, entry)? == set {
                    return Ok(Some(entry));
                }
            }
        }
        if ctrl.contains(&0x80) {
            break;
        }
    }
    Ok(None)
}

fn item_operation<M: TitleMemory>(
    mem: &mut M, ctx: usize, tls: usize, group: usize, index: u32, cells: Cells,
    pass: impl FnOnce(usize) -> Result<PassKind>,
    emit: impl FnOnce(&mut M, GeomOp, usize, Option<(usize, u64)>) -> Result<u32>,
) -> Result<u32> {
    let array = ptr(mem, group + 8)?;
    ensure!(array != 0, "world item group has no item array");
    let item = ptr(mem, array + 8 * index as usize)?;
    ensure!(item != 0, "world item is null");
    let item_tls = ItemTls::set(mem, tls, item)?;
    let mem = &mut *item_tls.mem;

    let set = ptr(mem, item + 0x38)?;
    if set != 0 {
        let table = ptr(mem, tls - SET_TLS)?;
        if table != 0 && mem.u8_at(mem.global(cells.path_a_gate))? == 1 {
            if mem.u16_at(set + 0x28)? == 0 {
                return Ok(draws::NATIVE);
            }
            let Some(entry) = find_set_entry(mem, table, set)? else { return Ok(draws::NATIVE) };
            if ptr(mem, entry + 0x28)? != 0 {
                if mem.u32_at(entry + 0xC)? == 0 || !matches!(pass(ptr(mem, ctx + draws::CTX_PASS)?)?, PassKind::FastLaunch) {
                    return Ok(draws::NATIVE);
                }
                // The set can select a different vertex root through the stock E6C4Fxx
                // resource registry. Do not substitute item+8 or run the Path B item.
                bail!("world item Path A meshlet-set handle resolution is unserved");
            }
            // Matched set entry with no handle array: stock falls through to Path B.
        }
    }

    let handle = ptr(mem, ctx + draws::CTX_PASS)?;
    let kind = pass(handle)?;
    bind_primitive(mem, ctx, TRIANGLE_LIST)?;
    let vb = ptr(mem, item + 8)?;
    let (op, raw_bytes) = match kind {
        PassKind::FastLaunch => {
            let wrapper = ptr(mem, item + 0x40)?;
            if wrapper == 0 {
                return Ok(draws::NATIVE);
            }
            clear_streams(mem, ctx)?;
            let size = bind_raw(mem, ctx, vb)?;
            bind_meshlet_view(mem, ctx, wrapper, cells)?;
            // The owned fast-launch VS supplies the mesh program and reads the raw root.
            (mode0_item(ItemInputs::native(true, false, mem.u32_at(wrapper + 8)?, 0)), Some(size))
        }
        PassKind::Classic { inputs, raw } => {
            let ib = ptr(mem, item + 0x10)?;
            bind_ptr(mem, ctx + INDEX, ib, ctx + DIRTY + 3, 1)?;
            let layout = ptr(mem, vb + 0x40)?;
            let raw_bytes = if raw {
                if mem.u32_at(layout)? == 0 {
                    return Ok(draws::NATIVE);
                }
                clear_streams(mem, ctx)?;
                Some(bind_raw(mem, ctx, vb)?)
            } else {
                let decl = ptr(mem, item + 0x20)?;
                ensure!(decl != 0, "world item has no vertex declaration");
                bind_streams(mem, ctx, vb, layout, decl, inputs, cells)?;
                None
            };
            ensure!(ib != 0, "world item has no index root");
            (mode0_item(ItemInputs::native(false, false, 0, mem.u32_at(ib + 8)?)), raw_bytes)
        }
    };
    let ItemDraw::Op(op) = op else { bail!("world item mode-0 selector requires an unserved meshlet tier") };
    emit(mem, op, handle, raw_bytes.map(|bytes| (vb, bytes)))
}

/// The mode-zero binding result of 0009B250. Keep the opaque pass and
/// raw root identity across the title's 000A4C84 TLS housekeeping.
pub(super) struct ModelDraw {
    pub(super) pass: usize,
    pub(super) raw: Option<(usize, u64)>,
    pub(super) op: GeomOp,
}

fn capture_model<M: TitleMemory>(
    mem: &mut M, ctx: usize, tls: usize, group: usize, index: u32, cells: Cells,
    pass: impl FnOnce(usize) -> Result<PassKind>,
) -> Result<Option<ModelDraw>> {
    let mut draw = None;
    item_operation(mem, ctx, tls, group, index, cells, pass, |_, op, pass, raw| {
        draw = Some(ModelDraw { pass, raw, op });
        Ok(draws::NATIVE)
    })?;
    Ok(draw)
}

pub(super) fn prepare_model(
    image: usize, ctx: usize, tls: usize, group: usize, index: u32,
) -> Result<Option<ModelDraw>> {
    let mut mem = ImageMemory::live()?;
    ensure!(tls >= ITEM_TLS + 0x10000, "model item guest TLS is unavailable");
    ensure!(thread_render_state::current() == Some(ctx) && ptr(&mem, tls - tls::CTX)? == ctx,
        "model item TLS does not own the active render block");
    vis_mode::mode_for(&mem, mem.u8_at(tls - tls::LANE)?);
    // 0009C90B uses the same bit-56/57 pair as 002F4EF0.
    capture_model(&mut mem, ctx, tls, group, index, cells(), |handle| {
        pass_kind(image, handle, PassUse::Proxy)
    })
}

pub(super) fn emit_model(
    image: usize, ctx: usize, draw: ModelDraw, work: Option<&super::model_work::ModelWork>,
    material: Option<&super::material_bind::ModelPayload>,
    bins: Option<super::model_pass::Bins>,
) -> Result<()> {
    ensure!(material.is_none() || matches!(draw.op, GeomOp::DirectIndexAuto { .. }),
        "prebuilt material requires a model mesh draw");
    ensure!(thread_render_state::current() == Some(ctx), "model draw lost its render block");
    ensure!(ptr(&ImageMemory::live()?, ctx + draws::CTX_PASS)? == draw.pass,
        "model draw pass changed before emission");
    let status = emit_item(image, ctx, draw, |count| {
        mesh_route::record_model(image, ctx, count, work, material, bins)?;
        Ok(draws::NATIVE)
    })?;
    ensure!(status == draws::NATIVE, "model indexed draw returned {status} without a native emitter");
    Ok(())
}

fn emit_item(
    image: usize, ctx: usize, draw: ModelDraw, direct: impl FnOnce(u32) -> Result<u32>,
) -> Result<u32> {
    let ModelDraw { pass, raw, op } = draw;
    let slice = raw.map(|(root, bytes)| inline_vertex::acquire(image, root, bytes)).transpose()?;
    if let Some((root, _)) = raw {
        use sv_frame::resource_access::{Access, AccessOp, NativeAccess, Range};
        use sv_prim::startup_resource_access::{Sink, declare};
        let lane = unsafe { ((ctx + thread_render_state::CONTEXT_ID) as *const u32).read_unaligned() };
        let lane = u8::try_from(lane)?;
        // The resource tracker must see the raw VB root too, not only the
        // meshlet table's auxiliary buffer. This also covers classic pulling.
        crate::native_mainview::services::with_job_recording(&mut |rec| {
            declare(image, Sink::Record(rec), AccessOp { lane, key: root as u64,
                range: Range::Whole, access: Access::Native(NativeAccess::ShaderRead) }).map(|_| ())
        })?;
    }
    inline_vertex::with_scope(inline_vertex::Draw { image, ctx, pass }, slice, || match op {
        GeomOp::DirectIndexAuto { count } => direct(count),
        GeomOp::DrawIndexed { index_count, first_index, vertex_offset, .. } => {
            // The reader is a native Rust emitter, not a call into the title's 0008DF30 body.
            unsafe { draws::draw_entry(image, draws::OP_DRAW_INDEXED, ctx, index_count, first_index, vertex_offset as u32) }
        }
        _ => bail!("world item mode-0 selector did not produce indexed or direct mesh draw"),
    })
}

/// `(image, ELF entry, guest RDI group, guest ESI index, guest fs base)`.
/// 0 replays the original prologue; in the current block return or log/count the skip, never replay.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_world_item(image: usize, entry: u32, group: usize, index: u32, tls: usize) -> u32 {
    let Some(ctx) = thread_render_state::current() else { return draws::STOCK };
    let memory = ImageMemory::live().and_then(|mem| {
        ensure!(tls >= ITEM_TLS + 0x10000, "world item guest TLS is unavailable");
        let observed = ptr(&mem, tls - tls::CTX)?;
        Ok((mem, observed))
    });
    if matches!(&memory, Ok((_, observed)) if *observed != ctx && !thread_render_state::is_state_block(*observed)) {
        return draws::STOCK;
    }
    draws::block_policy(image, || entry, ctx, || {
        let (mut mem, observed) = memory?;
        ensure!(observed == ctx, "world item TLS points at a different native block");
        // Always mode 0 (native below-C tier); report a violated pin without choosing stock modes 1/2.
        vis_mode::mode_for(&mem, mem.u8_at(tls - tls::LANE)?);
        item_operation(&mut mem, ctx, tls, group, index, cells(), |handle| pass_kind(image, handle, PassUse::WorldItem), |_, op, pass, raw| {
            emit_item(image, ctx, ModelDraw { pass, raw, op }, |count| {
                Ok(mesh_route::draw_direct_index_auto(image, ctx, count))
            })
        })
    }).unwrap_or(draws::NATIVE)
}

#[cfg(test)]
#[path = "item_entry/tests.rs"]
mod tests;

#[cfg(test)]
mod proxy_tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CTX: usize = 0x40000;
    const ITEM: usize = 0x71000;
    const VB: usize = 0x72000;
    const LAYOUT: usize = 0x73000;
    const CELLS: Cells = Cells { path_a_gate: 0, remap: 0, dummy: 0, mesh_semantic: 0x500 };

    #[test]
    fn proxy_fast_requires_both_flags_and_binds_only_with_wrapper() -> Result<()> {
        let mut metadata = [0; 16];
        metadata[14] = 0x10;
        for flag in 0..3 {
            metadata[15] = flag;
            assert!(matches!(proxy_inputs(&metadata)?, PassKind::Classic { raw: true, .. }));
        }
        metadata[15] = 3;
        let fast = proxy_inputs(&metadata)?;
        let mut mem = FakeMemory::default();
        mem.put_u32(CTX + STREAM_COUNT, 1)?;
        assert_eq!(proxy_mode(&mut mem, CTX, ITEM, fast, CELLS)?, 0);
        assert_eq!(mem.u8_at(CTX + PRIMITIVE)?, TRIANGLE_LIST);
        assert_eq!(mem.u32_at(CTX + STREAM_COUNT)?, 1);
        mem.put_u64(ITEM + 8, VB as u64)?;
        mem.put_u32(VB + 8, 16)?;
        mem.put_u32(VB + 12, 32)?;
        mem.put_u64(ITEM + 0x40, 0x74000)?;
        mem.put_u64(0x74000, 0x75000)?;
        mem.put_u64(0x75028, 0x76000)?;
        mem.put_u32(mem.g(CELLS.mesh_semantic), (7 << 2) | 2)?;
        assert_eq!(proxy_mode(&mut mem, CTX, ITEM, fast, CELLS)?, 2);
        assert_eq!(mem.u32_at(CTX + STREAM_COUNT)?, 0);
        assert_eq!(mem.u64_at(CTX + RAW_BYTES)?, 512);
        assert_eq!(mem.u64_at(CTX + TABLE_A + 7 * 8)?, 0x76000);
        Ok(())
    }

    #[test]
    fn proxy_classic_binds_index_before_layout_gate() -> Result<()> {
        assert_eq!(unsafe { skylinevice_proxy_draw_mode(0, 0, 0) }, 3);
        let mut mem = FakeMemory::default();
        mem.put_u64(ITEM + 8, VB as u64)?;
        mem.put_u64(ITEM + 0x10, 0x74000)?;
        mem.put_u64(ITEM + 0x20, 0x75000)?;
        mem.put_u64(VB + 0x40, LAYOUT as u64)?;
        let raw = PassKind::Classic { inputs: 0, raw: true };
        assert_eq!(proxy_mode(&mut mem, CTX, ITEM, raw, CELLS)?, 0);
        assert_eq!(mem.u64_at(CTX + INDEX)?, 0x74000);
        let streams = PassKind::Classic { inputs: 1, raw: false };
        assert_eq!(proxy_mode(&mut mem, CTX, ITEM, streams, CELLS)?, 1);
        assert_eq!(mem.u64_at(CTX + DECLARATION)?, 0x75000);
        mem.put_u32(LAYOUT, 1)?;
        assert_eq!(proxy_mode(&mut mem, CTX, ITEM, raw, CELLS)?, 1);
        assert_eq!(mem.u64_at(CTX + DECLARATION)?, 0);
        Ok(())
    }
}
