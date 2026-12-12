//! 001AE14C primary list arm. CS671 produced the argument rows on the GPU.
use super::*;
use crate::sched::startup_instance_culling::ProxyRows;

const MESH: vk::ShaderStageFlags = vk::ShaderStageFlags::MESH_EXT;

#[derive(Clone, Copy, Debug)]
pub(super) struct Primary {
    pub(super) table: usize,
    pub(super) vertex: usize,
    pub(super) row: u32,
    pub(super) word: u32,
}

fn packed(base: u32, segment: u32, shift: u32) -> Result<(u32, u32)> {
    let row = base.checked_add(segment).context("proxy row overflow")?;
    ensure!(
        row < (1 << 27),
        "row {row:#x} overlaps the primary list selector"
    );
    // USER[10] now indexes the native list. No console address bits survive.
    Ok((row, 0x1800_0000 | ((shift & 7) << 29) | row))
}

/// # Safety
/// Called at 001AE14C with the live table, packet, and selected geometry.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_proxy_primary_draw(
    image: usize,
    table: usize,
    packet: usize,
    geometry: usize,
    segment: u32,
    shift: u32,
) -> u32 {
    submit(image, table, packet, geometry, segment, Some(shift))
}

/// 063EF330. Only the installed native block has a short native pass handle.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_proxy_clear_native(ctx: usize) -> u32 {
    u32::from(sv_frame::thread_render_state::current() == Some(ctx))
}

/// # Safety
/// Called after the original 063EF260 with its caller's live packet and geometry.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_proxy_cleared_draw(
    image: usize,
    table: usize,
    packet: usize,
    geometry: usize,
    segment: u32,
) -> u32 {
    submit(image, table, packet, geometry, segment, None)
}

fn row_and_word(base: u32, segment: u32, shift: Option<u32>) -> Result<(u32, u32)> {
    match shift {
        Some(shift) => packed(base, segment, shift),
        // 0-2262 PC130 skips the selection lookup for the cleared selector.
        None => Ok((
            base.checked_add(segment)
                .context("cleared proxy row overflow")?,
            0,
        )),
    }
}

fn submit(
    image: usize,
    table: usize,
    packet: usize,
    geometry: usize,
    segment: u32,
    shift: Option<u32>,
) -> u32 {
    let branch = if shift.is_some() {
        "001AE14C primary"
    } else {
        "001AE178 cleared"
    };
    let Some(ctx) = sv_frame::thread_render_state::current() else {
        return 0;
    };
    let mut label = PassLabel::default();
    let mut selected = None;
    let mut owner = 0usize;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
        let mem = ImageMemory::live().context("title image")?;
        label.handle = unsafe { rd(ctx + draws::CTX_PASS) };
        register_draw_enable();
        if !draws::block_draw_enabled(image, label.handle).context("pass enable")? {
            return Ok(());
        }
        ensure!(
            packet != 0 && table != 0 && geometry != 0,
            "missing primary packet, table or geometry"
        );
        owner = mem.u64_at(packet).context("packet owner")? as usize;
        ensure!(owner != 0, "missing packet owner");
        let base = mem.u32_at(owner + 0x74).context("row base")?;
        if shift.is_none() {
            let flags = mem.u8_at(owner + 0xa4).context("cleared owner flags")?;
            if flags & 4 != 0 {
                let record = mem
                    .u64_at(owner + 0x88)
                    .context("private argument record")?;
                if record == 0 {
                    return Ok(()); // 001AE1A2 has no private draw
                }
                bail!(
                    "cleared private draw has no GPU argument producer owner={owner:#x} record={record:#x} base={base} segment={segment} flags={flags:#x} pass={:#x}",
                    label.handle
                );
            }
        }
        let actual = mem.u64_at(owner + 0x80).context("owner table")? as usize;
        ensure!(actual == table, "owner references table {actual:#x}");
        let (row, word) = row_and_word(base, segment, shift)?;
        let vertex = mem.u64_at(geometry + 8).context("geometry vertex root")? as usize;
        let draw = Primary {
            table,
            vertex,
            row,
            word,
        };
        selected = Some(draw);
        ensure!(vertex != 0, "missing vertex root");
        let bytes = u64::from(mem.u32_at(vertex + 8).context("vertex count")?)
            * u64::from(mem.u16_at(vertex + 0xc).context("vertex stride")? & 0xfff);
        let slice =
            inline_vertex::acquire(image, vertex, bytes).context("inline vertex acquisition")?;
        let scope = inline_vertex::Draw {
            image,
            ctx,
            pass: label.handle,
        };
        unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
        inline_vertex::with_scope(scope, Some(slice), || {
            record(image, ctx, 0, &mut label, Some(draw))
        })
    }));
    let reason = match outcome {
        Ok(Ok(())) => return HANDLED,
        Ok(Err(err)) => format!("{} [{err:#}]", err.root_cause()),
        Err(_) => "primary mesh draw panicked".into(),
    };
    let scope = sv_frame::recording_scope::current_native_recording();
    let line = format!(
        "{branch} mesh draw refused: {reason} image={image:#x} ctx={ctx:#x} table={table:#x} packet={packet:#x} owner={owner:#x} geometry={geometry:#x} segment={segment} shift={shift:?} draw={selected:x?} handle={:#x} effect={:?} technique={:?} pass={:?} stage={:x?} scope={scope:?}\n",
        label.handle, label.effect, label.technique, label.pass, label.stage
    );
    let _ = std::io::Write::write_all(&mut std::io::stderr().lock(), line.as_bytes());
    2
}

pub(super) fn observed(
    label: &PassLabel,
    draw: Primary,
    rows: &ProxyRows,
    rec: &chokes::Recording<'_>,
) {
    let (tag, branch) = if draw.word == 0 {
        ("native-proxy-cleared-draw", "001AE178 cleared")
    } else {
        ("native-proxy-primary-draw", "001AE14C primary")
    };
    sv_core::startup_guard_log::observe_once(tag, label.handle as u64, || {
        format!(
            "{branch} mesh list recorded graph={:?} slot={:?} frame={:?} effect={:?} technique={:?} pass={:?} stage={:x?} draw={draw:x?} pipeline={} mapped={} indirect={:?}+{:#x}",
            sv_frame::recording_scope::current_native_recording().map(|s| s.producer),
            rec.key.map(|k| k.slot()),
            rec.key,
            label.effect,
            label.technique,
            label.pass,
            label.stage,
            rows.pipeline,
            rows.mapped,
            rows.indirect,
            rows.offset
        )
    });
}

pub(super) fn records(
    ctx: usize,
    views: &[(draws::SlotKey, SlotView)],
) -> Vec<(draws::SlotKey, usize)> {
    views
        .iter()
        .map(|(key, _)| (*key, unsafe { draws::block_slot_record(ctx, *key) }))
        .collect()
}

pub(super) fn diagnostic(ctx: usize, plan: &BindPlan) -> String {
    let records: Vec<_> = plan
        .bindings
        .iter()
        .filter_map(|b| {
            let key = b.slot?;
            Some((b.binding, key, unsafe {
                draws::block_slot_record(ctx, key)
            }))
        })
        .collect();
    format!(
        "proxy slots {records:x?}, claims {:?}, scalars {:?}",
        plan.owner_claims, plan.value_dwords
    )
}

type Push = Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>;

fn pack(plan: &BindPlan, word: u32, strides: [u32; 3]) -> Result<Push> {
    let stage = plan.stage(MESH)?;
    ensure!(
        stage.meshlet_base == Some(11)
            && stage.push_dwords == 15
            && stage.user_at == 0
            && stage.user.len() == 11
            && plan.value_dwords == [(MESH, 10)]
            && stage.user[10].is_none(),
        "unexpected proxy push {stage:?} values {:?}",
        plan.value_dwords
    );
    plan.push(|flags, d| {
        if flags != MESH {
            None
        } else {
            match d {
                10 => Some(word),
                12..=14 => Some(strides[(d - 12) as usize]),
                _ => None,
            }
        }
    })
}

pub(super) fn push(
    ctx: usize,
    plan: &mut BindPlan,
    views: &[(draws::SlotKey, SlotView)],
    word: u32,
) -> Result<Push> {
    let stage = plan.stage(MESH)?;
    ensure!(
        stage.strides.len() == 3,
        "unexpected proxy stride layout {:?}",
        stage.strides
    );
    let mut strides = [0; 3];
    for (i, original) in [4, 7, 8].into_iter().enumerate() {
        let name = format!("buffer_stride_{original}");
        let at = 12 + i as u32;
        ensure!(
            stage.strides.contains(&(name.clone(), at)),
            "missing {name} at {at}"
        );
        let (_, mapped) = stage
            .remap
            .iter()
            .find(|(b, _)| *b == original)
            .with_context(|| format!("no remap for {name}"))?;
        let key = plan
            .bindings
            .iter()
            .find(|b| b.binding == *mapped && b.stages.contains(MESH))
            .and_then(|b| b.slot)
            .with_context(|| format!("{name} binding {mapped} has no slot"))?;
        let view = views.iter().find(|(k, _)| *k == key).map(|(_, view)| view);
        let context = || {
            let classification = match view {
                None => "absent".to_owned(),
                Some(SlotView::Null) => "null".to_owned(),
                Some(SlotView::Cpu { len, .. }) => format!("CPU len={len}"),
                Some(SlotView::Native(NativeBinding::Image { owner, format, .. })) => {
                    format!("image owner={owner} format={format:?}")
                }
                Some(SlotView::Native(NativeBinding::Buffer {
                    owner, range, offset, format, element_stride, ..
                })) => format!(
                    "buffer owner={owner} range={range:#x} offset={offset:#x} format={format:?} element_stride={element_stride:?}"
                ),
            };
            format!(
                "{name} binding {mapped} slot {key:?} record={:#x} lacks native element stride ({classification})",
                unsafe { draws::block_slot_record(ctx, key) }
            )
        };
        let Some(SlotView::Native(native @ NativeBinding::Buffer { element_stride, .. })) = view
        else {
            bail!("{}", context())
        };
        strides[i] = element_stride
            .or_else(|| sv_prim::startup_ctx_inline_buffer::inline_stride(native))
            .filter(|s| *s != 0)
            .with_context(context)?;
    }
    let push = pack(plan, word, strides)?;
    for (name, at) in &plan.stage(MESH)?.strides.clone() {
        let claim = (
            MESH,
            format!(
                "push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"
            ),
        );
        let i = plan
            .owner_claims
            .iter()
            .position(|c| *c == claim)
            .with_context(|| format!("no claim for {name}"))?;
        plan.owner_claims.remove(i);
    }
    ensure!(
        plan.owner_claims.is_empty(),
        "unserved primary mesh claims {:?}",
        plan.owner_claims
    );
    Ok(push)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proxy_primary_cleared_row_has_no_selector() {
        assert_eq!(row_and_word(41, 1, None).unwrap(), (42, 0));
        assert_eq!(row_and_word(41, 1, Some(0)).unwrap(), (42, 0x1800_002a));
        assert!(row_and_word(u32::MAX, 1, None).is_err());
    }

    #[test]
    fn proxy_primary_word_preserves_selector_and_rejects_row_carry() {
        assert_eq!(packed(41, 1, 9).unwrap(), (42, 0x3800_002a));
        assert_eq!(packed(0x07ff_fffe, 1, 7).unwrap().1, u32::MAX);
        assert!(packed(0x07ff_ffff, 1, 0).is_err());
        assert!(packed(u32::MAX, 1, 0).is_err());
    }
    #[test]
    fn proxy_primary_push_keeps_zero_base_and_requires_real_strides() {
        let mut user = vec![Some("pointer"); 11];
        user[10] = None;
        let stage = binder::StagePlan {
            flags: MESH,
            remap: vec![],
            push_offset: 0,
            push_dwords: 15,
            user,
            user_at: 0,
            strides: vec![
                ("buffer_stride_4".into(), 12),
                ("buffer_stride_7".into(), 13),
                ("buffer_stride_8".into(), 14),
            ],
            meshlet_base: Some(11),
        };
        let mut plan = BindPlan::fixture(vec![], vec![], vec![stage], vec![], vec![(MESH, 10)]);
        let push = pack(&plan, 0x3800002a, [4, 64, 4]).unwrap();
        let words: Vec<_> = push[0]
            .2
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        assert_eq!(&words[10..], &[0x3800002a, 0, 4, 64, 4]);
        assert!(pack(&plan, 0x3800002a, [4, 0, 4]).is_err());
        plan.value_dwords.push((MESH, 9));
        assert!(pack(&plan, 0x3800002a, [4, 64, 4]).is_err());
    }
}
