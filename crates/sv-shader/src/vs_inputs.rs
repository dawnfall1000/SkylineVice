//! Lane-exact definedness proof for the registers a native vertex invocation does not have (r43 j2).
//!
//! The NGG passthrough model (`ngg`) maps the merged-GS hardware state onto a Vulkan vertex invocation: VertexID
//! (v5) and InstanceID (v8) become builtins, user data becomes push constants, and every other system register
//! (s0..s7 merged-wave info / offsets, VCC, M0, the GS VGPRs v0..v4 and the ES user VGPRs v6/v7) must never be
//! observed. The first r31 proof only killed a VGPR when it was written while EXEC was still all lanes, so the
//! deferred_tiled light-proxy programs were refused: they build each proxy corner from VertexID in an
//! `s_and_saveexec` / `s_andn2_b64 exec` if/else and write v2/v7/s6 in each arm before reading them
//! (`vs_point_light_proxy` 0x94..0x108: v2 written at 0xc0 and read at 0xdc under the same EXEC; v7 written in
//! both arms at 0x78 / 0x100 and read at 0x164 after `s_mov_b64 exec, s4` restores the saved mask).
//!
//! This module decides those reads exactly instead of guessing values:
//! * EXEC and every 64-bit SGPR mask are symbolic per-lane predicates: truth tables over at most [`MAX_ATOMS`]
//!   atoms. An atom is an arbitrary per-lane boolean (a compare result, an unknown mask, a uniform `s_cselect`
//!   choice), so every relation between atoms is over-approximated (soundness direction: more lane assignments
//!   than the hardware can produce).
//! * For each candidate VGPR the predicate of lanes holding a program-written value; a lane-local read under EXEC
//!   `E` is accepted only when `E ⊆ defined` holds for every atom assignment. Cross-lane reads (DPP, permlane,
//!   readlane, LDS swizzles) and reads under an unknown EXEC need the register defined in every lane.
//! * Whole-wave SGPR definedness with intersection at joins.
//! * `s_cbranch_execz` taken edges (and `s_cbranch_execnz` fall edges) carry `defined |= E`: no lane satisfies `E`
//!   on that edge, so the skipped region's predicated writes are vacuous for exactly those lanes.
//! Forward data flow over the uniform CFG to a fixpoint (joins: EXEC kept only when equal, defined-lane sets
//! intersect, undefined SGPRs unite, symbolic masks kept only when equal). Atoms are memoised per
//! (instruction, operand) so the fixpoint is deterministic. Running out of atoms makes the value unknown, which
//! only rejects more.
use crate::cfg::{Cfg, CondKind, Term};
use crate::decode::{Enc, Inst, Program};
use crate::regs;
use anyhow::{Result, anyhow};
use std::collections::{BTreeMap, HashMap};

/// Atoms per truth table: 2^12 assignments = 64 words.
pub const MAX_ATOMS: usize = 12;
const WORDS: usize = (1 << MAX_ATOMS) / 64;

const EXEC: u32 = 126;
const VCC: u32 = 106;

/// The generic register model conservatively reads VDATA and never kills
/// VDST for FLAT. For ordinary dword loads these are not optional operands:
/// VDATA is unused; GLOBAL with SADDR uses one VGPR offset; the load defines
/// the exact VDST run under EXEC. Keep the conservative model for other FLAT
/// forms (stores/atomics, narrow/partial writes, LDS loads and scratch).
pub(super) fn plain_flat_load_access(i: &Inst) -> Option<regs::Access> {
    use crate::mem::model::{BufferData, FlatKind, FlatSeg, MemEnc, MemInst};
    if i.enc == Enc::FLAT
        && i.nw == 2
        && let Ok(MemInst::Flat(f)) = MemInst::decode(MemEnc::Flat, &i.w[..2])
        && matches!(f.seg, FlatSeg::Flat | FlatSeg::Global)
        && f.kind == FlatKind::Load
        && !f.lds
        && i.w[1] & (1 << 23) == 0
        && let BufferData::Dwords(n) = f.data
    {
        let address_width = if f.saddr.is_some() { 1 } else { 2 };
        let mut a = regs::Access { sread: 3 << EXEC, ..Default::default() };
        if let Some(s) = f.saddr {
            a.sread |= 3 << s;
        }
        for r in f.vaddr..f.vaddr + address_width {
            if r >= 256 { return None; }
            a.vread[(r / 128) as usize] |= 1 << (r % 128);
        }
        for r in f.vdst..f.vdst + u32::from(n) {
            if r >= 256 { return None; }
            a.vwrite[(r / 128) as usize] |= 1 << (r % 128);
        }
        return Some(a);
    }
    None
}

pub(super) fn access(i: &Inst) -> Option<regs::Access> {
    if let Some(a) = plain_flat_load_access(i) {
        return Some(a);
    }
    let mut a = regs::access(i)?;
    if i.enc == Enc::VOP1 && i.name == "v_cvt_f32_f16" && i.dpp_sdwa().is_none() {
        // 16-bit source, but this operation replaces all 32 destination bits.
        let d = (i.w[0] >> 17) & 255;
        let mask = 1 << (d % 128);
        let half = (d / 128) as usize;
        // Preserve the actual source when it aliases the destination.
        if i.w[0] & 511 != d + 256 { a.vread[half] &= !mask; }
        a.vwrite[half] |= mask;
    }
    if i.enc == Enc::VOP3P && i.op == 0x20
        && matches!(i.name, "v_fma_f32" | "v_fma_mix_f32" | "v_mad_mix_f32")
    {
        // FMA_MIX_F32 selects each input precision but not a half result.
        let d = i.w[0] & 255;
        let mask = 1 << (d % 128);
        let half = (d / 128) as usize;
        if (0..3).all(|k| i.vop3_src_raw(k) != d + 256) { a.vread[half] &= !mask; }
        a.vwrite[half] |= mask;
    }
    Some(a)
}

/// Per-lane predicate as a truth table over the atoms.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lanes(Box<[u64; WORDS]>);

impl Lanes {
    pub fn all() -> Lanes {
        Lanes(Box::new([u64::MAX; WORDS]))
    }
    pub fn none() -> Lanes {
        Lanes(Box::new([0; WORDS]))
    }
    pub fn atom(k: usize) -> Lanes {
        let mut t = [0u64; WORDS];
        for (w, x) in t.iter_mut().enumerate() {
            for b in 0..64 {
                if ((w * 64 + b) >> k) & 1 == 1 {
                    *x |= 1 << b;
                }
            }
        }
        Lanes(Box::new(t))
    }
    fn zip(&self, o: &Lanes, f: impl Fn(u64, u64) -> u64) -> Lanes {
        let mut t = [0u64; WORDS];
        for k in 0..WORDS {
            t[k] = f(self.0[k], o.0[k]);
        }
        Lanes(Box::new(t))
    }
    pub fn and(&self, o: &Lanes) -> Lanes {
        self.zip(o, |a, b| a & b)
    }
    pub fn or(&self, o: &Lanes) -> Lanes {
        self.zip(o, |a, b| a | b)
    }
    pub fn xor(&self, o: &Lanes) -> Lanes {
        self.zip(o, |a, b| a ^ b)
    }
    pub fn not(&self) -> Lanes {
        self.zip(self, |a, _| !a)
    }
    /// `self ⊆ o` for every atom assignment.
    pub fn subset(&self, o: &Lanes) -> bool {
        self.0.iter().zip(o.0.iter()).all(|(a, b)| a & !b == 0)
    }
    pub fn is_all(&self) -> bool {
        self.0.iter().all(|&a| a == u64::MAX)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct State {
    /// EXEC predicate; `None` = unknown.
    exec: Option<Lanes>,
    /// Symbolic 64-bit masks by even SGPR (VCC = 106). Absent = unknown.
    pairs: BTreeMap<u32, Lanes>,
    /// Candidate SGPRs not (yet) written by the program, whole wave.
    s_undef: u128,
    /// Candidate VGPR -> lanes holding a program-written value.
    v_def: BTreeMap<u32, Lanes>,
}

impl State {
    fn join(&self, o: &State) -> State {
        State {
            exec: match (&self.exec, &o.exec) {
                (Some(a), Some(b)) if a == b => Some(a.clone()),
                _ => None,
            },
            pairs: self.pairs.iter().filter(|(k, v)| o.pairs.get(k) == Some(v)).map(|(k, v)| (*k, v.clone())).collect(),
            s_undef: self.s_undef | o.s_undef,
            v_def: self.v_def.iter().map(|(r, l)| (*r, l.and(&o.v_def[r]))).collect(),
        }
    }
}

/// A refused read: instruction index and the register name (`s6`, `v2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndefinedRead {
    pub idx: usize,
    pub reg: String,
}

struct Atoms {
    next: usize,
    memo: HashMap<(usize, u8), Option<usize>>,
}

impl Atoms {
    /// A fresh atom per (instruction, operand slot); `None` once the budget is spent.
    fn get(&mut self, idx: usize, slot: u8) -> Option<Lanes> {
        let next = &mut self.next;
        let a = *self.memo.entry((idx, slot)).or_insert_with(|| {
            (*next < MAX_ATOMS).then(|| {
                *next += 1;
                *next - 1
            })
        });
        a.map(Lanes::atom)
    }
}

const CROSS_LANE_VALU: &[&str] = &[
    "v_readlane_b32",
    "v_writelane_b32",
    "v_permlane16_b32",
    "v_permlanex16_b32",
    "v_movrels_b32",
    "v_movreld_b32",
    "v_movrelsd_b32",
    "v_movrelsd_2_b32",
    "v_swaprel_b32",
];

/// Reads of lanes other than the executing lane (or a lane outside EXEC).
fn cross_lane(i: &Inst) -> bool {
    match i.enc {
        Enc::VOP1 | Enc::VOP2 | Enc::VOPC => {
            matches!(i.w[0] & 0x1ff, 250 | 233 | 234) || CROSS_LANE_VALU.contains(&i.name)
        }
        Enc::VOP3 | Enc::VOP3P => CROSS_LANE_VALU.contains(&i.name),
        Enc::DS => i.name.contains("swizzle") || i.name.contains("permute") || i.name.contains("addtid"),
        Enc::MUBUF | Enc::MTBUF | Enc::MIMG | Enc::FLAT | Enc::EXP | Enc::VINTRP => false,
        _ => true,
    }
}

fn is_valu(i: &Inst) -> bool {
    matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOPC | Enc::VOP3 | Enc::VOP3P)
}

/// Destination pair of a VALU compare (VCC, an SDWA/VOP3 SGPR pair) or EXEC for `v_cmpx`.
fn compare_dst(i: &Inst) -> Option<u32> {
    if !i.name.starts_with("v_cmp") {
        return None;
    }
    if i.name.starts_with("v_cmpx") {
        return Some(EXEC);
    }
    match i.enc {
        Enc::VOPC => {
            if i.w[0] & 0x1ff == 249 && (i.w[1] >> 15) & 1 == 1 {
                Some((i.w[1] >> 8) & 0x7f)
            } else {
                Some(VCC)
            }
        }
        Enc::VOP3 => Some(i.w[0] & 0xff),
        _ => None,
    }
}

/// Symbolic value of a 64-bit scalar mask operand (8-bit SALU source field).
fn mask_src(st: &mut State, atoms: &mut Atoms, idx: usize, slot: u8, raw: u32) -> Option<Lanes> {
    match raw {
        126 => st.exec.clone(),
        128 => Some(Lanes::none()),
        193 => Some(Lanes::all()), // -1
        r if r < 106 && r % 2 == 0 || r == VCC => {
            if let Some(l) = st.pairs.get(&r) {
                return Some(l.clone());
            }
            let l = atoms.get(idx, slot)?;
            st.pairs.insert(r, l.clone());
            Some(l)
        }
        _ => atoms.get(idx, slot),
    }
}

/// Mask result of a recognised 64-bit SALU op: `(dst value, new EXEC)` (`None` = not a mask op).
fn salu_mask(st: &mut State, atoms: &mut Atoms, idx: usize, i: &Inst) -> Option<(Option<Lanes>, Option<Option<Lanes>>)> {
    let w0 = i.w[0];
    let n = i.name;
    match i.enc {
        Enc::SOP1 if n.ends_with("_b64") => {
            let a = mask_src(st, atoms, idx, 0, w0 & 0xff);
            let e = st.exec.clone();
            Some(match n {
                "s_mov_b64" => (a, None),
                "s_not_b64" => (a.map(|x| x.not()), None),
                "s_and_saveexec_b64" => (e.clone(), Some(e.zip_opt(&a, |p, q| p.and(q)))),
                "s_or_saveexec_b64" => (e.clone(), Some(e.zip_opt(&a, |p, q| p.or(q)))),
                "s_xor_saveexec_b64" => (e.clone(), Some(e.zip_opt(&a, |p, q| p.xor(q)))),
                // D = EXEC; EXEC = S0 & ~EXEC (RDNA2 ISA S_ANDN2_SAVEEXEC_B64)
                "s_andn2_saveexec_b64" => (e.clone(), Some(a.zip_opt(&e, |p, q| p.and(&q.not())))),
                "s_orn2_saveexec_b64" => (e.clone(), Some(a.zip_opt(&e, |p, q| p.or(&q.not())))),
                "s_andn1_saveexec_b64" => (e.clone(), Some(e.zip_opt(&a, |p, q| q.and(&p.not())))),
                "s_andn1_wrexec_b64" => {
                    let r = e.zip_opt(&a, |p, q| q.and(&p.not()));
                    (r.clone(), Some(r))
                }
                "s_andn2_wrexec_b64" => {
                    let r = a.zip_opt(&e, |p, q| p.and(&q.not()));
                    (r.clone(), Some(r))
                }
                _ => return None,
            })
        }
        Enc::SOP2 if n.ends_with("_b64") => {
            let a = mask_src(st, atoms, idx, 0, w0 & 0xff);
            let b = mask_src(st, atoms, idx, 1, (w0 >> 8) & 0xff);
            let r = match n {
                "s_and_b64" => a.zip_opt(&b, |p, q| p.and(q)),
                "s_or_b64" => a.zip_opt(&b, |p, q| p.or(q)),
                "s_xor_b64" => a.zip_opt(&b, |p, q| p.xor(q)),
                "s_andn2_b64" => a.zip_opt(&b, |p, q| p.and(&q.not())),
                "s_orn2_b64" => a.zip_opt(&b, |p, q| p.or(&q.not())),
                "s_nand_b64" => a.zip_opt(&b, |p, q| p.and(q).not()),
                "s_nor_b64" => a.zip_opt(&b, |p, q| p.or(q).not()),
                "s_xnor_b64" => a.zip_opt(&b, |p, q| p.xor(q).not()),
                // a wave-uniform choice u between two masks: (u & a) | (~u & b)
                "s_cselect_b64" => {
                    let u = atoms.get(idx, 2);
                    match (u, a, b) {
                        (Some(u), Some(a), Some(b)) => Some(u.and(&a).or(&u.not().and(&b))),
                        _ => None,
                    }
                }
                _ => return None,
            };
            Some((r, None))
        }
        _ => None,
    }
}

trait ZipOpt {
    fn zip_opt(&self, o: &Option<Lanes>, f: impl Fn(&Lanes, &Lanes) -> Lanes) -> Option<Lanes>;
}

impl ZipOpt for Option<Lanes> {
    fn zip_opt(&self, o: &Option<Lanes>, f: impl Fn(&Lanes, &Lanes) -> Lanes) -> Option<Lanes> {
        match (self, o) {
            (Some(a), Some(b)) => Some(f(a, b)),
            _ => None,
        }
    }
}

fn check_reads(st: &State, i: &Inst, idx: usize, a: &regs::Access) -> std::result::Result<(), UndefinedRead> {
    if let Some(r) = (0..128u32).find(|&r| st.s_undef >> r & 1 == 1 && a.reads_s(r)) {
        return Err(UndefinedRead { idx, reg: format!("s{r}") });
    }
    let wide = cross_lane(i);
    for (r, def) in &st.v_def {
        if !a.reads_v(*r) {
            continue;
        }
        let ok = match (&st.exec, wide) {
            (Some(e), false) => e.subset(def),
            _ => def.is_all(),
        };
        if !ok {
            return Err(UndefinedRead { idx, reg: format!("v{r}") });
        }
    }
    Ok(())
}

fn step(st: &mut State, atoms: &mut Atoms, prog: &Program, idx: usize) -> Result<std::result::Result<(), UndefinedRead>> {
    let i = &prog.ins[idx];
    let a = access(i).ok_or_else(|| anyhow!("register model does not know {} at {:#x}", i.name, i.pc))?;
    if let Err(e) = check_reads(st, i, idx, &a) {
        return Ok(Err(e));
    }
    // vector definitions under the current EXEC
    if is_valu(i) || matches!(i.enc, Enc::MUBUF | Enc::MTBUF | Enc::MIMG | Enc::FLAT | Enc::DS | Enc::VINTRP) {
        if let Some(e) = st.exec.clone() {
            for (r, def) in st.v_def.iter_mut() {
                if a.writes_v(*r) {
                    *def = def.or(&e);
                }
            }
        }
    }
    // scalar definitions and symbolic masks
    let mask = salu_mask(st, atoms, idx, i);
    let cmp = compare_dst(i);
    let cmp_val = if cmp.is_some() { atoms.get(idx, 3).zip(st.exec.clone()).map(|(c, e)| c.and(&e)) } else { None };
    st.s_undef &= !a.swrite;
    for r in (0..128u32).step_by(2) {
        if a.swrite >> r & 3 != 0 {
            st.pairs.remove(&r);
        }
    }
    let exec_written = a.writes_s(EXEC) || a.writes_s(EXEC + 1);
    let mut new_exec: Option<Option<Lanes>> = None;
    if let Some((val, ex)) = mask {
        let d = (i.w[0] >> 16) & 0x7f;
        if d == EXEC {
            new_exec = Some(val.clone());
        } else if let Some(v) = val {
            if d % 2 == 0 && (d < 106 || d == VCC) {
                st.pairs.insert(d, v);
            }
        }
        if let Some(ex) = ex {
            new_exec = Some(ex);
        }
    } else if let Some(d) = cmp {
        if d == EXEC {
            new_exec = Some(cmp_val.clone());
        } else if let Some(v) = cmp_val {
            if d % 2 == 0 && (d < 106 || d == VCC) {
                st.pairs.insert(d, v);
            }
        }
    }
    if exec_written {
        st.exec = new_exec.unwrap_or(None);
    }
    Ok(Ok(()))
}

/// Prove that no candidate register is observed before the program defines it in every lane that reads it.
/// `start` is the first instruction after the verified prologue (inside block `start_block`); EXEC there is all
/// live lanes. Returns `Ok(Err(read))` for the first refused read in instruction order.
pub fn prove_defined(
    prog: &Program,
    cfg: &Cfg,
    start_block: usize,
    start: usize,
    dead_s: u128,
    dead_v: &[u32],
) -> Result<std::result::Result<(), UndefinedRead>> {
    let init = State {
        exec: Some(Lanes::all()),
        pairs: BTreeMap::new(),
        s_undef: dead_s,
        v_def: dead_v.iter().map(|&r| (r, Lanes::none())).collect(),
    };
    let mut atoms = Atoms { next: 0, memo: HashMap::new() };
    let n = cfg.blocks.len();
    let mut ins: Vec<Option<State>> = vec![None; n];
    ins[start_block] = Some(init);
    let mut work: Vec<usize> = vec![start_block];
    let mut first_err: Option<UndefinedRead> = None;
    let mut rounds = 0usize;
    while let Some(b) = work.pop() {
        rounds += 1;
        anyhow::ensure!(rounds < 100_000, "definedness data flow did not converge");
        let Some(mut st) = ins[b].clone() else { continue };
        let blk = &cfg.blocks[b];
        let from = if b == start_block { start.max(blk.first) } else { blk.first };
        let mut failed = false;
        for idx in from..=blk.last {
            if let Err(e) = step(&mut st, &mut atoms, prog, idx)? {
                if first_err.as_ref().is_none_or(|f| e.idx < f.idx) {
                    first_err = Some(e);
                }
                failed = true;
                break;
            }
        }
        if failed {
            continue;
        }
        let mut edges: Vec<(usize, State)> = vec![];
        match blk.term {
            Term::End => {}
            Term::Fall(t) | Term::Jump(t) => edges.push((t, st)),
            Term::Cond { kind, taken, fall } => {
                let mut empty_side = st.clone();
                if let Some(e) = &st.exec {
                    for def in empty_side.v_def.values_mut() {
                        *def = def.or(e);
                    }
                }
                match kind {
                    CondKind::Execz => {
                        edges.push((taken, empty_side));
                        edges.push((fall, st));
                    }
                    CondKind::Execnz => {
                        edges.push((taken, st));
                        edges.push((fall, empty_side));
                    }
                    _ => {
                        edges.push((taken, st.clone()));
                        edges.push((fall, st));
                    }
                }
            }
        }
        for (t, s) in edges {
            let joined = match &ins[t] {
                None => s,
                Some(old) => old.join(&s),
            };
            if ins[t].as_ref() != Some(&joined) {
                ins[t] = Some(joined);
                work.push(t);
            }
        }
    }
    Ok(match first_err {
        Some(e) => Err(e),
        None => Ok(()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_load_reads_only_encoded_address_and_defines_destination_run() {
        let code = words(&[0xdc38_8000, 0x0408_0005, 0xbf81_0000]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let a = access(&prog.ins[0]).unwrap();
        assert!(a.reads_s(8) && a.reads_s(9));
        assert!(a.reads_v(5) && !a.reads_v(6) && !a.reads_v(0));
        assert!((4..8).all(|r| a.writes_v(r)) && !a.writes_v(8));
    }

    #[test]
    fn truth_tables() {
        let a = Lanes::atom(0);
        let b = Lanes::atom(1);
        assert!(a.and(&b).subset(&a));
        assert!(!a.subset(&b));
        assert!(a.or(&a.not()).is_all());
        assert!(a.and(&a.not()).subset(&Lanes::none()));
    }

    fn words(ws: &[u32]) -> Vec<u8> {
        ws.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// v_cmp_eq_u32 vcc, 0, v5 ; s_and_saveexec_b64 s4, vcc ; s_cbranch_execz L ; v_mov_b32 v7, 1 ;
    /// L: s_andn2_b64 exec, s4, exec ; s_cbranch_execz M ; v_mov_b32 v7, 0 ; M: s_mov_b64 exec, s4 ;
    /// v_mov_b32 v1, v7 ; s_endpgm
    #[test]
    fn if_else_arms_define_every_lane() {
        let code = words(&[0x7d840a80, 0xbe84246a, 0xbf880001, 0x7e0e0281, 0x8afe7e04, 0xbf880001, 0x7e0e0280, 0xbefe0404, 0x7e020307, 0xbf810000]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let cfg = crate::cfg::build(&prog).unwrap();
        let r = prove_defined(&prog, &cfg, 0, 0, 0, &[7]).unwrap();
        assert_eq!(r, Ok(()));
        // without the else arm the read is refused
        let code = words(&[0x7d840a80, 0xbe84246a, 0xbf880001, 0x7e0e0281, 0xbefe0404, 0x7e020307, 0xbf810000]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let cfg = crate::cfg::build(&prog).unwrap();
        let r = prove_defined(&prog, &cfg, 0, 0, 0, &[7]).unwrap();
        assert_eq!(r.unwrap_err().reg, "v7");
    }
}
