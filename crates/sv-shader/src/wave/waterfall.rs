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
        let result = prog.ins[h + 1].w[0] & 255;
        write(head, 0x7e00_0500 | result << 17 | key);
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
    let result = read.w[0] & 255;
    let key = read.w[1] & 255;
    let matched = (cmp.w[1] >> 8) & 127;
    let saved = save.sdst7();
    let pairs = [remaining, matched, saved];
    if pairs.iter().any(|&r| r >= 104 || r % 2 != 0)
        || remaining == matched || remaining == saved || matched == saved
        || lane != 106
        || !matches!(result, 106 | 107)
        || read.w[0] != 0xd760_0000 | result || read.w[1] != (lane << 9) | 256 | key
        || cmp.w[0] != 0x7d84_00f9 | (key << 9) || cmp.w[1] != 0x0686_8000 | (matched << 8) | result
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
    let reserved = mask | 3u128 << saved | 3u128 << matched;
    let diamond = if result != lane {
        Some(descriptor_diamond(prog, h + 5, tail, key, reserved)?)
    } else {
        None
    };
    for i in ins {
        if matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64") {
            return None;
        }
        if i.enc == Enc::SOPP && i.name.contains("branch") && i.pc != skip.pc && i.pc != back.pc {
            let inside = |pc| ins[init].pc < pc && pc <= back.pc;
            if !diamond.is_some_and(|edges| edges.contains(&i.pc)) && (inside(i.pc) || inside(i.branch_target())) {
                return None;
            }
        }
    }
    if diamond.is_some() {
        return Some((tail, key, saved, remaining));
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

/// PS 1-1418 +0298. The first-set lane lives in VCC_LO, the selected
/// descriptor key in VCC_HI. An invariant scalar selects one of two sample
/// sequences. Only the two edges proved here may interrupt the body.
fn descriptor_diamond(prog: &Program, start: usize, tail: usize, key: u32, reserved: u128) -> Option<[u32; 2]> {
    let ins = &prog.ins;
    let branch = (start..tail).find(|&j| ins[j].name == "s_cbranch_scc0")?;
    let second = prog.index_of(ins[branch].branch_target())?;
    if second <= branch + 2 || second >= tail {
        return None;
    }
    let jump = second - 1;
    if ins[jump].name != "s_branch" || ins[jump].branch_target() != ins[tail].pc
        || ins[jump - 1].name != "image_sample_a" || ins[tail - 1].name != "image_sample_a"
    {
        return None;
    }
    // At the join, either arm could supply the last value of any SGPR.
    // A read before definition on either path must survive *all* writes.
    let mut incoming = 0u128;
    let mut writes = 0u128;
    let mut predicate = None;
    let mut defined = 1u128 << 107;
    let mut prefix = defined;
    for (j, i) in ins.iter().enumerate().take(tail).skip(start) {
        if j == branch {
            // Removing FF1 is legal only if its result has already been
            // killed. The retained definition makes exec::waterfall_once
            // check VCC_LO for liveness after the loop as well.
            if defined & (1u128 << 106) == 0 || predicate.is_none() {
                return None;
            }
            prefix = defined;
            continue;
        }
        if j == jump {
            defined = prefix;
            continue;
        }
        let a = access(i)?;
        if a.scc_read || (a.sread | a.swrite) & reserved != 0
            || a.swrite & (3u128 << 126) != 0 || i.dpp_sdwa().is_some()
            || vgpr_writes(i)?.iter().any(|&(base, len)| (base..base + len).contains(&key))
        {
            return None;
        }
        match i.name {
            "s_cmp_lg_u32" if j < branch && predicate.is_none() && i.w[0] & 255 == 128
                && ((i.w[0] >> 8) & 255) < 104 => predicate = Some(a.sread),
            "s_lshl4_add_u32" | "s_lshl_b32" | "s_buffer_load_dword" | "s_buffer_load_dwordx4"
            | "s_buffer_load_dwordx8" | "s_waitcnt" | "image_sample_a" | "v_mul_f32" => {
                if j < branch && predicate.is_some() && a.scc_write {
                    return None;
                }
            }
            _ => return None,
        }
        incoming |= a.sread & !defined;
        defined |= a.swrite;
        writes |= a.swrite;
    }
    if (incoming | predicate?) & writes != 0 {
        return None;
    }
    Some([ins[branch].pc, ins[jump].pc])
}

/// `v_readfirstlane_b32 sD, vS` at `idx` followed (before `sD` or `vS` changes) by an integer-equality compare of
/// `sD` with `vS` that narrows EXEC (`v_cmpx_eq_*`, or `v_cmp_eq_*` whose mask feeds `s_and_saveexec_b64`).
pub(crate) fn waterfall_read(prog: &Program, idx: usize) -> bool {
    if let Some(h) = compound_start(prog, idx) {
        return compound_compare(prog, h, idx, None).is_some();
    }
    waterfall_read_width(prog, idx, false)
}

fn waterfall_read_width(prog: &Program, idx: usize, wave32: bool) -> bool {
    let (save, and) = if wave32 {
        ("s_and_saveexec_b32", "s_and_b32")
    } else {
        ("s_and_saveexec_b64", "s_and_b64")
    };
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
                // A missing or interrupted read can prevent compound_start
                // from finding all four keys. Never certify the first CMPX
                // of that tuple as an independent single-key waterfall.
                if prog.ins.get(j..j + 4).is_some_and(|group| group.iter().all(|i| i.name == "v_cmpx_eq_u32")) {
                    return false;
                }
                return true;
            }
            // v_cmp_eq with an SGPR mask destination must feed a matching-width saveexec,
            // directly or (r49-p1, multi-key waterfalls such as water PS 1-6860: three heads, three compares) through
            // `s_and_b64` of the key masks
            let mut tracked = vec![a.swrite.trailing_zeros()];
            for k in j + 1..(j + 9).min(prog.ins.len()) {
                let y = &prog.ins[k];
                let Some(b) = access(y) else { return false };
                let feeds = tracked.iter().any(|&m| b.reads_s(m));
                if y.name == save {
                    return feeds;
                }
                if y.name.starts_with("s_cbranch") || y.name == "s_branch" || b.swrite & (3u128 << crate::ctx::EXEC) != 0 {
                    return false;
                }
                if feeds && y.name == and {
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
    if let Some(h) = compound_start(prog, idx) {
        return compound_compare(prog, h, idx, None);
    }
    waterfall_compare_width(prog, idx, false)
}

fn waterfall_compare_width(prog: &Program, idx: usize, wave32: bool) -> Option<usize> {
    if !waterfall_read_width(prog, idx, wave32) {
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

// Find the first read independently of the wait schedule. Even a missing
// header wait or a mixed schedule must not fall through to a single CMPX.
fn compound_start(prog: &Program, idx: usize) -> Option<usize> {
    let read = |j: usize| prog.ins.get(j).is_some_and(|i| i.name == "v_readfirstlane_b32");
    let wait = |j: usize| prog.ins.get(j).is_some_and(|i| i.name == "s_waitcnt");
    if !read(idx) { return None; }
    let mut start = idx;
    for _ in 0..3 {
        let Some(prev) = start.checked_sub(1) else { break };
        if read(prev) {
            start = prev;
        } else if wait(prev) && prev > 0 && read(prev - 1) {
            start = prev - 1;
        } else {
            break;
        }
    }
    let mut next = start;
    for _ in 0..3 {
        next += 1;
        if wait(next) { next += 1; }
        if !read(next) { return None; }
    }
    Some(start)
}

/// PS5197 2064..20B8 and PS5198 2060..20B8 wait before each read.
/// PS5111/5112 23D4..2418 wait once for all four. All four keys are read
/// under the original EXEC. Each unmodified CMPX compares its own key
/// and intersects EXEC, so the four together select precisely one tuple.
/// The Wave32 planner already has the back edge. Wave64 discovers it here.
fn compound_compare(prog: &Program, start: usize, idx: usize, back32: Option<usize>) -> Option<usize> {
    let ins = &prog.ins;
    let h = start.checked_sub(1)?;
    if ins[h].name != "s_waitcnt" { return None; }
    let stride = if ins.get(start + 1)?.name == "s_waitcnt" { 2 } else { 1 };
    let after_reads = start + 3 * stride + 1;
    let wave32 = back32.is_some();
    let back = match back32 {
        Some(b) => b,
        None => after_reads + ins.get(after_reads..)?.iter().take(32).position(|i| i.name == "s_cbranch_execnz")?,
    };
    let branch = ins.get(back)?;
    if branch.name != "s_cbranch_execnz" || prog.index_of(branch.branch_target())? != h {
        return None;
    }
    let mut keys = 0u128;
    let mut matches = [0; 4];
    for (n, expected) in matches.iter_mut().enumerate() {
        let at = start + stride * n;
        let read = ins.get(at)?;
        if read.name != "v_readfirstlane_b32" || (stride == 2 && ins[at - 1].name != "s_waitcnt") {
            return None;
        }
        let d = (read.w[0] >> 17) & 255;
        if read.enc != Enc::VOP1 || read.nw != 1 || read.w[0] & 0x100 == 0
            || (d >= 104 && !matches!(d, 106 | 107)) || keys & (1u128 << d) != 0
        {
            return None;
        }
        keys |= 1u128 << d;
        *expected = 0x7da4_0000 | ((read.w[0] & 255) << 9) | d;
    }
    let mut save_at = after_reads;
    // PS5198 2080 updates VCC independently of the four scalar keys.
    if !wave32 && ins.get(save_at)?.w[0] == 0x87ea_6a00 {
        let a = access(&ins[save_at])?;
        if (a.sread | a.swrite) & keys != 0 { return None; }
        save_at += 1;
    }
    let save = ins.get(save_at)?;
    let saved = save.sdst7();
    let (mov, remove, width) = if wave32 {
        ("s_mov_b32", "s_andn2_b32", 1u128)
    } else {
        ("s_mov_b64", "s_andn2_b64", 3u128)
    };
    if save.name != mov || save.w[0] & 255 != crate::ctx::EXEC || saved >= 108
        || (!wave32 && saved % 2 != 0) || keys & (width << saved) != 0
    {
        return None;
    }
    let first = save_at + 1;
    for (n, expected) in matches.into_iter().enumerate() {
        let cmp = ins.get(first + n)?;
        if cmp.name != "v_cmpx_eq_u32" || cmp.nw != 1 || cmp.w[0] != expected {
            return None;
        }
    }
    let protected = (width << saved) | (width << crate::ctx::EXEC);
    for i in ins.get(first + 4..back.checked_sub(1)?)? {
        if access(i)?.swrite & protected != 0 || i.name.starts_with("s_cmov")
            || i.name.starts_with("s_cbranch")
            || matches!(i.name, "s_branch" | "s_setpc_b64" | "s_swappc_b64" | "s_call_b64"
                | "s_rfe_b64" | "s_trap" | "s_endpgm")
        {
            return None;
        }
    }
    let tail = &ins[back - 1];
    if tail.name != remove || tail.sdst7() != crate::ctx::EXEC
        || tail.w[0] & 255 != saved || (tail.w[0] >> 8) & 255 != crate::ctx::EXEC
    {
        return None;
    }
    if ins.iter().any(|i| (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
        && ins[h].pc < i.branch_target() && i.branch_target() <= branch.pc)
    {
        return None;
    }
    Some(first + (idx - start) / stride)
}

/// PS5198 2080 writes VCC and SCC, but only VCC_HI survives 2098.
/// The caller must independently prove this loop single-trip before using
/// the result. Only its own back edge can be ignored. Later waterfalls and
/// conditional skips retain every successor until all three results die.
pub(crate) fn dead_waterfall_and(prog: &Program, idx: usize, back: usize) -> bool {
    use crate::ctx::VCC;
    const BOTH: u8 = 3;
    const SCC: u8 = 4;
    let Some(and) = prog.ins.get(idx) else { return false };
    let Some(branch) = prog.ins.get(back) else { return false };
    if and.enc != Enc::SOP2 || and.name != "s_and_b64" || and.sdst7() != VCC
        || back <= idx || branch.name != "s_cbranch_execnz"
        || !prog.index_of(branch.branch_target()).is_some_and(|h| h <= idx)
    {
        return false;
    }

    // At most three new live bits can reach any instruction, even on cycles.
    let mut seen = vec![0u8; prog.ins.len()];
    let mut work = vec![(idx + 1, BOTH | SCC)];
    while let Some((j, incoming)) = work.pop() {
        let Some(i) = prog.ins.get(j) else { return false };
        let mut live = incoming & !seen[j];
        if live == 0 { continue; }
        seen[j] |= live;
        if j == idx { return false; }
        if i.name == "s_endpgm" { continue; }
        let jump = i.name == "s_branch" || crate::cfg::CondKind::of(i.name).is_some();
        if (i.enc == Enc::SOPP && !jump && !matches!(i.name, "s_waitcnt" | "s_nop"))
            || matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64" | "s_rfe_b64"
                | "s_subvector_loop_begin" | "s_subvector_loop_end")
        {
            return false;
        }
        let Some(a) = access(i) else { return false };
        if ((a.sread >> VCC) as u8 & BOTH & live) != 0 || (a.scc_read && live & SCC != 0) {
            return false;
        }
        live &= !((a.swrite >> VCC) as u8 & BOTH);
        if a.scc_write { live &= !SCC; }
        if live == 0 { continue; }

        if jump && j != back {
            let Some(t) = prog.index_of(i.branch_target()) else { return false };
            work.push((t, live));
            if i.name == "s_branch" { continue; }
        }
        work.push((j + 1, live));
    }
    true
}

impl Program {
    /// PS5197 059C..05C8 uses VCC_LO for the key and VCC_HI for saved
    /// EXEC. Require the exact single-word save and removal of the same mask.
    pub(crate) fn waterfall_compare32(&self, head: usize, back: usize) -> Option<usize> {
        if let Some(h) = compound_start(self, head) {
            return compound_compare(self, h, head, Some(back));
        }
        let cmp = waterfall_compare_width(self, head, true)?;
        if cmp != head + 1 || cmp + 2 >= back {
            return None;
        }
        let mask = access(&self.ins[cmp])?.swrite.trailing_zeros();
        let save = &self.ins[cmp + 1];
        let remove = &self.ins[back - 1];
        if mask >= 108 || save.name != "s_and_saveexec_b32" || save.w[0] & 255 != mask
            || save.sdst7() == mask || save.sdst7() >= 108
            || remove.name != "s_andn2_b32" || remove.sdst7() != crate::ctx::EXEC
            || remove.w[0] & 255 != save.sdst7() || (remove.w[0] >> 8) & 255 != mask
        {
            return None;
        }
        for i in &self.ins[cmp + 2..back - 1] {
            let a = access(i)?;
            if a.writes_s(mask) || a.writes_s(save.sdst7()) || a.writes_s(crate::ctx::EXEC)
                || i.name.starts_with("s_cmov") || i.name.starts_with("s_cbranch")
                || matches!(i.name, "s_branch" | "s_trap" | "s_endpgm")
            {
                return None;
            }
        }
        Some(cmp)
    }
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

    // Synthetic diamond. VCC_LO carries the lane index, VCC_HI the key.
    // Both paths redefine s20, then sample and reconverge at word 18.
    const DIAMOND: &[u32] = &[
        0xbe80_047e, 0xbeea_1400, 0xd760_006b, 0x0000_d51f, 0x7d84_3ef9, 0x0686_886b,
        0xbed6_2408, 0xbf88_000a, 0x98ea_586b, 0xbf07_0a80, 0xbf84_0004,
        0x8f14_846b, 0xf080_0109, 0x0225_030e, 0xbf82_0003,
        0x8f14_856b, 0xf080_0109, 0x0225_030e,
        0x8a80_0800, 0xbefe_0456, 0xbf85_ffec, END,
    ];

    #[test]
    fn descriptor_arms_preserve_the_key_register_and_targets() {
        let mut p = prog(DIAMOND);
        let bytes = DIAMOND.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>();
        assert_eq!(normalize_remaining(&mut p, &bytes).unwrap(), [(8, 76)]);
        let head = p.index_of(8).unwrap();
        assert_eq!((p.ins[head].w[0] >> 17) & 255, 107);
        assert_eq!(waterfall_compare(&p, head), p.index_of(16));
        assert_eq!(p.ins[p.index_of(40).unwrap()].branch_target(), 60);
        assert_eq!(p.ins[p.index_of(56).unwrap()].branch_target(), 72);
        assert_eq!(p.ins[p.index_of(76).unwrap()].branch_target(), 8);
    }

    #[test]
    fn descriptor_arms_reject_unproven_flows() {
        for (index, word) in [
            (5, 0x0686_886a), // compares the lane index
            (8, 0x98ea_586a), // consumes FF1 before its overwrite
            (8, 0x98eb_586b), // FF1 never killed
            (9, 0xbf07_1480), // predicate depends on a written scalar
            (10, 0xbf84_0003), // wrong arm entry
            (11, 0x8f0a_846b), // first arm changes the predicate input
            (14, 0xbf82_0004), // exits past the join
            (15, 0x8f15_8514), // s20 defined on the other arm only
            (17, 0x0225_1f0e), // sample clobbers the key
            (21, 0xbf82_fff9), // external entry into second arm
        ] {
            let mut ws = DIAMOND.to_vec();
            ws[index] = word;
            assert!(remaining_shape(&prog(&ws), 1).is_none(), "{index} {word:#x}");
        }
    }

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
    fn dead_and_follows_both_arms_and_later_waterfall_backedges() {
        let words = [
            0xbf8c_3f73, 0x87ea_6a00, // PS5198 AND VCC, s[0:1], VCC
            0x8f6a_850a, // VCC_LO and SCC overwritten
            0xbf89_fffc, // proven single-trip edge to wait
            0x7ed4_0509, 0x7d84_12f9, 0x0686_a06a, // read first lane, compare into s32
            0xbf89_fffc, // later loop: both edges matter
            0xbf88_0001, // conditional skip
            0xbf80_0000,
            0x7d84_3e8f, // full compare into VCC at 2190
            0x87ea_1c6a, END, // later VCC read sees the compare
        ];
        assert!(dead_waterfall_and(&prog(&words), 1, 3));
        for (k, change) in [
            (2, 0xbe81_036a), // VCC_LO before overwrite
            (2, 0xbe81_03fd), // SCC before overwrite
            (7, 0xbf87_fffc), // later back edge consumes VCC
            (8, 0xbf88_0002), // taken path bypasses the full compare
            (9, 0xbe81_036b), // fallthrough reads VCC_HI
            (9, 0xbf92_0000), // opaque control effect
            (10, 0xbeea_0380), // only the low word dies
        ] {
            let mut bad = words;
            bad[k] = change;
            assert!(!dead_waterfall_and(&prog(&bad), 1, 3), "accepted word {k}");
        }
        assert!(!dead_waterfall_and(&prog(&words), 1, 6));
        assert!(dead_waterfall_and(&prog(&[0x87ea_6a00, 0xbf89_fffe, END]), 0, 1));
    }

    #[test]
    fn four_key_waterfalls_prove_every_comparison_at_the_matching_width() {
        let w32 = [
            0xbf8c_3f73, 0x7e18_050d, 0xbf8c_3f72, 0x7ed4_050c,
            0xbf8c_3f71, 0x7e1a_050a, 0xbf8c_3f70, 0x7e1c_050b,
            0xbeeb_037e, 0x7da4_1a0c, 0x7da4_186a, 0x7da4_140d, 0x7da4_160e,
            0x8f6a_850c, 0xbf8c_c07f, 0xf42c_030a, 0xd400_0000, 0xbf8c_c07f,
            0xf080_0709, 0x00c3_0508, 0x8a7e_7e6b, 0xbf89_ffea, END,
        ];
        let w64 = [
            0xbf8c_3f73, 0x7e14_050a, 0xbf8c_3f72, 0x7e18_0509,
            0xbf8c_3f71, 0x7e1a_0507, 0xbf8c_3f70, 0x7e1c_0508,
            0x87ea_6a00, 0xbea0_047e, 0x7da4_140a, 0x7da4_120c, 0x7da4_0e0d, 0x7da4_100e,
            0x8f6a_850a, 0xbf8c_c07f, 0xf42c_030a, 0xd400_0000, 0xbf8c_c07f,
            0xf080_0709, 0x00c3_1a05, 0x8afe_7e20, 0xbf89_ffe9, END,
        ];
        let a = prog(&w32);
        let b = prog(&w64);
        assert!(dead_waterfall_and(&b, 8, 20));
        for n in 0..4 {
            let read = 2 * n + 1;
            assert_eq!(a.waterfall_compare32(read, 19), Some(9 + n));
            assert!(!waterfall_read(&a, read));
            assert_eq!(waterfall_compare(&a, read), None);
            assert!(waterfall_read(&b, read));
            assert_eq!(waterfall_compare(&b, read), Some(10 + n));
            assert_eq!(b.waterfall_compare32(read, 20), None);
        }
        for (k, change) in [
            (7, 0x7e18_050b), // overwrite s12 before its compare
            (8, 0xbe8d_037e), // saved EXEC aliases a key
            (12, 0x7da4_140e), // compares the wrong VGPR
            (13, 0xbeeb_0380), // clobber saved EXEC
            (14, 0xbefe_0380), // clobber EXEC
            (20, 0x8a7e_7e6a), // remove from the wrong mask
            (21, 0xbf89_ffeb), // branch skips the header wait
        ] {
            let mut bad = w32;
            bad[k] = change;
            assert_eq!(prog(&bad).waterfall_compare32(1, 19), None, "word {k}");
        }
        let mut entered = vec![0xbf84_0003]; // alternate entry at the second read
        entered.extend(w64);
        assert_eq!(waterfall_compare(&prog(&entered), 2), None);
        let mut bad = w64;
        bad[14] = 0xbea1_0380; // high half of saved EXEC
        assert!(!waterfall_read(&prog(&bad), 1));
    }

    #[test]
    fn four_key_waterfalls_with_one_wait_require_the_entire_tuple() {
        // Synthetic single-wait head with both VCC words as independent keys.
        let words = [
            0xbf8c_3f70, 0x7e14_050a, 0x7e18_0509, 0x7ed4_0507, 0x7ed6_0508,
            0xbec2_047e, 0x7da4_140a, 0x7da4_120c, 0x7da4_0e6a, 0x7da4_106b,
            0x8f6a_850a, 0x8afe_7e42, 0xbf89_fff3, END,
        ];
        let p = prog(&words);
        for read in 1..=4 {
            assert!(waterfall_read(&p, read));
            assert_eq!(waterfall_compare(&p, read), Some(5 + read));
            assert_eq!(p.waterfall_compare32(read, 12), None);
        }
        let mut narrow = words;
        narrow[5] = 0xbec2_037e;
        narrow[11] = 0x8a7e_7e42;
        let p = prog(&narrow);
        for read in 1..=4 {
            assert_eq!(p.waterfall_compare32(read, 12), Some(5 + read));
            assert!(!waterfall_read(&p, read));
        }
        for (k, change) in [
            (0, 0xbf80_0000), // no wait
            (4, 0xbf80_0000), // incomplete tuple cannot use the single-key proof
            (4, 0x7ed4_0508), // duplicate scalar key
            (5, 0xbe8a_047e), // saved EXEC aliases a key
            (9, 0x7da4_0e6b), // wrong fourth VGPR
            (10, 0xbec3_0380), // overwrite high half of EXEC save
            (11, 0x8afe_7e40), // remove from another mask
            (12, 0xbf89_fff4), // branch skips wait
        ] {
            let mut bad = words;
            bad[k] = change;
            let p = prog(&bad);
            for read in 1..=4 {
                assert!(!waterfall_read(&p, read), "word {k} read {read}");
                assert_eq!(waterfall_compare(&p, read), None, "word {k} read {read}");
            }
        }
        let mut mixed = words.to_vec();
        mixed.insert(3, 0xbf8c_3f70);
        mixed[13] = 0xbf89_fff2;
        let p = prog(&mixed);
        for read in [1, 2, 4, 5] {
            assert_eq!(waterfall_compare(&p, read), None);
        }
        let mut entered = vec![0xbf84_0002];
        entered.extend(words);
        assert_eq!(waterfall_compare(&prog(&entered), 2), None);
    }

    #[test]
    fn wave32_requires_matching_single_word_save_and_removal() {
        let mut words = [
            0x7ed4_0505, 0x7d84_0af9, 0x0686_ba6a, 0xbeeb_3c3a,
            0x8f6a_856a, 0x8a7e_3a6b, 0xbf89_fff9, END,
        ];
        let p = prog(&words);
        assert_eq!(p.waterfall_compare32(0, 5), Some(1));
        assert_eq!(waterfall_compare(&p, 0), None);
        words[5] = 0x8a7e_3b6b;
        assert_eq!(prog(&words).waterfall_compare32(0, 5), None);
        words[5] = 0x8a7e_3a6b;
        words[3] = 0xbeaa_243a;
        assert_eq!(prog(&words).waterfall_compare32(0, 5), None);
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
