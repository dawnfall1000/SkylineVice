//! One shared index space for PS6175. Both arrays have slot zero and
//! the same length. Only the matching dimension receives each sampled
//! view. An unoccupied slot is legal only with nullDescriptor enabled.
use super::{
    tile_graphics::{Linked, Selection},
    water_raster_resources::Inputs,
    water_raster_sets::{self, Sets},
};
use crate::{
    native_lighting::{record::Access, tile_bank},
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws as draws,
    startup_sv_pixel_binding::binder::{self, BindPlan},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER;

type Arrays = [Vec<vk::DescriptorImageInfo>; 2];

fn arrays<'a>(
    samples: impl Iterator<Item = (&'a NativeBinding, vk::ImageViewType)>,
    null: bool,
) -> Result<Arrays> {
    ensure!(null, "PS6175 sparse light banks require nullDescriptor");
    let empty =
        vk::DescriptorImageInfo::default().image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
    let mut result = [vec![empty], vec![empty]];
    for (sample, shape) in samples {
        let NativeBinding::Image {
            owner,
            role: ImageRole::Sampled,
            image,
            view,
            usage,
            range,
            format,
            extent,
            ..
        } = sample
        else {
            bail!("light texture is not a sampled view")
        };
        let (index, layers) = match shape {
            vk::ImageViewType::TYPE_2D => (0, 1),
            vk::ImageViewType::CUBE => (1, 6),
            _ => bail!("invalid light view shape {shape:?}"),
        };
        ensure!(
            *owner != PLACEHOLDER_OWNER
                && *image != vk::Image::null()
                && *view != vk::ImageView::null()
                && usage.contains(vk::ImageUsageFlags::SAMPLED)
                && range.level_count > 0
                && range.layer_count == layers
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && extent.depth == 1
                && extent.width != 0
                && extent.height != 0
                && (index == 0 || extent.width == extent.height)
                && *format != vk::Format::UNDEFINED
                && binder::format_component(*format) == sv_shader::Comp::Float,
            "invalid PS6175 {shape:?} light texture at ordinal {}",
            result[0].len()
        );
        result[index].push(empty.image_view(*view));
        result[1 - index].push(empty);
    }
    Ok(result)
}

pub(super) fn light_views(inputs: &tile_bank::Inputs, null: bool) -> Result<Arrays> {
    let views = inputs
        .textures
        .iter()
        .map(|(access, shape)| {
            let Access::Image { binding, .. } = access else {
                bail!("PS6175 non-image light input")
            };
            Ok((binding, *shape))
        })
        .collect::<Result<Vec<_>>>()?;
    arrays(views.into_iter(), null)
}

pub(super) fn light_slot(link: &Linked) -> Result<u32> {
    let flags = vk::ShaderStageFlags::FRAGMENT;
    let ps = &link
        .program
        .stages
        .iter()
        .find(|s| s.flags == flags)
        .context("missing PS")?
        .lowered;
    ensure!(
        ps.key.family == 1 && ps.key.ordinal == 6175,
        "unverified light reader"
    );
    let mut rows = ps
        .descriptors
        .iter()
        .filter(|d| d.source == sv_shader::ResourcePath::user(2, 0x1b0));
    let row = rows.next().context("missing PS6175 light buffer")?;
    ensure!(
        rows.next().is_none()
            && row.kind == sv_shader::DescKind::StorageBuffer
            && !row.writable
            && row.set == 0,
        "unexpected PS6175 light descriptor"
    );
    let stage = link
        .program
        .plan
        .stages
        .iter()
        .find(|s| s.flags == flags)
        .context("missing PS relocation")?;
    let &(_, binding) = stage
        .remap
        .iter()
        .find(|&&(local, _)| local == row.binding)
        .context("unmapped light buffer")?;
    let b = link
        .program
        .plan
        .bindings
        .get(binding as usize)
        .context("light slot outside set")?;
    ensure!(
        b.binding == binding && b.ty == vk::DescriptorType::STORAGE_BUFFER && b.slot.is_some(),
        "invalid light slot"
    );
    Ok(binding)
}

pub(super) fn common_slots(link: &Linked) -> Result<[u32; 2]> {
    let slot = |flags| -> Result<u32> {
        let lowered = &link
            .program
            .stages
            .iter()
            .find(|s| s.flags == flags)
            .context("missing F11 stage")?
            .lowered;
        let mut rows = lowered.descriptors.iter().filter(|d| {
            d.source.user_sgpr == 2
                && d.source.chain == [(0x1288, false)]
                && d.source.byte == 0
                && !d.source.dynamic
        });
        let row = rows.next().context("missing tiled F11")?;
        ensure!(
            rows.next().is_none()
                && row.kind == sv_shader::DescKind::StorageBuffer
                && !row.writable
                && row.set == 0,
            "unexpected tiled F11 descriptor"
        );
        let plan = &link.program.plan;
        let stage = plan
            .stages
            .iter()
            .find(|s| s.flags == flags)
            .context("missing tiled F11 relocation")?;
        let &(_, binding) = stage
            .remap
            .iter()
            .find(|&&(local, _)| local == row.binding)
            .context("unmapped tiled F11")?;
        let b = plan
            .bindings
            .get(binding as usize)
            .context("F11 outside layout")?;
        ensure!(
            b.binding == binding && b.ty == vk::DescriptorType::STORAGE_BUFFER && b.slot.is_some(),
            "invalid F11 binding"
        );
        Ok(binding)
    };
    Ok([
        slot(vk::ShaderStageFlags::VERTEX)?,
        slot(vk::ShaderStageFlags::FRAGMENT)?,
    ])
}

pub(super) fn layout(link: &Linked, capacity: u32) -> Result<BindPlan> {
    binder::tiled_lighting_arrays(
        &link.program.plan,
        link.banks.map(|a| (a.images, a.count)),
        capacity,
    )
}

// The layout and pipeline must use this exact plan (including capacity).
pub(super) struct Prepared {
    incoming: BTreeMap<u32, NativeBinding>,
    mask_slots: [u32; 3],
    masks: [NativeBinding; 3],
    constants: super::tile_pixel::Snapshot,
    common: [u32; 2],
    state: crate::startup_deferred_cpu_recipes::PipelineState,
    grid: super::tile_mask_receipt::Grid,
    plan: BindPlan,
    stages: Vec<binder::LoweredStage>,
    enabled: crate::vk_device::EnabledShaderFeatures,
    pub(super) light_binding: u32,
    views: Arrays,
    lights: tile_bank::Inputs,
    device: vk::Device,
    image: usize,
    scalar: [u32; 2],
}

impl Selection {
    pub(super) fn prepare_lights(
        &self,
        image: usize,
        key: sv_frame::FrameGeneration,
        tables: &sv_prim::bind_tables::BindTables,
    ) -> Result<Prepared> {
        let (device, enabled) =
            crate::vk_device::try_shader_device().context("MV-14 device unavailable")?;
        use crate::native_geometry::title_mem::TitleMemory;
        let lights = super::tile_graphics::light_inputs(&self.recipe, key)
            .and_then(|lights| Ok((light_views(&lights, enabled.null_descriptor())?, lights)));
        let link = self.program(image, enabled)?;
        let m = crate::native_geometry::title_mem::ImageMemory::live()?;
        let common = common_slots(&link)?;
        let light_binding = light_slot(&link)?;
        let pixel = super::tile_pixel_slots::slots(&link, |c, h| {
            crate::startup_native_pass_slots::engine_semantic_id(image, c, h)
        })?;
        let slots = super::tile_vertex_slots::slots(&link, &m);
        let reserved = common
            .into_iter()
            .chain(pixel)
            .chain(slots.iter().flatten().copied())
            .chain([light_binding])
            .collect();
        let incoming = super::tile_incoming::acquire(
            image,
            tables,
            &link.program.plan,
            &link.program.stages,
            &reserved,
        );
        let scene = m
            .u32_at(m.global(0x0bed_0a50))
            .and_then(|p| crate::native_lighting::cascade_reveal_live::tile_aux_samples(key, p));
        let projection = crate::native_geometry::title_mem::guest_tls()
            .context("missing PS6175 TLS")
            .and_then(|tls| crate::native_geometry::depth_lists::projection_row(&m, tls));
        let sampled = super::tile_vertex_masks::acquire(image, &m, &self.written);
        let aux = super::tile_mask_receipt::auxiliary(image, key, &self.constants, None)
            .and_then(|v| v.context("no CS2708 producer this frame"))
            .and_then(|writer| super::tile_aux_views::sampled(image, &m, &writer));
        let (mask_slots, masks, mut incoming, scene, row, views, lights) = match (
            slots, sampled, aux, incoming, scene, projection, lights,
        ) {
            (Ok(s), Ok([a, b]), Ok(c), Ok(n), Ok(scene), Ok(row), Ok((views, lights))) => {
                (s, [a, b, c], n, scene, row, views, lights)
            }
            (s, v, c, n, r, p, l) => bail!(
                "VS6348 slots {s:?}, CS2706 masks {v:?}, CS2708 mask {c:?}, PS6175 tables {n:?}, scene {r:?}, projection {:?}, lights {:?}",
                p.err(),
                l.err()
            ),
        };
        for (binding, value) in pixel.into_iter().zip(
            scene
                .into_iter()
                .chain([super::tile_aux::upload(image, &row)?]),
        ) {
            binder::check_native(&link.program.plan.bindings[binding as usize], &value)?;
            ensure!(
                incoming.insert(binding, value).is_none(),
                "PS6175 duplicate slot {binding}"
            );
        }
        let plan = layout(&link, u32::try_from(views[0].len())?)?;
        Ok(Prepared {
            incoming,
            mask_slots,
            masks,
            constants: self.constants.clone(),
            common,
            state: self.recipe.state,
            grid: self.grid,
            stages: link.program.stages,
            enabled,
            plan,
            light_binding,
            views,
            lights,
            device,
            image,
            scalar: self.draw.scalar,
        })
    }
}

pub(super) struct Packet {
    pub(super) plan: BindPlan,
    pub(super) targets: super::tile_targets::Targets,
    pub(super) sets: Sets,
    pub(super) pipeline: binder::SvPipeline,
    pub(super) inputs: Inputs,
    pub(super) lights: tile_bank::Inputs,
    pub(super) push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
}

impl Prepared {
    pub(super) fn summary(&self) -> String {
        format!(
            "PS6175 rows={} textures={} array_capacity={} resolved_inputs={} masks={:?}",
            self.lights.records.len() / 512,
            self.lights.textures.len(),
            self.views[0].len(),
            self.incoming.len(),
            self.mask_slots
        )
    }

    pub(super) fn write(
        self,
        device: &ash::Device,
        targets: super::tile_targets::Targets,
    ) -> Result<Packet> {
        let mut native = self.incoming;
        ensure!(
            device.handle() == self.device && !native.contains_key(&self.light_binding),
            "MV-14 device or light slot changed"
        );
        let mem = crate::native_geometry::title_mem::ImageMemory::live()?;
        for (binding, sampled) in self.mask_slots.into_iter().zip(self.masks) {
            ensure!(
                binding != self.light_binding && native.insert(binding, sampled).is_none(),
                "VS6348 mask slot {binding} already occupied"
            );
        }
        let vertex = targets.vertex_constants(&mem)?;
        self.grid.check_vertex(&vertex)?;
        ensure!(
            self.common
                .iter()
                .all(|slot| *slot != self.light_binding && !native.contains_key(slot)),
            "tiled F11 slot already occupied"
        );
        let data = self
            .constants
            .as_ref()
            .as_ref()
            .map_err(|e| anyhow::anyhow!("MV-08 F11 projection failed: {e:#}"))?;
        ensure!(
            data[..0x30] == vertex[..0x30] && data[0x3c..0x40] == vertex[0x3c..],
            "MV-14 vertex inputs changed since MV-08"
        );
        let projected = self.grid.native_constants(data)?;
        let common = draws::upload(self.image, &projected, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        ensure!(
            common.range == data.len() as u64,
            "tiled F11 upload range changed"
        );
        let input = NativeBinding::Buffer {
            owner: "MV-14 VS6348 PS6175 F11",
            buffer: common.buffer,
            offset: common.offset,
            range: common.range,
            shader_offset: 0,
            element_stride: None,
            format: None,
            lease: common.lease,
        };
        for slot in self.common {
            native.entry(slot).or_insert_with(|| input.clone());
        }
        let upload = draws::upload(
            self.image,
            &self.lights.records,
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        ensure!(
            upload.range == self.lights.records.len() as u64,
            "PS6175 light upload range changed"
        );
        native.insert(
            self.light_binding,
            NativeBinding::Buffer {
                owner: "MV-14 sorted lights",
                buffer: upload.buffer,
                offset: upload.offset,
                range: upload.range,
                shader_offset: 0,
                element_stride: Some(512),
                format: None,
                lease: upload.lease,
            },
        );
        let push = binder::tiled_lighting_push(&self.plan, &native, self.scalar)?;
        // SAFETY: this is the same enabled renderer device that supplied
        // the program. Build and populate a single capacity-specific layout.
        let pipeline = super::tile_fixed::with_fixed(
            self.image,
            &self.state,
            self.grid.native_multiplier()?,
            &targets,
            |fixed| unsafe {
                binder::build_graphics(device, &self.plan, &self.stages, fixed, self.enabled)
            },
        )?;
        let inputs = Inputs::direct(native);
        let sets = water_raster_sets::write_tiled(
            device,
            self.image,
            pipeline.layouts.set_layout,
            &self.plan,
            &inputs,
            &self.views,
        )?;
        Ok(Packet {
            plan: self.plan,
            targets,
            sets,
            pipeline,
            inputs,
            lights: self.lights,
            push,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn sample(view: u64, layers: u32) -> NativeBinding {
        NativeBinding::Image {
            owner: "light test",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(view + 100),
            view: vk::ImageView::from_raw(view),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D {
                width: 8,
                height: 8,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(layers),
            dimensions: (1, layers),
            clear: None,
            lease: std::sync::Arc::new(()),
        }
    }

    #[test]
    fn both_dimensions_share_the_light_order() -> Result<()> {
        let d = sample(19, 1);
        let c = sample(21, 6);
        let entries = [
            (&d, vk::ImageViewType::TYPE_2D),
            (&c, vk::ImageViewType::CUBE),
            (&d, vk::ImageViewType::TYPE_2D),
        ];
        let pair = arrays(entries.into_iter(), true)?;
        assert_eq!(
            pair.map(|a| a.iter().map(|i| i.image_view.as_raw()).collect::<Vec<_>>()),
            [vec![0, 19, 0, 19], vec![0, 0, 21, 0]]
        );
        assert!(arrays(entries.into_iter(), false).is_err());
        let absent = arrays(std::iter::empty(), true)?;
        assert!(
            absent
                .iter()
                .all(|a| a.len() == 1 && a[0].image_view == vk::ImageView::null())
        );
        Ok(())
    }

    #[test]
    fn invalid_view_is_never_an_empty_slot() {
        for (sample, shape) in [
            (sample(1, 1), vk::ImageViewType::CUBE),
            (sample(1, 6), vk::ImageViewType::TYPE_2D),
            (sample(0, 1), vk::ImageViewType::TYPE_2D),
            (sample(1, 1), vk::ImageViewType::TYPE_2D_ARRAY),
        ] {
            assert!(arrays([(&sample, shape)].into_iter(), true).is_err());
        }
    }
}
