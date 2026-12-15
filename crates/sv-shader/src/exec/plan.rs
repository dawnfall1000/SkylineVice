//! r38-e1: structured EXEC plan for the lane-local projection.
//!
//! `exec::prove` erases every `s_cbranch_*` and proves each erased skip a no-op. This planner covers the shapes it
//! refuses, branch by branch, over properly nested forward regions:
//!
//! * **Erase** (unchanged rule): a skip taken when a lane mask `M` is zero in all 64 lanes, whose region is a no-op
//!   for `M = 0` (every vector/memory effect under an EXEC implied by `M`; every scalar, SCC, mask or spill slot
//!   written is equal to its skipped value or dead at the target).
//! * **Predicate** (parent decision r38): if-skips that are not erasable and `s_cbranch_*; THEN; s_branch JOIN; ELSE`
//!   diamonds are lowered by arm predication on linear code. The arm predicate ANDs into `lane_active` and selects
//!   every scalar/mask/spill write (see `Ctx::lower_wave_step`).
//!   - *Uniform* arms: the condition is SCC or a numeric VCC computed from scalars every invocation holds alike
//!     (no per-lane write reached it), so every invocation takes the same arm, exactly as the title wave does.
//!   - *Per-lane* arms: the condition is a lane mask (`EXEC`, projected `VCC`, or the wave-wide "nonzero" SCC of a
//!     mask op), tested by the title as "any lane". Each invocation takes the arm its own bit selects. This equals
//!     the title wave whenever the mask is uniform over the active lanes (what the compiler's unmasked branch
//!     assumes) and is the 1-lane-wave execution of the title code otherwise. Obligations, refused with the exact
//!     reason: every effect in a per-lane arm is lane-local (no DPP quad exchange, implicit-derivative sample,
//!     lane read, WQM, export), and a scalar result that differs between the arms afterwards (a per-invocation
//!     value) never reaches a wave-uniform consumer (descriptor/address SGPRs of memory, `m0`); lane-local VALU
//!     reads, mask algebra, spills and further predicated branches may observe it.
//! * **Kill exit**: `s_andn2_b64 live, live, kill; s_cbranch_scc0 TAIL` with `TAIL = s_mov_b64 exec, 0; exp ..
//!   vm done; s_endpgm` past the first `s_endpgm`. The tail discards the whole wave when no lane is live. Erasing
//!   the branch is exact when every export and memory side effect between the branch and the first `s_endpgm`
//!   runs under an EXEC implied by `live` at the branch (so a dead lane exports `valid = 0` and writes nothing).
//!
//! * **Uniform VCC/EXEC branches** (r47-n1): a lane-mask condition is a *uniform* arm or loop condition when its
//!   bit is proven identical in every invocation of the projection (helper invocations included), so every
//!   invocation takes the same path the title wave takes. The proof is a property of the mask's boolean function:
//!   every BDD variable in its support is a *uniform atom*: the entry EXEC of a stage whose invocations all start
//!   active (not a pixel stage), or a compare/carry result (`v_cmp*`, `v_add_co*`, ...) whose operands are all
//!   wave-uniform: constants, scalars no per-lane arm wrote, uniform lane masks, and VGPRs in the uniform set.
//!   A VGPR is uniform when a lane-local VALU function of uniform operands wrote it while every invocation was
//!   active (EXEC all-ones: the whole-quad region, the `s_wqm_b64` whole-quad EXEC, or a non-pixel entry EXEC),
//!   or under a uniform EXEC when it was uniform before; loop-carried VGPRs join the loop's fixpoint, and per-lane
//!   loops and arms drop every VGPR they write. A compare under a uniform EXEC is uniform; inside the
//!   exact/whole/exact region the lowering enables every invocation (`Ctx::lane_active`), so the compare result is
//!   the uniform atom itself. `TRUST_VCC_BRANCH_UNIFORM` stays off: per-lane `v_cmp` masks are still per-lane.
//!   The same VGPR set proves `v_readfirstlane_b32` scalarizations the straight-line `wave::uniform` proof refuses.
//!
//! Also modelled here: the whole-quad re-expansion `s_wqm_b64 exec, m` of a narrowed live mask (lowered as the quad
//! OR of the lane bits), and 64-bit mask copies split into two `s_mov_b32` word moves (word identity per mask).
use super::{Alg, Bdd, Bits, FALSE, Kind, Opnd, SCC_BIT, TRUE, WqmSpan, bit_get, claims, decode_op, effects, eval, is_cmp, is_vector, liveness, pair_key, writes_scc};
use crate::ctx::{EXEC, VCC};
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::regs::{Access, access};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[path = "wqm32.rs"]
pub(crate) mod wqm32;
#[path = "participants.rs"]
mod participants;

thread_local! {
    /// r388 per-invocation scalar model (orchestrator decision, follow-up 3): set only by the lowering's retry after
    /// the existing model refused (`driver::lower_linked`), so programs that lower today are untouched.
    static PER_INVOCATION_SCALARS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the per-invocation scalar model is enabled on this thread.
pub(crate) fn per_invocation_scalars() -> bool {
    PER_INVOCATION_SCALARS.with(|c| c.get())
}

/// Enable the per-invocation scalar model on this thread until the guard drops.
pub(crate) struct PerInvocationScalars(bool);

impl PerInvocationScalars {
    pub(crate) fn enable(on: bool) -> Self {
        Self(PER_INVOCATION_SCALARS.with(|c| c.replace(on)))
    }
}

impl Drop for PerInvocationScalars {
    fn drop(&mut self) {
        PER_INVOCATION_SCALARS.with(|c| c.set(self.0));
    }
}

/// What a predicated branch tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CondSrc {
    /// This invocation's bit of a projected lane mask (pair start, `EXEC` included).
    Mask(u32),
    /// A numeric 64-bit scalar pair (`VCC` used as two SGPRs), tested for nonzero.
    Numeric64(u32),
    /// Numeric SCC.
    Scc,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pred {
    pub src: CondSrc,
    /// The fall-through arm runs when the tested value is nonzero (`true`) or zero (`false`).
    pub then_if_nonzero: bool,
    pub then_arm: u32,
    /// The `s_branch`-joined arm of an if/else diamond.
    pub else_arm: Option<u32>,
    pub per_lane: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ArmDef {
    pub parent: Option<u32>,
}

/// Lowering plan of the projected program's branches.
#[derive(Clone, Debug, Default)]
pub(crate) struct ExecPlan {
    /// Index of the first `s_endpgm`: instructions after it (a kill-exit tail) are not lowered.
    pub end: usize,
    /// Innermost predicated arm of every instruction (`None` at top level or inside erased skips only).
    pub arm_of: Vec<Option<u32>>,
    pub arms: Vec<ArmDef>,
    /// Predicated branches: the arm predicates are computed at the branch instruction.
    pub preds: BTreeMap<usize, Pred>,
    pub erased: BTreeSet<usize>,
    pub kill_exits: BTreeSet<usize>,
    /// `s_wqm_b64` re-expansions of a narrowed mask, lowered as the quad OR of the source lane bits.
    pub quad_any: BTreeSet<usize>,
    /// `s_mov_b32` copies of one word of a projected mask.
    pub word_copies: BTreeSet<usize>,
    pub word_masks: BTreeSet<usize>, // Wave32 scalar mask ALU instructions, proven by the walker
    pub whole_quad_at: BTreeSet<usize>, // Wave32 DPP/implicit derivative sites, proven by the walker
    pub word_wqm: BTreeMap<usize, bool>, // proven re-expansions of the entry/all/empty mask
    pub word_uniform_reads: BTreeSet<usize>,
    /// Spill banks whose ordinary reads are proven by EXEC lane-set algebra: every lane enabled at an ordinary
    /// read of the bank was fully rewritten by an ordinary write since the last spill write (`wave::spill`).
    pub covered_banks: BTreeSet<u32>,
    /// r44-k3: per-lane loops, by header instruction. Each runs this invocation's iterations (the title code on a
    /// one-lane wave): a SPIR-V loop whose exits are the `breaks` (`s_cbranch_execz` taken to the instruction after the
    /// back edge) and the back edge's own test.
    pub loops: BTreeMap<usize, LoopDef>,
    /// Back-edge instruction -> loop header.
    pub back_edges: BTreeMap<usize, usize>,
    /// `s_cbranch_execz` branches that leave the innermost loop: taken when this invocation's EXEC bit is zero.
    pub breaks: BTreeMap<usize, BreakDef>,
    /// `v_readfirstlane_b32` heads of waterfall loops (`wave::waterfall`): lowered as the invocation's own value.
    pub waterfall_reads: BTreeSet<usize>,
    /// Pure VCC writes with no remaining reader after single-trip projection.
    pub dead_waterfall_ops: BTreeSet<usize>,
    /// `s_cmp_lg_u64 <mask>, 0`: SCC becomes the wave-wide nonzero flag of a projected mask (the lowering only marks
    /// SCC wave-wide; a later `s_cbranch_scc1` reads the mask bit).
    pub mask_tests: BTreeSet<usize>,
    /// r47-n1: `v_readfirstlane_b32` whose source VGPR the walk proves uniform over every invocation (lowered as the
    /// invocation's own value, like `wave::uniform`).
    pub uniform_reads: BTreeSet<usize>,
    /// r49-p1: single-trip waterfall loops, header -> back edge. Every invocation runs the body exactly once (its
    /// own iteration) and the back edge is never taken (EXEC is proven empty there), so the body is straight-line
    /// code: no SPIR-V loop is emitted and the back edge lowers to nothing (it is also listed in `erased`).
    pub waterfall_once: BTreeMap<usize, usize>,
    /// r52-v6: instructions whose scalar operands the walk read as numbers with no projected mask word among them,
    /// on every path that reaches them (flow-sensitive `St::words`). The lowering tracks mask words in program
    /// order; it may read such an operand as the number it holds (see `Ctx::s`).
    pub numeric_ok: BTreeSet<usize>,
    /// r52-v6: 64-bit lane-mask ops the walk lowered as mask algebra (`Walker::mask_op`), and whether this plan
    /// came from the walk at all (`erase_all` plans carry neither set). The lowering refuses a mask-op claim the
    /// walk did not make: its program-order view of projected pairs may differ from the walk's flow-sensitive one.
    pub mask_ops: BTreeSet<usize>,
    pub walked: bool,

    /// r52-v6: `v_writelane_b32` scalar spills of the low word of a projected mask (`mask_spills`) or of a number
    /// (`numeric_spills`), by the walk's flow-sensitive word identities. Wave32
    /// also records reloads so lowering does not inherit the opposite arm's class.
    pub mask_spills: BTreeSet<usize>,
    pub numeric_spills: BTreeSet<usize>,
    /// r388 follow-up 4 (per-invocation model only): implicit-LOD sample inside a per-lane arm -> the EXEC-narrowing
    /// instruction at the arm entry, still in the converged whole-quad region. The lowering takes fine screen
    /// derivatives of the sample's coordinate VGPRs there (`mem::arm_grad`) and samples with explicit gradients.
    pub arm_grads: BTreeMap<usize, usize>,
}

/// A per-lane loop `[header ..= back]`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LoopDef {
    pub back: usize,
    /// The back edge is an unconditional `s_branch` (the loop leaves only by its breaks); otherwise
    /// `s_cbranch_execnz` (continue while this invocation's EXEC bit is set).
    pub always: bool,
    /// The back edge's condition and its jump sense (`None` for `s_branch`): the invocation iterates again when the
    /// branch is taken.
    pub cond: Option<BreakDef>,
    /// Per-invocation trip counts (the one-lane-wave model); `false`: every invocation iterates alike.
    pub lane_local: bool,
    /// Execute until the quad is done, keeping each exited lane's register values for derivatives.
    pub quad_convergent: bool,
    pub quad_participants: bool,
}

/// A conditional branch that leaves (or re-enters) a loop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreakDef {
    pub src: CondSrc,
    /// taken when the tested value is nonzero (`true`) or zero (`false`)
    pub jump_nz: bool,
}

impl ExecPlan {
    /// Every branch erased (the `exec::prove` result): no predication.
    pub(crate) fn erase_all(prog: &Program, end: usize) -> Self {
        let erased = prog.ins[..=end].iter().enumerate().filter(|(_, i)| i.name.starts_with("s_cbranch")).map(|(k, _)| k).collect();
        ExecPlan { end, arm_of: vec![None; end + 1], erased, ..Default::default() }
    }

    pub(crate) fn summary(&self) -> String {
        let per_lane = self.preds.values().filter(|p| p.per_lane).count();
        let diamonds = self.preds.values().filter(|p| p.else_arm.is_some()).count();
        format!(
            "exec plan: {} loops ({} per-lane, {} quad-convergent; {} breaks), {} erased skips, {} predicated branches ({} per-lane, {} uniform; {} if/else diamonds), {} kill exits, {} quad re-expansions, {} split mask copies, {} single-trip waterfalls",
            self.loops.len(),
            self.loops.values().filter(|l| l.lane_local).count(),
            self.loops.values().filter(|l| l.quad_convergent).count(),
            self.breaks.len(),
            self.erased.len(),
            self.preds.len(),
            per_lane,
            self.preds.len() - per_lane,
            diamonds,
            self.kill_exits.len(),
            self.quad_any.len(),
            self.word_copies.len(),
            self.waterfall_once.len()
        )
    }
}

type Why = (usize, String);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scc {
    Numeric,
    /// SCC is the wave-wide "nonzero" flag of the mask op that wrote `pair` (value `val`).
    Mask { pair: u32, val: u32 },
    WaveWide,
}

const CONST_VN: u64 = 1 << 40;

/// Off: retail code branches with `s_cbranch_vccz/vccnz` on per-lane `v_cmp`
/// masks as wave-any skips (the r38 weathering diamonds; see the
/// `speculative_vccz_skip_is_predicated` and `wave_any_diamond_*` tests), so a
/// VCC branch is not uniform by compiler contract. Uniformity must be proven
/// from the VCC producer instead.
const TRUST_VCC_BRANCH_UNIFORM: bool = false;

#[derive(Clone)]
struct St {
    exec: u32,
    pairs: HashMap<u32, u32>,
    projected: HashSet<u32>,
    /// Mask word identity: SGPR -> (low word?, mask value). Present = not readable as a number.
    words: HashMap<u32, (bool, u32)>,
    scc: u32,
    scc_kind: Scc,
    slots: HashMap<(u32, u32), (bool, u32)>,
    slot_vn: HashMap<(u32, u32), u64>,
    sv: HashMap<u32, u64>,
    next_vn: u64,
    /// Scalars (SGPR 0..127, SCC = 128) whose per-invocation copies may differ (a per-lane arm wrote them).
    varying: HashSet<u32>,
    vslots: HashSet<(u32, u32)>,
    /// Per tracked spill bank: lanes ordinarily (fully) rewritten since its last spill write (entry = all lanes).
    cover: Vec<u32>,
    /// Per tracked spill bank: spill writes seen (an arm that spills clears the cover for every lane).
    spill_gen: Vec<u32>,
    /// Scalars holding a waterfall-loop value (`v_readfirstlane_b32` head and its copies): per-invocation by design.
    wf: HashSet<u32>,
    /// r47-n1: VGPRs whose value is identical in every invocation of the projection (bit r of the 256-bit set).
    uv: [u128; 2],
    /// r66-cascade: VGPRs whose value is identical in every invocation ACTIVE under the mask `ua_exec` (written by a
    /// lane-function of uniform operands while EXEC was `ua_exec`; every invocation active under that mask executed the
    /// write, inactive ones keep their old value and never read it under that mask).
    ua: [u128; 2],
    ua_exec: u32,
}

fn uv_has(uv: &[u128; 2], r: u32) -> bool {
    r < 256 && uv[(r / 128) as usize] >> (r % 128) & 1 == 1
}

fn uv_set(uv: &mut [u128; 2], r: u32, on: bool) {
    if r < 256 {
        let b = 1u128 << (r % 128);
        if on {
            uv[(r / 128) as usize] |= b;
        } else {
            uv[(r / 128) as usize] &= !b;
        }
    }
}

#[derive(Clone, Copy)]
struct Arm {
    id: Option<u32>,
    per_lane: bool,
}

struct Walker<'p> {
    prog: &'p Program,
    ins: &'p [Inst],
    end: usize,
    acc: Vec<Option<Access>>,
    eff: Vec<super::Effects>,
    live: Vec<Bits>,
    wqm: Option<WqmSpan>,
    allow_quad_loops: bool,
    /// r388: per-invocation scalar model (`per_invocation_scalars`)
    per_inv: bool,
    wave32: bool,
    bdd: Bdd,
    e0: u32,
    exec_at: Vec<u32>,
    loop_reads: Option<Vec<Vec<u32>>>,
    effectful: Vec<bool>,
    side: Vec<bool>,
    written: Vec<u128>,
    scc_written: Vec<bool>,
    slot_written: Vec<Bits>,
    /// r388 follow-up 9: liveness id (129..) of every spill slot `(bank, lane)` (the `effects` mapping)
    slot_id: HashMap<(u32, u32), usize>,
    /// Kill exits: branch -> (live mask at the branch, path predicate `reach` there).
    kills: BTreeMap<usize, (u32, u32)>,
    /// r49-p1: this invocation's path predicate (AND of the enclosing arm predicates; TRUE at top level).
    reach: u32,
    plan: ExecPlan,
    budget: usize,
    /// Dev trace of predicated branches (`exec_probe`).
    trace: Option<Vec<String>>,
    /// Spill banks tracked by the lane-set cover proof, and those it failed.
    banks: Vec<u32>,
    bank_fail: BTreeSet<u32>,
    /// r44-k3: back edges by header, the headers being walked as loops, and the loops enclosing the walk.
    loop_back: BTreeMap<usize, Vec<usize>>,
    in_loop: HashSet<usize>,
    loop_stack: Vec<LoopCtx>,
    /// r47-n1: BDD variables that are uniform atoms (the same bit in every invocation) and the memo of
    /// `uniform_mask` (a node's support never gains variables, so the memo stays valid).
    uvars: HashSet<u32>,
    uni_memo: HashMap<u32, bool>,
    /// r49-p1: equality compares of waterfall heads (`wave::waterfall_compare`): identically true per invocation.
    wf_cmp: HashSet<usize>,
    /// Every invocation starts active (the entry EXEC bit is 1 in every invocation: not a pixel stage).
    entry_all: bool,
}

struct LoopCtx {
    exit: usize,
    exits: Vec<St>,
    /// some exit or back-edge condition is a lane mask or a per-invocation number
    varying: bool,
    /// r49-p1: a single-trip waterfall body `(header, back edge)` walked as straight-line code
    once: Option<(usize, usize)>,
    /// r49-p1: the lowered body is in uniform control flow (a single-trip body, or a uniform-model loop outside any
    /// per-lane arm); an arm-guarded or per-lane SPIR-V loop is not
    linear: bool,
    participants: bool,
    /// A quad-convergent retry; the physical quad participates, while EXEC and a sticky exit predicate
    /// keep the guest register writes lane-local. Also records the top-level arm for the loop's exits.
    quad: Option<Option<u32>>,
    /// Parked lanes are exactly those with EXEC=0 at one of these top-level exits.
    quad_exit_exec: Vec<(usize, u32)>,
}

/// Registers whose value at a loop header (or after the loop) is not their entry value (r44-k3).
#[derive(Default, Clone, Debug)]
struct Havoc {
    /// numeric scalars whose per-iteration value differs
    sregs: BTreeSet<u32>,
    /// SGPR words holding a projected-mask identity that changes
    words: BTreeSet<u32>,
    exec: bool,
    /// `Some(true)`: SCC stays numeric (loop-carried); `Some(false)`: SCC changes into/out of a wave-wide flag
    scc: Option<bool>,
    slots: BTreeSet<(u32, u32)>,
    varying: BTreeSet<u32>,
    cover: BTreeSet<usize>,
    /// pairs whose mask/number class differs between paths but which are dead at the loop header (set after the loop)
    classes: BTreeSet<u32>,
    /// r47-n1: VGPRs uniform at the header but not on some back edge or exit
    vregs: BTreeSet<u32>,
}

impl Havoc {
    fn union(&mut self, o: &Havoc) {
        self.sregs.extend(&o.sregs);
        self.words.extend(&o.words);
        self.exec |= o.exec;
        self.scc = match (self.scc, o.scc) {
            (None, x) | (x, None) => x,
            (Some(a), Some(b)) => Some(a && b),
        };
        self.slots.extend(&o.slots);
        self.varying.extend(&o.varying);
        self.cover.extend(&o.cover);
        self.classes.extend(&o.classes);
        self.vregs.extend(&o.vregs);
    }

    fn subset_of(&self, o: &Havoc) -> bool {
        self.sregs.is_subset(&o.sregs)
            && self.words.is_subset(&o.words)
            && (!self.exec || o.exec)
            && match (self.scc, o.scc) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(a), Some(b)) => !a || b,
            }
            && self.slots.is_subset(&o.slots)
            && self.varying.is_subset(&o.varying)
            && self.cover.is_subset(&o.cover)
            && self.classes.is_subset(&o.classes)
            && self.vregs.is_subset(&o.vregs)
    }
}

/// Plan the program's branches (see the module docs). `Err` carries the exact refusal.
pub(crate) fn build(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool, allow_quad_loops: bool) -> Result<ExecPlan, Why> {
    build_traced(prog, end, wqm, entry_all, false, allow_quad_loops).0
}

/// As `build`, with the dev trace of the predicated branches and why each was not erased.
pub(crate) fn build_traced(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool, trace: bool, allow_quad_loops: bool) -> (Result<ExecPlan, Why>, Vec<String>) {
    let mut lines = vec![];
    let r = build_inner2(prog, end, wqm, entry_all, trace.then_some(&mut lines), &BTreeSet::new(), false, 0, allow_quad_loops);
    (r, lines)
}

/// Spill banks (of `banks`) whose ordinary reads the lane-set walk proves (empty when the walk refuses).
pub(crate) fn cover(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool, banks: &BTreeSet<u32>) -> BTreeSet<u32> {
    build_inner2(prog, end, wqm, entry_all, None, banks, false, 0, false).map(|p| p.covered_banks).unwrap_or_default()
}

pub(crate) fn plan_wave32(prog: &Program, end: usize, wqm: WqmSpan, banks: &BTreeSet<u32>) -> Result<ExecPlan, Why> {
    build_inner2(prog, end, Some(wqm), false, None, banks, true, 0, false)
}

pub(crate) fn plan_after_ngg(prog: &Program, end: usize, entry: usize, banks: &BTreeSet<u32>) -> Result<ExecPlan, Why> {
    build_inner2(prog, end, None, true, None, banks, false, entry, false)
}

#[allow(clippy::too_many_arguments)]
fn build_inner2(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool, out: Option<&mut Vec<String>>, banks: &BTreeSet<u32>, wave32: bool, entry: usize, allow_quad_loops: bool) -> Result<ExecPlan, Why> {
    walk_program(prog, end, wqm, entry_all, out, banks, wave32, entry, allow_quad_loops, false).map(|w| w.plan)
}

/// r49 integration: lane-set facts of a successful planner walk (the pixel ancillary VGPR proofs of
/// `quadadj`). Every answer is over the walk's lane-exact EXEC BDDs; an instruction the walk did not visit once as
/// straight-line code (inside a program loop, past the first `s_endpgm`, or a branch) has no answer (`None`).
pub(crate) struct LaneFacts<'p> {
    w: Walker<'p>,
    /// instruction lies inside a backward-branch range: its `exec_at` is the last walked iteration only
    looped: Vec<bool>,
}

impl LaneFacts<'_> {
    /// PS4618 reuses v5 inside nested loops. Only a non-loop writer that
    /// dominates the read can establish this fact. Check every mask visited
    /// during the loop fixed point, including the entry and widened states.
    /// No use of the last iteration as a proxy for earlier iterations.
    pub(crate) fn loop_read_covered(&mut self, cfg: &crate::cfg::Cfg, r: usize, writers: &[usize]) -> bool {
        if r >= self.w.end || !self.looped[r] || self.w.bdd.blown {
            return false;
        }
        let block = |idx| cfg.blocks.iter().position(|b| b.first <= idx && idx <= b.last);
        let Some(rb) = block(r) else { return false };
        let Some(masks) = self.w.loop_reads.as_ref().and_then(|v| v.get(r)) else { return false };
        if masks.is_empty() { return false; }
        let mut covered = FALSE;
        for &w in writers {
            if w >= r || !self.known(w) || self.w.plan.arm_of[w].is_some() {
                continue;
            }
            if block(w).is_some_and(|wb| crate::cfg::dominates(&cfg.idom, wb, rb)) {
                covered = self.w.bdd.or(covered, self.w.exec_at[w]);
            }
        }
        let missing = self.w.bdd.not(covered);
        masks.iter().all(|&m| self.w.bdd.and(m, missing) == FALSE) && !self.w.bdd.blown
    }

    fn known(&self, k: usize) -> bool {
        k < self.w.end && !self.looped[k] && !self.w.ins[k].name.starts_with("s_cbranch") && self.w.ins[k].name != "s_branch"
    }

    /// No invocation has its EXEC bit set at both `a` and `b`.
    pub(crate) fn disjoint(&mut self, a: usize, b: usize) -> Option<bool> {
        if !self.known(a) || !self.known(b) {
            return None;
        }
        let (ea, eb) = (self.w.exec_at[a], self.w.exec_at[b]);
        let z = self.w.bdd.and(ea, eb);
        Some(z == FALSE && !self.w.bdd.blown)
    }

    /// Every invocation that executes `r` with its EXEC bit set also executed one of `ws` (all before `r`) with its
    /// EXEC bit set: EXEC at `r` implies the OR of EXEC at the eligible writers, where a writer is eligible when its
    /// predicated arm is `r`'s or encloses it (so reaching `r` reached it). `None`: `r` has no lane-set answer.
    pub(crate) fn covered_by_any(&mut self, r: usize, ws: &[usize]) -> Option<bool> {
        if !self.known(r) {
            return None;
        }
        let mut cover = FALSE;
        for &w in ws {
            if w >= r || !self.known(w) {
                continue;
            }
            let mut arm = self.w.plan.arm_of[r];
            let target = self.w.plan.arm_of[w];
            let nested = loop {
                if arm == target {
                    break true;
                }
                match arm {
                    Some(a) => arm = self.w.plan.arms.get(a as usize).and_then(|d| d.parent),
                    None => break false,
                }
            };
            if nested {
                cover = self.w.bdd.or(cover, self.w.exec_at[w]);
            }
        }
        let er = self.w.exec_at[r];
        let nc = self.w.bdd.not(cover);
        let z = self.w.bdd.and(er, nc);
        Some(z == FALSE && !self.w.bdd.blown)
    }
}

/// The Wave64 planner walk of `prog` (first `s_endpgm` at `end`) kept for lane-set queries (`LaneFacts`).
pub(crate) fn lane_facts(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool) -> Result<LaneFacts<'_>, Why> {
    let w = walk_program(prog, end, wqm, entry_all, None, &BTreeSet::new(), false, 0, false, false)?;
    Ok(walked_lane_facts(w))
}

/// Repeat the fragment Wave32 walk with the current projection's proven spill banks.
pub(crate) fn lane_facts_wave32<'p>(prog: &'p Program, end: usize, banks: &BTreeSet<u32>) -> Result<LaneFacts<'p>, Why> {
    let span = wqm32::span(&prog.ins[..=end]).ok_or_else(|| (0, "missing Wave32 WQM entry".into()))?;
    let w = walk_program(prog, end, Some(span), false, None, banks, true, 0, false, true)?;
    Ok(walked_lane_facts(w))
}

fn walked_lane_facts(w: Walker<'_>) -> LaneFacts<'_> {
    let prog = w.prog;
    let mut looped = vec![false; prog.ins.len()];
    for (j, i) in prog.ins.iter().enumerate() {
        if i.name.starts_with("s_cbranch") || i.name == "s_branch" {
            if let Some(t) = prog.index_of(i.branch_target()).filter(|&t| t <= j) {
                looped[t..=j].iter_mut().for_each(|x| *x = true);
            }
        }
    }
    LaneFacts { w, looped }
}

#[allow(clippy::too_many_arguments)]
fn walk_program<'p>(prog: &'p Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool, out: Option<&mut Vec<String>>, banks: &BTreeSet<u32>, wave32: bool, entry: usize, allow_quad_loops: bool, track_loop_reads: bool) -> Result<Walker<'p>, Why> {
    let n = end + 1;
    let ins = &prog.ins[..n];
    // r388 follow-up 6: per-half (Wave32 single-SGPR) mask operand reads only in the per-invocation model's retry
    let per_half = per_invocation_scalars();
    let acc: Vec<Option<Access>> = ins.iter().map(|i| {
        let mut a = planner_access(i)?;
        if wave32 { wqm32::access(i, &mut a, per_half); }
        Some(a)
    }).collect();
    let mut slot_ids = HashMap::new();
    let eff: Vec<super::Effects> = ins.iter().zip(&acc).map(|(i, a)| effects(i, *a, &mut slot_ids, wave32)).collect();
    let slot_id: HashMap<(u32, u32), usize> = slot_ids.iter().map(|(&k, &n)| (k, 129 + n)).collect();
    let live = liveness(prog, n, &eff);
    let mut bdd = Bdd::new();
    let e0 = if entry == 0 { bdd.fresh() } else { TRUE };
    let scc0 = if entry == 0 { bdd.fresh() } else { TRUE };
    let mut w = Walker {
        prog,
        ins,
        end,
        acc,
        eff,
        live,
        wqm,
        allow_quad_loops,
        per_inv: per_invocation_scalars(),
        wave32,
        bdd,
        e0,
        exec_at: vec![FALSE; n],
        loop_reads: track_loop_reads.then(|| vec![vec![]; n]),
        effectful: vec![false; n],
        side: vec![false; n],
        written: vec![0; n],
        scc_written: vec![false; n],
        slot_written: vec![[0; 4]; n],
        slot_id,
        kills: BTreeMap::new(),
        reach: TRUE,
        plan: ExecPlan { end, arm_of: vec![None; n], ..Default::default() },
        budget: 64 * n + 4096,
        trace: out.as_ref().map(|_| vec![]),
        banks: banks.iter().copied().collect(),
        bank_fail: BTreeSet::new(),
        loop_back: BTreeMap::new(),
        in_loop: HashSet::new(),
        loop_stack: vec![],
        uvars: HashSet::new(),
        uni_memo: HashMap::new(),
        wf_cmp: HashSet::new(),
        entry_all,
    };
    if entry_all && entry == 0 {
        // every invocation of a non-pixel stage starts active: the entry EXEC bit is 1 everywhere
        w.uvars.insert(w.bdd.n[e0 as usize].0);
    }
    for (j, i) in ins.iter().enumerate() {
        if i.name.starts_with("s_cbranch") || i.name == "s_branch" {
            if let Some(t) = prog.index_of(i.branch_target()).filter(|&t| t <= j) {
                w.loop_back.entry(t).or_default().push(j);
            }
        }
    }
    let mut st = St {
        exec: e0,
        pairs: HashMap::new(),
        projected: HashSet::from([EXEC]),
        words: HashMap::from([(EXEC, (true, e0)), (EXEC + 1, (false, e0))]),
        scc: scc0,
        scc_kind: Scc::Numeric,
        slots: HashMap::new(),
        slot_vn: HashMap::new(),
        sv: HashMap::new(),
        next_vn: 1000,
        varying: HashSet::new(),
        vslots: HashSet::new(),
        cover: vec![TRUE; banks.len()],
        spill_gen: vec![0; banks.len()],
        wf: HashSet::new(),
        uv: [0; 2],
        ua: [0; 2],
        ua_exec: FALSE,
    };
    if wave32 { st.words.remove(&(EXEC + 1)); }
    let r = w.walk(entry, end, &mut st, Arm { id: None, per_lane: false });
    if let (Some(o), Some(t)) = (out, w.trace.take()) {
        o.extend(t);
    }
    r?;
    for (&b, &(m, reach)) in &w.kills {
        // r49-p1: only where the branch is reached (`reach`: this invocation's path to it) must the effects be off
        let nm = w.bdd.not(m);
        let z = w.bdd.and(nm, reach);
        for j in b + 1..=end {
            if w.side[j] && w.bdd.and(z, w.exec_at[j]) != FALSE {
                return Err((j, format!(
                    "{}: export/memory effect after the kill exit at {:#x} runs under an EXEC not implied by the live mask (a wholly killed wave would observe it)",
                    ins[j].name, ins[b].pc
                )));
            }
        }
    }
    if w.bdd.blown {
        return Err((0, "mask expression BDD exceeded its node cap".into()));
    }
    w.plan.covered_banks = w.banks.iter().copied().filter(|b| !w.bank_fail.contains(b)).collect();
    // r52-v6: the lowering follows one decision per instruction (`exec::lower`, `Ctx::s`, `Ctx::mask_bit`)
    if let Some(&j) = w.plan.mask_ops.intersection(&w.plan.numeric_ok).next().or(w.plan.mask_spills.intersection(&w.plan.numeric_spills).next()) {
        return Err((j, format!("{}: lane-mask word on one walked path and a number on another", ins[j].name)));
    }
    w.plan.walked = true;
    Ok(w)
}

/// `regs::access` plus the register-relative VGPR moves: the planner tracks scalars only, and `v_movrels_b32` /
/// `v_movreld_b32` read `m0` and EXEC and write no SGPR or SCC (their VGPR side is lane-local).
fn planner_access(i: &Inst) -> Option<Access> {
    if matches!(i.name, "v_movrels_b32" | "v_movreld_b32") {
        return Some(Access { sread: (1u128 << 124) | (3u128 << EXEC), ..Default::default() });
    }
    access(i)
}

fn is_exp(i: &Inst) -> bool {
    i.enc == Enc::EXP
}

/// Export or global-memory side effect: observable after the wave ends, unlike a VGPR value or an LDS word (LDS
/// is released with a pixel wave, so a wholly killed wave's LDS writes are unobservable).
fn side_effect(i: &Inst) -> bool {
    let n = i.name;
    match i.enc {
        Enc::EXP => true,
        Enc::SMEM => n.starts_with("s_store") || n.starts_with("s_buffer_store") || n.contains("atomic"),
        Enc::MIMG | Enc::MUBUF | Enc::MTBUF | Enc::FLAT => n.contains("store") || n.contains("atomic"),
        _ => false,
    }
}

/// Explicit SGPR operands a vector instruction reads as numbers (the lane-mask operand of `v_cndmask` /
/// carry-in forms and implicit EXEC/VCC excluded): a projected mask word there is not its title value.
fn numeric_sgpr_operands(i: &Inst) -> Vec<u32> {
    let mut out = vec![];
    let mut push = |raw: u32| {
        if let Ok(Src::S(r)) = src9(raw, i.lit()) {
            out.push(r);
        }
    };
    match i.enc {
        Enc::VOP1 | Enc::VOP2 | Enc::VOPC => match i.dpp_sdwa() {
            // SDWA with an SGPR/constant src0 (S0, bit 23) and/or src1 (S1, bit 31)
            Some((249, w1)) => {
                if w1 >> 23 & 1 == 1 {
                    push(w1 & 0xff);
                }
                if w1 >> 31 & 1 == 1 && i.enc != Enc::VOP1 {
                    push((i.w[0] >> 9) & 0xff);
                }
            }
            Some(_) => {}
            None => push(i.w[0] & 0x1ff),
        },
        Enc::VOP3 | Enc::VOP3P => {
            let mask_src2 = matches!(i.name, "v_cndmask_b32" | "v_addc_u32" | "v_subb_u32" | "v_subbrev_u32" | "v_addc_co_u32" | "v_subb_co_u32" | "v_subbrev_co_u32" | "v_div_fmas_f32" | "v_div_fmas_f64");
            let lane_ops = matches!(i.name, "v_readlane_b32" | "v_writelane_b32");
            let op = u32::from(i.op);
            // operand count: VOPC/VOP2-promoted 2 (carry-in forms 3), VOP1-promoted 1, the accumulating
            // `v_mac`/`v_fmac` forms read D, not src2 (their src2 field is unused); others per `regs::access`
            let nsrc = if i.enc == Enc::VOP3 && op < 0x140 && !mask_src2 {
                2
            } else if i.enc == Enc::VOP3 && (0x180..0x200).contains(&op) {
                1
            } else {
                3
            };
            let acc = access(i);
            for k in 0..nsrc {
                if (k == 2 && mask_src2) || lane_ops {
                    continue;
                }
                let raw = i.vop3_src_raw(k);
                if acc.is_some_and(|a| raw < 128 && a.reads_s(raw)) {
                    push(raw);
                }
            }
        }
        _ => {}
    }
    out
}

/// r52-v6: `r` is the low word of a pair operand of the 64-bit lane-mask op `i`.
fn mask_operand(i: &Inst, r: u32) -> bool {
    decode_op(i).is_some_and(|(_, _, x, y)| [x, y].contains(&Some(Opnd::Pair(r))))
}

/// r388 follow-up 8: Wave32 word-mask algebra operand (SSRC0/SSRC1 of `wqm32::decode` forms, `*_saveexec_b32` SSRC0
/// included). The saveexec forms read EXEC implicitly too; only explicit operands count here.
fn mask_operand32(i: &Inst, r: u32) -> bool {
    wqm32::decode(i).is_some_and(|(_, _, x, y)| [x, y].contains(&Some(Opnd::Pair(r))))
}

/// r52-v6: instruction `i` reads SGPR `r` only as a number: an explicit numeric operand of a vector instruction that
/// has no lane-mask operand, or a scalar instruction that is not lane-mask algebra / a branch.
fn numeric_only_read(i: &Inst, r: u32) -> bool {
    if r >= EXEC || r == 124 {
        return false;
    }
    // memory operands (resource/sampler descriptors, offsets): read as numbers (the walk's memory-operand check)
    if matches!(i.enc, Enc::MIMG | Enc::MUBUF | Enc::MTBUF | Enc::DS | Enc::FLAT) {
        return true;
    }
    if is_vector(i.enc) {
        let mask_reader = matches!(
            i.name,
            "v_cndmask_b32" | "v_addc_u32" | "v_subrev_co_ci_u32" | "v_subb_u32" | "v_subbrev_u32" | "v_addc_co_u32" | "v_subb_co_u32" | "v_subbrev_co_u32" | "v_div_fmas_f32" | "v_div_fmas_f64" | "v_readlane_b32" | "v_writelane_b32"
        );
        return !mask_reader && matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOPC | Enc::VOP3 | Enc::VOP3P) && numeric_sgpr_operands(i).contains(&r);
    }
    // scalar: the ELSE walk starts from the number, so it either reads it as a number (`numeric_ok`) or refuses a
    // mask use of it ("not a proven projected mask"); the lowering follows the walk's mask-op decision
    // (`exec::lower`)
    !matches!(i.enc, Enc::SOPP) && !i.name.starts_with("s_wqm")
}

/// Reads other invocations' values or helper-quad state: not lane-local.
fn cross_lane(i: &Inst, wave32: bool) -> Option<&'static str> {
    if i.dpp_sdwa().is_some_and(|(tag, _)| tag != 249) {
        return Some("DPP lane exchange");
    }
    let n = i.name;
    if (n.starts_with("image_sample") || n.starts_with("image_gather")) && !crate::wave::derivative_free_sample(n) {
        return Some("implicit-derivative sample");
    }
    if n == "image_get_lod" {
        return Some("implicit-derivative LOD query");
    }
    if matches!(n, "v_readfirstlane_b32" | "ds_swizzle_b32" | "ds_permute_b32" | "ds_bpermute_b32" | "v_mbcnt_lo_u32_b32" | "v_mbcnt_hi_u32_b32" | "s_wqm_b64" | "s_wqm_b32")
        || n.starts_with("v_permlane")
    {
        return Some("cross-lane operation");
    }
    if matches!(n, "v_readlane_b32" | "v_writelane_b32") && crate::wave::spill_slot(i, wave32).is_none() {
        return Some("lane exchange");
    }
    None
}

/// r49-p1: a sample / LOD query whose result depends on the quad's implicit derivatives.
fn implicit_derivative(i: &Inst) -> bool {
    let n = i.name;
    ((n.starts_with("image_sample") || n.starts_with("image_gather")) && !crate::wave::derivative_free_sample(n)) || n == "image_get_lod"
}

/// Instructions whose SGPR operands select a resource, an address or `m0` state for the whole wave.
fn uniform_consumer(i: &Inst) -> bool {
    matches!(i.enc, Enc::MIMG | Enc::MUBUF | Enc::MTBUF | Enc::DS | Enc::FLAT | Enc::SMEM | Enc::VINTRP | Enc::EXP)
        || i.name.starts_with("v_movrel")
        || matches!(i.name, "s_sendmsg" | "s_setpc_b64" | "s_swappc_b64" | "s_movrels_b32" | "s_movreld_b32" | "s_movrels_b64" | "s_movreld_b64")
}

impl Walker<'_> {
    fn tick(&mut self, idx: usize) -> Result<(), Why> {
        if self.budget == 0 {
            return Err((idx, "exec plan exceeded its region search budget".into()));
        }
        self.budget -= 1;
        Ok(())
    }

    fn fresh_vn(st: &mut St) -> u64 {
        st.next_vn += 1;
        st.next_vn
    }

    fn vn(st: &St, r: u32) -> u64 {
        st.sv.get(&r).copied().unwrap_or(u64::from(r))
    }

    fn mask_key(&self, r: u32) -> u32 { if self.wave32 { r } else { pair_key(r) } }
    fn mask_words(&self, k: u32) -> impl Iterator<Item = u32> + use<> {
        k..k + if self.wave32 { 1 } else { 2 }
    }

    fn pair_val(&mut self, st: &mut St, r: u32) -> u32 {
        let k = self.mask_key(r);
        if k == EXEC {
            return st.exec;
        }
        if let Some(&v) = st.pairs.get(&k) {
            return v;
        }
        let v = self.bdd.fresh();
        st.pairs.insert(k, v);
        v
    }

    /// A projected lane mask written to pair `k` (both words carry the identity).
    fn set_mask(&mut self, st: &mut St, r: u32, v: u32) {
        let k = self.mask_key(r);
        if k == EXEC {
            st.exec = v;
        } else {
            st.pairs.insert(k, v);
        }
        st.projected.insert(k);
        st.words.insert(k, (true, v));
        if !self.wave32 { st.words.insert(k + 1, (false, v)); }
        for w in self.mask_words(k) {
            let x = Self::fresh_vn(st);
            st.sv.insert(w, x);
            st.varying.remove(&w);
            st.wf.remove(&w);
        }
    }

    /// Re-derive whether pair `k` holds one projected mask from its word identities.
    fn refresh_pair(&mut self, st: &mut St, k: u32) {
        if self.wave32 {
            if let Some((true, v)) = st.words.get(&k).copied() {
                st.projected.insert(k);
                st.pairs.insert(k, v);
            }
            return;
        }
        match (st.words.get(&k).copied(), st.words.get(&(k + 1)).copied()) {
            (Some((true, a)), Some((false, b))) if a == b => {
                if k == EXEC {
                    st.exec = a;
                } else {
                    st.pairs.insert(k, a);
                }
                st.projected.insert(k);
            }
            _ => {
                st.projected.remove(&k);
                if k != EXEC {
                    let f = self.bdd.fresh();
                    st.pairs.insert(k, f);
                }
            }
        }
    }

    /// Numeric write of SGPR `r`.
    fn clobber(&mut self, st: &mut St, r: u32) {
        let x = Self::fresh_vn(st);
        st.wf.remove(&r);
        st.sv.insert(r, x);
        st.words.remove(&r);
        let k = self.mask_key(r);
        st.projected.remove(&k);
        if k != EXEC {
            let f = self.bdd.fresh();
            st.pairs.insert(k, f);
        }
    }

    fn walk(&mut self, lo: usize, hi: usize, st: &mut St, arm: Arm) -> Result<(), Why> {
        let mut idx = lo;
        while idx < hi {
            self.tick(idx)?;
            if self.loop_back.contains_key(&idx) && !self.in_loop.contains(&idx) {
                idx = self.loop_at(idx, hi, st, arm)?;
                continue;
            }
            self.plan.arm_of[idx] = arm.id;
            self.exec_at[idx] = st.exec;
            if !self.in_loop.is_empty() {
                if let Some(reads) = &mut self.loop_reads {
                    reads[idx].push(st.exec);
                }
            }
            let i = &self.ins[idx];
            if i.name.starts_with("s_cbranch") {
                idx = self.branch(idx, hi, st, arm)?;
                continue;
            }
            if i.name == "s_branch" {
                return Err((idx, "s_branch: not the join jump of a properly nested if/else diamond".into()));
            }
            self.step(idx, st, arm)?;
            if self.bdd.blown {
                return Err((idx, "mask expression BDD exceeded its node cap".into()));
            }
            idx += 1;
        }
        Ok(())
    }

    /// (tested source, branch taken when the tested value is nonzero)
    fn cond(&mut self, idx: usize, st: &mut St) -> Result<(CondSrc, bool), Why> {
        let i = &self.ins[idx];
        let (src, jump_nz) = match i.name {
            "s_cbranch_execz" => (CondSrc::Mask(EXEC), false),
            "s_cbranch_execnz" => (CondSrc::Mask(EXEC), true),
            "s_cbranch_vccz" | "s_cbranch_vccnz" => {
                let nz = i.name == "s_cbranch_vccnz";
                if st.projected.contains(&VCC) {
                    (CondSrc::Mask(VCC), nz)
                } else if !st.words.contains_key(&VCC) && (self.wave32 || !st.words.contains_key(&(VCC + 1))) {
                    (CondSrc::Numeric64(VCC), nz)
                } else {
                    return Err((idx, format!("{}: VCC holds one word of a lane mask (not a whole mask, not a number)", i.name)));
                }
            }
            "s_cbranch_scc0" | "s_cbranch_scc1" => {
                let nz = i.name == "s_cbranch_scc1";
                match st.scc_kind {
                    Scc::Numeric => (CondSrc::Scc, nz),
                    Scc::Mask { pair, val } => {
                        let cur = if pair == EXEC { Some(st.exec) } else { st.projected.contains(&pair).then(|| st.pairs.get(&pair).copied()).flatten() };
                        if cur != Some(val) {
                            return Err((idx, format!("{}: SCC is the wave-wide nonzero flag of s{pair}, which no longer holds that mask", i.name)));
                        }
                        (CondSrc::Mask(pair), nz)
                    }
                    Scc::WaveWide => return Err((idx, format!("{}: SCC is a wave-wide flag (WQM / mask op) without a lane-mask meaning", i.name))),
                }
            }
            other => return Err((idx, format!("{other}: unsupported branch form"))),
        };
        Ok((src, jump_nz))
    }

    /// A tested condition whose outcome may differ between invocations. A lane mask is uniform only when proven
    /// from its producers (`uniform_mask`); `TRUST_VCC_BRANCH_UNIFORM` is the (off) compiler-contract shortcut.
    fn cond_varying(&mut self, st: &mut St, src: CondSrc) -> bool {
        match src {
            CondSrc::Mask(r) => {
                if TRUST_VCC_BRANCH_UNIFORM && r == VCC {
                    return false;
                }
                let v = self.pair_val(st, r);
                !self.uniform_mask(v)
            }
            CondSrc::Numeric64(r) => st.varying.contains(&r) || st.varying.contains(&(r + 1)),
            CondSrc::Scc => st.varying.contains(&(SCC_BIT as u32)),
        }
    }

    /// r47-n1: the mask's bit is the same in every invocation: every variable of its BDD support is a uniform atom.
    fn uniform_mask(&mut self, v: u32) -> bool {
        if v == FALSE || v == TRUE {
            return true;
        }
        if let Some(&u) = self.uni_memo.get(&v) {
            return u;
        }
        let (var, lo, hi) = self.bdd.n[v as usize];
        let u = self.uvars.contains(&var) && self.uniform_mask(lo) && self.uniform_mask(hi);
        self.uni_memo.insert(v, u);
        u
    }

    /// Mark the fresh BDD variable node `f` (from `Bdd::fresh`) a uniform atom.
    fn mark_uniform_atom(&mut self, f: u32) {
        if f != FALSE && f != TRUE {
            let var = self.bdd.n[f as usize].0;
            self.uvars.insert(var);
        }
    }

    /// Inside the exact/whole/exact WQM region the lowering enables every invocation (`Ctx::lane_active`).
    fn in_whole_region(&self, idx: usize) -> bool {
        self.wqm.is_some_and(|w| w.restore != w.expand && idx > w.expand && idx < w.restore)
    }

    /// EXEC is 1 in every invocation: the whole-quad region, the whole-quad EXEC `s_wqm_b64` set to the end, or the
    /// untouched entry EXEC of a stage whose invocations all start active.
    fn all_active(&self, idx: usize, st: &St) -> bool {
        self.in_whole_region(idx) || st.exec == TRUE || (self.entry_all && st.exec == self.e0)
    }

    /// Every operand of a VALU instruction holds the same value in every invocation: VGPRs in the uniform set,
    /// numeric scalars no per-lane arm wrote, lane-mask operands that are uniform masks, constants. The implicit
    /// EXEC read is the write predicate (checked by the caller), not an operand.
    fn operands_uniform(&mut self, i: &Inst, a: Access, st: &mut St) -> bool {
        if i.dpp_sdwa().is_some_and(|(tag, _)| tag != 249) {
            return false;
        }
        let raws: Vec<u32> = match i.enc {
            Enc::VOP1 | Enc::VOP2 | Enc::VOPC => vec![i.w[0] & 0x1ff],
            Enc::VOP3 | Enc::VOP3P => (0..3).map(|k| i.vop3_src_raw(k)).collect(),
            _ => return false,
        };
        // SCC, VCCZ, EXECZ as operands are wave-wide flags of the title wave; LDS-direct reads memory
        if raws.iter().any(|&r| matches!(r, 251..=254)) {
            return false;
        }
        if a.scc_read {
            return false;
        }
        for r in 0..256u32 {
            if a.reads_v(r) && !uv_has(&st.uv, r) && !(uv_has(&st.ua, r) && st.exec == st.ua_exec) {
                return false;
            }
        }
        for r in 0..128u32 {
            if !a.reads_s(r) || r == EXEC || r == EXEC + 1 {
                continue;
            }
            if st.words.contains_key(&r) {
                let k = pair_key(r);
                if !st.projected.contains(&k) {
                    return false;
                }
                let v = self.pair_val(st, k);
                if !self.uniform_mask(v) {
                    return false;
                }
            } else if st.varying.contains(&r) || st.wf.contains(&r) {
                return false;
            }
        }
        true
    }

    /// r47-n1: the uniform-VGPR transfer of one instruction. Returns whether its operands are uniform.
    fn vgpr_step(&mut self, idx: usize, i: &Inst, a: Access, st: &mut St, arm: Arm) -> bool {
        let ops = is_vector(i.enc) && self.operands_uniform(i, a, st);
        let Some(runs) = crate::wave::vgpr_writes(i) else {
            st.uv = [0; 2];
            st.ua = [0; 2];
            return ops;
        };
        if runs.is_empty() {
            return ops;
        }
        let lf = ops && crate::wave::lane_function(i);
        let pure = lf && !arm.per_lane;
        let all = self.all_active(idx, st);
        let ex = st.exec;
        let ex_uniform = self.uniform_mask(ex);
        // r66-cascade: a lane-function of uniform operands written under a per-lane EXEC is the same value in every
        // invocation active under that EXEC (tracked against exactly that mask, see `St::ua`)
        let ua_def = lf && !all && ex != FALSE && !ex_uniform;
        if ua_def && st.ua_exec != ex {
            st.ua = [0; 2];
            st.ua_exec = ex;
        }
        for (first, count) in runs {
            for r in first..first.saturating_add(count) {
                let keep = pure && (all || (ex_uniform && uv_has(&st.uv, r)));
                uv_set(&mut st.uv, r, keep);
                uv_set(&mut st.ua, r, ua_def && !keep);
            }
        }
        ops
    }

    /// VGPRs any instruction of `[lo ..= hi]` may write (`None`: unknown).
    fn written_vgprs(&self, lo: usize, hi: usize) -> Option<[u128; 2]> {
        let mut m = [0u128; 2];
        for j in lo..=hi.min(self.end) {
            for (first, count) in crate::wave::vgpr_writes(&self.ins[j])? {
                for r in first..first.saturating_add(count) {
                    uv_set(&mut m, r, true);
                }
            }
        }
        Some(m)
    }

    fn tail_is_wave_kill(&self, t: usize) -> bool {
        let all = &self.prog.ins;
        let mut j = t;
        let skip = |j: &mut usize| {
            while *j < all.len() && matches!(all[*j].name, "s_waitcnt" | "s_nop" | "s_waitcnt_vscnt" | "s_waitcnt_vmcnt" | "s_waitcnt_expcnt" | "s_waitcnt_lgkmcnt") {
                *j += 1;
            }
        };
        skip(&mut j);
        let Some(m) = all.get(j) else { return false };
        let zero_exec = if self.wave32 { "s_mov_b32" } else { "s_mov_b64" };
        if !(m.name == zero_exec && m.enc == Enc::SOP1 && m.sdst7() == EXEC && m.w[0] & 0xff == 128) {
            return false;
        }
        j += 1;
        skip(&mut j);
        let Some(e) = all.get(j) else { return false };
        // EXP: done (bit 11) and valid-mask (bit 12): EXEC = 0 discards every lane, no data is written
        if !(e.enc == Enc::EXP && e.w[0] >> 11 & 1 == 1 && e.w[0] >> 12 & 1 == 1) {
            return false;
        }
        j += 1;
        skip(&mut j);
        all.get(j).is_some_and(|x| x.name == "s_endpgm")
    }

    fn new_arm(&mut self, parent: Option<u32>) -> u32 {
        self.plan.arms.push(ArmDef { parent });
        (self.plan.arms.len() - 1) as u32
    }

    /// A conditional branch to the instruction after the innermost loop's back edge: the invocation leaves when the
    /// condition holds for it (the one-lane wave takes the branch exactly then).
    fn loop_break(&mut self, idx: usize, st: &mut St, arm: Arm) -> Result<usize, Why> {
        let (src, jump_nz) = self.cond(idx, st)?;
        let exec_exit = if let Some(loop_arm) = self.loop_stack.last().and_then(|l| l.quad) {
            if arm.id != loop_arm {
                return Err((idx, "quad loop exit is nested in an instruction arm".into()));
            }
            // A wave only leaves when EXEC is empty. Dropping this lane from the vote is exact only
            // when its EXEC bit is already zero, including the equivalent VCC=EXEC test.
            if jump_nz || !matches!(src, CondSrc::Mask(p) if self.pair_val(st, p) == st.exec) {
                return Err((idx, "quad loop exit is not a zero test of the current EXEC mask".into()));
            }
            Some(st.exec)
        } else {
            None
        };
        let varying = self.cond_varying(st, src);
        self.plan.breaks.insert(idx, BreakDef { src, jump_nz });
        self.plan.preds.remove(&idx);
        self.plan.erased.remove(&idx);
        let mut exit = st.clone();
        if (src == CondSrc::Mask(EXEC) && !jump_nz) || exec_exit.is_some() {
            // taken only when this invocation's EXEC bit is zero
            self.set_mask(&mut exit, EXEC, FALSE);
        }
        let lc = self.loop_stack.last_mut().expect("loop");
        lc.varying |= varying;
        lc.quad_exit_exec.extend(exec_exit.map(|e| (idx, e)));
        lc.exits.push(exit);
        Ok(idx + 1)
    }

    /// What differs between a loop's header state `h` and the state `e` at a back edge or break: (registers live at the
    /// header, which must be havocked there; registers dead at the header, unknown only after the loop).
    fn loop_diff(&self, hdr: usize, idx: usize, h: &St, e: &St, with_exec: bool) -> Result<(Havoc, Havoc), Why> {
        let mut d = Havoc::default();
        let mut dead = Havoc::default();
        let live = |r: u32| bit_get(&self.live[hdr], r as usize);
        for k in h.projected.symmetric_difference(&e.projected) {
            if self.mask_words(*k).any(live) {
                return Err((idx, format!("lane-mask pair s{k} is projected on one path through the loop and not on another (and read at the loop header)")));
            }
            dead.classes.insert(*k);
        }
        for r in 0..128u32 {
            if r == EXEC || r == EXEC + 1 {
                continue;
            }
            let lv = live(r);
            macro_rules! set {
                () => {
                    if lv { &mut d } else { &mut dead }
                };
            }
            match (h.words.get(&r).copied(), e.words.get(&r).copied()) {
                (None, None) => {
                    if Self::vn(h, r) != Self::vn(e, r) {
                        set!().sregs.insert(r);
                    }
                }
                (Some((a, x)), Some((b, y))) => {
                    if a == b {
                        if x != y {
                            set!().words.insert(r);
                        }
                    } else if live(r) {
                        return Err((idx, format!("s{r} is the low word of a lane mask on one path through the loop and the high word on another")));
                    } else {
                        dead.classes.insert(self.mask_key(r));
                    }
                }
                _ => {
                    if live(r) {
                        return Err((idx, format!("s{r} changes between a lane-mask word and a number inside the loop")));
                    }
                    dead.classes.insert(self.mask_key(r));
                }
            }
            if e.varying.contains(&r) && !h.varying.contains(&r) {
                set!().varying.insert(r);
            }
        }
        if with_exec && h.exec != e.exec {
            d.exec = true;
        }
        if h.scc != e.scc || h.scc_kind != e.scc_kind {
            let num = Some(h.scc_kind == Scc::Numeric && e.scc_kind == Scc::Numeric);
            if bit_get(&self.live[hdr], SCC_BIT) {
                d.scc = num;
            } else {
                dead.scc = num;
            }
        }
        if e.varying.contains(&(SCC_BIT as u32)) && !h.varying.contains(&(SCC_BIT as u32)) {
            d.varying.insert(SCC_BIT as u32);
        }
        let keys: BTreeSet<(u32, u32)> = h.slots.keys().chain(e.slots.keys()).chain(h.slot_vn.keys()).chain(e.slot_vn.keys()).copied().collect();
        for k in keys {
            if h.slots.get(&k) != e.slots.get(&k) || h.slot_vn.get(&k) != e.slot_vn.get(&k) || h.vslots.contains(&k) != e.vslots.contains(&k) {
                d.slots.insert(k);
            }
        }
        for k in 0..h.cover.len() {
            if h.cover[k] != e.cover[k] || h.spill_gen[k] != e.spill_gen[k] {
                d.cover.insert(k);
            }
        }
        for r in 0..256u32 {
            if uv_has(&h.uv, r) && !uv_has(&e.uv, r) {
                d.vregs.insert(r);
            }
            if uv_has(&h.ua, r) && !(uv_has(&e.ua, r) && e.ua_exec == h.ua_exec) {
                d.vregs.insert(r);
            }
        }
        Ok((d, dead))
    }

    /// Make every register of `hv` unknown (fresh value identities; scalar values loop-carried, hence per-invocation).
    fn apply_havoc(&mut self, st: &mut St, hv: &Havoc, narrow: Option<u32>, mark_varying: bool) {
        for &r in &hv.sregs {
            let x = Self::fresh_vn(st);
            st.sv.insert(r, x);
            if mark_varying {
                st.varying.insert(r);
            }
        }
        let mut done = BTreeSet::new();
        for &r in &hv.words {
            let k = self.mask_key(r);
            if st.projected.contains(&k) {
                if !done.insert(k) {
                    continue;
                }
                let v = self.bdd.fresh();
                for w in self.mask_words(k) {
                    if let Some(&(lo, _)) = st.words.get(&w) {
                        st.words.insert(w, (lo, v));
                    }
                    let x = Self::fresh_vn(st);
                    st.sv.insert(w, x);
                    st.varying.remove(&w);
                }
                st.pairs.insert(k, v);
            } else {
                let v = self.bdd.fresh();
                if let Some(&(lo, _)) = st.words.get(&r) {
                    st.words.insert(r, (lo, v));
                }
                let x = Self::fresh_vn(st);
                st.sv.insert(r, x);
                st.varying.remove(&r);
            }
        }
        if hv.exec {
            let mut v = self.bdd.fresh();
            if let Some(e0) = narrow {
                v = self.bdd.and(e0, v);
            }
            self.set_mask(st, EXEC, v);
        }
        if let Some(numeric) = hv.scc {
            st.scc = self.bdd.fresh();
            st.scc_kind = if numeric { Scc::Numeric } else { Scc::WaveWide };
            if numeric && mark_varying {
                st.varying.insert(SCC_BIT as u32);
            }
        }
        for &k in &hv.slots {
            st.slots.remove(&k);
            let x = Self::fresh_vn(st);
            st.slot_vn.insert(k, x);
            if mark_varying {
                st.vslots.insert(k);
            }
        }
        for &k in &hv.cover {
            st.cover[k] = FALSE;
            st.spill_gen[k] += 1;
        }
        st.varying.extend(hv.varying.iter().copied());
        for &r in &hv.vregs {
            uv_set(&mut st.uv, r, false);
            uv_set(&mut st.ua, r, false);
        }
        for &k in &hv.classes {
            for w in self.mask_words(k) {
                st.words.remove(&w);
                let x = Self::fresh_vn(st);
                st.sv.insert(w, x);
                st.varying.remove(&w);
            }
            if k != EXEC {
                st.projected.remove(&k);
                let f = self.bdd.fresh();
                st.pairs.insert(k, f);
            }
        }
    }

    /// A loop `[h ..= back]`. Two models, tried in order:
    ///
    /// * **uniform**: every exit and back-edge condition is a number computed from wave-uniform scalars (no per-lane
    ///   write reached it). Every invocation then iterates the same number of times, exactly as the title wave does;
    ///   scalars stay wave-uniform and lane-crossing effects (implicit-derivative samples) stay legal, as the SPIR-V
    ///   loop is in uniform control flow.
    /// * **per-lane**: some condition is a lane mask or a per-invocation number. The title code runs on a one-lane wave
    ///   (this invocation iterates until its own condition leaves). Exact against the title wave when the body is
    ///   lane-local and every loop-carried result is either dead after the loop or a per-invocation scalar observed by
    ///   lane-local VALU only (the wave's extra iterations for other lanes run with this lane's EXEC off).
    fn loop_at(&mut self, h: usize, hi: usize, st: &mut St, arm: Arm) -> Result<usize, Why> {
        let entry = st.clone();
        // r49-p1: a waterfall whose every invocation leaves after its own iteration is straight-line code
        let mut once_err = None;
        if self.once_candidate(h) {
            let mut s = entry.clone();
            match self.waterfall_once(h, hi, &mut s, arm) {
                Ok(x) => {
                    *st = s;
                    return Ok(x);
                }
                Err(e) => once_err = Some(e),
            }
        }
        let general = match self.loop_attempt(h, hi, &entry, arm, false, false) {
            Ok(Some(v)) => Ok(v),
            Ok(None) => self.loop_attempt(h, hi, &entry, arm, true, false).map(|v| v.expect("per-lane loops are always planned or refused")),
            Err(e) => Err(e),
        };
        let general = match general {
            Err(_) if self.allow_quad_loops && !self.wave32 && !self.entry_all && self.wqm.is_some()
                && self.loop_back[&h].len() == 1
                && self.ins[h..self.loop_back[&h][0]].iter().any(implicit_derivative) =>
            {
                self.loop_attempt(h, hi, &entry, arm, true, true)
                    .map(|v| v.expect("quad loops are always planned or refused"))
            }
            other => other,
        };
        match general {
            Ok((x, xs)) => {
                *st = xs;
                Ok(x)
            }
            // the single-trip proof's refusal names the waterfall obligation; the general loop refusal follows
            Err((at, why)) => Err(match once_err {
                Some((oa, ow)) => (oa, format!("{ow} [as a general loop: {:#x}: {why}]", self.ins[at].pc)),
                None => (at, why),
            }),
        }
    }

    /// r49-p1: a waterfall loop `H: v_readfirstlane_b32 sD, vS; <plain eq compare of sD, vS> ...;
    /// s_cbranch_execnz H` with one back edge.
    fn once_candidate(&self, h: usize) -> bool {
        // the back edge may target a wait/nop before the head (`L: s_waitcnt; v_readfirstlane_b32 ...` in 1-6865)
        let head = (h..self.end).find(|&j| !matches!(self.ins[j].name, "s_waitcnt" | "s_nop" | "s_waitcnt_vscnt" | "s_waitcnt_vmcnt" | "s_waitcnt_expcnt" | "s_waitcnt_lgkmcnt"));
        let Some([back]) = self.loop_back.get(&h).map(Vec::as_slice) else { return false };
        self.ins[*back].name == "s_cbranch_execnz" && head.is_some_and(|j| {
            if self.wave32 {
                self.prog.waterfall_compare32(j, *back).is_some()
            } else {
                crate::wave::waterfall_compare(self.prog, j).is_some()
            }
        })
    }

    /// r49-p1: single-trip waterfall. In the lane-local projection the head reads this invocation's own value, the
    /// equality compare is identically true (`wf_cmp`), so the iteration's EXEC is the entry EXEC; when the body
    /// then removes exactly those lanes, EXEC is empty at the back edge in every invocation and the back edge is
    /// never taken: each invocation runs the body once, as its own iteration in the title wave. The body is walked
    /// as straight-line code (no SPIR-V loop). Obligations, refused with the exact reason: no conditional exit, EXEC
    /// proven empty at the back edge, no store/atomic/export in the body (iterations would reorder them), and every
    /// scalar, SCC or spill slot the body writes is dead after the loop (the title wave leaves the last iteration's
    /// wave-uniform value there, not this invocation's). Cross-lane operations in the body are refused except
    /// implicit-derivative samples whose address VGPRs the body does not write (`linear_derivatives`).
    fn waterfall_once(&mut self, h: usize, hi: usize, st: &mut St, arm: Arm) -> Result<usize, Why> {
        let b = self.loop_back[&h][0];
        let x = b + 1;
        let pc = self.ins[h].pc;
        if x > hi {
            return Err((h, format!("waterfall loop at {pc:#x} leaves the enclosing region (not properly nested)")));
        }
        if let Some(w) = self.wqm {
            if w.restore != w.expand && h <= w.restore && b >= w.save {
                return Err((h, format!("waterfall loop at {pc:#x} overlaps the fragment exact/whole/exact WQM region")));
            }
        }
        self.in_loop.insert(h);
        self.loop_stack.push(LoopCtx { exit: x, exits: vec![], varying: false, once: Some((h, b)), linear: true, participants:false, quad: None, quad_exit_exec: vec![] });
        let r = self.walk(h, b, st, arm);
        let lc = self.loop_stack.pop().expect("loop");
        self.in_loop.remove(&h);
        r?;
        if !lc.exits.is_empty() {
            return Err((h, format!("waterfall loop at {pc:#x} has a conditional exit (not a single-trip body)")));
        }
        self.plan.arm_of[b] = arm.id;
        self.exec_at[b] = st.exec;
        let (src, jump_nz) = self.cond(b, st)?;
        if !(src == CondSrc::Mask(EXEC) && jump_nz && st.exec == FALSE) {
            return Err((b, format!("waterfall loop at {pc:#x}: EXEC at the back edge is not proven empty (not a single-trip body)")));
        }
        let (mut wr, mut scc_w) = (0u128, false);
        for j in h..b {
            wr |= self.written[j];
            scc_w |= self.scc_written[j];
            if self.side[j] {
                return Err((j, format!("{}: store/atomic/export inside the waterfall loop at {pc:#x} (its iterations order the effects)", self.ins[j].name)));
            }
        }
        for r in 0..128u32 {
            if r != EXEC && r != EXEC + 1 && wr >> r & 1 == 1 && bit_get(&self.live[x], r as usize) {
                return Err((x, format!("s{r} written in the waterfall loop at {pc:#x} is read after it (the title wave holds the last iteration's value)")));
            }
        }
        if scc_w && bit_get(&self.live[x], SCC_BIT) {
            return Err((x, format!("SCC written in the waterfall loop at {pc:#x} is read after it")));
        }
        if (129..512usize).any(|id| (h..b).any(|j| bit_get(&self.slot_written[j], id)) && bit_get(&self.live[x], id)) {
            return Err((x, format!("a scalar spill slot written in the waterfall loop at {pc:#x} is read after it")));
        }
        for r in 0..128u32 {
            if wr >> r & 1 == 1 {
                st.wf.remove(&r);
            }
        }
        self.plan.waterfall_once.insert(h, b);
        self.plan.erased.insert(b);
        self.plan.preds.remove(&b);
        Ok(x)
    }

    /// r49-p1: an implicit-derivative sample at `idx` whose operands every Vulkan invocation of the quad evaluates
    /// in the same linear code, with the title's predicated register values. The linear lowering samples in every
    /// invocation (`mem::spirv::img_sample` is unconditional; only the result write is predicated) in uniform
    /// control flow, so the native derivative is the difference of the quad's coordinate operands. The title's
    /// texture unit forms the same difference from the quad's address VGPRs whatever the EXEC of the neighbour
    /// (the NonUniformResourceIndex waterfall, which narrows EXEC to the lanes of one descriptor around an
    /// implicit-LOD sample, depends on it), and a predicated write keeps an inactive lane's old value, as the
    /// lowering's `select(lane_active, new, old)` does. Requires: Wave64 (Wave32 has its own quad proof), no
    /// enclosing SPIR-V loop (an arm-guarded or per-lane loop is non-uniform control flow), and inside a
    /// single-trip waterfall no address VGPR written by its body (neighbours in other iterations would see another
    /// value).
    ///
    /// A fragment DPP quad permutation (`alu::pixel_quad`) is admitted under the same linear-code condition outside
    /// single-trip bodies: its lowering reads the source invocation's `lane_active` (arm predicate included) by a
    /// quad broadcast and applies the ISA's bound_ctrl / fetch-inactive rule to an inactive source exactly; inside a
    /// waterfall body the source lane may be active in another iteration, which linear code cannot see.
    fn linear_quad_dpp(&self, i: &Inst) -> bool {
        !self.wave32
            && i.dpp_sdwa().is_some_and(|(tag, ctl)| tag == 250 && (ctl >> 8) & 511 <= 0xff && (ctl >> 24) & 0xf == 0xf && (ctl >> 28) & 0xf == 0xf)
            && self.loop_stack.iter().all(|l| l.linear && l.once.is_none() && l.quad.is_none())
    }

    /// r388 follow-up 4: an implicit-LOD `image_sample*` at `idx` inside a per-lane arm takes its quad derivatives
    /// from the quad lanes' coordinate VGPRs even where they are inactive (EXEC gates writes only), i.e. from the
    /// values at the arm entry when no instruction on the way writes them. Returns the arm-entry EXEC narrowing
    /// instruction (in the converged whole-quad region) or the named refusal.
    fn arm_grad_entry(&self, idx: usize, arm: Arm) -> Result<usize, String> {
        use crate::mem::{Deriv, ImageKind, MemInst};
        let i = &self.ins[idx];
        if !i.name.starts_with("image_sample") {
            return Err(format!("{} is not an image_sample (gather / LOD query)", i.name));
        }
        let img = match MemInst::decode_at(&i.w[..usize::from(i.nw)], 0) {
            Some(Ok((MemInst::Image(img), _))) => img,
            _ => return Err("MIMG layout not decoded".into()),
        };
        let ImageKind::Sample(m) = img.kind else { return Err("not a sample".into()) };
        if m.bias {
            return Err("bias variant (explicit gradients cannot carry the LOD bias)".into());
        }
        if m.clamp || m.lod || m.lz || m.deriv != Deriv::None || m.g16 {
            return Err("not a plain implicit-LOD sample".into());
        }
        if img.a16 {
            return Err("16-bit packed address".into());
        }
        let Some(g) = img.dim.grads() else {
            return Err(format!("{:?} sampling needs the face-projected derivative", img.dim));
        };
        let waterfall = match self.loop_stack.as_slice() {
            [] => None,
            [LoopCtx { once: Some((h, b)), linear: true, .. }] if self.wave32 => Some((*h, *b)),
            _ => return Err("not a per-lane arm outside loops".into()),
        };
        if arm.id.is_none() || !arm.per_lane {
            return Err("not a per-lane arm outside loops".into());
        }
        let layout = img.addr_layout().map_err(|e| format!("{e:?}"))?;
        let coords: Vec<u32> = layout.iter().enumerate()
            .filter(|(_, c)| matches!(c, crate::mem::AddrComp::Coord(n) if *n < g))
            .map(|(k, _)| img.addr_vgpr(k))
            .collect();
        // PS3302 DB0 branches directly on VCC with whole-quad EXEC.
        // Capture at that branch, after the last coordinate updates.
        let vcc = |j: usize| self.wave32 && matches!(self.ins[j].name, "s_cbranch_vccz" | "s_cbranch_vccnz");
        // PS5197 058C..05C8. The single-trip save selects one descriptor
        // group inside the outer arm. Capture before the outer narrowing.
        let before = waterfall.map_or(idx, |(h, _)| h);
        let Some(e) = (0..before).rev().find(|&j| vcc(j) || self.acc[j].is_none_or(|a| a.writes_s(EXEC))) else {
            return Err("no EXEC narrowing before the sample".into());
        };
        if let Some((h, b)) = waterfall {
            if !self.wqm.is_some_and(|w| w.expand < h && w.restore == w.expand)
                || !self.linear_prefix32(h)
                || self.loop_back.range(h + 1..=b).next().is_some()
                || self.ins[..=b].iter().any(|op| matches!(op.name, "s_trap" | "s_endpgm"))
            {
                return Err("waterfall gradient requires a flat, converged WQM arm".into());
            }
            let anchor = if self.ins[e].name == "s_and_saveexec_b32" && self.plan.arm_of[e].is_none() {
                e
            } else {
                // Nested masks (PS5197 2064..20B8) may calculate the
                // address after narrowing. All lanes reach this linear
                // header, before the first descriptor group is selected.
                h
            };
            let writes = self.written_vgprs(anchor, b).ok_or("unknown VGPR write around waterfall")?;
            if let Some(r) = coords.iter().find(|&&r| uv_has(&writes, r)) {
                return Err(format!("address VGPR v{r} written inside the waterfall arm"));
            }
            return Ok(anchor);
        }
        // A flattened nested arm computes its coordinates with predicated
        // writes. Capture the old values in disabled neighbours at the sample
        // (PS3302 10CC, PS5197 09F0), even after erased descriptor loops.
        if self.wave32 && self.plan.arm_of[e].is_some()
            && self.wqm.is_some_and(|w| e > w.expand)
            && self.linear_prefix32(before)
            && (vcc(e) || matches!(self.ins[e].name, "s_mov_b32" | "s_and_saveexec_b32") || self.ins[e].name.starts_with("v_cmpx_"))
        {
            return Ok(idx);
        }
        // PS5197 3A18..3B70 recomputes UVs after cmpx. If every
        // coordinate already has a whole-quad definition, linear arm
        // writes preserve the right old value in each disabled neighbour.
        if self.wave32 && (self.ins[e].name.starts_with("v_cmpx_") || self.ins[e].name == "s_and_saveexec_b32")
            && self.exec_at[e] == TRUE
            && self.linear_prefix32(idx) && self.wqm.is_some_and(|w| {
                w.expand < e && w.expand == w.restore && coords.iter().all(|&r| {
                    (w.expand + 1..e).rev().any(|j| self.plan.arm_of[j].is_none()
                        && self.exec_at[j] == TRUE && self.acc[j].is_some_and(|a| a.writes_v(r))
                        && !self.plan.waterfall_once.range(..=j).next_back().is_some_and(|(_, &back)| j <= back))
                })
            })
            && (e..idx).any(|j| self.acc[j].is_some_and(|a| coords.iter().any(|&r| a.writes_v(r))))
        {
            return Ok(idx);
        }
        if self.plan.arm_of[e].is_some() || self.exec_at[e] != TRUE {
            return Err(format!("arm not entered from a converged whole-quad region (EXEC narrowing at {:#x})", self.ins[e].pc));
        }
        if self.loop_back.iter().any(|(&h, backs)| h <= e && backs.iter().any(|&b| b >= e)) {
            return Err("arm entry inside a loop".into());
        }
        // PS5116 5744..575C: both samples overwrite their UVs. The first
        // write cannot reach the second arm. Require the exact diamond and
        // the first sample's existing proof at the same converged branch.
        // PS5101 also waits for scalar memory before each sample.
        let peer_sample = self.prog.index_of(self.ins[e].branch_target()).and_then(|target| {
            if !vcc(e) || target < e + 3 || target > idx {
                return None;
            }
            let peer = target - 2;
            let exit = &self.ins[target - 1];
            let waits = |start, end| (start..end).all(|j: usize| self.ins[j].name == "s_waitcnt");
            (waits(e + 1, peer) && waits(target, idx)
                && exit.name == "s_branch"
                && self.prog.index_of(exit.branch_target()) == Some(idx + 1)
                && self.plan.arm_of[peer].is_some_and(|id| Some(id) != arm.id && Some(id) == self.plan.arm_of[target - 1])
                && self.plan.arm_grads.get(&peer) == Some(&e)
                && self.linear_prefix32(idx)).then_some(peer)
        });
        for j in e..idx {
            let x = &self.ins[j];
            // The other side of a forward VCC diamond jumps over this
            // sample. Only the proven sibling sample is exempt below.
            let peer_exit = vcc(e) && x.name == "s_branch" && self.linear_prefix32(idx)
                && self.prog.index_of(self.ins[e].branch_target()) == Some(j + 1)
                && self.prog.index_of(x.branch_target()).is_some_and(|target| target > idx);
            if (x.name.starts_with("s_cbranch") && x.name != "s_cbranch_execz" && !(j == e && vcc(j))) || (x.name == "s_branch" && !peer_exit) {
                return Err(format!("{} at {:#x} between the arm entry and the sample", x.name, x.pc));
            }
            let Some(a) = self.acc[j] else { return Err(format!("{} at {:#x}: register access not modelled", x.name, x.pc)) };
            if peer_sample == Some(j) {
                continue;
            }
            if let Some(r) = coords.iter().find(|&&r| a.writes_v(r)) {
                return Err(format!("address VGPR v{r} written inside the arm at {:#x}", x.pc));
            }
        }
        Ok(e)
    }

    fn linear_derivatives(&self, idx: usize) -> bool {
        if self.wave32 || self.loop_stack.iter().any(|l| !l.linear) {
            return false;
        }
        let Some(a) = self.acc[idx] else { return false };
        self.loop_stack.iter().filter_map(|l| l.once).all(|(h, b)| {
            self.written_vgprs(h, b).is_some_and(|m| m[0] & a.vread[0] == 0 && m[1] & a.vread[1] == 0)
        })
    }

    /// Only loops already inside the proven fragment WQM expansion can use the full-quad schedule.
    /// Keep the proof flat: a genuine nested loop, waterfall, or external effect needs its own schedule.
    fn check_quad_loop_shape(&mut self, h: usize, b: usize, entry: &St, arm: Arm) -> Result<(), Why> {
        if !self.wqm.is_some_and(|w| w.restore == w.expand && w.expand < h) {
            return Err((h, "quad loop requires a proven fragment whole-quad entry before its header".into()));
        }
        if !self.loop_stack.is_empty() || self.loop_back.range(h + 1..=b).next().is_some() {
            return Err((h, "nested loops/waterfalls do not have a quad-convergent schedule".into()));
        }
        if arm.per_lane {
            let skipped = self.bdd.not(self.reach);
            if self.bdd.and(entry.exec, skipped) != FALSE || self.bdd.blown {
                return Err((h, "quad loop in a varying arm can exclude an EXEC-enabled neighbour".into()));
            }
        }
        // An inactive neighbour may contribute the value it had before the first iteration, even if
        // it never took a trip. A temporary not written in every lane before the loop is not a
        // proven coordinate: the builder's zero-initialized variable is not an RDNA entry value.
        let mut defined = [0u128; 2];
        let wqm = self.wqm.expect("quad entry was checked");
        for j in wqm.expand + 1..h {
            if self.plan.arm_of[j].is_none() && self.exec_at[j] == TRUE
                && !self.plan.loops.range(..=j).next_back().is_some_and(|(_, l)| j <= l.back)
                && !self.plan.waterfall_once.range(..=j).next_back().is_some_and(|(_, &back)| j <= back)
            {
                if let Some(a) = self.acc[j] {
                    defined[0] |= a.vwrite[0];
                    defined[1] |= a.vwrite[1];
                }
            }
        }
        for (off, i) in self.ins[h..b].iter().enumerate() {
            let quad_sample = matches!(i.name, "image_sample" | "image_sample_a");
            if quad_sample {
                let a = self.acc[h + off].ok_or_else(|| (h + off, "quad sample coordinate layout not modelled".into()))?;
                // A parked invocation still evaluates the sample. The guest must not modify
                // its resource/sampler operands in the loop; EXEC is only the write predicate.
                let scalar_operands = a.sread & !(3u128 << EXEC);
                if self.acc[h..=b].iter().any(|a| a.is_none_or(|a| a.swrite & scalar_operands != 0)) {
                    return Err((h + off, "quad sample scalar operands can change inside the loop".into()));
                }
                for (word, &defs) in defined.iter().enumerate() {
                    let missing = a.vread[word] & !defs;
                    if missing != 0 {
                        let v = 128 * word + missing.trailing_zeros() as usize;
                        return Err((h + off, format!("quad sample coordinate v{v} has no proven full-quad definition before the loop; a neighbour can leave before writing it")));
                    }
                }
            }
            if side_effect(i) || (!quad_sample && cross_lane(i, false).is_some())
                || matches!(i.name, "s_quadmask_b64" | "v_writelane_b32" | "v_readlane_b32" | "s_sendmsg" | "s_sendmsghalt")
            {
                return Err((h + off, format!("{}: side effect or cross-lane state in a quad loop", i.name)));
            }
            // No speculative memory effect (or changing a descriptor while other lanes run as helpers).
            if matches!(i.enc, Enc::SMEM | Enc::DS | Enc::FLAT | Enc::MUBUF | Enc::MTBUF | Enc::VINTRP)
                || (i.enc == Enc::MIMG && !quad_sample)
            {
                return Err((h + off, format!("{}: quad loop only models read-only image_sample/image_sample_a", i.name)));
            }
        }
        Ok(())
    }

    fn check_quad_loop_masks(&mut self, h: usize, b: usize, mut active: u32, exits: &[(usize, u32)]) -> Result<(), Why> {
        let mut next = exits.iter().peekable();
        for j in h..=b {
            let left = self.bdd.not(active);
            if self.bdd.and(self.exec_at[j], left) != FALSE {
                return Err((j, "quad loop can re-enable a finished lane".into()));
            }
            if let Some((_, exec)) = next.next_if(|(at, _)| *at == j) {
                active = *exec;
            }
        }
        if self.bdd.blown {
            return Err((h, "quad loop EXEC implication exceeded the BDD node cap".into()));
        }
        Ok(())
    }

    fn check_quad_loop_live_out(&self, h: usize, b: usize, x: usize) -> Result<(), Why> {
        // SALU executes once per *wave* iteration on RDNA, even when this quad has finished. The last
        // scalar copy in the native quad can differ from the title wave's final value. Do not expose it.
        for j in h..b {
            for r in 0..126 {
                if self.written[j] >> r & 1 == 1 && bit_get(&self.live[x], r) {
                    return Err((x, format!("quad loop writes s{r} at {:#x} and it is read after the loop (wave-final scalar differs)", self.ins[j].pc)));
                }
            }
            if self.scc_written[j] && bit_get(&self.live[x], SCC_BIT) {
                return Err((x, "quad loop writes SCC and it is read after the loop (wave-final SCC differs)".into()));
            }
        }
        Ok(())
    }

    /// `Ok(None)`: the uniform model met a per-invocation condition (retry per-lane).
    fn loop_attempt(&mut self, h: usize, hi: usize, entry: &St, arm: Arm, lane_local: bool, quad: bool) -> Result<Option<(usize, St)>, Why> {
        let backs = self.loop_back[&h].clone();
        let pc = self.ins[h].pc;
        if backs.len() != 1 {
            return Err((h, format!("loop at {pc:#x} has {} back edges (a `continue` path)", backs.len())));
        }
        let b = backs[0];
        let x = b + 1;
        if x > hi {
            return Err((h, format!("loop at {pc:#x} leaves the enclosing region (not properly nested)")));
        }
        // inside a predicated arm the lowering guards the whole loop with the arm predicate (`if arm { loop }`)
        if lane_local && !quad {
            if let Some(w) = self.wqm {
                if h <= w.restore && b >= w.save {
                    return Err((h, format!("loop at {pc:#x} has per-invocation trip counts and overlaps the fragment WQM region (derivative groups need the title's lockstep)")));
                }
            }
        }
        if quad {
            self.check_quad_loop_shape(h, b, entry, arm)?;
        }
        let back = self.ins[b];
        let always = back.name == "s_branch";
        let participants = self.wave32 && self.per_inv && !quad && always && arm.id.is_some()
            && self.wqm.is_some_and(|w| h>w.expand)
            && self.loop_stack.iter().all(|l|l.participants)
            && participants::prove(self.prog,h,b);
        if !always && !back.name.starts_with("s_cbranch") {
            return Err((b, format!("{}: unsupported loop back edge", back.name)));
        }
        let mut back_cond = None;
        self.plan.arm_of[b] = arm.id;
        let mut hv = Havoc::default();
        let mut dead_all = Havoc::default();
        // EXEC at the header: the entry EXEC narrowed by this iteration's lanes (checked below: the body only narrows)
        let mut narrow = Some(entry.exec);
        self.in_loop.insert(h);
        let mut result = Err((h, format!("loop at {pc:#x}: iteration state did not reach a fixpoint")));
        for _ in 0..8 {
            let mut hst = entry.clone();
            // r49-p1: at the header of iteration k a loop-carried scalar is not per-invocation by itself. Lanes enter
            // together and leave for good, scalar instructions run once per title iteration whatever EXEC is, so an
            // invocation still in the loop at its k-th iteration holds what the title wave holds in iteration k
            // (e.g. the SGPR counter `s12` of deferred_cube PS 1-255 used as a descriptor-table offset). A scalar
            // that does become per-invocation in the body (a per-lane arm or a varying input wrote it) is in
            // `hv.varying` from the walk and is still marked. After the loop (`xs` below) every loop-carried scalar
            // stays per-invocation: the title wave leaves the last iteration's value, this invocation its own.
            self.apply_havoc(&mut hst, &hv, narrow, false);
            if quad && !hv.exec {
                // The proof must also cover later, narrower iterations, even when the first one has EXEC=all.
                let left = self.bdd.fresh();
                let exec = self.bdd.and(entry.exec, left);
                self.set_mask(&mut hst, EXEC, exec);
            }
            if lane_local {
                // per-invocation trip counts: a VGPR the loop writes differs between invocations at the header
                match self.written_vgprs(h, b) {
                    Some(m) => {
                        hst.uv[0] &= !m[0];
                        hst.uv[1] &= !m[1];
                        hst.ua[0] &= !m[0];
                        hst.ua[1] &= !m[1];
                    }
                    None => {
                        hst.uv = [0; 2];
                        hst.ua = [0; 2];
                    }
                }
            }
            let mut s = hst.clone();
            self.loop_stack.push(LoopCtx {
                exit: x, exits: vec![], varying: false, once: None,
                linear: quad || (!lane_local && !arm.per_lane),
                participants,
                quad: quad.then_some(arm.id), quad_exit_exec: vec![],
            });
            let r = self.walk(h, b, &mut s, Arm { id: arm.id, per_lane: arm.per_lane || lane_local });
            let mut lc = self.loop_stack.pop().expect("loop");
            if let Err(e) = r {
                result = Err(e);
                break;
            }
            self.exec_at[b] = s.exec;
            if quad {
                if let Err(e) = self.check_quad_loop_masks(h, b, hst.exec, &lc.quad_exit_exec) {
                    result = Err(e);
                    break;
                }
            }
            // back edge: continue while the condition holds
            let mut back_exit = s.clone();
            if !always {
                let (src, jump_nz) = match self.cond(b, &mut s) {
                    Ok(c) => c,
                    Err(e) => {
                        result = Err(e);
                        break;
                    }
                };
                if quad && !(jump_nz && matches!(src, CondSrc::Mask(p) if self.pair_val(&mut s, p) == s.exec)) {
                    result = Err((b, "quad loop back edge does not continue on nonempty EXEC".into()));
                    break;
                }
                lc.varying |= self.cond_varying(&mut s, src);
                back_cond = Some(BreakDef { src, jump_nz });
                back_exit = s.clone();
                if let CondSrc::Mask(p) = src {
                    // leaving on a clear bit of `p` with EXEC equal to `p`: EXEC is clear on exit
                    let pv = if p == EXEC { s.exec } else { self.pair_val(&mut s, p) };
                    if jump_nz && pv == s.exec {
                        self.set_mask(&mut back_exit, EXEC, FALSE);
                    }
                }
            }
            if lc.varying && !lane_local {
                result = Ok(None);
                break;
            }
            if hv.exec && narrow.is_some() {
                let e0 = entry.exec;
                let n = self.bdd.not(e0);
                let mut ok = self.bdd.and(s.exec, n) == FALSE;
                for e in &lc.exits {
                    ok &= self.bdd.and(e.exec, n) == FALSE;
                }
                if !ok {
                    narrow = None;
                    continue;
                }
            }
            let mut d = match self.loop_diff(h, b, &hst, &s, true) {
                Ok((d, dead)) => {
                    dead_all.union(&dead);
                    d
                }
                Err(e) => {
                    result = Err(e);
                    break;
                }
            };
            let mut bad = None;
            for e in &lc.exits {
                match self.loop_diff(h, b, &hst, e, false) {
                    Ok((x, dead)) => {
                        d.union(&x);
                        dead_all.union(&dead);
                    }
                    Err(e) => bad = Some(e),
                }
            }
            if let Some(e) = bad {
                result = Err(e);
                break;
            }
            if !d.subset_of(&hv) {
                hv.union(&d);
                continue;
            }
            if always && lc.exits.is_empty() {
                result = Err((b, format!("loop at {pc:#x}: unconditional back edge and no conditional exit")));
                break;
            }
            // state after the loop: everything the iterations touch is unknown (per-invocation for numeric scalars
            // in the per-lane model); EXEC is the common value at every exit, else unknown
            let mut xs = hst.clone();
            let mut hx = hv.clone();
            hx.union(&dead_all);
            self.apply_havoc(&mut xs, &hx, None, lane_local);
            let mut execs: Vec<u32> = lc.exits.iter().map(|e| e.exec).collect();
            if !always {
                execs.push(back_exit.exec);
            }
            let ev = if execs.iter().all(|&v| v == execs[0]) { execs[0] } else { self.bdd.fresh() };
            self.set_mask(&mut xs, EXEC, ev);
            if lane_local {
                let mut why = None;
                for &r in hx.words.iter() {
                    if bit_get(&self.live[x], r as usize) {
                        why = Some(format!("lane-mask word s{r} written in the loop at {pc:#x} is read after it (an exited invocation's bit is not what the title wave left)"));
                    }
                }
                if hx.scc.is_some() && bit_get(&self.live[x], SCC_BIT) {
                    why = Some(format!("SCC written in the loop at {pc:#x} is read after it"));
                }
                // r388 follow-up 9: the same slot (its liveness id), not any slot written in the loop vs any slot live after
                for &(bank, lane) in hx.slots.iter() {
                    let Some(&id) = self.slot_id.get(&(bank, lane)) else { continue };
                    if bit_get(&self.live[x], id) {
                        let read = (x..self.ins.len().min(self.eff.len())).find(|&j| bit_get(&self.eff[j].reads, id));
                        let at = read.map_or(String::new(), |j| format!(" (first read at {:#x})", self.ins[j].pc));
                        why = Some(format!("scalar spill slot v{bank}[{lane}] written in the loop at {pc:#x} is read after it{at}"));
                        break;
                    }
                }
                if let Some(w) = why {
                    result = Err((x, w));
                    break;
                }
            }
            if quad {
                if let Err(e) = self.check_quad_loop_live_out(h, b, x) {
                    result = Err(e);
                    break;
                }
            }
            self.plan.loops.insert(h, LoopDef { back: b, always, cond: back_cond, lane_local, quad_convergent: quad, quad_participants:participants });
            self.plan.back_edges.insert(b, h);
            result = Ok(Some((x, xs)));
            break;
        }
        self.in_loop.remove(&h);
        result
    }

    fn branch(&mut self, idx: usize, hi: usize, st: &mut St, arm: Arm) -> Result<usize, Why> {
        let i = self.ins[idx];
        let all = &self.prog.ins;
        let Some(t) = self.prog.index_of(i.branch_target()) else {
            return Err((idx, format!("{}: target is not an instruction", i.name)));
        };
        if t <= idx {
            return Err((idx, format!("{}: backward branch (loop) is not a projected region (not the single back edge of a per-lane loop)", i.name)));
        }
        if self.loop_stack.last().is_some_and(|l| l.exit == t) {
            return self.loop_break(idx, st, arm);
        }
        let (src, jump_nz) = self.cond(idx, st)?;
        let cond_varying = self.cond_varying(st, src);
        let divergent_wqm_branch = self.wqm.is_some_and(|w| {
            w.restore != w.expand && (w.save..=w.restore).contains(&idx) && (arm.per_lane || cond_varying)
        });
        if t > self.end {
            // kill exit into the tail past the first s_endpgm
            let CondSrc::Mask(p) = src else {
                return Err((idx, format!("{} target is past the first s_endpgm on a non-mask condition", i.name)));
            };
            if jump_nz {
                return Err((idx, format!("{} into the tail is taken on a nonzero mask: the continuation is not the live path", i.name)));
            }
            // r49-p1: a kill exit inside a predicated arm is admitted. In the projection each invocation runs its
            // own path (the arm model): its exit is taken when it reaches the branch (`reach`, the AND of the
            // enclosing arm predicates) with its own live bit clear. Erasing it is exact when every later
            // export/memory effect is off wherever that holds: `reach & !live => !exec` (checked after the walk).
            // The erased branch lowers to nothing wherever it sits. Water clip PS 1-6867, rope PS 1-2899/2900.
            let _ = arm;
            if !self.loop_stack.is_empty() {
                return Err((idx, format!("{}: kill exit inside a per-lane loop", i.name)));
            }
            if !self.tail_is_wave_kill(t) {
                return Err((idx, format!("{} target is not a forward edge inside the program (a branch into the shader tail past the first s_endpgm skips the final export: no color write, not a no-op)", i.name)));
            }
            if divergent_wqm_branch {
                // The exact mask has already been filtered, but is not in EXEC yet.
                // The linear continuation must publish that mask to coverage, not just
                // avoid stores: without a terminal VM export it could keep old coverage.
                let export = self.ins[self.end - 1];
                let vm_done = export.enc == Enc::EXP && export.w[0] & 0x1800 == 0x1800;
                if !self.wqm.is_some_and(|w| idx + 1 == w.restore && w.restore + 2 == self.end) || !vm_done {
                    return Err((idx, "WQM kill exit requires an immediate exact restore and terminal VM export".into()));
                }
            }
            let m = self.pair_val(st, p);
            self.kills.insert(idx, (m, self.reach));
            self.plan.kill_exits.insert(idx);
            self.plan.preds.remove(&idx);
            self.plan.erased.remove(&idx);
            return Ok(idx + 1);
        }
        // The kill exit above emits no branch. A surviving branch must keep
        // every quad invocation in lockstep through the exact/whole/exact span.
        if divergent_wqm_branch {
            return Err((idx, "per-invocation branch inside the fragment exact/whole/exact WQM region".into()));
        }
        if t > hi {
            return Err((idx, format!("{}: target leaves the enclosing region (not properly nested)", i.name)));
        }
        let diamond = t >= idx + 2 && all[t - 1].name == "s_branch" && self.prog.index_of(all[t - 1].branch_target()).is_some_and(|j| j >= t);
        let (then_end, join) = if diamond {
            let Some(j) = self.prog.index_of(all[t - 1].branch_target()) else {
                return Err((t - 1, "s_branch target is not an instruction".into()));
            };
            // r52-v6: jump threading. A THEN arm that jumps past the enclosing arm's end `hi`, where `hi` is itself an
            // `s_branch` to the same target, joins at `hi`: every path from `hi` jumps on to that target and the
            // instruction at `hi` has no other effect (switch-like chains of diamonds sharing one exit).
            let threads = j > hi && hi < all.len() && all[hi].name == "s_branch" && self.prog.index_of(all[hi].branch_target()) == Some(j);
            if j < t || (j > hi && !threads) {
                return Err((t - 1, "s_branch: not the join jump of a properly nested if/else diamond".into()));
            }
            (t - 1, if threads { hi } else { j })
        } else {
            (t, t)
        };
        // 1. erase: a skip on a zero lane mask whose region is a no-op for that mask
        let mut erase_why = None;
        if let (CondSrc::Mask(p), false, false) = (src, jump_nz, diamond) {
            let m = self.pair_val(st, p);
            let mut s2 = st.clone();
            match self.walk(idx + 1, t, &mut s2, arm).and_then(|_| self.erase_ok(idx, t, m, st, &mut s2)) {
                Ok(()) => {
                    *st = s2;
                    self.plan.erased.insert(idx);
                    self.plan.preds.remove(&idx);
                    return Ok(t);
                }
                Err(e) => {
                    if let Some(t) = self.trace.as_mut() {
                        t.push(format!("{:#x} {}: not erased: {:#x}: {}", i.pc, i.name, self.ins[e.0].pc, e.1.split(" [not erasable").next().unwrap_or("")));
                    }
                    erase_why = Some(e)
                }
            }
        }
        // A quad vote replaces EXEC loop exits only. An unerasable cross-lane skip would otherwise
        // choose different bodies for still-active title lanes and corrupt both their data and derivatives.
        if cond_varying && self.loop_stack.last().is_some_and(|l| l.quad.is_some()) {
            return Err((idx, "quad loop has a non-exit branch with a varying condition and observable arms".into()));
        }
        // 2. predicate
        let per_lane = arm.per_lane || cond_varying;
        let then_if_nonzero = !jump_nz;
        let p_then = match src {
            CondSrc::Mask(r) => {
                let m = self.pair_val(st, r);
                if then_if_nonzero { m } else { self.bdd.not(m) }
            }
            _ => {
                let f = self.bdd.fresh();
                // r47-n1: a numeric condition no per-lane arm wrote is the same in every invocation
                if !per_lane {
                    self.mark_uniform_atom(f);
                }
                f
            }
        };
        let then_arm = self.new_arm(arm.id);
        let else_arm = diamond.then(|| self.new_arm(arm.id));
        let st_b = st.clone();
        let mut st_t = st_b.clone();
        let reach0 = self.reach;
        self.reach = self.bdd.and(reach0, p_then);
        let r = self.walk(idx + 1, then_end, &mut st_t, Arm { id: Some(then_arm), per_lane });
        self.reach = reach0;
        if let Err((at, why)) = r {
            let extra = erase_why.map_or(String::new(), |(ea, ew)| {
                let ew = ew.split(" [not erasable").next().unwrap_or("");
                format!(" [not erasable either: {:#x}: {ew}]", self.ins[ea].pc)
            });
            let why = why.split(" [not erasable").next().unwrap_or("").to_string();
            return Err((at, format!("{why}{extra}")));
        }
        let mut st_e = st_b.clone();
        if let Some(e) = else_arm {
            self.plan.arm_of[then_end] = Some(then_arm);
            self.exec_at[then_end] = st_t.exec;
            let not_then = self.bdd.not(p_then);
            self.reach = self.bdd.and(reach0, not_then);
            let r = self.walk(t, join, &mut st_e, Arm { id: Some(e), per_lane });
            self.reach = reach0;
            r?;
            self.check_linear_classes(&st_b, &st_t, t, join)?;
        }
        *st = self.merge(&st_b, &st_t, &st_e, p_then, per_lane);
        if self.trace.is_some() {
            let why = erase_why.map_or("not a zero-mask skip".to_string(), |(ea, ew)| format!("{:#x}: {}", self.ins[ea].pc, ew.split(" [not erasable").next().unwrap_or("")));
            let pc = self.ins[idx].pc;
            let kind = if per_lane { "per-lane" } else { "uniform" };
            let shape = if diamond { "diamond" } else { "if" };
            let line = format!("{pc:#x} {} {src:?} -> {kind} {shape} [{why}]", self.ins[idx].name);
            self.trace.as_mut().unwrap().push(line);
        }
        self.plan.preds.insert(idx, Pred { src, then_if_nonzero, then_arm, else_arm, per_lane });
        self.plan.erased.remove(&idx);
        Ok(join)
    }

    /// The lowering visits THEN before ELSE on linear code, so its static word classification at the ELSE entry is
    /// the THEN exit's. Refuse when a register the ELSE arm reads changed class (mask word / number) in THEN.
    fn check_linear_classes(&self, b: &St, t: &St, lo: usize, hi: usize) -> Result<(), Why> {
        let class = |s: &St, r: u32| s.words.get(&r).map(|w| w.0);
        // only what the ELSE arm reads before writing it (in instruction order; nested skips execute linearly)
        let mut wr: u128 = 0;
        let mut wslots: HashSet<(u32, u32)> = HashSet::new();
        let mut scc_w = false;
        for j in lo..hi {
            let Some(a) = self.acc[j] else { continue };
            for r in 0..128u32 {
                // r52-v6: a number at the ELSE entry that THEN turned into a mask word is fine where ELSE reads it only
                // as a number: the walk proves that read (`numeric_ok`) and THEN's predicated mask store kept the
                // number in every ELSE invocation (`Ctx::store_projected_mask` selects on the arm)
                if a.reads_s(r) && wr >> r & 1 == 0 && class(b, r).is_none() && class(t, r).is_some() && numeric_only_read(&self.ins[j], r) {
                    continue;
                }
                // r52-v6: the converse, a mask at the ELSE entry that THEN turned into a number, read by ELSE lane-mask
                // algebra the walk claimed (`mask_ops`, from the ELSE entry state): the lowering reads the pair through
                // `Ctx::mask_bit`, which trusts that claim, and THEN's predicated numeric write kept the mask bit in
                // every ELSE invocation
                if a.reads_s(r) && wr >> r & 1 == 0 && class(b, r).is_some() && class(t, r).is_none() && self.plan.mask_ops.contains(&j) && (mask_operand(&self.ins[j], r) || (r % 2 == 1 && mask_operand(&self.ins[j], r - 1))) {
                    continue;
                }
                // r388 follow-up 8 (per-invocation model): the same converse for Wave32 word-mask algebra (`wqm32::decode`:
                // `s_and/or/andn2/orn2/nand/nor_b32`, the `*_saveexec_b32` family reading SSRC0, `s_mov/s_not/s_cselect`)
                // claimed by the ELSE walk (`word_masks` + `mask_ops`, from the ELSE entry state). The THEN arm's scalar
                // writes are predicated per invocation, so every ELSE invocation still holds its entry mask bit; on hardware
                // such scalar-condition arms are mutually exclusive per wave, and the ELSE wave reads the same entry mask.
                if self.per_inv && self.wave32 && a.reads_s(r) && wr >> r & 1 == 0 && class(b, r).is_some() && class(t, r).is_none()
                    && self.plan.word_masks.contains(&j) && self.plan.mask_ops.contains(&j) && mask_operand32(&self.ins[j], r)
                {
                    continue;
                }
                if a.reads_s(r) && wr >> r & 1 == 0 && class(b, r) != class(t, r) {
                    return Err((j, format!("{}: s{r} changes between lane mask and number in the THEN arm and is read in the ELSE arm", self.ins[j].name)));
                }
            }
            if let Some(slot) = crate::wave::spill_slot(&self.ins[j], self.wave32) {
                if self.ins[j].name == "v_readlane_b32" {
                    if !wslots.contains(&slot) && b.slots.get(&slot).map(|s| s.0) != t.slots.get(&slot).map(|s| s.0) {
                        // PS6301 3890 stores a mask only in THEN. The predicated
                        // store preserves the numeric payload for ELSE at 46fc.
                        if !self.wave32 || b.slots.contains_key(&slot) || !self.plan.numeric_spills.contains(&j) {
                            return Err((j, "spill slot changes between mask word and number in the THEN arm and is reloaded in the ELSE arm".into()));
                        }
                    }
                } else {
                    wslots.insert(slot);
                }
            }
            if a.scc_read && !scc_w && b.scc_kind == Scc::Numeric && t.scc_kind != Scc::Numeric {
                return Err((j, format!("{}: SCC becomes a wave-wide flag in the THEN arm and is read in the ELSE arm", self.ins[j].name)));
            }
            wr |= a.swrite;
            scc_w |= a.scc_write;
        }
        Ok(())
    }

    fn merge(&mut self, b: &St, t: &St, e: &St, p: u32, per_lane: bool) -> St {
        let mut out = b.clone();
        out.next_vn = t.next_vn.max(e.next_vn) + 1;
        out.exec = self.bdd.sel(p, t.exec, e.exec);
        // words / masks
        let regs: BTreeSet<u32> = t.words.keys().chain(e.words.keys()).chain(b.words.keys()).copied().collect();
        out.words.clear();
        out.projected.clear();
        let mut done = HashSet::new();
        for r in regs {
            let k = self.mask_key(r);
            if !done.insert(k) {
                continue;
            }
            let tp = t.projected.contains(&k);
            let ep = e.projected.contains(&k);
            if tp && ep {
                let tv = if k == EXEC { t.exec } else { t.pairs[&k] };
                let ev = if k == EXEC { e.exec } else { e.pairs[&k] };
                let v = if k == EXEC { out.exec } else { self.bdd.sel(p, tv, ev) };
                if k != EXEC {
                    out.pairs.insert(k, v);
                }
                out.projected.insert(k);
                out.words.insert(k, (true, v));
                if !self.wave32 { out.words.insert(k + 1, (false, v)); }
            } else {
                for w in self.mask_words(k) {
                    let (tw, ew) = (t.words.get(&w).copied(), e.words.get(&w).copied());
                    match (tw, ew) {
                        (None, None) => {}
                        (a, c) if a == c => {
                            out.words.insert(w, a.unwrap());
                        }
                        (a, c) => {
                            // a mask word on one side: neither a number nor a whole mask afterwards
                            let lo = a.or(c).map_or(true, |x| x.0);
                            let f = self.bdd.fresh();
                            out.words.insert(w, (lo, f));
                        }
                    }
                }
                if k != EXEC {
                    let f = self.bdd.fresh();
                    out.pairs.insert(k, f);
                }
            }
        }
        if !out.projected.contains(&EXEC) {
            // EXEC is always a whole mask in both arms (only mask ops and compares write it)
            out.projected.insert(EXEC);
            out.words.insert(EXEC, (true, out.exec));
            if !self.wave32 { out.words.insert(EXEC + 1, (false, out.exec)); }
        }
        // SCC
        if t.scc_kind == e.scc_kind && t.scc == e.scc {
            out.scc = t.scc;
            out.scc_kind = t.scc_kind;
        } else {
            out.scc = self.bdd.fresh();
            out.scc_kind = if t.scc_kind == Scc::Numeric && e.scc_kind == Scc::Numeric { Scc::Numeric } else { Scc::WaveWide };
        }
        // spill slots
        let keys: BTreeSet<(u32, u32)> = t.slots.keys().chain(e.slots.keys()).chain(t.slot_vn.keys()).chain(e.slot_vn.keys()).copied().collect();
        out.slots.clear();
        for k in keys {
            match (t.slots.get(&k).copied(), e.slots.get(&k).copied()) {
                (Some((a, x)), Some((c, y))) if a == c => {
                    let v = self.bdd.sel(p, x, y);
                    out.slots.insert(k, (a, v));
                }
                (None, None) => {}
                (a, c) => {
                    let lo = a.or(c).map_or(true, |x| x.0);
                    let f = self.bdd.fresh();
                    out.slots.insert(k, (lo, f));
                }
            }
            let (tv, ev) = (t.slot_vn.get(&k).copied(), e.slot_vn.get(&k).copied());
            if tv == ev {
                if let Some(v) = tv {
                    out.slot_vn.insert(k, v);
                }
            } else {
                let x = Self::fresh_vn(&mut out);
                out.slot_vn.insert(k, x);
                if per_lane {
                    out.vslots.insert(k);
                }
            }
            if t.vslots.contains(&k) || e.vslots.contains(&k) {
                out.vslots.insert(k);
            }
        }
        // numeric scalars
        out.wf = t.wf.intersection(&e.wf).copied().collect();
        // a per-lane arm dropped every VGPR it wrote; uniform arms are taken alike by every invocation
        out.uv = [t.uv[0] & e.uv[0], t.uv[1] & e.uv[1]];
        if t.ua_exec == e.ua_exec {
            out.ua = [t.ua[0] & e.ua[0], t.ua[1] & e.ua[1]];
            out.ua_exec = t.ua_exec;
        } else {
            out.ua = [0; 2];
        }
        out.varying = t.varying.union(&e.varying).copied().collect();
        for r in 0..128u32 {
            let (tv, ev) = (Self::vn(t, r), Self::vn(e, r));
            if tv == ev {
                out.sv.insert(r, tv);
            } else {
                let x = Self::fresh_vn(&mut out);
                out.sv.insert(r, x);
                if per_lane && !out.words.contains_key(&r) {
                    out.varying.insert(r);
                }
            }
        }
        if per_lane && (t.scc != e.scc || t.scc_kind != e.scc_kind) {
            out.varying.insert(SCC_BIT as u32);
        }
        for k in 0..out.cover.len() {
            if t.spill_gen[k] != b.spill_gen[k] || e.spill_gen[k] != b.spill_gen[k] {
                // a spill write in either arm reaches its physical lane whichever arm a lane takes
                out.cover[k] = FALSE;
                out.spill_gen[k] = t.spill_gen[k].max(e.spill_gen[k]) + 1;
            } else {
                out.cover[k] = self.bdd.sel(p, t.cover[k], e.cover[k]);
            }
        }
        out
    }

    /// The `exec::prove` rule for one skip: the region [b+1, t) is a no-op when mask `m` is zero.
    fn erase_ok(&mut self, b: usize, t: usize, m: u32, bs: &St, ts: &mut St) -> Result<(), Why> {
        let z = self.bdd.not(m);
        for j in b + 1..t {
            if self.effectful[j] {
                let c = self.bdd.and(z, self.exec_at[j]);
                if c != FALSE {
                    return Err((j, format!("{}: executes under an EXEC not implied zero when the skip at {:#x} is taken", self.ins[j].name, self.ins[b].pc)));
                }
            }
        }
        let mut regs: u128 = 0;
        let mut scc_w = false;
        for j in b + 1..t {
            regs |= self.written[j];
            scc_w |= self.scc_written[j];
        }
        for r in 0..128u32 {
            if regs >> r & 1 == 0 {
                continue;
            }
            let k = self.mask_key(r);
            let tracked = k == EXEC || k == VCC || (k < 105 && (bs.pairs.contains_key(&k) || ts.pairs.contains_key(&k)));
            if tracked {
                let (a, c) = if k == EXEC {
                    (bs.exec, ts.exec)
                } else {
                    (bs.pairs.get(&k).copied().unwrap_or(FALSE), ts.pairs.get(&k).copied().unwrap_or(FALSE))
                };
                let d = self.bdd.apply(2, a, c);
                if self.bdd.and(z, d) == FALSE && bs.projected.contains(&k) == ts.projected.contains(&k) {
                    continue;
                }
                if k == EXEC {
                    return Err((b, format!("EXEC after the skipped region at {:#x} differs from the skipped value", self.ins[t].pc)));
                }
            }
            if Self::vn(bs, r) == Self::vn(ts, r) {
                continue;
            }
            if bit_get(&self.live[t], r as usize) {
                return Err((b, format!("s{r} is written inside the skip at {:#x} and read afterwards", self.ins[b].pc)));
            }
        }
        if scc_w && bit_get(&self.live[t], SCC_BIT) {
            return Err((b, format!("SCC is written inside the skip at {:#x} and read afterwards", self.ins[b].pc)));
        }
        for id in 129..512usize {
            let written_here = (b + 1..t).any(|j| bit_get(&self.slot_written[j], id));
            if written_here && bit_get(&self.live[t], id) {
                return Err((b, format!("a scalar spill slot is written inside the skip at {:#x} and read afterwards", self.ins[b].pc)));
            }
        }
        Ok(())
    }

    /// Lane-set cover of the tracked spill banks (see `ExecPlan::covered_banks`). Failures drop the bank only.
    fn bank_step(&mut self, idx: usize, st: &mut St) {
        let i = self.ins[idx];
        for k in 0..self.banks.len() {
            let bank = self.banks[k];
            if self.bank_fail.contains(&bank) {
                continue;
            }
            match crate::wave::bank_access(&i, bank) {
                Ok(None) => {
                    if i.name == "v_writelane_b32" {
                        st.cover[k] = FALSE;
                        st.spill_gen[k] += 1;
                    }
                }
                Ok(Some((reads, full, may_write, cross))) => {
                    let e = st.exec;
                    // PS6173 uses v48 for a quad exchange before any
                    // spill. Keep tracking subsequent ordinary reads.
                    // spill::check independently rejects cross reads if
                    // a spill reaches them on ANY path, including a loop.
                    if cross && (!self.wave32 || st.spill_gen[k] != 0) {
                        self.bank_fail.insert(bank);
                        continue;
                    }
                    if reads {
                        let nc = self.bdd.not(st.cover[k]);
                        if self.bdd.and(e, nc) != FALSE {
                            self.bank_fail.insert(bank);
                            continue;
                        }
                    }
                    if may_write && full {
                        st.cover[k] = self.bdd.or(st.cover[k], e);
                    }
                }
                Err(_) => {
                    self.bank_fail.insert(bank);
                }
            }
        }
    }

    fn step(&mut self, idx: usize, st: &mut St, arm: Arm) -> Result<(), Why> {
        if !self.banks.is_empty() {
            self.bank_step(idx, st);
        }
        let i = self.ins[idx];
        let prog = self.prog;
        let Some(a) = self.acc[idx] else {
            return Err((idx, format!("{}: register access not modelled", i.name)));
        };
        if arm.id.is_some() && is_exp(&i) {
            return Err((idx, "export inside a predicated arm".into()));
        }
        self.plan.dead_waterfall_ops.remove(&idx);
        if !self.wave32 && i.name == "s_and_b64"
            && self.loop_stack.last().and_then(|l| l.once)
                .is_some_and(|(_, back)| crate::wave::dead_waterfall_and(prog, idx, back))
        {
            self.plan.dead_waterfall_ops.insert(idx);
            self.effectful[idx] = false;
            return Ok(());
        }
        let lane_read = i.name == "v_readfirstlane_b32" && !self.loop_stack.is_empty();
        let cmp32 = if self.wave32 && lane_read {
            self.loop_stack.last().and_then(|l| l.once)
                .and_then(|(_, back)| self.prog.waterfall_compare32(idx, back))
        } else {
            None
        };
        // Keep the existing cmpx gather projection in non-erased loops.
        let general = !self.wave32 || self.loop_stack.last().is_some_and(|l| l.once.is_none());
        let waterfall_head = cmp32.is_some() || (general && lane_read && crate::wave::waterfall_read(self.prog, idx));
        // r47-n1: a read of a VGPR every invocation holds alike (the walk's uniform set) is that value in every lane
        let walk_uniform = i.name == "v_readfirstlane_b32" && i.enc == Enc::VOP1 && i.nw == 1 && (i.w[0] & 0x1ff) >= 256 && (uv_has(&st.uv, (i.w[0] & 0x1ff) - 256) || (uv_has(&st.ua, (i.w[0] & 0x1ff) - 256) && st.exec == st.ua_exec));
        // r388: same-EXEC-epoch scalar-only slice (`wave::uniform::prove_same_epoch`); every invocation active at the
        // read (EXEC proven all-ones, outside arms and per-lane loops), so no invocation keeps a stale source VGPR
        // Per-invocation scalar model (r388 follow-up 3): inside a predicated arm, every invocation that reaches the
        // read (`reach`: the arm's own invocations) must be active at it; the SGPR copy of the others is untouched
        // (arm-gated write), and the slice may select on a same-epoch compare of scalars.
        let all_reaching_active = if self.per_inv {
            let off = self.bdd.not(st.exec);
            self.bdd.and(self.reach, off) == FALSE
        } else {
            st.exec == TRUE && arm.id.is_none()
        };
        // r388 follow-up 5: under the per-invocation model the read may sit in a per-lane loop body. The proof is per
        // iteration: the epoch floor of `prove_same_epoch_sel` stops at the loop header (a branch target) and at
        // every EXEC write / branch, so no slice definition is reached through the back edge or across an EXEC write.
        // Quad-convergent and single-trip waterfall loops keep the refusal.
        let loop_ok = self.loop_stack.is_empty()
            || (self.per_inv && self.loop_stack.iter().all(|l| l.quad.is_none() && l.once.is_none()));
        let epoch_proof = (i.name == "v_readfirstlane_b32" && !waterfall_head && all_reaching_active && loop_ok)
            .then(|| crate::wave::uniform_same_epoch_sel(self.prog, idx, self.per_inv, self.wave32));
        let epoch_uniform = matches!(epoch_proof, Some(Ok(())));
        let uniform_head = i.name == "v_readfirstlane_b32" && (epoch_uniform || if self.wave32 {
            self.uniform_read32(idx, st, arm)
        } else {
            walk_uniform || crate::wave::uniform_read_proven(self.prog, self.wqm.map(|w| w.expand), idx)
        });
        let in_once = self.loop_stack.iter().any(|l| l.once.is_some());
        let wqm_identity = i.name == "s_wqm_b64" && self.wqm_identity(&i, st);
        // r388 follow-up 4: explicit-gradient sample inside a per-lane arm (per-invocation model only)
        let mut arm_grad_why = None;
        if self.per_inv && arm.per_lane && implicit_derivative(&i) {
            match self.arm_grad_entry(idx, arm) {
                Ok(e) => {
                    self.plan.arm_grads.insert(idx, e);
                }
                Err(why) => arm_grad_why = Some(why),
            }
        }
        let arm_grad = self.plan.arm_grads.contains_key(&idx);
        if (arm.per_lane || in_once) && !waterfall_head && !uniform_head && !wqm_identity && !arm_grad {
            if let Some(what) = cross_lane(&i, self.wave32) {
                // r49-p1: implicit derivatives of linear predicated code are the title's (`linear_derivatives`).
                // Parent decision (r49 integration, ACCEPTED): in the linear SPIR-V every quad invocation executes the
                // arm, and predicated writes keep the old register value (`select(lane_active, new, old)`), so an
                // arm-disabled neighbour contributes its unwritten (old) coordinate to the derivative / quad DPP read,
                // exactly as the hardware's texture unit / DPP reads the inactive lane's unmodified VGPR.
                if !((implicit_derivative(&i) && self.linear_derivatives(idx)) || self.linear_quad_dpp(&i) || self.predicated_quad32(idx, &i, arm)) {
                    let place = if arm.per_lane {
                        "inside a per-lane predicated arm (arm effects must be lane-local)"
                    } else {
                        "inside a single-trip waterfall loop (body effects must be lane-local)"
                    };
                    let mut grad = arm_grad_why.as_ref().map_or(String::new(), |w| format!(" (arm-entry gradients refused: {w})"));
                    if self.per_inv && i.name == "v_readfirstlane_b32" {
                        let why = match &epoch_proof {
                            Some(Err(e)) => e.clone(),
                            Some(Ok(())) => String::new(),
                            None if !all_reaching_active => "an invocation reaching the read is inactive at it".into(),
                            None => "quad-convergent or single-trip waterfall loop".into(),
                        };
                        grad = format!(" (same-epoch read refused: {why})");
                    }
                    return Err((idx, format!("{}: {what} {place}{grad}", i.name)));
                }
            }
        }
        if uniform_consumer(&i) {
            for r in 0..128u32 {
                // a waterfall value is the invocation's own `m0` index of a `v_movrel`, evaluated per invocation
                // r49-p1: inside a single-trip waterfall every wave-uniform consumer of a waterfall value (descriptor
                // fetch offset, resource words) runs, for each active lane, with that lane's own value
                let waterfall_index = (i.name.starts_with("v_movrel") || in_once) && st.wf.contains(&r);
                // r388 per-invocation scalar model: a per-invocation operand makes a per-invocation access (runtime
                // descriptor arrays are already NonUniform-decorated, `mem::bindless`); mask words stay refused
                // (`st.words`, below)
                if r != EXEC && r != EXEC + 1 && a.reads_s(r) && st.varying.contains(&r) && !waterfall_index && !self.per_inv {
                    return Err((idx, format!("{}: wave-uniform operand s{r} differs between invocations (a per-lane predicated arm wrote it)", i.name)));
                }
            }
        }
        // r47-n1: uniform VGPR set (before any early return: spill lanes, scalarizations and copies write no
        // ordinary VGPR, but `v_writelane_b32` does)
        let ops_uniform = !self.wave32 && self.vgpr_step(idx, &i, a, st, arm);
        if self.wave32 {
            self.check_quad32(idx, &i, st, arm)?;
            if i.name == "s_wqm_b32" { return self.wqm32_step(idx, &i, st, arm); }
            if i.name == "s_wqm_b64" { return Err((idx, "Wave64 WQM in a Wave32 fragment".into())); }
            if self.word_mask_op(idx, &i, st)? { return Ok(()); }
        }
        if i.name == "s_wqm_b64" {
            return self.wqm_step(idx, &i, st, arm);
        }
        if let Some((k, dst, x, y)) = (!self.wave32).then(|| decode_op(&i)).flatten() {
            let proj = st.projected.clone();
            if claims(prog, idx, &i, |r| proj.contains(&pair_key(r))) {
                return self.mask_op(idx, &i, st, k, dst, x, y);
            }
        }
        // a 64-bit mask copied one word at a time
        if !self.wave32 && i.name == "s_mov_b32" && i.enc == Enc::SOP1 {
            let src = i.w[0] & 0xff;
            if src < 128 {
                if let Some((lo, v)) = st.words.get(&src).copied() {
                    let dst = i.sdst7();
                    if dst >= 105 || (dst % 2 == 0) != lo {
                        return Err((idx, format!("s_mov_b32: mask word s{src} copied into the other half of s{dst}'s pair")));
                    }
                    let vn = Self::vn(st, src);
                    st.words.insert(dst, (lo, v));
                    st.sv.insert(dst, vn);
                    st.varying.remove(&dst);
                    self.refresh_pair(st, pair_key(dst));
                    self.written[idx] |= 1u128 << dst;
                    self.plan.word_copies.insert(idx);
                    return Ok(());
                }
            }
        }
        // r44-k3: `s_cmp_lg_u64 <projected mask>, 0` is the wave-any test of a mask: SCC = "mask nonzero"
        if i.name == (if self.wave32 { "s_cmp_lg_u32" } else { "s_cmp_lg_u64" }) && i.enc == Enc::SOPC {
            if let (Ok(Src::S(r)), Ok(Src::K(0, _))) = (src9(i.w[0] & 0xff, i.lit()), src9((i.w[0] >> 8) & 0xff, i.lit())) {
                if r < 128 && r == self.mask_key(r) && st.projected.contains(&r) {
                    let v = self.pair_val(st, r);
                    st.scc = self.bdd.fresh();
                    st.scc_kind = Scc::Mask { pair: r, val: v };
                    st.varying.remove(&(SCC_BIT as u32));
                    self.scc_written[idx] = true;
                    self.plan.mask_tests.insert(idx);
                    return Ok(());
                }
            }
        }
        // Numeric scalar instructions cannot read projected masks. In particular, SCC from
        // comparing two full masks is not the per-invocation comparison of their mask bits.
        // An SCC-based select needs an exact wave comparison or a downstream equivalence proof.
        if !is_vector(i.enc) && i.enc != Enc::SOPP {
            for r in 0..128u32 {
                if a.reads_s(r) && st.words.contains_key(&r) {
                    return Err((idx, format!("{}: numeric read of projected wave-mask word s{r}", i.name)));
                }
            }
            if a.scc_read && st.scc_kind != Scc::Numeric {
                return Err((idx, format!("{}: reads SCC that is a wave-wide mask flag", i.name)));
            }
            self.plan.numeric_ok.insert(idx);
        }
        if matches!(i.name, "v_readlane_b32" | "v_writelane_b32") && crate::wave::spill_slot(&i, self.wave32).is_some() {
            return self.spill_step(idx, &i, st);
        }
        if is_vector(i.enc) {
            for r in numeric_sgpr_operands(&i) {
                if st.words.contains_key(&r) {
                    return Err((idx, format!("{}: reads projected wave-mask word s{r} as a number", i.name)));
                }
            }
            if !matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOPC | Enc::VOP3 | Enc::VOP3P) {
                for r in 0..126u32 {
                    if a.reads_s(r) && st.words.contains_key(&r) {
                        return Err((idx, format!("{}: memory/export operand s{r} is a projected wave-mask word", i.name)));
                    }
                }
            }
            self.plan.numeric_ok.insert(idx);
        }
        if i.name == "v_readfirstlane_b32" && !waterfall_head && uniform_head {
            // proven wave-uniform scalarization (`wave::uniform` or the walk's uniform VGPR set): a non-varying
            // scalar every invocation holds
            if self.wave32 {
                self.plan.word_uniform_reads.insert(idx);
            } else if walk_uniform || epoch_uniform {
                self.plan.uniform_reads.insert(idx);
            }
            let d = a.swrite.trailing_zeros();
            self.written[idx] |= a.swrite;
            self.clobber(st, d);
            st.varying.remove(&d);
            self.effectful[idx] = false;
            return Ok(());
        }
        if waterfall_head {
            // head of a waterfall loop: this invocation's own value, per-invocation afterwards
            let cmp = if general { crate::wave::waterfall_compare(self.prog, idx) } else { cmp32 };
            if let Some(j) = cmp {
                self.wf_cmp.insert(j);
            }
            let d = a.swrite.trailing_zeros();
            self.written[idx] |= a.swrite;
            self.clobber(st, d);
            st.varying.insert(d);
            st.wf.insert(d);
            self.plan.waterfall_reads.insert(idx);
            self.effectful[idx] = false;
            return Ok(());
        }
        if i.name == crate::wave::reduce::NAME {
            // r388: the synthetic wave reduction (`wave::reduce`) writes a numeric SGPR, the same value in every
            // invocation of the native subgroup; inside a per-lane arm only the arm's invocations write it.
            let d = a.swrite.trailing_zeros();
            self.written[idx] |= a.swrite;
            self.clobber(st, d);
            if arm.per_lane {
                st.varying.insert(d);
            } else {
                st.varying.remove(&d);
            }
            self.effectful[idx] = false;
            return Ok(());
        }
        if is_vector(i.enc) {
            if a.swrite != 0 {
                if matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32") {
                    return Err((idx, format!("{}: lane read into an SGPR (cross-lane exchange)", i.name)));
                }
                let r = a.swrite.trailing_zeros();
                // r49-p1: the plain equality compare of a waterfall head with its own source is true per invocation
                let f = if self.wf_cmp.contains(&idx) { TRUE } else { self.bdd.fresh() };
                // r47-n1: a compare/carry of uniform operands is the same bit in every invocation it runs in
                if ops_uniform {
                    self.mark_uniform_atom(f);
                }
                // inside the exact/whole/exact region the lowering writes the compare result in every invocation
                // (`Ctx::set_lane_mask`: `lane_active` is 1 there), i.e. the title's whole-quad EXEC is all-ones
                let m = if ops_uniform && self.in_whole_region(idx) && pair_key(r) != EXEC { f } else { self.bdd.and(st.exec, f) };
                self.set_mask(st, r, m);
                self.written[idx] |= a.swrite;
            }
            if i.name.starts_with("v_cmpx") {
                let f = if self.wf_cmp.contains(&idx) { TRUE } else { self.bdd.fresh() };
                if ops_uniform {
                    self.mark_uniform_atom(f);
                }
                let e = self.bdd.and(st.exec, f);
                self.set_mask(st, EXEC, e);
                self.written[idx] |= (if self.wave32 { 1u128 } else { 3u128 }) << EXEC;
            }
            self.effectful[idx] = !is_cmp(i.name);
            self.side[idx] = side_effect(&i);
            return Ok(());
        }
        // SALU / SMEM numeric
        if a.writes_s(EXEC) || a.writes_s(EXEC + 1) {
            return Err((idx, format!("{}: numeric write to EXEC (not a lane-mask operation)", i.name)));
        }
        self.side[idx] = side_effect(&i);
        let src_varying = (0..128u32).any(|r| a.reads_s(r) && st.varying.contains(&r)) || (a.scc_read && st.varying.contains(&(SCC_BIT as u32)));
        let vn = match (i.name, i.enc) {
            ("s_mov_b32", Enc::SOP1) => match src9(i.w[0] & 0xff, i.lit()).ok() {
                Some(Src::S(rs)) => Some(Self::vn(st, rs)),
                Some(Src::K(k, _)) => Some(CONST_VN | u64::from(k)),
                _ => None,
            },
            ("s_movk_i32", Enc::SOPK) => Some(CONST_VN | u64::from(i.simm16() as u16 as i16 as i32 as u32)),
            _ => None,
        };
        let src_wf = (0..128u32).any(|r| a.reads_s(r) && st.wf.contains(&r));
        // r49-p1: decided before the writes (an in-place `s_lshl_b32 sD, sD, 5` clobbers its own source first)
        let all_wf = src_wf && (0..128u32).filter(|&q| a.reads_s(q) && st.varying.contains(&q)).all(|q| st.wf.contains(&q));
        for r in 0..128u32 {
            if a.writes_s(r) {
                self.written[idx] |= 1u128 << r;
                self.clobber(st, r);
                if let Some(v) = vn {
                    st.sv.insert(r, v);
                }
                if src_varying {
                    st.varying.insert(r);
                    if all_wf {
                        st.wf.insert(r);
                    }
                } else {
                    st.varying.remove(&r);
                }
            }
        }
        if a.scc_write {
            st.scc = self.bdd.fresh();
            st.scc_kind = Scc::Numeric;
            self.scc_written[idx] = true;
            if src_varying {
                st.varying.insert(SCC_BIT as u32);
            } else {
                st.varying.remove(&(SCC_BIT as u32));
                // r52-v6: a numeric SCC of scalars no per-lane arm wrote is the same bit in every invocation (as a
                // numeric branch condition is, `branch`); `s_cselect_b64 m, exec, 0` of it is then a uniform mask
                self.mark_uniform_atom(st.scc);
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn mask_op(&mut self, idx: usize, i: &Inst, st: &mut St, k: Kind, dst: u32, x: Option<Opnd>, y: Option<Opnd>) -> Result<(), Why> {
        let get = |o: Option<Opnd>, w: &mut Self, st: &mut St| -> Result<u32, Why> {
            match o {
                Some(Opnd::Pair(r)) if st.projected.contains(&pair_key(r)) => Ok(w.pair_val(st, r)),
                Some(Opnd::Pair(r)) => Err((idx, format!("{}: operand s{r} is not a proven projected mask", i.name))),
                Some(Opnd::Const(c)) => Ok(if c { TRUE } else { FALSE }),
                None => Ok(FALSE),
            }
        };
        // r52-v6: strictly inside the exact/whole/exact region EXEC is the whole-quad mask, 1 in every invocation
        // (`Ctx::in_whole_region`); a read of it there is that constant (a write is still refused below)
        let whole = !self.wave32 && self.wqm.is_some_and(|w| idx > w.expand && idx < w.restore);
        self.plan.mask_ops.insert(idx);
        let xa = if whole && x == Some(Opnd::Pair(EXEC)) { TRUE } else { get(x, self, st)? };
        let yb = if whole && y == Some(Opnd::Pair(EXEC)) { TRUE } else { get(y, self, st)? };
        if k == Kind::CSelect && st.scc_kind != Scc::Numeric {
            return Err((idx, format!("{}: selects on SCC that is a wave-wide mask flag", i.name)));
        }
        let (ex, sc) = (if whole { TRUE } else { st.exec }, st.scc);
        let out = eval(&mut self.bdd, k, xa, yb, ex, sc);
        self.set_mask(st, dst, out.dst);
        self.written[idx] |= 3u128 << pair_key(dst);
        if let Some(e) = out.exec {
            self.set_mask(st, EXEC, e);
            self.written[idx] |= 3u128 << EXEC;
        }
        if writes_scc(k) {
            st.scc = self.bdd.fresh();
            st.scc_kind = match out.exec {
                Some(e) => Scc::Mask { pair: EXEC, val: e },
                None if pair_key(dst) == EXEC => Scc::Mask { pair: EXEC, val: out.dst },
                None => Scc::Mask { pair: pair_key(dst), val: out.dst },
            };
            st.varying.remove(&(SCC_BIT as u32));
            self.scc_written[idx] = true;
        }
        if let Some(w) = self.wqm {
            let reads_exec = [x, y].contains(&Some(Opnd::Pair(EXEC))) && !whole;
            if (idx > w.save && idx < w.restore && (dst == EXEC || matches!(k, Kind::Save(_)) || reads_exec))
                || (idx < w.restore && idx != w.save && (dst == EXEC || matches!(k, Kind::Save(_))))
            {
                return Err((idx, "mask op touches EXEC inside the fragment WQM region".into()));
            }
        }
        Ok(())
    }

    /// r49-p1: `s_wqm_b64 D, S` after the whole-quad expansion of a whole-to-end program, where `S` is all-ones in
    /// every invocation (EXEC is still the whole-quad mask: a nested strict-WQM entry that expands nothing). The
    /// result is all-ones, as `Ctx::lower_wave_step` stores for a later expansion; no lane is read.
    fn wqm_identity(&mut self, i: &Inst, st: &mut St) -> bool {
        let Some(w) = self.wqm else { return false };
        if w.restore != w.expand || self.wave32 {
            return false;
        }
        let src = i.w[0] & 255;
        let v = if src == EXEC {
            st.exec
        } else if src < 105 && src == pair_key(src) && st.projected.contains(&src) {
            self.pair_val(st, src)
        } else {
            return false;
        };
        v == TRUE
    }

    fn wqm_step(&mut self, idx: usize, i: &Inst, st: &mut St, arm: Arm) -> Result<(), Why> {
        let Some(w) = self.wqm else {
            return Err((idx, "s_wqm_b64 outside the single proven exact/whole/exact region".into()));
        };
        if idx != w.expand && self.wqm_identity(i, st) {
            let d = i.sdst7();
            self.set_mask(st, d, TRUE);
            self.written[idx] |= 3u128 << pair_key(d);
            self.plan.quad_any.remove(&idx);
            self.scc_written[idx] = true;
            st.scc = self.bdd.fresh();
            st.scc_kind = Scc::WaveWide;
            return Ok(());
        }
        if arm.id.is_some() {
            return Err((idx, "s_wqm_b64 inside a predicated arm".into()));
        }
        let src = i.w[0] & 255;
        let d = i.sdst7();
        let from_entry = if src == EXEC { st.exec == self.e0 } else { st.projected.contains(&pair_key(src)) && self.pair_val(st, src) == self.e0 };
        if w.restore == w.expand {
            if from_entry || idx == w.expand {
                if idx == w.expand && !from_entry {
                    return Err((idx, "s_wqm_b64 of a mask that is not the entry EXEC".into()));
                }
                self.set_mask(st, d, TRUE);
            } else {
                // whole-quad expansion of a narrowed live mask: the quad OR of the lane bits
                let sv = if src == EXEC {
                    st.exec
                } else if st.projected.contains(&pair_key(src)) && src == pair_key(src) {
                    self.pair_val(st, src)
                } else {
                    return Err((idx, format!("s_wqm_b64 of s{src}, which is not a proven projected mask")));
                };
                let f = self.bdd.fresh();
                let v = self.bdd.or(sv, f);
                self.set_mask(st, d, v);
                self.plan.quad_any.insert(idx);
            }
            self.written[idx] |= 3u128 << pair_key(d);
        } else if idx == w.expand {
            if !from_entry {
                return Err((idx, "s_wqm_b64 of a mask that is not the entry EXEC".into()));
            }
            let f = self.bdd.fresh();
            let e = self.bdd.or(st.exec, f);
            self.set_mask(st, EXEC, e);
            self.written[idx] |= 3u128 << EXEC;
        } else {
            return Err((idx, "second s_wqm_b64 in an exact/whole/exact region".into()));
        }
        self.scc_written[idx] = true;
        st.scc = self.bdd.fresh();
        st.scc_kind = Scc::WaveWide;
        Ok(())
    }

    fn spill_step(&mut self, idx: usize, i: &Inst, st: &mut St) -> Result<(), Why> {
        let (bank, lane) = crate::wave::spill_slot(i, self.wave32).unwrap_or((0, 0));
        if i.name == "v_writelane_b32" {
            match src9(i.vop3_src_raw(0), i.lit()).ok() {
                Some(Src::S(r)) if r < 128 => {
                    match st.words.get(&r).copied() {
                        Some(w) => {
                            st.slots.insert((bank, lane), w);
                            if w.0 && r == self.mask_key(r) {
                                self.plan.mask_spills.insert(idx);
                            }
                        }
                        None => {
                            st.slots.remove(&(bank, lane));
                            self.plan.numeric_spills.insert(idx);
                        }
                    }
                    let v = Self::vn(st, r);
                    st.slot_vn.insert((bank, lane), v);
                    if st.varying.contains(&r) {
                        st.vslots.insert((bank, lane));
                    } else {
                        st.vslots.remove(&(bank, lane));
                    }
                }
                Some(Src::K(k, _)) => {
                    st.slots.remove(&(bank, lane));
                    st.slot_vn.insert((bank, lane), CONST_VN | u64::from(k));
                    st.vslots.remove(&(bank, lane));
                }
                _ => {
                    st.slots.remove(&(bank, lane));
                    let x = Self::fresh_vn(st);
                    st.slot_vn.insert((bank, lane), x);
                    st.vslots.remove(&(bank, lane));
                }
            }
        } else {
            let dst = i.w[0] & 0xff;
            match st.slots.get(&(bank, lane)).copied() {
                Some((lo, v)) => {
                    if self.wave32 {
                        self.plan.mask_spills.insert(idx);
                    }
                    if dst > 105 || (!self.wave32 && (dst >= 105 || (dst % 2 == 0) != lo)) {
                        return Err((idx, "mask spill word reloaded into an unpaired register".into()));
                    }
                    st.words.insert(dst, (lo, v));
                    let x = st.slot_vn.get(&(bank, lane)).copied().unwrap_or_else(|| Self::fresh_vn(st));
                    st.sv.insert(dst, x);
                    st.varying.remove(&dst);
                    self.refresh_pair(st, self.mask_key(dst));
                }
                None => {
                    if self.wave32 {
                        self.plan.numeric_spills.insert(idx);
                    }
                    self.clobber(st, dst);
                    if let Some(x) = st.slot_vn.get(&(bank, lane)).copied() {
                        st.sv.insert(dst, x);
                    }
                    if st.vslots.contains(&(bank, lane)) {
                        st.varying.insert(dst);
                    } else {
                        st.varying.remove(&dst);
                    }
                }
            }
            self.written[idx] |= (if self.wave32 { 1u128 } else { 3u128 }) << self.mask_key(dst);
        }
        self.slot_written[idx] = self.eff[idx].writes;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    fn plan(words: &[u32]) -> Result<ExecPlan, Why> {
        let p = prog(words);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        build(&p, end, None, false, false)
    }

    /// TL_PS_PBR_MATERIAL_STANDARD_01f53428 (dis/tl.bin) 0x3f4..0x458 verbatim, the execz skip at 0x3fc retargeted
    /// to the appended `s_endpgm`: arm opened by `v_cmpx_ne_u32 exec, 0, v4`; 0x438 SDWA `v_cmp_neq_f32 vcc, -1, s7`;
    /// 0x440 `v_mov_b32 v6, s7`; 0x454 `v_cndmask_b32 v6, s107, v6`; 0x458 `v_readfirstlane_b32 s7, v6`.
    const TL_ARM: [u32; 27] = [
        0x7daa0880, 0xbefc0306, 0xbf880017, 0x7e0002ff, 0xc47a0000, 0xf40c0201, 0xfa000780, 0xf40c0401, 0xfa0011a0,
        0xbf8cc07f, 0xf0000108, 0x00020414, 0xf0000108, 0x00040514, 0xf40001de, 0xfa000930, 0xbf8cc07f, 0x7c1a0ef9,
        0x868600f3, 0x7e0c0207, 0xf4001ade, 0xfa00074c, 0xbe86037e, 0xbf8cc07f, 0x020c0c6b, 0x7e0e0506, 0xbf810000,
    ];

    /// PS_TexturedLit_5c439494 (dis/PS_TexturedLit_5c439494.bin) 0x7a8..0x8f8 verbatim, the branches leaving the
    /// window (0x7b0, 0x80c, 0x8c4, 0x8dc) retargeted to the appended `s_endpgm`; contains the 0x854 Or reduction
    /// idiom and the 0x8f8 `s_buffer_load_dwordx4 s48, s[40], off 0x40 soff vcc_lo` whose offset the arm wrote.
    const TLIT_ARM: [u32; 87] = [
        0x7daa0080, 0xbefc0304, 0xbf880053, 0x7c0238f9, 0x0686c280, 0x81ea4d32, 0xf4080501, 0xfa0000f0, 0x814e816a,
        0xf4080a01, 0xfa0003c0, 0xf4080b01, 0xfa0003f0, 0x904f8532, 0x9050854d, 0x8f6a5081, 0xbe84037c, 0xb07c0000,
        0xbf0b4f50, 0xdac40200, 0x00000000, 0xbefc0304, 0xbf8cc07f, 0x3600006a, 0x7d8a0080, 0xbf84003c, 0x7e020280,
        0xbeea246a, 0xbf880009, 0xb07c0000, 0xdac40100, 0x00000000, 0xbefc0304, 0xbf8cc07f, 0xd76d0000, 0x01420081,
        0xe0002000, 0x80040100, 0x8f518550, 0xbefe046a, 0x81ea514d, 0xbe8603c1, 0x83079f6a, 0xbeea287e, 0xbf8c3f70,
        0x02380280, 0x383838fa, 0xff01111c, 0x383838fa, 0xff01121c, 0x383838fa, 0xff01141c, 0x383838fa, 0xff01181c,
        0xd7781000, 0x0305831c, 0x3838011c, 0xbefe046a, 0x846b8007, 0x81ea6ba0, 0xd7600004, 0x00013f1c, 0xd7600005,
        0x00017f1c, 0x836a6a4e, 0x88080504, 0xbf076aa0, 0xbf840001, 0x92066b6a, 0x87520608, 0xbf075280, 0xbf84000e,
        0xbeea1352, 0xbec4047e, 0x8f536a81, 0x36000253, 0x7daa0080, 0xbf880008, 0x8154516a, 0xbe84037c, 0xb07c0000,
        0x8f6a8954, 0xdac40000, 0x00000000, 0xf4280c14, 0xd4000040, 0xbf810000,
    ];

    /// TL_PS_PBR_MATERIAL_STANDARD_01f53428 (dis/tl.bin) 0x1d74..0x1db8 verbatim behind a whole-quad entry
    /// (`s_mov_b32 s6, exec_lo; s_wqm_b32 exec_lo, exec_lo`, standing in for 0x1d70 `s_mov_b32 exec_lo, vcc_hi`):
    /// 0x1da0 `v_cmpx_lt_f32 exec, vcc_lo, v0`; 0x1da4 `s_cbranch_execz`; 0x1db4 `image_sample_a` 2D, vaddr v24/v25.
    const TL_GRAD: [u32; 21] = [
        0xbe86037e, 0xbefe097e, 0xf4201aa0, 0xfa00068c, 0x10005329, 0x7e2c02f2, 0xbf8cc07f, 0xbea30380, 0xb0200092,
        0x92218c8c, 0x3e005128, 0x8f229885, 0x3e004d26, 0x7c22006a, 0xbf880005, 0xf40c0202, 0xfa0000a0, 0xbf8cc07f,
        0xf0800109, 0x01021618, 0xbf810000,
    ];

    fn plan32(words: &[u32]) -> Result<ExecPlan, Why> {
        let p = prog(words);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        let span = wqm32::span(&p.ins[..=end]).expect("whole-quad entry");
        plan_wave32(&p, end, span, &BTreeSet::new())
    }

    #[test]
    fn wave32_quad_inside_uniform_loop_requires_uniform_trip_count() {
        // Save the whole-quad EXEC in s4. Within each scalar counter
        // iteration predicate a quad exchange and restore the whole quad.
        let mut words = [
            0xbe86_037e, 0xbefe_097e, 0xbe84_037e, 0xbe80_0380,
            0x8100_8100, 0x7da8_0285, 0xbf88_0002, 0x7e22_02fa, 0xff08_b117,
            0xbefe_0304, 0xbf04_8800, 0xbf85_fff8, END,
        ];
        let plan = plan32(&words).unwrap();
        assert!(plan.whole_quad_at.contains(&7));
        assert!(!plan.loops[&4].lane_local);
        // A lane-dependent exit discovered after the exchange must invalidate it.
        words[10] = 0x7da8_0285;
        words[11] = 0xbf89_fff8;
        assert!(plan32(&words).is_err());
    }

    #[test]
    fn wave32_predicated_quad_keeps_exchange_in_linear_control_flow() {
        // PS3302 33C. Preserve the active mask even under a skipped EXEC arm.
        let mut words = TL_GRAD[..14].to_vec();
        words.extend([0xbf88_0002, 0x7e22_02fa, 0xff08_0017, END]);
        let idx = prog(&words).index_of(60).unwrap();
        let plan = plan32(&words).unwrap();
        assert!(plan.arm_of[idx].is_some() && plan.whole_quad_at.contains(&idx));
        for ext in [0x7f08_0017, 0xff09_1117] {
            words[16] = ext;
            assert!(plan32(&words).is_err());
        }
    }

    #[test]
    fn arm_sample_takes_gradients_at_the_converged_arm_entry() {
        let p = prog(&TL_GRAD);
        let (sample, cmpx) = (p.index_of(0x48).unwrap(), p.index_of(0x34).unwrap());
        assert_eq!((p.ins[sample].name, p.ins[cmpx].name), ("image_sample_a", "v_cmpx_lt_f32"));
        let e = plan32(&TL_GRAD).unwrap_err();
        assert!(e.1.contains("implicit-derivative sample inside a per-lane predicated arm"), "{e:?}");
        let _model = PerInvocationScalars::enable(true);
        let pl = plan32(&TL_GRAD).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(pl.arm_grads.get(&sample), Some(&cmpx));
    }

    #[test]
    fn wave32_vcc_sample_captures_after_exec_restore() {
        let _model = PerInvocationScalars::enable(true);
        let mut words = TL_GRAD;
        words[13] = 0x7d8a_1e80;
        words[14] = 0xbf87_0005;
        let p = prog(&words);
        let plan = plan32(&words).unwrap();
        assert_eq!(plan.arm_grads[&p.index_of(0x48).unwrap()], p.index_of(0x38).unwrap());
        words[17] = 0x7e30_0280;
        assert!(plan32(&words).is_err());
    }

    #[test]
    fn wave32_vcc_sibling_samples_capture_before_either_overwrites_uvs() {
        let _model = PerInvocationScalars::enable(true);
        let words = [
            0xbe86_037e, 0xbefe_097e, 0x7d8a_1e80, // save EXEC, WQM, varying VCC
            0xbf86_0003, // 5744 s_cbranch_vccz 5754
            0xf080_0309, 0x0209_0505, // 5748 image_sample_a v[5:6], v[5:6]
            0xbf82_0002, // 5750 s_branch 575C
            0xf080_0309, 0x02a9_0505, // 5754 image_sample_a v[5:6], v[5:6]
            0xbf80_0000, END,
        ];
        let p = plan32(&words).unwrap();
        assert_eq!(p.arm_grads.get(&4), Some(&3));
        assert_eq!(p.arm_grads.get(&6), Some(&3));
        assert_ne!(p.arm_of[4], p.arm_of[6]);

        let mut waits = words.to_vec();
        waits[3] = 0xbf86_0004;
        waits[6] = 0xbf82_0003;
        waits.insert(7, 0xbf8c_c07f);
        waits.insert(4, 0xbf8c_c07f);
        let p = plan32(&waits).unwrap();
        assert_eq!(p.arm_grads.get(&5), Some(&3));
        assert_eq!(p.arm_grads.get(&8), Some(&3));
        waits[8] = 0x7e0a_0280;
        assert!(plan32(&waits).is_err());

        let mut later_join = words;
        later_join[6] = 0xbf82_0003; // skip over an additional instruction
        assert!(plan32(&later_join).unwrap_err().1.contains("address VGPR"));

        let mut reachable_write = words.to_vec();
        reachable_write[5] = 0x0209_0a05; // first sample writes unrelated v10:v11
        reachable_write[6] = 0xbf82_0003;
        reachable_write.insert(7, 0x7e0a_0280); // target now writes v5 before sampling
        assert!(plan32(&reachable_write).unwrap_err().1.contains("address VGPR v5"));
    }

    #[test]
    fn arm_sample_gradients_refuse_written_address_bias_and_cube() {
        let _model = PerInvocationScalars::enable(true);
        // v_mov_b32 v24, 0 inside the arm (branch offset +1)
        let mut w = TL_GRAD.to_vec();
        w[14] = 0xbf88_0006;
        w.insert(15, 0x7e30_0280);
        assert!(plan32(&w).unwrap_err().1.contains("address VGPR v24 written inside the arm"));
        // image_sample_b_a (opcode 0xa5)
        let mut w = TL_GRAD.to_vec();
        w[18] = 0xf094_0109;
        assert!(plan32(&w).unwrap_err().1.contains("bias variant"));
        // cube dimension
        let mut w = TL_GRAD.to_vec();
        w[18] = 0xf080_0119;
        assert!(plan32(&w).unwrap_err().1.contains("face-projected derivative"));
    }

    /// TL_PS_PBR_MATERIAL_STANDARD_01f53428 (dis/tl.bin) light loop: header..read 0x215c..0x21e4 and latch
    /// 0x42e4..0x42fc verbatim, behind `s_mov_b32 s100, exec_lo; s_wqm_b32 exec_lo, exec_lo; v_writelane_b32 v26, s0, 17`
    /// (the spill slot the body reloads); the loop exit (0x2160 scc0) retargeted to the appended `s_endpgm`, the arm
    /// skip (0x2184 execz) to the latch, the back edge (0x42fc) to the header. Read: 0x21bc `v_cvt_f32_ubyte3 v0, s11`,
    /// 0x21dc `v_mul_f32 v0, 0x3b808081, v0`, 0x21e4 `v_readfirstlane_b32 s1, v0` (here at 0x98).
    const TL_LOOP: [u32; 47] = [
        0xbee4037e, 0xbefe097e, 0xd761001a, 0x00012200, 0xbf070680, 0xbf840028, 0xd761001a, 0x00010c2d, 0xbeea1306,
        0x8f076a81, 0x36007807, 0xd761001a, 0x0001387e, 0x7daa0080, 0xbf880018, 0xd7600000, 0x0001231a, 0x7e960323,
        0x7e7c0331, 0x7e7a032f, 0xbe99037c, 0x812c006a, 0xb07c0000, 0x8f18892c, 0x8f6a832c, 0xf4300228, 0x30000040,
        0xbf8cc07f, 0x7e00280b, 0xf4200026, 0xd4000000, 0x906b980b, 0xbf8cc07f, 0xd761001a, 0x00012400, 0xbf0b806b,
        0x100000ff, 0x3b808081, 0x7e020500, 0xd7600000, 0x0001391a, 0xd760002d, 0x00010d1a, 0x89060706, 0xbefe0300,
        0xbf82ffd6, 0xbf810000,
    ];

    #[test]
    fn loop_arm_readfirstlane_is_uniform_per_iteration() {
        let p = prog(&TL_LOOP);
        let read = p.index_of(0x98).unwrap();
        assert_eq!(p.ins[read].name, "v_readfirstlane_b32");
        let e = plan32(&TL_LOOP).unwrap_err();
        assert!(e.1.contains("inside a per-lane predicated arm"), "{e:?}");
        let _model = PerInvocationScalars::enable(true);
        let pl = plan32(&TL_LOOP).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(pl.word_uniform_reads.contains(&read));
    }

    #[test]
    fn loop_arm_readfirstlane_across_the_epoch_is_refused() {
        // drop the in-iteration definitions of v0 (0x21bc cvt, 0x21dc mul -> v_mov_b32 v40, 0): v0 would come from
        // before the arm's v_cmpx / across the back edge
        let mut w = TL_LOOP.to_vec();
        for k in [28, 36, 37] {
            w[k] = 0x7e50_0280;
        }
        let _model = PerInvocationScalars::enable(true);
        let e = plan32(&w).unwrap_err();
        assert!(e.1.contains("same-epoch read refused: v0 has no definition in the read's EXEC epoch"), "{e:?}");
    }

    /// TL_PS_PBR_MATERIAL_STANDARD_01f53428 (dis/tl.bin) 0x23e0..0x2484 verbatim behind `s_mov_b32 s100, exec_lo;
    /// s_wqm_b32 exec_lo, exec_lo; s_mov_b32 vcc_hi, exec_lo` (vcc_hi a projected mask on entry, as the WQM exec it held
    /// since 0x1d70) and `v_writelane_b32 v26, s0, 21` (the slot 0x246c reloads); 0x2418 exit retargeted to the appended
    /// `s_endpgm`. Inner loop 0x2424..0x2468 uses vcc_lo/vcc_hi as numbers; 0x2484 `v_cndmask_b32` reads VCC as a
    /// Wave32 mask (vcc_lo only).
    const TL_VCC: [u32; 48] = [
        0xbee4037e, 0xbefe097e, 0xbeeb037e, 0xd761001a, 0x00012a00, 0xbf0d8400, 0xbf800000, 0x856a807e, 0x10026500,
        0xbf0d8500, 0x02000300, 0x856a807e, 0xd5410001, 0x24020132, 0x02180300, 0x876aff00, 0x00000100, 0x90009827,
        0xbf076a80, 0xbf84001b, 0x7e0002f2, 0xbead0380, 0xbf0a002d, 0xbf840010, 0x8f6a852d, 0x8f6b892c, 0xb7ea00a0,
        0x812d812d, 0x816a6b6a, 0xf4280a28, 0xd4000000, 0xbf8cc07f, 0x10028e28, 0x3e028c29, 0x3e028a2a, 0x080202f9,
        0x0686262b, 0x10020301, 0x10000101, 0xbf82ffee, 0xd7600000, 0x00012b1a, 0x080200f2, 0xbf0d8b00, 0xbf800000,
        0x856a807e, 0x02000300, 0xbf810000,
    ];
    /// The same with `v_cndmask_b32 v2, 0, 1, vcc_hi` (VOP3, mask s107) inserted at the loop header: s107 is live there.
    const TL_VCC_HDR_READ: [u32; 50] = [
        0xbee4037e, 0xbefe097e, 0xbeeb037e, 0xd761001a, 0x00012a00, 0xbf0d8400, 0xbf800000, 0x856a807e, 0x10026500,
        0xbf0d8500, 0x02000300, 0x856a807e, 0xd5410001, 0x24020132, 0x02180300, 0x876aff00, 0x00000100, 0x90009827,
        0xbf076a80, 0xbf84001d, 0x7e0002f2, 0xbead0380, 0xd5010002, 0x01ad0280, 0xbf0a002d, 0xbf840010, 0x8f6a852d,
        0x8f6b892c, 0xb7ea00a0, 0x812d812d, 0x816a6b6a, 0xf4280a28, 0xd4000000, 0xbf8cc07f, 0x10028e28, 0x3e028c29,
        0x3e028a2a, 0x080202f9, 0x0686262b, 0x10020301, 0x10000101, 0xbf82ffec, 0xd7600000, 0x00012b1a, 0x080200f2,
        0xbf0d8b00, 0xbf800000, 0x856a807e, 0x02000300, 0xbf810000,
    ];

    #[test]
    fn dead_vcc_half_may_change_class_through_the_loop() {
        let e = plan32(&TL_VCC).unwrap_err();
        assert!(e.1.contains("lane-mask pair s107 is projected on one path through the loop"), "{e:?}");
        let _model = PerInvocationScalars::enable(true);
        plan32(&TL_VCC).unwrap_or_else(|e| panic!("{e:?}"));
    }

    #[test]
    fn live_vcc_half_with_conflicting_classes_is_refused() {
        let _model = PerInvocationScalars::enable(true);
        let e = plan32(&TL_VCC_HDR_READ).unwrap_err();
        assert!(e.1.contains("lane-mask pair s107 is projected on one path through the loop and not on another"), "{e:?}");
    }

    /// r388 follow-up 8: the tl.bin shape (TL_PS_PBR_MATERIAL_STANDARD 0x309c..0x38c0) reduced to its diamond, with the
    /// verbatim tl.bin words of the THEN number write 0x37cc `s_lshl_b32 vcc_lo, s36, 5`, the ELSE mask read 0x30f0
    /// `s_and_saveexec_b32 vcc_hi, vcc_lo` and its restore 0x38b8 `s_mov_b32 exec_lo, vcc_hi`, behind a whole-quad entry
    /// and `s_mov_b32 vcc_lo, exec_lo` (vcc_lo a lane mask at the diamond); scalar condition `s_cmp_eq_u32 s0, 0`.
    const TL_DIAMOND: [u32; 10] =
        [0xbee4037e, 0xbefe097e, 0xbeea037e, 0xbf068000, 0xbf840002, 0x8f6a8524, 0xbf820002, 0xbeeb3c6a, 0xbefe036b, 0xbf810000];

    #[test]
    fn else_saveexec_reads_its_entry_mask_after_a_then_number() {
        let e = plan32(&TL_DIAMOND).unwrap_err();
        assert!(e.1.contains("s106 changes between lane mask and number in the THEN arm and is read in the ELSE arm"), "{e:?}");
        let _model = PerInvocationScalars::enable(true);
        let pl = plan32(&TL_DIAMOND).unwrap_or_else(|e| panic!("{e:?}"));
        let save = prog(&TL_DIAMOND).index_of(0x1c).unwrap();
        assert!(pl.word_masks.contains(&save) && pl.mask_ops.contains(&save));
    }

    #[test]
    fn else_numeric_read_of_the_entry_mask_stays_refused() {
        // ELSE: s_add_u32 s5, vcc_lo, 1 (a numeric read of the mask the ELSE entry holds)
        let w = [0xbee4037e, 0xbefe097e, 0xbeea037e, 0xbf068000, 0xbf840002, 0x8f6a8524, 0xbf820001, 0x8005816a, 0xbf810000];
        let _model = PerInvocationScalars::enable(true);
        let e = plan32(&w).unwrap_err();
        assert!(e.1.contains("s106"), "{e:?}");
    }

    /// r388 follow-up 9: tl.bin light loop 0x215c..0x21e4 + latch 0x42e4..0x42fc + post-loop reloads 0x4300..0x4314
    /// (`v_readlane_b32 s1/s34/s35, v26, 16/10/11`) verbatim, behind a whole-quad entry, the spill writes of slots
    /// 17/16/10/11 made before the loop (as 0x2110/0x20a4/0x20dc do), and a per-lane arm writing s6
    /// (`v_cmp_ne_u32 vcc, 0, v0; s_and_saveexec_b32 s101, vcc_lo; s_cbranch_execz; s_mov_b32 s6, 1; s_mov_b32 exec_lo, s101`)
    /// so the loop's exit condition is per-invocation (a lane-local loop, as in tl.bin). The loop writes slot 6 at 0x2164
    /// (here 0x3c) and reads it back at 0x42ec; the loop exit (0x2160) is retargeted to the post-loop reloads.
    const TL_SLOTS: [u32; 64] = [
        0xbee4037e, 0xbefe097e, 0xd761001a, 0x00012200, 0xd761001a, 0x00012000, 0xd761001a, 0x00011400, 0xd761001a,
        0x00011600, 0x7d8a0080, 0xbee53c6a, 0xbf880001, 0xbe860381, 0xbefe0365, 0xbf070680, 0xbf840028, 0xd761001a,
        0x00010c2d, 0xbeea1306, 0x8f076a81, 0x36007807, 0xd761001a, 0x0001387e, 0x7daa0080, 0xbf880018, 0xd7600000,
        0x0001231a, 0x7e960323, 0x7e7c0331, 0x7e7a032f, 0xbe99037c, 0x812c006a, 0xb07c0000, 0x8f18892c, 0x8f6a832c,
        0xf4300228, 0x30000040, 0xbf8cc07f, 0x7e00280b, 0xf4200026, 0xd4000000, 0x906b980b, 0xbf8cc07f, 0xd761001a,
        0x00012400, 0xbf0b806b, 0x100000ff, 0x3b808081, 0x7e020500, 0xd7600000, 0x0001391a, 0xd760002d, 0x00010d1a,
        0x89060706, 0xbefe0300, 0xbf82ffd6, 0xd7600001, 0x0001211a, 0xd7600022, 0x0001151a, 0xd7600023, 0x0001171a,
        0xbf810000,
    ];

    #[test]
    fn loop_slot_write_and_other_slot_reads_after_the_loop_are_independent() {
        let _model = PerInvocationScalars::enable(true);
        let pl = plan32(&TL_SLOTS).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(pl.loops.values().any(|l| l.lane_local), "the light loop is planned lane-local");
    }

    #[test]
    fn loop_slot_read_after_the_loop_is_refused_by_slot() {
        // + v_readlane_b32 s45, v26, 6 after the loop: slot 6 is written in the loop and read after it
        let mut w = TL_SLOTS.to_vec();
        w.splice(63..63, [0xd760_002d, 0x0001_0d1a]);
        let _model = PerInvocationScalars::enable(true);
        let e = plan32(&w).unwrap_err();
        assert!(e.1.contains("scalar spill slot v26[6] written in the loop at 0x3c is read after it (first read at 0xfc)"), "{e:?}");
    }

    fn plan_prog(p: &Program) -> Result<ExecPlan, Why> {
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        build(p, end, None, false, false)
    }

    #[test]
    fn tiled_lighting_readfirstlane_in_arm_needs_the_per_invocation_model() {
        let p = prog(&TL_ARM);
        let at = p.index_of(0x64).unwrap();
        assert_eq!(p.ins[at].name, "v_readfirstlane_b32");
        let e = plan_prog(&p).unwrap_err();
        assert!(e.1.contains("inside a per-lane predicated arm"), "{e:?}");
        let _model = PerInvocationScalars::enable(true);
        let pl = plan_prog(&p).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(pl.uniform_reads.contains(&at));
    }

    #[test]
    fn texturedlit_arm_written_load_offset_needs_the_per_invocation_model() {
        let mut p = prog(&TLIT_ARM);
        assert_eq!(crate::wave::reduce_rewrite(&mut p).unwrap().len(), 1);
        let e = plan_prog(&p).unwrap_err();
        assert!(e.1.contains("differs between invocations"), "{e:?}");
        let _model = PerInvocationScalars::enable(true);
        plan_prog(&p).unwrap_or_else(|e| panic!("{e:?}"));
        drop(_model);
        assert!(!per_invocation_scalars(), "the guard restores the default model");
    }

    const CMP_VCC: [u32; 2] = [0x7c02_00ff, 0x3f80_0000]; // v_cmp_lt_f32 vcc, 1.0, v0
    const END: u32 = 0xbf81_0000;

    /// v_cmp vcc; s_cbranch_vccz ELSE; v_mov v1, 0; s_mov s5, 1; s_branch JOIN; ELSE: v_mov v1, 1; s_mov s5, 0;
    /// JOIN: v_mov v2, s5 (lane-local read of the per-invocation flag); s_endpgm
    fn diamond(join_read: u32) -> Vec<u32> {
        vec![CMP_VCC[0], CMP_VCC[1], 0xbf86_0003, 0x7e02_0280, 0xbe85_0381, 0xbf82_0002, 0x7e02_0281, 0xbe85_0380, join_read, END]
    }

    #[test]
    fn wave_any_diamond_is_predicated_per_lane() {
        let pl = plan(&diamond(0x7e04_0205)).expect("diamond predicated");
        let p = pl.preds.get(&1).expect("branch at index 1 predicated");
        assert!(p.per_lane && p.else_arm.is_some() && p.then_if_nonzero);
        assert_eq!(pl.arm_of[2], Some(p.then_arm));
        assert_eq!(pl.arm_of[5], p.else_arm);
        assert_eq!(pl.arm_of[7], None);
    }

    #[test]
    fn per_lane_arm_flag_may_not_select_a_resource() {
        // JOIN: s_load_dword s2, s[4:5], 0 -- wait: the flag s5 is a wave-uniform SMEM base word
        let mut w = diamond(0xf400_0082);
        w.insert(9, 0xfa00_0000);
        let err = plan(&w).unwrap_err();
        assert!(err.1.contains("wave-uniform operand s5"), "{err:?}");
    }

    #[test]
    fn cross_lane_op_in_a_per_lane_arm_is_refused() {
        // THEN arm: v_mov_b32 v1, v0 row_shr:1 (DPP16 row shift, not a quad permutation) instead of v_mov v1, 0
        let w = vec![CMP_VCC[0], CMP_VCC[1], 0xbf86_0002, 0x7e02_02fa, 0xff01_1100, 0x7e02_0281, END];
        let err = plan(&w).unwrap_err();
        assert!(err.1.contains("lane-local"), "{err:?}");
    }

    #[test]
    fn lane_facts_prove_if_else_arms_disjoint_and_jointly_covering() {
        // v_cmp vcc; s_and_saveexec s[2:3], vcc; s_cbranch_execz +1; v_mov v1, 0; s_andn2_b64 exec, s[2:3], exec;
        // s_cbranch_execz +1; v_mov v1, 1; s_or_b64 exec, exec, s[2:3]; v_mov v2, v1; s_endpgm
        let w = [CMP_VCC[0], CMP_VCC[1], 0xbe82_246a, 0xbf88_0001, 0x7e02_0280, 0x8afe_7e02, 0xbf88_0001, 0x7e02_0281, 0x88fe_7e02, 0x7e04_0301, END];
        let p = prog(&w);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        assert_eq!((p.ins[4].name, p.ins[7].name), ("s_andn2_b64", "s_or_b64"));
        let mut f = lane_facts(&p, end, None, false).unwrap();
        assert_eq!(f.disjoint(3, 6), Some(true));
        assert_eq!(f.disjoint(3, 8), Some(false));
        assert_eq!(f.covered_by_any(8, &[3, 6]), Some(true));
        assert_eq!(f.covered_by_any(8, &[3]), Some(false));
        assert_eq!(f.covered_by_any(3, &[6]), Some(false), "a later writer never covers");
    }

    #[test]
    fn quad_dpp_in_a_linear_per_lane_arm_is_admitted() {
        // r49 parent decision (p1 accepted): THEN arm `v_mov_b32 v1, v0 quad_perm` (full row/bank masks). The linear
        // SPIR-V runs the arm in every quad invocation and a disabled neighbour keeps its unwritten v0, exactly the
        // value the hardware DPP reads from an inactive lane; `alu::pixel_quad` applies bound_ctrl/fetch-inactive.
        let w = vec![CMP_VCC[0], CMP_VCC[1], 0xbf86_0002, 0x7e02_02fa, 0xff00_e400, 0x7e02_0281, END];
        let pl = plan(&w).unwrap();
        assert!(pl.preds[&1].per_lane && pl.arm_of[2].is_some(), "{pl:?}");
    }

    #[test]
    fn uniform_scc_diamond_is_not_per_lane() {
        // s_cmp_eq_u32 s0, 0; s_cbranch_scc0 ELSE; v_mov v1, 0; s_branch JOIN; ELSE: v_mov v1, 1; JOIN: s_endpgm
        let w = vec![0xbf06_8000, 0xbf84_0002, 0x7e02_0280, 0xbf82_0001, 0x7e02_0281, END];
        let pl = plan(&w).unwrap();
        let p = pl.preds[&1];
        assert!(!p.per_lane && p.src == CondSrc::Scc && p.else_arm.is_some());
    }

    #[test]
    fn speculative_vccz_skip_is_predicated() {
        // v_cmp vcc; s_cbranch_vccz +1; v_mov v1, 0 (unpredicated: not erasable); s_endpgm
        let pl = plan(&[CMP_VCC[0], CMP_VCC[1], 0xbf86_0001, 0x7e02_0280, END]).unwrap();
        assert!(pl.preds[&1].per_lane && pl.preds[&1].else_arm.is_none());
    }

    const KILL: [u32; 12] = [
        0xbe84_047e, // s_mov_b64 s[4:5], exec
        0x7c02_00ff, 0x3f80_0000, // v_cmp_lt_f32 vcc, 1.0, v0
        0x8a84_6a04, // s_andn2_b64 s[4:5], s[4:5], vcc
        0xbf84_0004, // s_cbranch_scc0 TAIL
        0xbefe_0404, // s_mov_b64 exec, s[4:5]
        0xf800_1801, 0x0000_0000, // exp mrt0 v0 done vm
        END,
        0xbefe_0480, // TAIL: s_mov_b64 exec, 0
        0xf800_1890, 0x0000_0000, // exp null done vm
    ];

    #[test]
    fn wave_kill_exit_is_erased_when_the_live_mask_guards_the_export() {
        let mut w = KILL.to_vec();
        w.push(END);
        let pl = plan(&w).unwrap();
        assert!(pl.kill_exits.contains(&3), "{pl:?}");
    }

    #[test]
    fn wave_kill_exit_with_an_unguarded_export_is_refused() {
        let mut w = KILL.to_vec();
        w.push(END);
        w[5] = 0xbf80_0000; // s_nop instead of the EXEC := live restore: the export runs under the old EXEC
        let err = plan(&w).unwrap_err();
        assert!(err.1.contains("kill exit"), "{err:?}");
    }

    /// s_mov_b64 s[4:5], exec; v_mov v1, 0; L: v_add_nc_u32 v1, 1, v1; v_cmpx_gt_u32 exec, 5, v1;
    /// s_cbranch_execnz L; s_mov_b64 exec, s[4:5]; s_endpgm
    const LANE_LOOP: [u32; 7] = [0xbe84_047e, 0x7e02_0280, 0x4a02_0281, 0x7da8_0285, 0xbf89_fffd, 0xbefe_0404, END];

    #[test]
    fn exec_driven_loop_is_a_per_lane_loop() {
        let pl = plan(&LANE_LOOP).expect("per-lane loop planned");
        let l = pl.loops.get(&2).expect("loop header at the v_add");
        assert!(l.lane_local && !l.always && l.back == 4);
        assert_eq!(pl.back_edges.get(&4), Some(&2));
        // after the loop the exit EXEC is zero, so the restore `s_mov exec, s[4:5]` is a plain mask move
        assert!(pl.breaks.is_empty());
    }

    #[test]
    fn loop_without_a_conditional_exit_is_refused() {
        let mut w = LANE_LOOP;
        w[4] = 0xbf82_fffd; // s_branch L
        let err = plan(&w).unwrap_err();
        assert!(err.1.contains("no conditional exit"), "{err:?}");
    }

    /// s_mov_b32 s0, 0; L: s_add_i32 s0, s0, 1; s_cmp_lt_i32 s0, 8; s_cbranch_scc1 L; s_endpgm
    #[test]
    fn scalar_counter_loop_is_uniform() {
        let pl = plan(&[0xbe80_0380, 0x8100_8100, 0xbf04_8800, 0xbf85_fffd, END]).expect("uniform loop planned");
        let l = pl.loops.get(&1).expect("loop header at the s_add");
        assert!(!l.lane_local && l.cond.is_some_and(|c| c.src == CondSrc::Scc && c.jump_nz));
    }

    /// r47-n1 (Scaleform box-blur shape): v_mov v10, s8; L: v_cmp_ge_f32 vcc, s8, v10; s_cbranch_vccz EXIT;
    /// v_add_f32 v10, 1.0, v10; s_branch L; EXIT: s_endpgm
    const UNIFORM_COUNTER_LOOP: [u32; 6] = [0x7e14_0208, 0x7c0c_1408, 0xbf86_0002, 0x0614_14f2, 0xbf82_fffc, END];

    /// r49-p1 (water PS 1-6865 shape, e32 compare): s_mov_b64 s[0:1], exec; L: v_readfirstlane_b32 s4, v1;
    /// v_cmpx_eq_u32 exec, s4, v1; v_mov_b32 v2, s4; s_andn2_b64 exec, s[0:1], exec; s_cbranch_execnz L;
    /// s_mov_b64 exec, s[0:1]; s_endpgm
    const WATERFALL: [u32; 8] = [0xbe80_047e, 0x7e08_0501, 0x7da4_0204, 0x7e04_0204, 0x8afe_7e00, 0xbf89_fffb, 0xbefe_0400, END];

    #[test]
    fn wave32_waterfall_captures_before_outer_exec_narrowing() {
        let _model = PerInvocationScalars::enable(true);
        let words = [
            0xbe87_037e, 0xbefe_097e, 0x7d84_0081, 0xbe89_036a, // WQM, s9 = lane mask
            0x7e42_0280, 0x7e44_0280, // v33, v34
            0xbeb8_3c09, 0xbf88_0013, 0xbeb9_037e, // PS5197 058C..0594
            0xbf8c_3f70, 0x7ed4_0505, 0x7d84_0af9, 0x0686_ba6a,
            0xbeeb_3c3a, 0x8f6a_856a, 0xf42c_050e, 0xd400_0000, 0xbf8c_c07f,
            0xf080_0e09, 0x0105_0921, 0x8a7e_3a6b, 0xbf89_fff3,
            0xbefe_0339, 0xbf8c_3f70, 0x10c4_9f09, 0x10c6_9f0a, 0x10c2_9f0b,
            0xbefe_0338, END,
        ];
        let p = prog(&words);
        let at = |word| p.index_of(word * 4u32).unwrap();
        let plan = plan32(&words).unwrap();
        assert_eq!(plan.waterfall_once.get(&at(9)), Some(&at(21)));
        assert!(plan.erased.contains(&at(21)) && plan.waterfall_reads.contains(&at(10)));
        assert_eq!(plan.arm_grads.get(&at(18)), Some(&at(6)));
        assert!(plan.loops.is_empty());
        for (k, change) in [
            (9, 0x7e42_0280), // coordinate clobber before the lane read
            (17, 0x7e44_0280), // coordinate clobber inside the body
            (19, 0x0105_2121), // sample result aliases v33 for later iterations
            (20, 0x8a7e_3b6b), // wrong removal mask
            (23, 0xbe81_036a), // last iteration's scalar escapes
        ] {
            let mut bad = words;
            bad[k] = change;
            assert!(plan32(&bad).is_err(), "accepted {change:#x} at word {k}");
        }
    }

    #[test]
    fn single_trip_waterfall_is_straight_line() {
        let pl = plan(&WATERFALL).expect("single-trip waterfall planned");
        assert_eq!(pl.waterfall_once.get(&1), Some(&5), "{pl:?}");
        assert!(pl.loops.is_empty() && pl.back_edges.is_empty(), "no SPIR-V loop: {pl:?}");
        assert!(pl.waterfall_reads.contains(&1) && pl.erased.contains(&5));
        // the key VGPR changes between the read and the compare: no waterfall head, and a plain lane read is refused
        let w = [0xbe80_047e, 0x7e08_0501, 0x7e02_0204, 0x7da4_0204, 0x8afe_7e00, 0xbf89_fffb, 0xbefe_0400, END];
        assert!(plan(&w).is_err());
    }

    #[test]
    fn single_trip_waterfall_refuses_a_scalar_read_after_it() {
        // s_mov_b32 s5, s4 after the loop: the title wave holds the last iteration's s4 there, so the loop stays a
        // general per-lane loop
        let mut w = WATERFALL.to_vec();
        w.insert(7, 0xbe85_0304);
        let pl = plan(&w).expect("per-lane loop planned");
        assert!(pl.waterfall_once.is_empty() && pl.loops.contains_key(&1), "{pl:?}");
    }

    /// r49-p1 (rope PS 1-2899 shape): s_mov_b64 s[4:5], exec; s_cmp_eq_u32 s0, 0; s_cbranch_scc1 SKIP;
    /// v_cmp_lt_f32 vcc, 1.0, v0; s_andn2_b64 s[4:5], s[4:5], vcc; s_cbranch_scc0 TAIL;
    /// SKIP: s_mov_b64 exec, s[4:5]; exp mrt0 v0 done vm; s_endpgm; TAIL: s_mov_b64 exec, 0; exp null; s_endpgm
    const ARM_KILL: [u32; 15] = [
        0xbe84_047e,
        0xbf06_8000,
        0xbf85_0004,
        0x7c02_00ff,
        0x3f80_0000,
        0x8a84_6a04,
        0xbf84_0004,
        0xbefe_0404,
        0xf800_1801,
        0x0000_0000,
        END,
        0xbefe_0480,
        0xf800_1890,
        0x0000_0000,
        END,
    ];

    #[test]
    fn kill_exit_inside_a_uniform_arm_is_erased_when_the_export_follows_the_live_mask() {
        let pl = plan(&ARM_KILL).expect("kill exit inside an arm planned");
        assert!(pl.kill_exits.contains(&5), "{pl:?}");
        // without the restore the export runs under the entry EXEC where the arm's exit is taken: refused
        let mut w = ARM_KILL.to_vec();
        w[7] = 0xbf80_0000; // s_nop
        let err = plan(&w).unwrap_err();
        assert!(err.1.contains("kill exit"), "{err:?}");
    }

    /// v_cmp_lt_f32 vcc, 1.0, v0; s_cbranch_vccz +2; image_sample v[0:3], v[2:3], s[0:7], s[8:11]; s_endpgm
    const ARM_SAMPLE: [u32; 6] = [0x7c02_00ff, 0x3f80_0000, 0xbf86_0002, 0xf080_0f08, 0x0040_0002, END];

    #[test]
    fn implicit_derivative_sample_in_a_per_lane_arm_is_linear_code() {
        let pl = plan(&ARM_SAMPLE).expect("sample in a predicated arm planned");
        assert!(pl.preds.get(&1).is_some_and(|p| p.per_lane), "{pl:?}");
        // inside a per-lane loop the sample is in non-uniform control flow: refused
        // s_mov_b64 s[12:13], exec; v_mov v1, 0; L: v_add_nc_u32 v1, 1, v1; image_sample; v_cmpx_gt_u32 exec, 5, v1;
        // s_cbranch_execnz L; s_mov_b64 exec, s[12:13]; s_endpgm
        let w = [0xbe8c_047e, 0x7e02_0280, 0x4a02_0281, 0xf080_0f08, 0x0040_0002, 0x7da8_0285, 0xbf89_fffb, 0xbefe_040c, END];
        let err = plan(&w).unwrap_err();
        assert!(err.1.contains("implicit-derivative"), "{err:?}");
    }

    fn plan_all(words: &[u32], entry_all: bool) -> Result<ExecPlan, Why> {
        let p = prog(words);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        build(&p, end, None, entry_all, false)
    }

    #[test]
    fn vcc_of_a_uniform_vgpr_counter_is_a_uniform_loop_exit() {
        // every invocation starts active and v10 is a function of s8 only: the VCC exit is uniform
        let pl = plan_all(&UNIFORM_COUNTER_LOOP, true).expect("uniform loop planned");
        let l = pl.loops.get(&1).expect("loop header at the v_cmp");
        assert!(!l.lane_local && l.always);
        assert!(pl.breaks.get(&2).is_some_and(|b| b.src == CondSrc::Mask(VCC)));
        // a pixel stage without WQM: helper lanes never wrote v10, so the mask is not uniform
        let pl = plan_all(&UNIFORM_COUNTER_LOOP, false).expect("per-lane loop planned");
        assert!(pl.loops[&1].lane_local);
    }

    #[test]
    fn vcc_of_a_per_lane_vgpr_stays_per_lane() {
        // v_mov v10, v0 (a hardware per-lane input) instead of s8
        let mut w = UNIFORM_COUNTER_LOOP;
        w[0] = 0x7e14_0300;
        let pl = plan_all(&w, true).expect("per-lane loop planned");
        assert!(pl.loops[&1].lane_local);
    }

    #[test]
    fn uniform_vcc_diamond_is_not_per_lane() {
        // v_mov v10, s8; v_cmp_ge_f32 vcc, s8, v10; s_cbranch_vccz ELSE; v_mov v1, 0; s_branch JOIN;
        // ELSE: v_mov v1, 1; JOIN: s_endpgm
        let w = [0x7e14_0208, 0x7c0c_1408, 0xbf86_0002, 0x7e02_0280, 0xbf82_0001, 0x7e02_0281, END];
        let p = plan_all(&w, true).unwrap().preds[&2];
        assert!(!p.per_lane && p.src == CondSrc::Mask(VCC) && p.else_arm.is_some());
        assert!(plan_all(&w, false).unwrap().preds[&2].per_lane);
    }

    #[test]
    fn split_mask_copy_keeps_the_pair_projected() {
        // v_cmp vcc; s_mov_b32 s7, vcc_hi; s_mov_b32 s6, vcc_lo; s_and_saveexec_b64 s[8:9], s[6:7];
        // s_cbranch_execz +1; v_mov v0, 0; s_endpgm
        let pl = plan(&[CMP_VCC[0], CMP_VCC[1], 0xbe87_036b, 0xbe86_036a, 0xbe88_2406, 0xbf88_0001, 0x7e00_0280, END]).unwrap();
        assert_eq!(pl.word_copies.len(), 2);
        assert!(pl.erased.contains(&4));
        // a numeric use of the copied word is refused
        let err = plan(&[CMP_VCC[0], CMP_VCC[1], 0xbe86_036a, 0x8100_8106, 0xbf88_0000, END]).unwrap_err();
        assert!(err.1.contains("numeric read"), "{err:?}");
    }

}
