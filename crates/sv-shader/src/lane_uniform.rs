//! Lane-uniform scalar state at one instruction (r53-g5).
//!
//! Question answered: "is SGPR `r` at instruction `idx` provably the same for every lane of the wave?". The
//! SGPRs of one wave are shared by its lanes, so only a value that VALU / `v_readfirstlane` / `v_readlane` /
//! VCC-EXEC lane masks / lane-derived memory feeds can differ between the lanes' *iterations* of a waterfall
//! loop. A scalar built from the user SGPRs, constants and SALU/SMEM results of such values is one value for the
//! whole wave (and the whole draw: scalar loads read the dispatch-constant tables, the scalar-cache contract
//! already assumed by `sgpr_uniform`). An implicit-LOD sample whose T# index is such a value needs no waterfall:
//! every lane of every quad samples the same descriptor, so the native derivative equals the console texture
//! unit's and the index is dynamically uniform.
//!
//! Same transfer function and merge rule as `sgpr_uniform` (forward must-analysis, anything unproven is
//! lane-derived), differing only in the entry state: every user SGPR is uniform, with no workgroup-id term.
//!
//! First consumer: `terrain_virtual_texture` PS 6100 at `0x318`: `s_buffer_load_dword s106, s[32:35], 0x14c`
//! -> `s_lshl_b32 s106, s106, 5` -> `s_buffer_load_dwordx8 s[0:7], s[16:19], s106`; s[32:35] comes from
//! `s_load_dwordx4 s32, s[4:5]` (user SGPRs). The waterfall loops earlier in the program also write `s106`
//! (`v_readfirstlane_b32 s106`), which is why this must be flow-sensitive.
use crate::api::StageInput;
use crate::cfg::Cfg;
use crate::decode::{Enc, Inst, Program};
use crate::regs;

#[derive(Clone, Copy, PartialEq, Eq)]
struct State {
    sgpr: u128,
    scc: bool,
}

const NEVER_UNIFORM: u128 = (1 << 126) | (1 << 127) | (1 << 124) | (1 << 125);

fn initial(input: &StageInput<'_>) -> State {
    let n = u32::from(input.user_sgprs);
    let mask = if n >= 128 { u128::MAX } else { (1u128 << n) - 1 };
    State { sgpr: mask & !NEVER_UNIFORM, scc: false }
}

fn transfer(i: &Inst, mut st: State) -> State {
    let Some(a) = regs::access(i) else {
        return State { sgpr: 0, scc: false };
    };
    // SOPP (s_waitcnt, s_nop, branches, s_endpgm ...) defines no SGPR; control flow is the CFG's business.
    if matches!(i.enc, Enc::SOPP) {
        return st;
    }
    let scalar = matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SMEM);
    if !scalar {
        st.sgpr &= !a.swrite;
        if may_write_vcc(i) {
            st.sgpr &= !((1 << 106) | (1 << 107));
        }
        return st;
    }
    let uniform_in = a.sread & !st.sgpr == 0 && (!a.scc_read || st.scc);
    if matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK) {
        let d = (i.w[0] >> 16) & 0x7f;
        if !uniform_in && d < 126 {
            st.sgpr &= !(0b11u128 << d);
        }
    }
    st.sgpr &= !a.swrite;
    if uniform_in {
        st.sgpr |= a.swrite & !NEVER_UNIFORM;
    }
    st.sgpr &= !NEVER_UNIFORM;
    if a.scc_write {
        st.scc = uniform_in;
    }
    st
}

/// Vector-class instructions that cannot define VCC implicitly. `regs::access` under-approximates `swrite`, so
/// everything not named here (VOPC, VOP3 with an SDST, carry-out/carry-in VOP2 forms, `v_readlane`, anything
/// unknown) is assumed to clobber VCC.
fn may_write_vcc(i: &Inst) -> bool {
    let n = i.name;
    match i.enc {
        Enc::MIMG | Enc::MUBUF | Enc::MTBUF | Enc::DS | Enc::EXP | Enc::FLAT | Enc::VINTRP | Enc::VOP1 => false,
        Enc::VOP2 => n.contains("_co_") || n.contains("addc") || n.contains("subb") || n.contains("cndmask_b64"),
        _ => true,
    }
}

/// True when SGPR `sgpr` read by instruction `idx` holds one value in every lane of the wave (see module docs).
/// False when unproven, unreachable, or the register is outside `0..106`.
pub(crate) fn sgpr_lane_uniform_at(prog: &Program, cfg: &Cfg, input: &StageInput<'_>, idx: usize, sgpr: u32) -> bool {
    if sgpr >= 126 {
        return false;
    }
    let n = cfg.blocks.len();
    let Some(target) = cfg.blocks.iter().position(|b| b.first <= idx && idx <= b.last) else {
        return false;
    };
    let mut at_in: Vec<Option<State>> = vec![None; n];
    if n == 0 {
        return false;
    }
    at_in[0] = Some(initial(input));
    let mut work = vec![0usize];
    let mut guard = 0usize;
    while let Some(b) = work.pop() {
        guard += 1;
        if guard > 64 * n + 1024 {
            return false;
        }
        let Some(inp) = at_in[b] else { continue };
        let mut out = inp;
        let blk = &cfg.blocks[b];
        for k in blk.first..=blk.last {
            out = transfer(&prog.ins[k], out);
        }
        for &s in &blk.succ {
            let merged = match at_in[s] {
                None => out,
                Some(old) => State { sgpr: old.sgpr & out.sgpr, scc: old.scc && out.scc },
            };
            if at_in[s] != Some(merged) {
                at_in[s] = Some(merged);
                work.push(s);
            }
        }
    }
    let Some(mut st) = at_in[target] else { return false };
    for k in cfg.blocks[target].first..idx {
        st = transfer(&prog.ins[k], st);
    }
    st.sgpr >> sgpr & 1 == 1
}
