//! 062F7E99..822A prepares tile depth and both proxy output planes.
use super::{depth_processing, depth_processing_access, services, water_placement};
use crate::{
    native_geometry::title_mem::TitleMemory,
    sched::row252_placement::ViewRole,
    startup_deferred_tiled_vk::{Binding, StageBindings, TiledPipeline},
    startup_effect_readiness::PassStages,
    startup_native_pass_slots as slots,
    startup_reader_chokes::NativeBinding,
    startup_sv_pixel_binding, vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{Comp, DescKind, ResourcePath};

fn acquire(m: &dyn TitleMemory, image: usize, cell: u32) -> Result<NativeBinding> {
    let object = m.global_ptr(cell)?;
    ensure!(object != 0, "missing tile object {cell:x}");
    if cell == 0xbf1a470 {
        // The scene owner publishes a primary token here, not a guest wrapper.
        let sv_prim::bind_tables::Bound::NativeSampledImage(get) =
            super::water_row_resources::scene(19, object)? else { bail!("scene 19 primary") };
        return get();
    }
    let backing = m.u64_at(object + 8)? as usize;
    water_placement::placed_binding(image, backing, object, ViewRole::Storage, 70)
}

pub(crate) fn record(m: &dyn TitleMemory, image: usize, extent: vk::Extent2D) -> Result<NativeBinding> {
    let selector = usize::from(m.u8_at(m.global(0xb9aaaf3))?);
    let db = crate::startup_post_services::effect_readiness("tiled_lighting")?;
    let effect = db
        .effect("tiled_lighting")
        .context("missing tiled_lighting")?;
    let pass = effect
        .pass(selector, 0)
        .with_context(|| format!("missing clustering selector {selector}"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("clustering selector {selector} is not ready")
    };
    ensure!(
        selector == 2 && (id.family, id.ordinal) == (5, 2712),
        "unexpected clustering {selector} {id:?}"
    );
    let link = slots::link_compute_stage(&db, effect, "tiled_lighting", id, &mut |class, hash| {
        slots::engine_semantic_id(image, class, hash)
    })?;
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    let mut inputs = Vec::new();
    let mut errors = Vec::new();
    for (semantic, cell) in [
        (0xb9aaa48, 0xbf1a470),
        (0xb9aaaa4, 0xb9aab78),
        (0xb9aaaa6, 0xb9aab18),
        (0xb9aaaa0, 0xb9aab80),
    ] {
        let result = (|| -> Result<_> {
            let slot = m.u16_at(m.global(semantic))?;
            ensure!(slot != 0, "missing semantic {semantic:x}");
            let key = link
                .keys()
                .into_iter()
                .find(|k| {
                    k.slot == slot >> 2
                        && slots::semantic_class(k.table) == if cell == 0xbf1a470 { 0 } else { 1 }
                })
                .with_context(|| format!("unlinked semantic {semantic:x} id={slot:x}"))?;
            let path = ResourcePath::user(
                link.user[usize::from(key.stage)].into(),
                u32::from(key.dword) * 8,
            );
            let n = acquire(m, image, cell)?;
            let NativeBinding::Image { format, .. } = &n else {
                bail!("cluster buffer")
            };
            // Component type and typed storage format follow the bound native view (AA3b
            // helpers): the cluster mask is R8_UINT, the cluster lists R32_UINT.
            let comp = crate::startup_sv_pixel_binding::binder::format_component(*format);
            if comp != Comp::Float {
                hints.comp_hints.insert(path.key(), comp);
                if cell != 0xbf1a470 {
                    if let Some(storage) = crate::startup_sv_pixel_binding::binder::storage_image_format(*format) {
                        hints.storage_formats.insert(path.key(), storage);
                    }
                }
            }
            Ok((path, n, cell))
        })();
        match result {
            Ok(v) => inputs.push(v),
            Err(e) => errors.push(format!("{cell:x} {e:#}")),
        }
    }
    ensure!(errors.is_empty(), "CS2712 inputs {errors:?}");
    let (_, enabled) = vk_device::try_shader_device().context("missing cluster device")?;
    let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
    let shader = startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &Default::default(),
        &hints,
        enabled,
    )?;
    ensure!(
        shader.workgroup == Some([8, 8, 1]) && shader.push.fields.iter().all(|f| f.name == "user"),
        "CS2712 geometry or scalars"
    );
    let mut endpoints = Vec::new();
    let mut bindings = Vec::new();
    let mut scene19 = None;
    for d in &shader.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let (path, n, cell) = inputs
            .iter()
            .find(|(p, _, _)| *p == d.source)
            .context("unbound CS2712 input")?;
        ensure!(
            d.writable == (*cell != 0xbf1a470),
            "CS2712 direction {cell:x}"
        );
        let NativeBinding::Image {
            lease,
            extent: shape,
            range,
            ..
        } = n
        else {
            bail!("expected image")
        };
        if d.writable {
            ensure!(
                (shape.width >> range.base_mip_level).max(1) == extent.width
                    && (shape.height >> range.base_mip_level).max(1) == extent.height,
                "CS2712 output {cell:x} {shape:?} expected {extent:?}"
            );
        } else {
            // 062F7FD1 publishes BF1A470 via B9AAA48. CS124 inherits
            // this sampled scene19 view, including its original lease.
            scene19 = Some(n);
        }
        let resource = depth_processing::image_resource(n, &d.kind)?;
        bindings.push(Binding {
            source: path.clone(),
            binding: d.binding,
            lease: lease.clone(),
            resource,
        });
        endpoints.push((n.clone(), d.writable));
    }
    ensure!(bindings.len() == 4, "CS2712 descriptor count");
    let scene19 = scene19.context("CS2712 missing BF1A470 sampled input")?;
    let push = vec![0; shader.push.dwords as usize];
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("cluster renderer")?;
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[shader],
            None,
        )?
    };
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    let groups = [extent.width.div_ceil(8), extent.height.div_ceil(8), 1];
    services::with_job_recording(&mut |rec| {
        prepared.validate_dispatch(rec, groups)?;
        depth_processing_access::prepare(rec, image, &endpoints)?;
        // The active primary owns all four views through this dispatch.
        unsafe { prepared.dispatch(rec, groups)? };
        depth_processing_access::finish(rec);
        Ok(())
    })?;
    sv_core::startup_guard_log::log_now(&format!("MV-08 CS2712 recorded {groups:?}"));
    Ok(scene19.clone())
}
