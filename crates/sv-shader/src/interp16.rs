//! RDNA2 VOP3 half-parameter interpolation. SRC0 is an LDS attribute selector, not a GPR.
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst};
use crate::handlers::InstLower;

pub(crate) struct HalfParam;
pub(crate) static HANDLER: HalfParam = HalfParam;

#[derive(Clone, Copy)]
pub(crate) struct Interp16 {
    pub attr: u32,
    pub channel: u32,
    pub high: bool,
    pub dst: u32,
    pub ij: u32,
    pub phase1: bool,
    pub acc: u32,
}

pub(crate) fn decode(i: &Inst) -> Option<Interp16> {
    if i.enc != Enc::VOP3 || !matches!(i.name, "v_interp_p1ll_f16" | "v_interp_p2_f16") {
        return None;
    }
    let attr = i.vop3_src_raw(0);
    Some(Interp16 {
        attr: attr & 63,
        channel: attr >> 6 & 3,
        high: attr & 256 != 0,
        dst: i.w[0] & 255,
        ij: i.vop3_src_raw(1),
        phase1: i.name == "v_interp_p1ll_f16",
        acc: i.vop3_src_raw(2),
    })
}

impl InstLower for HalfParam {
    fn name(&self) -> &'static str {
        "interp16"
    }

    fn claims(&self, i: &Inst) -> bool {
        decode(i).is_some()
    }

    fn lower(&self, cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> anyhow::Result<()> {
        let p = decode(i).ok_or_else(|| cx.unsupported(idx, "not half-parameter interpolation"))?;
        // An interpolated f32 input, even narrowed to f16, does not expose the three
        // half coefficients. P1 may be observed independently, and P2 can take a
        // different (or modified) f32 accumulator. Do not use the f32 pair-fold.
        Err(cx.unsupported(idx, format!(
            "attr{}.{} {} half: requires native P0/P10/P20 coefficient and barycentric contract",
            p.attr, p.channel, if p.high { "high" } else { "low" },
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(words: &[u32]) -> crate::decode::Program {
        let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        crate::decode::decode_program_general(&code).unwrap()
    }

    #[test]
    fn interp16_selector_never_consumes_a_literal_word() {
        let p = program(&[0xd742_000c, (256 << 9) | 255, 0xbf81_0000]);
        assert_eq!(p.ins[0].nw, 2);
        assert_eq!(p.ins[1].pc, 8);
        assert!(crate::cfg::build(&p).is_ok());
    }

    #[test]
    fn interp16_register_uses_distinguish_selector_and_partial_dest() {
        let p = program(&[
            0xd742_000c,
            (319 << 18) | (256 << 9) | 389,
            0xd75a_4012,
            (268 << 18) | (257 << 9) | 389,
        ]);
        let fields = decode(&p.ins[0]).unwrap();
        assert_eq!((fields.attr, fields.channel, fields.high), (5, 2, true));
        let p1 = crate::regs::access(&p.ins[0]).unwrap();
        assert!(p1.reads_s(crate::decode::M0) && p1.reads_s(126) && p1.reads_s(127));
        assert!(p1.writes_v(12) && p1.reads_v(0));
        assert!(!p1.reads_v(63) && !p1.reads_v(133));
        let p2 = crate::regs::access(&p.ins[1]).unwrap();
        assert!(p2.reads_v(1) && p2.reads_v(12) && p2.reads_v(18));
        assert!(!p2.writes_v(18) && !p2.reads_v(133));
    }

    #[test]
    fn unresolved_pc_transfers_are_neither_end_nor_fallthrough() {
        for word in [0xbe80_2006, 0xbe80_2106, 0xbefd_2106] {
            let p = program(&[word, 0xbf81_0000]);
            assert!(crate::cfg::build(&p).is_err());
            assert!(crate::decode::check_reach(&p).is_err());
        }
        let p = program(&[0xbe80_1f00, 0xbf81_0000]);
        assert!(crate::cfg::build(&p).is_ok());
        assert!(crate::decode::check_reach(&p).is_ok());
    }
}
