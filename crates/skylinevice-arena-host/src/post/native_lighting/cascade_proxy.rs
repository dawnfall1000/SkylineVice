//! 003E85D0 is the engine proxy selected at slot 6. Its stock material path
//! would publish a native uniform into the legacy descriptor cache.
use crate::native_geometry::depth_lists::cascade_material;
use crate::native_geometry::title_mem::TitleMemory;
use crate::native_mainview::{job, services};
use crate::startup_reader_draws::BufferSlice;
use anyhow::{Context, Result, ensure};
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Route, constants};

fn fallback(m: &dyn TitleMemory, obj: usize) -> Result<Option<u16>> {
    // 003E884A..88B8 rejects stale handles before checking the rotating bank.
    let key = m.u32_at(obj + 0xe4)?;
    let index = key & 0xffff;
    if key != 0 && index < 0x500 {
        let row = m.global(0xe63ef60) + index as usize * 0xb0 + 0xb8;
        if m.u32_at(row + 0xa0)? == key && m.u8_at(row + 0xab)? & 1 != 0 {
            anyhow::bail!("003E88BE rotating scene constant key {key:#x}");
        }
    }
    let id = m.u16_at(m.global(0xe676048))?;
    Ok((id != 0).then_some(id))
}

fn bind(ctx: &mut JobCtx<'_>, m: &dyn TitleMemory, id: u16) -> Result<()> {
    let image = services::job_env()?.image;
    let shell = m.global_ptr(0xe676050)?;
    let owner = crate::startup_row180_semantic_fallback::acquire(image, shell)?
        .with_context(|| format!("003E967D C3 {id:#x} owner {shell:#x}"))?;
    let uniform = owner.uniform();
    let slice = BufferSlice {
        buffer: uniform.buffer,
        offset: uniform.offset,
        range: uniform.range,
        lease: owner,
    };
    let bytes = u32::try_from(slice.range)?;
    constants::validate_recording_c3_slice(&slice, bytes)?;
    services::with_job_recording(&mut |rec| (rec.retain)(slice.lease.clone()))?;
    let (binds, _) = job::services(ctx).context("cascade constant domain")?;
    constants::publish_recording_c3_to(
        &mut binds.tables,
        Route::Graphics,
        id,
        Some((slice, bytes, constants::next_recording_generation())),
    )?;
    super::log_once("cascade-c3", || {
        format!("003E967D leased C3 {id:#x} range {bytes}")
    });
    Ok(())
}

#[derive(Debug)]
pub(super) struct Batch {
    pub object: usize,
    pub source: usize,
    pub lod: u8,
    pub count: i32,
    pub flags: u8,
    pub mode: u16,
    pub params: [u8; 48],
}

fn select(m: &dyn TitleMemory, object: usize, params: [u8; 48]) -> Result<Option<Batch>> {
    // 06379A37..9ABC, 06379E24, 0637A260. Keep the low byte comparison.
    let source = m.u64_at(object + 0x158)? as usize;
    if source == 0 {
        return Ok(None);
    }
    let lane = (u32::from(params[9]) & 31).trailing_zeros() as u8;
    let mode = m.u16_at(object + 0xac0)?;
    let job = u32::from_le_bytes(params[..4].try_into()?);
    // 0637A02E selects the other component state for the shadow jobs.
    let base = if (23..=26).contains(&job) && mode & 10 == 10 {
        0x8f8
    } else {
        0x220
    };
    let lod = lane.max(m.u8_at(object + base + 0xcc)?);
    Ok(Some(Batch {
        object,
        source,
        lod,
        count: m.u32_at(source + 0x1c)? as i32,
        flags: m.u8_at(source + 0x54)?,
        mode,
        params,
    }))
}

#[derive(Debug)]
pub(super) enum Work {
    Instances(super::cascade_instances::Array),
    Components(Vec<(super::cascade_model::Model, Result<cascade_material::Draws>)>),
    Ranges {
        object: usize,
        source: usize,
        item: usize,
        entries: usize,
        count: u16,
    },
}

fn components(
    ctx: &mut JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    m: &dyn TitleMemory,
    tls: usize,
    b: Batch,
    caster: Option<(usize, u8)>,
) -> Result<Vec<Work>> {
    let slot = crate::native_geometry::title_mem::LaneSlot::read(m, tls)?.slot();
    let lane = m.global(0xb10cd00) + slot * 0x500;
    let single = m.u8_at(lane + 0x4dd)? == 1;
    let ranges_only = !single && m.u8_at(lane + 0x4de)? == 1;
    // 06379911..9962 clears the low mask bit for job IDs 23..26.
    let exclude =
        caster.is_none() && b.mode & 2 != 0 && m.u8_at(m.global(0xbf0c5e0) + slot)? & 1 == 0;
    let view = u32::from_le_bytes(b.params[0x18..0x1c].try_into()?);
    let mut work = Vec::new();
    if !ranges_only && (single || b.params[0x2b] == 0) {
        let items = if single {
            let index = m.u32_at(lane + 0x4d8)?;
            index..index.checked_add(1).context("component index")?
        } else {
            0..b.count.max(0) as u32
        };
        let mut models = Vec::new();
        for item in items {
            if let Some(model) =
                super::cascade_model::select(m, b.source, item, b.lod, exclude, b.flags & 16 != 0)?
            {
                // 05C4D875..8A7 tests both the class and the view bits.
                let level = usize::from(model.lod);
                if m.u64_at(model.drawable + 0x50 + 8 * level)? == 0 {
                    continue;
                }
                let mask = m.u32_at(model.drawable + 0x80 + 4 * level)? & view;
                if mask >= 0x100 && mask & 0xff != 0 {
                    if m.u32_at(tls - 0xd74)? == 5 {
                        let records = m.u64_at(b.source + 0x48)? as usize;
                        if m.u8_at(records + item as usize * 96 + 0x4b)? & 8 == 0 {
                            continue;
                        }
                    }
                    let draws = if let Some((first_offset, profile)) = caster {
                        cascade_material::prepare_component(
                            ctx,
                            projection,
                            m,
                            tls,
                            b.object,
                            item,
                            model.drawable,
                            model.lod,
                            model.material,
                            view,
                            first_offset,
                            profile,
                            b.lod,
                        )
                    } else {
                        cascade_material::prepare(
                            ctx,
                            projection,
                            m,
                            tls,
                            b.object,
                            item,
                            model.drawable,
                            model.lod,
                            model.material,
                            view,
                        )
                    };
                    models.push((model, draws))
                }
            }
        }
        if !models.is_empty() {
            work.push(Work::Components(models));
        }
    }
    if !single && b.flags & 1 == 0 && b.params[12..16] == 1u32.to_le_bytes() {
        let masks = [m.u32_at(b.source + 0x384)?, m.u32_at(b.source + 0x388)?];
        if masks != [0, 0] {
            let alternate = view & 1 != 0
                && m.u32_at(m.global(0xe676600))? != 0
                && m.u8_at(m.global(0xbf032f6))? & 1 != 0
                && m.u8_at(tls - 0x10a8)? != 0;
            ensure!(!alternate, "02607B2A alternate range pass");
            let active = [m.u32_at(b.source + 0x394)?, m.u32_at(b.source + 0x398)?];
            if active != [0, 0] {
                let camera = m.u64_at(tls - 0x20)? as usize;
                let special = exclude
                    && camera != 0
                    && (m.f32_at(camera + 0x728)? != 0.0 || m.u8_at(tls - 0x10bb)? != 0);
                let filtered = super::cascade_ranges::select(m, b.source, exclude, special)?;
                for word in 0..2 {
                    let mut bits = filtered[word] & active[word];
                    while bits != 0 {
                        let item = word * 32 + bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let base = m.u64_at(b.source + 0xe0)? as usize;
                        ensure!(base != 0, "02608FB8 missing range array");
                        let row = base + 16 * item;
                        let count = m.u16_at(row + 8)?;
                        if count != 0 || m.u8_at(m.global(0xa3e9db0))? != 0 {
                            work.push(Work::Ranges {
                                object: b.object,
                                source: b.source,
                                item,
                                entries: m.u64_at(row)? as usize,
                                count,
                            });
                        }
                    }
                }
            }
        }
    }
    super::log_once("cascade-model", || {
        format!(
            "063798F0 lod={} count={} single={single} ranges_only={ranges_only} view={view:#x} work={work:x?}",
            b.lod, b.count
        )
    });
    Ok(work)
}

// 063540A0 -> 063424C0 for job 1, kind 1. Capture the state before
// the +80h callback. The callback and each part can change later decisions.
fn compound_route(m: &dyn TitleMemory, obj: usize, vt: usize) -> Result<String> {
    let callback = |offset: usize| -> Result<String> {
        let slot = vt.checked_add(offset).context("compound callback slot overflow")?;
        let target = m.u64_at(slot)? as usize;
        let Some(va) = target.checked_sub(m.global(0)).and_then(|v| u32::try_from(v).ok()) else {
            return Ok(format!("absolute {target:#x}"));
        };
        let rva = va as usize + crate::native_geometry::title_mem::PE_BIAS;
        Ok(format!("{va:08X} (PE RVA {rva:08X})"))
    };
    let flags = m.u8_at(obj.checked_add(0x374).context("compound proxy overflow")?)?;
    let route = match flags & 0x60 {
        0x60 => "063433C0 +1A8/+1D0",
        0x40 => "063433C0 +1A8",
        _ => "06344070 default",
    };
    let records = m.u64_at(obj + 0x200)?;
    let count = m.u32_at(obj + 0x208)?;
    let optional = m.u64_at(obj + 0x318)?;
    let before = callback(0x80)?;
    let after = callback(0x88)?;
    Ok(format!(
        "063424C0 entry flags={flags:#04x} route={route} records={records:#x} \
         count={count} (before/after) optional={optional:#x} +80={before} +88={after}"
    ))
}

pub(super) fn prepare(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    func: usize,
    obj: usize,
    p: usize,
    projection: Option<&job::DepthProjection>,
) -> Result<Vec<Work>> {
    let mut params = [0; 48];
    m.read(p, &mut params)?;
    let base = m.global(0);
    let at = func.wrapping_sub(base);
    let vt = m.u64_at(obj)? as usize;
    let tls = services::job_env()?.tls;
    ensure!(
        params[0..4] == 1u32.to_le_bytes() && params[16..20] == 1u32.to_le_bytes(),
        "cascade job or kind mismatch"
    );
    if at == 0x063487d0 {
        let selected = super::cascade_instances::select(m, tls, obj, &params)?;
        super::log_once("cascade-array", || {
            format!("063487D0 proxy {obj:#x} array {selected:x?}")
        });
        return Ok(selected.map(Work::Instances).into_iter().collect());
    }
    if at == 0x063540a0 {
        let details = compound_route(m, obj, vt)
            .unwrap_or_else(|e| format!("compound state unavailable: {e:#}"));
        anyhow::bail!(
            "slot 6 {at:08X} vtable {:08X} job 1 kind 1 {details}, \
             compound callbacks and inherited draw controls unresolved",
            vt.wrapping_sub(base)
        );
    }
    ensure!(
        at == 0x003e85d0 && params[0..4] == 1u32.to_le_bytes(),
        "slot 6 {at:08X} vtable {:08X} job {:?}",
        vt.wrapping_sub(base),
        &params[0..4]
    );
    let target = (m.u64_at(vt + 0x1a8)? as usize).wrapping_sub(base);
    ensure!(target == 0x063798f0, "scene proxy +1A8h {target:08X}");
    let selected = select(m, obj, params);
    if let Some(id) = fallback(m, obj).with_context(|| format!("selected {selected:x?}"))? {
        bind(ctx, m, id).with_context(|| format!("selected {selected:x?}"))?;
    }
    match selected? {
        None => Ok(Vec::new()),
        Some(b) => components(ctx, projection, m, tls, b, None),
    }
}

// 003E86A9..86BE and 003E8B98 select the first matrix independently
// of the component LOD state. Both arms share the second matrix at +1E0.
fn first_matrix(mode: u16, worker: u32) -> usize {
    if worker != 0 && mode & 0x10 != 0 {
        0x1a0
    } else {
        0x160
    }
}

pub(super) fn caster(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    obj: usize,
    params: [u8; 48],
    projection: Option<&job::DepthProjection>,
    profile: u8,
) -> Result<Vec<Work>> {
    let tls = services::job_env()?.tls;
    let vt = m.u64_at(obj)? as usize;
    let target = (m.u64_at(vt + 0x1a8)? as usize).wrapping_sub(m.global(0));
    ensure!(
        target == 0x063798f0,
        "unsupported caster component target {target:08X}"
    );
    let Some(b) = select(m, obj, params)? else {
        return Ok(Vec::new());
    };
    let first = first_matrix(b.mode, m.u32_at(tls - 0x1304)?);
    if let Some(id) = fallback(m, obj)? {
        bind(ctx, m, id)?;
    }
    components(ctx, projection, m, tls, b, Some((first, profile)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn compound_second_block_requires_first_block() -> Result<()> {
        let mut m = FakeMemory::default();
        let obj = 0x10000;
        let vt = m.global(0xa38c768);
        m.put_u64(vt + 0x80, m.global(0x123456) as u64)?;
        m.put_u64(vt + 0x88, m.global(0x789abc) as u64)?;
        m.put_u64(obj + 0x200, 0x1_0001_0000)?;
        m.put_u32(obj + 0x208, 0x10001)?;
        m.put_u64(obj + 0x318, 0x2_0002_0000)?;
        for (flags, expected) in [
            (0, "06344070 default"),
            (0x20, "06344070 default"),
            (0x40, "063433C0 +1A8"),
            (0x61, "063433C0 +1A8/+1D0"),
        ] {
            m.put_u8(obj + 0x374, flags)?;
            let details = compound_route(&m, obj, vt)?;
            assert!(details.contains(&format!("route={expected} records=0x100010000")));
            assert!(details.contains("count=65537 (before/after) optional=0x200020000"));
            assert!(details.contains("+80=00123456 (PE RVA 00133456)"));
            assert!(details.contains("+88=00789ABC (PE RVA 00799ABC)"));
        }
        Ok(())
    }

    #[test]
    fn compound_empty_parts_and_null_callbacks_do_not_invent_addresses() -> Result<()> {
        let m = FakeMemory::default();
        let details = compound_route(&m, 0x10000, m.global(0xa38c768))?;
        assert!(details.contains("records=0x0 count=0 (before/after) optional=0x0"));
        assert!(details.contains("+80=absolute 0x0 +88=absolute 0x0"));
        assert!(compound_route(&m, 0x10000, usize::MAX).is_err());
        assert!(compound_route(&m, usize::MAX, m.global(0xa38c768)).is_err());
        Ok(())
    }

    #[test]
    fn shadow_lod_and_matrix_switch_independently() -> Result<()> {
        let mut m = FakeMemory::default();
        let obj = 0x10000;
        m.put_u64(obj + 0x158, 0x20000)?;
        m.put_u8(obj + 0x2ec, 1)?;
        m.put_u8(obj + 0x9c4, 3)?;
        m.put_u32(obj + 0xac0, 10)?;
        let mut params = [0; 48];
        params[9] = 4;
        params[0] = 23;
        assert_eq!(select(&m, obj, params)?.unwrap().lod, 3);
        params[0] = 1;
        assert_eq!(select(&m, obj, params)?.unwrap().lod, 2);
        assert_eq!(first_matrix(10, 1), 0x160);
        assert_eq!(first_matrix(16, 0), 0x160);
        assert_eq!(first_matrix(16, 1), 0x1a0);
        Ok(())
    }

    #[test]
    fn stale_keys_select_fallback_and_lod_uses_low_five_bits() -> Result<()> {
        let mut m = FakeMemory::default();
        let obj = 0x10000;
        let mut params = [0; 48];
        params[9] = 0xa4;
        m.put_u32(obj + 0xe4, 0x10002)?;
        m.put_u32(m.global(0xe676048), 0x205)?;
        assert_eq!(fallback(&m, obj)?, Some(0x205));
        assert!(select(&m, obj, params)?.is_none());
        m.put_u64(obj + 0x158, 0x20000)?;
        m.put_u32(0x2001c, 3)?;
        let b = select(&m, obj, params)?.unwrap();
        assert_eq!((b.lod, b.count), (2, 3));
        m.put_u8(obj + 0x2ec, 3)?;
        assert_eq!(select(&m, obj, params)?.unwrap().lod, 3);
        let row = m.global(0xe63ef60) + 2 * 0xb0 + 0xb8;
        m.put_u32(row + 0xa0, 0x10002)?;
        m.put_u8(row + 0xab, 1)?;
        assert!(fallback(&m, obj).is_err());
        Ok(())
    }
}
