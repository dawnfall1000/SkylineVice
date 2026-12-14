//! 062FA67D..A7FC. The current mask is filtered into the second mask.
//! CS281 copies each 13th word and ANDs the other twelve with AB20.
use super::record::uploads::LightUploads;
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::services,
    startup_deferred_tiled_vk::{
        Binding, Resource, StageBindings, TiledPass, TiledPipeline, lower_pass_with_features,
    },
    startup_effect_readiness::PassStages,
    startup_native_pass_slots as slots,
    startup_row180_tiled_buffers::acquire,
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{Comp, ResourcePath};

pub(super) fn record(m: &dyn TitleMemory, image: usize, upload: &LightUploads) -> Result<()> {
    let selector = usize::from(m.u8_at(m.global(0xb3efa91))?);
    let db = crate::startup_post_services::effect_readiness("deferred_tiled")?;
    let effect = db
        .effect("deferred_tiled")
        .context("missing tiled declaration")?;
    let pass = effect.pass(selector, 6).context("derived clusters pass")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("derived clusters unavailable")
    };
    ensure!(
        selector == 1 && (id.family, id.ordinal) == (5, 281),
        "unexpected derived clusters {selector} {id:?}"
    );
    let link = slots::link_compute_stage(&db, effect, "deferred_tiled", id, &mut |class, hash| {
        slots::engine_semantic_id(image, class, hash)
    })?;
    let src = acquire(image, 0xb9aab00)?.context("missing tile mask")?;
    let dst = acquire(image, 0xb9aab08)?.context("missing derived mask")?;
    let (count, stride) = dst.geometry();
    ensure!(
        count > 0
            && count % 64 == 0
            && count % 13 == 0
            && stride == 4
            && src.geometry() == dst.geometry()
            && src.buffer() != dst.buffer(),
        "CS281 masks {:?} -> {:?}",
        src.geometry(),
        dst.geometry()
    );
    let (device, enabled) = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing cluster device")?;
        (pool.device.clone(), pool.enabled_shader_features)
    };
    let code = lower_pass_with_features(&db, TiledPass::Classification(6), enabled)?;
    let [shader] = code.as_slice() else {
        bail!("CS281 stage count")
    };
    ensure!(
        shader.workgroup == Some([64, 1, 1]) && shader.descriptors.len() == 3,
        "CS281 interface"
    );
    let mut bindings = Vec::new();
    for (user, at, semantic) in [
        (0, 0x70, 0xc036aa4),
        (2, 0, 0xb3efa98),
        (2, 0x10, 0xb3efab6),
    ] {
        let path = ResourcePath::user(user, at);
        let slot = m.u16_at(m.global(semantic))?;
        let key = link
            .keys()
            .into_iter()
            .find(|k| {
                u32::from(k.dword) * 8 == at
                    && u32::from(link.user[usize::from(k.stage)]) == u32::from(user)
            })
            .context("missing CS281 link")?;
        let write = at == 0x10;
        ensure!(
            slot != 0
                && key.slot == slot >> 2
                && slots::semantic_class(key.table) == u8::from(write),
            "CS281 {path:?} expected {semantic:x} id={slot:x}, got {:?} {}",
            key.table,
            key.slot
        );
        let d = shader
            .descriptors
            .iter()
            .find(|d| d.source == path && d.writable == write)
            .context("CS281 mask reflection")?;
        if at == 0 {
            bindings.push(upload.cluster_flags(&device, d)?);
        } else {
            let owner = if write { &dst } else { &src };
            bindings.push(Binding {
                source: path,
                binding: d.binding,
                lease: owner.clone(),
                resource: Resource::Texel {
                    view: owner.texel(),
                    format: vk::Format::R32_UINT,
                    components: 1,
                    comp: Comp::Uint,
                    storage: write,
                },
            });
        }
    }
    let mut push = vec![0; shader.push.dwords as usize];
    for field in &shader.push.fields {
        if field.name == "user" {
            continue;
        }
        ensure!(
            field.dwords == 1 && field.name.starts_with("buffer_stride_"),
            "CS281 push {field:?}"
        );
        push[field.at as usize] = 4;
    }
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing renderer")?;
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &code,
            None,
        )?
    };
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    let groups = [count / 64, 1, 1];
    services::with_job_recording(&mut |rec| {
        prepared.validate_dispatch(rec, groups)?;
        (rec.retain)(prepared.clone())?;
        let command = rec.command;
        let barrier = |from, to, src_access, dst_access| {
            let dependency = [vk::MemoryBarrier2::default()
                .src_stage_mask(from)
                .dst_stage_mask(to)
                .src_access_mask(src_access)
                .dst_access_mask(dst_access)];
            unsafe {
                device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().memory_barriers(&dependency),
                );
            }
        };
        use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
        barrier(
            S::ALL_COMMANDS | S::HOST,
            S::COMPUTE_SHADER,
            A::MEMORY_WRITE | A::HOST_WRITE,
            A::SHADER_SAMPLED_READ | A::SHADER_STORAGE_WRITE,
        );
        unsafe { prepared.dispatch(rec, groups)? };
        barrier(
            S::COMPUTE_SHADER,
            S::ALL_COMMANDS,
            A::SHADER_STORAGE_WRITE,
            A::MEMORY_READ | A::MEMORY_WRITE,
        );
        Ok(())
    })?;
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 CS281 derived masks recorded groups={groups:?}"
    ));
    Ok(())
}
