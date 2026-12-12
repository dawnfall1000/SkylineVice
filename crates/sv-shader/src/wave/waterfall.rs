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

/// PS 1-1769 +06c8. The source loop keeps EXEC intact across iterations and
/// chooses the first set bit of a separate remaining mask. Each key group
/// writes once because the key VGPR never changes. With no loop-carried
/// inputs, an invocation can execute just its own group. Convert that case
/// to the existing single-trip proof, preserving byte addresses. The caller
/// must verify every returned (head, back edge) against the final EXEC plan.
pub(crate) fn normalize_remaining(prog: &mut Program, code: &[u8]) -> anyhow::Result<Vec<(u32, u32)>> {
    let mut bytes = None;
    let mut proofs = Vec::new();
    for (h, first) in prog.ins.iter().enumerate() {
        if first.name != "s_ff1_i32_b64" {
            continue;
        }
        let Some((tail, key, saved, remaining)) = remaining_shape(prog, h) else { continue };
        let out = bytes.get_or_insert_with(|| code.to_vec());
        let head = first.pc + 4;
        let back = prog.ins[tail].pc + 4;
        let mut write = |pc: u32, word: u32| {
            out[pc as usize..pc as usize + 4].copy_from_slice(&word.to_le_bytes());
        };
        // Hoist the original EXEC save. Reuse remaining for the inner save,
        // so the planner's normal live-out check also covers this scratch pair.
        write(first.pc, 0xbe80_047e | saved << 16);
        write(head, 0x7e00_0500 | first.sdst7() << 17 | key);
        write(head + 4, crate::decode::S_NOP_0);
        let save = &prog.ins[h + 3];
        write(save.pc, 0xbe80_2400 | remaining << 16 | (save.w[0] & 255));
        write(back - 4, 0x8afe_7e00 | remaining); // exec = original & !selected
        let rel = i16::try_from((i64::from(head) - i64::from(back) - 4) / 4)?;
        write(back, 0xbf89_0000 | u32::from(rel as u16));
        write(back + 4, 0xbefe_0400 | saved);
        proofs.push((head, back));
    }
    if let Some(bytes) = bytes {
        *prog = crate::decode::decode_program_general(&bytes)?;
    }
    Ok(proofs)
}

fn remaining_shape(prog: &Program, h: usize) -> Option<(usize, u32, u32, u32)> {
    let ins = &prog.ins;
    let [first, read, cmp, save, skip] = ins.get(h..h + 5)? else { return None };
    let remaining = first.w[0] & 255;
    let lane = first.sdst7();
    let key = read.w[1] & 255;
    let matched = (cmp.w[1] >> 8) & 127;
    let saved = save.sdst7();
    let pairs = [remaining, matched, saved];
    if pairs.iter().any(|&r| r >= 104 || r % 2 != 0)
        || remaining == matched || remaining == saved || matched == saved
        || lane != 106
        || read.w[0] != 0xd760_0000 | lane || read.w[1] != (lane << 9) | 256 | key
        || cmp.w[0] != 0x7d84_00f9 | (key << 9) || cmp.w[1] != 0x0686_8000 | (matched << 8) | lane
        || save.w[0] != 0xbe80_2400 | (saved << 16) | matched
        || skip.name != "s_cbranch_execz"
    {
        return None;
    }
    let tail = prog.index_of(skip.branch_target())?;
    let [remove, restore, back] = ins.get(tail..tail + 3)? else { return None };
    if remove.w[0] != 0x8a80_0000 | remaining << 16 | matched << 8 | remaining
        || restore.w[0] != 0xbefe_0400 | saved
        || back.name != "s_cbranch_scc1" || back.branch_target() != first.pc
    {
        return None;
    }
    // Only a straight-line copy of EXEC, with no intervening change of either mask.
    let mask = 3u128 << remaining;
    let init = (0..h).rev().find(|&j| {
        access(&ins[j]).is_none_or(|a| a.swrite & (mask | (3u128 << 126)) != 0)
    })?;
    if ins[init].w[0] != 0xbe80_047e | remaining << 16
        || ins[init + 1..h].iter().any(|i| {
            !matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC)
                && !matches!(i.name, "s_mov_b64" | "s_waitcnt" | "s_bfm_b32")
        })
    {
        return None;
    }
    for i in ins {
        if matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64") {
            return None;
        }
        if i.enc == Enc::SOPP && i.name.contains("branch") && i.pc != skip.pc && i.pc != back.pc {
            let inside = |pc| ins[init].pc < pc && pc <= back.pc;
            if inside(i.pc) || inside(i.branch_target()) {
                return None;
            }
        }
    }
    // Only descriptor arithmetic and loads followed by a single sample.
    // Reject any scalar read before its first local definition if a later
    // iteration could see a different value. No alternate entries or exits.
    let body = ins.get(h + 5..tail)?;
    let (sample, setup) = body.split_last()?;
    if sample.name != "image_sample_a" || setup.iter().any(|i| !matches!(i.name,
        "s_lshl4_add_u32" | "s_or_b32" | "s_buffer_load_dword" | "s_buffer_load_dwordx8" |
        "s_mov_b32" | "s_waitcnt" | "s_lshl_b32" | "v_mov_b32"
    )) {
        return None;
    }
    let reserved = mask | 3u128 << saved | 3u128 << matched;
    let mut written = 1u128 << lane;
    let mut incoming = 0u128;
    for i in body {
        let a = access(i)?;
        if a.scc_read || (a.sread | a.swrite) & reserved != 0
            || vgpr_writes(i)?.iter().any(|&(base, len)| (base..base + len).contains(&key))
            || a.swrite & (3u128 << 126) != 0 || i.dpp_sdwa().is_some()
        {
            return None;
        }
        incoming |= a.sread & !written;
        written |= a.swrite;
        if incoming & written != 0 {
            return None;
        }
    }
    Some((tail, key, saved, remaining))
}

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
    // r49-p1: the head may target a VCC word used as a plain scalar (`v_readfirstlane_b32 vcc_lo, v15` in water
    // PS 1-6865): a numeric write of VCC_LO/VCC_HI, tracked by the planner like any SGPR
    if d >= 104 && !matches!(d, 106 | 107) {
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
            // v_cmp_eq with an SGPR-pair destination: it must feed s_and_saveexec_b64 within the next instructions,
            // directly or (r49-p1, multi-key waterfalls such as water PS 1-6860: three heads, three compares) through
            // `s_and_b64` of the key masks
            let mut tracked = vec![a.swrite.trailing_zeros()];
            for k in j + 1..(j + 9).min(prog.ins.len()) {
                let y = &prog.ins[k];
                let Some(b) = access(y) else { return false };
                let feeds = tracked.iter().any(|&m| b.reads_s(m));
                if y.name == "s_and_saveexec_b64" {
                    return feeds;
                }
                if y.name.starts_with("s_cbranch") || y.name == "s_branch" || b.swrite & (3u128 << crate::ctx::EXEC) != 0 {
                    return false;
                }
                if feeds && y.name == "s_and_b64" {
                    tracked.push(b.swrite.trailing_zeros());
                } else if tracked.iter().any(|&m| b.writes_s(m)) {
                    tracked.retain(|&m| !b.writes_s(m));
                }
            }
            return false;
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

/// r49-p1: the equality compare of a waterfall head at `idx` (see [`waterfall_read`]) when it compares exactly the
/// read scalar `sD` with the read VGPR `vS` as whole dwords, without source modifiers: `e32`/`cmpx`, `VOP3` with no
/// abs/neg/clamp, or SDWA with both selects DWORD and no sext/neg/abs. In the lane-local projection the head reads
/// the invocation's own `vS`, so this compare is identically true in every invocation that executes it (the
/// planner models its lane mask as the current EXEC).
pub(crate) fn waterfall_compare(prog: &Program, idx: usize) -> Option<usize> {
    if !waterfall_read(prog, idx) {
        return None;
    }
    let i = &prog.ins[idx];
    let v = (i.w[0] & 0x1ff) - 256;
    let d = (i.w[0] >> 17) & 127;
    let j = (idx + 1..(idx + 1 + WINDOW).min(prog.ins.len())).find(|&j| {
        let x = &prog.ins[j];
        matches!(x.name, "v_cmpx_eq_u32" | "v_cmpx_eq_i32" | "v_cmp_eq_u32" | "v_cmp_eq_i32")
            && access(x).is_some_and(|a| a.reads_s(d) && a.reads_v(v))
    })?;
    let x = &prog.ins[j];
    let plain = match x.enc {
        Enc::VOPC => match x.dpp_sdwa() {
            None => true,
            Some((249, w1)) => (w1 >> 16) & 7 == 6 && (w1 >> 24) & 7 == 6 && (w1 >> 19) & 7 == 0 && (w1 >> 27) & 7 == 0,
            Some(_) => false,
        },
        Enc::VOP3 => x.w[0] & 0x8700 == 0 && x.w[1] >> 29 == 0,
        _ => false,
    };
    // no other path may enter between the read and the compare (the compare must see the head's value)
    let entered = prog.ins.iter().any(|y| {
        (y.name.starts_with("s_cbranch") || y.name == "s_branch") && prog.index_of(y.branch_target()).is_some_and(|t| t > idx && t <= j)
    });
    (plain && !entered).then_some(j)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    const END: u32 = 0xbf81_0000;

    // PS 1-1769 +066c and +06c8..+0724, with independent preheader arithmetic omitted.
    const REMAINING: &[u32] = &[
        0xbecc_047e, 0xbeea_144c, 0xd760_006a, 0x0000_d552, 0x7d84_a4f9, 0x0686_886a,
        0xbec8_2408, 0xbf88_000e, 0x98ea_5c6a, 0x8847_5d3b, 0xf420_1a8e, 0xd400_0790,
        0xbec4_0338, 0xbec5_0339, 0xbec6_033a, 0xbf8c_c07f, 0x8f6a_856a, 0xf42c_051a,
        0xd400_0000, 0xbf8c_007f, 0xf080_0509, 0x0225_2b3f, 0x8acc_084c, 0xbefe_0448,
        0xbf85_ffe8, 0xbeea_0448, END,
    ];

    #[test]
    fn remaining_mask_keeps_saved_exec_and_uses_a_checked_single_trip() {
        let mut p = prog(REMAINING);
        let bytes = REMAINING.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>();
        assert_eq!(normalize_remaining(&mut p, &bytes).unwrap(), [(8, 92)]);
        let head = p.index_of(8).unwrap();
        let back = p.index_of(92).unwrap();
        assert_eq!(p.ins[back].branch_target(), 8);
        assert_eq!(p.ins[back + 1].w[0], 0xbefe_0448);
        assert_eq!(waterfall_compare(&p, head), p.index_of(16));
        let plan = crate::exec::plan_walk(&p, p.ins.len() - 1, None, false).unwrap();
        assert_eq!(plan.waterfall_once.get(&head), Some(&back));
        assert!(plan.waterfall_reads.contains(&head));
    }

    #[test]
    fn remaining_mask_rejects_mismatched_registers_edges_and_effects() {
        for (index, word) in [
            (0, 0xbecc_0480), // empty instead of initial EXEC
            (3, 0x0000_d352), // another lane-index source
            (4, 0x7d84_a2f9), // compare a different VGPR
            (5, 0x0680_886a), // byte select
            (6, 0xbec8_240a), // saveexec consumes another mask
            (7, 0xbf88_000d), // skip targets the sample interior
            (9, 0x8847_5d47), // loop-carried scalar input
            (9, 0x7ea4_0280), // overwrite the key
            (9, 0xbf90_0000), // sendmsg
            (22, 0x8acc_064c), // remove the wrong group
            (23, 0xbefe_044a), // restore another EXEC
            (24, 0xbf85_ffe9), // back edge skips ff1
            (25, 0xbf82_ffed), // external entry into the body
        ] {
            let mut ws = REMAINING.to_vec();
            ws[index] = word;
            assert!(remaining_shape(&prog(&ws), 1).is_none(), "{index} {word:#x}");
        }
    }

    #[test]
    fn readfirstlane_followed_by_the_equality_cmpx_is_a_waterfall_head() {
        // v_readfirstlane_b32 s13, v49; v_cmpx_eq_u32 exec, s13, v49 (1-86 @0x1334)
        assert!(waterfall_read(&prog(&[0x7e1a_0531, 0x7da4_620d, END]), 0));
        // the source VGPR changes in between: not a waterfall head
        assert!(!waterfall_read(&prog(&[0x7e1a_0531, 0x7e62_0280, 0x7da4_620d, END]), 0));
        // no compare at all
        assert!(!waterfall_read(&prog(&[0x7e1a_0531, END]), 0));
    }

    #[test]
    fn plain_equality_compare_of_a_head_is_identified() {
        // r49-p1: v_readfirstlane_b32 vcc_lo, v15; v_cmp_eq_u32 s[6:7], vcc_lo, v15 (SDWA, dword selects: 1-6865 @0x280);
        // s_and_saveexec_b64 s[42:43], s[6:7]
        let p = prog(&[0x7ed4_050f, 0x7d84_1ef9, 0x0686_866a, 0xbeaa_2406, END]);
        assert_eq!(waterfall_compare(&p, 0), Some(1));
        // a BYTE_0 select on the scalar operand does not compare the read value
        let p = prog(&[0x7ed4_050f, 0x7d84_1ef9, 0x0680_866a, 0xbeaa_2406, END]);
        assert_eq!(waterfall_compare(&p, 0), None);
    }
}
