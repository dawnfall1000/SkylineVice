//! Workgroup-uniform scalar state (r47-n4).
//!
//! Every wave of a compute workgroup starts with identical user SGPRs and workgroup-id SGPRs; only VGPR-derived
//! data (VALU results, `v_readfirstlane`/`readlane`, VCC/EXEC masks, memory the lanes write) can make scalar
//! state differ between the logical waves. This forward must-analysis tracks which SGPRs and SCC hold a value
//! that is the same in every wave of the workgroup: the initial uniform SGPRs, constants, and SALU/SMEM results
//! computed only from uniform SGPRs and uniform SCC. Scalar loads are taken to read memory that is constant
//! for the dispatch (the scalar-cache contract of the title's constant tables); a loop bound loaded from
//! memory the same dispatch mutates is not recognised here and would need its own proof.
//! Anything not proven is non-uniform: unknown instructions clobber everything.
use crate::api::StageInput;
use crate::cfg::{Cfg, CondKind, Term};
use crate::decode::{Enc, Inst, Program};
use crate::regs;

#[derive(Clone, Copy, PartialEq, Eq)]
struct State {
    sgpr: u128,
    scc: bool,
}

const NEVER_UNIFORM: u128 = (1 << 126) | (1 << 127) | (1 << 124) | (1 << 125);

fn initial(input: &StageInput<'_>) -> State {
    let mut n = u32::from(input.user_sgprs);
    if let Some(c) = &input.compute {
        n += c.workgroup_id.iter().filter(|x| **x).count() as u32;
    }
    let mask = if n >= 128 { u128::MAX } else { (1u128 << n) - 1 };
    State { sgpr: mask & !NEVER_UNIFORM, scc: false }
}

fn transfer(i: &Inst, mut st: State) -> State {
    let Some(a) = regs::access(i) else {
        return State { sgpr: 0, scc: false };
    };
    let scalar = matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SMEM);
    if !scalar {
        // Vector / memory / export: whatever scalar registers it defines are lane-derived.
        st.sgpr &= !(a.swrite | (1 << 106) | (1 << 107));
        return st;
    }
    let uniform_in = a.sread & !st.sgpr == 0 && (!a.scc_read || st.scc);
    if matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK) {
        // Conditional/partial forms may leave the destination as either value: lose it unless inputs agree.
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

fn run_block(prog: &Program, cfg: &Cfg, bi: usize, mut st: State) -> State {
    let b = &cfg.blocks[bi];
    for idx in b.first..=b.last {
        st = transfer(&prog.ins[idx], st);
    }
    st
}

/// `result[b]` is true when block `b` ends in a conditional branch whose condition is workgroup-uniform
/// (SCC proven uniform at the branch). Non-conditional blocks yield false.
pub(crate) fn uniform_branches(prog: &Program, cfg: &Cfg, input: &StageInput<'_>) -> Vec<bool> {
    let n = cfg.blocks.len();
    let mut at_in: Vec<Option<State>> = vec![None; n];
    at_in[0] = Some(initial(input));
    let mut work: Vec<usize> = vec![0];
    let mut guard = 0usize;
    while let Some(b) = work.pop() {
        guard += 1;
        if guard > 64 * n + 1024 {
            return vec![false; n];
        }
        let Some(inp) = at_in[b] else { continue };
        let out = run_block(prog, cfg, b, inp);
        for &s in &cfg.blocks[b].succ {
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
    (0..n)
        .map(|b| match (cfg.blocks[b].term, at_in[b]) {
            (Term::Cond { kind: CondKind::Scc0 | CondKind::Scc1, .. }, Some(inp)) => {
                run_block(prog, cfg, b, inp).scc
            }
            _ => false,
        })
        .collect()
}
