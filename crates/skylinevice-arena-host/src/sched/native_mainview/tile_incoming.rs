//! MV-14 inputs inherited from the graphics tables. The pass owner supplies
//! its projected constants, masks, sorted lights and scene reads separately.
use crate::{
    startup_reader_chokes::{self as chokes, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
    startup_sv_pixel_binding::binder::{self, BindPlan, PlannedBinding},
    startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, DescriptorType as Ty};
use std::collections::{BTreeMap, BTreeSet};
use sv_prim::{
    bind_tables::{BindTables, Bound, SlotClass, resolve::transient_binding},
    startup_prim_texfamily::PLACEHOLDER_OWNER,
};
use sv_shader::BindingDetail as Detail;

fn skin_slot(k: SlotKey, semantic: impl FnOnce() -> u16) -> bool {
    k.table == Table::A && k.stage == 0 && k.dword == 62
        && matches!(semantic(), id if id != 0 && id >> 2 == k.slot)
}

// 00932788..A3 selects BF1FEB8+28 or a null record. The neighbouring
// table upload does not initialize this texture.
fn subsurface_record(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    k: SlotKey,
    semantic: impl FnOnce() -> u16,
) -> Result<Option<usize>> {
    if k.stage != 0 || k.table != Table::B || k.dword != 464 || k.slot == 0
        || semantic() >> 2 != k.slot || m.u16_at(m.global(0x0BF1_FEAA))? >> 2 != k.slot
    {
        return Ok(None);
    }
    let root = m.global_ptr(0x0BF1_FEB8)?;
    ensure!(root != 0, "A8B3F448 selected null BF1FEB8");
    let record = m.u64_at(root.checked_add(0x28).context("subsurface texture overflow")?)?;
    ensure!(record != 0, "A8B3F448 missing sampled record on {root:#x}");
    Ok(Some(record as usize))
}

fn embedded_slot(k: SlotKey, ids: impl FnOnce() -> Result<(u16, u16)>) -> Result<bool> {
    if k.table != Table::A || k.stage != 0 || k.dword != 30 || k.slot == 0 {
        return Ok(false);
    }
    let (semantic, published) = ids()?;
    Ok(semantic >> 2 == k.slot && published >> 2 == k.slot)
}

// 02BC008A..9A creates the 60-byte structured root. 00933BFE..19
// selects its sampled alias at +28, never the writable view.
fn embedded_table(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    resolve: impl FnOnce(usize) -> Result<Option<NativeBinding>>,
) -> Result<NativeBinding> {
    const STRIDE: u32 = 0x3c;
    let root = m.global_ptr(0x0C37_AD70)?;
    ensure!(root != 0, "8311FF80 missing C37AD70 root");
    root.checked_add(0x2f).context("8311FF80 root overflow")?;
    let record = m.u64_at(root + 0x28)? as usize;
    ensure!(record != 0, "8311FF80 missing sampled alias on {root:#x}");
    record.checked_add(15).context("8311FF80 sampled alias overflow")?;
    let count = m.u32_at(root + 8)?;
    let stride = m.u16_at(root + 12)? & 0xfff;
    ensure!(
        count != 0 && u32::from(stride) == STRIDE && m.u64_at(record + 8)? as usize == root,
        "8311FF80 invalid sampled alias {record:#x} root={root:#x} {count}x{stride}"
    );
    let mut binding = resolve(record)?.context("8311FF80 unresolved sampled alias")?;
    let NativeBinding::Buffer {
        buffer, offset, range, shader_offset, element_stride, format, ..
    } = &mut binding else {
        bail!("8311FF80 image in structured slot")
    };
    ensure!(
        *buffer != vk::Buffer::null() && *range == u64::from(count) * u64::from(STRIDE)
            && element_stride.is_none_or(|s| s == STRIDE) && format.is_none(),
        "8311FF80 sampled alias {record:#x} range={range} stride={element_stride:?} format={format:?} expected {count}x{STRIDE}"
    );
    buffer_window(Ty::STORAGE_BUFFER, *offset, *range, *shader_offset, *element_stride, *format)?;
    *element_stride = Some(STRIDE);
    Ok(binding)
}

fn subsurface_slot(k: SlotKey, ids: impl FnOnce() -> Result<(u16, u16)>) -> Result<bool> {
    if k.table != Table::A || k.stage != 0 || k.dword != 90 {
        return Ok(false);
    }
    let (semantic, published) = ids()?;
    Ok([semantic, published].into_iter().all(|id| id != 0 && id >> 2 == k.slot))
}

fn class(table: Table) -> Result<SlotClass> {
    Ok(match table {
        Table::A | Table::B => SlotClass::C0,
        Table::C => SlotClass::C12,
        Table::F => SlotClass::C3,
        other => bail!("unsupported MV-14 input table {other:?}"),
    })
}

// Verify every local consumer, including bindings shared by the VS and PS.
// The linked plan alone does not carry the reflection write bit.
fn reflected(
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
    b: &PlannedBinding,
) -> Result<()> {
    ensure!(programs.len() == plan.stages.len(), "stage count mismatch");
    let mut seen = vk::ShaderStageFlags::empty();
    for (stage, program) in plan.stages.iter().zip(programs) {
        for &(local, relocated) in &stage.remap {
            if relocated != b.binding {
                continue;
            }
            let mut matching = program
                .lowered
                .descriptors
                .iter()
                .filter(|d| d.binding == local);
            let d = matching
                .next()
                .with_context(|| format!("missing {:?} descriptor {local}", stage.flags))?;
            ensure!(
                program.flags == stage.flags
                    && matching.next().is_none()
                    && d.set == 0
                    && !d.writable
                    && d.kind == b.kind
                    && d.detail == b.detail
                    && binder::descriptor_type(&d.kind) == b.ty,
                "incompatible or writable {:?} descriptor {local}: {d:?}",
                stage.flags
            );
            seen |= stage.flags;
        }
    }
    ensure!(
        !seen.is_empty() && seen == b.stages,
        "expected {:?} reads, found {seen:?}",
        b.stages
    );
    Ok(())
}

fn buffer_window(
    ty: Ty,
    offset: u64,
    range: u64,
    bias: u32,
    stride: Option<u32>,
    format: Option<vk::Format>,
) -> Result<()> {
    let bias = u64::from(bias);
    ensure!(
        offset.checked_add(range).is_some() && range > bias,
        "invalid buffer window {offset}+{bias} range {range}"
    );
    match ty {
        Ty::STORAGE_BUFFER => ensure!(bias == 0, "storage buffer shader offset {bias}"),
        Ty::UNIFORM_TEXEL_BUFFER => {
            let bytes = format
                .and_then(startup_texel_views::texel_bytes)
                .context("unknown sampled texel size")?;
            let size = u64::from(bytes);
            ensure!(
                stride.is_none_or(|s| s == bytes)
                    && (offset + bias).is_multiple_of(size)
                    && (range - bias).is_multiple_of(size),
                "incomplete {format:?} texel window {offset}+{bias} range {range} stride {stride:?}"
            );
        }
        _ => bail!("unsupported input buffer {ty:?}"),
    }
    Ok(())
}

fn check(b: &PlannedBinding, native: &NativeBinding) -> Result<()> {
    binder::check_native(b, native)?;
    match native {
        NativeBinding::Image {
            image,
            view,
            owner,
            range,
            ..
        } => ensure!(
            *owner != PLACEHOLDER_OWNER
                && *image != vk::Image::null()
                && *view != vk::ImageView::null()
                && range.level_count != 0
                && range.layer_count != 0,
            "invalid image {owner}"
        ),
        NativeBinding::Buffer {
            buffer,
            offset,
            range,
            shader_offset,
            element_stride,
            format,
            ..
        } => {
            ensure!(*buffer != vk::Buffer::null(), "null buffer");
            buffer_window(
                b.ty,
                *offset,
                *range,
                *shader_offset,
                *element_stride,
                *format,
            )?;
        }
    }
    Ok(())
}

fn sampled_type(kind: &sv_shader::DescKind) -> Result<vk::ImageViewType> {
    use sv_shader::{DescKind, ImageDim};
    use vk::ImageViewType as View;
    let DescKind::SampledImage { dim, arrayed, ms: false, .. } = kind else {
        bail!("unsupported tiled sampled record {kind:?}");
    };
    Ok(match (*dim, *arrayed) {
        (ImageDim::D1, false) => View::TYPE_1D,
        (ImageDim::D1, true) => View::TYPE_1D_ARRAY,
        (ImageDim::D2, false) => View::TYPE_2D,
        (ImageDim::D2, true) => View::TYPE_2D_ARRAY,
        (ImageDim::D3, false) => View::TYPE_3D,
        (ImageDim::Cube, false) => View::CUBE,
        (ImageDim::Cube, true) => View::CUBE_ARRAY,
        _ => bail!("unsupported tiled image shape {kind:?}"),
    })
}

// Keep the selected graphics record. A mounted dictionary publication may
// have no ordinary reader binding, but must still match its current token.
fn sampled_record(image: usize, record: usize, kind: &sv_shader::DescKind) -> Result<NativeBinding> {
    use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
    let expected = sampled_type(kind)?;
    if let Some((binding, actual)) =
        chokes::resolve_sampled_shape(image, record, expected == vk::ImageViewType::CUBE)?
    {
        ensure!(actual == Some(expected) || (actual.is_none() && expected == vk::ImageViewType::TYPE_2D),
                "tiled view {record:#x} expected {expected:?}, got {actual:?}");
        return Ok(binding);
    }
    let token = ImageMemory::live()?.u64_at(
        record.checked_add(0x18).context("tiled texture token overflow")?,
    )? as usize;
    crate::native_geometry::dictionary_image(None, record, token, expected)
}

fn structured(
    owner: &'static str,
    slice: crate::startup_reader_draws::BufferSlice,
    stride: u32,
) -> NativeBinding {
    NativeBinding::Buffer {
        owner,
        buffer: slice.buffer,
        offset: slice.offset,
        range: slice.range,
        shader_offset: 0,
        element_stride: Some(stride),
        format: None,
        lease: slice.lease,
    }
}

#[derive(Debug, Default)]
pub(super) struct Incoming {
    pub native: BTreeMap<u32, NativeBinding>,
    pub empty_scene: BTreeSet<u32>,
}

pub(super) fn acquire(
    image: usize,
    frame: sv_frame::FrameGeneration,
    tables: &BindTables,
    plan: &BindPlan,
    stages: &[binder::LoweredStage],
    reserved: &BTreeSet<u32>,
    null_descriptor: bool,
) -> Result<Incoming> {
    let programs = stages
        .iter()
        .map(binder::LoweredStage::program)
        .collect::<Vec<_>>();
    let mut incoming = Incoming::default();
    let mut errors = Vec::new();
    for b in &plan.bindings {
        // tile_graphics::bank_slots matched both local count references and
        // verified the USER0+10h owner paths before this pass was selected.
        if reserved.contains(&b.binding)
            || (b.immutable.is_some() && b.ty == Ty::SAMPLER)
            || (matches!(b.source, binder::Source::Owner(_))
                && b.slot.is_none()
                && matches!(
                    b.detail,
                    Detail::RuntimeSampledImageArray { .. }
                        | Detail::RuntimeSampledImageCount { .. }
                ))
        {
            continue;
        }
        let result = (|| -> Result<Option<NativeBinding>> {
            reflected(plan, &programs, b)?;
            let k = b.slot.context("missing engine slot")?;
            let class = class(k.table)?;
            let slot = k.slot.into();
            let pending = tables.gfx.pending_len(class, slot);
            ensure!(
                pending == Some(0),
                "unavailable or pending publication {pending:?}"
            );
            let value = tables
                .gfx
                .get(class, slot)
                .context("outside graphics table")?;
            // Table 1 also carries fragment reads. reflected() above checks
            // every consuming shader against this relocated binding.
            if k.stage == 1
                && k.table == Table::B && b.ty == Ty::SAMPLED_IMAGE && matches!(value, Bound::Null)
            {
                use sv_shader::{Comp, DescKind, ImageDim};
                if let DescKind::SampledImage { dim, arrayed: false, ms: false, comp } = b.kind {
                    let mem = crate::native_geometry::title_mem::ImageMemory::live()?;
                    let selected = match (u32::from(k.dword) * 8, dim, comp) {
                        (0xa0, ImageDim::D2, Comp::Float) | (0xe0, ImageDim::D2, Comp::Float | Comp::Uint) =>
                            super::tile_aux_sample::acquire(&mem, image, k)?,
                        (0x100, ImageDim::D3, Comp::Uint) =>
                            Some(crate::native_geometry::mesh_route::tiled_volume(&mem, image, k.slot)?.1),
                        _ => None,
                    };
                    if let Some(binding) = selected {
                        check(b, &binding)?;
                        return Ok(Some(binding));
                    }
                }
            }
            if b.stages == vk::ShaderStageFlags::FRAGMENT
                && matches!((k.table, b.ty), (Table::B, Ty::SAMPLED_IMAGE) | (Table::F, Ty::STORAGE_BUFFER))
            {
                let m = crate::native_geometry::title_mem::ImageMemory::live()?;
                if let Some(binding) = super::tile_inherited::pixel_resource(&m, image, k, value)? {
                    check(b, &binding)?;
                    return Ok(Some(binding));
                }
                if matches!(value, Bound::Null)
                    && let Some(record) = subsurface_record(&m, k, || {
                        crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0xA8B3_F448)
                    })?
                {
                    let binding = sampled_record(image, record, &b.kind)?;
                    check(b, &binding)?;
                    return Ok(Some(binding));
                }
                if k.table == Table::B && k.stage == 0 && matches!(value, Bound::Null)
                    && matches!(k.dword, 144 | 208 | 220 | 336)
                    && let Some(binding) = super::tile_volume_bank::acquire(&m, image, k)?
                {
                    check(b, &binding)?;
                    return Ok(Some(binding));
                }
                let component = match u32::from(k.dword) * 8 {
                    0x9e0 | 0xc40 | 0xd60 | 0xf40 => sv_shader::Comp::Uint,
                    0xce0 if super::tile_previous::history_uint(&m)? => sv_shader::Comp::Uint,
                    0x360 if super::tile_previous::secondary_uint(&m)? => sv_shader::Comp::Uint,
                    0x440 if super::tile_aux_history::aux_uint(&m)? => sv_shader::Comp::Uint,
                    _ => sv_shader::Comp::Float,
                };
                if matches!(b.kind, sv_shader::DescKind::SampledImage {
                    dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp,
                } if comp == component) && k.table == Table::B && k.stage == 0 {
                    let selected = match (u32::from(k.dword) * 8, value) {
                        (0xdc0, Bound::Record(p)) =>
                            super::tile_water_grid::acquire(&m, image, k, p.get())?,
                        (0x11a0 | 0x780 | 0xb80, Bound::Null) =>
                            super::tile_water_samples::acquire(&m, image, k)?,
                        (0x9c0, Bound::Null) => super::tile_bank_sample::acquire(&m, image, k)?,
                        (0xce0 | 0x360, Bound::Null) => super::tile_previous::acquire(&m, image, k)?,
                        (0x440, Bound::Null) => super::tile_aux_history::acquire(&m, image, k)?,
                        (0xde0, Bound::Null) => super::tile_history_sample::acquire(&m, image, k)?,
                        (0x2e0 | 0x7a0 | 0x8c0, Bound::Null) =>
                            crate::native_geometry::mesh_route::tiled_direct_image(&m, image, k)?,
                        (0x9e0 | 0xd60, Bound::Null | Bound::Record(_))
                        | (0xda0 | 0x1020 | 0x9a0 | 0xe00, Bound::Null)
                        | (0xc40 | 0xf40 | 0x1120, Bound::Record(_)) => {
                            use super::tile_scene_views::Selection;
                            match super::tile_scene_views::acquire(&m, image, k, value)? {
                                Some(Selection::Image(binding)) => Some(binding),
                                Some(Selection::Empty) => {
                                    ensure!(null_descriptor, "explicit empty scene view needs nullDescriptor");
                                    return Ok(None);
                                }
                                None => None,
                            }
                        }
                        _ => None,
                    };
                    if let Some(binding) = selected {
                        check(b, &binding)?;
                        return Ok(Some(binding));
                    }
                }
            }
            let binding = match value {
                Bound::Inline(row) if k.table == Table::A && b.ty == Ty::STORAGE_BUFFER
                    && row.format == sv_prim::startup_ctx_inline_buffer::InlineFormat::Structured => {
                    let mut slice = None;
                    super::services::with_job_recording(&mut |rec| {
                        ensure!(rec.key == Some(frame), "MV-14 geometry recording changed frame");
                        slice = crate::sched::startup_instance_culling::tile_geometry_row(
                            image, rec, k.slot, row.ptr, u64::from(row.bytes), row.stride,
                        )?;
                        Ok(())
                    })?;
                    structured("MV-14 geometry", slice.context("unowned inline geometry")?, row.stride)
                }
                Bound::Null if matches!(k.table, Table::A | Table::F) && b.ty == Ty::STORAGE_BUFFER => {
                    use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
                    let m = ImageMemory::live()?;
                    // Entry 40 at 09E1B170. Only the read-only inline root
                    // shares the full-range output of the MV-08 dispatch.
                    if k.table == Table::A && k.stage == 1 && k.dword == 4
                        && b.stages == vk::ShaderStageFlags::FRAGMENT
                        && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        let selects = |id: u16| id != 0 && id >> 2 == k.slot;
                        if selects(crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0x3697_ff0a))
                            && selects(m.u16_at(m.global(0x0b9a_aa90))?)
                        {
                            let slice = crate::native_lighting::tile_bank::infinite_output(frame, &m)?;
                            let binding = structured("MV-08 infiniteRR", slice, 16);
                            check(b, &binding)?;
                            return Ok(Some(binding));
                        }
                    }
                    if k.table == Table::A && k.stage == 0 && u32::from(k.dword) * 8 == 0x2c0
                        && matches!(crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0x9280_a9bf),
                            id if id != 0 && id >> 2 == k.slot)
                        && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        let layout = crate::startup_post_default_roots::PostDefaultRoot::Third.layout();
                        let slice = crate::native_geometry::depth_lists::acquire_third_root(&m)?;
                        ensure!(slice.range == layout.byte_len() as u64, "third root changed size");
                        let binding = structured("MV-14 third rotating root", slice, layout.stride);
                        check(b, &binding)?;
                        return Ok(Some(binding));
                    }
                    if k.table == Table::A && k.stage == 0 && k.dword == 58
                        && matches!(crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0xbd93_bf83),
                            id if id != 0 && id >> 2 == k.slot)
                        && binder::read_only_storage_buffer(plan, &programs, k)
                        && let Some(grid) = crate::native_geometry::mesh_route::resolve_tiled_grid(&m, image, k)?
                    {
                        check(b, &grid)?;
                        return Ok(Some(grid));
                    }
                    if embedded_slot(k, || Ok((
                        crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0x8311_ff80),
                        m.u16_at(m.global(0x0c37_ad80))?,
                    )))? && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        let binding = embedded_table(&m, |record| chokes::resolve_binding(image, record))?;
                        check(b, &binding)?;
                        return Ok(Some(binding));
                    }
                    // PS6196 at 063D4BA9 inherits the same sampled skin table as MV-09.
                    if skin_slot(k, || crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0xb2d1_c3bc))
                        && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        let tls = crate::native_geometry::title_mem::guest_tls().context("missing skin table TLS")?;
                        let slice = crate::native_lighting::cascade_reveal_live::sampled_skin_table(
                            &m, image, tls, k.slot,
                        )?;
                        let binding = structured("MV-14 skin table", slice, 32);
                        check(b, &binding)?;
                        return Ok(Some(binding));
                    }
                    // 029976CF registers CE94CDE4 at BF1FEA8. 00932736..54
                    // samples the full 128x48 row-180 table via BF1FEA0+28.
                    if subsurface_slot(k, || Ok((
                        crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0xce94_cde4),
                        m.u16_at(m.global(0x0bf1_fea8))?,
                    )))? && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        let slice = crate::startup_row180_subsurface_buffers::sampled_table(image)?;
                        let binding = structured("MV-14 subsurface table", slice, 48);
                        check(b, &binding)?;
                        return Ok(Some(binding));
                    }
                    // The first rotating root is published through C036A94
                    // (6E8725E4). Sample the current TLS lane at consumption.
                    let id = m.u16_at(m.global(0x0C03_6A94))?;
                    let tls = crate::native_geometry::title_mem::guest_tls().context("missing frame TLS")?;
                    let slice = crate::native_geometry::compute_frame_buffer(&m, tls, image, k)?
                        .context("unresolved input Null")?;
                    if k.table == Table::A && id != 0 && id >> 2 == k.slot {
                        let layout = crate::startup_post_default_roots::PostDefaultRoot::First.layout();
                        ensure!(slice.range == layout.byte_len() as u64, "first root changed size");
                        structured("MV-14 first rotating root", slice, layout.stride)
                    } else {
                        super::tile_inherited::buffer("MV-14 frame row", slice)
                    }
                }
                Bound::Transient(t) => transient_binding(t),
                Bound::NativeSampledImage(get) | Bound::NativeBuffer(get) => get()?,
                Bound::NativeStorage(storage) => {
                    ensure!(
                        !storage.access.writes(),
                        "writable native storage {}",
                        storage.owner
                    );
                    storage.binding()
                }
                Bound::Record(p) if k.table == Table::B && b.ty == Ty::SAMPLED_IMAGE => {
                    sampled_record(image, p.get(), &b.kind)?
                }
                Bound::Record(p) => {
                    let inline = if k.table == Table::A
                        && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        crate::native_geometry::mesh_route::resolve_bound_temporal(
                            image,
                            k,
                            p.get(),
                        )?
                    } else {
                        None
                    };
                    match inline {
                        Some(binding) => binding,
                        None => chokes::resolve_binding(image, p.get())?
                            .with_context(|| format!("unresolved record {p:?}"))?,
                    }
                }
                other => bail!("unresolved input {other:?}"),
            };
            check(b, &binding)?;
            Ok(Some(binding))
        })();
        match result {
            Ok(Some(binding)) => {
                incoming.native.insert(b.binding, binding);
            }
            Ok(None) => {
                incoming.empty_scene.insert(b.binding);
            }
            Err(e) => errors.push(format!("{} {:?} {:?}: {e:#}", b.binding, b.ty, b.slot)),
        }
    }
    if !errors.is_empty() {
        let resolved = plan
            .bindings
            .iter()
            .filter(|b| incoming.native.contains_key(&b.binding) || incoming.empty_scene.contains(&b.binding))
            .map(|b| (b.binding, b.ty, b.slot))
            .collect::<Vec<_>>();
        bail!("MV-14 incoming bindings {errors:?} (resolved {resolved:?}) empty_scene={:?}", incoming.empty_scene);
    }
    Ok(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn companion_texture_requires_both_ids_and_the_selected_sampled_record() -> Result<()> {
        use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};
        let mut m = FakeMemory::default();
        let k = SlotKey { stage: 0, table: Table::B, slot: 439, dword: 464 };
        let id = k.slot << 2;
        m.write(m.g(0x0BF1_FEAA), &(id | 1).to_le_bytes())?;
        assert_eq!(subsurface_record(&m, k, || id + 4)?, None);
        m.put_u64(m.g(0x0BF1_FEB8), 0)?;
        assert!(subsurface_record(&m, k, || id).is_err());
        m.put_u64(m.g(0x0BF1_FEB8), 0x40000)?;
        m.put_u64(0x40028, 0x50000)?;
        assert_eq!(subsurface_record(&m, k, || id)?, Some(0x50000));
        m.write(m.g(0x0BF1_FEAA), &(id - 4).to_le_bytes())?;
        assert_eq!(subsurface_record(&m, k, || id)?, None);
        Ok(())
    }

    #[test]
    fn embedded_table_needs_both_semantics_and_exact_path() -> Result<()> {
        let k = SlotKey { stage: 0, table: Table::A, slot: 213, dword: 30 };
        let id = k.slot << 2;
        assert!(embedded_slot(k, || Ok((id, id | 1)))?);
        for ids in [(0, id), (id, 0), (id + 4, id), (id, id - 4)] {
            assert!(!embedded_slot(k, || Ok(ids))?);
        }
        for other in [
            SlotKey { stage: 1, ..k },
            SlotKey { table: Table::F, ..k },
            SlotKey { dword: 62, ..k },
            SlotKey { slot: 0, ..k },
        ] {
            assert!(!embedded_slot(other, || panic!("unrelated lookup"))?);
        }
        Ok(())
    }

    #[test]
    fn embedded_table_preserves_sampled_lease_and_rejects_missing_or_short_alias() -> Result<()> {
        use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};
        use ash::vk::Handle;
        use std::sync::Arc;
        let mut m = FakeMemory::default();
        let root = 0x20000;
        let record = root + 0x40;
        assert!(embedded_table(&m, |_| unreachable!()).is_err());
        m.put_u64(m.g(0x0C37_AD70), root as u64)?;
        assert!(embedded_table(&m, |_| unreachable!()).is_err());
        m.put_u64(root + 0x28, record as u64)?;
        m.put_u32(root + 8, 2)?;
        m.put_u32(root + 12, 0x103c)?;
        assert!(embedded_table(&m, |_| unreachable!()).is_err());
        m.put_u64(record + 8, root as u64)?;
        let owner: chokes::Lease = Arc::new(());
        let binding = |range, element_stride| NativeBinding::Buffer {
            owner: "8311FF80 test", buffer: vk::Buffer::from_raw(1), offset: 256, range,
            shader_offset: 0, element_stride, format: None, lease: owner.clone(),
        };
        let selected = embedded_table(&m, |p| {
            assert_eq!(p, record);
            Ok(Some(binding(120, None)))
        })?;
        let NativeBinding::Buffer { offset: 256, element_stride: Some(60), lease, .. } = selected
        else { panic!("wrong structured window") };
        assert!(Arc::ptr_eq(&lease, &owner));
        assert!(embedded_table(&m, |_| Ok(Some(binding(60, Some(60))))).is_err());
        assert!(embedded_table(&m, |_| Ok(Some(binding(120, Some(32))))).is_err());
        m.put_u32(root + 12, 32)?;
        assert!(embedded_table(&m, |_| unreachable!()).is_err());
        Ok(())
    }

    #[test]
    fn subsurface_requires_both_ids_on_stage_zero_a90() -> Result<()> {
        let k = SlotKey { stage: 0, table: Table::A, slot: 446, dword: 90 };
        let id = k.slot << 2;
        assert!(subsurface_slot(k, || Ok((id, id | 3)))?);
        for ids in [(id, 0), (0, id), (id + 4, id), (id, id - 4)] {
            assert!(!subsurface_slot(k, || Ok(ids))?);
        }
        for other in [
            SlotKey { stage: 1, ..k },
            SlotKey { table: Table::F, ..k },
            SlotKey { dword: 62, ..k },
        ] {
            assert!(!subsurface_slot(other, || panic!("unrelated semantic lookup"))?);
        }
        Ok(())
    }

    #[test]
    fn skin_table_matches_only_the_selected_stage_table_and_semantic() {
        let k = SlotKey { stage: 0, table: Table::A, slot: 209, dword: 62 };
        assert!(skin_slot(k, || 0x344));
        assert!(skin_slot(SlotKey { slot: 17, ..k }, || (17 << 2) | 3));
        assert!(!skin_slot(k, || 0x348));
        assert!(!skin_slot(SlotKey { slot: 0, ..k }, || 0));
        for other in [
            SlotKey { stage: 1, ..k },
            SlotKey { table: Table::F, ..k },
            SlotKey { dword: 58, ..k },
        ] {
            assert!(!skin_slot(other, || panic!("unrelated semantic lookup")));
        }
    }

    #[test]
    fn dictionary_records_preserve_shader_shape() {
        use sv_shader::{Comp, DescKind, ImageDim};
        let view = |dim, arrayed, ms| sampled_type(&DescKind::SampledImage {
            dim, arrayed, ms, comp: Comp::Float,
        });
        assert_eq!(view(ImageDim::D2, true, false).unwrap(), vk::ImageViewType::TYPE_2D_ARRAY);
        assert_eq!(view(ImageDim::Cube, false, false).unwrap(), vk::ImageViewType::CUBE);
        assert_eq!(view(ImageDim::D3, false, false).unwrap(), vk::ImageViewType::TYPE_3D);
        assert!(view(ImageDim::D3, true, false).is_err());
        assert!(view(ImageDim::D2, false, true).is_err());
    }

    #[test]
    fn typed_reads_consume_complete_texels_after_bias() {
        let read = |offset, range, bias, stride| {
            buffer_window(
                Ty::UNIFORM_TEXEL_BUFFER,
                offset,
                range,
                bias,
                stride,
                Some(vk::Format::R32_UINT),
            )
        };
        assert!(read(16, 12, 4, Some(4)).is_ok());
        assert!(read(16, 12, 4, None).is_ok());
        assert!(read(16, 12, 4, Some(8)).is_err());
        assert!(read(16, 12, 12, None).is_err());
        assert!(read(16, 11, 4, None).is_err());
        assert!(read(17, 12, 4, None).is_err());
        assert!(read(u64::MAX - 3, 12, 4, None).is_err());
        assert!(buffer_window(Ty::UNIFORM_TEXEL_BUFFER, 0, 4, 0, None, None).is_err());
    }

    #[test]
    fn storage_reads_use_the_declared_range_directly() {
        assert!(buffer_window(Ty::STORAGE_BUFFER, 16, 8, 0, None, None).is_ok());
        assert!(buffer_window(Ty::STORAGE_BUFFER, 16, 8, 4, None, None).is_err());
        assert!(buffer_window(Ty::STORAGE_BUFFER, 16, 0, 0, None, None).is_err());
        assert!(buffer_window(Ty::STORAGE_TEXEL_BUFFER, 16, 8, 0, None, None).is_err());
    }
}
