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

pub(crate) fn storage(image: usize, token: usize) -> Result<NativeBinding> {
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

pub(crate) fn image_resource(n: &NativeBinding, kind: &DescKind) -> Result<Resource> {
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

struct DepthPass {
    prepared: std::sync::Arc<tiled::PreparedTiledBindings>,
    groups: [u32; 3],
    endpoints: Vec<(NativeBinding, bool)>,
    /// Storage images this CS280 writes, by engine source cell (OUTPUTS), for the
    /// scene13 / A4A0 content receipts the MV-16 reveal consumes.
    writes: Vec<crate::native_lighting::cascade_reveal_live::Cs280Write>,
    family: u32,
}

pub(super) fn record(
    m: &dyn TitleMemory,
    image: usize,
    ctx: &mut JobCtx<'_>,
) -> Result<Result<()>> {
    ctx.select_range(49)?;
    let command = *ctx.segment().context("missing depth segment")?;
    let key = crate::startup_output::active_frame_generation()?;
    // The title resets tile flags, list and arguments even when subsequent
    // classification has no usable inputs. Preserve this independent operation.
    let reset =
        crate::startup_output::startup_row180_weathering3::weathering_driver::record_reset(image);
    let pass = prepare(m, image, ctx);
    if let Err(error) = reset {
        if let Err(inputs) = pass {
            bail!("job82 weathering reset: {error:#}; depth inputs: {inputs:#}")
        }
        return Err(error.context("job82 weathering reset"));
    }
    super::job::log_once("depth-reset", || {
        format!("job82 weathering reset recorded {key:?}")
    });
    let pass = match pass {
        Ok(pass) => pass,
        Err(e) => return Ok(Err(e)),
    };
    super::services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key) && rec.command == command,
            "depth processing primary changed"
        );
        pass.prepared.validate_dispatch(rec, pass.groups)?;
        super::depth_processing_access::prepare(rec, image, &pass.endpoints)?;
        // SAFETY: the job owns this primary outside rendering. prepare verified
        // access ranges and retained resources before issuing dependencies.
        unsafe { pass.prepared.dispatch(rec, pass.groups)? };
        super::depth_processing_access::finish(rec);
        super::job::log_once("depth-dispatch", || {
            format!(
                "job82 CS280 ({:08X}) recorded {:?} {key:?}",
                crate::native_lighting::cascade_reveal_live::CS280_SITE,
                pass.groups
            )
        });
        // The recorded writes are the scene13 / A4A0 contents MV-16 samples. A receipt
        // failure does not undo CS280; the reveal names the missing receipt.
        if let Err(e) = crate::native_lighting::cascade_reveal_live::publish_cs280(
            rec,
            image,
            pass.family,
            &pass.writes,
        ) {
            super::job::log_once("depth-cs280-receipts", || {
                format!("job82 CS280 receipts: {e:#}")
            });
        }
        Ok(())
    })?;
    Ok(Ok(()))
}

fn prepare(m: &dyn TitleMemory, image: usize, ctx: &mut JobCtx<'_>) -> Result<DepthPass> {
    let phase = usize::try_from(ctx.job.argument)?;
    ensure!(phase != 0, "missing job 82 phase");
    let secondary = m.u16_at(phase.checked_add(0x5e00).context("phase flags")?)? & 0x40 != 0;
    prepare_stage(m, image, ctx, Some((phase, secondary)))
}

/// Main view row 53 (036A18BF). The writer gate is stricter than the
/// shared-bit selection at the material reader. Never initialize on a skip.
pub(super) fn optical(image: usize, ctx: &mut JobCtx<'_>) -> Result<()> {
    use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS};
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "wrong optical title image");
    if !super::optical_constants::enabled(&m)? {
        super::job::log_once("optical-gate", || "MV-08 CS289 water gate off".into());
        return Ok(());
    }
    let key = crate::startup_output::active_frame_generation()?;
    let command = *ctx.segment().context("missing optical segment")?;
    let pass = match prepare_stage(&m, image, ctx, None) {
        Ok(pass) => pass,
        Err(e) => {
            super::job::log_once("optical-inputs", || {
                format!("MV-08 CS289 inputs {key:?}: {e:#}")
            });
            return Ok(());
        }
    };
    super::services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key) && rec.command == command,
            "optical primary changed"
        );
        if let Err(e) = super::depth_processing_access::prepare(rec, image, &pass.endpoints) {
            if !e.is::<super::depth_processing_access::MissingReads>() {
                return Err(e);
            }
            super::job::log_once("optical-missing-reads", || {
                format!("MV-08 CS289 omitted {key:?}: {e:#}")
            });
            return Ok(());
        }
        // SAFETY: active range 70 primary, outside rendering. Leases and
        // sampled/storage transitions are retained by the shared recorder.
        unsafe { pass.prepared.dispatch(rec, pass.groups)? };
        super::depth_processing_access::finish(rec);
        super::job::log_once("optical-written", || {
            format!("MV-08 CS289 recorded {:?} {key:?}", pass.groups)
        });
        Ok(())
    })
}

fn optical_signature() -> crate::startup_sv_pixel_binding::binder::CompSignature {
    use crate::startup_sv_pixel_binding::binder::{CompHint, CompSignature};
    let mut hints = vec![CompHint {
        stage: vk::ShaderStageFlags::COMPUTE.as_raw(),
        path: ResourcePath::user(2, 0x50).key(),
        comp: Comp::Uint,
        storage: Some(vk::Format::R8_UINT),
    }];
    // 008C/0098 load B12, 0228 loads B395. Both are R16_UINT on the
    // active water path. Verify the resolved format before dispatch.
    for offset in [0xd00, 0xfe0] {
        hints.push(CompHint {
            stage: vk::ShaderStageFlags::COMPUTE.as_raw(),
            path: ResourcePath::user(0, offset).key(),
            comp: Comp::Uint,
            storage: None,
        });
    }
    CompSignature(hints)
}

fn prepare_stage(
    m: &dyn TitleMemory,
    image: usize,
    ctx: &mut JobCtx<'_>,
    job82: Option<(usize, bool)>,
) -> Result<DepthPass> {
    let optical = job82.is_none();
    let secondary = job82.is_some_and(|(_, secondary)| secondary);
    let (variation, ordinal, stage) = if optical { (14, 23, 289) } else { (5, 14, 280) };
    let (constants, groups) = if optical {
        super::optical_constants::pack(m)?
    } else {
        depth_processing_constants::pack(m)?
    };
    let owner = crate::startup_deferred_tiled::deferred_tiled(image)?
        .context("missing deferred tiled declaration")?;
    let selector = usize::from(owner.selectors()[1]);
    let db = crate::startup_post_services::effect_readiness("deferred_tiled")?;
    let effect = db
        .effect("deferred_tiled")
        .context("missing tiled effect")?;
    let pass = effect
        .pass(selector, variation)
        .context("depth processing variation")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("non-compute depth processing")
    };
    ensure!(
        selector == 1
            && effect.ordinal == 44
            && pass.ordinal == ordinal
            && (id.family, id.ordinal) == (5, stage),
        "unexpected depth selection"
    );
    let (_, enabled) = vk_device::try_shader_device().context("missing depth device")?;
    let signature = if optical {
        optical_signature()
    } else {
        Default::default()
    };
    let code = tiled::lower_pass_for(
        &db,
        TiledPass::Classification(variation as u8),
        enabled,
        &signature,
    )?;
    let [shader] = code.as_slice() else {
        bail!("expected one depth shader")
    };
    let mut semantics = std::collections::BTreeMap::new();
    let link = slots::link_compute_stage(&db, effect, "deferred_tiled", id, &mut |class, hash| {
        let id = slots::engine_semantic_id(image, class, hash);
        if id != 0 {
            semantics.insert((class, id >> 2), hash);
        }
        id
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
    let mut writes = Vec::new();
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
            if let Some(hash) = semantics.get(&(slots::semantic_class(k.table), k.slot)) {
                detail.push_str(&format!(" hash={hash:08x}"));
            }
            let matches = |va| -> Result<bool> {
                let id = semantic(va)?;
                Ok(id != 0 && usize::from(id >> 2) == slot)
            };
            if k.table == Table::F && matches(0x0B3E_FAC8)? {
                return super::water_ocean_resources::constants(&constants);
            }
            let mut selected = None;
            let hash = semantics
                .get(&(slots::semantic_class(k.table), k.slot))
                .copied();
            let inherited = domain.and_then(|t| t.get(class, slot));
            if optical
                && k.table == Table::F
                && let (Some(h @ (0xB78C_557C | 0xADED_FF3F)), Some(Bound::Record(p))) =
                    (hash, inherited)
            {
                ensure!(
                    !d.writable && matches!(d.kind, DescKind::StorageBuffer),
                    "CS289 frame block role"
                );
                ensure!(
                    domain.and_then(|t| t.pending_len(class, slot)) == Some(0),
                    "pending CS289 frame block"
                );
                return super::optical_constants::inherited(m, h, k.slot, p.get());
            }
            if matches!(inherited, Some(Bound::Null) | None) {
                if !optical
                    && k.table == Table::F
                    && hash == Some(super::camera::P_KEY)
                    && !d.writable
                    && matches!(d.kind, DescKind::StorageBuffer)
                {
                    ensure!(
                        domain.and_then(|t| t.pending_len(class, slot)).unwrap_or(0) == 0,
                        "pending projection"
                    );
                    let tls = crate::native_geometry::title_mem::guest_tls()
                        .context("missing projection TLS")?;
                    let bytes = super::depth_processing_inputs::projection(
                        m,
                        job82.context("missing depth phase")?.0,
                        tls,
                    )?;
                    return super::water_ocean_resources::constants(&bytes);
                }
                if let Some(h) = hash {
                    if (k.table == Table::B && !d.writable && h != 0x8338_771c)
                        || (k.table == Table::C && d.writable && h == 0x8338_771c)
                    {
                        selected =
                            super::depth_processing_inputs::inherited(m, h)?.map(Bound::record);
                    }
                }
            }
            let mut texture = None;
            let mut output = None;
            if !optical && class == SlotClass::C12 {
                for (id, global) in OUTPUTS {
                    if matches(id)? {
                        detail.push_str(&format!(" source={global:08x}"));
                        selected = Some(Bound::record(m.global_ptr(global)?));
                        output = Some(global);
                    }
                }
            }
            if !optical && k.table == Table::B && matches(0x0B3F_4F7E)? {
                let root = m.global_ptr(0x0B3F_5410)?;
                ensure!(root != 0, "missing weathering source");
                texture = Some(root);
                selected = Some(Bound::record(
                    m.u64_at(
                        root.checked_add(0x28)
                            .context("weathering texture overflow")?,
                    )? as usize,
                ));
            }
            // 036A15D2, 036A1676 and 036A1709 use engine semantic IDs.
            // Resolve native image tokens without interpreting them as guest wrappers.
            let local = if optical && k.table == Table::D && matches(0x0B3E_FAC2)? {
                ensure!(
                    d.writable
                        && d.source == ResourcePath::user(2, 0x50)
                        && hash == Some(0x54c16767)
                        && matches!(
                            d.kind,
                            DescKind::StorageImage {
                                comp: Comp::Uint,
                                ..
                            }
                        ),
                    "CS289 mask semantic"
                );
                let out = super::optical_views::output(m)?;
                let NativeBinding::Image { extent, .. } = &out else {
                    bail!("missing mask image")
                };
                // CS289 +0x004/+0x00c expands s4/s5 into source lanes.
                // +0xb60..b74 stores the mask at s4/s5 themselves.
                ensure!(
                    groups == [extent.width, extent.height, 1],
                    "CS289 mask extent {extent:?} groups {groups:?}"
                );
                Some(out)
            } else if optical
                && k.table == Table::B
                && hash == Some(0x1548_8d3d)
                && matches!(inherited, Some(Bound::Null) | None)
            {
                ensure!(
                    domain.and_then(|t| t.pending_len(class, slot)).unwrap_or(0) == 0,
                    "pending CS289 water index"
                );
                Some(super::optical_views::water_index(m, image, k.slot)?)
            } else if optical && k.table == Table::B && matches(0x0B3E_FA92)? {
                let Bound::NativeSampledImage(get) =
                    super::water_row_resources::scene(19, m.global_ptr(0x0BF1_A470)?)?
                else {
                    bail!("missing scene 19")
                };
                Some(get()?)
            } else if optical && k.table == Table::B && matches(0x0B3E_FA9E)? {
                Some(super::optical_views::depth(m, image)?)
            } else {
                None
            };
            let n = if let Some(local) = local {
                local
            } else {
                ensure!(!optical || !d.writable, "unresolved CS289 output");
                let value = selected
                    .as_ref()
                    .or_else(|| domain.and_then(|t| t.get(class, slot)))
                    .context("no publication")?;
                let word = value.word();
                detail.push_str(&format!("={word:x}"));
                match value {
                    Bound::NativeSampledImage(get) | Bound::NativeBuffer(get) => get()?,
                    Bound::Null
                        if matches!(k.table, Table::A | Table::F)
                            && matches!(d.kind, DescKind::StorageBuffer)
                            && !d.writable =>
                    {
                        ensure!(
                            domain.and_then(|t| t.pending_len(class, slot)) == Some(0),
                            "pending frame source"
                        );
                        let tls = crate::native_geometry::title_mem::guest_tls()
                            .context("missing depth TLS")?;
                        let b = crate::native_geometry::compute_frame_buffer(m, tls, image, *k)?
                            .context("no frame source")?;
                        NativeBinding::Buffer {
                            owner: "depth frame",
                            buffer: b.buffer,
                            offset: b.offset,
                            range: b.range,
                            shader_offset: 0,
                            element_stride: None,
                            format: None,
                            lease: b.lease,
                        }
                    }
                    Bound::Record(_) if d.writable => storage(image, word)?,
                    Bound::Record(_)
                        if k.table == Table::B
                            && matches!(
                                d.kind,
                                DescKind::SampledImage {
                                    dim: ImageDim::D2,
                                    arrayed: false,
                                    ms: false,
                                    ..
                                }
                            ) =>
                    {
                        let index = match hash {
                            Some(0xfe00_aecb) => Some(0),
                            Some(0x819f_baec) => Some(3),
                            _ => None,
                        };
                        let mut frame = None;
                        if let Some(i) = index {
                            let wrapper = m.global_ptr(0x0d6f_abc0 + i * 8)?;
                            if wrapper != 0 {
                                let backing = m.u64_at(
                                    wrapper.checked_add(8).context("frame wrapper overflow")?,
                                )? as usize;
                                detail.push_str(&format!(
                                    " wrapper={wrapper:#x} backing={backing:#x}"
                                ));
                                frame = sv_prim::startup_prim_keyedtarget::sampled_frame_color(
                                    image, backing, wrapper, word, i,
                                )?;
                            }
                        }
                        if let Some(n) = frame {
                            n
                        } else {
                            match chokes::resolve_binding_with_view_type(image, word)? {
                                Some((n, ty)) => {
                                    ensure!(
                                        ty.is_none_or(|t| t == vk::ImageViewType::TYPE_2D),
                                        "unexpected depth sample view {ty:?}"
                                    );
                                    n
                                }
                                None => {
                                    let token = m.u64_at(
                                        word.checked_add(0x18)
                                            .context("depth sample token overflow")?,
                                    )? as usize;
                                    crate::native_geometry::dictionary_image(
                                        texture,
                                        word,
                                        token,
                                        vk::ImageViewType::TYPE_2D,
                                    )?
                                }
                            }
                        }
                    }
                    Bound::Record(_)
                        if k.table == Table::F
                            && domain.and_then(|t| t.pending_len(class, slot)) != Some(0) =>
                    {
                        bail!("pending constants")
                    }
                    _ => water_patch_record::bound(image, value)?,
                }
            };
            detail.push_str(&format!(" {n:?}"));
            if optical
                && [0xd00, 0xfe0]
                    .into_iter()
                    .any(|at| d.source == ResourcePath::user(0, at))
            {
                ensure!(
                    matches!(
                        &n,
                        NativeBinding::Image {
                            format: vk::Format::R16_UINT,
                            ..
                        }
                    ),
                    "CS289 unsigned input {n:?}"
                );
            }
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
                            comp: Comp::Uint,
                        } => {
                            let format = format.context("untyped temporal grid")?;
                            ensure!(
                                hash == Some(0x8338_771c)
                                    && format == vk::Format::R8_UINT
                                    && *element_stride == Some(1),
                                "unexpected CS280 grid {format:?} stride={element_stride:?}"
                            );
                            let v = crate::startup_texel_views::provide(
                                &n,
                                vk::DescriptorType::STORAGE_TEXEL_BUFFER,
                            )?;
                            (
                                Resource::Texel {
                                    view: v.view,
                                    format,
                                    comp: Comp::Uint,
                                    components: 1,
                                    storage: true,
                                },
                                v.lease,
                            )
                        }
                        _ => bail!("unsupported buffer {:?}", d.kind),
                    }
                }
            };
            if let (Some(cell), true, NativeBinding::Image { image, view, range, lease, .. }) = (output, d.writable, &n)
            {
                writes.push(crate::native_lighting::cascade_reveal_live::Cs280Write {
                    cell,
                    hash,
                    image: *image,
                    view: *view,
                    range: *range,
                    lease: lease.clone(),
                });
            }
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
    if optical && !endpoints.iter().any(|(_, write)| *write) {
        errors.push("missing CS289 storage mask".into());
    }
    let mut family = None;
    let pipeline = (|| -> Result<_> {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing depth device")?;
        family = Some(pool.family);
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
        "CS{stage} secondary={secondary} groups={groups:?} errors={errors:?} resolved={report:?}"
    );
    let prepared = pipeline?.prepare_bindings(&[StageBindings {
        bindings: &inputs,
        push: &push,
    }])?;
    prepared.validate_grid(groups)?;
    Ok(DepthPass {
        prepared,
        groups,
        endpoints,
        writes,
        family: family.context("missing depth queue family")?,
    })
}

#[cfg(test)]
#[test]
fn mounted_optical_storage_matches_scene26() -> Result<()> {
    use crate::{
        startup_effect_db::{MountedMember, decode_mode_one},
        startup_effect_readiness::EffectReadiness,
    };
    use std::{
        io::{Read, Seek, SeekFrom},
        sync::Arc,
    };
    let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
        return Ok(());
    };
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0e900dbf];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )?;
    let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, "deferred_tiled")?;
    let code = tiled::lower_pass_for(
        &db,
        TiledPass::Classification(14),
        Default::default(),
        &optical_signature(),
    )?;
    let [cs] = code.as_slice() else {
        bail!("expected CS289 alone")
    };
    let writes: Vec<_> = cs.descriptors.iter().filter(|d| d.writable).collect();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].source, ResourcePath::user(2, 0x50));
    assert_eq!(
        writes[0].kind,
        DescKind::StorageImage {
            dim: ImageDim::D2,
            arrayed: false,
            comp: Comp::Uint
        }
    );
    assert_eq!(writes[0].binding, 17);
    for offset in [0xd00, 0xfe0] {
        let sample = cs
            .descriptors
            .iter()
            .find(|d| d.source == ResourcePath::user(0, offset))
            .context("missing water index")?;
        assert!(
            matches!(
                sample.kind,
                DescKind::SampledImage {
                    comp: Comp::Uint,
                    ..
                }
            ) && !sample.writable
        );
    }
    assert_eq!(cs.push.dwords, 6);
    Ok(())
}
