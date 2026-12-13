//! EXEC as an invocation-local active flag (Wave64 pixel/vertex stages in the subgroup model).
//!
//! In the projected model every wave-mask SGPR pair that the title builds from per-lane values (`v_cmp*` results,
//! EXEC, `s_and_saveexec` copies, ...) is stored as ONE bit: this invocation's lane. Only lane-local effects may
//! follow. Two pieces live here:
//!
//! 1. Lowering of the scalar mask algebra (`s_and/or/andn2/orn2/nand/nor/not/mov/cselect_b64` and the `saveexec`
//!    family) as bitwise operations on that one bit. Each op is lane-wise in the ISA, so it is exact per lane. SCC
//!    after such an op is the wave-wide "result nonzero" flag and becomes unavailable (a later SCC reader is
//!    refused, never approximated).
//! 2. A proof that every erased wave-uniform skip (`s_cbranch_execz` / `s_cbranch_vccz`) is a no-op. The branch
//!    is taken only when the tested mask is zero in all 64 lanes. Erasing it is exact when the skipped region,
//!    executed with that mask zero, changes nothing observable: each vector/memory instruction is predicated by an
//!    EXEC that is implied zero, and each scalar register or mask written is either dead afterwards or provably
//!    holds the value it would have had. The implications are decided on boolean functions of per-lane atoms with
//!    a small BDD (exact, not heuristic); a node cap turns blow-up into a refusal.
//!
//! What this cannot represent is refused with the exact reason (see `prove`): `s_branch` diamonds and
//! `s_cbranch_vccnz/execnz/scc*` whose outcome depends on a wave-wide "any lane" and whose skipped arm is not a
//! no-op, and numeric reads of mask words.
use crate::ctx::{Ctx, EXEC, VCC};
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::regs::{Access, access};
use anyhow::Result;
use std::collections::{HashMap, HashSet};

mod plan;
pub(crate) use plan::{plan_after_ngg, plan_wave32, wqm32};
pub(crate) use plan::{CondSrc, ExecPlan};
pub(crate) use plan::{lane_facts, lane_facts_wave32};
pub(crate) use plan::PerInvocationScalars;

/// The lowering plan of every branch of a projected program: `prove` (all skips erased) when it holds, else the
/// structured planner of `plan` (erase / per-lane or uniform arm predication / kill exits, r38-e1). Compute stages
/// keep the erase-only proof: their wave-any branches have the exact workgroup Wave64 model instead.
/// `entry_all`: every invocation starts active (the entry EXEC bit is 1 in every invocation; not a pixel stage).
pub(crate) fn plan(prog: &Program, end: usize, wqm: Option<WqmSpan>, predicate: bool, entry_all: bool, allow_quad_loops: bool) -> Result<ExecPlan, (usize, String)> {
    match prove(prog, end, wqm) {
        Ok(()) => Ok(ExecPlan::erase_all(prog, end)),
        Err(e) if !predicate => Err(e),
        Err(_) => plan::build(prog, end, wqm, entry_all, allow_quad_loops),
    }
}

/// r47-n1: the planner walk itself (also when `prove` would erase every skip), for proofs only the walk makes
/// (uniform `v_readfirstlane_b32` reads).
pub(crate) fn plan_walk(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool) -> Result<ExecPlan, (usize, String)> {
    plan::build(prog, end, wqm, entry_all, false)
}

/// Spill banks whose ordinary reads the EXEC lane-set walk proves (`ExecPlan::covered_banks`).
pub(crate) fn spill_cover(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool, banks: &std::collections::BTreeSet<u32>) -> std::collections::BTreeSet<u32> {
    plan::cover(prog, end, wqm, entry_all, banks)
}

/// Dev trace (`exec_probe`): the planner's predicated branches and why each was not erased.
pub(crate) fn plan_trace(prog: &Program, end: usize, wqm: Option<WqmSpan>, entry_all: bool) -> Vec<String> {
    plan::build_traced(prog, end, wqm, entry_all, true, true).1
}

// ---------------------------------------------------------------------------------------------------------------
// mask algebra (shared by the lowering and the proof)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bin {
    And,
    Or,
    AndN2,
    OrN2,
    Nand,
    Nor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Save {
    And,
    OrN2,
    AndN1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Mov,
    Not,
    Bin(Bin),
    Save(Save),
    CSelect,
}

pub(crate) fn kind(name: &str) -> Option<Kind> {
    Some(match name {
        "s_mov_b64" => Kind::Mov,
        "s_not_b64" => Kind::Not,
        "s_and_b64" => Kind::Bin(Bin::And),
        "s_or_b64" => Kind::Bin(Bin::Or),
        "s_andn2_b64" => Kind::Bin(Bin::AndN2),
        "s_orn2_b64" => Kind::Bin(Bin::OrN2),
        "s_nand_b64" => Kind::Bin(Bin::Nand),
        "s_nor_b64" => Kind::Bin(Bin::Nor),
        "s_and_saveexec_b64" => Kind::Save(Save::And),
        "s_orn2_saveexec_b64" => Kind::Save(Save::OrN2),
        "s_andn1_saveexec_b64" => Kind::Save(Save::AndN1),
        "s_cselect_b64" => Kind::CSelect,
        _ => return None,
    })
}

/// Does the op write SCC with a wave-wide "nonzero" flag? (`mov`/`cselect` leave SCC alone.)
fn writes_scc(k: Kind) -> bool {
    !matches!(k, Kind::Mov | Kind::CSelect)
}

pub(crate) trait Alg {
    type V: Copy;
    fn and(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn or(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn not(&mut self, a: Self::V) -> Self::V;
    fn sel(&mut self, c: Self::V, t: Self::V, f: Self::V) -> Self::V;
}

pub(crate) struct Out<V> {
    pub dst: V,
    pub exec: Option<V>,
}

/// Lane-wise result of a mask op. `a` is source 0, `b` source 1 (cselect: the false value), `exec` the current
/// EXEC bit and `scc` the (wave-uniform) SCC for cselect.
pub(crate) fn eval<A: Alg>(al: &mut A, k: Kind, a: A::V, b: A::V, exec: A::V, scc: A::V) -> Out<A::V> {
    match k {
        Kind::Mov => Out { dst: a, exec: None },
        Kind::Not => Out { dst: al.not(a), exec: None },
        Kind::CSelect => Out { dst: al.sel(scc, a, b), exec: None },
        Kind::Bin(op) => {
            let r = match op {
                Bin::And => al.and(a, b),
                Bin::Or => al.or(a, b),
                Bin::AndN2 => {
                    let nb = al.not(b);
                    al.and(a, nb)
                }
                Bin::OrN2 => {
                    let nb = al.not(b);
                    al.or(a, nb)
                }
                Bin::Nand => {
                    let t = al.and(a, b);
                    al.not(t)
                }
                Bin::Nor => {
                    let t = al.or(a, b);
                    al.not(t)
                }
            };
            Out { dst: r, exec: None }
        }
        Kind::Save(s) => {
            let n = match s {
                Save::And => al.and(a, exec),
                Save::OrN2 => {
                    let ne = al.not(exec);
                    al.or(a, ne)
                }
                Save::AndN1 => {
                    let na = al.not(a);
                    al.and(na, exec)
                }
            };
            Out { dst: exec, exec: Some(n) }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opnd {
    Pair(u32),
    Const(bool),
}

fn opnd(raw: u32, lit: Option<u32>) -> Option<Opnd> {
    match src9(raw, lit).ok()? {
        Src::S(r) if r == VCC || r == EXEC || (r <= 104 && r % 2 == 0) => Some(Opnd::Pair(r)),
        Src::K(0, 0) => Some(Opnd::Const(false)),
        Src::K(u32::MAX, u32::MAX) => Some(Opnd::Const(true)),
        _ => None,
    }
}

/// Decoded mask op: (kind, destination pair, source 0, source 1).
pub(crate) fn decode_op(i: &Inst) -> Option<(Kind, u32, Option<Opnd>, Option<Opnd>)> {
    let k = kind(i.name)?;
    let dst = (i.w[0] >> 16) & 0x7f;
    let ok_dst = dst == VCC || dst == EXEC || (dst <= 104 && dst % 2 == 0);
    match i.enc {
        Enc::SOP1 => {
            let a = opnd(i.w[0] & 0xff, i.lit());
            (ok_dst && !matches!(k, Kind::Bin(_) | Kind::CSelect)).then_some((k, dst, a, None))
        }
        Enc::SOP2 => {
            let a = opnd(i.w[0] & 0xff, i.lit());
            let b = opnd((i.w[0] >> 8) & 0xff, i.lit());
            (ok_dst && matches!(k, Kind::Bin(_) | Kind::CSelect)).then_some((k, dst, a, b))
        }
        _ => None,
    }
}

/// A constant move/select into a pair is a mask only when the pair is later consumed as one (a `v_cndmask` /
/// `v_addc` mask operand, a mask op, EXEC/VCC) and never as a number. Shared by the lowering and the proof.
pub(crate) fn const_dst_is_mask(prog: &Program, idx: usize, dst: u32) -> bool {
    // r44-k3: EXEC is a lane mask by definition (a constant move into it is `EXEC := all/none`)
    if dst == EXEC {
        return true;
    }
    let mut mask_use = false;
    for j in idx + 1..prog.ins.len() {
        let i = &prog.ins[j];
        let Some(a) = access(i) else { return false };
        let reads = a.reads_s(dst) || a.reads_s(dst + 1);
        if reads {
            let vector = !matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SOPP | Enc::SMEM);
            if kind(i.name).is_some() || (vector && is_mask_reader(i, dst)) || matches!(i.name, "s_cbranch_vccz" | "s_cbranch_vccnz" | "s_cbranch_execz" | "s_cbranch_execnz") {
                mask_use = true;
            } else if !vector {
                return false;
            }
        }
        if a.writes_s(dst) && a.writes_s(dst + 1) {
            break;
        }
    }
    mask_use
}

fn is_mask_reader(i: &Inst, pair: u32) -> bool {
    match i.name {
        "v_cndmask_b32" | "v_addc_u32" | "v_subrev_co_ci_u32" | "v_subb_u32" | "v_subbrev_u32" | "v_addc_co_u32" | "v_subb_co_u32" => {
            if i.enc == Enc::VOP3 {
                src9(i.vop3_src_raw(2), i.lit()).is_ok_and(|s| s == Src::S(pair))
            } else {
                pair == VCC
            }
        }
        _ => false,
    }
}

/// Does this mask op belong to the projected model, given which pairs are projected at this point?
pub(crate) fn claims(prog: &Program, idx: usize, i: &Inst, projected: impl Fn(u32) -> bool) -> bool {
    let Some((k, dst, a, b)) = decode_op(i) else { return false };
    let pr = |o: Option<Opnd>| matches!(o, Some(Opnd::Pair(r)) if projected(r));
    let cst = |o: Option<Opnd>| matches!(o, Some(Opnd::Const(_)));
    match k {
        Kind::Save(_) => true,
        Kind::Mov => pr(a) || (cst(a) && const_dst_is_mask(prog, idx, dst)),
        Kind::CSelect => pr(a) || pr(b) || (cst(a) && cst(b) && const_dst_is_mask(prog, idx, dst)),
        Kind::Not | Kind::Bin(_) => pr(a) || pr(b),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// lowering

struct LaneBits<'c, 'a>(&'c mut Ctx<'a>);

impl Alg for LaneBits<'_, '_> {
    type V = u32;
    fn and(&mut self, a: u32, b: u32) -> u32 {
        self.0.b.bin(crate::builder::op::BITWISE_AND, a, b)
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        self.0.b.bin(crate::builder::op::BITWISE_OR, a, b)
    }
    fn not(&mut self, a: u32) -> u32 {
        let one = self.0.b.ku(1);
        self.0.b.bin(crate::builder::op::BITWISE_XOR, a, one)
    }
    fn sel(&mut self, c: u32, t: u32, f: u32) -> u32 {
        let c = self.0.b.to_bool(c);
        let ty = self.0.b.t_u32;
        self.0.b.emit(crate::builder::op::SELECT, ty, &[c, t, f])
    }
}

fn bit(cx: &mut Ctx<'_>, o: Option<Opnd>) -> u32 {
    match o {
        Some(Opnd::Pair(r)) => cx.mask_bit(r),
        Some(Opnd::Const(c)) => cx.b.ku(u32::from(c)),
        None => cx.b.ku(0),
    }
}

/// Lower one scalar mask op in the projected model. Returns `Ok(false)` when it is not a mask op of that model
/// (the numeric scalar lowering handles it, and refuses a numeric read of a projected word by itself).
pub(crate) fn lower(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<bool> {
    if !cx.projects_wave() || cx.wave32 {
        return Ok(false);
    }
    let Some((k, dst, a, b)) = decode_op(i) else { return Ok(false) };
    let prog = cx.prog;
    // r52-v6: a walked plan decides flow-sensitively (`ExecPlan::mask_ops`); the program-order view of projected
    // pairs may differ (a pair one arm turned into a number). A numeric op then reads its operands through
    // `Ctx::s`, which the walk's `numeric_ok` admits; a mask op whose pair the lowering does not hold as a mask
    // is refused by `mask_bit`.
    match cx.exec_plan().filter(|p| p.walked).map(|p| p.mask_ops.contains(&idx)) {
        Some(false) => return Ok(false),
        Some(true) => {}
        None => {
            if !claims(prog, idx, i, |r| cx.is_projected_mask(r)) {
                return Ok(false);
            }
        }
    }
    if cx.wqm_hazard(idx, dst == EXEC || matches!(k, Kind::Save(_)), [a, b].contains(&Some(Opnd::Pair(EXEC)))) {
        return Ok(true);
    }
    // r52-v6: inside the strict whole-quad region EXEC reads as 1 (no write reaches here: `wqm_hazard`)
    let whole = cx.in_whole_region(idx);
    let x = if whole && a == Some(Opnd::Pair(EXEC)) { cx.b.ku(1) } else { bit(cx, a) };
    let y = if whole && b == Some(Opnd::Pair(EXEC)) { cx.b.ku(1) } else { bit(cx, b) };
    // (the EXEC operand of the saveexec forms; those write EXEC and are refused inside the region above)
    let exec = cx.mask_bit(EXEC);
    let scc = if k == Kind::CSelect {
        let s = cx.scc();
        let one = cx.b.ku(1);
        cx.b.bin(crate::builder::op::BITWISE_AND, s, one)
    } else {
        cx.b.ku(0)
    };
    let out = eval(&mut LaneBits(cx), k, x, y, exec, scc);
    if let Some(e) = out.exec {
        cx.store_projected_mask(dst, out.dst);
        cx.store_projected_mask(EXEC, e);
    } else {
        cx.store_projected_mask(dst, out.dst);
    }
    if writes_scc(k) {
        cx.mark_scc_wave_wide();
    }
    Ok(true)
}

// ---------------------------------------------------------------------------------------------------------------
// BDD

const FALSE: u32 = 0;
const TRUE: u32 = 1;
const NODE_CAP: usize = 600_000;

struct Bdd {
    n: Vec<(u32, u32, u32)>,
    uniq: HashMap<(u32, u32, u32), u32>,
    memo: HashMap<(u8, u32, u32), u32>,
    vars: u32,
    blown: bool,
}

impl Bdd {
    fn new() -> Self {
        Bdd { n: vec![(u32::MAX, 0, 0), (u32::MAX, 1, 1)], uniq: HashMap::new(), memo: HashMap::new(), vars: 0, blown: false }
    }
    fn fresh(&mut self) -> u32 {
        let v = self.vars;
        self.vars += 1;
        self.mk(v, FALSE, TRUE)
    }
    fn mk(&mut self, v: u32, lo: u32, hi: u32) -> u32 {
        if lo == hi {
            return lo;
        }
        if let Some(&x) = self.uniq.get(&(v, lo, hi)) {
            return x;
        }
        if self.n.len() > NODE_CAP {
            self.blown = true;
            return FALSE;
        }
        let id = self.n.len() as u32;
        self.n.push((v, lo, hi));
        self.uniq.insert((v, lo, hi), id);
        id
    }
    fn var_of(&self, a: u32) -> u32 {
        self.n[a as usize].0
    }
    fn apply(&mut self, op: u8, a: u32, b: u32) -> u32 {
        if self.blown {
            return FALSE;
        }
        match op {
            0 => {
                if a == FALSE || b == FALSE {
                    return FALSE;
                }
                if a == TRUE || a == b {
                    return b;
                }
                if b == TRUE {
                    return a;
                }
            }
            1 => {
                if a == TRUE || b == TRUE {
                    return TRUE;
                }
                if a == FALSE || a == b {
                    return b;
                }
                if b == FALSE {
                    return a;
                }
            }
            _ => {
                if a == b {
                    return FALSE;
                }
                if a == FALSE {
                    return b;
                }
                if b == FALSE {
                    return a;
                }
            }
        }
        let key = if a <= b { (op, a, b) } else { (op, b, a) };
        if let Some(&r) = self.memo.get(&key) {
            return r;
        }
        let (va, vb) = (self.var_of(a), self.var_of(b));
        let v = va.min(vb);
        let (alo, ahi) = if va == v { (self.n[a as usize].1, self.n[a as usize].2) } else { (a, a) };
        let (blo, bhi) = if vb == v { (self.n[b as usize].1, self.n[b as usize].2) } else { (b, b) };
        let lo = self.apply(op, alo, blo);
        let hi = self.apply(op, ahi, bhi);
        let r = self.mk(v, lo, hi);
        self.memo.insert(key, r);
        r
    }
}

impl Alg for Bdd {
    type V = u32;
    fn and(&mut self, a: u32, b: u32) -> u32 {
        self.apply(0, a, b)
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        self.apply(1, a, b)
    }
    fn not(&mut self, a: u32) -> u32 {
        self.apply(2, a, TRUE)
    }
    fn sel(&mut self, c: u32, t: u32, f: u32) -> u32 {
        let a = self.and(c, t);
        let nc = self.not(c);
        let b = self.and(nc, f);
        self.or(a, b)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// proof

fn is_vector(enc: Enc) -> bool {
    !matches!(enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SOPP | Enc::SMEM)
}

fn is_cmp(name: &str) -> bool {
    name.starts_with("v_cmp")
}

#[derive(Clone)]
struct State {
    exec: u32,
    pairs: HashMap<u32, u32>,
    projected: HashSet<u32>,
    scc: u32,
    /// Scalar spill slots holding a projected mask word: (is low word, lane-bit expression).
    slots: HashMap<(u32, u32), (bool, u32)>,
    /// Value numbers of 32-bit scalar registers (copies share one), to see that a register ends a skipped
    /// region holding the value it had before it (e.g. the `m0` save/restore around an LDS access).
    sv: HashMap<u32, u32>,
    next_vn: u32,
}

fn vn(st: &mut State, r: u32) -> u32 {
    *st.sv.entry(r).or_insert(r)
}

fn vn_fresh(st: &mut State, r: u32) {
    st.next_vn += 1;
    let v = st.next_vn;
    st.sv.insert(r, v);
}

/// Where the proven WQM region lies (instruction indices), if any: `[save, restore]`.
#[derive(Clone, Copy)]
pub(crate) struct WqmSpan {
    pub save: usize,
    pub expand: usize,
    pub restore: usize,
}

fn pair_key(r: u32) -> u32 {
    if r == 107 { 106 } else if r == 127 { 126 } else { r & !1 }
}

fn pair_of(st: &mut State, bdd: &mut Bdd, r: u32) -> u32 {
    let k = pair_key(r);
    if k == EXEC {
        return st.exec;
    }
    if let Some(&v) = st.pairs.get(&k) {
        return v;
    }
    let v = bdd.fresh();
    st.pairs.insert(k, v);
    v
}

fn set_pair(st: &mut State, r: u32, v: u32) {
    let k = pair_key(r);
    if k == EXEC {
        st.exec = v;
    } else {
        st.pairs.insert(k, v);
    }
}

fn clobber(st: &mut State, bdd: &mut Bdd, r: u32) {
    vn_fresh(st, r);
    let k = pair_key(r);
    st.projected.remove(&k);
    let v = bdd.fresh();
    set_pair(st, k, v);
}

/// Pseudo-register space of the liveness sets: SGPRs 0..127, SCC = 128, spill slots (`v_writelane` scalar spill
/// lanes, private scalars in the projected model) from 129.
const SCC_BIT: usize = 128;
type Bits = [u128; 4];

fn bit_set(b: &mut Bits, r: usize) {
    b[r / 128] |= 1u128 << (r % 128);
}

fn bit_get(b: &Bits, r: usize) -> bool {
    b[r / 128] >> (r % 128) & 1 == 1
}

struct Effects {
    reads: Bits,
    writes: Bits,
}

fn effects(i: &Inst, a: Option<Access>, slots: &mut HashMap<(u32, u32), usize>, wave32: bool) -> Effects {
    let mut e = Effects { reads: [0; 4], writes: [0; 4] };
    let Some(a) = a else {
        e.reads = [u128::MAX; 4];
        return e;
    };
    e.reads[0] = a.sread;
    e.writes[0] = a.swrite;
    if a.scc_read {
        bit_set(&mut e.reads, SCC_BIT);
    }
    if a.scc_write {
        bit_set(&mut e.writes, SCC_BIT);
    }
    if let Some((bank, lane)) = crate::wave::spill_slot(i, wave32) {
        let n = slots.len();
        let id = 129 + *slots.entry((bank, lane)).or_insert(n);
        if i.name == "v_writelane_b32" {
            bit_set(&mut e.writes, id);
        } else {
            bit_set(&mut e.reads, id);
        }
    }
    e
}

/// Backward liveness over the original control-flow graph (all edges are forward). `live_in[j]` is the set of
/// registers whose value on entry to instruction `j` may still be read.
fn liveness(prog: &Program, n: usize, eff: &[Effects]) -> Vec<Bits> {
    let mut live_in: Vec<Bits> = vec![[0; 4]; n + 1];
    // r44-k3: a back edge (per-lane loop) makes the single descending pass incomplete: iterate to the fixpoint
    let backward = (0..n).any(|j| {
        let i = &prog.ins[j];
        (i.name.starts_with("s_cbranch") || i.name == "s_branch") && prog.index_of(i.branch_target()).is_some_and(|t| t <= j)
    });
    for _round in 0..if backward { 64 } else { 1 } {
    let before = live_in.clone();
    for j in (0..n).rev() {
        let i = &prog.ins[j];
        let mut out: Bits = [0; 4];
        let or = |o: &mut Bits, from: &Bits| {
            for k in 0..4 {
                o[k] |= from[k];
            }
        };
        let branch = i.name.starts_with("s_cbranch") || i.name == "s_branch";
        if i.name != "s_endpgm" && i.name != "s_branch" {
            or(&mut out, &live_in[j + 1]);
        }
        if branch {
            if let Some(t) = prog.index_of(i.branch_target()).filter(|&t| t <= n) {
                or(&mut out, &live_in[t]);
            }
        }
        let mut li = [0u128; 4];
        for k in 0..4 {
            li[k] = eff[j].reads[k] | (out[k] & !eff[j].writes[k]);
        }
        live_in[j] = li;
    }
    if live_in == before {
        break;
    }
    }
    live_in
}

/// Prove the whole program lowers in the projected model with every `s_cbranch_*` erased. `Err` carries the exact
/// reason and instruction index.
pub(crate) fn prove(prog: &Program, end: usize, wqm: Option<WqmSpan>) -> Result<(), (usize, String)> {
    let n = end + 1;
    let ins = &prog.ins[..n];
    let acc: Vec<Option<Access>> = ins.iter().map(access).collect();
    let mut slot_ids = HashMap::new();
    let eff: Vec<Effects> = ins.iter().zip(&acc).map(|(i, a)| effects(i, *a, &mut slot_ids, false)).collect();
    let live = liveness(prog, n, &eff);
    let mut bdd = Bdd::new();
    let e0 = bdd.fresh();
    let mut st = State { exec: e0, pairs: HashMap::new(), projected: HashSet::from([EXEC]), scc: bdd.fresh(), slots: HashMap::new(), sv: HashMap::new(), next_vn: 1000 };
    let mut exec_at = vec![FALSE; n];
    let mut effectful = vec![false; n];
    let mut written: Vec<u128> = vec![0; n];
    let mut scc_written = vec![false; n];
    let mut slot_written: Vec<Bits> = vec![[0; 4]; n];
    let mut snap: HashMap<usize, State> = HashMap::new();
    let targets: HashSet<usize> = ins
        .iter()
        .filter(|i| i.name.starts_with("s_cbranch"))
        .filter_map(|i| prog.index_of(i.branch_target()))
        .collect();
    let mut branches: Vec<(usize, usize, u32, Vec<u32>)> = vec![]; // (idx, target, M, regs)
    let mut branch_state: HashMap<usize, State> = HashMap::new();
    for (idx, i) in ins.iter().enumerate() {
        if targets.contains(&idx) {
            snap.insert(idx, st.clone());
        }
        exec_at[idx] = st.exec;
        if i.name.starts_with("s_cbranch") {
            let t = prog.index_of(i.branch_target()).filter(|&t| t > idx && t <= end);
            let Some(t) = t else {
                return Err((idx, format!("{} target is not a forward edge inside the program (a branch into the shader tail past the first s_endpgm skips the final export: no color write, not a no-op)", i.name)));
            };
            let m = match i.name {
                "s_cbranch_execz" => st.exec,
                "s_cbranch_vccz" => {
                    if !st.projected.contains(&VCC) {
                        return Err((idx, "s_cbranch_vccz tests VCC that is not a projected lane mask".into()));
                    }
                    pair_of(&mut st, &mut bdd, VCC)
                }
                other => {
                    return Err((idx, format!("{other}: skip taken on a nonzero mask or SCC, not provable as a no-op region")));
                }
            };
            branches.push((idx, t, m, vec![]));
            branch_state.insert(idx, st.clone());
            continue;
        }
        if i.name == "s_branch" {
            return Err((idx, "s_branch: unconditional wave-uniform jump over an arm; the skipped arm is not a no-op".into()));
        }
        let Some(a) = acc[idx] else {
            return Err((idx, format!("{}: register access not modelled", i.name)));
        };
        if i.name == "s_wqm_b64" {
            // Whole-quad expansion of the ENTRY EXEC (the exact mask saved before the first expansion): every
            // launched quad has at least one exact lane, and Vulkan runs all four invocations of it.
            let Some(w) = wqm else {
                return Err((idx, "s_wqm_b64 outside the single proven exact/whole/exact region".into()));
            };
            let src = i.w[0] & 255;
            let from_entry = if src == EXEC { st.exec == e0 } else { st.projected.contains(&pair_key(src)) && pair_of(&mut st, &mut bdd, src) == e0 };
            if !from_entry {
                return Err((idx, "s_wqm_b64 of a mask that is not the entry EXEC".into()));
            }
            if w.restore == w.expand {
                let d = i.sdst7();
                set_pair(&mut st, d, TRUE);
                st.projected.insert(pair_key(d));
                written[idx] |= 3u128 << pair_key(d);
            } else if idx == w.expand {
                let f = bdd.fresh();
                st.exec = bdd.or(st.exec, f);
                written[idx] |= 3u128 << EXEC;
            } else {
                return Err((idx, "second s_wqm_b64 in an exact/whole/exact region".into()));
            }
            scc_written[idx] = true;
            st.scc = bdd.fresh();
            continue;
        }
        if let Some((k, dst, x, y)) = decode_op(i) {
            let proj = st.projected.clone();
            if claims(prog, idx, i, |r| proj.contains(&pair_key(r))) {
                let get = |o: Option<Opnd>, st: &mut State, bdd: &mut Bdd| -> Result<u32, (usize, String)> {
                    match o {
                        Some(Opnd::Pair(r)) if st.projected.contains(&pair_key(r)) => Ok(pair_of(st, bdd, r)),
                        Some(Opnd::Pair(r)) => Err((idx, format!("{}: operand s{r} is not a proven projected mask", i.name))),
                        Some(Opnd::Const(c)) => Ok(if c { TRUE } else { FALSE }),
                        None => Ok(FALSE),
                    }
                };
                // r52-v6: strictly inside the whole-quad region EXEC is 1 in every invocation (`Ctx::in_whole_region`)
                let whole = wqm.is_some_and(|w| idx > w.expand && idx < w.restore);
                let xa = if whole && x == Some(Opnd::Pair(EXEC)) { TRUE } else { get(x, &mut st, &mut bdd)? };
                let yb = if whole && y == Some(Opnd::Pair(EXEC)) { TRUE } else { get(y, &mut st, &mut bdd)? };
                let (ex, sc) = (if whole { TRUE } else { st.exec }, st.scc);
                let out = eval(&mut bdd, k, xa, yb, ex, sc);
                set_pair(&mut st, dst, out.dst);
                st.projected.insert(pair_key(dst));
                written[idx] |= 3u128 << pair_key(dst);
                if let Some(e) = out.exec {
                    st.exec = e;
                    st.projected.insert(EXEC);
                    written[idx] |= 3u128 << EXEC;
                }
                if writes_scc(k) {
                    st.scc = bdd.fresh();
                    scc_written[idx] = true;
                }
                if let Some(w) = wqm {
                    let reads_exec = [x, y].contains(&Some(Opnd::Pair(EXEC))) && !whole;
                    if (idx > w.save && idx < w.restore && (dst == EXEC || matches!(k, Kind::Save(_)) || reads_exec))
                        || (idx < w.restore && idx != w.save && (dst == EXEC || matches!(k, Kind::Save(_))))
                    {
                        return Err((idx, "mask op touches EXEC inside the fragment WQM region".into()));
                    }
                }
                continue;
            }
        }
        // numeric (unclaimed) instruction: mask words may not be read as numbers
        if !is_vector(i.enc) && !matches!(i.enc, Enc::SOPP) {
            for r in 0..128u32 {
                if a.reads_s(r) && st.projected.contains(&pair_key(r)) {
                    return Err((idx, format!("{}: numeric read of projected wave-mask word s{r}", i.name)));
                }
            }
        }
        // writes
        let spill = matches!(i.name, "v_readlane_b32" | "v_writelane_b32") && crate::wave::spill_slot(i, false).is_some();
        if spill {
            let (bank, lane) = crate::wave::spill_slot(i, false).unwrap_or((0, 0));
            if i.name == "v_writelane_b32" {
                let src = src9(i.vop3_src_raw(0), i.lit()).ok();
                match src {
                    Some(Src::S(r)) if st.projected.contains(&pair_key(r)) && r == pair_key(r) => {
                        let v = pair_of(&mut st, &mut bdd, r);
                        st.slots.insert((bank, lane), (true, v));
                    }
                    Some(Src::S(r)) if r % 2 == 1 && st.projected.contains(&(r - 1)) => {
                        st.slots.insert((bank, lane), (false, FALSE));
                    }
                    _ => {
                        st.slots.remove(&(bank, lane));
                    }
                }
            } else {
                let dst = i.w[0] & 0xff;
                match st.slots.get(&(bank, lane)).copied() {
                    Some((true, v)) if dst % 2 == 0 && dst < 105 => {
                        set_pair(&mut st, dst, v);
                        st.projected.insert(dst);
                    }
                    Some((false, _)) if dst % 2 == 1 && st.projected.contains(&(dst - 1)) => {}
                    Some(_) => return Err((idx, "mask spill word reloaded into an unpaired register".into())),
                    None => clobber(&mut st, &mut bdd, dst),
                }
                written[idx] |= 3u128 << pair_key(dst);
            }
            slot_written[idx] = eff[idx].writes;
        } else if i.name == "v_readfirstlane_b32" && st.exec == TRUE && crate::wave::uniform_same_epoch(prog, idx).is_ok() {
            // r388: same-EXEC-epoch scalar-only slice, every invocation active: a numeric SGPR (`wave::uniform`)
            clobber(&mut st, &mut bdd, a.swrite.trailing_zeros());
            written[idx] |= a.swrite;
        } else if i.name == crate::wave::reduce::NAME {
            // r388: the synthetic wave reduction writes a numeric SGPR (`wave::reduce`), not a lane mask
            clobber(&mut st, &mut bdd, i.w[0] & 0xff);
            written[idx] |= a.swrite;
        } else if is_vector(i.enc) {
            if a.swrite != 0 {
                if matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32") {
                    return Err((idx, format!("{}: lane read into an SGPR (cross-lane exchange)", i.name)));
                }
                let r = a.swrite.trailing_zeros();
                let f = bdd.fresh();
                let m = bdd.and(st.exec, f);
                set_pair(&mut st, r, m);
                st.projected.insert(pair_key(r));
                written[idx] |= a.swrite;
            }
            if i.name.starts_with("v_cmpx") {
                let f = bdd.fresh();
                st.exec = bdd.and(st.exec, f);
                st.projected.insert(EXEC);
                written[idx] |= 3u128 << EXEC;
            }
            effectful[idx] = !is_cmp(i.name);
        } else {
            let copy = (i.name == "s_mov_b32" && i.enc == Enc::SOP1)
                .then(|| src9(i.w[0] & 0xff, i.lit()).ok())
                .flatten()
                .and_then(|s| if let Src::S(rs) = s { Some(rs) } else { None });
            let copied = copy.map(|rs| vn(&mut st, rs));
            for r in 0..128u32 {
                if a.writes_s(r) {
                    written[idx] |= 1u128 << r;
                    clobber(&mut st, &mut bdd, r);
                    if let Some(v) = copied {
                        st.sv.insert(r, v);
                    }
                }
            }
            if a.scc_write {
                st.scc = bdd.fresh();
                scc_written[idx] = true;
            }
        }
        if bdd.blown {
            return Err((idx, "mask expression BDD exceeded its node cap".into()));
        }
    }
    if let Some(w) = wqm {
        for &(b, _, _, _) in &branches {
            if b >= w.save && b <= w.restore {
                return Err((b, "erased skip inside the fragment WQM region".into()));
            }
        }
    }
    for (b, t, m, _) in branches {
        let z = bdd.not(m);
        let bs = &branch_state[&b];
        let ts = &snap[&t];
        let (mut bs_c, mut ts_c) = (bs.clone(), ts.clone());
        for j in b + 1..t {
            if ins[j].name.starts_with("s_cbranch") {
                let tj = prog.index_of(ins[j].branch_target()).unwrap_or(usize::MAX);
                if tj > t {
                    return Err((j, "nested skip leaves the enclosing skipped region".into()));
                }
            }
            if effectful[j] {
                let c = bdd.and(z, exec_at[j]);
                if c != FALSE {
                    return Err((j, format!("{}: executes under an EXEC not implied zero when the skip at {:#x} is taken", ins[j].name, ins[b].pc)));
                }
            }
        }
        let mut regs: u128 = 0;
        let mut scc_w = false;
        for j in b + 1..t {
            regs |= written[j];
            scc_w |= scc_written[j];
        }
        let mut equal: HashMap<u32, bool> = HashMap::new();
        for r in 0..128u32 {
            if regs >> r & 1 == 0 {
                continue;
            }
            let k = pair_key(r);
            let tracked = k == EXEC || k == VCC || (k < 105 && (bs.pairs.contains_key(&k) || ts.pairs.contains_key(&k)));
            if tracked {
                let same = *equal.entry(k).or_insert_with(|| {
                    let (a, bn) = if k == EXEC {
                        (bs.exec, ts.exec)
                    } else {
                        (bs.pairs.get(&k).copied().unwrap_or(FALSE), ts.pairs.get(&k).copied().unwrap_or(FALSE))
                    };
                    let d = bdd.apply(2, a, bn);
                    bdd.and(z, d) == FALSE
                });
                if same {
                    continue;
                }
                if k == EXEC {
                    return Err((b, format!("EXEC after the skipped region at {:#x} differs from the skipped value", ins[t].pc)));
                }
            }
            if vn(&mut bs_c, r) == vn(&mut ts_c, r) {
                continue;
            }
            if bit_get(&live[t], r as usize) {
                return Err((b, format!("s{r} is written inside the skip at {:#x} and read afterwards", ins[b].pc)));
            }
        }
        if scc_w && bit_get(&live[t], SCC_BIT) {
            return Err((b, format!("SCC is written inside the skip at {:#x} and read afterwards", ins[b].pc)));
        }
        for id in 129..512usize {
            let written_here = (b + 1..t).any(|j| bit_get(&slot_written[j], id));
            if written_here && bit_get(&live[t], id) {
                return Err((b, format!("a scalar spill slot is written inside the skip at {:#x} and read afterwards", ins[b].pc)));
            }
        }
        if bdd.blown {
            return Err((b, "mask expression BDD exceeded its node cap".into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn shape(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn bdd_decides_implications() {
        let mut b = Bdd::new();
        let (x, y) = (b.fresh(), b.fresh());
        let xy = b.and(x, y);
        let nxy = b.not(xy);
        let all = b.or(xy, nxy);
        assert_eq!(all, TRUE);
        let nx = b.not(x);
        assert_eq!(b.and(xy, nx), FALSE);
        // De Morgan
        let o = b.or(x, y);
        let n = b.not(o);
        let ny = b.not(y);
        assert_eq!(n, b.and(nx, ny));
    }

    #[test]
    fn eval_matches_the_isa_saveexec_forms() {
        let mut b = Bdd::new();
        let (a, e) = (b.fresh(), b.fresh());
        let z = FALSE;
        let o = eval(&mut b, Kind::Save(Save::AndN1), a, z, e, z);
        let na = b.not(a);
        assert_eq!(o.exec, Some(b.and(na, e)));
        assert_eq!(o.dst, e);
    }

    #[test]
    fn vccz_skip_over_exec_gated_region_is_erasable() {
        // s_and_b64 vcc?.. build: v_cmp_lt_f32 vcc; s_and_saveexec s[4:5], vcc (exec &= vcc); s_cbranch_vccz +1;
        // v_mov_b32 v0, 0; s_endpgm. The region executes with EXEC implied zero when vcc is zero.
        let p = shape(&[
            0x7c02_00ff, 0x3f80_0000, // v_cmp_lt_f32 vcc, 1.0, v0
            0xbe84_246a, // s_and_saveexec_b64 s[4:5], vcc
            0xbf86_0001, // s_cbranch_vccz +1
            0x7e00_0280, // v_mov_b32 v0, 0
            0xbf81_0000,
        ]);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        assert!(prove(&p, end, None).is_ok(), "{:?}", prove(&p, end, None));
    }

    #[test]
    fn unpredicated_region_after_vccz_is_refused() {
        let p = shape(&[
            0x7c02_00ff, 0x3f80_0000, // v_cmp_lt_f32 vcc, 1.0, v0
            0xbf86_0001, // s_cbranch_vccz +1
            0x7e00_0280, // v_mov_b32 v0, 0 under the unnarrowed EXEC
            0xbf81_0000,
        ]);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        assert!(prove(&p, end, None).is_err());
    }

    fn pixel(words: &[u32]) -> anyhow::Result<crate::Lowered> {
        use crate::api::Stage;
        use crate::{Options, StageInput, StageKey};
        let code = words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>();
        let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        input.shader_registers.extend([(0x1b3, 0), (0x1b4, 0)]);
        crate::lower(&input, &Options::default())
    }

    const CMP_VCC: [u32; 2] = [0x7c02_00ff, 0x3f80_0000]; // v_cmp_lt_f32 vcc, 1.0, v0
    const SAVEEXEC: u32 = 0xbe84_246a; // s_and_saveexec_b64 s[4:5], vcc
    const VCCZ_PLUS1: u32 = 0xbf86_0001;
    const MOV_V0: u32 = 0x7e00_0280;
    const END: u32 = 0xbf81_0000;

    #[test]
    fn lowers_saveexec_with_an_erased_vccz_skip() {
        let r = pixel(&[CMP_VCC[0], CMP_VCC[1], SAVEEXEC, VCCZ_PLUS1, MOV_V0, END]).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("lane-local wave projection")));
    }

    #[test]
    fn mask_algebra_on_lane_bits_then_exec_restore() {
        // s_and_saveexec_b64 s[4:5], vcc ; s_andn2_b64 s[6:7], s[4:5], vcc ; s_not_b64 s[8:9], s[6:7] ;
        // s_or_b64 exec, exec, s[8:9]
        let r = pixel(&[
            CMP_VCC[0], CMP_VCC[1], SAVEEXEC,
            0x8a86_6a04, // s_andn2_b64 s[6:7], s[4:5], vcc
            0xbe88_0806, // s_not_b64 s[8:9], s[6:7]
            0x88fe_7e08, // s_or_b64 exec, s[8:9], exec
            MOV_V0, END,
        ])
        .unwrap();
        assert!(r.notes.iter().any(|n| n.contains("lane-local wave projection")));
    }

    #[test]
    fn scc_after_a_mask_op_is_refused_not_approximated() {
        // s_and_b64 s[6:7], vcc, exec sets SCC to the wave-wide nonzero flag; s_cselect_b64 reads it.
        let err = pixel(&[
            CMP_VCC[0], CMP_VCC[1],
            0x8786_7e6a, // s_and_b64 s[6:7], vcc, exec
            0x8588_c180, // s_cselect_b64 s[8:9], -1, 0
            0x7e00_0280, END,
        ]);
        assert!(err.is_err());
    }

    #[test]
    fn numeric_read_of_a_mask_word_is_refused() {
        // s_mov_b32 s0, vcc_lo reads a projected word as a number
        let err = pixel(&[CMP_VCC[0], CMP_VCC[1], 0xbe80_036a, END]);
        assert!(err.is_err());
    }
}

