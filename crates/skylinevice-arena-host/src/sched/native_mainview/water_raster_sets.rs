//! One set per water draw. The recording retains the layout, immutable samplers
//! and acquired Inputs alongside Sets until GPU retirement.
use super::{water_patch_record, water_raster_resources::Inputs};
use crate::{
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::{Lease, NativeBinding},
    startup_reader_draws as draws,
    startup_sv_pixel_binding::binder::{self, BindPlan, PlannedBinding},
    startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, DescriptorType as Ty};
use std::collections::{BTreeMap, BTreeSet};
use sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER;
use sv_shader::{BindingDetail, ImageDim};

pub(crate) struct Sets {
    device: ash::Device,
    pool: vk::DescriptorPool,
    pub(crate) set: vk::DescriptorSet,
    _count: Option<draws::BufferSlice>,
    _texels: Vec<Lease>,
}

impl Drop for Sets {
    fn drop(&mut self) {
        if self.pool != vk::DescriptorPool::null() {
            unsafe { self.device.destroy_descriptor_pool(self.pool, None) }
        }
    }
}

enum Payload {
    Image(vk::DescriptorImageInfo),
    Buffer(vk::DescriptorBufferInfo),
    Texel(vk::BufferView),
    Bank(usize),
    Count,
}

fn image_info(ty: Ty, view: vk::ImageView) -> Result<vk::DescriptorImageInfo> {
    ensure!(view != vk::ImageView::null(), "missing image view");
    let layout = match ty {
        Ty::SAMPLED_IMAGE => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        Ty::STORAGE_IMAGE => vk::ImageLayout::GENERAL,
        _ => bail!("image for {ty:?}"),
    };
    Ok(vk::DescriptorImageInfo::default()
        .image_view(view)
        .image_layout(layout))
}

fn buffer_info(buffer: vk::Buffer, offset: u64, range: u64) -> Result<vk::DescriptorBufferInfo> {
    ensure!(
        buffer != vk::Buffer::null() && range > 0 && offset.checked_add(range).is_some(),
        "invalid buffer {buffer:?}+{offset:#x} range {range:#x}"
    );
    Ok(vk::DescriptorBufferInfo::default()
        .buffer(buffer)
        .offset(offset)
        .range(range))
}

// MV-14 PS6175 binding 23 (USER2+40h). The provider folds the shader bias
// into the view. Reject a partial final element before it can be truncated.
fn sampled_texel_format(native: &NativeBinding) -> Result<vk::Format> {
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        element_stride,
        format,
        ..
    } = native
    else {
        bail!("expected a sampled texel buffer")
    };
    let format = format.context("untyped sampled texel buffer")?;
    let bytes = startup_texel_views::texel_bytes(format)
        .with_context(|| format!("unknown texel size for {format:?}"))?;
    let bias = u64::from(*shader_offset);
    let stride = u64::from(bytes);
    ensure!(
        *buffer != vk::Buffer::null()
            && element_stride.is_none_or(|s| s == bytes)
            && *range > bias
            && offset.checked_add(*range).is_some()
            && (*offset + bias).is_multiple_of(stride)
            && (*range - bias).is_multiple_of(stride),
        "invalid sampled {format:?} window {offset}+{bias} range {range} stride {element_stride:?}"
    );
    Ok(format)
}

// 009285B5, 009285FF, 0092AB21 and 00930D84 explicitly publish zero
// when the scene backing is absent. 00928B6A..8C30 can leave the two Uint
// planes null, encoded as zero by 08526945..08526977. The tiled producer
// checks the selection and nullDescriptor support before requesting either.
fn empty_scene_image(
    b: &PlannedBinding,
    inputs: &Inputs,
    tiled: bool,
) -> Result<vk::DescriptorImageInfo> {
    let slot = b.slot.context("missing empty scene slot")?;
    ensure!(
        tiled
            && b.stages == vk::ShaderStageFlags::FRAGMENT
            && b.ty == Ty::SAMPLED_IMAGE
            && b.immutable.is_none()
            && b.detail == BindingDetail::Single
            && matches!(
                b.kind,
                sv_shader::DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp,
                } if matches!(
                    (u32::from(slot.dword) * 8, comp),
                    (0xda0 | 0x1020 | 0x9a0 | 0xe00, sv_shader::Comp::Float)
                        | (0x9e0 | 0xd60, sv_shader::Comp::Uint)
                )
            )
            && slot.stage == 0
            && slot.table == draws::Table::B,
        "invalid empty scene binding {b:?}"
    );
    ensure!(
        !inputs.native.contains_key(&b.binding)
            && !inputs.placed.contains_key(&b.binding)
            && !inputs
                .pairs
                .as_ref()
                .is_some_and(|(id, _)| *id == b.binding),
        "conflicting resource at empty scene binding {}",
        b.binding
    );
    Ok(vk::DescriptorImageInfo::default().image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL))
}

fn scalar(b: &PlannedBinding, inputs: &Inputs, texels: &mut Vec<Lease>) -> Result<Payload> {
    let key = b.binding;
    if let Some(native) = inputs.native.get(&key) {
        binder::check_native(b, native)?;
        return match native {
            NativeBinding::Buffer { .. } if b.ty == Ty::UNIFORM_TEXEL_BUFFER => {
                let format = sampled_texel_format(native)?;
                let typed = startup_texel_views::provide(native, b.ty)?;
                ensure!(
                    typed.format == format && typed.view != vk::BufferView::null(),
                    "invalid sampled texel view for {format:?}"
                );
                texels.push(typed.lease);
                Ok(Payload::Texel(typed.view))
            }
            NativeBinding::Buffer {
                buffer,
                offset,
                range,
                shader_offset,
                ..
            } => {
                ensure!(
                    b.ty == Ty::STORAGE_BUFFER && *shader_offset == 0,
                    "unsupported buffer or offset"
                );
                Ok(Payload::Buffer(buffer_info(*buffer, *offset, *range)?))
            }
            NativeBinding::Image {
                owner,
                image,
                view,
                range,
                ..
            } => {
                ensure!(
                    *owner != PLACEHOLDER_OWNER
                        && *image != vk::Image::null()
                        && range.layer_count > 0
                        && range.level_count > 0,
                    "invalid native image {owner}"
                );
                Ok(Payload::Image(image_info(b.ty, *view)?))
            }
        };
    }
    if let Some(v) = inputs.placed.get(&key) {
        ensure!(
            v.image != vk::Image::null() && v.range.layer_count > 0 && v.range.level_count > 0,
            "invalid placed image"
        );
        if b.ty == Ty::STORAGE_IMAGE {
            ensure!(
                b.detail == BindingDetail::AtomicImageR32Uint
                    && v.format == vk::Format::R32_UINT
                    && v.range.level_count == 1,
                "invalid water atomic image"
            );
        }
        return Ok(Payload::Image(image_info(b.ty, v.view)?));
    }
    let (_, endpoint) = inputs
        .pairs
        .as_ref()
        .filter(|(id, _)| *id == key)
        .context("missing acquired input")?;
    let Resource::Texel {
        view,
        format: vk::Format::R32G32_UINT,
        comp: sv_shader::Comp::Uint,
        components: 2,
        storage: false,
    } = &endpoint.resource
    else {
        bail!("invalid pair texels")
    };
    ensure!(
        b.ty == Ty::UNIFORM_TEXEL_BUFFER && *view != vk::BufferView::null(),
        "invalid pair view"
    );
    Ok(Payload::Texel(*view))
}

fn bank_images(inputs: &Inputs) -> Result<Vec<vk::DescriptorImageInfo>> {
    let bank = inputs.bank.as_ref().context("missing water texture bank")?;
    ensure!(
        bank.bank.indices.len() == bank.samples.len(),
        "water bank index/sample mismatch"
    );
    // The device enables nullDescriptor. The shader preserves ID zero and
    // indexes nonzero IDs in the exact order assigned by water_raster_bank.
    let mut images = vec![
        vk::DescriptorImageInfo::default().image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
    ];
    for sample in &bank.samples {
        ensure!(
            matches!(sample, NativeBinding::Image {owner, image, ..}
            if *owner != PLACEHOLDER_OWNER && *image != vk::Image::null()),
            "invalid water bank entry"
        );
        let (_, _, view) = water_patch_record::sampled(sample, None)?;
        images.push(image_info(Ty::SAMPLED_IMAGE, view)?);
    }
    Ok(images)
}

pub(crate) fn write(
    device: &ash::Device,
    image: usize,
    layout: vk::DescriptorSetLayout,
    plan: &BindPlan,
    inputs: &Inputs,
) -> Result<Sets> {
    write_inner(device, image, layout, plan, inputs, None, &BTreeSet::new())
}

#[derive(Clone, Copy)]
struct TiledBank<'a> {
    arrays: &'a [Vec<vk::DescriptorImageInfo>; 2],
    logical_count: u32,
}

impl TiledBank<'_> {
    fn shader_count(self) -> Result<u32> {
        let capacity = self.arrays[0].len();
        ensure!(
            self.arrays[1].len() == capacity && (1..=capacity).contains(&(self.logical_count as usize)),
            "MV-14 shader count {} incompatible with array capacities {capacity} and {}",
            self.logical_count,
            self.arrays[1].len()
        );
        Ok(self.logical_count)
    }
}

// Both PS6175 arrays use the same one-based ordinals, including the
// absent slot at index zero. One retained count buffer serves both reads.
pub(super) fn write_tiled(
    device: &ash::Device,
    image: usize,
    layout: vk::DescriptorSetLayout,
    plan: &BindPlan,
    inputs: &Inputs,
    arrays: &[Vec<vk::DescriptorImageInfo>; 2],
    logical_count: u32,
    empty_scene: &BTreeSet<u32>,
) -> Result<Sets> {
    ensure!(inputs.bank.is_none(), "MV-14 cannot also bind a water bank");
    write_inner(
        device,
        image,
        layout,
        plan,
        inputs,
        Some(TiledBank { arrays, logical_count }),
        empty_scene,
    )
}

fn write_inner(
    device: &ash::Device,
    image: usize,
    layout: vk::DescriptorSetLayout,
    plan: &BindPlan,
    inputs: &Inputs,
    tiled: Option<TiledBank<'_>>,
    empty_scene: &BTreeSet<u32>,
) -> Result<Sets> {
    ensure!(
        (layout == vk::DescriptorSetLayout::null()) == plan.bindings.is_empty(),
        "raster set layout and plan disagree"
    );
    ensure!(
        inputs.errors.is_empty(),
        "water inputs: {:?}",
        inputs.errors
    );
    ensure!(
        plan.owner_claims.is_empty()
            && if tiled.is_some() {
                let v = vk::ShaderStageFlags::VERTEX;
                plan.value_dwords.len() == 2
                    && [6, 7].iter().all(|i| plan.value_dwords.contains(&(v, *i)))
            } else {
                plan.value_dwords.is_empty()
                    || plan.value_dwords == [(vk::ShaderStageFlags::VERTEX, 6)]
            },
        "unresolved water plan {:?} {:?}",
        plan.owner_claims,
        plan.value_dwords
    );
    let water = if inputs.bank.is_some() {
        bank_images(inputs)?
    } else {
        Vec::new()
    };
    let images: [&[vk::DescriptorImageInfo]; 2] = match tiled {
        Some(bank) => [&bank.arrays[0], &bank.arrays[1]],
        None => [&water, &[]],
    };
    let capacity = u32::try_from(images[0].len())?;
    // Ordinary water banks are exact. MV-14 layout padding is invisible to shaders.
    let shader_count = tiled.map(TiledBank::shader_count).transpose()?.unwrap_or(capacity);
    let mut dimensions = [0usize; 2];
    let mut totals = BTreeMap::<i32, u32>::new();
    let mut seen = BTreeSet::new();
    let mut payloads = Vec::new();
    let mut texels = Vec::new();
    let mut empty_count = 0;
    let (mut arrays, mut counts, mut scalars) = (0, 0, 0usize);
    for b in &plan.bindings {
        ensure!(
            seen.insert(b.binding),
            "duplicate water binding {}",
            b.binding
        );
        let n = plan.descriptor_count(b);
        let total = totals.entry(b.ty.as_raw()).or_default();
        *total = total.checked_add(n).context("water pool overflow")?;
        if b.immutable.is_some() {
            ensure!(
                b.ty == Ty::SAMPLER && n == 1,
                "invalid immutable sampler {}",
                b.binding
            );
            continue;
        }
        let payload = match b.detail {
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim,
            } => {
                let index = match dim {
                    ImageDim::D2 => 0,
                    ImageDim::Cube if tiled.is_some() => 1,
                    _ => bail!("unexpected raster array {dim:?}"),
                };
                dimensions[index] += 1;
                ensure!(
                    b.ty == Ty::SAMPLED_IMAGE && n == capacity,
                    "water bank {} layout {n}, acquired {capacity}",
                    b.binding
                );
                arrays += 1;
                Payload::Bank(index)
            }
            BindingDetail::RuntimeSampledImageCount { .. } => {
                ensure!(
                    b.ty == Ty::STORAGE_BUFFER && n == 1,
                    "invalid count binding {}",
                    b.binding
                );
                counts += 1;
                Payload::Count
            }
            _ => {
                ensure!(n == 1 && b.slot.is_some(), "unserved binding {}", b.binding);
                scalars += 1;
                if empty_scene.contains(&b.binding) {
                    empty_count += 1;
                    Payload::Image(empty_scene_image(b, inputs, tiled.is_some())?)
                } else {
                    scalar(b, inputs, &mut texels)
                        .with_context(|| format!("water binding {} {:?}", b.binding, b.slot))?
                }
            }
        };
        payloads.push((b, payload));
    }
    ensure!(
        (arrays != 0) == (inputs.bank.is_some() || tiled.is_some())
            && (tiled.is_none() || dimensions == [1, 1])
            && arrays == plan.water_array_count()
            && counts == arrays,
        "water bank has {arrays} arrays and {counts} counts"
    );
    ensure!(
        empty_count == empty_scene.len(),
        "MV-14 consumed {empty_count} empty scene bindings from {empty_scene:?}"
    );
    ensure!(
        scalars
            == inputs.native.len()
                + inputs.placed.len()
                + usize::from(inputs.pairs.is_some())
                + empty_count,
        "unused or conflicting water resources"
    );

    // A descriptor-free pass (ripple border) has no set layout in the binder.
    if plan.bindings.is_empty() {
        return Ok(Sets {
            device: device.clone(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            _count: None,
            _texels: texels,
        });
    }
    let count = if counts > 0 {
        let slice = draws::upload(
            image,
            &shader_count.to_le_bytes(),
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        ensure!(
            slice.range == 4,
            "water count upload length {}",
            slice.range
        );
        Some(slice)
    } else {
        None
    };
    let count_info = count
        .as_ref()
        .map(|s| buffer_info(s.buffer, s.offset, s.range))
        .transpose()?;
    let sizes: Vec<_> = totals
        .into_iter()
        .map(|(ty, n)| {
            vk::DescriptorPoolSize::default()
                .ty(Ty::from_raw(ty))
                .descriptor_count(n)
        })
        .collect();
    let pool_info = vk::DescriptorPoolCreateInfo::default()
        .max_sets(1)
        .pool_sizes(&sizes);
    let pool = unsafe { device.create_descriptor_pool(&pool_info, None) }
        .context("water descriptor pool")?;
    let mut sets = Sets {
        device: device.clone(),
        pool,
        set: vk::DescriptorSet::null(),
        _count: count,
        _texels: texels,
    };
    let alloc = vk::DescriptorSetAllocateInfo::default()
        .descriptor_pool(pool)
        .set_layouts(std::slice::from_ref(&layout));
    sets.set = unsafe { device.allocate_descriptor_sets(&alloc) }
        .context("water descriptor allocation")?[0];
    let writes: Vec<_> = payloads
        .iter()
        .map(|(b, payload)| {
            let w = vk::WriteDescriptorSet::default()
                .dst_set(sets.set)
                .dst_binding(b.binding)
                .descriptor_type(b.ty);
            match payload {
                Payload::Image(info) => w.image_info(std::slice::from_ref(info)),
                Payload::Buffer(info) => w.buffer_info(std::slice::from_ref(info)),
                Payload::Texel(view) => w.texel_buffer_view(std::slice::from_ref(view)),
                Payload::Bank(index) => w.image_info(images[*index]),
                Payload::Count => w.buffer_info(count_info.as_slice()),
            }
        })
        .collect();
    unsafe { device.update_descriptor_sets(&writes, &[]) };
    Ok(sets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn tiled_shader_count_excludes_padding_and_requires_matching_capacities() -> Result<()> {
        let empty = vk::DescriptorImageInfo::default();
        let arrays = [vec![empty; 128], vec![empty; 128]];
        for logical_count in [1, 86, 87, 88, 128] {
            let bank = TiledBank { arrays: &arrays, logical_count };
            assert_eq!(bank.shader_count()?, logical_count);
        }
        for logical_count in [0, 129] {
            let bank = TiledBank { arrays: &arrays, logical_count };
            assert!(bank.shader_count().is_err());
        }
        let unequal = [vec![empty; 128], vec![empty; 127]];
        assert!(TiledBank { arrays: &unequal, logical_count: 86 }.shader_count().is_err());
        Ok(())
    }

    #[test]
    fn sampled_texels_require_a_typed_whole_element_window() {
        let make = |format, element_stride, offset, range, shader_offset| NativeBinding::Buffer {
            owner: "test",
            buffer: vk::Buffer::from_raw(1),
            offset,
            range,
            shader_offset,
            element_stride,
            format,
            lease: std::sync::Arc::new(()),
        };
        let pair = Some(vk::Format::R32G32_UINT);
        let biased = make(pair, Some(8), 256, 24, 8);
        assert_eq!(
            sampled_texel_format(&biased).unwrap(),
            vk::Format::R32G32_UINT
        );
        assert!(sampled_texel_format(&make(Some(vk::Format::R32_UINT), None, 0, 4, 0)).is_ok());
        for invalid in [
            make(None, Some(8), 0, 8, 0),
            make(Some(vk::Format::UNDEFINED), None, 0, 8, 0),
            make(pair, Some(4), 0, 8, 0),
            make(pair, Some(8), 0, 12, 0),
            make(pair, Some(8), 0, 12, 4),
            make(pair, Some(8), 0, 8, 8),
            make(pair, Some(8), u64::MAX - 7, 8, 0),
        ] {
            assert!(sampled_texel_format(&invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn ordinary_image_writes_reject_null_views() {
        let view = vk::ImageView::from_raw(1);
        assert!(image_info(Ty::SAMPLED_IMAGE, vk::ImageView::null()).is_err());
        assert!(image_info(Ty::STORAGE_BUFFER, view).is_err());
        assert_eq!(
            image_info(Ty::SAMPLED_IMAGE, view).unwrap().image_layout,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        );
        assert_eq!(
            image_info(Ty::STORAGE_IMAGE, view).unwrap().image_layout,
            vk::ImageLayout::GENERAL
        );
    }

    fn scene_binding(offset: u16) -> PlannedBinding {
        let field = offset / 8;
        PlannedBinding {
            binding: 17,
            ty: Ty::SAMPLED_IMAGE,
            stages: vk::ShaderStageFlags::FRAGMENT,
            slot: Some(draws::SlotKey {
                stage: 0,
                table: draws::Table::B,
                slot: 192,
                dword: field,
            }),
            immutable: None,
            source: binder::Source::Block {
                dword: 0,
                field,
                class: binder::Class::Image32,
            },
            detail: BindingDetail::Single,
            kind: sv_shader::DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: sv_shader::Comp::Float,
            },
        }
    }

    #[test]
    fn empty_scene_reads_require_the_tiled_fragment_slot() -> Result<()> {
        let inputs = Inputs::direct(BTreeMap::new());
        for offset in [0xda0, 0x1020, 0x9a0, 0xe00] {
            let b = scene_binding(offset);
            let info = empty_scene_image(&b, &inputs, true)?;
            assert_eq!(info.image_view, vk::ImageView::null());
            assert_eq!(info.image_layout, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            assert!(empty_scene_image(&b, &inputs, false).is_err());
            assert!(scalar(&b, &inputs, &mut vec![]).is_err());
        }
        assert!(empty_scene_image(&scene_binding(0x1120), &inputs, true).is_err());
        let refuses = |edit: fn(&mut PlannedBinding)| {
            let mut b = scene_binding(0xda0);
            edit(&mut b);
            assert!(empty_scene_image(&b, &inputs, true).is_err());
        };
        refuses(|b| b.slot.as_mut().unwrap().stage = 1);
        refuses(|b| b.slot.as_mut().unwrap().table = draws::Table::D);
        refuses(|b| b.stages |= vk::ShaderStageFlags::VERTEX);
        refuses(|b| b.ty = Ty::STORAGE_IMAGE);
        refuses(|b| {
            b.detail = BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            }
        });
        for (dim, arrayed, ms, comp) in [
            (ImageDim::Cube, false, false, sv_shader::Comp::Float),
            (ImageDim::D2, true, false, sv_shader::Comp::Float),
            (ImageDim::D2, false, true, sv_shader::Comp::Float),
            (ImageDim::D2, false, false, sv_shader::Comp::Uint),
        ] {
            let mut b = scene_binding(0xda0);
            b.kind = sv_shader::DescKind::SampledImage {
                dim,
                arrayed,
                ms,
                comp,
            };
            assert!(empty_scene_image(&b, &inputs, true).is_err());
        }
        Ok(())
    }

    #[test]
    fn gated_uint_planes_require_empty_tiled_inputs_at_their_own_offsets() -> Result<()> {
        let inputs = Inputs::direct(BTreeMap::new());
        let mut b = scene_binding(0x9e0);
        b.slot.as_mut().unwrap().slot = 495;
        b.kind = sv_shader::DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            comp: sv_shader::Comp::Uint,
        };
        let filled = filled_scene_inputs(b.binding);
        for offset in [0x9e0, 0xd60] {
            b.slot.as_mut().unwrap().dword = offset / 8;
            let info = empty_scene_image(&b, &inputs, true)?;
            assert_eq!(info.image_view, vk::ImageView::null());
            assert_eq!(info.image_layout, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            assert!(empty_scene_image(&b, &inputs, false).is_err());
            assert!(empty_scene_image(&b, &filled, true).is_err());
            assert!(empty_scene_image(&scene_binding(offset), &inputs, true).is_err());
        }
        for offset in [0xc40, 0xf40, 0xda0, 0x1020, 0x9a0, 0xe00] {
            b.slot.as_mut().unwrap().dword = offset / 8;
            assert!(empty_scene_image(&b, &inputs, true).is_err());
        }
        Ok(())
    }

    fn filled_scene_inputs(binding: u32) -> Inputs {
        Inputs::direct(BTreeMap::from([(
            binding,
            NativeBinding::Buffer {
                owner: "fixture",
                buffer: vk::Buffer::from_raw(1),
                offset: 0,
                range: 4,
                shader_offset: 0,
                element_stride: None,
                format: None,
                lease: std::sync::Arc::new(()),
            },
        )]))
    }

    #[test]
    fn empty_scene_reads_cannot_replace_acquired_resources() {
        let b = scene_binding(0xda0);
        let mut inputs = filled_scene_inputs(b.binding);
        assert!(empty_scene_image(&b, &inputs, true).is_err());
        inputs.native.clear();
        inputs.placed.insert(
            b.binding,
            super::super::water_placement::WaterView {
                image: vk::Image::from_raw(1),
                view: vk::ImageView::from_raw(2),
                format: vk::Format::R32_SFLOAT,
                range: Default::default(),
                extent: Default::default(),
                generation: 1,
                alias: false,
                lease: std::sync::Arc::new(()),
            },
        );
        assert!(empty_scene_image(&b, &inputs, true).is_err());
    }

    #[test]
    fn preserve_exact_upload_slice() {
        let buffer = vk::Buffer::from_raw(1);
        let info = buffer_info(buffer, 256, 4).unwrap();
        assert_eq!((info.buffer, info.offset, info.range), (buffer, 256, 4));
        assert!(buffer_info(buffer, 256, 0).is_err());
        assert!(buffer_info(buffer, u64::MAX - 1, 4).is_err());
        assert!(buffer_info(vk::Buffer::null(), 0, 4).is_err());
    }
}
