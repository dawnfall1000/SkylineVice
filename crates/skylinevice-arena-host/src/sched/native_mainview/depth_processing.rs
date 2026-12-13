//! Job 82 depth processing, before the wet update. The two stock contexts
//! select the same mounted pass but have distinct inherited descriptor tables.
use super::{
    depth_processing_constants, depth_processing_outputs, services::ArenaBindTables,
    water_patch_record,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::{
        self as tiled, Binding, Resource, StageBindings, TiledPass, TiledPipeline,
    },
    startup_effect_readiness::PassStages,
    startup_native_pass_slots as slots,
    startup_reader_chokes::{self as chokes, ImageRole, NativeBinding},
    startup_reader_draws::Table,
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Bound, SlotClass};
use sv_shader::{Comp, DescKind, ImageDim, ResourcePath};

const OUTPUTS: [(u32, u32); 9] = [
    (0x0B3E_FAB0, 0x0BF1_A478),
    (0x0B3E_FAA4, 0x0BF1_A488),
    (0x0B3E_FAA8, 0x0BF1_A4A8),
    (0x0B3E_FAB2, 0x0BF1_A5E0),
    (0x0B3E_FAA6, 0x0BF1_A498),
    (0x0B3E_FAAE, 0x0BF1_A430),
    (0x0B3E_FAAC, 0x0BF1_A440),
    (0x0B3E_FAAA, 0x0BF1_A448),
    (0x0B3F_53B0, 0x0B3F_53A8),
];

fn storage(image: usize, token: usize) -> Result<NativeBinding> {
    ensure!(token != 0, "absent storage publication");
    if let Some(view) = depth_processing_outputs::acquire(token)? {
        return Ok(view);
    }
    if let Some((owner, mip)) = sv_frame::startup_scene_registry::acquire_writable_scene_mip(token)?
    {
        let shape = owner.shape();
        return Ok(NativeBinding::Image {
            owner: "scene writable mip",
            role: ImageRole::Sampled,
            image: owner.image(),
            view: owner.storage_mips()[mip as usize],
            format: shape.format,
            extent: vk::Extent3D {
                width: (shape.extent.width >> mip).max(1),
                height: (shape.extent.height >> mip).max(1),
                depth: 1,
            },
            usage: vk::ImageUsageFlags::STORAGE,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(mip)
                .level_count(1)
                .layer_count(1),
            dimensions: (u32::try_from(shape.levels)?, 1),
            clear: None,
            lease: owner,
        });
    }
    chokes::resolve_binding(image, token)?.context("missing storage owner")
}

fn image_resource(n: &NativeBinding, kind: &DescKind) -> Result<Resource> {
    let NativeBinding::Image {
        usage,
        format,
        view,
        range,
        role,
        ..
    } = n
    else {
        bail!("buffer for image")
    };
    let (storage, comp) = match *kind {
        DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            comp,
        } => (false, comp),
        DescKind::StorageImage {
            dim: ImageDim::D2,
            arrayed: false,
            comp,
        } => (true, comp),
        _ => bail!("unsupported depth image {kind:?}"),
    };
    let (required, layout) = if storage {
        ensure!(
            range.level_count == 1 && range.aspect_mask == vk::ImageAspectFlags::COLOR,
            "invalid storage plane"
        );
        (vk::ImageUsageFlags::STORAGE, vk::ImageLayout::GENERAL)
    } else {
        ensure!(*role == ImageRole::Sampled, "expected sampled view");
        (
            vk::ImageUsageFlags::SAMPLED,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        )
    };
    ensure!(
        range.layer_count == 1 && usage.contains(required) && *view != vk::ImageView::null(),
        "invalid CS280 view {n:?}"
    );
    Ok(Resource::Image {
        info: vk::DescriptorImageInfo::default()
            .image_view(*view)
            .image_layout(layout),
        format: *format,
        comp,
        dim: ImageDim::D2,
        arrayed: false,
        multisampled: false,
        storage,
        mip_count: range.level_count,
    })
}

pub(super) fn prepare(m: &dyn TitleMemory, image: usize, ctx: &mut JobCtx<'_>) -> Result<()> {
    let phase = usize::try_from(ctx.job.argument)?;
    ensure!(phase != 0, "missing job 82 phase");
    let secondary = m.u16_at(phase.checked_add(0x5e00).context("phase flags")?)? & 0x40 != 0;
    let (constants, groups) = depth_processing_constants::pack(m)?;
    let owner = crate::startup_deferred_tiled::deferred_tiled(image)?
        .context("missing deferred tiled declaration")?;
    let selector = usize::from(owner.selectors()[1]);
    let db = crate::startup_post_services::effect_readiness("deferred_tiled")?;
    let effect = db
        .effect("deferred_tiled")
        .context("missing tiled effect")?;
    let pass = effect
        .pass(selector, 5)
        .context("depth processing variation")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("non-compute depth processing")
    };
    ensure!(
        selector == 1
            && effect.ordinal == 44
            && pass.ordinal == 14
            && (id.family, id.ordinal) == (5, 280),
        "unexpected depth selection"
    );
    let (_, enabled) = vk_device::try_shader_device().context("missing depth device")?;
    let code = tiled::lower_pass_with_features(&db, TiledPass::Classification(5), enabled)?;
    let [shader] = code.as_slice() else {
        bail!("expected one depth shader")
    };
    let link = slots::link_compute_stage(&db, effect, "deferred_tiled", id, &mut |class, hash| {
        slots::engine_semantic_id(image, class, hash)
    })?;
    let tables = &ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("depth tables")?
        .tables;
    let domain = if secondary {
        tables.compute.as_ref()
    } else {
        Some(&tables.gfx)
    };
    let semantic = |va| m.u16_at(m.global(va));
    let mut keys = std::collections::BTreeMap::new();
    for k in link.keys() {
        let user = link.user[usize::from(k.stage)];
        let at = u32::from(k.dword) * 8;
        let path = if k.table == Table::F {
            ResourcePath {
                user_sgpr: user.into(),
                chain: vec![(at, false)],
                byte: 0,
                dynamic: false,
            }
        } else {
            ResourcePath::user(user.into(), at)
        };
        if shader.descriptors.iter().any(|d| d.source == path) {
            ensure!(
                keys.insert(path.key(), k).is_none(),
                "duplicate depth descriptor {path:?}"
            );
        }
    }
    let mut inputs = Vec::new();
    let mut errors = Vec::new();
    let mut report = Vec::new();
    let mut strides = std::collections::BTreeMap::new();
    let mut endpoints = Vec::new();
    for d in &shader.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let origin = d.source.key();
        let mut detail = origin.clone();
        let result = (|| -> Result<_> {
            let k = keys.get(&origin).context("unlinked")?;
            let slot = usize::from(k.slot);
            let class = match k.table {
                Table::A | Table::B => SlotClass::C0,
                Table::C | Table::D => SlotClass::C12,
                Table::F => SlotClass::C3,
            };
            detail.push_str(&format!(" {:?}{slot}", k.table));
            let matches = |va| -> Result<bool> {
                let id = semantic(va)?;
                Ok(id != 0 && usize::from(id >> 2) == slot)
            };
            if k.table == Table::F && matches(0x0B3E_FAC8)? {
                return super::water_ocean_resources::constants(&constants);
            }
            let mut selected = None;
            if class == SlotClass::C12 {
                for (id, global) in OUTPUTS {
                    if matches(id)? {
                        selected = Some(Bound::record(m.global_ptr(global)?));
                    }
                }
            }
            if class == SlotClass::C0 && matches(0x0B3F_4F7E)? {
                let root = m.global_ptr(0x0B3F_5410)?;
                ensure!(root != 0, "missing weathering source");
                selected = Some(Bound::record(m.u64_at(root + 0x28)? as usize));
            }
            let value = selected
                .as_ref()
                .or_else(|| domain.and_then(|t| t.get(class, slot)))
                .context("no publication")?;
            let word = value.word();
            detail.push_str(&format!("={word:x}"));
            let n = match value {
                Bound::NativeSampledImage(get) => get()?,
                Bound::Record(_) if d.writable => storage(image, word)?,
                Bound::Record(_)
                    if k.table == Table::F
                        && domain.and_then(|t| t.pending_len(class, slot)) != Some(0) =>
                {
                    bail!("pending constants")
                }
                _ => water_patch_record::bound(image, value)?,
            };
            detail.push_str(&format!(" {n:?}"));
            let endpoint = match &n {
                NativeBinding::Image { lease, .. } => (image_resource(&n, &d.kind)?, lease.clone()),
                NativeBinding::Buffer {
                    element_stride,
                    format,
                    ..
                } => {
                    if let Some(s) = element_stride {
                        strides.insert(d.binding, *s);
                    }
                    match d.kind {
                        DescKind::StorageBuffer if !d.writable => {
                            water_patch_record::buffer(n.clone(), 1, false)?
                        }
                        DescKind::TexelBuffer {
                            storage: true,
                            comp: Comp::Float,
                        } => {
                            let format = format.context("untyped texel")?;
                            let components = match format {
                                vk::Format::R32_SFLOAT | vk::Format::R16_SFLOAT => 1,
                                vk::Format::R32G32_SFLOAT => 2,
                                _ => bail!("unverified storage texel format {format:?}"),
                            };
                            let v = crate::startup_texel_views::provide(
                                &n,
                                vk::DescriptorType::STORAGE_TEXEL_BUFFER,
                            )?;
                            (
                                Resource::Texel {
                                    view: v.view,
                                    format,
                                    comp: Comp::Float,
                                    components,
                                    storage: true,
                                },
                                v.lease,
                            )
                        }
                        _ => bail!("unsupported buffer {:?}", d.kind),
                    }
                }
            };
            endpoints.push((n, d.writable));
            Ok(endpoint)
        })();
        match result {
            Ok((resource, lease)) => {
                report.push(detail);
                inputs.push(Binding {
                    resource,
                    lease,
                    binding: d.binding,
                    source: d.source.clone(),
                })
            }
            Err(e) => errors.push(format!("{detail}: {e:#}")),
        }
    }
    let pipeline = (|| -> Result<_> {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing depth device")?;
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &code,
            None,
        )
    })();
    let mut push = vec![0; shader.push.dwords as usize];
    for f in &shader.push.fields {
        if f.name == "user" {
            continue;
        }
        let stride = f
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|i| strides.get(&i));
        if let Some(&v) = stride.filter(|&&v| v != 0 && f.dwords == 1) {
            push[f.at as usize] = v
        } else {
            errors.push(format!("missing scalar {f:?}"))
        }
    }
    if let Err(e) = &pipeline {
        errors.push(format!("pipeline: {e:#}"))
    }
    ensure!(
        errors.is_empty(),
        "CS280 secondary={secondary} groups={groups:?} errors={errors:?} resolved={report:?}"
    );
    let prepared = pipeline?.prepare_bindings(&[StageBindings {
        bindings: &inputs,
        push: &push,
    }])?;
    prepared.validate_grid(groups)?;
    bail!(
        "CS280 ready, requires ordered depth inputs and dispatch groups={groups:?} endpoints={}",
        endpoints.len()
    )
}
