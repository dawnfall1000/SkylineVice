//! Wave32 nested light loops. The initial counter and bitset come from
//! native subgroup reductions. Inactive lanes of the enclosing arm never
//! observe those writes. Prove agreement among the lanes that did enter.
//! The proof does not grant uniformity to the rest of the shader.
use crate::{
    decode::{Inst, Program},
    regs::access,
    wave,
};
use std::collections::BTreeSet;

#[cfg(test)]
#[path = "participants/tests.rs"]
mod tests;

#[derive(Default, Clone, PartialEq, Eq)]
struct Facts {
    scalar: u128,
    spills: BTreeSet<(u32, u32)>,
}
impl Facts {
    fn has(&self, r: u32) -> bool {
        matches!(r, 128..=192) || (r < 108 && self.scalar & (1u128 << r) != 0)
    }
    fn step(&mut self, i: &Inst, definite: bool) -> Option<()> {
        let a = access(i)?;
        if i.name.starts_with("s_cmov")
            || matches!(
                i.name,
                "s_setpc_b64" | "s_swappc_b64" | "s_rfe_b64" | "s_call_b64" | "s_trap" | "s_endpgm"
            )
        {
            return None;
        }
        // Spill slots are validated independently by wave::spill. A
        // conditional write kills the fact even if its operand was known.
        let mut dest = None;
        let x = i.w[0] & 255;
        let y = (i.w[0] >> 8) & 255;
        let sd = i.sdst7();
        match i.name {
            wave::reduce::NAME => dest = Some(x),
            "v_writelane_b32" => {
                let slot = wave::spill_slot(i, true)?;
                self.spills.remove(&slot);
                if definite && self.has(i.vop3_src_raw(0)) {
                    self.spills.insert(slot);
                }
            }
            "v_readlane_b32" if self.spills.contains(&wave::spill_slot(i, true)?) => dest = Some(x),
            "s_ff1_i32_b32" | "s_mov_b32" if self.has(x) => dest = Some(sd),
            "s_add_i32" | "s_min_u32" | "s_max_u32" | "s_or_b32" | "s_xor_b32" | "s_lshl_b32"
                if self.has(x) && self.has(y) =>
            {
                dest = Some(sd)
            }
            _ => {}
        }
        self.scalar &= !a.swrite;
        if definite
            && let Some(d) = dest
            && d < 108
            && a.writes_s(d)
        {
            self.scalar |= 1u128 << d;
        }
        Some(())
    }
}

pub(super) fn prove(p: &Program, h: usize, b: usize) -> bool {
    check(p, h, b).is_some()
}

fn check(p: &Program, h: usize, b: usize) -> Option<()> {
    let ins = &p.ins;
    if b <= h + 3
        || ins[b].name != "s_branch"
        || ins[b].branch_target() != ins[h].pc
        || !ins[h..b].iter().any(crate::wave32_dpp::is_quad)
    {
        return None;
    }
    let cmp = h + usize::from(ins[h].name == "v_readlane_b32");
    let test = &ins[cmp];
    if !matches!(test.name, "s_cmp_le_u32" | "s_cmp_lg_u32")
        || ins[cmp + 1].name != "s_cbranch_scc0"
        || ins[cmp + 1].branch_target() != ins.get(b + 1)?.pc
    {
        return None;
    }
    // Facts produced by code that can be bypassed cannot seed a
    // recurrence. Treat the entire body of each nested loop as optional.
    let mut start = h.saturating_sub(48);
    let mut optional = vec![false; b - h];
    for (j, i) in ins.iter().enumerate() {
        if !i.name.starts_with("s_cbranch") && i.name != "s_branch" {
            continue;
        }
        let t = p.index_of(i.branch_target())?;
        if j < h {
            start = start.max(j + 1)
        }
        if t <= h && j != b {
            start = start.max(t)
        }
        if j == b || j == cmp + 1 {
            continue;
        }
        if !(h..b).contains(&j) {
            if (h..=b).contains(&t) {
                return None;
            }
            continue;
        }
        if t <= cmp + 1 || t > b || t == j {
            return None;
        }
        if j < t {
            optional[j + 1 - h..t - h].fill(true)
        } else {
            optional[t - h..j - h].fill(true)
        }
    }
    if start >= h || !ins[start..h].iter().any(|i| i.name == wave::reduce::NAME) {
        return None;
    }
    let mut head = Facts::default();
    for i in &ins[start..h] {
        head.step(i, true)?
    }
    // Descend to an inductive subset. A register may be repurposed on
    // later trips. Require both the first trip and every back edge.
    for _ in 0..8 {
        let mut state = head.clone();
        for j in h..b {
            if j == cmp && !(state.has(test.w[0] & 255) && state.has((test.w[0] >> 8) & 255)) {
                return None;
            }
            state.step(&ins[j], !optional[j - h])?;
        }
        state.scalar &= head.scalar;
        state.spills.retain(|s| head.spills.contains(s));
        if state == head {
            return Some(());
        }
        head = state;
    }
    None
}
