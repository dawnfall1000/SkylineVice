//! 0634FD60 supplies the decoded +40/+80 transform pair to 06345A20.
//! Keep the 002E0F30 pass walk separate from 00322D80 material selection.
#[path = "caster_spatial.rs"]
pub(super) mod caster_spatial;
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

// 0031E8FB..0031E9AF. With no pass override, the shared table only
// participates if the outer material group declares this effect parameter.
fn needs_pose(m: &dyn TitleMemory, outer: usize) -> Result<bool> {
    let group = m.u64_at(outer + 0x10)? as usize;
    if group == 0 {
        return Ok(false);
    }
    let count = m.u16_at(group + 0x18)?;
    let array = m.u64_at(group + 0x10)? as usize;
    for i in 0..usize::from(count) {
        let instance = m.u64_at(array + i * 8)? as usize;
        let effect = m.u64_at(instance)? as usize;
        let params = m.u64_at(effect + 0xc98)? as usize;
        let n = m.u8_at(params + 0xb)?;
        if n == 0 {
            continue;
        }
        let entries = params + 8 + usize::from(m.u16_at(params + 0x16)?);
        for j in 0..usize::from(n) {
            let at = entries + j * 8;
            let key = m.u32_at(at)?;
            if key & !3 == 0xa18fb8b8 {
                if key & 3 == 0 && m.u32_at(at + 4)? != u32::MAX {
                    return Ok(true);
                }
                break;
            }
        }
    }
    Ok(false)
}

// 06344070 -> 0031E420. The outer proxy tests its own mask, then
// the carried object supplies the drawable and both table bindings.
fn carried_draw(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    outer: usize,
    lane: u32,
    p: DrawParams,
    bits: u64,
) -> Result<Option<(usize, depth_transform::carried_transform::Table)>> {
    ensure!(
        lane < 4 && p.lane == 0xffff,
        cascade_draw::MissingDraw("carried lane override".into())
    );
    let mask = m.u32_at(outer + 0x80 + lane as usize * 4)? & p.view_kind;
    if mask < 256 || mask & 255 == 0 {
        return Ok(None);
    }
    let owner = m.u64_at(obj + 0x140)? as usize;
    if owner == 0 {
        return Ok(None);
    }
    let drawable = m.u64_at(owner + 0x18)? as usize;
    let radius = if drawable == 0 {
        0.
    } else {
        m.f32_at(drawable + 0x2c)?
    };
    ensure!(
        radius > 0.,
        cascade_draw::MissingDraw(format!(
            "carried member traversal drawable={drawable:x} radius={radius} members={}",
            m.u16_at(owner + 0x34)?
        ))
    );
    let base = m.u64_at(obj + 0x190)? as usize;
    let mut count = m.u32_at(obj + 0x198)?;
    let shared = m.u64_at(m.global(0xe639e08))? == base as u64;
    let mode = m.u8_at(obj + 0x122)?;
    let method =
        (m.u64_at(m.u64_at(drawable)? as usize + 0x20)? as usize).wrapping_sub(m.global(0));
    let alternate = m.u32_at(tls - 0x1304)? != 0 && m.u8_at(obj + 0x1a0)? & 1 != 0;
    let hash = m.u16_at(obj + 0x11c)?;
    let hook = m.u64_at(tls - 0xab0)?;
    let special = m.u8_at(drawable + 0x9e)? & 1 != 0 && m.u64_at(m.global(0xe383ee8))? != 0;
    ensure!(
        base != 0
            && count != 0
            && m.u32_at(obj + 0x19c)? != u32::MAX
            && !alternate
            && !special
            && method == 0x3235f0
            && hash == u16::MAX
            && hook == 0
            && bits & ((1 << 36) | 0x200) == 0
            && mode != 5
            && p.input == 1
            && p.kind == 0
            && p.flags & 32 == 0
            && bits & 0x44000 != 0x44000,
        cascade_draw::MissingDraw(format!(
            "carried input={} kind={} bits={bits:x} base={base:x} count={count} drawable={drawable:x} method={method:x} hash={hash:x} alternate={alternate} special={special} mode={mode} shared={shared} hook={hook:x} flags={:x}",
            p.input, p.kind, p.flags
        ))
    );
    if m.u64_at(drawable + 0x50 + lane as usize * 8)? == 0 {
        return Ok(None);
    }
    if shared && !needs_pose(m, outer)? {
        // 0031EE2F uses the raw pair in 00322D80.
        count = 0;
    }
    Ok(Some((
        drawable,
        depth_transform::carried_transform::Table { base, count },
    )))
}

pub(crate) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    raw: [f32; 6],
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: DrawParams,
    carried: bool,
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
    let spatial = !carried && bits & 0x80000 != 0;
    let (selector, near) = if spatial {
        let Some(selected) = caster_spatial::select(m, tls, obj)? else {
            return Ok(0);
        };
        (selected.selector, selected.near)
    } else {
        (selector, None)
    };
    let (drawable, table) = if carried {
        let Some((inner, table)) = carried_draw(m, tls, obj, drawable, lane, p, bits)? else {
            return Ok(0);
        };
        (inner, Some(table))
    } else {
        (drawable, None)
    };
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
    materials.set_spatial(near);
    let camera = m.u64_at(tls - 32)? as usize;
    ensure!(camera != 0, "missing active model camera");
    let mut spans = models.lod;
    if selector == 1 {
        spans.retain(|s| s.mode == 0)
    } else if selector == 4 && spatial {
        // 003230A0 and 00323254 retain the two ranges but use mode zero for both.
        for span in &mut spans {
            span.mode = 0;
        }
    }
    if let Some(table) = table {
        let mut records = std::collections::HashMap::new();
        for span in &spans {
            if let std::collections::hash_map::Entry::Vacant(slot) = records.entry(span.model) {
                slot.insert(table.record(m, span.model)?);
            }
        }
        materials.carried = Some(records);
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
    let overrides = [m.u32_at(tls - 4820)?, m.u32_at(tls - 4824)?];
    let hooks = [
        m.u64_at(tls - 2760)?,
        m.u64_at(tls - 2640)?,
        m.u64_at(tls - 2744)?,
        m.u64_at(tls - 2736)?,
    ];
    let controls = (
        m.u8_at(tls - 3399)?,
        m.u32_at(tls - 3444)?,
        m.u8_at(tls - 4286)?,
        m.u64_at(state + 0x121e0)?,
    );
    let supported = complete
        && (override_pass || (p.input == 1 && matches!(p.kind, 0 | 3) && pass == 0))
        && (23..=26).contains(&p.job)
        && (callback == 0 || callback == m.global(0x002e1f30) as u64)
        && overrides == [u32::MAX; 2]
        && hooks == [0; 4]
        && bits & 0x20000 == 0
        && (!carried || bits & 0x80000 == 0)
        && (matches!(selector, 1 | 3) || (spatial && selector == 4 && p.input == 1))
        && controls.0 == 0
        && controls.1 != 5
        && controls.2 != 1
        && controls.3 == 0
        && lane < 4
        && (!override_pass || packets.iter().all(|p| p.relative == 0));
    if !supported {
        for packet in &packets {
            depth_fixed::advance(fixed, &packet.plan.fixed);
        }
        return Err(cascade_draw::MissingDraw(format!(
            "unsupported ordinary selection complete={complete} controls={controls:x?} overrides={overrides:x?} hooks={hooks:x?} {detail}"
        )).into());
    }
    if !packets.is_empty() {
        let batch = match &materials.carried {
            Some(records) => {
                depth_transforms::Batch::capture_carried(m, camera, obj, &packets, records)
            }
            None => depth_transforms::Batch::capture(m, Some(camera), &packets),
        };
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
                carried,
            ) {
                Ok(storage) => packet.storage = Some(storage),
                Err(e) => detail.push_str(&format!(
                    " {} pass={} {e:#}",
                    packet.plan.name, packet.plan.pass_ordinal
                )),
            }
        }
    }
    if packets.is_empty() {
        return Ok(0);
    }
    let draws = record_prepared(ctx, image, raw, fixed, target, &mut packets, 1, &detail)?;
    if let Some(table) = table {
        eprintln!(
            "SkylineVice carried caster obj={obj:x} drawable={drawable:x} poses={} draws={draws} recorded",
            table.count
        );
    }
    Ok(draws)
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
    let mut ready = 0;
    for index in 0..packets.len() {
        let packet = &mut packets[index];
        depth_fixed::advance(fixed, &packet.plan.fixed);
        let result = (|| -> Result<()> {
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
            Ok(())
        })();
        match result {
            Ok(()) => {
                packets.swap(ready, index);
                ready += 1;
            }
            Err(e) if e.is::<ash::vk::Result>() => return Err(e),
            Err(e) => {
                let name = &packet.plan.name;
                let pass = packet.plan.pass_ordinal;
                let key = packet.plan.pass as u64;
                super::draw_break::skipped("cascade skipped model draw", key, || {
                    format!("{name} pass={pass} {e:#}")
                });
            }
        }
    }
    if ready == 0 {
        return Err(
            cascade_draw::MissingDraw(format!("all model passes unavailable {detail}")).into(),
        );
    }
    let command = *ctx.segment().context("missing model segment")?;
    cascade_draw::record_instances(
        image,
        command,
        &mut packets[..ready],
        targets,
        raw,
        instances,
    )
    .map(|p| p.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn shared_pose_requires_an_enabled_parameter_in_any_material() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x10010, 0x20000)?;
        m.put_u32(0x20018, 2)?;
        m.put_u64(0x20010, 0x30000)?;
        for i in [0, 8] {
            m.put_u64(0x30000 + i, 0x40000 + i as u64)?;
            m.put_u64(0x40000 + i, 0x50000 + i as u64)?;
            m.put_u64(0x50c98 + i, 0x60000 + (i * 32) as u64)?;
        }
        m.put_u8(0x6010b, 1)?;
        m.write(0x60116, &0x20u16.to_le_bytes())?;
        m.put_u32(0x60128, 0xa18fb8b9)?;
        assert!(!needs_pose(&m, 0x10000)?);
        m.put_u32(0x60128, 0xa18fb8b8)?;
        m.put_u32(0x6012c, u32::MAX)?;
        assert!(!needs_pose(&m, 0x10000)?);
        m.put_u32(0x6012c, 0)?;
        assert!(needs_pose(&m, 0x10000)?);
        Ok(())
    }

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
