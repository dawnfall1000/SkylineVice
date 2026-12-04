//! r44-k3: `v_readfirstlane_b32` as the head of a waterfall loop (`wave::projection`, `exec::plan`).
//!
//! ```text
//! H: v_readfirstlane_b32 sD, vS          ; value of the first active lane
//!    v_cmpx_eq_u32 exec, sD, vS          ; exec := active lanes holding that value
//!    s_mov_b32 m0, sD                    ; (typical) index of a `v_movrels_b32` / descriptor word
//!    ...body...
//!    s_andn2_b64 sM, sM, exec_lo         ; remove the lanes just processed
//!    s_mov_b64 exec_lo, sM
//!    s_cbranch_scc1 H                    ; (or execnz)
//! ```
//!
//! The loop runs until every active lane has had one iteration whose EXEC held exactly the lanes with its own value of
//! `vS`: in that iteration the lane's `sD` equals its own `vS`, whichever lanes share the wave, so the loop is correct
//! for any partition of the title wave. In the lane-local projection every invocation runs the loop on its own, and
//! `sD` is its own `vS`.
//!
//! This module only recognises the *shape* of the head (static). `exec::plan` proves the rest: the instruction lies
//! inside a per-lane loop, `sD` is per-invocation afterwards (never a wave-uniform consumer's operand, except the
//! `m0` index of a `v_movrel`, which the lowering evaluates per invocation), and the loop's mask algebra is exact.
use crate::decode::{Enc, Program};
use crate::regs::access;
use crate::wave::vgpr_writes;

/// Instructions scanned after the read for the compare.
const WINDOW: usize = 12;

/// `v_readfirstlane_b32 sD, vS` at `idx` followed (before `sD` or `vS` changes) by an integer-equality compare of
/// `sD` with `vS` that narrows EXEC (`v_cmpx_eq_*`, or `v_cmp_eq_*` whose mask feeds `s_and_saveexec_b64`).
pub(crate) fn waterfall_read(prog: &Program, idx: usize) -> bool {
    let Some(i) = prog.ins.get(idx) else { return false };
    if i.name != "v_readfirstlane_b32" || i.enc != Enc::VOP1 || i.nw != 1 {
        return false;
    }
    let src = i.w[0] & 0x1ff;
    if src < 256 {
        return false;
    }
    let v = src - 256;
    let d = (i.w[0] >> 17) & 127;
    if d >= 104 {
        return false;
    }
    for j in idx + 1..(idx + 1 + WINDOW).min(prog.ins.len()) {
        let x = &prog.ins[j];
        let Some(a) = access(x) else { return false };
        let is_eq = matches!(x.name, "v_cmpx_eq_u32" | "v_cmpx_eq_i32" | "v_cmp_eq_u32" | "v_cmp_eq_i32");
        if is_eq && a.reads_s(d) && a.reads_v(v) {
            if x.name.starts_with("v_cmpx") {
                return true;
            }
            // v_cmp_eq with an SGPR-pair destination: it must feed s_and_saveexec_b64 within the next instructions
            let mask = a.swrite.trailing_zeros();
            return (j + 1..(j + 4).min(prog.ins.len())).any(|k| {
                let y = &prog.ins[k];
                y.name == "s_and_saveexec_b64" && access(y).is_some_and(|b| b.reads_s(mask))
            });
        }
        // the value must not change before the compare, and nothing else may consume sD first
        if a.writes_s(d) || a.reads_s(d) || a.swrite & (3u128 << crate::ctx::EXEC) != 0 || x.name.starts_with("s_cbranch") || x.name == "s_branch" {
            return false;
        }
        if vgpr_writes(x).is_none_or(|w| w.iter().any(|&(f, c)| (f..f + c).contains(&v))) {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    const END: u32 = 0xbf81_0000;

    #[test]
    fn readfirstlane_followed_by_the_equality_cmpx_is_a_waterfall_head() {
        // v_readfirstlane_b32 s13, v49; v_cmpx_eq_u32 exec, s13, v49 (1-86 @0x1334)
        assert!(waterfall_read(&prog(&[0x7e1a_0531, 0x7da4_620d, END]), 0));
        // the source VGPR changes in between: not a waterfall head
        assert!(!waterfall_read(&prog(&[0x7e1a_0531, 0x7e62_0280, 0x7da4_620d, END]), 0));
        // no compare at all
        assert!(!waterfall_read(&prog(&[0x7e1a_0531, END]), 0));
    }
}
