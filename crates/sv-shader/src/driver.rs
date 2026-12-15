//! decode -> CFG -> structurize -> per-instruction dispatch -> assemble.
use crate::api::{Lowered, Options, Stage, StageInput, Unsupported, WaveModel, fnv1a64};
use crate::builder::{Builder, execution_mode, op, put};
use crate::cfg::{self, Cfg, CondKind, Term};
use crate::ctx::{Ctx, EXEC, VCC};
use crate::decode::{self, Program};
use crate::handlers::{HANDLERS, claimant};
use crate::structurize::{self, Node, Plan};
use crate::wave64;
use anyhow::{Context, Result};

/// Decode with the general table (SR table ∪ `optab_ext.inc`).
pub fn decode(code: &[u8]) -> Result<Program> {
    decode::decode_program_general(code)
}

/// Every reachable instruction no handler claims (empty = fully covered). Cheap: no emission.
pub fn coverage(input: &StageInput<'_>) -> Result<Vec<Unsupported>> {
    let prog = decode(input.code)?;
    let cfg = cfg::build(&prog)?;
    let mut out = vec![];
    for b in &cfg.blocks {
        for idx in b.first..=b.last {
            let i = &prog.ins[idx];
            if claimant(i).is_none() {
                out.push(Unsupported { pc: i.pc, enc: Some(i.enc), mnemonic: i.name, reason: "no handler claims it".into() });
            }
        }
    }
    Ok(out)
}

pub fn lower(input: &StageInput<'_>, opts: &Options) -> Result<Lowered> {
    lower_with_reflection(input, opts, &Default::default())
}

pub(crate) fn lower_with_reflection(
    input: &StageInput<'_>, opts: &Options, reflection: &crate::reflect::ReflectOptions,
) -> Result<Lowered> {
    lower_linked(input, opts, reflection, &Default::default())
}

pub(crate) fn lower_linked(
    input: &StageInput<'_>, opts: &Options, reflection: &crate::reflect::ReflectOptions,
    mirrors: &crate::varying_link::Mirrors,
) -> Result<Lowered> {
    let quad = opts.fragment_quad_control && input.stage == Stage::Pixel && !input.wave32;
    let attempt = |reduce: bool, per_invocation: bool| {
        // r388 follow-up 3: the per-invocation scalar model of the EXEC planner (thread-scoped, restored on drop)
        let _model = crate::exec::PerInvocationScalars::enable(per_invocation);
        let first = lower_impl(input, opts, reflection, false, mirrors, reduce);
        // Do not change any successful baseline variant, even if the caller opts in. A quad schedule
        // is a recovery path for an otherwise unsupported fragment, not a new preferred wave model.
        if first.is_err() && quad { lower_impl(input, opts, reflection, true, mirrors, reduce) } else { first }
    };
    let baseline = attempt(false, false);
    if baseline.is_ok() {
        return baseline;
    }
    // r388: only a program the stock lowering refuses is retried, first with its wave reduction idioms rewritten as
    // native subgroup reductions (`wave::reduce`), then also under the per-invocation scalar model; a program that
    // already lowers keeps its exact lowering.
    let reduce = decode(input.code).is_ok_and(|p| crate::wave::reduce::has_candidate(&p));
    if reduce {
        let r = attempt(true, false);
        if r.is_ok() {
            return r;
        }
    }
    attempt(reduce, true)
}

fn lower_impl(
    input: &StageInput<'_>, opts: &Options, reflection: &crate::reflect::ReflectOptions, allow_quad_loops: bool,
    mirrors: &crate::varying_link::Mirrors, wave_reduce: bool,
) -> Result<Lowered> {
    let mut decoded = decode(input.code).with_context(|| format!("decode {}", input.key))?;
    if input.stage == Stage::Compute {
        crate::dead_vcc::erase(&mut decoded);
    }
    let remaining = if input.stage == Stage::Pixel && !input.wave32 {
        crate::wave::normalize_remaining(&mut decoded, input.code)?
    } else {
        Vec::new()
    };
    let (mut prog, vertex_fetches) = crate::fetch::prepare(input, decoded).context("vertex fetch prepare")?;
    // After fetch expansion the vertex path has an explicit CFG. Dead VCC
    // chains would otherwise keep waterfall temporaries live across joins.
    if input.stage == Stage::Vertex && !input.wave32 {
        crate::dead_vcc::erase(&mut prog);
    }
    let mut single_sample_contract = false;
    if opts.single_sample_adjust_ballot && input.stage == Stage::Pixel {
        if let Ok(ena) = crate::io::pixel_enable(input) {
            single_sample_contract = crate::quadadj::erase_single_sample(&mut prog, ena)
                .with_context(|| format!("adjust ballot of {}", input.key))? > 0;
        }
    }
    let interlock = crate::interlock::prepare(input, &mut prog)?;
    let reduce_notes = if wave_reduce {
        crate::wave::reduce::rewrite(&mut prog).with_context(|| format!("lowering {}", input.key))?
    } else {
        vec![]
    };
    let cfg = cfg::build(&prog).with_context(|| format!("control flow of {}", input.key))?;
    // every reachable instruction must be claimed before anything is emitted
    for b in &cfg.blocks {
        for idx in b.first..=b.last {
            let i = &prog.ins[idx];
            if claimant(i).is_none() {
                return Err(anyhow::Error::new(Unsupported {
                    pc: i.pc,
                    enc: Some(i.enc),
                    mnemonic: i.name,
                    reason: "no handler claims it".into(),
                }))
                .with_context(|| format!("lowering {}", input.key));
            }
        }
    }
    let mut notes = reduce_notes;
    if single_sample_contract {
        notes.push(crate::quadadj::SINGLE_SAMPLE_CONTRACT.to_string());
    }
    let wave = match opts.wave {
        WaveModel::Auto => {
            // probe: run the entry state and every prepare on a throwaway context to collect wave requirements
            let mut probe = Ctx::new(Builder::new(), input, &prog, WaveModel::Subgroup);
            probe.reflection_options = reflection.clone();
            probe.allow_quad_loops = allow_quad_loops;
            probe.init_entry()?;
            for h in HANDLERS {
                h.prepare(&mut probe, &prog).with_context(|| format!("{} prepare", h.name()))?;
            }
            if probe.workgroup_required.is_empty() {
                WaveModel::Subgroup
            } else {
                notes.push(format!("workgroup wave model: {}", probe.workgroup_required.join("; ")));
                WaveModel::Workgroup
            }
        }
        w => w,
    };
    let mut b = Builder::new();
    let main_fn = b.id();
    let fn_ty = b.ty_cached("fn_void", |s, id| put(&mut s.types, op::TYPE_FUNCTION, &[id, s.t_void]));
    let entry = b.id();
    b.label(entry);
    if let Some(n) = &opts.debug_name {
        b.name(main_fn, n);
    }
    let mut cx = Ctx::new(b, input, &prog, wave);
    if input.key.family == 0 && input.key.ordinal == 6682 && input.stage == Stage::Compute
        && std::env::var_os("SKYLINEVICE_DIAG_WIND_LANES").as_deref() == Some(std::ffi::OsStr::new("1"))
        && crate::fnv1a64(input.code) == 0xbfb6_5255_3ec2_3787
    {
        cx.scratch.insert("wind_lanes_enabled", Box::new(()));
        cx.notes.push(crate::WIND_PROBE_NOTE.into());
    }
    cx.native_image_query_lod = opts.native_image_query_lod;
    cx.allow_quad_loops = allow_quad_loops;
    cx.reflection_options = reflection.clone();
    if !mirrors.is_empty() {
        cx.scratch.insert("flat_varying_mirrors", Box::new(mirrors.clone()));
    }
    if let Some(section) = interlock {
        cx.b.capability(crate::interlock::PIXEL_CAP);
        cx.b.extension("SPV_EXT_fragment_shader_interlock");
        put(&mut cx.b.exec_modes, op::EXEC_MODE, &[main_fn, crate::interlock::ORDERED]);
        cx.scratch.insert("pixel_interlock", Box::new(section));
        notes.push("ordered-pixel interlock (retail POPS section)".into());
    }
    cx.notes.append(&mut notes);
    cx.init_entry()?;
    // The transformed head is valid only for the existing lane-local, single-trip proof.
    // Never let a general-loop or physical-subgroup fallback execute the normalized code.
    for (head, back) in remaining {
        anyhow::ensure!(
            cx.projects_wave() && cx.exec_plan().is_some_and(|p| {
                prog.index_of(head).is_some_and(|h| {
                    p.waterfall_reads.contains(&h) && p.waterfall_once.get(&h).is_some_and(|&b| prog.ins[b].pc == back)
                })
            }),
            "remaining-mask waterfall at {head:#x} lacks a single-trip EXEC proof"
        );
        cx.note(format!("proved remaining-mask waterfall at {head:#x}"));
    }
    if cx.projects_wave() {
        cx.note("proved lane-local wave projection: no packed subgroup masks");
    } else if wave == WaveModel::Subgroup && !input.wave32 {
        cx.note("Wave64 source in the subgroup model: one title wave per native subgroup");
    }
    for h in HANDLERS {
        h.prepare(&mut cx, &prog).with_context(|| format!("{} prepare", h.name()))?;
    }
    if wave == WaveModel::Subgroup && !cx.workgroup_required.is_empty() {
        anyhow::bail!("{}: exact Wave64 lane semantics required ({}) but the subgroup model was forced", input.key, cx.workgroup_required.join("; "));
    }
    let quad_loop = cx.exec_plan().is_some_and(|p| p.loops.values().any(|l| l.quad_convergent));
    if quad_loop {
        cx.note("quad-convergent fragment loop: full quads, quad derivatives and maximal reconvergence");
    }
    if wave == WaveModel::Workgroup {
        wave64::validate_schedule(&cx, &cfg)?;
    }
    if wave == WaveModel::Workgroup && cx.compute_lanes() > wave64::width(cx.wave32) {
        cx.note("multi-wave compute: forward CFG scheduled with workgroup-converged exchanges");
        wave64::emit_schedule(&mut cx, &cfg, emit_inst, cond_value)?;
        emit_return(&mut cx)?;
    } else if cx.erase_exec_skips() {
        for bi in 0..cfg.blocks.len() { emit_block(&mut cx, &cfg, bi)?; }
        emit_return(&mut cx)?;
    } else {
        let plan = if opts.structurize { structurize::plan(&cfg) } else { Plan::StateMachine("structurization disabled".into()) };
        match plan {
            Plan::Structured(node) => {
                let mut loops = vec![];
                emit_node(&mut cx, &cfg, &node, &mut loops)?;
                if cx.b.block_open {
                    cx.b.unreachable();
                }
            }
            Plan::StateMachine(why) => {
                cx.note(format!("pc-switch fallback: {why}"));
                emit_state_machine(&mut cx, &cfg)?;
            }
        }
    }
    for h in HANDLERS {
        h.finish(&mut cx).with_context(|| format!("{} finish", h.name()))?;
    }
    cx.finalize_decls();
    let workgroup = match input.stage {
        Stage::Compute => {
            let w = input.compute.as_ref().map_or([64, 1, 1], |c| c.workgroup);
            let ops = [main_fn, 17, w[0], w[1], w[2]];
            put(&mut cx.b.exec_modes, op::EXEC_MODE, &ops);
            if !crate::ngg::mesh_lower::is_mesh(input) && cx.b.has_capability(crate::builder::cap::COMPUTE_DERIVATIVE_GROUP_LINEAR_KHR) {
                // r63 mem: implicit-LOD compute samples (`mem::compute_lod`); quads = LocalInvocationIndex 4k..4k+3.
                put(&mut cx.b.exec_modes, op::EXEC_MODE, &[main_fn, execution_mode::DERIVATIVE_GROUP_LINEAR_KHR]);
            }
            Some(w)
        }
        Stage::Pixel => {
            put(&mut cx.b.exec_modes, op::EXEC_MODE, &[main_fn, 7]); // OriginUpperLeft
            if quad_loop {
                cx.b.capability(crate::builder::cap::QUAD_CONTROL_KHR);
                cx.b.extension("SPV_KHR_quad_control");
                cx.b.extension("SPV_KHR_maximal_reconvergence");
                for mode in [
                    execution_mode::QUAD_DERIVATIVES_KHR,
                    execution_mode::REQUIRE_FULL_QUADS_KHR,
                    execution_mode::MAXIMALLY_RECONVERGES_KHR,
                ] {
                    put(&mut cx.b.exec_modes, op::EXEC_MODE, &[main_fn, mode]);
                }
            }
            if cx.outputs.iter().any(|slot| slot.builtin == Some("FragDepth")) {
                put(&mut cx.b.exec_modes, op::EXEC_MODE, &[main_fn, 12]); // DepthReplacing
            }
            None
        }
        _ => None,
    };
    let required_subgroup_size = (wave == WaveModel::Subgroup && input.wave32 && !cx.projects_wave()).then_some(32);
    let lds_dwords = cx.workgroup_dwords();
    let Ctx { b, descriptors, push_fields, inputs, outputs, vertex_inputs, mut notes, .. } = cx;
    let push_dwords = push_fields.iter().map(|f| f.at + f.dwords).max().unwrap_or(0);
    let spirv = if crate::ngg::mesh_lower::is_mesh(input) {
        crate::ngg::mesh_lower::assemble(b, main_fn, fn_ty)
    } else if input.stage == Stage::Compute && input.key.family == 5 && matches!(input.key.ordinal, 277 | 278) {
        // Retail deferred_tiled masks/bounds. An ID selects candidates, never the proof:
        // audit the final emitted shader (including engine-witnessed descriptor types).
        b.assemble_integer_compute(main_fn, fn_ty, &mut notes)
    } else {
        b.assemble(input.stage.execution_model(), main_fn, fn_ty)
    };
    Ok(Lowered {
        stage: input.stage,
        key: input.key,
        spirv,
        workgroup,
        wave,
        required_subgroup_size,
        descriptors,
        push: crate::api::PushLayout { dwords: push_dwords, fields: push_fields },
        vertex_inputs,
        vertex_fetches,
        inputs,
        outputs,
        uses_lds_dwords: lds_dwords,
        fingerprint: fnv1a64(&input.code[..prog.code_len as usize]),
        notes,
        single_sample_contract,
        requires_fragment_quad_control: quad_loop,
    })
}

fn emit_inst(cx: &mut Ctx<'_>, idx: usize) -> Result<()> {
    let i = cx.prog.ins[idx];
    cx.cur = idx;
    if matches!(i.pc, 0x19c4 | 0x1f6c) && cx.scratch.contains_key("wind_lanes_enabled") {
        crate::wind_probe::emit(cx, i.pc);
    }
    if let Some(section) = cx.scratch.get("pixel_interlock").and_then(|v| v.downcast_ref::<crate::interlock::Section>()) {
        if i.pc == section.begin {
            cx.b.emit_void(crate::interlock::BEGIN, &[]);
        } else if i.pc == section.end {
            cx.b.emit_void(crate::interlock::END, &[]);
        }
    }
    // r388 follow-up 4: arm-entry gradients of implicit-LOD samples inside per-lane arms (before EXEC narrows)
    crate::mem::arm_grad::capture(cx, idx)?;
    if cx.lower_wave_step(idx, &i) {
        return Ok(());
    }
    let h = claimant(&i).context("unclaimed instruction")?;
    h.lower(cx, idx, &i).with_context(|| format!("{}: lowering {} at {:#x}", h.name(), i.name, i.pc))
}

fn emit_block(cx: &mut Ctx<'_>, cfg: &Cfg, b: usize) -> Result<()> {
    let blk = &cfg.blocks[b];
    for idx in blk.first..=blk.last {
        emit_inst(cx, idx)?;
    }
    Ok(())
}

/// bool id of a branch condition, evaluated at the end of the branching block.
fn cond_value(cx: &mut Ctx<'_>, kind: CondKind) -> u32 {
    match kind {
        CondKind::Scc0 | CondKind::Scc1 => {
            let s = cx.scc();
            let nz = cx.b.to_bool(s);
            if kind == CondKind::Scc1 { nz } else { cx.b.not_bool(nz) }
        }
        CondKind::Vccz => cx.mask_zero(VCC),
        CondKind::Vccnz => {
            let z = cx.mask_zero(VCC);
            cx.b.not_bool(z)
        }
        CondKind::Execz => cx.mask_zero(EXEC),
        CondKind::Execnz => {
            let z = cx.mask_zero(EXEC);
            cx.b.not_bool(z)
        }
    }
}

fn emit_return(cx: &mut Ctx<'_>) -> Result<()> {
    for h in HANDLERS {
        h.at_end(cx).with_context(|| format!("{} at_end", h.name()))?;
    }
    cx.b.ret();
    Ok(())
}

fn ensure_open(cx: &mut Ctx<'_>) {
    if !cx.b.block_open {
        // code after a terminator inside one sequence is dead; give it a label of its own
        let l = cx.b.id();
        cx.b.label(l);
    }
}

/// `loops`: (continue label, merge label) of the enclosing loops, innermost last.
fn emit_node(cx: &mut Ctx<'_>, cfg: &Cfg, n: &Node, loops: &mut Vec<(u32, u32)>) -> Result<()> {
    match n {
        Node::Seq(v) => {
            for x in v {
                emit_node(cx, cfg, x, loops)?;
            }
        }
        Node::Block(b) => {
            ensure_open(cx);
            emit_block(cx, cfg, *b)?;
        }
        Node::If { kind, then, els } => {
            ensure_open(cx);
            let empty = |x: &Node| matches!(x, Node::Seq(v) if v.is_empty());
            if empty(then) && empty(els) {
                return Ok(());
            }
            let c = cond_value(cx, *kind);
            let merge = cx.b.id();
            let tl = if empty(then) { merge } else { cx.b.id() };
            let el = if empty(els) { merge } else { cx.b.id() };
            cx.b.selection_merge(merge);
            cx.b.cond_branch(c, tl, el);
            for (arm, l) in [(then, tl), (els, el)] {
                if l == merge {
                    continue;
                }
                cx.b.label(l);
                emit_node(cx, cfg, arm, loops)?;
                if cx.b.block_open {
                    cx.b.branch(merge);
                }
            }
            cx.b.label(merge);
        }
        Node::Loop { body } => {
            ensure_open(cx);
            let (hdr, bl, cont, merge) = (cx.b.id(), cx.b.id(), cx.b.id(), cx.b.id());
            cx.b.branch(hdr);
            cx.b.label(hdr);
            cx.b.loop_merge(merge, cont);
            cx.b.branch(bl);
            cx.b.label(bl);
            loops.push((cont, merge));
            emit_node(cx, cfg, body, loops)?;
            loops.pop();
            if cx.b.block_open {
                cx.b.unreachable();
            }
            cx.b.label(cont);
            cx.b.branch(hdr);
            cx.b.label(merge);
        }
        Node::Break => {
            ensure_open(cx);
            let &(_, m) = loops.last().context("break outside a loop")?;
            cx.b.branch(m);
        }
        Node::Continue => {
            ensure_open(cx);
            let &(c, _) = loops.last().context("continue outside a loop")?;
            cx.b.branch(c);
        }
        Node::Return => {
            ensure_open(cx);
            emit_return(cx)?;
        }
    }
    Ok(())
}

/// Uniform `pc` switch in a loop (valid for any CFG: the selector is wave-uniform).
fn emit_state_machine(cx: &mut Ctx<'_>, cfg: &Cfg) -> Result<()> {
    let t = cx.b.t_u32;
    let z = cx.b.ku(0);
    let pc_var = cx.b.func_var(t, Some(z));
    let n = cfg.blocks.len();
    let exit_pc = n as u32;
    let labels: Vec<u32> = (0..n).map(|_| cx.b.id()).collect();
    let (header, swblock, swmerge, cont, merge) = (cx.b.id(), cx.b.id(), cx.b.id(), cx.b.id(), cx.b.id());
    cx.b.branch(header);
    cx.b.label(header);
    cx.b.loop_merge(merge, cont);
    cx.b.branch(swblock);
    cx.b.label(swblock);
    let pc = cx.b.load(t, pc_var);
    cx.b.selection_merge(swmerge);
    let mut ops = vec![pc, swmerge];
    for (k, l) in labels.iter().enumerate() {
        ops.push(k as u32);
        ops.push(*l);
    }
    cx.b.emit_void(op::SWITCH, &ops);
    cx.b.block_open = false;
    for bi in 0..n {
        cx.b.label(labels[bi]);
        emit_block(cx, cfg, bi)?;
        let new_pc = match cfg.blocks[bi].term {
            Term::End => {
                emit_return(cx)?;
                continue;
            }
            Term::Fall(x) | Term::Jump(x) => cx.b.ku(x as u32),
            Term::Cond { kind, taken, fall } => {
                let c = cond_value(cx, kind);
                let (a, f) = (cx.b.ku(taken as u32), cx.b.ku(fall as u32));
                cx.b.emit(op::SELECT, t, &[c, a, f])
            }
        };
        cx.b.store(pc_var, new_pc);
        cx.b.branch(swmerge);
    }
    cx.b.label(swmerge);
    cx.b.branch(cont);
    cx.b.label(cont);
    let pc = cx.b.load(t, pc_var);
    let ex = cx.b.ku(exit_pc);
    let done = cx.b.ucmp(op::I_EQUAL, pc, ex);
    cx.b.cond_branch(done, merge, header);
    cx.b.label(merge);
    cx.b.unreachable();
    Ok(())
}
