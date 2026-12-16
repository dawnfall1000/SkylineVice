//! Shared frame, RDP and grass textures for model table B fields. The semantic
//! words select live slots, independently of a pass's USER[2] field offsets.
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_reader_chokes::{self as chokes, ImageRole, NativeBinding};
use crate::startup_reader_draws as draws;
use anyhow::{Context, Result};
use ash::vk;
use std::sync::Arc;
use sv_prim::startup_prim_texfamily as tex;
use sv_shader::{Comp, DescKind, ImageDim};

#[path = "mesh_top_down.rs"]
mod top_down;
pub(crate) use top_down::publish_top_down_frame;

const FRAME_ID: u32 = 0x0C03_6ACC;
const FRAME_TEXTURE: u32 = 0x0C03_6BD0;

// 0092E804..22 and 00931CA4..C3 select the texture itself, unlike
// the scene wrappers whose +8 holds a texture. Only for empty slots.
fn tiled_direct_source(
    mem: &dyn TitleMemory,
    key: draws::SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<(usize, usize)>> {
    if key.stage != 0 || key.table != draws::Table::B {
        return Ok(None);
    }
    let (hash, word, cell) = match u32::from(key.dword) * 8 {
        0x2e0 => (0x64cd_cf0b, 0x0c37_ab0c, 0x0c37_ab28), // 029924D8
        0x7a0 => (0x861c_93f6, 0x0c03_6ace, 0x0c03_6b58),
        0x8c0 => (0x3e80_38db, 0x0c03_6b04, 0x0c03_6b08),
        _ => return Ok(None),
    };
    let matches = |id: u16| id != 0 && id >> 2 == key.slot;
    if !matches(semantic(hash)) || !matches(mem.u16_at(mem.global(word))?) {
        return Ok(None);
    }
    let mut texture = mem.global_ptr(cell)?;
    // 00933CE9..00933D08 chooses the fallback before reading texture+28.
    if hash == 0x64cd_cf0b && texture == 0 {
        texture = mem.global_ptr(0x0e54_01e0)?;
    }
    let record = cascade_record(mem, texture)?;
    Ok((record != 0).then_some((texture, record)))
}

pub(crate) fn tiled_direct_image(
    mem: &dyn TitleMemory,
    image: usize,
    key: draws::SlotKey,
) -> Result<Option<NativeBinding>> {
    let selected = tiled_direct_source(mem, key, |hash| {
        crate::startup_native_pass_slots::engine_semantic_id(image, 0, hash)
    })?;
    let Some((texture, record)) = selected else { return Ok(None) };
    super::super::depth_lists::fixed_sampled_as(
        mem, image, texture, record, vk::ImageViewType::TYPE_2D,
    ).map(Some)
}

// 0252BFE3 table index 32 selects B95E05A2. The mesh USER+100 and CS124
// USER4+150 reads share the wrapper at 02E3A31C, 036B5EBB and 063D4175.
fn tiled_volume_source(
    mem: &dyn TitleMemory,
    slot: u16,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<(usize, usize, usize)> {
    let id = semantic(0xb95e_05a2);
    let word = mem.u16_at(mem.global(0x0b9a_aa80))?;
    anyhow::ensure!(
        id != 0 && id >> 2 == slot && word != 0 && word >> 2 == slot,
        "B95E05A2 id={id:#x} B9AAA80={word:#x} expected B{slot}"
    );
    let wrapper = mem.global_ptr(0x0b9a_ab60)?;
    anyhow::ensure!(wrapper != 0, "missing B{slot} volume wrapper at B9AAB60");
    let backing = mem.u64_at(wrapper.checked_add(8).context("volume wrapper overflow")?)
        .with_context(|| format!("B{slot} volume wrapper={wrapper:#x}"))? as usize;
    anyhow::ensure!(backing != 0, "B{slot} volume wrapper={wrapper:#x} missing backing");
    let record = mem.u64_at(backing.checked_add(0x28).context("volume backing overflow")?)
        .with_context(|| format!("B{slot} volume wrapper={wrapper:#x} backing={backing:#x}"))? as usize;
    anyhow::ensure!(
        record != 0,
        "B{slot} volume wrapper={wrapper:#x} backing={backing:#x} missing sampled record"
    );
    Ok((wrapper, backing, record))
}

pub(crate) fn tiled_volume(
    mem: &dyn TitleMemory,
    image: usize,
    slot: u16,
) -> Result<(usize, NativeBinding)> {
    let (wrapper, backing, record) = tiled_volume_source(mem, slot, |hash| {
        crate::startup_native_pass_slots::engine_semantic_id(image, 0, hash)
    })?;
    let identity = || format!(
        "B{slot} B95E05A2 volume wrapper={wrapper:#x} backing={backing:#x} record={record:#x}"
    );
    // 041FD97D creates a transient root before the engine publishes its
    // wrapper. Its primary +60 record need not contain a descriptor token.
    let binding = match sv_prim::startup_prim_keyedtarget::sampled_tile_volume(image, backing, record)
        .with_context(identity)?
    {
        Some(view) => {
            let NativeBinding::Image { image: handle, .. } = &view else {
                anyhow::bail!("{} expected a volume image", identity())
            };
            // All 13 Z slices share one mip and array layer. Never turn
            // descriptor resolution into a first-use clear of this input.
            let runs = chokes::tracked_runs(image, *handle)?;
            anyhow::ensure!(runs.iter().any(|&(m, n, l, k, layout)|
                m == 0 && n > 0 && l == 0 && k > 0
                    && layout.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)
            ), "{} keyed image {handle:?} has no tracked contents", identity());
            view
        }
        None => super::super::depth_lists::fixed_sampled_as(
            mem, image, backing, record, vk::ImageViewType::TYPE_3D,
        ).with_context(identity)?,
    };
    Ok((backing, binding))
}

const PARTICLE_ID: u32 = 0x0C03_6AB2;
const PARTICLE_ROOT: u32 = 0x0D51_BC18;
const RDP_ID: u32 = 0x0C03_6AC4;
const RDP_ROOT: u32 = 0x0BE4_5AE0;
const WATER_FRAME_ID: u32 = 0x0C03_6AE4;
const WATER_FRAME_WRAPPER: u32 = 0x0CDE_6AE8;
const WATER_SAVED_ID: u32 = 0x0C03_6AEE;
const WATER_FRAME_OWNER: u32 = 0x0CD4_DFC0;
const GRASS_DICTIONARY_ID: u32 = 0x0C03_6B00;
const GRASS_DICTIONARY_TEXTURE: u32 = 0x0C03_6B60;
const GRASS_SHARED_ID: u32 = 0x0D06_865C;
const GRASS_SHARED_TEXTURE: u32 = 0x0C16_1A20;
const CASCADE_ID: u32 = 0x0C03_69E8;
const CASCADE_SHARED: u32 = 0x0E3D_1C30;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    semantic: u32,
    id: u16,
    texture: usize,
    record: usize,
    expected: vk::ImageViewType,
}

fn source(mem: &dyn TitleMemory, key: draws::SlotKey, kind: &DescKind) -> Result<Option<Source>> {
    if key.table != draws::Table::B {
        return Ok(None);
    }
    let DescKind::SampledImage {
        dim,
        arrayed,
        ms: false,
        comp: Comp::Float,
    } = kind
    else {
        return Ok(None);
    };
    let (candidates, expected): (&[(u32, u32)], vk::ImageViewType) = match (*dim, *arrayed) {
        // 00929083 reads the selected 36529973 texture directly for 12A7C75B.
        (ImageDim::D2, true) => (&[(FRAME_ID, FRAME_TEXTURE)], vk::ImageViewType::TYPE_2D_ARRAY),
        // 0164DE7F reads a wrapper for 136D4AF8.
        (ImageDim::D1, false) => (&[(PARTICLE_ID, PARTICLE_ROOT)], vk::ImageViewType::TYPE_1D),
        (ImageDim::D2, false) => (&[
            // 0164E8DE reads the C6F8AAEE wrapper published at 06419385.
            (RDP_ID, RDP_ROOT),
            // 0092CF6E/76 reads 3D781CDA directly. 0654F665/67C already
            // selected dictionary texture 1ACD5876 or the engine fallback.
            (GRASS_DICTIONARY_ID, GRASS_DICTIONARY_TEXTURE),
            // 029A33B9..D3 publishes F7387DD4. 00938EC5..EE5 uses +28
            // of the direct texture for PS6063 and PS6064.
            (GRASS_SHARED_ID, GRASS_SHARED_TEXTURE),
            // 0654DFB4 BBD20F53 (MS5142/PS5116 USER[2]+8D0).
            // 0093FDB2 reads the water frame wrapper's +8 texture.
            (WATER_FRAME_ID, WATER_FRAME_WRAPPER),
            // 0654E013 AEAA26D8 (PS5116 USER[2]+970). 0094083A
            // publishes the direct texture saved from frame owner +E8.
            (WATER_SAVED_ID, WATER_FRAME_OWNER),
        ], vk::ImageViewType::TYPE_2D),
        _ => return Ok(None),
    };
    let mut selected = None;
    for &(semantic, root) in candidates {
        let id = mem.u16_at(mem.global(semantic))?;
        if id != 0 && id >> 2 == key.slot {
            selected = Some((semantic, root, id));
            break;
        }
    }
    let Some((semantic, root, id)) = selected else { return Ok(None) };
    let mut texture = mem.global_ptr(root)?;
    if texture == 0 {
        return Ok(None);
    }
    let child = match root {
        PARTICLE_ROOT | RDP_ROOT | WATER_FRAME_WRAPPER => Some(8),
        WATER_FRAME_OWNER => Some(0xE8),
        _ => None,
    };
    if let Some(offset) = child {
        texture = mem.u64_at(
            texture
                .checked_add(offset)
                .with_context(|| format!("shared texture link overflow at root {root:#x} +{offset:#x}"))?,
        )? as usize;
        if texture == 0 {
            return Ok(None);
        }
    }
    let record = mem.u64_at(
        texture
            .checked_add(0x28)
            .context("shared texture record overflow")?,
    )? as usize;
    Ok((record != 0).then_some(Source {
        semantic,
        id,
        texture,
        record,
        expected,
    }))
}

pub(in crate::native_geometry) use top_down::Pair as ShadowPair;

/// A populated job slot can hold the same mounted record as a shared
/// publication. Never replace an override or an older publication by slot ID.
pub(in crate::native_geometry) fn resolve_bound(
    mem: &dyn TitleMemory,
    image: usize,
    key: draws::SlotKey,
    kind: &DescKind,
    selected: usize,
) -> Result<Option<draws::SlotView>> {
    with_bound_texture(mem, key, kind, selected, |texture, expected| {
        let binding = super::super::depth_lists::fixed_sampled_as(
            mem, image, texture, selected, expected,
        ).with_context(|| format!("bound B{} texture={texture:#x} record={selected:#x}", key.slot))?;
        sv_core::startup_guard_log::observe_once("mesh bound texture", u64::from(key.slot), ||
            format!("B{} texture={texture:#x} record={selected:#x} {binding:?}", key.slot));
        Ok(draws::SlotView::Native(binding))
    })
}

fn with_bound_texture<T>(
    mem: &dyn TitleMemory,
    key: draws::SlotKey,
    kind: &DescKind,
    selected: usize,
    lookup: impl FnOnce(usize, vk::ImageViewType) -> Result<T>,
) -> Result<Option<T>> {
    if selected == 0 || key.table != draws::Table::B {
        return Ok(None);
    }
    if matches!(kind, DescKind::SampledImage {
        dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
    }) {
        if let Some(texture) = super::super::depth_lists::shared_fixed_texture(mem, key.slot)? {
            if cascade_record(mem, texture)? != selected {
                return Ok(None);
            }
            return lookup(texture, vk::ImageViewType::TYPE_2D).map(Some);
        }
    }
    let Some(input) = source(mem, key, kind)? else { return Ok(None) };
    if input.record != selected {
        return Ok(None);
    }
    lookup(input.texture, input.expected).map(Some)
}

pub(in crate::native_geometry) fn resolve(
    mem: &dyn TitleMemory,
    image: usize,
    key: draws::SlotKey,
    kind: &DescKind,
    pair: &mut Option<top_down::Pair>,
) -> Result<Option<draws::SlotView>> {
    if key.table == draws::Table::B && matches!(kind, DescKind::SampledImage {
        dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
    }) {
        if let Some(texture) = super::super::depth_lists::shared_fixed_texture(mem, key.slot)? {
            let record = cascade_record(mem, texture)?;
            let binding = super::super::depth_lists::fixed_sampled_as(
                mem, image, texture, record, vk::ImageViewType::TYPE_2D,
            ).with_context(|| format!("mesh B{} texture={texture:#x} record={record:#x}", key.slot))?;
            sv_core::startup_guard_log::observe_once("mesh fixed texture", u64::from(key.slot), ||
                format!("B{} texture={texture:#x} record={record:#x} {binding:?}", key.slot));
            return Ok(Some(draws::SlotView::Native(binding)));
        }
        if let Some(binding) = top_down::resolve(mem, image, key, pair)? {
            return Ok(Some(draws::SlotView::Native(binding)));
        }
    }
    let Some(Source {
        semantic,
        id,
        texture,
        record,
        expected,
    }) = source(mem, key, kind)?
    else {
        if !cascade_slot(mem, key, kind)? {
            return Ok(None);
        }
        let (_, _, wrapper, texture) = cascade_source(mem)?;
        let record = cascade_record(mem, texture)?;
        if let Some(binding) = keyed_cascade(image, wrapper, texture, record)? {
            return Ok(Some(draws::SlotView::Native(binding)));
        }
        return Ok(cascade_binding(image, texture, record).map(draws::SlotView::Native));
    };
    let binding =
        super::super::depth_lists::fixed_sampled_as(mem, image, texture, record, expected)
            .with_context(|| {
                format!(
                    "shared B{} record {record:#x} expected {expected:?}",
                    key.slot
                )
            })?;
    sv_core::startup_guard_log::observe_once(
        "mesh shared texture",
        (u64::from(semantic) << 16) | u64::from(id),
        || {
            format!(
                "source={semantic:#x} id={id:#x} slot=B{} record={record:#x} binding={binding:?}",
                key.slot
            )
        },
    );
    Ok(Some(draws::SlotView::Native(binding)))
}

fn cascade_slot(mem: &dyn TitleMemory, key: draws::SlotKey, kind: &DescKind) -> Result<bool> {
    if key.table != draws::Table::B
        || !matches!(
            kind,
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float
            }
        )
    {
        return Ok(false);
    }
    let id = mem.u16_at(mem.global(CASCADE_ID))?;
    Ok(id != 0 && id >> 2 == key.slot)
}

// 00930E30 selects a shared scalar when either low bit is clear or no
// wrapper is present. A wrapper with a null child clears the slot (0093141D).
fn cascade_source(mem: &dyn TitleMemory) -> Result<(u32, u16, usize, usize)> {
    let parity = mem.u32_at(mem.global(0x0BED_0A50))?;
    anyhow::ensure!(parity <= 1, "invalid scene parity {parity}");
    let row = mem.global(0x0BE8_5980) + (parity as usize ^ 1) * 0x3360;
    let flags = mem.u16_at(row + 0x61B0)?;
    let wrapper = if flags & 3 == 3 {
        mem.u64_at(row + 0x61B8)? as usize
    } else {
        0
    };
    let texture = if wrapper == 0 {
        mem.global_ptr(CASCADE_SHARED)?
    } else {
        mem.u64_at(wrapper.checked_add(8).context("cascade wrapper overflow")?)? as usize
    };
    Ok((parity, flags, wrapper, texture))
}

fn cascade_record(mem: &dyn TitleMemory, texture: usize) -> Result<usize> {
    if texture == 0 {
        return Ok(0);
    }
    Ok(mem.u64_at(
        texture
            .checked_add(0x28)
            .context("cascade texture overflow")?,
    )? as usize)
}

// PS5996 PC 5EC performs a depth comparison. A colour texture with the
// right slot and a sampled view still cannot satisfy that instruction.
fn sampled_depth(binding: &NativeBinding, expected: &chokes::Lease) -> bool {
    let NativeBinding::Image {
        owner: "texfamily",
        role: ImageRole::Sampled,
        image,
        view,
        format,
        extent,
        usage,
        range,
        dimensions,
        lease,
        ..
    } = binding
    else {
        return false;
    };
    Arc::ptr_eq(lease, expected)
        && *image != vk::Image::null()
        && *view != vk::ImageView::null()
        && matches!(
            *format,
            vk::Format::D16_UNORM
                | vk::Format::X8_D24_UNORM_PACK32
                | vk::Format::D32_SFLOAT
                | vk::Format::D16_UNORM_S8_UINT
                | vk::Format::D24_UNORM_S8_UINT
                | vk::Format::D32_SFLOAT_S8_UINT
        )
        && usage.contains(vk::ImageUsageFlags::SAMPLED)
        && extent.width != 0
        && extent.height != 0
        && extent.depth == 1
        && range.aspect_mask == vk::ImageAspectFlags::DEPTH
        && range.layer_count == 1
        && range.base_array_layer < dimensions.1
        && range.level_count != 0
        && range
            .base_mip_level
            .checked_add(range.level_count)
            .is_some_and(|end| end <= dimensions.0)
}

// 02F2DC13/DCD0 create the two banks for passes 54 through 130.
// 064527F9 keeps the selected factory wrapper in the scene row. Its
// backing's inline sample has no guest token. The attachment companion
// at +61C0 and the auxiliary 00470036 target have independent lifetimes.
fn keyed_cascade(
    image: usize,
    wrapper: usize,
    texture: usize,
    record: usize,
) -> Result<Option<NativeBinding>> {
    let Some((binding, info)) = crate::startup_prim_keyedtarget::sampled_depth_root(
        image, texture, wrapper, record,
    )? else {
        return Ok(None);
    };
    anyhow::ensure!(
        info.key == 0x0082_0036,
        "cascade depth {texture:#x} unexpected planner interval {:#x} producer {:#x}",
        info.key, info.caller
    );
    sv_core::startup_guard_log::observe_once(
        "model cascade keyed depth",
        u64::from(info.caller),
        || format!(
            "producer={:#x} key={:#x} wrapper={wrapper:#x} backing={texture:#x} record={record:#x} extent={:?} {binding:?}",
            info.caller, info.key, info.extent
        ),
    );
    Ok(Some(binding))
}

fn cascade_binding(image: usize, texture: usize, record: usize) -> Option<NativeBinding> {
    if texture == 0 || record == 0 {
        return None;
    }
    let backing = tex::resolve_backing(image, texture)?;
    let (role, view, format, resource, range) = tex::resolve_view_with_format(image, record)?;
    if role != tex::Role::Sampled
        || !Arc::ptr_eq(&backing.image, &resource)
        || !resource.depth
        || backing.desc.samples != 0
        || tex::view_type_of(image, record)? != vk::ImageViewType::TYPE_2D
    {
        return None;
    }
    // Chokes validates the live descriptor token. Recheck the lease and
    // selected subresources in case the title republished either record.
    let binding = chokes::resolve_binding(image, record).ok()??;
    let NativeBinding::Image {
        image: handle,
        view: bound_view,
        format: bound_format,
        range: bound,
        ..
    } = &binding
    else {
        return None;
    };
    if *handle != resource.image
        || !Arc::ptr_eq(&backing, &tex::resolve_backing(image, texture)?)
        || *bound_view != view
        || *bound_format != format
        || bound.aspect_mask != range.aspect_mask
        || bound.base_mip_level != range.base_mip_level
        || bound.level_count != range.level_count
        || bound.base_array_layer != range.base_array_layer
        || bound.layer_count != range.layer_count
    {
        return None;
    }
    let expected: chokes::Lease = resource;
    sampled_depth(&binding, &expected).then_some(binding)
}

pub(super) fn cascade_diagnostic(mem: &dyn TitleMemory, image: usize) -> Result<String> {
    let id = mem.u16_at(mem.global(CASCADE_ID))?;
    let (parity, flags, wrapper, texture) = cascade_source(mem)?;
    let record = cascade_record(mem, texture)?;
    let shared = mem.global_ptr(CASCADE_SHARED)?;
    let transient = crate::startup_output::startup_transient_transition::TEXTURES
        .lock().ok()
        .and_then(|owners| owners.get(&(image, texture)).cloned())
        .map(|t| t.describe_owner());
    let banks = [
        mem.global_ptr(0x0BE8_5BA8)?,
        mem.global_ptr(0x0BE8_5BB0)?,
        mem.global_ptr(0x0BE8_5BB8)?,
    ];
    let backing = tex::resolve_backing(image, texture);
    let view = tex::resolve_view_with_format(image, record);
    let ty = tex::view_type_of(image, record);
    let same_image = backing
        .as_ref()
        .zip(view.as_ref())
        .map(|(b, v)| Arc::ptr_eq(&b.image, &v.3));
    let backing = backing.as_ref().map(|b| {
        format!(
            "generation={} image={:?} format={:?} extent={:?} usage={:?} depth={} samples={}",
            b.generation,
            b.image.image,
            b.image.format,
            b.image.extent,
            b.image.usage,
            b.image.depth,
            b.desc.samples
        )
    });
    let view = view.as_ref().map(|(role, handle, format, img, range)| {
        format!("role={role:?} view={handle:?} format={format:?} image={:?} extent={:?} range={range:?}",
            img.image, img.extent)
    });
    let binding = if record == 0 {
        Ok(None)
    } else {
        chokes::resolve_binding(image, record)
    };
    Ok(format!(
        "78262FB4 id={id:#x} parity={parity} flags={flags:#x} wrapper={wrapper:#x} texture={texture:#x} record={record:#x} shared={shared:#x} selected_shared={} banks={banks:x?} transient={transient:?} backing={backing:?} view={view:?} type={ty:?} same_image={same_image:?} binding={binding:?}",
        shared == texture
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn cascade_opposite_bank_distinguishes_absent_wrapper_from_absent_child() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(0x0E3D_1C30), 0x70000)?;
        for parity in [0, 1] {
            mem.put_u32(mem.g(0x0BED_0A50), parity)?;
            let row = mem.g(0x0BE8_5980) + (parity as usize ^ 1) * 0x3360;
            mem.write(row + 0x61B0, &3u16.to_le_bytes())?;
            assert_eq!(cascade_source(&mem)?.3, 0x70000);
            mem.put_u64(row + 0x61B8, 0x80000)?;
            mem.put_u64(0x80008, 0)?;
            assert_eq!(cascade_source(&mem)?.3, 0);
            mem.put_u64(0x80008, 0x90000)?;
            assert_eq!(cascade_source(&mem)?.3, 0x90000);
            for flags in 0u16..3 {
                mem.write(row + 0x61B0, &flags.to_le_bytes())?;
                assert_eq!(cascade_source(&mem)?.3, 0x70000);
            }
        }
        Ok(())
    }

    const KEY: draws::SlotKey = draws::SlotKey {
        stage: 1,
        table: draws::Table::B,
        slot: 77,
        dword: 5,
    };
    const ARRAY: DescKind = DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed: true,
        ms: false,
        comp: Comp::Float,
    };
    const LINE: DescKind = DescKind::SampledImage {
        dim: ImageDim::D1,
        arrayed: false,
        ms: false,
        comp: Comp::Float,
    };
    const PLANE: DescKind = DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed: false,
        ms: false,
        comp: Comp::Float,
    };

    #[test]
    fn cascade_only_claims_a_live_float_plane_semantic() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(!cascade_slot(
            &mem,
            draws::SlotKey { slot: 0, ..KEY },
            &PLANE
        )?);
        mem.write(mem.g(0x0C03_69E8), &((KEY.slot << 2) | 3).to_le_bytes())?;
        assert!(cascade_slot(&mem, KEY, &PLANE)?);
        assert!(!cascade_slot(
            &mem,
            draws::SlotKey {
                slot: KEY.slot + 1,
                ..KEY
            },
            &PLANE
        )?);
        assert!(!cascade_slot(
            &mem,
            draws::SlotKey {
                table: draws::Table::D,
                ..KEY
            },
            &PLANE
        )?);
        for kind in [
            ARRAY,
            LINE,
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: true,
                comp: Comp::Float,
            },
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Uint,
            },
        ] {
            assert!(!cascade_slot(&mem, KEY, &kind)?);
        }
        assert!(resolve(&mem, 0, KEY, &PLANE, &mut None)?.is_none());
        mem.put_u64(mem.g(CASCADE_SHARED), 0x90000)?;
        assert!(resolve(&mem, 0, KEY, &PLANE, &mut None)?.is_none());
        Ok(())
    }

    #[test]
    fn cascade_rejects_stale_colour_and_attachment_views() {
        use ash::vk::Handle;
        let lease: chokes::Lease = Arc::new(());
        let binding = NativeBinding::Image {
            owner: "texfamily",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::D32_SFLOAT,
            extent: vk::Extent3D {
                width: 256,
                height: 256,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::DEPTH)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: lease.clone(),
        };
        assert!(sampled_depth(&binding, &lease));
        let other: chokes::Lease = Arc::new(());
        assert!(!sampled_depth(&binding, &other));
        for case in 0..6 {
            let mut candidate = binding.clone();
            let NativeBinding::Image {
                role,
                format,
                usage,
                range,
                view,
                ..
            } = &mut candidate
            else {
                unreachable!()
            };
            match case {
                0 => *role = ImageRole::Depth,
                1 => *format = vk::Format::R32_SFLOAT,
                2 => *usage = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                3 => range.aspect_mask = vk::ImageAspectFlags::COLOR,
                4 => range.base_mip_level = 1,
                _ => *view = vk::ImageView::null(),
            }
            assert!(!sampled_depth(&candidate, &lease), "invalid case {case}");
        }
    }

    #[test]
    fn tiled_volume_follows_the_selected_wrapper_and_both_semantics() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(0x0b9a_ab60), 0x30000)?;
        mem.put_u64(0x30028, 0xdead0)?;
        mem.put_u64(0x30008, 0x40000)?;
        mem.put_u64(0x40028, 0x50000)?;
        for slot in [628u16, 79] {
            let id = slot << 2;
            mem.write(mem.g(0x0b9a_aa80), &(id | 1).to_le_bytes())?;
            let semantic = |hash: u32| {
                assert_eq!(hash, 0xb95e_05a2);
                id
            };
            assert_eq!(tiled_volume_source(&mem, slot, semantic)?, (0x30000, 0x40000, 0x50000));
            assert!(tiled_volume_source(&mem, slot, |_| id + 4).is_err());
            mem.write(mem.g(0x0b9a_aa80), &(id + 4).to_le_bytes())?;
            assert!(tiled_volume_source(&mem, slot, semantic).is_err());
        }
        mem.write(mem.g(0x0b9a_aa80), &0u16.to_le_bytes())?;
        assert!(tiled_volume_source(&mem, 0, |_| 1).is_err());
        mem.write(mem.g(0x0b9a_aa80), &1u16.to_le_bytes())?;
        assert!(tiled_volume_source(&mem, 0, |_| 0).is_err());
        Ok(())
    }

    #[test]
    fn tiled_volume_rejects_missing_or_overflowing_links() -> Result<()> {
        let mut mem = FakeMemory::default();
        let id = 628u16 << 2;
        mem.write(mem.g(0x0b9a_aa80), &id.to_le_bytes())?;
        mem.put_u64(8, 0x40000)?;
        mem.put_u64(0x28, 0x50000)?;
        for (wrapper, backing, record) in [
            (0, 0x40000, 0x50000),
            (u64::MAX, 0x40000, 0x50000),
            (0x30000, 0, 0x50000),
            (0x30000, u64::MAX, 0x50000),
            (0x30000, 0x40000, 0),
        ] {
            mem.put_u64(mem.g(0x0b9a_ab60), wrapper)?;
            mem.put_u64(0x30008, backing)?;
            mem.put_u64(0x40028, record)?;
            assert!(tiled_volume_source(&mem, 628, |_| id).is_err());
        }
        Ok(())
    }

    #[test]
    fn tiled_direct_views_need_both_semantics_and_the_primary_record() -> Result<()> {
        for (slot, byte, hash, word, cell) in [
            (212u16, 0x2e0, 0x64cd_cf0b, 0x0c37_ab0c, 0x0c37_ab28),
            (173u16, 0x7a0, 0x861c_93f6, 0x0c03_6ace, 0x0c03_6b58),
            (195u16, 0x8c0, 0x3e80_38db, 0x0c03_6b04, 0x0c03_6b08),
        ] {
            let key = draws::SlotKey { stage: 0, table: draws::Table::B, slot, dword: byte / 8 };
            let mut mem = FakeMemory::default();
            let id = slot << 2;
            let semantic = |h| { assert_eq!(h, hash); id };
            mem.write(mem.g(word), &(id | 1).to_le_bytes())?;
            mem.put_u64(mem.g(cell), 0x40000)?;
            mem.put_u64(0x40028, 0x50000)?;
            assert_eq!(tiled_direct_source(&mem, key, semantic)?, Some((0x40000, 0x50000)));
            assert_eq!(tiled_direct_source(&mem, key, |_| id + 4)?, None);
            mem.put_u64(0x40028, 0)?;
            assert_eq!(tiled_direct_source(&mem, key, semantic)?, None);
            mem.put_u64(0x40028, 0x50000)?;
            mem.write(mem.g(word), &(id + 4).to_le_bytes())?;
            assert_eq!(tiled_direct_source(&mem, key, semantic)?, None);
        }
        Ok(())
    }

    #[test]
    fn tiled_b212_falls_back_only_when_the_primary_texture_is_null() -> Result<()> {
        let mut mem = FakeMemory::default();
        let key = draws::SlotKey { stage: 0, table: draws::Table::B, slot: 212, dword: 0x2e0 / 8 };
        let id = (key.slot << 2) | 1;
        let semantic = |_| id;
        mem.write(mem.g(0x0c37_ab0c), &id.to_le_bytes())?;
        mem.put_u64(mem.g(0x0c37_ab28), 0x40000)?;
        mem.put_u64(mem.g(0x0e54_01e0), 0x41000)?;
        mem.put_u64(0x40028, 0x50000)?;
        mem.put_u64(0x41028, 0x51000)?;
        assert_eq!(tiled_direct_source(&mem, key, semantic)?, Some((0x40000, 0x50000)));
        mem.put_u64(0x40028, 0)?;
        assert_eq!(tiled_direct_source(&mem, key, semantic)?, None);
        mem.put_u64(mem.g(0x0c37_ab28), 0)?;
        assert_eq!(tiled_direct_source(&mem, key, semantic)?, Some((0x41000, 0x51000)));
        mem.put_u64(0x41028, 0)?;
        assert_eq!(tiled_direct_source(&mem, key, semantic)?, None);
        mem.put_u64(mem.g(0x0e54_01e0), 0)?;
        mem.put_u64(0x28, 0x52000)?;
        assert_eq!(tiled_direct_source(&mem, key, semantic)?, None);
        Ok(())
    }

    #[test]
    fn selected_b248_follows_override_without_replacing_inherited_records() -> Result<()> {
        let mut mem = FakeMemory::default();
        let key = draws::SlotKey { slot: 248, stage: 0, dword: 224, table: draws::Table::B };
        mem.write(mem.g(0x0C03_6AEC), &((248u16 << 2) | 3).to_le_bytes())?;
        mem.put_u64(mem.g(0x0C03_6AF8), 0x40000)?;
        mem.put_u64(mem.g(0x0C03_6B48), 0x41000)?;
        mem.put_u64(0x40028, 0x50000)?;
        mem.put_u64(0x41028, 0x51000)?;
        let lookup = |texture, ty| {
            assert_eq!(ty, vk::ImageViewType::TYPE_2D);
            Ok(texture)
        };
        assert_eq!(with_bound_texture(&mem, key, &PLANE, 0x50000, lookup)?, None);
        assert_eq!(with_bound_texture(&mem, key, &PLANE, 0x51000, lookup)?, Some(0x41000));
        mem.put_u64(mem.g(0x0C03_6B48), 0)?;
        assert_eq!(with_bound_texture(&mem, key, &PLANE, 0x51000, lookup)?, None);
        assert_eq!(with_bound_texture(&mem, key, &PLANE, 0x50000, lookup)?, Some(0x40000));
        Ok(())
    }

    #[test]
    fn bound_texture_requires_current_record_before_native_lookup() -> Result<()> {
        for (slot, semantic, root, kind, expected) in [
            (168u16, FRAME_ID, FRAME_TEXTURE, ARRAY, vk::ImageViewType::TYPE_2D_ARRAY),
            (249, 0x0C03_6B02, 0x0C03_6B50, PLANE, vk::ImageViewType::TYPE_2D),
            (26, WATER_SAVED_ID, WATER_FRAME_OWNER, PLANE, vk::ImageViewType::TYPE_2D),
        ] {
            let mut mem = FakeMemory::default();
            let key = draws::SlotKey { slot, stage: 0, ..KEY };
            mem.write(mem.g(semantic), &(slot << 2).to_le_bytes())?;
            if root == WATER_FRAME_OWNER {
                mem.put_u64(mem.g(root), 0x30000)?;
                mem.put_u64(0x300E8, 0x40000)?;
            } else {
                mem.put_u64(mem.g(root), 0x40000)?;
            }
            mem.put_u64(0x40028, 0x50000)?;
            let reject = |_, _| -> Result<()> { panic!("unexpected native lookup") };
            for record in [0, 0x40000, 0x50008] {
                assert!(with_bound_texture(&mem, key, &kind, record, reject)?.is_none());
            }
            assert_eq!(
                with_bound_texture(&mem, key, &kind, 0x50000, |texture, ty| Ok((texture, ty)))?,
                Some((0x40000, expected))
            );
            mem.put_u64(0x40028, 0x60000)?;
            assert!(with_bound_texture(&mem, key, &kind, 0x50000, reject)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn follows_exact_live_texture_chains() -> Result<()> {
        let mut mem = FakeMemory::default();
        let id = (KEY.slot << 2) | 3;
        mem.write(mem.g(0x0C03_6ACC), &id.to_le_bytes())?;
        mem.write(mem.g(0x0C03_6AB2), &id.to_le_bytes())?;
        mem.write(mem.g(0x0C03_6AC4), &id.to_le_bytes())?;
        mem.put_u64(mem.g(0x0C03_6BD0), 0x20000)?;
        mem.put_u64(0x20028, 0xA0000)?;
        mem.put_u64(mem.g(0x0D51_BC18), 0x30000)?;
        mem.put_u64(0x30008, 0x40000)?;
        mem.put_u64(0x40028, 0xB0000)?;
        mem.put_u64(mem.g(0x0BE4_5AE0), 0x50000)?;
        mem.put_u64(0x50008, 0x60000)?;
        mem.put_u64(0x60028, 0xC0000)?;
        // Misreading the direct texture as a wrapper or skipping the RDP wrapper
        // would pick neighboring valid records.
        mem.put_u64(0x20008, 0x40000)?;
        mem.put_u64(0x30028, 0xA0000)?;
        mem.put_u64(0x50028, 0xB0000)?;
        let before = mem.bytes.clone();
        assert_eq!(
            source(&mem, KEY, &ARRAY)?,
            Some(Source {
                semantic: FRAME_ID,
                id,
                texture: 0x20000,
                record: 0xA0000,
                expected: vk::ImageViewType::TYPE_2D_ARRAY
            })
        );
        assert_eq!(
            source(&mem, KEY, &LINE)?,
            Some(Source {
                semantic: PARTICLE_ID,
                id,
                texture: 0x40000,
                record: 0xB0000,
                expected: vk::ImageViewType::TYPE_1D
            })
        );
        assert_eq!(
            source(&mem, KEY, &PLANE)?,
            Some(Source {
                semantic: RDP_ID,
                id,
                texture: 0x60000,
                record: 0xC0000,
                expected: vk::ImageViewType::TYPE_2D
            })
        );
        assert_eq!(mem.bytes, before);
        Ok(())
    }

    #[test]
    fn water_frame_planes_follow_live_semantics_and_exact_texture_links() -> Result<()> {
        for (semantic, root, offset, slot) in [
            (0x0C03_6AE4, 0x0CDE_6AE8, 8usize, 21u16),
            (0x0C03_6AEE, 0x0CD4_DFC0, 0xE8, 26),
        ] {
            let mut mem = FakeMemory::default();
            let key = draws::SlotKey { slot, ..KEY };
            mem.put_u64(mem.g(root), 0x30000)?;
            // A direct read, wrong owner field or extra wrapper hop has a valid decoy.
            mem.put_u64(0x30028, 0xA0000)?;
            mem.put_u64(0x30008, 0x50000)?;
            mem.put_u64(0x300E8, 0x50000)?;
            mem.put_u64(0x30000 + offset, 0x40000)?;
            mem.put_u64(0x40008, 0x50000)?;
            mem.put_u64(0x40028, 0xB0000)?;
            mem.put_u64(0x50028, 0xC0000)?;
            assert!(source(&mem, draws::SlotKey { slot: 0, ..key }, &PLANE)?.is_none());
            for live in [slot, 79] {
                for flags in 0u16..4 {
                    let id = (live << 2) | flags;
                    mem.write(mem.g(semantic), &id.to_le_bytes())?;
                    let selected = draws::SlotKey { slot: live, ..key };
                    assert_eq!(source(&mem, selected, &PLANE)?, Some(Source {
                        semantic, id, texture: 0x40000, record: 0xB0000,
                        expected: vk::ImageViewType::TYPE_2D,
                    }));
                    assert!(source(&mem, selected, &ARRAY)?.is_none());
                    assert!(source(&mem, selected, &LINE)?.is_none());
                    assert_eq!(source(&mem, key, &PLANE)?.is_some(), live == slot);
                }
            }
            mem.write(mem.g(semantic), &(slot << 2).to_le_bytes())?;
            mem.put_u64(0x40028, 0)?;
            assert!(source(&mem, key, &PLANE)?.is_none());
            mem.put_u64(0x28, 0xA0000)?;
            mem.put_u64(0x30000 + offset, 0)?;
            assert!(source(&mem, key, &PLANE)?.is_none());
            mem.put_u64(offset, 0x50000)?;
            mem.put_u64(mem.g(root), 0)?;
            assert!(source(&mem, key, &PLANE)?.is_none());
            mem.put_u64(mem.g(root), u64::MAX)?;
            assert!(source(&mem, key, &PLANE).is_err());
        }
        Ok(())
    }

    #[test]
    fn grass_planes_follow_live_ids_and_direct_texture_records() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (semantic, root, slot, texture) in [
            (0x0C03_6B00, 0x0C03_6B60, 51u16, 0x30000usize),
            (0x0D06_865C, 0x0C16_1A20, 228, 0x40000),
        ] {
            let key = draws::SlotKey { slot, ..KEY };
            let record = texture + 0x60000;
            mem.put_u64(mem.g(root), texture as u64)?;
            mem.put_u64(texture + 0x28, record as u64)?;
            // An incorrect wrapper hop also leads to a valid record.
            mem.put_u64(texture + 8, 0x70000)?;
            mem.put_u64(0x70028, 0x80000)?;
            assert!(source(&mem, draws::SlotKey { slot: 0, ..key }, &PLANE)?.is_none());
            for dirty in 0u16..4 {
                let id = (slot << 2) | dirty;
                mem.write(mem.g(semantic), &id.to_le_bytes())?;
                assert_eq!(source(&mem, key, &PLANE)?, Some(Source {
                    semantic, id, texture, record, expected: vk::ImageViewType::TYPE_2D,
                }));
            }
            assert!(source(&mem, draws::SlotKey { slot: slot + 1, ..key }, &PLANE)?.is_none());
            assert!(source(&mem, draws::SlotKey { table: draws::Table::A, ..key }, &PLANE)?.is_none());
            for kind in [
                ARRAY, LINE,
                DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: true, comp: Comp::Float },
                DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Uint },
            ] {
                assert!(source(&mem, key, &kind)?.is_none());
            }
            mem.put_u64(texture + 0x28, 0)?;
            assert!(source(&mem, key, &PLANE)?.is_none());
            mem.put_u64(mem.g(root), 0)?;
            mem.put_u64(0x28, 0x80000)?;
            assert!(source(&mem, key, &PLANE)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn ignores_other_semantics_tables_and_shapes() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(FRAME_TEXTURE), u64::MAX)?;
        mem.put_u64(mem.g(PARTICLE_ROOT), u64::MAX)?;
        mem.put_u64(mem.g(RDP_ROOT), u64::MAX)?;
        for kind in [ARRAY, LINE, PLANE] {
            assert!(source(&mem, draws::SlotKey { slot: 0, ..KEY }, &kind)?.is_none());
        }
        for word in [FRAME_ID, PARTICLE_ID, RDP_ID] {
            mem.write(mem.g(word), &(KEY.slot << 2).to_le_bytes())?;
        }
        for kind in [ARRAY, LINE, PLANE] {
            assert!(
                source(
                    &mem,
                    draws::SlotKey {
                        slot: KEY.slot + 1,
                        ..KEY
                    },
                    &kind
                )?
                .is_none()
            );
            assert!(
                source(
                    &mem,
                    draws::SlotKey {
                        table: draws::Table::A,
                        ..KEY
                    },
                    &kind
                )?
                .is_none()
            );
            assert!(source(&mem, KEY, &kind).is_err());
        }
        for (dim, arrayed, ms, comp) in [
            (ImageDim::D2, false, true, Comp::Float),
            (ImageDim::D2, false, false, Comp::Uint),
            (ImageDim::D1, true, false, Comp::Float),
            (ImageDim::D2, true, true, Comp::Float),
            (ImageDim::D1, false, false, Comp::Uint),
        ] {
            assert!(
                source(
                    &mem,
                    KEY,
                    &DescKind::SampledImage {
                        dim,
                        arrayed,
                        ms,
                        comp
                    }
                )?
                .is_none()
            );
        }
        Ok(())
    }

    #[test]
    fn missing_links_never_reach_the_binding_registry() -> Result<()> {
        let mut mem = FakeMemory::default();
        for word in [FRAME_ID, PARTICLE_ID, RDP_ID] {
            mem.write(mem.g(word), &(KEY.slot << 2).to_le_bytes())?;
        }
        mem.put_u64(8, 0x80000)?;
        mem.put_u64(0x80028, 0x90000)?;
        mem.put_u64(0x28, 0xA0000)?;
        for kind in [ARRAY, LINE, PLANE] {
            assert!(resolve(&mem, 0, KEY, &kind, &mut None)?.is_none());
        }
        mem.put_u64(mem.g(FRAME_TEXTURE), 0x20000)?;
        mem.put_u64(mem.g(PARTICLE_ROOT), 0x30000)?;
        mem.put_u64(mem.g(RDP_ROOT), 0x50000)?;
        assert!(resolve(&mem, 0, KEY, &ARRAY, &mut None)?.is_none());
        assert!(resolve(&mem, 0, KEY, &LINE, &mut None)?.is_none());
        assert!(resolve(&mem, 0, KEY, &PLANE, &mut None)?.is_none());
        mem.put_u64(0x30008, 0x40000)?;
        mem.put_u64(0x50008, 0x60000)?;
        assert!(resolve(&mem, 0, KEY, &LINE, &mut None)?.is_none());
        assert!(resolve(&mem, 0, KEY, &PLANE, &mut None)?.is_none());
        Ok(())
    }
}
