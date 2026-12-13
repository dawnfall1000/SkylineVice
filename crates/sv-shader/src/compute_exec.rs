//! Literal Wave64 EXEC writes in projected compute kernels. The logical lane
//! comes from the workgroup's flattened index, independent of subgroup size.
use crate::api::Stage;
use crate::builder::{builtin, op, sc};
use crate::ctx::{Ctx, EXEC, VCC};
use crate::decode::{Enc, Inst, Program};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mask {
    // Both SGPRs contain the same dword. Lanes 32..63 repeat lanes 0..31.
    Repeat(u32),
    // Each bit of the source dword occupies two consecutive EXEC bits.
    Replicate(u32),
}

fn mask(program: &Program, idx: usize, i: &Inst) -> Option<Mask> {
    if i.enc != Enc::SOP1 || i.sdst7() != EXEC {
        return None;
    }
    if i.name == "s_bitreplicate_b64_b32" {
        return i.lit().map(Mask::Replicate);
    }
    let pair = i.w[0] & 255;
    if i.name != "s_mov_b64" || pair >= VCC || pair & 1 != 0 {
        return None;
    }

    // The compiler can schedule a comparison between the pair setup and
    // the EXEC move. Exclude CMPX and SDWA destinations other than VCC.
    let mut copy = idx.checked_sub(1)?;
    let prev = program.ins.get(copy)?;
    if prev.enc == Enc::VOPC {
        if crate::regs::access(prev)?.swrite != 3u128 << VCC {
            return None;
        }
        copy = copy.checked_sub(1)?;
    }
    let first = copy.checked_sub(1)?;
    let lo = &program.ins[first];
    let hi = &program.ins[copy];
    if lo.enc != Enc::SOP1
        || lo.name != "s_mov_b32"
        || lo.sdst7() != pair
        || hi.enc != Enc::SOP1
        || hi.name != "s_mov_b32"
        || hi.sdst7() != pair + 1
        || hi.w[0] & 255 != pair
    {
        return None;
    }
    let literal = lo.lit()?;
    // A branch directly to the copy, comparison or EXEC move could bypass
    // one or both definitions even if the linear disassembly matches.
    let cfg = crate::cfg::build(program).ok()?;
    cfg.blocks
        .iter()
        .any(|b| b.first <= first && idx <= b.last)
        .then_some(Mask::Repeat(literal))
}

pub(crate) fn lower(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> bool {
    if cx.input.stage != Stage::Compute
        || cx.wave32
        || !cx.projects_wave()
        || cx.exec_plan().is_some_and(|p| p.walked)
    {
        return false;
    }
    let Some(mask) = mask(cx.prog, idx, i) else {
        return false;
    };
    let ty = cx.b.t_u32;
    let index = cx.builtin_var(builtin::LOCAL_INVOCATION_INDEX, sc::INPUT, ty);
    let linear = cx.b.load(ty, index);
    let one = cx.b.ku(1);
    let (word, position) = match mask {
        Mask::Repeat(bits) => (bits, linear),
        Mask::Replicate(bits) => (bits, cx.b.bin(op::SHIFT_RIGHT_LOGICAL, linear, one)),
    };
    let low_five = cx.b.ku(31);
    let shift = cx.b.bin(op::BITWISE_AND, position, low_five);
    let literal = cx.b.ku(word);
    let shifted = cx.b.bin(op::SHIFT_RIGHT_LOGICAL, literal, shift);
    let bit = cx.b.bin(op::BITWISE_AND, shifted, one);
    cx.store_projected_mask(EXEC, bit);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const LO: u32 = 0xbe84_03ff;
    const HI: u32 = 0xbe85_0304;
    const CMP: u32 = 0x7d8a_0880;
    const MOV: u32 = 0xbefe_0404;

    fn recognize(words: &[u32]) -> Option<Mask> {
        let bytes: Vec<_> = words
            .iter()
            .copied()
            .chain([0xbf81_0000])
            .flat_map(u32::to_le_bytes)
            .collect();
        let program = crate::decode(&bytes).unwrap();
        assert_eq!(program.ins.last().unwrap().name, "s_endpgm");
        let idx = program.ins.len() - 2;
        mask(&program, idx, &program.ins[idx])
    }

    #[test]
    fn literal_forms_accept_arbitrary_bits_and_preserve_intervening_vcc() {
        for bits in [0x7fff_7fff, 0x0303_0303, 0x8000_0001, 0] {
            assert_eq!(recognize(&[0xbefe_3bff, bits]), Some(Mask::Replicate(bits)));
            assert_eq!(recognize(&[LO, bits, HI, MOV]), Some(Mask::Repeat(bits)));
            assert_eq!(
                recognize(&[LO, bits, HI, CMP, MOV]),
                Some(Mask::Repeat(bits))
            );
        }
    }

    #[test]
    fn refuses_entry_after_either_definition() {
        // s_cbranch_scc0 enters at the high copy, comparison or EXEC move.
        for skip in [2, 3, 4] {
            assert_eq!(recognize(&[0xbf84_0000 | skip, LO, 9, HI, CMP, MOV]), None);
        }
    }

    #[test]
    fn refuses_unproven_pairs_and_other_destinations() {
        assert_eq!(recognize(&[LO, 9, 0xbe85_0303, MOV]), None); // s5 receives s3
        assert_eq!(recognize(&[LO, 9, HI, 0xbe84_0380, MOV]), None); // overwrite s4
        assert_eq!(recognize(&[LO, 9, HI, 0x7daa_0880, MOV]), None); // v_cmpx_ne_u32
        assert_eq!(recognize(&[LO, 9, HI, 0xbe86_0404]), None); // destination s[6:7]
        assert_eq!(recognize(&[0xbe84_3bff, 9]), None);
        assert_eq!(recognize(&[0xbefe_3b04]), None); // nonliteral replicate
        assert_eq!(recognize(&[0xbeea_03ff, 9, 0xbeeb_036a, 0xbefe_046a]), None); // VCC
    }
}
