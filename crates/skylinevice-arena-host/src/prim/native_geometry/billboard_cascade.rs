//! 06349DF5 selects the first variation. 06349F14 applies its fixed
//! changes for this draw, restoring inherited controls on the next bind.
use super::*;
#[path = "billboard_bank.rs"]
mod bank;
#[path = "billboard_draw.rs"]
mod draw;
use crate::native_geometry::world_material::{FixedChanges, FixedState};
use crate::startup_native_pass_slots::link_graphics_pass;
use crate::startup_output::startup_row180_billboard_readers::caster_effect;
pub(crate) use draw::record;
use draws::{DescriptorResource, DescriptorWrite};

pub(super) struct Pair {
    _ready: Arc<EffectReadiness>,
    stages: Vec<binder::LoweredStage>,
}

fn lower(
    ready: &Arc<EffectReadiness>,
    pass: &PassStages,
    enabled: EnabledShaderFeatures,
) -> Result<Pair> {
    use crate::startup_sv_pixel_binding::lower_stage;
    use sv_shader::fxdb::pass_stage_input;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = *pass
    else {
        bail!("expected billboard graphics pair")
    };
    // 002F4EF0 tests bits 56..57 of the vertex metadata before
    // selecting the meshlet shell. This owner records classic indexed draws.
    let metadata = &ready.catalog().bytes()[ready
        .stage(vertex)
        .context("billboard vertex")?
        .metadata
        .clone()];
    ensure!(
        metadata.get(15).is_some_and(|byte| byte & 3 != 3),
        "billboard vertex requests mesh draw mode"
    );
    let v = pass_stage_input(ready, pass, vertex)?;
    let p = pass_stage_input(ready, pass, pixel)?;
    ensure!(
        !sv_shader::ngg::is_fast_launch(&v),
        "unsupported fast-launch billboard"
    );
    let defaults = sv_shader::Options::default();
    let (vs, ps) = lower_stage(&p, &defaults, enabled, |pixel, opts| {
        sv_shader::lower_graphics_pair(&v, pixel, &defaults, opts)
    })?;
    let mut stages = Vec::new();
    for (id, flags, shader) in [
        (vertex, vk::ShaderStageFlags::VERTEX, vs),
        (pixel, vk::ShaderStageFlags::FRAGMENT, ps),
    ] {
        let reflection = &ready
            .stage(id)
            .and_then(|s| s.program.as_ref())
            .context("billboard reflection")?
            .reflection;
        stages.push(binder::LoweredStage {
            flags,
            lowered: Arc::new(shader),
            user_end: reflection.user_data_dwords.end,
            vertex_tables: [8usize, 10]
                .iter()
                .filter_map(|&i| reflection.direct_user_dwords[i])
                .collect(),
        });
    }
    binder::check_vertex_inputs(&stages, &[])?;
    Ok(Pair {
        _ready: ready.clone(),
        stages,
    })
}

pub(crate) struct Prepared {
    frame: sv_frame::FrameGeneration,
    shell: usize,
    pub(crate) errors: Vec<String>,
    pub(crate) pipeline: Arc<SvPipeline>,
    pub(crate) plan: BindPlan,
    pub(crate) writes: Vec<DescriptorWrite>,
    pub(crate) push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
}

pub(crate) fn prepare(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    camera: Option<&crate::native_mainview::job::DepthProjection>,
    wind_key: u64,
    image: usize,
    selector: u8,
    inherited: FixedState,
    target: &(u64, NativeBinding),
    m: &dyn TitleMemory,
    tls: usize,
    source: usize,
    variant: bool,
    slice: i32,
    texture: usize,
    constants: Option<[u8; 68]>,
) -> Result<Prepared> {
    const NAME: &str = "billboard_nobump";
    let ready = caster_effect(image)?;
    let entry = ready.effect(NAME).context("missing billboard effect")?;
    let technique = usize::from(selector);
    let pass = entry
        .pass(technique, 0)
        .context("missing billboard cascade pass")?;
    let row: &[u8; 24] = ready.catalog().bytes()[pass.record.clone()].try_into()?;
    let changes = FixedChanges::of_row(row);
    let (device, enabled) = {
        let pool = vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("missing billboard device")?;
        (pool.device.clone(), pool.enabled_shader_features)
    };
    let key = ProgramKey {
        image,
        device: device.handle(),
        readiness: Arc::as_ptr(&ready) as usize,
        effect: entry.ordinal,
        technique,
        variation: 0,
        selection: mesh_draw::Selection::Direct,
        comps: Default::default(),
    };
    let cached = CACHE
        .lock()
        .ok()
        .context("billboard cache poisoned")?
        .billboard
        .get(&key)
        .cloned();
    let program = if let Some(cached) = cached {
        cached
    } else {
        let pair = Arc::new(lower(&ready, &pass.stages, enabled)?);
        CACHE
            .lock()
            .ok()
            .context("billboard cache poisoned")?
            .billboard
            .entry(key.clone())
            .or_insert(pair)
            .clone()
    };
    let link = link_graphics_pass(&ready, entry, NAME, pass.ordinal, &mut |class, hash| {
        engine_semantic_id(image, class, hash)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let stages: Vec<_> = program.stages.iter().map(|s| s.program()).collect();
    let mut plan = binder::plan_with_inline(&user, &link.keys(), &stages)?;
    ensure!(
        link.misses.is_empty(),
        "billboard semantic misses {:?}",
        link.misses
    );
    ensure!(
        matches!(pass.stages,PassStages::Graphics {vertex,fragment:Some(pixel),..} if matches!((vertex.family,vertex.ordinal,pixel.family,pixel.ordinal), (0,17,1,20) | (0,15,1,19))),
        "unsupported billboard resources"
    );
    let limits = vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: physical device belongs to this live instance.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    let mut constants = constants.context("missing billboard constants")?;
    let banks = bank::prepare(m, image, &mut plan, &limits, texture, &mut constants);
    let mut writes = Vec::new();
    let mut errors = Vec::new();
    let mut values = HashMap::new();
    let vs = vk::ShaderStageFlags::VERTEX;
    let stage = plan.stage(vs)?;
    let mut claims = Vec::new();
    for (name, at) in &stage.strides {
        let local = name
            .strip_prefix("buffer_stride_")
            .context("unknown stride")?
            .parse::<u32>()?;
        let &(_, binding) = stage
            .remap
            .iter()
            .find(|(i, _)| *i == local)
            .context("billboard remap")?;
        let b = plan
            .bindings
            .get(binding as usize)
            .context("missing billboard binding")?;
        match crate::native_geometry::depth_lists::billboard_stride(
            m, image, tls, source, slice, b, &limits,
        ) {
            Ok((write, stride)) => {
                values.insert((vs, *at as u16), stride);
                writes.push(write);
                claims.push((vs,format!("push stride {name} (1 dword at {at}): only its typed buffer owner supplies it")));
            }
            Err(e) => errors.push(format!("stream {local} {:?} {e:#}", b.slot)),
        }
    }
    match banks {
        Ok(w) => writes.extend(w),
        Err(e) => errors.push(format!("banks {e:#}")),
    }
    ensure!(errors.is_empty(), "billboard bindings {errors:?}");
    let push = plan.push_billboard(&writes, |flags, at| values.get(&(flags, at)).copied())?;
    for claim in claims {
        let n = plan
            .owner_claims
            .iter()
            .position(|v| *v == claim)
            .context("missing billboard stride claim")?;
        plan.owner_claims.remove(n);
    }
    let id = m.u16_at(m.global(0x0bf2_b146))?;
    ensure!(id != 0, "billboard constants semantic");
    let mut uploaded = false;
    for b in &plan.bindings {
        if b.slot
            .is_some_and(|k| k.table == Table::F && k.slot == id >> 2)
        {
            ensure!(
                b.ty == vk::DescriptorType::STORAGE_BUFFER,
                "billboard constants type"
            );
            writes.push(DescriptorWrite {
                set: 0,
                binding: b.binding,
                ty: b.ty,
                sampler: vk::Sampler::null(),
                resource: DescriptorResource::Buffer(proxy_bank::metadata(
                    image, &constants, &limits,
                )?),
            });
            uploaded = true;
        }
    }
    ensure!(uploaded, "no billboard constants slot {}", id >> 2);
    // 0634A251..A2AA selects the same unit shell in both draw routes.
    // 002F4EF0 reads its +8 vertex root and count * packed stride.
    let shell = m.global_ptr(if variant { 0x0bf2_b008 } else { 0x0bf2_b000 })?;
    ensure!(shell != 0, "missing billboard unit geometry");
    let vertex = m.u64_at(shell.checked_add(8).context("billboard shell overflow")?)? as usize;
    ensure!(
        vertex != 0 && vertex.checked_add(16).is_some(),
        "invalid billboard vertex root"
    );
    let bytes = u64::from(m.u32_at(vertex + 8)?) * u64::from(m.u16_at(vertex + 12)? & 0xfff);
    ensure!(bytes != 0, "empty billboard vertex root");
    let inline = plan.bind_inline_buffers(|b, dword| {
        ensure!(
            b.stages == vs && user.inline_element(dword) == Some((0, 0)),
            "unexpected billboard inline range {dword}"
        );
        let slice = inline_vertex::acquire(image, vertex, bytes)?;
        inline_vertex::check_descriptor(&slice, b.ty, &limits)?;
        Ok(slice)
    })?;
    ensure!(
        inline.len() == 1,
        "unexpected billboard vertex binding count"
    );
    writes.extend(inline);
    plan.set_title_image(image)?;
    // SAFETY: executing title image and live interner, same list state as the component pass.
    let state = unsafe {
        state::interner_state_from_ids(
            image,
            changes
                .color
                .or(inherited.color)
                .context("billboard color")?,
            changes
                .depth
                .or(inherited.depth)
                .context("billboard depth")?,
            changes
                .raster
                .or(inherited.raster)
                .context("billboard raster")?,
            u64::MAX,
            changes
                .stencil
                .or(inherited.stencil)
                .context("billboard reference")?,
            [1f32.to_bits(); 4],
        )?
    };
    let targets = cascade_targets(std::slice::from_ref(target))?;
    let (attach, _, _) = attachment_info(&targets)?;
    let mut state = state;
    state.depth_key = cascade_depth_key(state.depth_key, attach.depth, attach.stencil);
    let key = PipelineKey {
        program: key,
        state,
        attach,
        layout: binder::signature(&plan),
    };
    let pipeline = build_cached(&device, key, |fixed| {
        // SAFETY: the pair and layout are from the same mounted variation and live device.
        unsafe { binder::build_graphics(&device, &plan, &program.stages, fixed, enabled) }
    })?;
    let errors = crate::native_geometry::depth_lists::billboard_inputs(
        ctx,
        camera.context("missing billboard camera")?.frame,
        m,
        image,
        wind_key,
        &plan,
        &stages,
        &mut writes,
        &limits,
    );
    Ok(Prepared {
        frame: camera.context("missing camera")?.frame,
        shell,
        errors,
        pipeline,
        plan,
        writes,
        push,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom};
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

    #[test]
    fn mounted_billboard_cascade_pairs() -> Result<()> {
        if std::env::var_os("SKYLINEVICE_SHADERS_RPF").is_none_or(|s| s.is_empty()) {
            eprintln!("billboard fixture skipped without SKYLINEVICE_SHADERS_RPF");
            return Ok(());
        }
        let mut file = sv_core::dump::open_shaders_rpf()?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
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
        let name = "billboard_nobump";
        let ready = Arc::new(EffectReadiness::build_for_effect(
            Arc::new(catalog),
            false,
            name,
        )?);
        let entry = ready.effect(name).context("missing billboard effect")?;
        let mut errors = Vec::new();
        for (technique, vs, ps) in [(21, 14, 19), (22, 15, 19), (23, 16, 20), (24, 17, 20)] {
            let pass = entry.pass(technique, 0).context("missing billboard pass")?;
            ensure!(
                matches!(pass.stages,PassStages::Graphics {vertex,fragment:Some(pixel),..} if (vertex.family,vertex.ordinal,pixel.family,pixel.ordinal)==(0,vs,1,ps)),
                "billboard pair changed"
            );
            match lower(&ready, &pass.stages, EnabledShaderFeatures::default()) {
                Ok(pair) => {
                    for stage in pair.stages {
                        let report =
                            sv_shader::harness::spvcheck::check_module(&stage.lowered.spirv);
                        if !report.ok() {
                            errors.push(format!(
                                "{technique} {:?}: {:?}",
                                stage.flags, report.errors
                            ));
                        }
                    }
                }
                Err(e) => errors.push(format!("{technique}: {e:#}")),
            }
        }
        ensure!(errors.is_empty(), "billboard pair failures {errors:?}");
        Ok(())
    }
}
