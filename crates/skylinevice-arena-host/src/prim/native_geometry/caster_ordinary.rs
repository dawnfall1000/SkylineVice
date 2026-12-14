//! 0634FD60 supplies the decoded +40/+80 transform pair to 06345A20.
//! Keep the 002E0F30 pass walk separate from 00322D80 material selection.
use super::*;
use crate::{
    native_geometry::{mesh_route, world_material::FixedState},
    native_mainview::{job, services},
    startup_reader_chokes::NativeBinding,
};
use anyhow::Context;

// 063463BA keeps the ordinary bounds callback for a flagged last cascade.
fn shadow_bounds(m: &dyn TitleMemory, job: u32) -> Result<bool> {
    if job != 26 {
        return Ok(true);
    }
    let parity = m.u32_at(m.global(0x0bed0a50))? as i32;
    let offset = isize::try_from(i64::from(parity ^ 1) * 0x3360)?;
    let address = m
        .global(0x0be85980 + 0x61b0)
        .checked_add_signed(offset)
        .context("shadow bank")?;
    Ok(m.u8_at(address)? & 0x80 == 0)
}

pub(crate) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    raw: [f32; 6],
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: DrawParams,
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
) -> Result<usize> {
    let image = services::job_env()?.image;
    let state = sv_frame::thread_render_state::current().context("missing model state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    let drawable = m.u64_at(obj + 8)? as usize;
    ensure!(drawable != 0, "missing drawable");
    let lane = (p.flags as u32 & 31).trailing_zeros();
    let selector = m.u32_at(tls - 0x12d0)?;
    let bits = m.u64_at(obj + 0x123)?;
    let callback = m.u64_at(tls - 0x12c8)?;
    let pass = m.u64_at(tls - 0xe8)?;
    if p.input == 32 && caster_pass::skinned_lane(m, obj, drawable, lane)? {
        return Ok(0);
    }
    let models = depth_models::capture(m, drawable, lane, p.view_kind)?;
    let override_pass = p.input == 32 && p.kind == 0 && pass != 0;
    let profile = if override_pass { 0 } else { profile };
    let mut list = depth_techniques::List::cascade(image, profile);
    let shadow = callback != 0 && shadow_bounds(m, p.job)?;
    let mut materials = if shadow {
        depth_materials::Summary::shadow()
    } else {
        Default::default()
    };
    let camera = m.u64_at(tls - 32)? as usize;
    ensure!(camera != 0, "missing active model camera");
    let mut spans = models.lod;
    if selector == 1 {
        spans.retain(|s| s.mode == 0)
    }
    if override_pass {
        let items = caster_pass::select(
            m,
            obj,
            drawable,
            pass as usize,
            p.view_kind,
            selector,
            &models.pass,
        )?;
        let mut last = None;
        let planes = depth_transform::model_planes(m, camera, obj)?;
        for item in items {
            if callback != 0 {
                let base = m.u64_at(item.model + 0x18)? as usize;
                if base != 0 {
                    let check = |i| {
                        let bounds = depth_materials::depth_bounds::corners(m, base, i)?;
                        if shadow {
                            caster_bounds::classify(m, obj, &planes, bounds)
                        } else {
                            Ok(depth_materials::depth_bounds::classify(&planes, bounds))
                        }
                    };
                    if last.is_none_or(|(model, _)| model != item.model) {
                        last = Some((item.model, check(0)?))
                    }
                    let class = last.context("model bounds")?.1;
                    if class == 0
                        || (class == 1
                            && m.u16_at(item.model + 0x36)? > 1
                            && check(usize::from(item.source_index) + 1)? == 0)
                    {
                        continue;
                    }
                }
            }
            // 011F1A40(0,0,1) forces profile zero, column eight, first variation.
            list.capture_kind(m, item, 8);
        }
    } else {
        materials.capture_with(
            m,
            obj,
            drawable,
            p.view_kind,
            &spans,
            list.setup_profile(),
            |item| list.capture(m, item),
        );
    }
    let mut detail = format!(
        "input={} kind={} lane={lane} selector={selector} profile={profile} proxy_flags={bits:x} pass={pass:x} callback={callback:x} masks={:x}/{:x} spans={}/{} ",
        p.input,
        p.kind,
        models.exact_mask,
        models.fallback_mask,
        spans.len(),
        models.pass.len()
    );
    list.describe(&mut detail);
    if !materials.complete_caster() {
        materials.describe(&mut detail)
    }
    let complete = materials.complete_caster()
        && if override_pass {
            list.complete_cascade()
        } else {
            list.complete_caster()
        };
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if override_pass {
        ensure!(
            packets.iter().all(|p| p.relative == 0),
            "incomplete first variation {detail}"
        );
    }
    if !packets.is_empty() {
        let batch = depth_transforms::Batch::capture(m, Some(camera), &packets);
        packets = depth_techniques::upload(packets, |bytes| job::upload_depth_records(ctx, bytes))?;
        let transforms = batch.upload(&mut packets, |bytes| {
            job::upload_depth_transforms(ctx, bytes)
        });
        detail.push_str(&transforms.describe());
        detail.push_str(&depth_programs::prepare(&mut packets).describe());
        detail.push_str(&depth_bindings::prepare(m, &mut packets).describe());
        for packet in &mut packets {
            match depth_storage::ordinary_storage::prepare(
                ctx,
                m,
                projection.context("missing projection")?,
                packet,
                None,
            ) {
                Ok(storage) => packet.storage = Some(storage),
                Err(e) => detail.push_str(&format!(
                    " {} pass={} {e:#}",
                    packet.plan.name, packet.plan.pass_ordinal
                )),
            }
        }
    }
    let overrides = [m.u32_at(tls - 4820)?, m.u32_at(tls - 4824)?];
    let hooks = [
        m.u64_at(tls - 2760)?,
        m.u64_at(tls - 2640)?,
        m.u64_at(tls - 2744)?,
        m.u64_at(tls - 2736)?,
    ];
    ensure!(
        complete
            && (override_pass || (p.input == 1 && matches!(p.kind, 0 | 3) && pass == 0))
            && (23..=26).contains(&p.job)
            && (callback == 0 || callback == m.global(0x002e1f30) as u64)
            && overrides == [u32::MAX; 2]
            && hooks == [0; 4]
            && bits & 0xa0000 == 0
            && matches!(selector, 1 | 3)
            && m.u8_at(tls - 3399)? == 0
            && m.u32_at(tls - 3444)? != 5
            && m.u8_at(tls - 4286)? != 1
            && m.u64_at(state + 0x121e0)? == 0
            && lane < 4,
        "ordinary overrides={overrides:x?} hooks={hooks:x?} {detail}"
    );
    if packets.is_empty() {
        return Ok(0);
    }
    record_prepared(ctx, image, raw, fixed, target, &mut packets, 1, &detail)
}

pub(super) fn record_prepared(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    image: usize,
    raw: [f32; 6],
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
    packets: &mut [depth_techniques::Packet],
    instances: u32,
    detail: &str,
) -> Result<usize> {
    let targets = std::slice::from_ref(target);
    let (device, enabled) = depth_pipeline::renderer()?;
    for packet in packets.iter_mut() {
        depth_fixed::advance(fixed, &packet.plan.fixed);
        let program = packet
            .program
            .as_ref()
            .with_context(|| format!("model program {detail}"))?;
        let storage = packet
            .storage
            .as_ref()
            .with_context(|| format!("model inputs {detail}"))?;
        // SAFETY: active image and current pass interner IDs.
        let interned = unsafe {
            crate::startup_reader_pipelines::interner_state_from_ids(
                image,
                fixed.color.context("color")?,
                fixed.depth.context("depth")?,
                fixed.raster.context("raster")?,
                u64::MAX,
                fixed.stencil.context("reference")?,
                [1f32.to_bits(); 4],
            )?
        };
        packet.fixed = Some(*fixed);
        packet.pipeline = Some(mesh_route::cascade_pipeline(
            &device,
            enabled,
            program,
            &storage.plan,
            interned,
            targets,
        )?);
    }
    let command = *ctx.segment().context("missing model segment")?;
    cascade_draw::record_instances(image, command, packets, targets, raw, instances).map(|p| p.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn only_last_slice_tests_opposite_bank() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(shadow_bounds(&m, 23)?);
        m.put_u32(m.g(0xbed0a50), 0)?;
        m.put_u8(m.g(0xbe85980 + 0x61b0 + 0x3360), 0x80)?;
        m.put_u8(m.g(0xbe85980 + 0x61b0), 0)?;
        assert!(!shadow_bounds(&m, 26)?);
        m.put_u32(m.g(0xbed0a50), 1)?;
        assert!(shadow_bounds(&m, 26)?);
        Ok(())
    }
}
