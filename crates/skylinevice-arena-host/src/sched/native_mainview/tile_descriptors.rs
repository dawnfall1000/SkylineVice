//! One shared index space for tiled light readers. Both arrays have slot zero and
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
use std::{collections::BTreeMap, sync::Arc};
use sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER;

type Arrays = [Vec<vk::DescriptorImageInfo>; 2];

fn arrays<'a>(
    samples: impl Iterator<Item = (&'a NativeBinding, vk::ImageViewType)>,
    null: bool,
) -> Result<Arrays> {
    ensure!(null, "sparse tiled light banks require nullDescriptor");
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
            "invalid tiled {shape:?} light texture at ordinal {}",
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
                bail!("non-image tiled light input")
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
    let ordinal = ps.key.ordinal;
    ensure!(
        ps.key.family == 1 && super::tile_readers::verified(ordinal),
        "unverified light reader {}",
        ps.key
    );
    let mut rows = ps
        .descriptors
        .iter()
        .filter(|d| d.source == sv_shader::ResourcePath::user(2, 0x1b0));
    let row = rows
        .next()
        .with_context(|| format!("missing PS{ordinal} light buffer"))?;
    ensure!(
        rows.next().is_none()
            && row.kind == sv_shader::DescKind::StorageBuffer
            && !row.writable
            && row.set == 0,
        "unexpected PS{ordinal} light descriptor"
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

// Bucket only the shared MV-14 row so adjacent light counts reuse a pipeline.
// light_views has checked nullDescriptor and populated both zero sentinels.
// Keep the shader bound inclusive of the sentinel and exclusive of padding.
fn pad_row(views: &mut Arrays) -> Result<u32> {
    const MAX: usize = 384 * 2 + 1;
    let logical = views[0].len();
    ensure!(
        (1..=MAX).contains(&logical) && views[1].len() == logical,
        "invalid MV-14 light array lengths {logical} and {}",
        views[1].len()
    );
    let capacity = logical.next_power_of_two().min(MAX);
    for array in views {
        array.resize(capacity, array[0]);
    }
    Ok(logical as u32)
}

// One MV-14 row consumes a single MV-08 receipt. Keep the CPU projection
// and its light-view order together until all sibling packets are written.
struct Row {
    image: usize,
    frame: sv_frame::FrameGeneration,
    device: vk::Device,
    grid: super::tile_mask_receipt::Grid,
    constants: super::tile_pixel::Snapshot,
    lights: Arc<tile_bank::Inputs>,
    views: Arrays,
    logical_count: u32,
}

#[derive(Default)]
pub(super) struct Shared {
    pipeline_warm_attempted: bool,
    cold: super::tile_cache::ColdBudget,
    row: Option<Arc<Row>>,
    common: Option<NativeBinding>,
    sorted: Option<NativeBinding>,
    projection: Option<([u8; 0x120], NativeBinding)>,
}

impl Shared {
    fn acquire(
        &mut self,
        selection: &Selection,
        image: usize,
        frame: sv_frame::FrameGeneration,
        device: vk::Device,
        null: bool,
    ) -> Result<Arc<Row>> {
        // The bank is common, but every mounted reader needs its own proof.
        let (db, pass) = selection
            .recipe
            .pass()
            .context("missing mounted light reader")?;
        super::tile_graphics::check_light_reader(db, &pass.stages)?;
        if let Some(row) = &self.row {
            ensure!(
                row.image == image
                    && row.frame == frame
                    && row.device == device
                    && row.grid == selection.grid
                    && Arc::ptr_eq(&row.constants, &selection.constants),
                "MV-14 shared light row changed for {image:#x} {frame:?}"
            );
            return Ok(row.clone());
        }
        let lights = Arc::new(tile_bank::acquire(frame)?);
        let mut views = light_views(&lights, null)?;
        let logical_count = pad_row(&mut views)?;
        let row = Arc::new(Row {
            image,
            frame,
            device,
            grid: selection.grid,
            constants: selection.constants.clone(),
            lights,
            views,
            logical_count,
        });
        self.row = Some(row.clone());
        Ok(row)
    }

    fn projection(&mut self, image: usize, bytes: [u8; 0x120]) -> Result<NativeBinding> {
        if let Some((previous, binding)) = &self.projection {
            if previous == &bytes {
                return Ok(binding.clone());
            }
        }
        let binding = super::tile_aux::upload(image, &bytes)?;
        self.projection = Some((bytes, binding.clone()));
        Ok(binding)
    }
}

// Keep successful uploads independently. A later descriptor or pipeline
// failure does not invalidate their leases. Failed uploads remain retryable.
fn upload_once(
    cached: &mut Option<NativeBinding>,
    make: impl FnOnce() -> Result<NativeBinding>,
) -> Result<NativeBinding> {
    if let Some(binding) = cached {
        return Ok(binding.clone());
    }
    let binding = make()?;
    *cached = Some(binding.clone());
    Ok(binding)
}

#[track_caller]
fn upload(
    image: usize,
    owner: &'static str,
    bytes: &[u8],
    element_stride: Option<u32>,
) -> Result<NativeBinding> {
    let slice = draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
    ensure!(
        slice.range == bytes.len() as u64,
        "{owner} upload range changed"
    );
    Ok(NativeBinding::Buffer {
        owner,
        buffer: slice.buffer,
        offset: slice.offset,
        range: slice.range,
        shader_offset: 0,
        element_stride,
        format: None,
        lease: slice.lease,
    })
}

// The layout and pipeline must use this exact plan (including capacity).
pub(super) struct Prepared {
    incoming: BTreeMap<u32, NativeBinding>,
    empty_scene: std::collections::BTreeSet<u32>,
    mask_slots: [u32; 3],
    masks: [NativeBinding; 3],
    row: Arc<Row>,
    common: [u32; 2],
    state: crate::startup_deferred_cpu_recipes::PipelineState,
    plan: BindPlan,
    cached: Arc<super::tile_cache::Entry>,
    enabled: crate::vk_device::EnabledShaderFeatures,
    pub(super) light_binding: u32,
    scalar: [u32; 2],
}

// Successful views change handles and upload offsets every frame. Keep the
// omission key stable without discarding the context of any failed input.
fn input_failure(
    slots: Result<[u32; 3]>,
    masks: Result<[NativeBinding; 2]>,
    aux: Result<NativeBinding>,
    incoming: Result<super::tile_incoming::Incoming>,
    scene: Result<Vec<NativeBinding>>,
    projection_error: Option<anyhow::Error>,
    lights_error: Option<anyhow::Error>,
) -> String {
    let masks = masks.map(|v| v.len());
    let aux = aux.map(|_| ());
    let scene = scene.map(|v| v.len());
    let tables = match incoming {
        Ok(n) => format!(
            "resolved {:?} empty_scene {:?}",
            n.native.into_keys().collect::<Vec<_>>(),
            n.empty_scene
        ),
        Err(e) => format!("Err({e:?})"),
    };
    format!(
        "VS6348 slots {slots:?}, CS2706 masks {masks:?}, CS2708 mask {aux:?}, tiled pixel tables {tables}, scene {scene:?}, projection_error {projection_error:?}, lights_error {lights_error:?}"
    )
}

impl Selection {
    pub(super) fn prepare_lights(
        &self,
        image: usize,
        key: sv_frame::FrameGeneration,
        tables: &sv_prim::bind_tables::BindTables,
    ) -> Result<Prepared> {
        self.prepare_shared(image, key, tables, &mut Shared::default())
    }

    pub(super) fn prepare_shared(
        &self,
        image: usize,
        key: sv_frame::FrameGeneration,
        tables: &sv_prim::bind_tables::BindTables,
        shared: &mut Shared,
    ) -> Result<Prepared> {
        let (device, enabled) =
            crate::vk_device::try_shader_device().context("MV-14 device unavailable")?;
        use crate::native_geometry::title_mem::TitleMemory;
        let lights = shared.acquire(self, image, key, device, enabled.null_descriptor());
        let cached = super::tile_cache::acquire(self, image, key, device, enabled)?;
        let link = &cached.link;
        let m = crate::native_geometry::title_mem::ImageMemory::live()?;
        let common = common_slots(&link)?;
        let light_binding = light_slot(&link)?;
        let pixel = super::tile_pixel_slots::slots(link, self.draw.variant, |c, h| {
            crate::startup_native_pass_slots::engine_semantic_id(image, c, h)
        })?;
        let slots = super::tile_vertex_slots::slots(&link, &m);
        let reserved = common
            .into_iter()
            .chain(pixel.iter().copied())
            .chain(slots.iter().flatten().copied())
            .chain([light_binding])
            .collect();
        let incoming = super::tile_incoming::acquire(
            image,
            key,
            tables,
            &link.program.plan,
            &link.program.stages,
            &reserved,
            enabled.null_descriptor(),
        );
        let scene = m.u32_at(m.global(0x0bed_0a50)).and_then(|p| {
            crate::native_lighting::cascade_reveal_live::tile_samples(
                image,
                key,
                p,
                self.draw.variant == 0,
                80,
            )
        });
        let projection = crate::native_geometry::title_mem::guest_tls()
            .context("missing tiled projection TLS")
            .and_then(|tls| crate::native_geometry::depth_lists::projection_row(&m, tls));
        let sampled = super::tile_vertex_masks::acquire(image, &m, &self.written);
        let aux = super::tile_mask_receipt::auxiliary(image, key, &self.constants, None)
            .and_then(|v| v.context("no CS2708 producer this frame"))
            .and_then(|writer| super::tile_aux_views::sampled(image, &m, &writer));
        let (mask_slots, masks, mut incoming, scene, projection, row) = match (
            slots, sampled, aux, incoming, scene, projection, lights,
        ) {
            (Ok(s), Ok([a, b]), Ok(c), Ok(n), Ok(scene), Ok(p), Ok(row)) => {
                (s, [a, b, c], n, scene, p, row)
            }
            (s, v, c, n, r, p, l) => bail!(input_failure(s, v, c, n, r, p.err(), l.err())),
        };
        ensure!(
            pixel.len() == scene.len() + 1,
            "tiled scene input count changed"
        );
        for (binding, value) in pixel.into_iter().zip(
            scene
                .into_iter()
                .chain([shared.projection(image, projection)?]),
        ) {
            binder::check_native(&link.program.plan.bindings[binding as usize], &value)?;
            ensure!(
                incoming.native.insert(binding, value).is_none() && !incoming.empty_scene.contains(&binding),
                "duplicate tiled pixel slot {binding}"
            );
        }
        let plan = layout(&link, u32::try_from(row.views[0].len())?)?;
        Ok(Prepared {
            incoming: incoming.native,
            empty_scene: incoming.empty_scene,
            mask_slots,
            masks,
            row,
            common,
            state: self.recipe.state,
            cached,
            enabled,
            plan,
            light_binding,
            scalar: self.draw.scalar,
        })
    }
}

pub(super) struct Packet {
    pub(super) plan: BindPlan,
    pub(super) targets: super::tile_targets::Targets,
    pub(super) sets: Sets,
    pub(super) pipeline: Arc<binder::SvPipeline>,
    pub(super) inputs: Inputs,
    pub(super) lights: Arc<tile_bank::Inputs>,
    pub(super) push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
}

impl Prepared {
    pub(super) fn summary(&self) -> String {
        let reader = self
            .cached
            .link
            .program
            .stages
            .iter()
            .find(|stage| stage.flags == vk::ShaderStageFlags::FRAGMENT)
            .map_or_else(
                || "missing pixel stage".to_owned(),
                |stage| format!("PS{}", stage.lowered.key.ordinal),
            );
        format!(
            "{reader} rows={} textures={} array_capacity={} resolved_inputs={} empty_scene={:?} masks={:?}",
            self.row.lights.records.len() / 512,
            self.row.lights.textures.len(),
            self.row.views[0].len(),
            self.incoming.len(),
            self.empty_scene,
            self.mask_slots
        )
    }

    pub(super) fn write_shared(
        self,
        device: &ash::Device,
        targets: super::tile_targets::Targets,
        shared: &mut Shared,
    ) -> Result<Packet> {
        let row = &self.row;
        ensure!(
            shared.row.as_ref().is_some_and(|r| Arc::ptr_eq(r, row)),
            "MV-14 prepared packet belongs to another row"
        );
        let mut native = self.incoming;
        ensure!(
            device.handle() == row.device && !native.contains_key(&self.light_binding),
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
        row.grid.check_vertex(&vertex)?;
        ensure!(
            self.common
                .iter()
                .all(|slot| *slot != self.light_binding && !native.contains_key(slot)),
            "tiled F11 slot already occupied"
        );
        let data = row
            .constants
            .as_ref()
            .as_ref()
            .map_err(|e| anyhow::anyhow!("MV-08 F11 projection failed: {e:#}"))?;
        ensure!(
            data[..0x30] == vertex[..0x30] && data[0x3c..0x40] == vertex[0x3c..],
            "MV-14 vertex inputs changed since MV-08"
        );
        let input = upload_once(&mut shared.common, || {
            let projected = row.grid.native_constants(data)?;
            upload(row.image, "MV-14 VS6348 tiled pixel F11", &projected, None)
        })?;
        for slot in self.common {
            native.entry(slot).or_insert_with(|| input.clone());
        }
        let sorted = upload_once(&mut shared.sorted, || {
            upload(
                row.image,
                "MV-14 sorted lights",
                &row.lights.records,
                Some(512),
            )
        })?;
        native.insert(self.light_binding, sorted);
        let push = binder::tiled_lighting_push(&self.plan, &native, self.scalar)?;
        if !shared.pipeline_warm_attempted {
            shared.pipeline_warm_attempted = true;
            super::tile_cache::warm_graphics(
                row.image, row.frame, device, self.enabled, &targets,
                row.grid.native_multiplier()?, u32::try_from(row.views[0].len())?, &shared.cold,
            );
        }
        // SAFETY: this is the same enabled renderer device that supplied
        // the program. Build and populate a single capacity-specific layout.
        let pipeline = super::tile_fixed::with_fixed(
            row.image,
            &self.state,
            row.grid.native_multiplier()?,
            &targets,
            |key, fixed| {
                self.cached.pipeline(key, &self.plan, || {
                    shared.cold.reserve()?;
                    unsafe { binder::build_graphics(
                        device,
                        &self.plan,
                        &self.cached.link.program.stages,
                        fixed,
                        self.enabled,
                    ) }
                })
            },
        )?;
        let inputs = Inputs::direct(native);
        let sets = water_raster_sets::write_tiled(
            device,
            row.image,
            pipeline.layouts.set_layout,
            &self.plan,
            &inputs,
            &row.views,
            row.logical_count,
            &self.empty_scene,
        )?;
        Ok(Packet {
            plan: self.plan,
            targets,
            sets,
            pipeline,
            inputs,
            lights: row.lights.clone(),
            push,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn failed_upload_retries_and_each_packet_retains_a_lease() -> Result<()> {
        let mut cached = None;
        assert!(upload_once(&mut cached, || bail!("upload failed")).is_err());
        let lease = Arc::new(());
        let first = upload_once(&mut cached, || {
            Ok(NativeBinding::Buffer {
                owner: "light test",
                buffer: vk::Buffer::from_raw(1),
                offset: 0,
                range: 512,
                shader_offset: 0,
                element_stride: Some(512),
                format: None,
                lease: lease.clone(),
            })
        })?;
        let second = upload_once(&mut cached, || bail!("duplicate upload"))?;
        drop(cached);
        assert_eq!(Arc::strong_count(&lease), 3);
        drop((first, second));
        assert_eq!(Arc::strong_count(&lease), 1);
        Ok(())
    }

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
    fn omission_keeps_input_errors_and_indices_without_successful_resource_debug() {
        let failure = |id| {
            let view = || sample(id, 1);
            input_failure(
                Ok([5, 6, 8]),
                Ok([view(), view()]),
                Ok(view()),
                Ok(super::super::tile_incoming::Incoming {
                    native: BTreeMap::from([(23, view()), (10, view())]),
                    empty_scene: [17].into_iter().collect(),
                }),
                Ok(vec![view()]),
                Some(anyhow::anyhow!("TLS unavailable").context("projection")),
                Some(anyhow::anyhow!("light receipt missing")),
            )
        };
        let message = failure(101);
        assert_eq!(message, failure(202));
        assert!(!message.contains("light test"));
        for detail in [
            "slots Ok([5, 6, 8])", "resolved [10, 23]", "empty_scene {17}",
            "projection_error Some(projection", "TLS unavailable", "light receipt missing",
        ] {
            assert!(message.contains(detail), "{message}");
        }
        let errors = input_failure(
            Err(anyhow::anyhow!("missing slots")),
            Err(anyhow::anyhow!("missing masks")),
            Err(anyhow::anyhow!("missing auxiliary")),
            Err(anyhow::anyhow!("missing publication").context("scene table")),
            Err(anyhow::anyhow!("missing shadow")),
            None,
            None,
        );
        for detail in [
            "missing slots", "missing masks", "missing auxiliary", "scene table",
            "missing publication", "missing shadow",
        ] {
            assert!(errors.contains(detail), "{errors}");
        }
    }

    #[test]
    fn adjacent_mv14_counts_share_capacity_but_keep_their_indices_and_count() -> Result<()> {
        let d = sample(19, 1);
        let c = sample(21, 6);
        for (logical, capacity) in [
            (1, 1), (86, 128), (87, 128), (88, 128), (128, 128),
            (129, 256), (512, 512), (513, 769), (769, 769),
        ] {
            let entries = [(&d, vk::ImageViewType::TYPE_2D), (&c, vk::ImageViewType::CUBE)];
            let mut views = arrays(entries.into_iter().cycle().take(logical - 1), true)?;
            let before = views.clone();
            assert_eq!(pad_row(&mut views)?, logical as u32);
            for (padded, original) in views.iter().zip(before) {
                assert_eq!(padded.len(), capacity);
                assert_eq!(original.len(), logical);
                for (after, prior) in padded.iter().zip(original) {
                    assert_eq!(after.image_view, prior.image_view);
                }
                for empty in &padded[logical..] {
                    assert_eq!(empty.image_view, vk::ImageView::null());
                    assert_eq!(empty.image_layout, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
                }
            }
        }
        for (a, b) in [(0, 0), (1, 2), (770, 770)] {
            let empty = vk::DescriptorImageInfo::default();
            assert!(pad_row(&mut [vec![empty; a], vec![empty; b]]).is_err());
        }
        Ok(())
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
