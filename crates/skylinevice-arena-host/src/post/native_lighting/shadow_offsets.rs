//! 062FA8CF..062FABC6. CS279 turns the proxy bounds into shadow offsets.
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::services,
    startup_deferred_tiled_vk::{
        Binding, Resource, StageBindings, TiledPass, TiledPipeline, lower_pass_with_features,
    },
    startup_effect_readiness::PassStages,
    startup_row180_mode2_buffers::acquire,
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, AccessFlags2 as A, PipelineStageFlags2 as S};
use sv_shader::{BindingDetail, DescKind, PushLayout, ResourcePath};

const CAPACITY: u32 = 384;
const STRIDE: u32 = 8;

fn pack(layout: &PushLayout, bindings: [u32; 2], scalars: [u32; 3]) -> Result<Vec<u32>> {
    ensure!(scalars[0] <= CAPACITY, "CS279 slot count {}", scalars[0]);
    let user = layout.field("user").context("missing CS279 user SGPRs")?;
    ensure!(
        user.at == 0 && user.dwords >= 7 && user.dwords <= layout.dwords,
        "CS279 user layout {user:?}"
    );
    let mut push = vec![0; layout.dwords as usize];
    // Two pointer pairs are replaced by native bindings. PC20 reads s4,
    // PC04/08 read the raw words in s5 and s6.
    push[4..7].copy_from_slice(&scalars);
    let mut seen = [false; 2];
    for field in &layout.fields {
        if std::ptr::eq(field, user) {
            continue;
        }
        let index = bindings
            .iter()
            .position(|b| field.name == format!("buffer_stride_{b}"))
            .with_context(|| format!("unknown CS279 push {field:?}"))?;
        ensure!(
            !seen[index]
                && field.dwords == 1
                && field.at >= user.dwords
                && field.at < layout.dwords
                && push[field.at as usize] == 0,
            "invalid CS279 stride {field:?}"
        );
        seen[index] = true;
        push[field.at as usize] = STRIDE;
    }
    Ok(push)
}

fn barrier(
    info: vk::DescriptorBufferInfo,
    from: S,
    src: A,
    to: S,
    dst: A,
) -> vk::BufferMemoryBarrier2<'static> {
    vk::BufferMemoryBarrier2::default()
        .buffer(info.buffer)
        .offset(info.offset)
        .size(info.range)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(from)
        .src_access_mask(src)
        .dst_stage_mask(to)
        .dst_access_mask(dst)
}

pub(super) fn record(m: &dyn TitleMemory, image: usize, slots: u32) -> Result<()> {
    let bank = m.u32_at(m.global(0xb9aae58))?;
    ensure!(bank == 0, "unowned CS279 shadow bank {bank}");
    let selector = usize::from(m.u8_at(m.global(0xb3efa91))?);
    let db = crate::startup_post_services::effect_readiness("deferred_tiled")?;
    let pass = db
        .effect("deferred_tiled")
        .context("missing tiled declaration")?
        .pass(selector, 4)
        .context("missing shadow offsets pass")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("shadow offsets unavailable")
    };
    ensure!(
        selector == 1 && (id.family, id.ordinal) == (5, 279),
        "unexpected shadow offsets {selector} {id:?}"
    );

    let bounds = acquire(image, 0xb9aad20)?.context("missing shadow bounds")?;
    let offsets = acquire(image, 0xb9aad50)?.context("missing shadow offsets")?;
    let src = bounds.binding();
    let dst = offsets.binding();
    ensure!(
        bounds.geometry() == (CAPACITY, STRIDE)
            && offsets.geometry() == (CAPACITY, STRIDE)
            && src.buffer != dst.buffer
            && src.range == u64::from(CAPACITY * STRIDE)
            && dst.range == src.range,
        "CS279 bounds {:?} -> offsets {:?}",
        bounds.geometry(),
        offsets.geometry()
    );
    let enabled = vk_device::lock_renderer_pool()?
        .as_ref()
        .context("missing shadow offsets device")?
        .enabled_shader_features;
    let code = lower_pass_with_features(&db, TiledPass::Classification(4), enabled)?;
    let [shader] = code.as_slice() else {
        bail!("CS279 stage count")
    };
    ensure!(
        shader.workgroup.is_some_and(|size| !size.contains(&0)) && shader.descriptors.len() == 2,
        "CS279 compute interface"
    );
    // PC30 reads bounds. PC7C/9C store offsets.
    let mut bindings = Vec::with_capacity(2);
    for (at, writable, owner) in [(0, false, bounds), (0x10, true, offsets)] {
        let source = ResourcePath::user(2, at);
        let d = shader
            .descriptors
            .iter()
            .find(|d| {
                d.source == source
                    && d.kind == DescKind::StorageBuffer
                    && d.detail == BindingDetail::Single
                    && d.writable == writable
            })
            .with_context(|| format!("CS279 storage reflection {source:?}"))?;
        bindings.push(Binding {
            source,
            binding: d.binding,
            resource: Resource::Buffer(owner.binding()),
            lease: owner,
        });
    }
    let push = pack(
        &shader.push,
        [bindings[0].binding, bindings[1].binding],
        [
            slots,
            m.u32_at(m.global(0xa913744))?,
            m.u32_at(m.global(0xa913748))?,
        ],
    )?;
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
    let groups = [1, 1, 1];
    services::with_job_recording(&mut |rec| {
        prepared.validate_dispatch(rec, groups)?;
        let before = [
            barrier(
                src,
                S::ALL_COMMANDS,
                A::MEMORY_WRITE,
                S::COMPUTE_SHADER,
                A::SHADER_STORAGE_READ,
            ),
            barrier(
                dst,
                S::ALL_COMMANDS,
                A::MEMORY_WRITE,
                S::COMPUTE_SHADER,
                A::SHADER_STORAGE_WRITE,
            ),
        ];
        let after = [barrier(
            dst,
            S::COMPUTE_SHADER,
            A::SHADER_STORAGE_WRITE,
            S::ALL_COMMANDS,
            A::MEMORY_READ | A::MEMORY_WRITE,
        )];
        // Same-queue job outside rendering. dispatch retains both exact buffer
        // leases and the prepared descriptor sets through frame retirement.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&before),
            );
            prepared.dispatch(rec, groups)?;
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&after),
            );
        }
        Ok(())
    })?;
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 CS279 shadow offsets recorded slots={slots}"
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_shader::PushField;

    fn layout() -> PushLayout {
        PushLayout {
            dwords: 10,
            fields: vec![
                PushField {
                    name: "user".into(),
                    at: 0,
                    dwords: 8,
                },
                PushField {
                    name: "buffer_stride_3".into(),
                    at: 9,
                    dwords: 1,
                },
                PushField {
                    name: "buffer_stride_1".into(),
                    at: 8,
                    dwords: 1,
                },
            ],
        }
    }

    #[test]
    fn packs_raw_words_after_both_pointers_and_reflected_strides() {
        let words = pack(&layout(), [3, 1], [384, 0x80000000, 0x7fc01234]).unwrap();
        assert_eq!(words, [0, 0, 0, 0, 384, 0x80000000, 0x7fc01234, 0, 8, 8]);
    }

    #[test]
    fn rejects_overflow_and_ambiguous_push_fields() {
        let mut l = layout();
        assert!(pack(&l, [3, 1], [385, 0, 0]).is_err());
        assert!(pack(&l, [2, 1], [0; 3]).is_err());
        l.fields[0].dwords = 6;
        assert!(pack(&l, [3, 1], [0; 3]).is_err());
        l.fields[0].dwords = 8;
        for at in [6, 8, 10] {
            l.fields[1].at = at;
            assert!(pack(&l, [3, 1], [0; 3]).is_err());
        }
    }
}
