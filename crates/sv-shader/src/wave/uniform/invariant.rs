//! WMG_RasterizeHW VS6763/6764. The divisor is a field of a scalar
//! buffer load. All lanes entering the counted loop computed the same
//! field. The loop may narrow EXEC, but can only restore its entry mask.
use super::{Enc, ExecEffect, Program, covers, exec_effect, regs, vgpr_writes};

pub(super) fn divisor(prog: &Program, floor: usize, at: usize) -> Option<u32> {
    let ins = &prog.ins;
    let guard = floor.checked_sub(1)?;
    if ins[guard].name != "s_cbranch_execz" {
        return None;
    }
    let restore = prog.index_of(ins[guard].branch_target())?;
    let latch = restore + 2;
    if restore <= at || ins.get(latch)?.name != "s_branch" {
        return None;
    }
    let head = prog.index_of(ins[latch].branch_target())?;
    let load = head.checked_sub(4)?;
    let save = head + 3;
    if save >= guard
        || ins[head].name != "s_cmp_lt_u32"
        || ins[head + 1].name != "s_cbranch_scc0"
        || prog.index_of(ins[head + 1].branch_target())? != latch + 1
        || ins[restore + 1].name != "s_add_i32"
    {
        return None;
    }

    // SMEM result, lgkmcnt(0), plain scalar-source BFE, count mask.
    let smem = &ins[load];
    let extract = &ins[load + 2];
    let source = extract.vop3_src_raw(0);
    if smem.name != "s_buffer_load_dword"
        || smem.enc != Enc::SMEM
        || (smem.w[0] >> 6) & 127 != source
        || source > 107
        || smem.w[1] >> 25 != 125
        || ins[load + 1].w[0] != 0xbf8c_c07f
        || extract.name != "v_bfe_u32"
        || extract.enc != Enc::VOP3
        || extract.w[0] & 0xff00 != 0
        || extract.w[1] >> 27 != 0
        || !(128..160).contains(&extract.vop3_src_raw(1))
        || !(129..=160).contains(&extract.vop3_src_raw(2))
        || ins[head - 1].name != "s_and_b32"
    {
        return None;
    }
    let reg = extract.w[0] & 255;
    let pair = ins[save].sdst7();
    if pair > 104
        || pair % 2 != 0
        || ins[save].name != "s_mov_b64"
        || ins[save].w[0] & 255 != 126
        || ins[restore].name != "s_mov_b64"
        || ins[restore].sdst7() != 126
        || ins[restore].w[0] & 255 != pair
    {
        return None;
    }

    for (j, i) in ins.iter().enumerate() {
        // The only transfers inside this region are the header exit, the
        // all-inactive skip to the restore, and the latch. A jump directly
        // to the header from elsewhere would bypass the field extraction.
        if matches!(
            i.name,
            "s_swappc_b64" | "s_setpc_b64" | "s_rfe_b64" | "s_call_b64"
        ) {
            return None;
        }
        if i.name == "s_branch" || i.name.starts_with("s_cbranch") {
            let target = prog.index_of(i.branch_target())?;
            if j != guard
                && j != head + 1
                && j != latch
                && ((load..=latch).contains(&j) || (load + 1..=latch).contains(&target))
            {
                return None;
            }
        }
        if !(load..=latch).contains(&j) {
            continue;
        }
        // Synthetic instructions and register exchanges need their own
        // effects proof. A normal one-destination VALU model is insufficient.
        if crate::decode::mnemonic_general(i.enc, i.op) != Some(i.name)
            || i.name.starts_with("v_swap")
        {
            return None;
        }
        let a = regs::access(i)?;
        if i.enc == Enc::SOPP
            && !matches!(
                i.name,
                "s_waitcnt" | "s_nop" | "s_cbranch_execz" | "s_branch" | "s_cbranch_scc0"
            )
        {
            return None;
        }
        if j != load + 2 && (a.writes_v(reg) || covers(&vgpr_writes(i)?, reg)) {
            return None;
        }
        if j > save && j < restore && (a.writes_s(pair) || a.writes_s(pair + 1)) {
            return None;
        }
        if j != restore
            && exec_effect(i) != ExecEffect::None
            && !(j > save
                && j < guard
                && i.name.starts_with("v_cmpx_")
                && exec_effect(i) == ExecEffect::Narrow)
        {
            return None;
        }
    }
    Some(reg)
}

#[cfg(test)]
mod tests {
    use super::super::{prove_same_epoch, tests::prog};

    fn loop_words() -> Vec<u32> {
        vec![
            0xbf80_0000, // preceding instruction
            0xf420_1a88,
            0xfa00_0000,
            0xbf8c_c07f, // load VCC_LO, wait
            0xd548_0008,
            0x0221_206a, // v8 = bfe(vcc_lo,16,8)
            0x8715_6aff,
            0xff, // count
            0xbf0a_1514,
            0xbf84_0010, // loop test, exit to end
            0x936a_ff14,
            0x48,
            0xbe8e_047e, // save EXEC in s14:s15
            0x7c23_e0f9,
            0x8626_000c,
            0xbf88_0007, // narrow, skip to restore
            0x7e18_0d08,
            0x7e2c_0508, // conversion and direct read
            0x7e18_570c,
            0x1018_18ff,
            0x4f7f_fffe,
            0x7e18_0f0c,
            0x7e30_050c,
            0xbefe_040e,
            0x8114_8114,
            0xbf82_ffee, // restore, increment, repeat
            0xbf81_0000,
        ]
    }

    #[test]
    fn invariant_direct_and_reciprocal_reads() {
        let p = prog(&loop_words());
        for pc in [17 * 4, 22 * 4] {
            assert_eq!(prove_same_epoch(&p, p.index_of(pc).unwrap()), Ok(()));
        }
    }

    #[test]
    fn reject_bypass_clobbers_and_unrelated_leaf() {
        for (index, word) in [
            (0, 0xbf84_0007),  // alternate entry to the loop header
            (21, 0x7e10_0280), // clobber v8 after direct read
            (21, 0xbe8f_0380), // clobber saved EXEC_HI
            (23, 0xbefe_040c), // restore another pair
            (5, 0x0221_2100),  // extract from v0
            (17, 0x7e2c_0509), // read v9, not the invariant
        ] {
            let mut words = loop_words();
            words[index] = word;
            let p = prog(&words);
            assert!(
                prove_same_epoch(&p, p.index_of(17 * 4).unwrap()).is_err(),
                "word {index}"
            );
        }
    }
}
