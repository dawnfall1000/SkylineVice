//! Job 65, mounted 0-5136. The three fixed USER[2] image fields are
//! selected by engine publication, independently of the material image bank.
use super::{
    Class, DescriptorResource, DescriptorWrite, PassUserData, PlannedBinding, SlotKey, Source,
    Table,
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_reader_chokes::{ImageRole, ImageUse, NativeBinding, resolve_binding_with_view_type};
use crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER;
use crate::startup_txd_views::STARTUP_TXD_VIEWS;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::startup_prim_texfamily::{PLACEHOLDER_OWNER, STREAMED_OWNER};
use sv_shader::{BindingDetail, DescKind, ImageDim};

fn field(user: &PassUserData, b: &PlannedBinding) -> Result<u16> {
    let (offset, slot) = match b.binding {
        10 => (346, 248),
        11 => (206, 250),
        12 => (338, 249),
        other => bail!("unexpected fixed image binding {other}"),
    };
    ensure!(
        user.block_owner(2) == Some(0)
            && matches!(b.source, Source::Block{dword:2,field,class:Class::Image32} if field==offset)
            && b.slot
                == Some(SlotKey {
                    stage: 0,
                    table: Table::B,
                    slot,
                    dword: offset
                })
            && b.stages == vk::ShaderStageFlags::MESH_EXT
            && b.ty == vk::DescriptorType::SAMPLED_IMAGE
            && b.detail == BindingDetail::Single
            && matches!(
                b.kind,
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    ..
                }
            ),
        "binding {} does not match USER[2] field {offset} B{slot}",
        b.binding
    );
    Ok(slot)
}

fn fixed_semantic(mem: &dyn TitleMemory, slot: u16) -> Result<Option<(u32, u16)>> {
    let semantic = match slot {
        248 => 0x0C03_6AEC,
        250 => 0x0B3F_4F84,
        249 => 0x0C03_6B02,
        _ => return Ok(None),
    };
    let id = mem.u16_at(mem.global(semantic))?;
    Ok(Some((semantic, id)))
}

// Other passes can share these globals only while the published semantic
// selects this slot. A matched publication must still be valid.
pub(in crate::native_geometry) fn shared_fixed_texture(
    mem: &dyn TitleMemory,
    slot: u16,
) -> Result<Option<usize>> {
    let Some((_, id)) = fixed_semantic(mem, slot)? else {
        return Ok(None);
    };
    if id >> 2 != slot {
        return Ok(None);
    }
    published_texture(mem, slot).map(Some)
}

fn texture(mem: &dyn TitleMemory, slot: u16) -> Result<usize> {
    let (semantic, id) = fixed_semantic(mem, slot)?
        .with_context(|| format!("unexpected fixed texture B{slot}"))?;
    ensure!(
        id >> 2 == slot,
        "B{slot} semantic {id:#x} at ELF {semantic:#x}"
    );
    published_texture(mem, slot)
}

fn published_texture(mem: &dyn TitleMemory, slot: u16) -> Result<usize> {
    match slot {
        248 => {
            // 0094052E requires the base even when 0094054F selects the override.
            let base = mem.global_ptr(0x0C03_6AF8)?;
            ensure!(base != 0, "B248 base texture absent");
            let preferred = mem.global_ptr(0x0C03_6B48)?;
            Ok(if preferred != 0 { preferred } else { base })
        }
        250 => {
            // 00936CE5 indexes the weather wrapper array.
            let index = mem.u32_at(mem.global(0x0BE4_5B6C))? as usize;
            // 081FA69A..081FA6BD swaps the two active slots with 1 - index.
            ensure!(index <= 1, "B250 index {index} outside weather lanes");
            let cell = mem
                .global(0x0BE4_4D00)
                .checked_add(index.checked_mul(8).context("B250 index overflow")?)
                .context("B250 wrapper address overflow")?;
            let wrapper = mem
                .u64_at(cell)
                .with_context(|| format!("B250 index {index} cell {cell:#x}"))?
                as usize;
            ensure!(wrapper != 0, "B250 index {index} wrapper absent");
            let texture = mem
                .u64_at(wrapper.checked_add(8).context("B250 wrapper overflow")?)
                .with_context(|| format!("B250 index {index} wrapper {wrapper:#x}"))?
                as usize;
            ensure!(
                texture != 0,
                "B250 index {index} wrapper {wrapper:#x} texture absent"
            );
            Ok(texture)
        }
        _ => {
            // 009406B1 consumes the already selected texture.
            let texture = mem.global_ptr(0x0C03_6B50)?;
            ensure!(texture != 0, "B249 selected texture absent");
            Ok(texture)
        }
    }
}

fn check(binding: &NativeBinding, ty: Option<vk::ImageViewType>) -> Result<()> {
    check_as(binding, ty, vk::ImageViewType::TYPE_2D)
}

fn check_as(binding: &NativeBinding, ty: Option<vk::ImageViewType>, expected: vk::ImageViewType) -> Result<()> {
    let NativeBinding::Image {
        owner,
        image,
        view,
        format,
        extent,
        usage,
        range,
        dimensions,
        ..
    } = binding
    else {
        bail!("expected a sampled image, got {binding:?}");
    };
    ensure!(
        *owner != PLACEHOLDER_OWNER
            && *image != vk::Image::null()
            && *view != vk::ImageView::null()
            && *format != vk::Format::UNDEFINED
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width != 0
            && extent.height != 0
            && extent.depth != 0
            && (extent.depth == 1 || expected == vk::ImageViewType::TYPE_3D)
            && match expected {
                vk::ImageViewType::TYPE_3D => ty == Some(expected)
                    && dimensions.1 == 1 && range.base_array_layer == 0,
                vk::ImageViewType::TYPE_2D => ty.is_none_or(|t| t == expected),
                vk::ImageViewType::TYPE_1D => ty == Some(expected) && extent.height == 1,
                vk::ImageViewType::CUBE => ty == Some(expected)
                    && extent.width == extent.height && range.layer_count == 6,
                vk::ImageViewType::TYPE_2D_ARRAY => ty == Some(expected) && range.layer_count > 1,
                _ => false,
            }
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && (matches!(expected, vk::ImageViewType::TYPE_2D_ARRAY | vk::ImageViewType::CUBE) || range.layer_count == 1)
            && range.base_array_layer.checked_add(range.layer_count).is_some_and(|end| end <= dimensions.1)
            && range.level_count != 0
            && range
                .base_mip_level
                .checked_add(range.level_count)
                .is_some_and(|end| end <= dimensions.0),
        "invalid sampled {expected:?} color view {binding:?} type={ty:?} extent={extent:?} usage={usage:?}"
    );
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(super) enum MaterialView {
    Exact(vk::ImageViewType),
    Gradient,
}

fn check_material(binding: &NativeBinding, ty: Option<vk::ImageViewType>, expected: MaterialView) -> Result<bool> {
    match expected {
        MaterialView::Exact(dim) => check_as(binding, ty, dim)?,
        MaterialView::Gradient if ty == Some(vk::ImageViewType::CUBE) => {
            check_as(binding, ty, vk::ImageViewType::CUBE)?;
            ensure!(matches!(binding,
                NativeBinding::Image { owner: STREAMED_OWNER, role: ImageRole::Sampled, range, .. }
                    if range.base_array_layer == 0),
                "gradient cube requires a streamed sampled view starting at layer zero, got {binding:?}");
            return Ok(true);
        }
        MaterialView::Gradient => check(binding, ty)?,
    }
    Ok(false)
}

pub(super) fn sample_material(image: usize, record: usize, expected: MaterialView) -> Result<(NativeBinding, bool)> {
    ensure!(record != 0, "sampled record absent");
    // A streamed record lives outside the ordinary token table. Take its
    // resident view type and lease from the same publication.
    let cube_input = matches!(expected, MaterialView::Exact(vk::ImageViewType::CUBE));
    let (binding, ty) = sv_prim::startup_reader_chokes::resolve_sampled_shape(image, record, cube_input)
        .with_context(|| format!("resolve sampled record {record:#x}"))?
        .with_context(|| format!("sampled record {record:#x} has no native owner"))?;
    let cube = check_material(&binding, ty, expected).with_context(|| match expected {
        MaterialView::Exact(vk::ImageViewType::TYPE_2D) => format!("sampled record {record:#x}"),
        MaterialView::Exact(dim) => format!("sampled record {record:#x} expected {dim:?}, found {ty:?}"),
        MaterialView::Gradient => format!("gradient record {record:#x} found {ty:?}"),
    })?;
    Ok((binding, cube))
}

// Fixed inputs carry both sides of the dictionary identity. Acquire
// the exact published view, without creating an alternate view or guessing
// an owner from the distance between the texture and its record.
pub(in crate::native_geometry) fn fixed_sampled_as(
    mem: &dyn TitleMemory, image: usize, backing: usize, record: usize, expected: vk::ImageViewType,
) -> Result<NativeBinding> {
    ensure!(backing != 0 && record != 0, "missing fixed texture or record");
    if let Some((binding, ty)) = resolve_binding_with_view_type(image, record)? {
        check_as(&binding, ty, expected)?;
        return Ok(binding);
    }
    mounted_as(mem, backing, record, expected)
}

#[cfg(test)]
fn mounted(mem: &dyn TitleMemory, backing: usize, record: usize) -> Result<NativeBinding> {
    mounted_as(mem, backing, record, vk::ImageViewType::TYPE_2D)
}

fn mounted_as(mem: &dyn TitleMemory, backing: usize, record: usize, expected: vk::ImageViewType) -> Result<NativeBinding> {
    ensure!(record != 0, "missing mounted texture record");
    let token = mem.u64_at(
        record
            .checked_add(0x18)
            .context("mounted token address overflow")?,
    )? as usize;
    dictionary_image(Some(backing), record, token, expected)
}

// Direct material handles carry the auxiliary only. The registry recovers
// its exact backing and dictionary generation under the same lock.
pub(crate) fn dictionary_image(
    backing: Option<usize>,
    record: usize,
    token: usize,
    expected: vk::ImageViewType,
) -> Result<NativeBinding> {
    let (identity, lease) = match backing {
        Some(texture) => STARTUP_TXD_VIEWS.acquire_published(texture, record, token),
        None => STARTUP_TXD_VIEWS.acquire_auxiliary(record, token),
    }.with_context(|| format!(
        "unknown sampled owner backing={:#x} record={record:#x} token={token:#x}", backing.unwrap_or_default()
    ))?;
    let backing = identity.texture.get();
    let desc = lease.description();
    let binding = NativeBinding::Image {
        owner: MOUNTED_TXD_SAMPLE_OWNER,
        role: ImageRole::Sampled,
        image: lease.resource().image(),
        view: lease.view(),
        format: desc.format,
        extent: desc.extent,
        usage: vk::ImageUsageFlags::SAMPLED,
        range: desc.range,
        dimensions: (desc.mip_levels, desc.array_layers),
        clear: None,
        lease: Arc::new(lease),
    };
    check_as(&binding, Some(desc.view_type), expected).with_context(|| {
        format!("mounted backing={backing:#x} record={record:#x} token={token:#x}")
    })?;
    Ok(binding)
}

pub(super) fn fixed(
    mem: &dyn TitleMemory,
    image: usize,
    user: &PassUserData,
    b: &PlannedBinding,
) -> Result<DescriptorWrite> {
    let slot = field(user, b)?;
    let texture = texture(mem, slot)?;
    let record =
        mem.u64_at(
            texture
                .checked_add(0x28)
                .context("fixed texture alias address overflow")?,
        )
        .with_context(|| format!("B{slot} texture {texture:#x} primary alias"))? as usize;
    let binding = fixed_sampled_as(mem, image, texture, record, vk::ImageViewType::TYPE_2D)
        .with_context(|| format!("B{slot} texture {texture:#x} record {record:#x}"))?;
    Ok(DescriptorWrite {
        set: 0,
        binding: b.binding,
        ty: b.ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Image {
            binding,
            layout_use: ImageUse::Sampled,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn depth_images_override_still_requires_base() {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0C03_6AEC), 248 << 2).unwrap();
        m.put_u64(m.g(0x0C03_6B48), 0x81000).unwrap();
        assert!(texture(&m, 248).is_err());
        m.put_u64(m.g(0x0C03_6AF8), 0x82000).unwrap();
        assert_eq!(texture(&m, 248).unwrap(), 0x81000);
        m.put_u64(m.g(0x0C03_6B48), 0).unwrap();
        assert_eq!(texture(&m, 248).unwrap(), 0x82000);
        m.put_u64(m.g(0x0C03_6B50), 0x83000).unwrap();
        assert!(texture(&m, 249).is_err());
        m.put_u32(m.g(0x0C03_6B02), (249 << 2) | 3).unwrap();
        assert_eq!(texture(&m, 249).unwrap(), 0x83000);
    }

    #[test]
    fn depth_images_weather_uses_indexed_wrapper() {
        let mut m = FakeMemory::default();
        assert_eq!(shared_fixed_texture(&m, 247).unwrap(), None);
        m.put_u32(m.g(0x0B3F_4F84), 0).unwrap();
        assert_eq!(shared_fixed_texture(&m, 250).unwrap(), None);
        m.put_u32(m.g(0x0B3F_4F84), 249 << 2).unwrap();
        assert_eq!(shared_fixed_texture(&m, 250).unwrap(), None);
        assert!(texture(&m, 250).is_err());
        m.put_u32(m.g(0x0B3F_4F84), 250 << 2).unwrap();
        m.put_u32(m.g(0x0BE4_5B6C), 1).unwrap();
        assert!(texture(&m, 250).is_err());
        m.put_u64(m.g(0x0BE4_4D08), 0x91000).unwrap();
        assert!(texture(&m, 250).is_err());
        m.put_u64(0x91008, 0x92000).unwrap();
        assert_eq!(texture(&m, 250).unwrap(), 0x92000);
        assert_eq!(shared_fixed_texture(&m, 250).unwrap(), Some(0x92000));
        m.put_u64(m.g(0x0BE4_4D10), 0x91000).unwrap();
        m.put_u32(m.g(0x0BE4_5B6C), 2).unwrap();
        assert!(texture(&m, 250).is_err());
        assert!(shared_fixed_texture(&m, 250).is_err());
    }

    #[test]
    fn depth_images_requires_exact_linked_fields() {
        let mut user = PassUserData::default();
        user.tables[0] = Some(2);
        for (binding, dword, slot) in [(10, 346, 248), (11, 206, 250), (12, 338, 249)] {
            let mut b = PlannedBinding {
                binding,
                ty: vk::DescriptorType::SAMPLED_IMAGE,
                stages: vk::ShaderStageFlags::MESH_EXT,
                slot: Some(SlotKey {
                    stage: 0,
                    slot,
                    dword,
                    table: Table::B,
                }),
                immutable: None,
                source: Source::Block {
                    dword: 2,
                    field: dword,
                    class: Class::Image32,
                },
                detail: BindingDetail::Single,
                kind: DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: sv_shader::Comp::Float,
                },
            };
            assert_eq!(field(&user, &b).unwrap(), slot);
            assert!(field(&PassUserData::default(), &b).is_err());
            b.slot.as_mut().unwrap().dword += 1;
            assert!(field(&user, &b).is_err());
        }
    }
    #[test]
    fn depth_images_unknown_mounted_tuple_reports_published_token() {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x92078, 0xdeadbeef).unwrap();
        let err = mounted(&mem, 0x92000, 0x92060).unwrap_err().to_string();
        for field in ["backing=0x92000", "record=0x92060", "token=0xdeadbeef"] {
            assert!(err.contains(field), "{err}");
        }
        assert!(mounted(&mem, 0x92000, usize::MAX).is_err());
    }

    fn sampled_fixture() -> NativeBinding {
        use ash::vk::Handle;
        NativeBinding::Image {
            owner: MOUNTED_TXD_SAMPLE_OWNER,
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D {
                width: 8,
                height: 8,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(2)
                .layer_count(1),
            dimensions: (2, 1),
            clear: None,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn depth_images_gradient_accepts_only_regular_d2_or_streamed_cube() -> Result<()> {
        let gradient = |b: &NativeBinding, ty| check_material(b, Some(ty), MaterialView::Gradient);
        let cube = vk::ImageViewType::CUBE;
        let d2 = vk::ImageViewType::TYPE_2D;
        let mut binding = sampled_fixture();
        assert!(!gradient(&binding, d2)?);
        assert!(gradient(&binding, cube).is_err());
        if let NativeBinding::Image { range, dimensions, .. } = &mut binding {
            range.layer_count = 6;
            dimensions.1 = 6;
        }
        assert!(gradient(&binding, cube).is_err()); // dictionary
        if let NativeBinding::Image { owner, .. } = &mut binding {
            *owner = STREAMED_OWNER;
        }
        assert!(gradient(&binding, cube)?);
        assert!(gradient(&binding, vk::ImageViewType::CUBE_ARRAY).is_err());
        assert!(gradient(&binding, vk::ImageViewType::TYPE_2D_ARRAY).is_err());
        assert!(check_material(&binding, Some(cube), MaterialView::Exact(d2)).is_err());
        let mut shifted = binding.clone();
        if let NativeBinding::Image { range, dimensions, .. } = &mut shifted {
            range.base_array_layer = 1;
            dimensions.1 = 7;
        }
        assert!(gradient(&shifted, cube).is_err());
        if let NativeBinding::Image { owner, .. } = &mut binding {
            *owner = PLACEHOLDER_OWNER;
        }
        assert!(gradient(&binding, cube).is_err());
        Ok(())
    }

    #[test]
    fn depth_images_require_published_d2_and_refuse_placeholders() {
        let mut binding = sampled_fixture();
        check(&binding, Some(vk::ImageViewType::TYPE_2D)).unwrap();
        assert!(check(&binding, Some(vk::ImageViewType::TYPE_2D_ARRAY)).is_err());
        let volume = vk::ImageViewType::TYPE_3D;
        let mut ripple = binding.clone();
        if let NativeBinding::Image { extent, dimensions, .. } = &mut ripple {
            dimensions.1 = 1;
            extent.depth = 1;
        }
        check_as(&ripple, Some(volume), volume).unwrap();
        assert!(check_as(&ripple, None, volume).is_err());
        assert!(check_as(&ripple, Some(vk::ImageViewType::TYPE_2D), volume).is_err());
        if let NativeBinding::Image { extent, .. } = &mut ripple { extent.depth = 64; }
        check_as(&ripple, Some(volume), volume).unwrap();
        assert!(check(&ripple, Some(vk::ImageViewType::TYPE_2D)).is_err());
        if let NativeBinding::Image { extent, .. } = &mut ripple { extent.depth = 0; }
        assert!(check_as(&ripple, Some(volume), volume).is_err());
        let array = vk::ImageViewType::TYPE_2D_ARRAY;
        let mut layered = binding.clone();
        if let NativeBinding::Image { range, dimensions, .. } = &mut layered {
            dimensions.1 = 8;
            range.layer_count = 8;
        }
        check_as(&layered, Some(array), array).unwrap();
        assert!(check_as(&layered, None, array).is_err());
        let mut streamed = layered.clone();
        if let NativeBinding::Image { owner, format, dimensions, extent, range, .. } = &mut streamed {
            *owner = sv_prim::startup_prim_texfamily::STREAMED_OWNER;
            *format = vk::Format::BC7_UNORM_BLOCK;
            *dimensions = (10, 32);
            extent.width = 512;
            extent.height = 512;
            range.level_count = 10;
            range.layer_count = 32;
        }
        check_as(&streamed, Some(array), array).unwrap();
        let cube = vk::ImageViewType::CUBE;
        let mut faces = streamed.clone();
        assert!(check_as(&faces, Some(cube), cube).is_err());
        if let NativeBinding::Image { range, .. } = &mut faces { range.layer_count = 6; }
        check_as(&faces, Some(cube), cube).unwrap();
        assert!(check_as(&faces, Some(array), cube).is_err());
        if let NativeBinding::Image { extent, .. } = &mut faces { extent.width /= 2; }
        assert!(check_as(&faces, Some(cube), cube).is_err());
        assert!(check_as(&streamed, None, array).is_err());
        assert!(check_as(&streamed, Some(array), vk::ImageViewType::TYPE_2D).is_err());
        if let NativeBinding::Image { owner, .. } = &mut streamed {
            *owner = PLACEHOLDER_OWNER;
        }
        assert!(check_as(&streamed, Some(array), array).is_err());
        assert!(check_as(&layered, Some(vk::ImageViewType::CUBE), array).is_err());
        assert!(check_as(&binding, Some(array), array).is_err());
        if let NativeBinding::Image { range, .. } = &mut layered {
            range.base_array_layer = 1;
        }
        assert!(check_as(&layered, Some(array), array).is_err());
        let d1 = vk::ImageViewType::TYPE_1D;
        assert!(check_as(&binding, Some(d1), d1).is_err());
        if let NativeBinding::Image { extent, .. } = &mut binding {
            extent.height = 1;
        }
        assert!(check_as(&binding, None, d1).is_err());
        assert!(check_as(&binding, Some(vk::ImageViewType::TYPE_2D), d1).is_err());
        check_as(&binding, Some(d1), d1).unwrap();
        if let NativeBinding::Image { owner, .. } = &mut binding {
            *owner = PLACEHOLDER_OWNER;
        }
        assert!(check(&binding, None).is_err());
    }
}
