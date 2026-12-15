//! 001AE14C/001AE178 share the mesh pass. Private counts come from the CPU job.
use super::*;
use crate::sched::startup_instance_culling::{ProxyArguments, ProxyRows};

const MESH: vk::ShaderStageFlags = vk::ShaderStageFlags::MESH_EXT;

#[derive(Clone, Copy, Debug)]
pub(super) struct Primary {
    pub(super) table: usize,
    pub(super) vertex: usize,
    pub(super) arguments: ProxyArguments,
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

pub(in crate::native_geometry) fn arguments(
    mem: &dyn TitleMemory,
    owner: usize,
    segment: u32,
    shift: Option<u32>,
) -> Result<Option<(ProxyArguments, u32)>> {
    if shift.is_none() && mem.u8_at(owner + 0xa4).context("cleared owner flags")? & 4 != 0 {
        let record = mem.u64_at(owner + 0x88).context("private argument record")? as usize;
        // 001AE1A2 skips the draw when this optional allocation is absent.
        return Ok((record != 0).then_some((ProxyArguments::Private { owner, record, segment }, 0)));
    }
    let base = mem.u32_at(owner + 0x74).context("row base")?;
    let (row, word) = row_and_word(base, segment, shift)?;
    Ok(Some((ProxyArguments::Shared(row), word)))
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
        let Some((arguments, word)) = arguments(&mem, owner, segment, shift)? else {
            return Ok(());
        };
        let actual = mem.u64_at(owner + 0x80).context("owner table")? as usize;
        ensure!(actual == table, "owner references table {actual:#x}");
        let vertex = mem.u64_at(geometry + 8).context("geometry vertex root")? as usize;
        let draw = Primary {
            table,
            vertex,
            arguments,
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
            record(image, ctx, 0, &mut label, Some(draw), None, None, None)
        })
    }));
    let reason = match outcome {
        Ok(Ok(())) => return HANDLED,
        Ok(Err(err)) if crate::native_geometry::mesh_route::is_input_omission(&err) => {
            crate::native_geometry::depth_lists::draw_break::skipped("primary mesh draw skipped", (label.effect, label.pass, label.stage), || {
                format!("{branch}: draw omitted (no command recorded), stock draw not run: {err:#} effect={:?} technique={:?} pass={:?} stage={:x?}",
                    label.effect, label.technique, label.pass, label.stage)
            });
            return HANDLED;
        }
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

pub(super) struct BranchLog {
    pub(super) branch: &'static str,
    pub(super) pass_tag: &'static str,
    draw_tag: &'static str,
}

impl Primary {
    pub(super) fn branch_log(self) -> BranchLog {
        match self.arguments {
            ProxyArguments::Private { .. } => BranchLog {
                branch: "001AE178 private",
                pass_tag: "native-proxy-private-pass",
                draw_tag: "native-proxy-private-draw",
            },
            ProxyArguments::Shared(_) if self.word == 0 => BranchLog {
                branch: "001AE178 cleared",
                pass_tag: "native-proxy-cleared-pass",
                draw_tag: "native-proxy-cleared-draw",
            },
            ProxyArguments::Shared(_) => BranchLog {
                branch: "001AE14C primary",
                pass_tag: "native-proxy-primary-pass",
                draw_tag: "native-proxy-primary-draw",
            },
        }
    }
}

pub(super) fn observed(
    label: &PassLabel,
    draw: Primary,
    rows: &ProxyRows,
    rec: &chokes::Recording<'_>,
) {
    let BranchLog { branch, draw_tag, .. } = draw.branch_log();
    sv_core::startup_guard_log::observe_once(draw_tag, label.handle as u64, || {
        format!(
            "{branch} mesh list recorded graph={:?} slot={:?} frame={:?} effect={:?} technique={:?} pass={:?} stage={:x?} draw={draw:x?} pipeline={} mapped={} command={:?}",
            sv_frame::recording_scope::current_native_recording().map(|s| s.producer),
            rec.key.map(|k| k.slot()),
            rec.key,
            label.effect,
            label.technique,
            label.pass,
            label.stage,
            rows.pipeline,
            rows.mapped,
            rows.command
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

pub(super) fn pack(
    plan: &BindPlan,
    word: u32,
    material: Option<u32>,
    resolve: impl Fn(&str, u32) -> Result<u32>,
) -> Result<Push> {
    pack_with_strides(plan, word, material, None, resolve)
}

pub(super) fn pack_with_strides(
    plan: &BindPlan,
    word: u32,
    material: Option<u32>,
    pixel_strides: Option<[u32; 2]>,
    resolve: impl Fn(&str, u32) -> Result<u32>,
) -> Result<Push> {
    let stage = plan.stage(MESH)?;
    // The prebuilt material variants consume USER[11] as a second scalar.
    // Even a zero material word shifts the meshlet base and all stride fields.
    const PIXEL: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
    let values = [(MESH, 10u16), (MESH, 11), (PIXEL, 10), (PIXEL, 11)];
    let paired = plan.value_dwords == values;
    if let Some(strides) = pixel_strides {
        ensure!(paired && stage.strides.len() == 2 && strides == [128, 4],
            "unexpected tessellated terrain push {:?}, mesh strides {:?}, page strides {strides:?}",
            plan.value_dwords, stage.strides);
    }
    if paired {
        let pixel = plan.stage(PIXEL)?;
        let layout = if pixel_strides.is_some() {
            // The terrain owner resolved the two page descriptors. Reflection
            // order may differ from the dword positions in the pixel push.
            pixel.meshlet_base.is_none() && pixel.push_dwords == 14 && pixel.strides.len() == 2
                && pixel.strides[0].0 != pixel.strides[1].0
                && matches!((pixel.strides[0].1, pixel.strides[1].1), (12, 13) | (13, 12))
        } else {
            pixel.push_dwords == 12 && pixel.strides.is_empty()
        };
        ensure!(material == Some(0) && layout
            && pixel.user_at == 0 && pixel.user.len() == 12 && pixel.user[10..].iter().all(Option::is_none),
            "proxy pixel material needs a private record at offset zero {pixel:?}");
    }
    let base = if material.is_some() { 12u32 } else { 11 };
    let first_stride = base + 1;
    ensure!(
        stage.meshlet_base == Some(base)
            && stage.push_dwords.checked_sub(first_stride).map(|n| n as usize) == Some(stage.strides.len())
            && stage.user_at == 0
            && stage.user.len() == base as usize
            && (paired || plan.value_dwords.as_slice() == &values[..base as usize - 10])
            && stage.user[10..].iter().all(Option::is_none),
        "unexpected proxy push {stage:?} values {:?}",
        plan.value_dwords
    );
    // Reflection order need not match push order or descriptor binding order.
    // Count equality plus unique, in-range positions covers every trailing word.
    let mut strides: Vec<Option<(u32, u32)>> = vec![None; stage.strides.len()];
    for (name, at) in &stage.strides {
        let original = name.strip_prefix("buffer_stride_")
            .filter(|n| n.bytes().all(|b| b.is_ascii_digit()) && (*n == "0" || !n.starts_with('0')))
            .and_then(|n| n.parse::<u32>().ok())
            .with_context(|| format!("invalid proxy stride field {name} at {at}"))?;
        ensure!((first_stride..stage.push_dwords).contains(at) && u16::try_from(*at).is_ok(),
            "{name} at {at} outside proxy stride words {first_stride}..{}", stage.push_dwords);
        let index = (*at - first_stride) as usize;
        ensure!(strides[index].is_none(), "duplicate proxy stride offset {at} for {name}");
        ensure!(!strides.iter().flatten().any(|&(binding, _)| binding == original),
            "duplicate proxy stride binding {original} at {at}");
        let stride = resolve(name, original)?;
        ensure!(stride != 0, "zero proxy stride for {name} at {at}");
        strides[index] = Some((original, stride));
    }
    plan.push(|flags, d| {
        if paired && flags == PIXEL {
            match d {
                10 => Some(word),
                11 => Some(0),
                12 | 13 => Some(pixel_strides?[(d - 12) as usize]),
                _ => None,
            }
        } else if flags != MESH {
            None
        } else {
            match d {
                10 => Some(word),
                11 => material,
                _ => strides.get(u32::from(d).checked_sub(first_stride)? as usize)?.map(|(_, stride)| stride),
            }
        }
    })
}

pub(super) fn push(
    ctx: usize,
    plan: &mut BindPlan,
    views: &[(draws::SlotKey, SlotView)],
    word: u32,
    material: Option<u32>,
) -> Result<Push> {
    push_with_strides(ctx, plan, views, word, material, None)
}

pub(super) fn push_terrain(
    ctx: usize,
    plan: &mut BindPlan,
    views: &[(draws::SlotKey, SlotView)],
    word: u32,
    pixel_strides: [u32; 2],
) -> Result<Push> {
    push_with_strides(ctx, plan, views, word, Some(0), Some(pixel_strides))
}

fn push_with_strides(
    ctx: usize,
    plan: &mut BindPlan,
    views: &[(draws::SlotKey, SlotView)],
    word: u32,
    material: Option<u32>,
    pixel_strides: Option<[u32; 2]>,
) -> Result<Push> {
    let stage = plan.stage(MESH)?;
    let push = pack_with_strides(plan, word, material, pixel_strides, |name, original| {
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
        element_stride
            .or_else(|| sv_prim::startup_ctx_inline_buffer::inline_stride(native))
            .filter(|s| *s != 0)
            .with_context(context)
    })?;
    finish_push(plan, push)
}

// Retire stride claims only after the typed owner supplied every value.
pub(super) fn finish_push(plan: &mut BindPlan, push: Push) -> Result<Push> {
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
    fn branch_logs_distinguish_selections_and_recordings_for_one_pass() {
        let draw = Primary { table: 1, vertex: 2, arguments: ProxyArguments::Shared(0xd38), word: 0 };
        let cleared = draw.branch_log();
        let primary = Primary { word: 0x9800_0d38, ..draw }.branch_log();
        let private = Primary {
            arguments: ProxyArguments::Private { owner: 3, record: 4, segment: 1 },
            ..draw
        }.branch_log();
        for (log, branch, kind) in [
            (cleared, "001AE178 cleared", "cleared"),
            (primary, "001AE14C primary", "primary"),
            (private, "001AE178 private", "private"),
        ] {
            assert_eq!(log.branch, branch);
            assert_eq!(log.pass_tag, format!("native-proxy-{kind}-pass"));
            assert_eq!(log.draw_tag, format!("native-proxy-{kind}-draw"));
        }
    }

    #[test]
    fn private_counts_bypass_shared_row_arithmetic_only_for_cleared_draws() -> Result<()> {
        let mut mem = crate::native_geometry::title_mem::FakeMemory::default();
        let owner = 0x20_000;
        mem.put_u32(owner + 0xa4, 4)?;
        mem.put_u64(owner + 0x88, 0)?;
        assert_eq!(arguments(&mem, owner, 3, None)?, None);
        mem.put_u64(owner + 0x88, 0x40_000)?;
        assert_eq!(arguments(&mem, owner, 3, None)?,
            Some((ProxyArguments::Private { owner, record: 0x40_000, segment: 3 }, 0)));
        mem.put_u32(owner + 0x74, 9)?;
        assert_eq!(arguments(&mem, owner, 3, Some(1))?, Some((ProxyArguments::Shared(12), 0x3800_000c)));
        mem.put_u32(owner + 0xa4, 0)?;
        assert_eq!(arguments(&mem, owner, 3, None)?, Some((ProxyArguments::Shared(12), 0)));
        Ok(())
    }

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
        let push = pack(&plan, 0x3800002a, None, |_, binding| Ok(if binding == 7 { 64 } else { 4 })).unwrap();
        let words: Vec<_> = push[0]
            .2
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        assert_eq!(&words[10..], &[0x3800002a, 0, 4, 64, 4]);
        assert!(pack(&plan, 0x3800002a, None, |_, _| Ok(0)).is_err());
        assert!(pack(&plan, 0x3800002a, Some(0), |_, _| Ok(4)).is_err());
        plan.value_dwords.push((MESH, 9));
        assert!(pack(&plan, 0x3800002a, None, |_, _| Ok(4)).is_err());
    }

    #[test]
    fn proxy_primary_material_push_separates_selector_parameter_base_and_strides() -> Result<()> {
        let mut user = vec![Some("pointer"); 10];
        user.extend([None, None]);
        let stage = binder::StagePlan {
            flags: MESH,
            remap: vec![],
            push_offset: 0,
            push_dwords: 17,
            user,
            user_at: 0,
            strides: vec![
                ("buffer_stride_11".into(), 16),
                ("buffer_stride_6".into(), 13),
                ("buffer_stride_10".into(), 15),
                ("buffer_stride_9".into(), 14),
            ],
            meshlet_base: Some(12),
        };
        let plan = BindPlan::fixture(vec![], vec![], vec![stage], vec![], vec![(MESH, 10), (MESH, 11)]);
        for (selector, material) in [(0x1800_002a, 0), (0, 0xdead_beef)] {
            let push = pack(&plan, selector, Some(material), |_, n| Ok(n * 4))?;
            let words: Vec<_> = push[0].2.chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
            assert_eq!(&words[10..], &[selector, material, 0, 24, 36, 40, 44]);
        }
        assert!(pack(&plan, 0, None, |_, _| Ok(4)).is_err());
        let mut both = plan.clone();
        let mut pixel = both.stages[0].clone();
        pixel.flags = vk::ShaderStageFlags::FRAGMENT;
        pixel.push_offset = 68;
        pixel.push_dwords = 12;
        pixel.strides.clear();
        pixel.meshlet_base = None;
        both.value_dwords.extend([(pixel.flags, 10), (pixel.flags, 11)]);
        both.stages.push(pixel);
        let push = pack(&both, 0x1800_002a, Some(0), |_, _| Ok(4))?;
        assert_eq!(&push[1].2[40..], &push[0].2[40..48]);
        assert!(pack(&both, 0, Some(1), |_, _| Ok(4)).is_err());
        let refuses = |bad: &BindPlan| pack(bad, 0, Some(0), |_, _| Ok(4)).is_err();
        for at in [12, 13, 17] {
            let mut bad = plan.clone();
            bad.stages[0].strides[0].1 = at;
            assert!(refuses(&bad));
        }
        for d in [10, 11] {
            let mut bad = plan.clone();
            bad.stages[0].user[d] = Some("pointer");
            assert!(refuses(&bad));
        }
        let mut bad = plan.clone();
        bad.stages[0].meshlet_base = Some(11);
        assert!(refuses(&bad));
        let mut bad = plan;
        bad.value_dwords.pop();
        assert!(refuses(&bad));
        Ok(())
    }

    #[test]
    fn proxy_primary_terrain_keeps_mesh_and_pixel_strides_separate() -> Result<()> {
        let pixel = vk::ShaderStageFlags::FRAGMENT;
        let mut user = vec![Some("pointer"); 10];
        user.extend([None, None]);
        let mesh = binder::StagePlan {
            flags: MESH,
            remap: vec![],
            push_offset: 0,
            push_dwords: 15,
            user,
            user_at: 0,
            strides: vec![("buffer_stride_2".into(), 14), ("buffer_stride_0".into(), 13)],
            meshlet_base: Some(12),
        };
        let fragment = binder::StagePlan {
            flags: pixel,
            push_offset: 60,
            push_dwords: 14,
            strides: vec![("buffer_stride_8".into(), 13), ("buffer_stride_7".into(), 12)],
            meshlet_base: None,
            ..mesh.clone()
        };
        let values = vec![(MESH, 10), (MESH, 11), (pixel, 10), (pixel, 11)];
        let plan = BindPlan::fixture(vec![], vec![], vec![mesh, fragment], vec![], values);
        let word = 0x1234_5678;
        let pack_pair = |p: &BindPlan, material, pages| {
            pack_with_strides(p, word, material, Some(pages), |_, id| Ok(4 + 2 * id))
        };
        let push = pack_pair(&plan, Some(0), [128, 4])?;
        let words = |i: usize| push[i].2[40..].chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect::<Vec<_>>();
        assert_eq!(words(0), [word, 0, 0, 4, 8]);
        assert_eq!(words(1), [word, 0, 128, 4]);
        assert!(pack(&plan, word, Some(0), |_, _| Ok(4)).is_err());
        assert!(pack_pair(&plan, Some(1), [128, 4]).is_err());
        assert!(pack_pair(&plan, Some(0), [4, 128]).is_err());
        assert!(pack_with_strides(&plan, word, Some(0), Some([128, 4]), |_, _| Ok(0)).is_err());
        for at in [11, 12, 14] {
            let mut bad = plan.clone();
            bad.stages[1].strides[0].1 = at;
            assert!(pack_pair(&bad, Some(0), [128, 4]).is_err());
        }
        let mut bad = plan.clone();
        bad.stages[0].strides.pop();
        bad.stages[0].push_dwords -= 1;
        assert!(pack_pair(&bad, Some(0), [128, 4]).is_err());
        let mut bad = plan.clone();
        bad.value_dwords.truncate(2);
        assert!(pack_pair(&bad, Some(0), [128, 4]).is_err());
        let mut claims = plan;
        for (name, at) in &claims.stages[0].strides {
            claims.owner_claims.push((MESH, format!(
                "push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"
            )));
        }
        claims.owner_claims.push((pixel, "unrelated".to_owned()));
        assert!(finish_push(&mut claims, push).is_err());
        assert_eq!(claims.owner_claims, [(pixel, "unrelated".to_owned())]);
        Ok(())
    }

    #[test]
    fn proxy_primary_reflected_strides_follow_offsets_and_original_bindings() {
        let mut user = vec![Some("pointer"); 11];
        user[10] = None;
        let stage = binder::StagePlan {
            flags: MESH,
            remap: vec![],
            push_offset: 0,
            push_dwords: 16,
            user,
            user_at: 0,
            strides: vec![],
            meshlet_base: Some(11),
        };
        let mut plan = BindPlan::fixture(vec![], vec![], vec![stage], vec![], vec![(MESH, 10)]);
        for bindings in [&[4u32, 8, 9][..], &[5, 9, 14], &[5, 7, 9, 25]] {
            let stage = &mut plan.stages[0];
            stage.push_dwords = 12 + bindings.len() as u32;
            stage.strides = bindings.iter().enumerate().rev()
                .map(|(i, n)| (format!("buffer_stride_{n}"), 12 + i as u32)).collect();
            let push = pack(&plan, 0x3800002a, None, |_, n| Ok(n * 4)).unwrap();
            let words: Vec<_> = push[0].2.chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
            assert_eq!(&words[10..12], &[0x3800002a, 0]);
            assert!(words[12..].iter().copied().eq(bindings.iter().map(|&n| n * 4)));
        }
        let valid = plan.stages[0].strides.clone();
        for (name, at) in [
            ("buffer_stride_25", 11), ("buffer_stride_25", 16),
            ("buffer_stride_25", 14), ("buffer_stride_9", 15),
            ("buffer_stride_bad", 15), ("stride_25", 15),
        ] {
            plan.stages[0].strides[0] = (name.into(), at);
            assert!(pack(&plan, 0, None, |_, _| Ok(4)).is_err(), "{name} at {at}");
        }
        plan.stages[0].strides = valid;
        plan.stages[0].strides.pop();
        assert!(pack(&plan, 0, None, |_, _| Ok(4)).is_err());
    }
}
