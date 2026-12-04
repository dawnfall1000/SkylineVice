//! Admit a short final wave only if nothing can turn its unlaunched lanes on.
//! Each fact describes one SGPR word: all bits outside the corresponding half
//! of the physical mask are clear. Meet across every predecessor, including
//! backedges. This is not a proof of *which* live lanes are active.
use crate::cfg::Cfg;
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Src, src9};
use anyhow::Result;

const EXEC: u32 = 126;

fn pair(r: u32) -> u128 {
    3u128 << r
}

fn operand(raw: u32, i: &Inst, facts: u128, allowed: [u32; 2]) -> bool {
    match src9(raw, i.lit()) {
        Ok(Src::S(r)) if r < 127 && r & 1 == 0 => facts & pair(r) == pair(r),
        Ok(Src::K(a, b)) => (a & !allowed[0]) | (b & !allowed[1]) == 0,
        Ok(Src::Null) => true,
        _ => false,
    }
}

fn step(i: &Inst, facts: u128, allowed: [u32; 2]) -> Option<u128> {
    if i.name == "s_setreg_b32" {
        return None; // Conservatively reject special register writes.
    }
    let write = crate::regs::access(i)?.swrite;
    if i.name.starts_with("s_cmov") {
        // Conditionally writes a destination the register model does not kill.
        let d = (i.w[0] >> 16) & 127;
        let may = if i.name.ends_with("_b64") && d < 127 {
            pair(d)
        } else {
            1 << d
        };
        return Some(facts & !may);
    }
    let mut next = facts & !write;
    let w = i.w[0];
    let d = (w >> 16) & 127;
    let lhs = || operand(w & 255, i, facts, allowed);
    let rhs = || operand((w >> 8) & 255, i, facts, allowed);
    let exec = facts & pair(EXEC) == pair(EXEC);
    let b64 = match i.name {
        "s_mov_b64" => lhs(),
        "s_and_b64" => lhs() || rhs(),
        "s_andn2_b64" => lhs(),
        "s_cselect_b64" | "s_or_b64" | "s_xor_b64" => lhs() && rhs(),
        "s_and_saveexec_b64" => {
            if exec || lhs() {
                next |= pair(EXEC);
            }
            exec
        }
        _ => false,
    };
    if b64 && d < 127 && d & 1 == 0 {
        next |= pair(d);
    }
    // Vector compare outputs use only the EXEC of instantiated invocations.
    if i.name.starts_with("v_cmp") && matches!(i.enc, Enc::VOPC | Enc::VOP3) {
        let r = write.trailing_zeros();
        if r < 127 && r & 1 == 0 && write == pair(r) {
            next |= write;
        }
    }
    Some(next)
}

pub(super) fn validate(
    cx: &Ctx<'_>,
    cfg: &Cfg,
    tail: u32,
    zero_stripe: Option<&std::ops::Range<usize>>,
) -> Result<()> {
    let allowed = u64::MAX >> (64 - tail);
    let mask = [allowed as u32, (allowed >> 32) as u32];
    let mut edges = vec![None; cfg.blocks.len()];
    edges[0] = Some(pair(EXEC));
    let mut todo = vec![0];
    while let Some(bi) = todo.pop() {
        let b = &cfg.blocks[bi];
        let Some(mut facts) = edges[bi] else { continue };
        for idx in b.first..=b.last {
            if let Some(stripe) = zero_stripe.filter(|s| s.contains(&idx)) {
                if idx == stripe.start {
                    // The certified register-only stripe saves the original
                    // physical EXEC to VCC, then restores it from VCC.
                    facts |= pair(106);
                }
                continue;
            }
            facts = step(&cx.prog.ins[idx], facts, mask).unwrap_or_default();
            if facts & pair(EXEC) != pair(EXEC) {
                return Err(cx.unsupported(
                    idx,
                    "cannot prove EXEC excludes unlaunched lanes of the final workgroup wave",
                ));
            }
        }
        for &succ in &b.succ {
            let joined = edges[succ].map_or(facts, |old| old & facts);
            if edges[succ] != Some(joined) {
                edges[succ] = Some(joined);
                todo.push(succ);
            }
        }
    }
    Ok(())
}
