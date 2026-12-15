//! Lowering context handed to every instruction handler: the SPIR-V builder, the RDNA2 register file, the EXEC
//! model, the cross-lane primitives of the selected wave model and the descriptor / push-constant / IO registry.
//!
//! Model (see `target/r31-shader-api.md`): SIMD by predication. Control flow is wave-uniform; per-lane divergence is
//! the EXEC mask. SGPRs are uniform function variables except mask bits in the proven projection; VGPRs are
//! per-invocation function variables; every ordinary VGPR
//! write is `select(lane_active, new, old)`. Cross-lane primitives (`ballot`, `read_lane`, ...) must be called
//! from uniform control flow only (never inside `guarded`/`if_active`).
use crate::api::{BindingDetail, Descriptor, DescKind, IoSlot, PushField, ResourcePath, StageInput, Unsupported, VertexInput, WaveModel};
use crate::builder::{Builder, builtin, cap, deco, op, put, sc};
use crate::decode::{Inst, Program, Src};
use crate::wave64::{self, Transport};
use anyhow::Result;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
struct WaveProjectionState {
    plan: Option<crate::wave::Projection>,
    bits: HashSet<u32>, // pair starts with a projected value
    words: HashSet<u32>, // numeric views of either word are unavailable
    scc_unavailable: bool,
    bad: Option<(usize, String)>,
}

/// Which word of a projected 64-bit lane mask a scalar spill slot carries (the lane bit lives in the low word).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SpillWord {
    Lo,
    Hi,
}

pub const VCC: u32 = 106;
pub const M0: u32 = 124;
pub const NULL: u32 = 125;
pub const EXEC: u32 = 126;

/// A per-lane loop being emitted (`exec::plan`, r44-k3).
pub(crate) struct LoopIds {
    pub hdr: u32,
    pub cont: u32,
    pub merge: u32,
    /// merge of the `if arm` guard around a loop inside a predicated arm
    pub post: Option<u32>,
    pub back: usize,
    /// Per-invocation loop reachability, separate from the architectural EXEC register.
    pub live_var: Option<u32>,
    /// The SCC exit agrees among participants. Other quad lanes execute under the arm predicate.
    pub quad_participants: bool,
}

pub struct Ctx<'a> {
    pub b: Builder,
    pub input: &'a StageInput<'a>,
    pub prog: &'a Program,
    /// Resolved wave model (never Auto).
    pub wave: WaveModel,
    /// Source wave size is 32.
    pub wave32: bool,
    svar: HashMap<u32, u32>,
    vvar: HashMap<u32, u32>,
    scc_var: u32,
    /// Title lane index of this invocation (u32 id), valid after `init_entry`.
    lane: u32,
    /// Live-lane mask at entry (wave-uniform u32 ids). The Subgroup model also clips EXEC writes to it.
    live: (u32, u32),
    projection: WaveProjectionState,
    wave_transport: Option<Transport>,
    /// Wave-only block predicate when a rendezvous must run for all waves.
    pub(crate) wave_block_guard: Option<u32>,
    quad_probe: Option<u32>,
    /// Scalar spill slots currently holding one word of a projected lane mask.
    spill_masks: HashMap<(u32, u32), SpillWord>,
    /// r38-e1: predicate (bool id) of the predicated arm the current instruction lies in (`exec::plan`). ANDed
    /// into `lane_active`; every register/mask/spill write selects its old value where it is false.
    arm: Option<u32>,
    /// Function variable (u32 0/1) per predicated arm id, stored at the arm's branch instruction.
    arm_vars: HashMap<u32, u32>,
    /// r44-k3: SPIR-V ids of the per-lane loops being emitted, innermost last (`exec::plan` loops).
    loop_ids: Vec<LoopIds>,
    // registries
    pub descriptors: Vec<Descriptor>,
    pub(crate) reflection_options: crate::reflect::ReflectOptions,
    desc_vars: BTreeMap<(String, String), (u32, u32)>,
    pub push_fields: Vec<PushField>,
    push_dwords: u32,
    push_var: u32,
    push_struct_ids: (u32, u32),
    lds_var: u32,
    lds_dwords: u32,
    lds_used: bool,
    /// The "LDS" is a lane-private array (non-compute `ds_*_addtid` spill slots, r38-e3), not workgroup memory.
    lds_private: bool,
    pub inputs: Vec<IoSlot>,
    pub outputs: Vec<IoSlot>,
    pub vertex_inputs: Vec<VertexInput>,
    builtins: HashMap<(u32, u32), u32>,
    pub notes: Vec<String>,
    /// Instruction index currently being lowered (diagnostics).
    pub cur: usize,
    /// The caller attests the native LOD query contract on the target device and bindings.
    pub(crate) native_image_query_lod: bool,
    pub(crate) allow_quad_loops: bool,
    /// Set by `require_workgroup_wave` (reasons).
    pub workgroup_required: Vec<String>,
    /// Handler scratch: arbitrary per-module state keyed by module name (avoids global state in handlers).
    pub scratch: HashMap<&'static str, Box<dyn std::any::Any>>,
}

impl<'a> Ctx<'a> {
    pub fn new(b: Builder, input: &'a StageInput<'a>, prog: &'a Program, wave: WaveModel) -> Self {
        let mut b = b;
        let push_var = b.id();
        let push_struct_ids = (b.id(), b.id());
        let lds_var = b.id();
        let lds_dwords = input.compute.as_ref().map_or(0, |c| c.lds_dwords);
        let mut cx = Ctx {
            b,
            input,
            prog,
            wave,
            wave32: input.wave32,
            svar: HashMap::new(),
            vvar: HashMap::new(),
            scc_var: 0,
            lane: 0,
            live: (0, 0),
            projection: WaveProjectionState::default(),
            wave_transport: None,
            wave_block_guard: None,
            quad_probe: None,
            spill_masks: HashMap::new(),
            arm: None,
            arm_vars: HashMap::new(),
            loop_ids: vec![],
            descriptors: vec![],
            reflection_options: Default::default(),
            desc_vars: BTreeMap::new(),
            push_fields: vec![],
            push_dwords: 0,
            push_var,
            push_struct_ids,
            lds_var,
            lds_dwords,
            lds_used: false,
            lds_private: false,
            inputs: vec![],
            outputs: vec![],
            vertex_inputs: vec![],
            builtins: HashMap::new(),
            notes: vec![],
            cur: 0,
            native_image_query_lod: false,
            allow_quad_loops: false,
            workgroup_required: vec![],
            scratch: HashMap::new(),
        };
        let user = u32::from(input.user_sgprs);
        cx.push_field("user", user.max(1));
        cx
    }

    // ---- registers ---------------------------------------------------------------------------------------------
    fn sreg(&mut self, r: u32) -> u32 {
        if let Some(&v) = self.svar.get(&r) {
            return v;
        }
        let (z, t) = (self.b.ku(0), self.b.t_u32);
        let v = self.b.func_var(t, Some(z));
        self.svar.insert(r, v);
        v
    }
    fn vreg(&mut self, r: u32) -> u32 {
        if self.projection.plan.as_ref().is_some_and(|p| p.spills.contains(&r))
            && !crate::wave::proven_spill_bank(self, r)
        {
            let why = self.scratch.get("wave.spill")
                .and_then(|plan| plan.downcast_ref::<crate::wave::SpillPlan>())
                .and_then(|plan| plan.refused.get(&r));
            if let Some((idx, why)) = why {
                if self.projection.bad.is_none() {
                    self.projection.bad = Some((*idx, format!("spill bank v{r} not proven: {why}")));
                }
            } else {
                self.projection_failure(format!("v{r} is both a scalar spill bank and an ordinary VGPR"));
            }
        }
        if let Some(&v) = self.vvar.get(&r) {
            return v;
        }
        let (z, t) = (self.b.ku(0), self.b.t_u32);
        let v = self.b.func_var(t, Some(z));
        self.vvar.insert(r, v);
        v
    }
    pub fn s(&mut self, r: u32) -> u32 {
        if r == NULL {
            return self.b.ku(0);
        }
        // r52-v6: `projection.words` is the program-order view; the EXEC walk's flow-sensitive view decides
        // (every path reaching this instruction last wrote `r` as a number, so its register holds that number)
        if self.projection.words.contains(&r) && !self.exec_plan().is_some_and(|p| p.numeric_ok.contains(&self.cur)) {
            self.projection_failure(format!("numeric read of projected wave-mask word s{r}"));
        }
        self.load_s_raw(r)
    }

    fn load_s_raw(&mut self, r: u32) -> u32 {
        let v = self.sreg(r);
        self.b.load(self.b.t_u32, v)
    }
    /// SGPR write. Subgroup EXEC writes are clipped to live lanes; the high EXEC dword of a Wave32
    /// source is 0; writes to the NULL SGPR are dropped.
    pub fn set_s(&mut self, r: u32, x: u32) {
        if r == NULL {
            return;
        }
        if self.projects_wave() {
            if matches!(r, EXEC | 127) {
                self.projection_failure("unproven scalar write to projected EXEC");
            }
            self.clobber_projected_word(r);
        }
        let mut x = x;
        if r == EXEC + 1 && self.wave32 {
            x = self.b.ku(0);
        } else if (r == EXEC || r == EXEC + 1) && self.wave == WaveModel::Subgroup {
            let m = if r == EXEC { self.live.0 } else { self.live.1 };
            x = self.b.bin(op::BITWISE_AND, x, m);
        }
        let v = self.sreg(r);
        self.store_wave_reg(v, x);
    }
    pub fn s64(&mut self, r: u32) -> (u32, u32) {
        (self.s(r), self.s((r + 1).min(127)))
    }
    pub fn set_s64(&mut self, r: u32, v: (u32, u32)) {
        self.set_s(r, v.0);
        self.set_s(r + 1, v.1);
    }
    pub fn v(&mut self, r: u32) -> u32 {
        let v = self.vreg(r);
        let t = self.b.t_u32;
        self.b.load(t, v)
    }
    /// EXEC-predicated VGPR write.
    pub fn set_v(&mut self, r: u32, x: u32) {
        let a = self.lane_active();
        self.set_v_if(r, x, a);
    }
    /// VGPR write predicated by an explicit bool.
    pub fn set_v_if(&mut self, r: u32, x: u32, mut cond: u32) {
        if let Some(entered) = self.wave_block_guard {
            cond = self.b.emit(op::LOGICAL_AND, self.b.t_bool, &[entered, cond]);
        }
        if let Some(arm) = self.arm {
            cond = self.b.emit(op::LOGICAL_AND, self.b.t_bool, &[arm, cond]);
        }
        let v = self.vreg(r);
        let t = self.b.t_u32;
        let old = self.b.load(t, v);
        let y = self.b.emit(op::SELECT, t, &[cond, x, old]);
        self.b.store(v, y);
    }
    pub fn set_v_unmasked(&mut self, r: u32, x: u32) {
        let v = self.vreg(r);
        self.store_wave_reg(v, x);
    }
    fn store_wave_reg(&mut self, ptr: u32, mut x: u32) {
        if let Some(entered) = self.wave_block_guard {
            let t = self.b.t_u32;
            let old = self.b.load(t, ptr);
            x = self.b.emit(op::SELECT, t, &[entered, x, old]);
        }
        if let Some(arm) = self.arm {
            let t = self.b.t_u32;
            let old = self.b.load(t, ptr);
            x = self.b.emit(op::SELECT, t, &[arm, x, old]);
        }
        self.b.store(ptr, x);
    }
    pub fn scc(&mut self) -> u32 {
        if self.projection.scc_unavailable {
            self.projection_failure("SCC observes the nonempty result of WQM across a wave");
        }
        let t = self.b.t_u32;
        let v = self.scc_var;
        self.b.load(t, v)
    }
    pub fn set_scc(&mut self, v01: u32) {
        self.projection.scc_unavailable = false;
        let v = self.scc_var;
        self.store_wave_reg(v, v01);
    }
    /// 32-bit operand value: SGPR / constant / SCC / VCCZ / EXECZ / this lane's VGPR.
    pub fn src(&mut self, s: Src) -> u32 {
        match s {
            Src::S(r) => self.s(r),
            Src::K(lo, _) => self.b.ku(lo),
            Src::Scc => self.scc(),
            Src::Vccz => {
                let z = self.mask_zero(VCC);
                self.b.bool_u(z)
            }
            Src::Execz => {
                let z = self.mask_zero(EXEC);
                self.b.bool_u(z)
            }
            Src::V(r) => self.v(r),
            Src::Null => self.b.ku(0),
        }
    }
    /// 64-bit operand (SGPR pair or extended constant).
    pub fn src64(&mut self, s: Src) -> (u32, u32) {
        match s {
            Src::S(r) => self.s64(r),
            Src::K(lo, hi) => (self.b.ku(lo), self.b.ku(hi)),
            o => {
                let lo = self.src(o);
                (lo, self.b.ku(0))
            }
        }
    }

    // ---- lanes and masks ---------------------------------------------------------------------------------------
    pub(crate) fn projects_wave(&self) -> bool {
        self.projection.plan.is_some()
    }

    pub(crate) fn has_wave32_wqm(&self) -> bool {
        self.wave32 && self.exec_plan().is_some_and(|p| !p.word_masks.is_empty())
    }

    pub(crate) fn projected_wqm_at(&self, idx: usize) -> bool {
        if self.has_wave32_wqm() {
            return self.exec_plan().is_some_and(|p| p.whole_quad_at.contains(&idx));
        }
        self.projection.plan.as_ref().and_then(|p| p.wqm).is_some_and(|w| w.contains(idx))
    }

    fn projection_failure(&mut self, why: impl Into<String>) {
        if self.projection.bad.is_none() {
            self.projection.bad = Some((self.cur, why.into()));
        }
    }

    pub(crate) fn projection_failure_at(&mut self, idx: usize, why: impl Into<String>) {
        if self.projection.bad.is_none() {
            self.projection.bad = Some((idx, why.into()));
        }
    }

    pub(crate) fn verify_wave_projection(&self) -> Result<()> {
        if let Some((idx, why)) = &self.projection.bad {
            return Err(self.unsupported(*idx, format!("Wave64 partition not proven: {why}")));
        }
        Ok(())
    }

    fn clobber_projected_word(&mut self, reg: u32) {
        self.projection.bits.remove(&reg);
        if reg > 0 && !self.wave32 {
            self.projection.bits.remove(&(reg - 1));
        }
        self.projection.words.remove(&reg);
    }

    pub(crate) fn store_projected_mask(&mut self, pair: u32, bit: u32) {
        if pair == NULL { return; }
        if pair >= 127 || (pair == EXEC - 1 && !self.wave32) {
            self.projection_failure("unsupported projected mask destination overlaps special registers");
            return;
        }
        self.clobber_projected_word(pair);
        if !self.wave32 {
            self.clobber_projected_word(pair + 1);
            self.projection.words.insert(pair + 1);
        }
        self.projection.words.insert(pair);
        self.projection.bits.insert(pair);
        let id = self.sreg(pair);
        let mut bit = bit;
        if let Some(arm) = self.arm {
            // predicated arm (r38-e1): invocations outside the arm keep their mask bit
            let t = self.b.t_u32;
            let old = self.b.load(t, id);
            bit = self.b.emit(op::SELECT, t, &[arm, bit, old]);
        }
        self.b.store(id, bit);
    }

    /// r35-b1: `v_readfirstlane_b32` at `idx` is proven wave-uniform by the projection (`wave::uniform`).
    pub(crate) fn projected_uniform_read(&self, idx: usize) -> bool {
        self.projection.plan.as_ref().is_some_and(|p| p.uniform_reads.contains(&idx))
    }

    pub(crate) fn is_projected_mask(&self, pair: u32) -> bool {
        self.projection.bits.contains(&pair)
    }

    /// SCC after a 64-bit mask op is the wave-wide "result nonzero" flag: unavailable in the lane-local model.
    pub(crate) fn mark_scc_wave_wide(&mut self) {
        self.projection.scc_unavailable = true;
    }

    /// A mask op that writes EXEC before the WQM restore, or reads EXEC inside the helper-expanded region, is not
    /// the proven shape. Returns true (and records the failure) in that case.
    pub(crate) fn wqm_hazard(&mut self, idx: usize, writes_exec: bool, reads_exec: bool) -> bool {
        let Some(w) = self.projection.plan.as_ref().and_then(|p| p.wqm) else { return false };
        // r52-v6: a read of EXEC inside the strict whole-quad region is the whole-quad EXEC, 1 in every invocation
        // (`lane_active` there); the caller substitutes it (`in_whole_region`). Only a write is a hazard.
        let _ = reads_exec;
        if writes_exec && idx < w.restore {
            self.projection_failure("mask op touches EXEC inside the fragment WQM region");
            return true;
        }
        false
    }

    /// r52-v6: strictly inside the exact/whole/exact region (after the expansion, before the restore): the title
    /// EXEC is the whole-quad mask, 1 in every Vulkan invocation of a launched quad (helpers included).
    pub(crate) fn in_whole_region(&self, idx: usize) -> bool {
        self.projection.plan.as_ref().and_then(|p| p.wqm).is_some_and(|w| (w.expand + 1..w.restore).contains(&idx))
    }

    pub(crate) fn erase_exec_skips(&self) -> bool {
        self.projection.plan.as_ref().is_some_and(|p| p.erase_exec_skips)
    }

    /// r38-e1: the projected program's branch plan (`exec::plan`).
    pub(crate) fn exec_plan(&self) -> Option<&crate::exec::ExecPlan> {
        self.projection.plan.as_ref().and_then(|p| p.exec.as_ref())
    }

    /// r388: predicate (bool id) of the predicated arm the current instruction lies in, if any.
    pub(crate) fn current_arm(&self) -> Option<u32> {
        self.arm
    }

    pub(crate) fn in_fragment_quad_loop(&self) -> bool {
        self.loop_ids.last().is_some_and(|l| l.live_var.is_some())
    }

    /// r38-e1 plan steps that precede the instruction's own lowering: arm predicate selection, predicated branch
    /// conditions, the unreachable kill-exit tail, quad re-expansion and split mask-word copies. `true` = consumed.
    fn lower_exec_plan_step(&mut self, idx: usize, i: &Inst) -> bool {
        let Some(plan) = self.exec_plan() else { return false };
        let end = plan.end;
        let arm = plan.arm_of.get(idx).copied().flatten();
        let pred = plan.preds.get(&idx).copied();
        let quad_any = plan.quad_any.contains(&idx);
        let word_copy = plan.word_copies.contains(&idx);
        let loop_def = plan.loops.get(&idx).copied();
        let break_def = plan.breaks.get(&idx).copied();
        let back_edge = plan.back_edges.get(&idx).copied();
        let back_def = back_edge.and_then(|h| plan.loops.get(&h).copied());
        let mask_test = plan.mask_tests.contains(&idx);

        let dead = plan.dead_waterfall_ops.contains(&idx);
        self.arm = None;
        if dead || idx > end {
            // the kill-exit tail past the first s_endpgm: proven equivalent to continuing (`exec::plan`)
            return true;
        }
        if let Some(a) = arm {
            let Some(&var) = self.arm_vars.get(&a) else {
                self.projection_failure(format!("predicated arm {a} reached before its branch"));
                return false;
            };
            let t = self.b.t_u32;
            let v = self.b.load(t, var);
            self.arm = Some(self.b.to_bool(v));
        }
        if mask_test {
            self.mark_scc_wave_wide();
            return true;
        }
        if let Some(ld) = loop_def {
            if ld.quad_participants && (ld.quad_convergent || !ld.always || ld.cond.is_some()) {
                self.projection_failure("quad participant loop requires a distinct unconditional back edge");
                return true;
            }
            let live_var = ld.quad_convergent.then(|| {
                let active = self.lane_active();
                let active = self.b.bool_u(active);
                let var = self.b.func_var(self.b.t_u32, None);
                self.b.store(var, active);
                var
            });
            // A quad loop must not be guarded by a per-invocation branch: excluded lanes still supply
            // coordinates to their neighbours. A normal loop keeps its original arm guard.
            let post = self.arm.filter(|_| live_var.is_none() && !ld.quad_participants).map(|a| {
                let (m, body) = (self.b.id(), self.b.id());
                self.b.selection_merge(m);
                self.b.cond_branch(a, body, m);
                self.b.label(body);
                m
            });
            let (hdr, bl, cont, merge) = (self.b.id(), self.b.id(), self.b.id(), self.b.id());
            self.b.branch(hdr);
            self.b.label(hdr);
            if let Some(var) = live_var {
                let live = self.b.load(self.b.t_u32, var);
                let live = self.b.to_bool(live);
                let any = self.b.emit(op::GROUP_NON_UNIFORM_QUAD_ANY_KHR, self.b.t_bool, &[live]);
                self.b.loop_merge(merge, cont);
                self.b.cond_branch(any, bl, merge);
            } else {
                self.b.loop_merge(merge, cont);
                self.b.branch(bl);
            }
            self.b.label(bl);
            self.loop_ids.push(LoopIds { hdr, cont, merge, post, back: ld.back, live_var, quad_participants: ld.quad_participants });
        }
        let quad_live = self.loop_ids.last().and_then(|l| l.live_var);
        if let Some(var) = quad_live {
            let live = self.b.load(self.b.t_u32, var);
            let live = self.b.to_bool(live);
            self.arm = Some(match self.arm {
                Some(arm) => self.b.emit(op::LOGICAL_AND, self.b.t_bool, &[arm, live]),
                None => live,
            });
        }
        if let Some(bd) = break_def {
            // conditional branch out of the loop: taken when its condition holds for this invocation
            let taken = self.branch_taken(bd.src, bd.jump_nz);
            if let Some(var) = quad_live {
                // The proof requires a top-level test of EXEC=0 (or an identical mask). No loop
                // exit branch is emitted here: turn off this lane before any later register write.
                let live = self.b.load(self.b.t_u32, var);
                let one = self.b.ku(1);
                let keep = self.b.bin(op::BITWISE_XOR, taken, one);
                let keep = self.b.bin(op::BITWISE_AND, live, keep);
                self.b.store(var, keep);
                return true;
            }
            let mut c = self.b.to_bool(taken);
            if self.loop_ids.last().is_some_and(|l| l.quad_participants) {
                if !matches!(bd.src, crate::exec::CondSrc::Scc) {
                    self.projection_failure("quad participant loop requires an SCC exit");
                    return true;
                }
                // PS6183 3AA4/3B6C: the parent EXECZ arm predicates writes, but must
                // not split the quad before 3ED0. Ignore SCC in excluded lanes and
                // exit the entire quad when no participant wants another iteration.
                let mut keep = self.b.not_bool(c);
                if let Some(a) = self.arm {
                    keep = self.b.emit(op::LOGICAL_AND, self.b.t_bool, &[a, keep]);
                }
                let bit = self.b.bool_u(keep);
                let any = self.quad_any(bit);
                let continuing = self.b.to_bool(any);
                c = self.b.not_bool(continuing);
            } else if let Some(a) = self.arm {
                c = self.b.emit(op::LOGICAL_AND, self.b.t_bool, &[a, c]);
            }
            let (m, brk) = (self.b.id(), self.b.id());
            let merge = self.loop_ids.last().map(|l| l.merge);
            let Some(merge) = merge else {
                self.projection_failure("loop exit outside a loop");
                return true;
            };
            self.b.selection_merge(m);
            self.b.cond_branch(c, brk, m);
            self.b.label(brk);
            self.b.branch(merge);
            self.b.label(m);
            return true;
        }
        if back_edge.is_some() {
            let Some(l) = self.loop_ids.pop() else {
                self.projection_failure("loop back edge outside a loop");
                return true;
            };
            if l.quad_participants && (l.back != idx || i.name != "s_branch" || !back_def.is_some_and(|d| d.quad_participants)) {
                self.projection_failure("quad participant loop back edge changed");
                return true;
            }
            if let Some(var) = l.live_var {
                // All quad lanes take the continue edge. Use EXEC as a sticky vote at the next
                // header, so even an unconditional RDNA back edge makes no extra empty iteration.
                let live = self.b.load(self.b.t_u32, var);
                let exec = self.mask_bit(EXEC);
                let next = self.b.bin(op::BITWISE_AND, live, exec);
                self.b.store(var, next);
                self.b.branch(l.cont);
            } else if let Some(bd) = back_def.and_then(|d| d.cond) {
                let taken = self.branch_taken(bd.src, bd.jump_nz);
                let c = self.b.to_bool(taken);
                self.b.cond_branch(c, l.cont, l.merge);
            } else {
                self.b.branch(l.cont);
            }
            let hdr = l.hdr;
            self.b.label(l.cont);
            self.b.branch(hdr);
            self.b.label(l.merge);
            if let Some(m) = l.post {
                self.b.branch(m);
                self.b.label(m);
            }
            return true;
        }
        if let Some(p) = pred {
            let one = self.b.ku(1);
            let c = match p.src {
                crate::exec::CondSrc::Mask(r) => self.mask_bit(r),
                crate::exec::CondSrc::Numeric64(r) => {
                    let z = self.mask_zero(r);
                    let nz = self.b.not_bool(z);
                    self.b.bool_u(nz)
                }
                crate::exec::CondSrc::Scc => {
                    let s = self.scc();
                    self.b.bin(op::BITWISE_AND, s, one)
                }
            };
            let then_c = if p.then_if_nonzero { c } else { self.b.bin(op::BITWISE_XOR, c, one) };
            let parent = match self.arm {
                Some(a) => self.b.bool_u(a),
                None => one,
            };
            let t = self.b.t_u32;
            let z = self.b.ku(0);
            let th = self.b.bin(op::BITWISE_AND, parent, then_c);
            let tv = self.b.func_var(t, Some(z));
            self.b.store(tv, th);
            self.arm_vars.insert(p.then_arm, tv);
            if let Some(e) = p.else_arm {
                let not_then = self.b.bin(op::BITWISE_XOR, then_c, one);
                let el = self.b.bin(op::BITWISE_AND, parent, not_then);
                let ev = self.b.func_var(t, Some(z));
                self.b.store(ev, el);
                self.arm_vars.insert(e, ev);
            }
            return true;
        }
        if quad_any {
            // s_wqm_b64 of a narrowed projected mask: this invocation's bit is the OR over its quad
            let src = i.w[0] & 255;
            let bit = self.mask_bit(src);
            let any = self.quad_any(bit);
            self.projection.scc_unavailable = true;
            self.store_projected_mask(i.sdst7(), any);
            return true;
        }
        if word_copy {
            let (src, dst) = (i.w[0] & 255, i.sdst7());
            if src % 2 == 0 && self.projection.bits.contains(&src) && dst % 2 == 0 {
                let v = self.load_s_raw(src);
                self.store_projected_mask(dst, v);
            } else if src % 2 == 1 && dst % 2 == 1 && (self.projection.bits.contains(&(src - 1)) || self.projection.words.contains(&src)) {
                // the high word of a projected mask carries no lane bit; its identity is proven in `exec::plan`
                if !self.projection.bits.contains(&(dst - 1)) {
                    self.projection.words.insert(dst);
                }
            } else {
                self.projection_failure(format!("split copy of mask word s{src} into s{dst} not matched by the lowering"));
            }
            return true;
        }
        false
    }

    /// u32 0/1: this invocation takes the conditional branch tested on `src` (nonzero-jump sense `jump_nz`).
    fn branch_taken(&mut self, src: crate::exec::CondSrc, jump_nz: bool) -> u32 {
        let one = self.b.ku(1);
        let c = match src {
            crate::exec::CondSrc::Mask(r) => self.mask_bit(r),
            crate::exec::CondSrc::Numeric64(r) => {
                let z = self.mask_zero(r);
                let nz = self.b.not_bool(z);
                self.b.bool_u(nz)
            }
            crate::exec::CondSrc::Scc => {
                let s = self.scc();
                self.b.bin(op::BITWISE_AND, s, one)
            }
        };
        if jump_nz { c } else { self.b.bin(op::BITWISE_XOR, c, one) }
    }

    /// OR of a u32 0/1 over this invocation's quad (all four quad invocations run the linear projected program).
    pub(crate) fn quad_any(&mut self, bit: u32) -> u32 {
        self.b.capability(cap::GROUP_NON_UNIFORM);
        self.b.capability(cap::GROUP_NON_UNIFORM_QUAD);
        let scope = self.b.ku(3); // Subgroup
        let t = self.b.t_u32;
        let mut acc = bit;
        for k in 0..4 {
            let ik = self.b.ku(k);
            let x = self.b.emit(op::GROUP_NON_UNIFORM_QUAD_BROADCAST, t, &[scope, bit, ik]);
            acc = self.b.bin(op::BITWISE_OR, acc, x);
        }
        acc
    }

    pub(crate) fn lower_wave_step(&mut self, idx: usize, i: &Inst) -> bool {
        if self.lower_exec_plan_step(idx, i) || crate::compute_exec::lower(self, idx, i) {
            return true;
        }
        let wqm = self.projection.plan.as_ref().and_then(|p| p.wqm);
        let extended = wqm.is_some_and(|w| w.restore == w.expand);
        if self.has_wave32_wqm() && i.name == "s_wqm_b32" && !wqm.is_some_and(|w| idx == w.expand) {
            let Some(on) = self.exec_plan().and_then(|p| p.word_wqm.get(&idx).copied()) else {
                self.projection_failure("unproven Wave32 WQM re-expansion");
                return true;
            };
            let bit = self.b.ku(u32::from(on));
            self.store_projected_mask(EXEC, bit);
            self.mark_scc_wave_wide();
        } else if extended && i.name == "s_wqm_b64" && idx != wqm.map_or(0, |w| w.expand) {
            // re-expansion of the entry EXEC (proven in `exec::prove`): every quad invocation enabled
            self.projection.scc_unavailable = true;
            let one = self.b.ku(1);
            self.store_projected_mask(i.sdst7(), one);
        } else if wqm.is_some_and(|w| idx == w.expand) {
            // Vulkan's helper invocations run the read-only region unconditionally;
            // their flags are not synthesized from subgroup ballots.
            self.projection.scc_unavailable = true;
            if wqm.is_some_and(|w| w.restore == w.expand) {
                // whole-quad EXEC for the rest of the program: every quad invocation is enabled
                let one = self.b.ku(1);
                self.store_projected_mask(EXEC, one);
            }
        } else if self.has_wave32_wqm() {
            return crate::exec::wqm32::lower(self, i);
        } else if let Some(wqm) = wqm.filter(|w| idx == w.save || idx == w.restore) {
            let (src, dst) = if idx == wqm.save { (EXEC, wqm.saved) } else { (wqm.saved, EXEC) };
            let bit = self.mask_bit(src);
            self.store_projected_mask(dst, bit);
            if self.wave32 && dst != EXEC {
                let zero = self.b.ku(0);
                self.set_s(dst + 1, zero);
            }
        } else if self.projects_wave() && !self.wave32 && i.name == "s_mov_b64"
            && self.projection.bits.contains(&(i.w[0] & 255)) {
            let src = i.w[0] & 255;
            if wqm.is_some_and(|w| (w.expand + 1..w.restore).contains(&idx)) && src == EXEC {
                self.projection_failure("unproven copy of the helper-expanded EXEC mask");
            }
            if wqm.is_some_and(|w| idx < w.restore) && i.sdst7() == EXEC {
                self.projection_failure("non-canonical write to EXEC before fragment WQM restore");
            }
            let bit = self.mask_bit(src);
            self.store_projected_mask(i.sdst7(), bit);
        } else if self.projects_wave() && !self.wave32 && crate::exec::lower(self, idx, i).unwrap_or(false) {
            // scalar mask algebra on lane bits (crate::exec)
        } else {
            return false;
        }
        true
    }

    pub(crate) fn spill(&mut self, bank: u32, slot: u32) -> u32 {
        self.load_s_raw(0x10000 + bank * 64 + slot)
    }

    /// `v_writelane` spill of SGPR `r` when it is a word of a projected mask: the private slot keeps this
    /// invocation's lane bit (or the unused high word) and remembers which word it is.
    pub(crate) fn spill_mask_word(&mut self, bank: u32, slot: u32, r: u32) -> bool {
        if !self.projects_wave() || (self.wave32 && !self.has_wave32_wqm()) {
            return false;
        }
        // r52-v6: or the EXEC walk proved the low word of a projected mask is spilled here (`ExecPlan::mask_spills`;
        // the pair's high word may hold an unrelated number meanwhile)
        let walked_lo = !self.wave32 && self.exec_plan().is_some_and(|p| p.walked && p.mask_spills.contains(&self.cur));
        let kind = if self.projection.bits.contains(&r) || walked_lo {
            SpillWord::Lo
        } else if !self.wave32 && r > 0 && r % 2 == 1 && (self.projection.bits.contains(&(r - 1)) || (self.exec_plan().is_some() && self.projection.words.contains(&r))) {
            // r38-e1: also the high word of a mask whose low half is not (yet) paired (identity proven in
            // `exec::plan`); it carries no lane bit
            SpillWord::Hi
        } else {
            return false;
        };
        let value = self.load_s_raw(r);
        self.set_spill(bank, slot, value);
        self.spill_masks.insert((bank, slot), kind);
        true
    }

    /// `v_readlane` reload into SGPR `dst`: a slot that holds a mask word re-establishes the projected pair.
    pub(crate) fn spill_read_into(&mut self, bank: u32, slot: u32, dst: u32) {
        let value = self.spill(bank, slot);
        // A THEN-only mask spill leaves the numeric value intact in
        // ELSE. Use the planner's class at this reload, not linear order.
        if self.has_wave32_wqm() && self.exec_plan().is_some_and(|p| p.walked && p.numeric_spills.contains(&self.cur)) {
            self.set_s(dst, value);
            return;
        }
        match self.spill_masks.get(&(bank, slot)).copied() {
            Some(SpillWord::Lo) if (self.has_wave32_wqm() && dst <= 105) || (dst % 2 == 0 && dst < 105) => self.store_projected_mask(dst, value),
            Some(SpillWord::Hi) if dst % 2 == 1 && self.projection.bits.contains(&(dst - 1)) => {}
            // r38-e1: high word reloaded before its low word (pair identity proven in `exec::plan`)
            Some(SpillWord::Hi) if dst % 2 == 1 && self.exec_plan().is_some() => {
                self.projection.words.insert(dst);
            }
            Some(_) => self.projection_failure("mask spill word reloaded into an unpaired register"),
            None => self.set_s(dst, value),
        }
    }

    pub(crate) fn set_spill(&mut self, bank: u32, slot: u32, value: u32) {
        self.spill_masks.remove(&(bank, slot));
        let id = self.sreg(0x10000 + bank * 64 + slot);
        self.store_wave_reg(id, value);
    }

    /// The subgroup invocation id used only to find this invocation's slot inside its quad (identity comparisons
    /// against `QuadBroadcast(lane, k)`); allowed in the projected model because the number is never observed.
    pub(crate) fn quad_probe_lane(&mut self) -> u32 {
        if let Some(l) = self.quad_probe {
            return l;
        }
        if !self.projects_wave() {
            return self.lane;
        }
        let t = self.b.t_u32;
        self.b.capability(cap::GROUP_NON_UNIFORM);
        let sl = self.builtin_var(builtin::SUBGROUP_LOCAL_INVOCATION_ID, sc::INPUT, t);
        if self.input.stage == crate::api::Stage::Pixel {
            self.b.decorate(sl, deco::FLAT, &[]);
        }
        let l = self.b.load(t, sl);
        self.quad_probe = Some(l);
        l
    }

    pub fn lane_id(&mut self) -> u32 {
        if self.projects_wave() {
            self.projection_failure("instruction observes the physical lane number");
        }
        self.lane
    }
    /// bool id: whether a uniform mask (lo, hi) is all zero (wave32 sources test the low dword only).
    pub fn mask_zero(&mut self, pair: u32) -> u32 {
        let lo = self.s(pair);
        let m = if self.wave32 {
            lo
        } else {
            let hi = self.s(pair + 1);
            self.b.bin(op::BITWISE_OR, lo, hi)
        };
        let z = self.b.ku(0);
        self.b.ucmp(op::I_EQUAL, m, z)
    }
    /// u32 0/1: this lane's bit of a uniform mask value.
    pub fn bit_of(&mut self, lo: u32, hi: u32) -> u32 {
        if self.projects_wave() {
            self.projection_failure("instruction inspects a lane-numbered mask");
        }
        let (k31, k5, k1) = (self.b.ku(31), self.b.ku(5), self.b.ku(1));
        let lane = self.lane;
        let word_sel = self.b.bin(op::SHIFT_RIGHT_LOGICAL, lane, k5);
        let c = self.b.to_bool(word_sel);
        let t = self.b.t_u32;
        let w = self.b.emit(op::SELECT, t, &[c, hi, lo]);
        let bit = self.b.bin(op::BITWISE_AND, lane, k31);
        let sh = self.b.bin(op::SHIFT_RIGHT_LOGICAL, w, bit);
        self.b.bin(op::BITWISE_AND, sh, k1)
    }
    /// u32 0/1: this lane's bit of SGPR pair `pair`.
    pub fn mask_bit(&mut self, pair: u32) -> u32 {
        if self.projects_wave() {
            // r52-v6: or the EXEC walk proved this mask op's operands projected on every path (`ExecPlan::mask_ops`)
            let walked = self.exec_plan().is_some_and(|p| p.walked && p.mask_ops.contains(&self.cur));
            if !self.projection.bits.contains(&pair) && !walked {
                self.projection_failure(format!("s{pair} is not a proven projected mask"));
            }
            return self.load_s_raw(pair);
        }
        let (lo, hi) = self.s64(pair);
        self.bit_of(lo, hi)
    }
    /// bool id: this lane's EXEC bit.
    pub fn lane_active(&mut self) -> u32 {
        if self.projection.plan.as_ref().and_then(|p| p.wqm).is_some_and(|w| (w.expand + 1..w.restore).contains(&self.cur)) {
            let one = self.b.ku(1);
            return self.b.to_bool(one);
        }
        let m = self.mask_bit(EXEC);
        let active = self.b.to_bool(m);
        match self.arm {
            Some(arm) => self.b.emit(op::LOGICAL_AND, self.b.t_bool, &[arm, active]),
            None => active,
        }
    }
    /// Wave mask (lo, hi) from a per-lane u32 0/1. Every lane contributes (callers AND with EXEC as the ISA
    /// requires). Uniform control flow only.
    pub fn ballot(&mut self, bit01: u32) -> (u32, u32) {
        if self.projects_wave() {
            self.projection_failure("direct ballot requires a packed wave mask");
        }
        match self.wave {
            WaveModel::Workgroup => self.wave_transport.as_mut().expect("transport initialized").ballot(&mut self.b, bit01),
            _ => {
                self.b.capability(cap::GROUP_NON_UNIFORM);
                self.b.capability(cap::GROUP_NON_UNIFORM_BALLOT);
                let pred = self.b.to_bool(bit01);
                let (s3, t4) = (self.b.ku(3), self.b.t_v4u);
                let v = self.b.emit(op::GROUP_NON_UNIFORM_BALLOT, t4, &[s3, pred]);
                let t = self.b.t_u32;
                let lo = self.b.emit(op::COMPOSITE_EXTRACT, t, &[v, 0]);
                let hi = if self.wave32 { self.b.ku(0) } else { self.b.emit(op::COMPOSITE_EXTRACT, t, &[v, 1]) };
                (lo, hi)
            }
        }
    }
    /// VOPC-style mask write: `pair := ballot(bit && lane_active)` (inactive lanes write 0, as the hardware does).
    pub fn set_lane_mask(&mut self, pair: u32, bit01: u32) {
        if pair == NULL { return; }
        if pair == EXEC && self.projection.plan.as_ref().and_then(|p| p.wqm).is_some_and(|w| self.cur < w.restore) {
            self.projection_failure("compare changes the exact/whole-quad mask before WQM restore");
        }
        let act = self.lane_active();
        let z = self.b.ku(0);
        let t = self.b.t_u32;
        let bit = self.b.emit(op::SELECT, t, &[act, bit01, z]);
        if self.projects_wave() {
            self.store_projected_mask(pair, bit);
            return;
        }
        let (lo, hi) = self.ballot(bit);
        self.set_s(pair, lo);
        if !self.wave32 || pair == EXEC {
            self.set_s(pair + 1, hi);
        }
    }
    /// Value of `v` in title lane `lane` (uniform u32 id) for every invocation. Uniform control flow only.
    pub fn read_lane(&mut self, v: u32, lane: u32) -> u32 {
        if self.projects_wave() {
            self.projection_failure("unproven physical lane exchange");
        }
        match self.wave {
            WaveModel::Workgroup => self.wave_transport.as_mut().expect("transport initialized").read(&mut self.b, v, lane),
            _ => {
                self.b.capability(cap::GROUP_NON_UNIFORM);
                self.b.capability(cap::GROUP_NON_UNIFORM_SHUFFLE);
                let (s3, t) = (self.b.ku(3), self.b.t_u32);
                let k = self.b.ku(if self.wave32 { 31 } else { 63 });
                let l = self.b.bin(op::BITWISE_AND, lane, k);
                self.b.emit(op::GROUP_NON_UNIFORM_SHUFFLE, t, &[s3, v, l])
            }
        }
    }
    /// `v_readfirstlane_b32`: the first EXEC lane (lane 0 when EXEC is zero).
    pub fn read_first_lane(&mut self, v: u32) -> u32 {
        let l = self.first_active_lane();
        self.read_lane(v, l)
    }
    pub fn first_active_lane(&mut self) -> u32 {
        use crate::sem::Be;
        let (lo, hi) = self.s64(EXEC);
        let cl = self.b.ctz(lo);
        let ch = self.b.ctz(hi);
        let k32 = self.b.ku(32);
        let chh = self.b.bin(op::I_ADD, ch, k32);
        let z = self.b.ku(0);
        let lo_nz = self.b.ucmp(op::I_NOT_EQUAL, lo, z);
        let hi_nz = self.b.ucmp(op::I_NOT_EQUAL, hi, z);
        let t = self.b.t_u32;
        let a = self.b.emit(op::SELECT, t, &[hi_nz, chh, z]);
        self.b.emit(op::SELECT, t, &[lo_nz, cl, a])
    }

    // ---- structure helpers -------------------------------------------------------------------------------------
    pub fn guarded(&mut self, cond: u32, f: impl FnOnce(&mut Ctx<'a>) -> Result<()>) -> Result<()> {
        let (then_l, merge_l) = (self.b.id(), self.b.id());
        self.b.selection_merge(merge_l);
        self.b.cond_branch(cond, then_l, merge_l);
        self.b.label(then_l);
        f(self)?;
        self.b.branch(merge_l);
        self.b.label(merge_l);
        Ok(())
    }
    pub fn if_active(&mut self, f: impl FnOnce(&mut Ctx<'a>) -> Result<()>) -> Result<()> {
        let a = self.lane_active();
        self.guarded(a, f)
    }
    pub fn barrier(&mut self) {
        self.b.barrier();
    }

    // ---- declarations ------------------------------------------------------------------------------------------
    /// Declare (or find) the descriptor for `source` of `kind`. `make_var` creates the module-scope variable (only
    /// called on first declaration). Returns (binding, variable id).
    pub fn descriptor(
        &mut self,
        kind: DescKind,
        source: ResourcePath,
        writable: bool,
        make_var: impl FnOnce(&mut Builder) -> u32,
    ) -> (u32, u32) {
        self.descriptor_with_detail(kind, source, writable, BindingDetail::Single, make_var)
    }

    pub fn descriptor_with_detail(
        &mut self,
        kind: DescKind,
        source: ResourcePath,
        writable: bool,
        detail: BindingDetail,
        make_var: impl FnOnce(&mut Builder) -> u32,
    ) -> (u32, u32) {
        let key = (source.key(), format!("{kind:?}:{detail:?}"));
        if let Some(&(binding, var)) = self.desc_vars.get(&key) {
            if writable {
                if let Some(d) = self.descriptors.iter_mut().find(|d| d.binding == binding) {
                    d.writable = true;
                }
            }
            return (binding, var);
        }
        let var = make_var(&mut self.b);
        let binding = self.descriptors.len() as u32;
        self.b.decorate(var, deco::DESCRIPTOR_SET, &[0]);
        self.b.decorate(var, deco::BINDING, &[binding]);
        self.descriptors.push(Descriptor { set: 0, binding, kind, source, writable, detail });
        self.desc_vars.insert(key, (binding, var));
        (binding, var)
    }
    /// Reserve a named push-constant field; returns its first dword index (deduplicated by name).
    pub fn push_field(&mut self, name: &str, dwords: u32) -> u32 {
        if let Some(f) = self.push_fields.iter().find(|f| f.name == name) {
            return f.at;
        }
        let at = self.push_dwords;
        self.push_fields.push(PushField { name: name.to_string(), at, dwords });
        self.push_dwords += dwords;
        at
    }
    /// Load push dword `at` (a constant index).
    pub fn push_dword(&mut self, at: u32) -> u32 {
        let k = self.b.ku(at);
        self.push_dword_dyn(k)
    }
    /// Load the push dword at a runtime index (u32 id).
    pub fn push_dword_dyn(&mut self, idx: u32) -> u32 {
        let (t, z) = (self.b.t_u32, self.b.ku(0));
        let pv = self.push_var;
        let p = self.b.ptr_to(sc::PUSH_CONSTANT, t, pv, &[z, idx]);
        self.b.load(t, p)
    }
    /// Interface variable at a location. `ty` is the variable's value type.
    pub fn input_var(&mut self, slot: IoSlot, ty: u32) -> u32 {
        let v = self.b.global_var(sc::INPUT, ty);
        self.b.decorate(v, deco::LOCATION, &[slot.location]);
        if slot.flat {
            self.b.decorate(v, deco::FLAT, &[]);
        }
        self.inputs.push(slot);
        v
    }
    pub fn output_var(&mut self, slot: IoSlot, ty: u32) -> u32 {
        let v = self.b.global_var(sc::OUTPUT, ty);
        self.b.decorate(v, deco::LOCATION, &[slot.location]);
        if slot.flat && self.input.stage != crate::api::Stage::Pixel {
            self.b.decorate(v, deco::FLAT, &[]);
        }
        self.outputs.push(slot);
        v
    }
    /// Builtin variable (cached by builtin and storage class).
    pub fn builtin_var(&mut self, bi: u32, storage: u32, ty: u32) -> u32 {
        if let Some(&v) = self.builtins.get(&(bi, storage)) {
            return v;
        }
        let v = self.b.global_var(storage, ty);
        self.b.decorate(v, deco::BUILTIN, &[bi]);
        if storage == sc::INPUT && self.input.stage == crate::api::Stage::Pixel && matches!(bi, builtin::SAMPLE_ID | builtin::PRIMITIVE_ID) {
            self.b.decorate(v, deco::FLAT, &[]);
        }
        self.builtins.insert((bi, storage), v);
        v
    }
    /// Workgroup `u32[]` LDS variable (sized at assembly from the stage's LDS size and `lds_reserve`).
    pub fn lds(&mut self) -> u32 {
        self.lds_used = true;
        self.lds_var
    }
    /// Make the `lds()` array a per-invocation `Private` array (`ds_*_addtid` lane slots of a non-compute stage).
    pub fn lds_make_private(&mut self) {
        self.lds_private = true;
    }
    pub fn lds_is_private(&self) -> bool {
        self.lds_private
    }
    pub fn lds_reserve(&mut self, dwords: u32) {
        self.lds_dwords = self.lds_dwords.max(dwords);
    }
    pub fn lds_dwords(&self) -> u32 {
        if self.lds_used { self.lds_dwords.max(1) } else { 0 }
    }
    /// r47-n4: workgroup-uniform OR of a bool that is uniform within each logical wave (multi-wave compute loops).
    pub(crate) fn wave_any(&mut self, cond: u32) -> u32 {
        self.wave_transport.as_mut().expect("transport initialized").any(&mut self.b, cond)
    }
    pub(crate) fn workgroup_dwords(&self) -> u32 {
        (if self.lds_private { 0 } else { self.lds_dwords() }).saturating_add(self.wave_transport.as_ref().map_or(0, Transport::scratch_dwords))
    }
    /// Request the Workgroup wave model (exact Wave64 lane semantics through workgroup memory). Only meaningful in
    /// `prepare`; refused when the model was forced to Subgroup or the stage cannot use it.
    pub fn require_workgroup_wave(&mut self, why: &str) -> Result<()> {
        if self.wave == WaveModel::Workgroup {
            return Ok(());
        }
        self.workgroup_required.push(why.to_string());
        wave64::geometry(self.input).map_err(|e| anyhow::anyhow!(
            "{}: needs exact Wave64 lane semantics ({why}); no lane-local proof and {e} (stage {:?})",
            self.input.key, self.input.stage
        ))?;
        Ok(())
    }
    /// Little-endian dword of the stage code bytes at `byte` (for `s_getpc_b64`-relative embedded constants: the
    /// program bytes are known at transform time, so such loads fold to constants).
    pub fn code_dword(&self, byte: u32) -> Option<u32> {
        let b = byte as usize;
        self.input.code.get(b..b + 4).map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    }
    /// Run `f` now, in the entry block (prepare runs after the entry state, so this is the prologue position).
    pub fn prologue(&mut self, f: impl FnOnce(&mut Ctx<'a>) -> Result<()>) -> Result<()> {
        f(self)
    }
    pub fn note(&mut self, s: impl Into<String>) {
        self.notes.push(s.into());
    }
    /// Typed refusal for instruction `idx`.
    pub fn unsupported(&self, idx: usize, why: impl Into<String>) -> anyhow::Error {
        let i = &self.prog.ins[idx];
        anyhow::Error::new(Unsupported { pc: i.pc, enc: Some(i.enc), mnemonic: i.name, reason: why.into() })
    }

    // ---- entry / finalisation (driver) -------------------------------------------------------------------------
    pub(crate) fn compute_lanes(&self) -> u32 {
        self.input.compute.as_ref().and_then(|c| c.workgroup.into_iter().try_fold(1, u32::checked_mul)).unwrap_or(0)
    }

    /// Emit the entry state: lane index, live mask, EXEC, user SGPRs, compute system SGPRs/VGPRs.
    pub(crate) fn init_entry(&mut self) -> Result<()> {
        let t = self.b.t_u32;
        let z = self.b.ku(0);
        self.scc_var = self.b.func_var(t, Some(z));
        let stage = self.input.stage;
        // Keep the exact workgroup transport for a single compute wave; it
        // also supports numeric mask observations that a projection can't.
        let exact_compute_fits = stage == crate::api::Stage::Compute && (1..=64).contains(&self.compute_lanes());
        if self.wave == WaveModel::Subgroup && !exact_compute_fits && (!self.wave32 || stage == crate::api::Stage::Pixel) {
            self.projection.plan = if self.allow_quad_loops {
                crate::wave::prove_shape_why(stage, self.wave32, self.prog, true).ok()
            } else {
                crate::wave::prove_shape(stage, self.wave32, self.prog)
            }.filter(|plan| !self.wave32 || plan.wqm.is_some());
        }
        match self.wave {
            WaveModel::Workgroup => {
                let (n, width) = wave64::geometry(self.input)?;
                let (transport, live) = Transport::init(self, n, width);
                self.lane = transport.lane();
                self.live = live;
                self.wave_transport = Some(transport);
            }
            _ if self.projects_wave() => {
                let bit = if stage == crate::api::Stage::Pixel {
                    let t = self.b.t_bool;
                    let helper = self.builtin_var(builtin::HELPER_INVOCATION, sc::INPUT, t);
                    let helper = self.b.load(t, helper);
                    let exact = self.b.not_bool(helper);
                    self.b.bool_u(exact)
                } else {
                    self.b.ku(1)
                };
                self.live = (z, z);
                self.store_projected_mask(EXEC, bit);
            }
            _ => {
                self.b.capability(cap::GROUP_NON_UNIFORM);
                let sl = self.builtin_var(builtin::SUBGROUP_LOCAL_INVOCATION_ID, sc::INPUT, t);
                if stage == crate::api::Stage::Pixel {
                    self.b.decorate(sl, deco::FLAT, &[]);
                }
                self.lane = self.b.load(t, sl);
                let one = self.b.ku(1);
                let (lo, hi) = self.ballot(one);
                self.live = (lo, hi);
            }
        }
        if !self.projects_wave() {
            let (lo, hi) = self.live;
            let ev = self.sreg(EXEC);
            self.b.store(ev, lo);
            let ev1 = self.sreg(EXEC + 1);
            let h = if self.wave32 { z } else { hi };
            self.b.store(ev1, h);
        }
        // user SGPRs from the push block
        for k in 0..u32::from(self.input.user_sgprs) {
            let x = self.push_dword(k);
            self.set_s(k, x);
        }
        if stage == crate::api::Stage::Compute {
            let c = self.input.compute.clone().unwrap_or_default();
            let tv3 = self.b.t_v3u;
            let mut sp = u32::from(self.input.user_sgprs);
            if c.workgroup_id.iter().any(|x| *x) {
                let g = self.builtin_var(builtin::WORKGROUP_ID, sc::INPUT, tv3);
                let g3 = self.b.load(tv3, g);
                for (k, on) in c.workgroup_id.iter().enumerate() {
                    if *on {
                        let x = self.b.emit(op::COMPOSITE_EXTRACT, t, &[g3, k as u32]);
                        self.set_s(sp, x);
                        sp += 1;
                    }
                }
            }
            let l = self.builtin_var(builtin::LOCAL_INVOCATION_ID, sc::INPUT, tv3);
            let l3 = self.b.load(tv3, l);
            for k in 0..u32::from(c.workitem_id_components.max(1)).min(3) {
                let x = self.b.emit(op::COMPOSITE_EXTRACT, t, &[l3, k]);
                self.set_v_unmasked(k, x);
            }
        }
        Ok(())
    }

    /// Declare the push block and LDS with their final sizes (ids were reserved at construction).
    pub(crate) fn finalize_decls(&mut self) {
        let t = self.b.t_u32;
        let n = self.push_dwords.max(1);
        let len = self.b.ku(n);
        let (arr, st) = self.push_struct_ids;
        put(&mut self.b.types, op::TYPE_ARRAY, &[arr, t, len]);
        self.b.decorate(arr, deco::ARRAY_STRIDE, &[4]);
        put(&mut self.b.types, op::TYPE_STRUCT, &[st, arr]);
        self.b.decorate(st, deco::BLOCK, &[]);
        self.b.member_decorate(st, 0, deco::OFFSET, &[0]);
        let p = self.b.ptr(sc::PUSH_CONSTANT, st);
        put(&mut self.b.types, op::VARIABLE, &[p, self.push_var, sc::PUSH_CONSTANT]);
        if self.lds_used {
            let arr = self.b.array(t, self.lds_dwords.max(1), None);
            let class = if self.lds_private { sc::PRIVATE } else { sc::WORKGROUP };
            let p = self.b.ptr(class, arr);
            put(&mut self.b.types, op::VARIABLE, &[p, self.lds_var, class]);
        }
    }

    pub fn push_dwords(&self) -> u32 {
        self.push_dwords
    }
}
