//! A bounded literal reaching-definition proof for memory address operands.
use crate::decode::{Enc, Program, Src, src9};

/// The defining move must execute for every lane that uses the value. Refuse
/// crossing a control-flow entry or EXEC write rather than guessing dominance.
pub(super) fn vgpr_literal(prog: &Program, idx: usize, vgpr: u32) -> Option<u32> {
    // While indirect control transfers are not resolved here, they cannot
    // establish a complete list of entry PCs for this proof.
    if prog
        .ins
        .iter()
        .any(|i| matches!(i.name, "s_setpc_b64" | "s_swappc_b64"))
    {
        return None;
    }
    let targets = |pc| {
        prog.ins.iter().any(|i| {
            i.enc == Enc::SOPP
                && (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
                && i.branch_target() == pc
        })
    };
    if targets(prog.ins[idx].pc) {
        return None;
    }
    for i in prog.ins[..idx].iter().rev() {
        if matches!(i.name, "s_branch" | "s_trap" | "s_endpgm") || i.name.starts_with("s_cbranch") {
            return None;
        }
        let access = crate::regs::access(i)?;
        if access.writes_s(126) || access.writes_s(127) {
            return None;
        }
        if access.writes_v(vgpr) {
            return match src9(i.w[0] & 0x1ff, i.lit()) {
                Ok(Src::K(bits, _))
                    if i.enc == Enc::VOP1 && i.name == "v_mov_b32" && i.dpp_sdwa().is_none() =>
                {
                    Some(bits)
                }
                _ => None,
            };
        }
        if targets(i.pc) {
            return None;
        }
    }
    None
}

/// RDNA2 MIMG offsets have six signed bits per axis, in separate bytes.
/// Admit the Vulkan minimum guaranteed range, -8..=7, without a new device gate.
pub(super) fn image_offset_2d(packed: u32) -> Option<[i32; 2]> {
    let sext = |x: u32| ((x << 26) as i32) >> 26;
    let xy = [sext(packed), sext(packed >> 8)];
    xy.iter().all(|v| (-8..=7).contains(v)).then_some(xy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_and_bounds_for_packed_mimg_offset() {
        assert_eq!(image_offset_2d(0x013f), Some([-1, 1]));
        assert_eq!(image_offset_2d(0x0738), Some([-8, 7]));
        assert_eq!(image_offset_2d(0x0037), None);
        assert_eq!(image_offset_2d(0x0800), None);
    }

    #[test]
    fn literal_does_not_cross_exec_or_branch() {
        use crate::decode::decode_program_general;
        // v_mov_b32 v0, 0x013f; s_nop; s_endpgm
        let prog = |prefix: &[u32]| {
            let code = prefix
                .iter()
                .chain(&[0xbf80_0000, 0xbf81_0000])
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<_>>();
            decode_program_general(&code).unwrap()
        };
        let mov = [0x7e00_02ff, 0x013f];
        assert_eq!(vgpr_literal(&prog(&mov), 1, 0), Some(0x013f));
        assert_eq!(
            // s_mov_b32 exec_lo, 0 (SOP1 op 3); op 0 does not decode on gfx10.
            vgpr_literal(&prog(&[mov[0], mov[1], 0xbefe_0380]), 2, 0),
            None
        );
        assert_eq!(
            vgpr_literal(&prog(&[0xbf82_0002, mov[0], mov[1]]), 2, 0),
            None
        );
    }
}
