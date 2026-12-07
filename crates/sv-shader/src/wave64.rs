//! Exact logical compute waves without a dependency on native subgroup size or packing.
//!
//! The source partitions X-major local invocations into consecutive waves. Each
//! wave owns its scratch range and has its own scalar state and EXEC. Vulkan
//! workgroup barriers, unlike RDNA scalar branches, must rendezvous *all* waves.
use crate::api::{Stage, StageInput};
use crate::builder::{Builder, builtin, op, sc};
use crate::cfg::{Cfg, Term};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst};
use anyhow::{Result, ensure};
use std::collections::BTreeSet;

mod partial;
mod phase;
mod zero_half;

pub(crate) fn width(wave32: bool) -> u32 {
    if wave32 { 32 } else { 64 }
}

/// The minimum Vulkan limit is not assumed to be the runtime device limit. Bound
/// the NEW shared allocation and scheduling to normal RDNA2 workgroups, without
/// rewriting the source LocalSize or inventing workgroup metadata.
pub(crate) fn geometry(input: &StageInput<'_>) -> Result<(u32, u32)> {
    ensure!(
        input.stage == Stage::Compute,
        "workgroup transport is compute-only"
    );
    let workgroup = input
        .compute
        .as_ref()
        .map(|c| c.workgroup)
        .ok_or_else(|| anyhow::anyhow!("missing compute workgroup dimensions"))?;
    let lanes = workgroup
        .into_iter()
        .try_fold(1, u32::checked_mul)
        .unwrap_or(0);
    ensure!(
        (1..=1024).contains(&lanes),
        "invalid RDNA2 workgroup dimensions {workgroup:?}"
    );
    let width = width(input.wave32);
    ensure!(
        !input.wave32 || lanes <= width || lanes % width == 0,
        "no exact multi-wave schedule for {lanes} invocations with a partial Wave32 tail"
    );
    Ok((lanes, width))
}

pub(crate) struct Transport {
    lane: u32,
    base: u32,
    linear: u32,
    /// Number of invocations launched in *this* logical wave (invariant within it).
    live_lanes: u32,
    total: u32,
    width: u32,
    words: u32,
    values: Option<u32>,
    masks: Option<u32>,
    /// r47-n4: one workgroup dword for the loop rendezvous ([`Transport::any`]).
    flag: Option<u32>,
}

impl Transport {
    pub(crate) fn init(cx: &mut Ctx<'_>, total: u32, width: u32) -> (Self, (u32, u32)) {
        let t = cx.b.t_u32;
        let index = cx.builtin_var(builtin::LOCAL_INVOCATION_INDEX, sc::INPUT, t);
        let b = &mut cx.b;
        let linear = b.load(t, index);
        let k_mask = b.ku(width - 1);
        let k_base = b.ku(!(width - 1));
        let lane = b.bin(op::BITWISE_AND, linear, k_mask);
        let base = b.bin(op::BITWISE_AND, linear, k_base);
        let n_tail = (total - 1) % width + 1;
        let full = u64::MAX >> (64 - width);
        let tail = u64::MAX >> (64 - n_tail);
        let tail_count = b.ku(n_tail);
        let tail_lo = b.ku(tail as u32);
        let tail_hi = b.ku((tail >> 32) as u32);
        let (live_lanes, lo, hi) = if total > width && n_tail < width {
            let last_base = b.ku(total - n_tail);
            let last = b.ucmp(op::I_EQUAL, base, last_base);
            let width_const = b.ku(width);
            let full_lo = b.ku(full as u32);
            let full_hi = b.ku((full >> 32) as u32);
            (b.emit(op::SELECT, t, &[last, tail_count, width_const]),
             b.emit(op::SELECT, t, &[last, tail_lo, full_lo]),
             b.emit(op::SELECT, t, &[last, tail_hi, full_hi]))
        } else {
            (tail_count, tail_lo, tail_hi)
        };
        let transport = Self {
            lane,
            base,
            linear,
            live_lanes,
            total,
            width,
            words: total.div_ceil(width) * (width / 32),
            values: None,
            masks: None,
            flag: None,
        };
        (transport, (lo, hi))
    }

    pub(crate) fn lane(&self) -> u32 {
        self.lane
    }
    pub(crate) fn partial(&self) -> bool {
        self.total % self.width != 0
    }

    pub(crate) fn scratch_dwords(&self) -> u32 {
        (if self.values.is_some() { self.total } else { 0 })
            + (if self.masks.is_some() { self.words } else { 0 })
            + u32::from(self.flag.is_some())
    }

    fn scratch(b: &mut Builder, var: &mut Option<u32>, len: u32) -> u32 {
        *var.get_or_insert_with(|| {
            let arr = b.array(b.t_u32, len, None);
            b.global_var(sc::WORKGROUP, arr)
        })
    }

    /// Publish this instruction's VGPR snapshot before any lane may read it.
    /// The second rendezvous prevents overwriting while old readers are live.
    pub(crate) fn read(&mut self, b: &mut Builder, value: u32, source: u32) -> u32 {
        let t = b.t_u32;
        let values = Self::scratch(b, &mut self.values, self.total);
        let ptr = b.ptr_to(sc::WORKGROUP, t, values, &[self.linear]);
        b.store(ptr, value);
        b.barrier();
        let mask = b.ku(self.width - 1);
        let source = b.bin(op::BITWISE_AND, source, mask);
        let source = if self.partial() {
            // Raw readlane/FI in a short wave are checked at admission. Other
            // callers use EXEC or lane presence to discard unavailable sources;
            // keep their speculative reads in bounds by using lane zero.
            let z = b.ku(0);
            let launched = b.ucmp(op::U_LESS_THAN, source, self.live_lanes);
            b.emit(op::SELECT, t, &[launched, source, z])
        } else {
            source
        };
        let index = b.bin(op::I_ADD, self.base, source);
        let ptr = b.ptr_to(sc::WORKGROUP, t, values, &[index]);
        let result = b.load(t, ptr);
        b.barrier();
        result
    }

    /// Workgroup-uniform OR of a per-wave bool (`cond` is identical in every invocation of a logical wave).
    /// Every invocation of every wave must execute this together (uniform control flow); three rendezvous
    /// make the reset, the contributions and the reads of consecutive calls non-overlapping.
    pub(crate) fn any(&mut self, b: &mut Builder, cond: u32) -> u32 {
        let t = b.t_u32;
        let flag = Self::scratch(b, &mut self.flag, 1);
        let (z, one, workgroup) = (b.ku(0), b.ku(1), b.ku(2));
        let ptr = b.ptr_to(sc::WORKGROUP, t, flag, &[z]);
        let leader = b.ucmp(op::I_EQUAL, self.linear, z);
        let _: Result<()> = b.guarded(leader, |b| {
            b.emit(op::ATOMIC_EXCHANGE, t, &[ptr, workgroup, z, z]);
            Ok(())
        });
        b.barrier();
        let _: Result<()> = b.guarded(cond, |b| {
            b.emit(op::ATOMIC_OR, t, &[ptr, workgroup, z, one]);
            Ok(())
        });
        b.barrier();
        let v = b.emit(op::ATOMIC_LOAD, t, &[ptr, workgroup, z]);
        b.barrier();
        b.ucmp(op::I_NOT_EQUAL, v, z)
    }

    /// Lane bits OR into the two dwords for their own wave. Every wave executes
    /// this sequence together, including lanes with title EXEC=0.
    pub(crate) fn ballot(&mut self, b: &mut Builder, bit: u32) -> (u32, u32) {
        let t = b.t_u32;
        let masks = Self::scratch(b, &mut self.masks, self.words);
        let (z, one, five, k31, workgroup) = (b.ku(0), b.ku(1), b.ku(5), b.ku(31), b.ku(2));
        let base_word = b.bin(op::SHIFT_RIGHT_LOGICAL, self.base, five);
        let lo_p = b.ptr_to(sc::WORKGROUP, t, masks, &[base_word]);
        let hi_p = if self.width == 64 {
            let next_word = b.bin(op::I_ADD, base_word, one);
            Some(b.ptr_to(sc::WORKGROUP, t, masks, &[next_word]))
        } else {
            None
        };
        let leader = b.ucmp(op::I_EQUAL, self.lane, z);
        // Clear atomically (also on a tail wave with no upper-half writers).
        // This arm reconverges before its workgroup barrier.
        let _: Result<()> = b.guarded(leader, |b| {
            b.emit(op::ATOMIC_EXCHANGE, t, &[lo_p, workgroup, z, z]);
            if let Some(p) = hi_p {
                b.emit(op::ATOMIC_EXCHANGE, t, &[p, workgroup, z, z]);
            }
            Ok(())
        });
        b.barrier();
        let index = b.bin(op::SHIFT_RIGHT_LOGICAL, self.linear, five);
        let shift = b.bin(op::BITWISE_AND, self.lane, k31);
        let contribution = b.bin(op::SHIFT_LEFT, bit, shift);
        let ptr = b.ptr_to(sc::WORKGROUP, t, masks, &[index]);
        b.emit(op::ATOMIC_OR, t, &[ptr, workgroup, z, contribution]);
        b.barrier();
        let lo = b.emit(op::ATOMIC_LOAD, t, &[lo_p, workgroup, z]);
        let hi = hi_p.map_or(z, |p| b.emit(op::ATOMIC_LOAD, t, &[p, workgroup, z]));
        b.barrier();
        (lo, hi)
    }
}

/// Logical waves may disagree on SCC/EXEC and hence branch independently.
/// For a multi-wave workgroup, a forward CFG admits a topological sweep: every
/// invocation visits every Vulkan block site in the same order, but each wave
/// only commits operations along its *own* source CFG edges. Original barriers
/// must still have matching arrival epochs for all live waves, as proven below.
pub(crate) fn validate_schedule(cx: &Ctx<'_>, cfg: &Cfg) -> Result<()> {
    let (lanes, width) = geometry(cx.input)?;
    let tail = lanes % width;
    if tail != 0 {
        if lanes > width {
            partial::validate(cx, cfg, tail, None)?;
            for idx in cfg.blocks.iter().flat_map(|b| b.first..=b.last) {
                let i = &cx.prog.ins[idx];
                if i.name == "v_readlane_b32" && !readlane_in_tail(i, width, tail) {
                    return Err(cx.unsupported(idx, "unmasked readlane may address an unlaunched lane of a partial workgroup wave"));
                }
            }
        }
        for idx in cfg.blocks.iter().flat_map(|b| b.first..=b.last) {
            let i = &cx.prog.ins[idx];
            // The Wave handler checks raw readlane (but allows proven spills).
            let fetch_inactive_permlane = matches!(i.name, "v_permlane16_b32" | "v_permlanex16_b32")
                && i.w[0] & (1 << 11) != 0;
            let fetch_inactive_dpp = (lanes > width || cx.scratch.contains_key(zero_half::KEY)) && i.dpp_sdwa().is_some_and(|(tag, ext)| {
                tag == 234 || (tag == 250 && ext & (1 << 18) != 0)
            });
            if fetch_inactive_permlane || fetch_inactive_dpp {
                return Err(cx.unsupported(idx,
                    "unmasked lane exchange may select an unlaunched lane of a partial workgroup wave"));
            }
        }
    }
    Ok(())
}

fn readlane_in_tail(i: &Inst, width: u32, tail: u32) -> bool {
    matches!(crate::decode::src9(i.vop3_src_raw(1), i.lit()),
        Ok(crate::decode::Src::K(k, _)) if k & (width - 1) < tail)
}

pub(crate) fn validate_readlanes(cx: &mut Ctx<'_>, cfg: &Cfg, is_spill: impl Fn(&Ctx<'_>, usize) -> bool) -> Result<()> {
    let (lanes, width) = geometry(cx.input)?;
    let tail = lanes % width;
    if tail == 0 { return Ok(()); }
    let mut zeros = None;
    for idx in cfg.blocks.iter().flat_map(|b| b.first..=b.last) {
        let i = &cx.prog.ins[idx];
        if i.name != "v_readlane_b32" || is_spill(cx, idx) { continue; }
        if readlane_in_tail(i, width, tail) { continue; }
        if zeros.is_none() && lanes == 32 && width == 64 {
            if let Some((stripe, proven)) = zero_half::prove(cx.prog, cfg) {
                partial::validate(cx, cfg, tail, Some(&stripe))?;
                zeros = Some(proven);
            }
        }
        if !zeros.as_ref().is_some_and(|reads| reads.contains(&idx)) {
            return Err(cx.unsupported(idx, "unmasked readlane may address an unlaunched lane of a partial workgroup wave"));
        }
    }
    if let Some(zeros) = zeros {
        cx.note(format!("folded {} proven +0 reads from the unlaunched upper half of a 32-invocation Wave64 reduction", zeros.len()));
        cx.scratch.insert(zero_half::KEY, Box::new(zeros));
    }
    Ok(())
}

pub(crate) fn proven_zero_readlane(cx: &Ctx<'_>, idx: usize) -> bool {
    cx.scratch.get(zero_half::KEY).and_then(|v| v.downcast_ref::<BTreeSet<usize>>()).is_some_and(|reads| reads.contains(&idx))
}

fn validate_static_schedule(cx: &Ctx<'_>, cfg: &Cfg) -> Result<()> {
    let uniform = crate::sgpr_uniform::uniform_branches(cx.prog, cfg, cx.input);
    validate_loops(cx, cfg, &uniform)?;
    // Barrier counts must agree between waves. Waves can only differ at a branch that is not proven
    // workgroup-uniform. After such a branch both sides reconverge at its immediate post-dominator, so no title
    // barrier may lie in the divergent region [branch, post-dominator) (a possibly skipped barrier is an exact
    // refusal, never an implicit hoist); a post-dominator that does not exist is the program exit. A uniform
    // branch may skip a barrier because every wave skips it together.
    let n = cfg.blocks.len();
    let has_barrier: Vec<Option<usize>> = cfg.blocks.iter().map(|b| {
        (b.first..=b.last).find(|&k| cx.prog.ins[k].name == "s_barrier")
    }).collect();
    if has_barrier.iter().all(Option::is_none) {
        return Ok(());
    }
    // pdom[b] = {b} u (intersection over successors); blocks without successors post-dominate only themselves.
    let full: BTreeSet<usize> = (0..n).collect();
    let mut pdom: Vec<BTreeSet<usize>> = vec![full; n];
    loop {
        let mut changed = false;
        for bi in (0..n).rev() {
            let succ = &cfg.blocks[bi].succ;
            let mut p = if succ.is_empty() {
                BTreeSet::new()
            } else {
                succ.iter().skip(1).fold(pdom[succ[0]].clone(), |acc, &s| &acc & &pdom[s])
            };
            p.insert(bi);
            if p != pdom[bi] {
                pdom[bi] = p;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (bi, block) in cfg.blocks.iter().enumerate() {
        let Term::Cond { taken, fall, .. } = block.term else { continue };
        if uniform[bi] {
            continue;
        }
        let strict: BTreeSet<usize> = pdom[bi].iter().copied().filter(|&d| d != bi).collect();
        let join = strict.iter().copied().find(|&d| pdom[d] == strict);
        let find = |from: usize| -> Option<usize> {
            let mut seen = BTreeSet::new();
            let mut work = vec![from];
            while let Some(x) = work.pop() {
                if Some(x) == join || !seen.insert(x) {
                    continue;
                }
                if let Some(idx) = has_barrier[x] {
                    return Some(idx);
                }
                work.extend(cfg.blocks[x].succ.iter().copied());
            }
            None
        };
        let (a, b) = (find(taken), find(fall));
        // The divergent tail could terminate without a barrier, but its final
        // LDS writes must still precede release of the waiting waves. Use the
        // dynamic schedule even for a bypass ending in s_endpgm.
        if let Some(idx) = a.or(b) {
            return Err(cx.unsupported(idx, format!(
                "a source CFG path can bypass title s_barrier inside the divergent region of the branch at {:#x}; no workgroup-uniform barrier proof",
                cx.prog.ins[block.last].pc)));
        }
    }
    Ok(())
}

/// r47-n4 loop rendezvous contract. Every backedge must close a natural loop whose body is the contiguous
/// block range `[header, last]` (so a sweep over the range visits the body in a source-forward order), whose
/// exits all leave forward past the range, and which nests properly with the other loops. Original title
/// barriers require uniform trip counts and must be reached on every header-to-latch path.
fn validate_loops(cx: &Ctx<'_>, cfg: &Cfg, uniform: &[bool]) -> Result<()> {
    for (bi, block) in cfg.blocks.iter().enumerate() {
        for &s in block.succ.iter().filter(|&&s| s <= bi) {
            if !cfg.loops.iter().any(|l| l.header == s && l.body.contains(&bi)) {
                return Err(cx.unsupported(block.last,
                    "exact multi-wave workgroup transport: a CFG backedge does not close a natural loop (irreducible flow)"));
            }
        }
    }
    let mut spans: Vec<(usize, usize)> = vec![];
    for l in &cfg.loops {
        let last = *l.body.iter().next_back().expect("a loop has a body");
        let at = cfg.blocks[l.header].last;
        if l.header != *l.body.iter().next().unwrap() || l.body.len() != last - l.header + 1 {
            return Err(cx.unsupported(at,
                "exact multi-wave workgroup transport: loop body is not a contiguous block range starting at its header"));
        }
        if l.exits.iter().any(|&x| x <= last) {
            return Err(cx.unsupported(at,
                "exact multi-wave workgroup transport: a loop exit re-enters the loop's block range"));
        }
        // A title barrier inside a loop is exact only when every wave executes it the same number of times:
        // (1) every conditional branch that leaves the body or closes the loop is proven workgroup-uniform
        // (`sgpr_uniform`), so all waves take the same trip count; (2) each body barrier lies on every
        // header-to-latch path, so a divergent (EXEC/VCC) diamond inside the body reconverges before it and
        // every wave reaches it once per iteration.
        let nonuniform_control = l.body.iter().copied().find(|&bi| {
            let Term::Cond { taken, fall, .. } = cfg.blocks[bi].term else { return false };
            let leaves = [taken, fall].iter().any(|s| !l.body.contains(s) || *s == l.header);
            leaves && !uniform[bi]
        });
        let every_iteration = barriers_on_every_iteration(cx, cfg, l);
        let all_uniform = nonuniform_control.is_none() && every_iteration;
        let why = match nonuniform_control {
            Some(bi) => format!("the loop-control branch at {:#x} is not proven workgroup-uniform", cx.prog.ins[cfg.blocks[bi].last].pc),
            None => "a body barrier is not on every header-to-latch path".to_string(),
        };
        for &bi in &l.body {
            let b = &cfg.blocks[bi];
            if let Some(idx) = (b.first..=b.last).find(|&k| cx.prog.ins[k].name == "s_barrier").filter(|_| !all_uniform) {
                return Err(cx.unsupported(idx,
                    format!("exact multi-wave workgroup transport: title s_barrier inside a loop but {why} (barriers are matched by arrival count)")));
            }
            // A branch out of the range must go forward; nothing in the range may be entered except through the header.
            if bi != l.header && b.pred.iter().any(|p| !l.body.contains(p)) {
                return Err(cx.unsupported(b.first,
                    "exact multi-wave workgroup transport: loop entered other than through its header"));
            }
        }
        spans.push((l.header, last));
    }
    for (k, &(a0, a1)) in spans.iter().enumerate() {
        for &(b0, b1) in &spans[k + 1..] {
            let disjoint = a1 < b0 || b1 < a0;
            let nested = (a0 < b0 && b1 <= a1) || (b0 < a0 && a1 <= b1);
            if !disjoint && !nested {
                return Err(cx.unsupported(cfg.blocks[a0.min(b0)].last,
                    "exact multi-wave workgroup transport: loops share a header or overlap without nesting"));
            }
        }
    }
    Ok(())
}

/// Every title barrier of the loop body is on every forward path from the header to every latch.
fn barriers_on_every_iteration(cx: &Ctx<'_>, cfg: &Cfg, l: &crate::cfg::Loop) -> bool {
    let mut through: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    let mut all = vec![];
    for &bi in &l.body {
        let b = &cfg.blocks[bi];
        let mut common: Option<Vec<usize>> = None;
        if bi != l.header {
            for &p in b.pred.iter().filter(|&&p| p < bi && l.body.contains(&p)) {
                let t = through.get(&p).cloned().unwrap_or_default();
                common = Some(match common {
                    None => t,
                    Some(mut c) => {
                        c.retain(|x| t.contains(x));
                        c
                    }
                });
            }
        }
        let mut common = common.unwrap_or_default();
        for idx in b.first..=b.last {
            if cx.prog.ins[idx].name == "s_barrier" {
                common.push(idx);
                all.push(idx);
            }
        }
        through.insert(bi, common);
    }
    l.latches.iter().all(|lt| all.iter().all(|a| through.get(lt).is_some_and(|t| t.contains(a))))
}

/// These are register-only handlers that can request shared exchanges. Run their
/// plumbing for every wave, while predicating committed writes on source PC.
/// Inactive-wave speculative register operations cannot touch title memory.
fn converged_register_op(i: &Inst) -> bool {
    matches!(
        i.enc,
        Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC
    ) || i.name == "ds_swizzle_b32"
}

/// Emit one instance of each source block, in a topological order, with the
/// scalar PC replicated per wave. No native branch or early return can cause
/// a logical wave to miss a synthetic workgroup rendezvous. A natural loop (r47-n4)
/// becomes a native loop that re-sweeps its block range until no logical wave
/// is at the loop header any more (a workgroup-wide OR, so every wave takes the
/// same number of sweeps and every in-loop rendezvous stays uniform); a wave
/// that already left the loop is not at any body block and commits nothing.
pub(crate) fn emit_schedule(
    cx: &mut Ctx<'_>,
    cfg: &Cfg,
    emit_inst: impl Fn(&mut Ctx<'_>, usize) -> Result<()>,
    cond_value: impl Fn(&mut Ctx<'_>, crate::cfg::CondKind) -> u32,
) -> Result<()> {
    if let Err(reason) = validate_static_schedule(cx, cfg) {
        let has_barrier = cfg.blocks.iter().any(|b| {
            (b.first..=b.last).any(|k| cx.prog.ins[k].name == "s_barrier")
        });
        if !has_barrier {
            return Err(reason);
        }
        if crate::ngg::mesh_lower::outputs_site(cx).is_some() {
            return Err(reason.context("mesh stage needs the barrier-phase schedule, which has no uniform SetMeshOutputs site"));
        }
        return phase::emit(cx, cfg, &emit_inst, &cond_value);
    }
    let t = cx.b.t_u32;
    let zero = cx.b.ku(0);
    let pcv = cx.b.func_var(t, Some(zero));
    emit_range(cx, cfg, 0, cfg.blocks.len(), None, pcv, &emit_inst, &cond_value)
}

#[allow(clippy::too_many_arguments)]
fn emit_range(
    cx: &mut Ctx<'_>,
    cfg: &Cfg,
    lo: usize,
    hi: usize,
    open: Option<usize>,
    pcv: u32,
    emit_inst: &impl Fn(&mut Ctx<'_>, usize) -> Result<()>,
    cond_value: &impl Fn(&mut Ctx<'_>, crate::cfg::CondKind) -> u32,
) -> Result<()> {
    let mut bi = lo;
    while bi < hi {
        let lp = cfg.loops.iter().find(|l| l.header == bi && open != Some(bi));
        if let Some(l) = lp {
            let last = *l.body.iter().next_back().expect("a loop has a body");
            let (hdr, body, cont, merge) = (cx.b.id(), cx.b.id(), cx.b.id(), cx.b.id());
            cx.b.branch(hdr);
            cx.b.label(hdr);
            cx.b.loop_merge(merge, cont);
            cx.b.branch(body);
            cx.b.label(body);
            emit_range(cx, cfg, bi, last + 1, Some(bi), pcv, emit_inst, cond_value)?;
            let t = cx.b.t_u32;
            let pc = cx.b.load(t, pcv);
            let key = cx.b.ku(bi as u32);
            let again = cx.b.ucmp(op::I_EQUAL, pc, key);
            let more = cx.wave_any(again);
            cx.b.branch(cont);
            cx.b.label(cont);
            cx.b.cond_branch(more, hdr, merge);
            cx.b.label(merge);
            bi = last + 1;
        } else {
            emit_block(cx, cfg, bi, pcv, emit_inst, cond_value)?;
            bi += 1;
        }
    }
    Ok(())
}

fn emit_block(
    cx: &mut Ctx<'_>,
    cfg: &Cfg,
    bi: usize,
    pcv: u32,
    emit_inst: &impl Fn(&mut Ctx<'_>, usize) -> Result<()>,
    cond_value: &impl Fn(&mut Ctx<'_>, crate::cfg::CondKind) -> u32,
) -> Result<()> {
    let t = cx.b.t_u32;
    let exit = cx.b.ku(cfg.blocks.len() as u32);
    let block = &cfg.blocks[bi];
    if crate::ngg::mesh_lower::outputs_site(cx) == Some(bi) {
        // r66 mesh: SetMeshOutputsEXT needs workgroup-uniform control flow, which every sweep site provides.
        crate::ngg::mesh_lower::emit_set_outputs(cx);
    }
    let pc = cx.b.load(t, pcv);
    let key = cx.b.ku(bi as u32);
    let entered = cx.b.ucmp(op::I_EQUAL, pc, key);
    emit_ops(cx, block.first..block.last + 1, entered, emit_inst)?;
    emit_advance(cx, block.term, pcv, entered, exit, cond_value);
    Ok(())
}

fn emit_ops(
    cx: &mut Ctx<'_>,
    range: std::ops::Range<usize>,
    entered: u32,
    emit_inst: &impl Fn(&mut Ctx<'_>, usize) -> Result<()>,
) -> Result<()> {
    let mut idx = range.start;
    while idx < range.end {
        let i = &cx.prog.ins[idx];
        if i.name == "s_barrier" {
            emit_inst(cx, idx)?;
            idx += 1;
        } else if converged_register_op(i) {
            cx.wave_block_guard = Some(entered);
            emit_inst(cx, idx)?;
            cx.wave_block_guard = None;
            idx += 1;
        } else {
            let begin = idx;
            idx += 1;
            while idx < range.end {
                let i = &cx.prog.ins[idx];
                if i.name == "s_barrier" || converged_register_op(i) {
                    break;
                }
                idx += 1;
            }
            cx.guarded(entered, |cx| {
                for k in begin..idx {
                    let barriers = cx.b.barriers;
                    emit_inst(cx, k)?;
                    if barriers != cx.b.barriers || !cx.b.block_open {
                        return Err(cx.unsupported(k,
                            "handler emitted an unclassified rendezvous or terminator inside a wave-only CFG arm"));
                    }
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

fn emit_advance(
    cx: &mut Ctx<'_>,
    term: Term,
    pcv: u32,
    entered: u32,
    exit: u32,
    cond_value: &impl Fn(&mut Ctx<'_>, crate::cfg::CondKind) -> u32,
) {
    let t = cx.b.t_u32;
    let advanced = match term {
        Term::End => exit,
        Term::Fall(x) | Term::Jump(x) => cx.b.ku(x as u32),
        Term::Cond { kind, taken, fall } => {
            let cond = cond_value(cx, kind);
            let (a, b) = (cx.b.ku(taken as u32), cx.b.ku(fall as u32));
            cx.b.emit(op::SELECT, t, &[cond, a, b])
        }
    };
    let pc = cx.b.load(t, pcv);
    let next = cx.b.emit(op::SELECT, t, &[entered, advanced, pc]);
    cx.b.store(pcv, next);
}

#[cfg(test)]
mod tests {
    use crate::{ComputeIn, Options, Stage, StageInput, StageKey, WaveModel, builder::op};

    const CMPX: u32 = 0x7da80283; // v_cmpx_gt_u32 3, v1 (only the first wave in 16x16)
    const END: u32 = 0xbf81_0000;
    const BARRIER: u32 = 0xbf8a_0000;
    const READ_FIRST: u32 = 0x7e000501; // v_readfirstlane_b32 s0, v1
    const READ_LANE: [u32; 2] = [0xd7600002, 0x00014100]; // s2 <- v0[32]

    fn compute(words: &[u32], workgroup: [u32; 3]) -> anyhow::Result<crate::Lowered> {
        let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut input = StageInput::new(StageKey::default(), Stage::Compute, &code);
        input.compute = Some(ComputeIn {
            workgroup,
            workitem_id_components: 3,
            ..Default::default()
        });
        crate::lower(
            &input,
            &Options {
                wave: WaveModel::Workgroup,
                ..Default::default()
            },
        )
    }

    #[test]
    fn multiwave_keeps_local_size_and_uses_no_native_subgroup_transport() {
        let lowered = compute(
            &[CMPX, 0xbf880002, CMPX, READ_FIRST, BARRIER, END],
            [16, 16, 1],
        )
        .unwrap();
        assert_eq!(lowered.workgroup, Some([16, 16, 1]));
        assert_eq!(lowered.required_subgroup_size, None);
        assert_eq!(lowered.uses_lds_dwords, 256 + 8); // 256 snapshots, 4x2 mask dwords
        let mut at = 5;
        let mut barriers = 0;
        while at < lowered.spirv.len() {
            let w = lowered.spirv[at];
            let opcode = w as u16;
            assert_ne!(opcode, op::GROUP_NON_UNIFORM_BALLOT);
            assert_ne!(opcode, op::GROUP_NON_UNIFORM_SHUFFLE);
            barriers += usize::from(opcode == op::CONTROL_BARRIER);
            at += (w >> 16) as usize;
        }
        assert!(
            barriers > 1,
            "both logical ballot sites need workgroup exchange"
        );
    }

    #[test]
    fn multiwave_aligns_barriers_by_arrival_not_source_pc() {
        // EXECZ skips the first barrier. Waves at different PCs rendezvous,
        // then the shorter arm terminates and drops out of the next phase.
        let lowered = compute(&[CMPX, 0xbf880001, BARRIER, BARRIER, END], [16, 16, 1]).unwrap();
        assert!(lowered.notes.iter().any(|n| n.contains("dynamic barrier phases")));
        assert_eq!(lowered.workgroup, Some([16, 16, 1]));
    }

    #[test]
    fn multiwave_allows_a_barrier_bypass_that_only_ends_the_wave() {
        compute(&[CMPX, 0xbf880001, BARRIER, END], [16, 16, 1]).unwrap();
    }

    #[test]
    fn multiwave_schedules_a_natural_loop_with_a_workgroup_wide_exit_vote() {
        // v_cmpx; s_cbranch_execnz -> v_cmpx; s_endpgm
        let lowered = compute(&[CMPX, 0xbf89fffe, END], [16, 16, 1]).unwrap();
        assert_eq!(lowered.workgroup, Some([16, 16, 1]));
        // Four logical Wave64s need two ballot dwords each; this loop never reads a lane snapshot.
        assert_eq!(lowered.uses_lds_dwords, 4 * 2 + 1, "loop vote adds one dword");
    }

    #[test]
    fn multiwave_keeps_inside_loop_barrier_for_varying_trip_counts() {
        // Only the first wave executes the barrier loop, once. Clear EXEC
        // after its barrier; the other waves terminate and cease participating.
        let lowered = compute(&[CMPX, 0xbf880003, BARRIER, 0xbefe0480, 0xbf89fffd, END], [16, 16, 1]).unwrap();
        assert!(lowered.notes.iter().any(|n| n.contains("dynamic barrier phases")));
    }

    #[test]
    fn partial_wave_refuses_an_unmasked_readlane() {
        let err = compute(&[READ_LANE[0], READ_LANE[1], END], [6, 5, 1]).unwrap_err();
        assert!(format!("{err:#}").contains("unlaunched lane"));
    }

    #[test]
    fn single_partial_wave_allows_first_active_lane() {
        // EXEC is still the entry mask of launched lanes.
        let lowered = compute(&[READ_FIRST, END], [8, 7, 1]).unwrap();
        assert_eq!(lowered.workgroup, Some([8, 7, 1]));
    }

    #[test]
    fn partial_half_can_read_an_explicitly_zeroed_upper_lane() {
        let code = [
            0xbe86_047e, // s_mov_b64 s[6:7], exec
            0xbf82_0000, // s_branch next (start a new CFG block)
            0xbefe_0406, // s_mov_b64 exec, s[6:7]
            0xbeea_2806, // s_orn2_saveexec_b64 vcc, s[6:7]
            0x0204_0e80, // v_cndmask_b32 v2, 0, v7, vcc
            0x0604_04fa, 0xff01_1102, // v_add_f32 v2, v2, v2 row_shr:1
            0xbefe_046a, // s_mov_b64 exec, vcc
            0xd760_0001, 0x0001_7f02, // v_readlane_b32 s1, v2, 63
            END,
        ];
        let prove = |words: &[u32]| {
            let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let cfg = crate::cfg::build(&prog).unwrap();
            super::zero_half::prove(&prog, &cfg)
        };
        assert_eq!(prove(&code).unwrap().1.into_iter().collect::<Vec<_>>(), [7]);
        let mut bad = code;
        bad[4] |= 1; // Set the upper half to 1, which this zero-only proof must not accept.
        assert!(prove(&bad).is_none());
    }

    #[test]
    fn multiwave_partial_tail_allows_a_proven_live_read() {
        let lowered = compute(&[READ_FIRST, END], [10, 7, 1]).unwrap();
        assert_eq!(lowered.workgroup, Some([10, 7, 1]));
    }

    #[test]
    fn multiwave_partial_tail_refuses_to_unmask_unlaunched_lanes() {
        let err = compute(&[0xbefe04c1, END], [10, 7, 1]).unwrap_err(); // s_mov_b64 exec, -1
        assert!(format!("{err:#}").contains("EXEC excludes unlaunched lanes"));
    }
}
