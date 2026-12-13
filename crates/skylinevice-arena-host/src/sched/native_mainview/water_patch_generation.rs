//! 062CE382..062CE751. Main patch generation follows the reset only
//! for nonempty work lists. Preserve the engine's rotating resources.
use super::{
    services::{ArenaBindTables, ArenaConstantRing},
    water_patch_constants,
};
use crate::{
    native_geometry::title_mem::TitleMemory, startup_effect_readiness::PassStages,
    startup_output::startup_row180_passtables::selected_pass, startup_reader_chokes as chokes,
    startup_reader_draws::Table,
};
use anyhow::{Context, Result, bail, ensure};
use sv_frame::frame_graph::{JobCtx, JobServices};
use sv_prim::bind_tables::{Bound, Route, SlotClass, publish_transient};

pub(super) fn default(m: &dyn TitleMemory) -> Result<usize> {
    let texture = m.global_ptr(0x0E76_9EF0)?;
    ensure!(texture != 0, "missing default patch texture");
    Ok(m.u64_at(texture + 0x28)? as usize)
}

pub(super) fn scene_view(m: &dyn TitleMemory) -> Result<usize> {
    let settings = m.global_ptr(0x0D65_C1D0)?;
    ensure!(settings != 0, "missing patch scene settings");
    if m.u8_at(settings + 0x5e00)? & 8 != 0 {
        m.global_ptr(0x0B3E_FCA0)
    } else {
        default(m)
    }
}

fn variation(flag: u8) -> usize {
    1 + 2 * usize::from(flag)
}

pub(super) fn prepare(
    m: &dyn TitleMemory,
    image: usize,
    ctx: &mut JobCtx<'_>,
    receiver: usize,
    scene: usize,
    planes: [[u32; 4]; 6],
    camera: usize,
    frame: sv_frame::FrameGeneration,
) -> Result<()> {
    let block = receiver + 0x58;
    let count = m.u32_at(receiver + 0x4c)?;
    let cap = [m.u32_at(block)?, m.u32_at(block + 4)?];
    let constants = water_patch_constants::pack(m, camera, planes, cap, scene != 0)?;
    let limit = m.u16_at(m.global(0x0E7B_BC50))?;
    let registered = |root: usize| -> Result<bool> {
        Ok(root != 0 && m.u16_at(root + 0x12)?.wrapping_sub(1) < limit)
    };
    let mut textures = [0; 2];
    for (i, cell) in [0x0BF6_E198, 0x0BF6_E060].into_iter().enumerate() {
        let wrapper = m.global_ptr(cell)?;
        ensure!(wrapper != 0, "missing water patch texture wrapper {cell:x}");
        let root = m.u64_at(wrapper + 8)? as usize;
        if registered(root)? {
            ctx.declare()?
                .declare_title(0, root as u64, 0xffff_ffff_ffff, 0x81)?;
        }
        if root != 0 {
            textures[i] = m.u64_at(root + 0x28)? as usize;
        }
    }
    ctx.sync_deferred();
    let command = *ctx.segment().context("missing water patch command")?;
    let range = ctx.current_range().context("missing water patch range")?;
    let JobServices {
        binds,
        constants: ring,
        declare,
        ..
    } = &mut ctx.services;
    let tables = &mut binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("water patch tables")?
        .tables;
    let ring = &mut ring
        .as_deref_mut()
        .and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>())
        .context("water patch ring")?
        .ring;
    let ids = |va| m.u16_at(m.global(va));
    for (cell, view) in [0x0B3D_39A8, 0x0B3D_39AA].into_iter().zip(textures) {
        tables.bind(
            Route::GraphicsOnly,
            SlotClass::C0,
            ids(cell)?,
            Bound::record(view),
        )?;
    }
    let id = ids(0x0B3D_39C2)?;
    if id != 0 {
        publish_transient(
            tables,
            Route::GraphicsOnly,
            ring,
            id,
            constants.map(u32::to_le_bytes).as_flattened(),
        )?;
    }
    let mut outputs = [0usize; 4];
    for (i, view) in outputs.iter_mut().enumerate() {
        *view = m.u64_at(block + (i + 1) * 16)? as usize;
        if *view == 0 {
            continue;
        }
        let root = m.u64_at(*view + 8)? as usize;
        if registered(root)? {
            let range =
                u64::from(m.u32_at(*view + 0x12)?) | u64::from(m.u16_at(*view + 0x16)?) << 32;
            declare
                .as_mut()
                .context("missing water patch access owner")?
                .declare_title(1, root as u64, range, 0x85)?;
        }
    }
    for (cell, view) in [0x0B3D_39BA, 0x0B3D_39BE, 0x0B3D_39B2, 0x0B3D_39B4]
        .into_iter()
        .zip(outputs)
    {
        tables.bind(
            Route::GraphicsOnly,
            SlotClass::C12,
            ids(cell)?,
            Bound::record(view),
        )?;
    }
    let view = if scene != 0 { scene } else { default(m)? };
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C0,
        ids(0x0B3D_39A6)?,
        Bound::record(view),
    )?;
    let v = variation(m.u8_at(block + 0x48)?);
    let selector = m.u8_at(m.global(0x0B3D_3961))? as usize;
    let (db, e, p) = selected_pass(image, m.global_ptr(0x0B3D_3958)?, selector, v)
        .context("water generation pass unavailable")?;
    let name = "water_micro_geom_renderer";
    let effect = db.effect(name).context("missing water generation effect")?;
    let pass = effect
        .pass(selector, v)
        .context("missing patch variation")?;
    let PassStages::Compute(stage) = pass.stages else {
        bail!("non-compute patch generation")
    };
    ensure!(
        e == 850
            && selector == 1
            && pass.ordinal == p
            && stage.family == 5
            && matches!(stage.ordinal, 2904 | 2906),
        "unsupported patch selection {e}/{p} {stage:?}"
    );
    let link = crate::startup_native_pass_slots::link_compute_stage(
        &db,
        effect,
        name,
        stage,
        &mut |class, hash| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash),
    )?;
    let mut slots = super::water_patch_record::Slots::new();
    let mut sources = [0; 2];
    let mut records = Vec::new();
    let mut output = 0;
    for k in link.keys() {
        let user = link.user[usize::from(k.stage)];
        let offset = usize::from(k.dword) * 8;
        if user != 4 && !(user == 2 && offset == 0x10b8) {
            continue;
        }
        let class = match k.table {
            Table::A | Table::B => SlotClass::C0,
            Table::C | Table::D => SlotClass::C12,
            Table::F => SlotClass::C3,
        };
        let entry = tables.gfx.get(class, usize::from(k.slot));
        if let Some(value) = entry {
            if user == 2 && k.table == Table::F && matches!(value, Bound::Record(_)) {
                ensure!(
                    tables.gfx.pending_len(class, usize::from(k.slot)) == Some(0),
                    "patch F address still pending CPU publication"
                );
            }
            let path = if k.table == Table::F {
                sv_shader::ResourcePath {
                    user_sgpr: user.into(),
                    chain: vec![(offset as u32, false)],
                    byte: 0,
                    dynamic: false,
                }
            } else {
                sv_shader::ResourcePath::user(user.into(), offset as u32)
            };
            ensure!(
                slots.insert(path.key(), value.clone()).is_none(),
                "duplicate patch source {path:?}"
            );
        }
        let word = entry.map_or(0, Bound::word);
        if user == 4 && k.table == Table::A && (offset == 0 || offset == 16) {
            sources[offset / 16] = word;
        }
        if user == 4 && k.table == Table::C && offset == 0xb0 {
            output = word;
        }
        let status = match entry {
            Some(Bound::Transient(bound)) => format!("ring {} bytes", bound.bytes),
            Some(Bound::Record(_)) if k.table != Table::F => {
                format!("{:?}", chokes::resolve_binding(image, word))
            }
            Some(other) => format!("{:?}", std::mem::discriminant(other)),
            None => "absent".to_owned(),
        };
        records.push(format!(
            "USER{user}+{offset:x} {:?} slot={} record={word:x} {status}",
            k.table, k.slot
        ));
    }
    let work_view = super::water_patch_texels::acquire(m, image, sources[1], count, false, range);
    let output_view = super::water_patch_texels::acquire(m, image, output, cap[0], true, range);
    for endpoint in [&work_view, &output_view] {
        records.push(match endpoint {
            Ok(view) => format!("typed {:?}", view.range),
            Err(error) => format!("typed {error:#}"),
        });
    }
    let code = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, stage)?;
    let hash = sv_shader::fnv1a64(code.code);
    ensure!(
        matches!(
            (stage.ordinal, hash),
            (2904, 0x9572_62cb_08e1_8261) | (2906, 0xa4b8_cdbf_6c70_f127)
        ),
        "unverified water row shader {stage:?} {hash:x}"
    );
    let bank = super::water_patch_bank::acquire(m, image, frame, sources, count);
    let summary = bank.as_ref().map(|a| {
        format!(
            "rows={} populated={} bytes={} work={} samples={}",
            a.bank.rows,
            a.bank.populated,
            a.bank.records.len(),
            a.work.len(),
            a.samples.len()
        )
    });
    let details = format!(
        "062CE751 CS{} [{count},1,1] variation={v} cap={cap:?} bank={summary:?} inputs={records:?}",
        stage.ordinal
    );
    let (_, enabled) = crate::vk_device::try_shader_device().context("water patch device")?;
    let shader = crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
        &db,
        &pass.stages,
        stage,
        enabled,
    )?;
    let out = output_view.with_context(|| details.clone())?;
    let produced = (|| -> Result<_> {
        super::water_patch_record::record(
            m, image, frame, command, ring, shader, &slots, bank?, work_view?, &out, count, cap,
        )
    })()
    .with_context(|| details.clone())?;
    super::job::log_once("water-patch-direct", || {
        format!("water patch recorded {frame:?} {command:?} {details}")
    });
    // 062CE7A0..EA4D. Preserve the previously selected flag across the
    // two passes. The second pass reads the 20-byte jobs and appends to
    // the same typed output. Indirect XYZ never leaves the device.
    let jobs = m.u64_at(block + 0x18)? as usize;
    ensure!(jobs != 0, "missing patch job root");
    let read = m.u64_at(jobs.checked_add(0x28).context("water job view overflow")?)? as usize;
    ensure!(
        read != 0 && m.u64_at(read + 8)? as usize == jobs,
        "missing patch job sampled alias"
    );
    let mut access = |root: usize, view: Option<usize>, kind: u32| -> Result<()> {
        if registered(root)? {
            let span = if let Some(view) = view {
                u64::from(m.u32_at(view + 0x12)?) | u64::from(m.u16_at(view + 0x16)?) << 32
            } else {
                0xffff_ffff_ffff
            };
            declare
                .as_mut()
                .context("missing water patch access owner")?
                .declare_title(1, root as u64, span, kind)?;
        }
        Ok(())
    };
    let written = m.u64_at(block + 8)? as usize;
    access(written, Some(outputs[0]), 0x85)?;
    access(jobs, None, 0x83)?;
    access(m.u64_at(block + 0x28)? as usize, Some(outputs[2]), 0x86)?;
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C12,
        ids(0x0B3D_39BA)?,
        Bound::record(outputs[0]),
    )?;
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C0,
        ids(0x0B3D_39A4)?,
        Bound::record(read),
    )?;
    super::water_patch_indirect::record(
        m,
        image,
        frame,
        command,
        block,
        cap,
        &out,
        produced,
        4 + (v - 1) / 2,
    )?;
    access(written, Some(outputs[0]), 0x83)?;
    super::job::log_once("water-patch-indirect", || {
        format!("water patch CS2907 recorded {frame:?} {command:?} args=+20h cap={cap:?}")
    });
    Ok(())
}

#[test]
fn flag_selects_the_two_direct_patch_variations() {
    assert_eq!([0, 1].map(variation), [1, 3]);
}
