//! 062CE2A4 calls 062CDE90 even on an empty patch list. The reset at
//! 062CE124 is one dispatch group, independent of the patch builder count.
use crate::{
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_reader_chokes::{Lease, Recording},
    startup_reader_draws::Table,
    vk_device::{self, EnabledShaderFeatures},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Weak};
use sv_shader::{BindingDetail, DescKind, Lowered, ResourcePath, Stage};

const EFFECT: &str = "water_micro_geom_renderer";
const GROUPS: [u32; 3] = [1, 1, 1];

pub(super) fn lower(db: &EffectReadiness, enabled: EnabledShaderFeatures) -> Result<Lowered> {
    let effect = db
        .effect(EFFECT)
        .context("missing mounted water patch effect")?;
    let selector = effect
        .techniques
        .first()
        .context("missing water patch selector 0")?;
    let name = &db.catalog().bytes()[selector.name.clone()];
    ensure!(
        effect.ordinal == 850
            && selector.ordinal == 0
            && name.eq_ignore_ascii_case(b"WMG_ClearPatches"),
        "water patch reset selector changed to {:?}",
        String::from_utf8_lossy(name)
    );
    let pass = effect.pass(0, 0).context("missing patch reset pass")?;
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("patch reset pass is not compute");
    };
    ensure!(
        (id.family, id.ordinal) == (5, 2902),
        "unexpected patch reset stage {id:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let hash = sv_shader::fnv1a64(input.code);
    ensure!(
        hash == 0xbf1c_c56c_0336_ffcc,
        "CS2902 code changed {hash:016x}"
    );
    let shader = crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
        db,
        &pass.stages,
        id,
        enabled,
    )?;
    ensure!(
        shader.stage == Stage::Compute
            && (shader.key.family, shader.key.ordinal) == (5, 2902)
            && shader.descriptors.len() == 2
            && !shader.requires_explicit_gather_lod(),
        "unexpected CS2902 lowering {:?} descriptors={:?}",
        shader.key,
        shader.descriptors
    );
    ensure!(
        shader.push.dwords == u32::from(input.user_sgprs)
            && matches!(shader.push.fields.as_slice(), [f] if f.name == "user" && f.at == 0 && f.dwords == shader.push.dwords),
        "unexpected CS2902 push layout {:?}",
        shader.push
    );

    // 0299E6DF/6F5 publish B3D39B2/B3D39B4. Link only these two
    // semantics, ignoring unrelated fields in the shared effect metadata.
    let link = crate::startup_native_pass_slots::link_compute_stage(
        db,
        effect,
        EFFECT,
        id,
        &mut |class, hash| match (class, hash) {
            (1, 0x044b_1e76) => 4,
            (1, 0xa3f1_c5d6) => 8,
            _ => 0,
        },
    )?;
    let keys = link.keys();
    for (i, d) in shader.descriptors.iter().enumerate() {
        ensure!(
            d.set == 0
                && d.binding == i as u32
                && d.kind == DescKind::StorageBuffer
                && d.detail == BindingDetail::Single
                && d.writable
                && d.source == ResourcePath::user(2, 16 * i as u32),
            "unexpected CS2902 reset descriptor {d:?}"
        );
        ensure!(
            keys.iter().any(|k| k.table == Table::C
                && usize::from(k.slot) == i + 1
                && usize::from(k.dword) == i * 2
                && link.user[usize::from(k.stage)] == 2),
            "missing CS2902 reset semantic {i}"
        );
    }
    Ok(shader)
}

// Recorded bindings own the pipeline. Never extend the device or catalog
// lifetime from this reuse index.
struct Cache {
    device: vk::Device,
    db: Weak<EffectReadiness>,
    pipeline: Weak<TiledPipeline>,
}

fn pipeline() -> Result<Arc<TiledPipeline>> {
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    let db = crate::startup_post_services::effect_readiness(EFFECT)?;
    let (device, enabled) = vk_device::try_shader_device().context("missing patch reset device")?;
    if let Some(p) = CACHE
        .lock()
        .ok()
        .context("patch reset cache poisoned")?
        .as_ref()
        .filter(|c| c.device == device && c.db.ptr_eq(&Arc::downgrade(&db)))
        .and_then(|c| c.pipeline.upgrade())
    {
        return Ok(p);
    }
    let code = lower(&db, enabled)?;
    let pipeline = {
        let pool = vk_device::lock_renderer_pool()?;
        let pool = pool
            .as_ref()
            .context("patch reset device retired during lowering")?;
        ensure!(
            pool.device.handle() == device,
            "patch reset device changed during lowering"
        );
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[code],
            None,
        )?
    };
    *CACHE.lock().ok().context("patch reset cache poisoned")? = Some(Cache {
        device,
        db: Arc::downgrade(&db),
        pipeline: Arc::downgrade(&pipeline),
    });
    Ok(pipeline)
}

/// # Safety
/// Caller owns the active primary outside rendering and has synchronized
/// the two writable ranges in B3D39B2, B3D39B4 order.
pub(super) unsafe fn record(
    rec: &mut Recording<'_>,
    buffers: [(vk::DescriptorBufferInfo, Lease); 2],
) -> Result<()> {
    let pipeline = pipeline()?;
    let mut bindings = Vec::with_capacity(2);
    for (d, (info, lease)) in pipeline.descriptors(0).iter().zip(buffers) {
        ensure!(
            info.buffer != vk::Buffer::null()
                && info.range != 0
                && info.range != vk::WHOLE_SIZE
                && info.offset.checked_add(info.range).is_some(),
            "CS2902 invalid range {info:?}"
        );
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource: Resource::Buffer(info),
            lease,
        });
    }
    // USER pointers have been replaced by native buffer descriptors.
    let user = vec![0; pipeline.push_layout(0).dwords as usize];
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &user,
    }])?;
    prepared.validate_dispatch(rec, GROUPS)?;
    // SAFETY: the caller supplies the producer dependencies and recording
    // scope. Dispatch retains the pipeline and both leases through the fence.
    unsafe { prepared.dispatch(rec, GROUPS) }
}
