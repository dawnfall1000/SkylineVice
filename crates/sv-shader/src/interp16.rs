//! RDNA2 VOP3 half-parameter interpolation. SRC0 is an LDS attribute selector, not a GPR.
use crate::ctx::Ctx;
use crate::api::Stage;
use crate::decode::{Enc, Inst};
use crate::io::{F16_PAIR_FLAG, INPUT, f16_locations, location, location_var, slot};
use crate::builder::op::LOAD;
const EXTRACT: u16 = 81;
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
        let fail = |cx: &Ctx<'_>, why: &str| {
            cx.unsupported(
                idx,
                format!("attr{}.{} {} half: {why}", p.attr, p.channel, if p.high { "high" } else { "low" }),
            )
        };
        // abs[10:8], clamp[15], omod/neg[31:27] and the source op_sel bits would change the arithmetic; only
        // op_sel[3] (destination half, RDNA2 VOP3 16-bit result) is understood.
        let dst_high = (i.w[0] >> 11) & 15 == 8;
        if (i.w[0] >> 8) & 7 != 0 || (i.w[0] >> 11) & 7 != 0 || (i.w[0] >> 15) & 1 != 0 || i.w[1] >> 27 != 0 {
            return Err(fail(cx, "carries abs/neg/source-op_sel/clamp/omod modifiers"));
        }
        if cx.input.stage != Stage::Pixel
            || crate::io::pixel_enable(cx.input).map_or(true, |ena| ena & 0x7f != 2)
            || p.ij != 256 + u32::from(!p.phase1)
        {
            return Err(fail(cx, "only the perspective-center I/J pair (v0/v1) is lowered"));
        }
        let Some(&word) = cx.input.inputs.get(p.attr as usize) else {
            return Err(fail(cx, "attribute has no FXDB semantic"));
        };
        if word >> 16 != F16_PAIR_FLAG || (word >> 8) & 255 != 0 {
            return Err(fail(cx, "attribute is not an is_f16 (packed binary16 pair) semantic"));
        }
        let mut links = cx.input.interpolants.iter().filter(|(ps, _)| *ps == word);
        let Some((_, Some(vs))) = links.next() else {
            return Err(fail(cx, "no matched VS output (lower the VS/PS pair)"));
        };
        if links.next().is_some() || *vs >> 16 != F16_PAIR_FLAG || location(*vs) != location(word) {
            return Err(fail(cx, "ambiguous interpolant or VS output is not the same is_f16 semantic"));
        }
        let (lo, hi) = f16_locations(location(word)).map_err(|e| fail(cx, &e.to_string()))?;
        if cx.input.inputs.iter().any(|w| *w != word && location(*w) == hi) {
            return Err(fail(cx, "the high-half varying location is used by another input"));
        }
        let cfg = crate::cfg::build(cx.prog).map_err(|e| fail(cx, &e.to_string()))?;
        let Some((p1_idx, p2_idx)) = pair(cx.prog, idx, &p) else {
            return Err(fail(cx, "P1/P2 phases are not a straight-line pair with an unobserved P1 result"));
        };
        let p1_dst = decode(&cx.prog.ins[p1_idx]).map_or(0, |q| q.dst);
        if !p1_dead_after(cx.prog, &cfg, p2_idx, p1_dst) {
            return Err(fail(cx, "the P1 partial result is read after the P2 phase"));
        }
        if p.phase1 {
            // The pair folds into one native interpolation at P2; the P1 partial (P10*i + P0) is unobserved.
            return Ok(());
        }
        if !cx.notes.iter().any(|note| note == crate::io::CENTER_CONTRACT) {
            cx.note(crate::io::CENTER_CONTRACT);
        }
        // The native varying interpolates the exact half values in f32; the ISA rounds P0 + P10*i + P20*j to
        // binary16 at P2 (D.f16 = P20*J + S2). The result is that f32 rounded to nearest even; it is not
        // bit-exact with the SPI's half-coefficient evaluation (P10/P20 are themselves f16 there).
        let var_loc = if p.high { hi } else { lo };
        let ty = cx.b.vec(cx.b.t_f32, 4);
        let ptr = location_var(cx, INPUT, slot(var_loc, 4, None), ty);
        let vec = cx.b.emit(LOAD, ty, &[ptr]);
        let val = cx.b.emit(EXTRACT, cx.b.t_f32, &[vec, p.channel]);
        let bits = cx.b.tu(val);
        let half = crate::sem::f32_to_f16_rne(&mut cx.b, bits);
        let out = if dst_high {
            // op_sel[3]: the half goes to D[31:16]; D[15:0] is preserved.
            let old = cx.v(p.dst);
            let keep = cx.b.ku(0xffff);
            let old = cx.b.bin(crate::builder::op::BITWISE_AND, old, keep);
            let sixteen = cx.b.ku(16);
            let up = crate::sem::Be::shl(&mut cx.b, half, sixteen);
            cx.b.bin(crate::builder::op::BITWISE_OR, old, up)
        } else {
            half
        };
        cx.set_v(p.dst, out);
        Ok(())
    }
}

/// The P1 and P2 phases of one half interpolation: same attribute/channel/half, P2's accumulator is P1's
/// destination. Straight-line code only: nothing between them reads or writes P1's destination or the J
/// register, writes M0/EXEC, branches, or is a branch target.
fn pair(prog: &crate::decode::Program, idx: usize, p: &Interp16) -> Option<(usize, usize)> {
    use crate::decode::M0;
    let same = |q: &Interp16| q.attr == p.attr && q.channel == p.channel && q.high == p.high;
    let (mut a, mut b) = (idx, idx);
    let p1_dst;
    let j_reg;
    if p.phase1 {
        p1_dst = p.dst;
        j_reg = 257 - 256;
        let mut found = None;
        for j in idx + 1..prog.ins.len() {
            let i = &prog.ins[j];
            if let Some(q) = decode(i) {
                if !q.phase1 && same(&q) && q.acc == 256 + p1_dst && q.ij == 257 {
                    found = Some(j);
                    break;
                }
            }
            if !transparent(i, p1_dst, j_reg) {
                return None;
            }
        }
        b = found?;
    } else {
        if p.acc < 256 {
            return None;
        }
        p1_dst = p.acc - 256;
        j_reg = p.ij - 256;
        let mut found = None;
        for j in (0..idx).rev() {
            let i = &prog.ins[j];
            if let Some(q) = decode(i) {
                if q.phase1 && same(&q) && q.dst == p1_dst && q.ij == 256 {
                    found = Some(j);
                    break;
                }
            }
            if !transparent(i, p1_dst, j_reg) {
                return None;
            }
        }
        a = found?;
    }
    let _ = M0;
    let (begin, end) = (prog.ins[a].pc, prog.ins[b].pc);
    let landed = prog.ins.iter().any(|i| {
        i.enc == Enc::SOPP
            && (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
            && begin < i.branch_target()
            && i.branch_target() <= end
    });
    (!landed).then_some((a, b))
}

fn transparent(i: &Inst, p1_dst: u32, j_reg: u32) -> bool {
    use crate::decode::M0;
    if i.enc == Enc::SOPP && (matches!(i.name, "s_endpgm" | "s_trap" | "s_branch") || i.name.starts_with("s_cbranch")) {
        return false;
    }
    let Some(a) = crate::io::interpolation_access(i) else { return false };
    let cond = matches!(i.enc, Enc::SOP1 | Enc::SOPK)
        && i.name.starts_with("s_cmov")
        && matches!(i.sdst7(), M0 | 126 | 127);
    !(a.reads_v(p1_dst) || a.writes_v(p1_dst) || a.writes_v(j_reg) || a.writes_s(M0)
        || a.writes_s(126) || a.writes_s(127) || cond)
}

/// No path from the instruction after `at` reads `reg` before a full write of it (or program end).
fn p1_dead_after(prog: &crate::decode::Program, cfg: &crate::cfg::Cfg, at: usize, reg: u32) -> bool {
    let Some(start) = cfg.blocks.iter().position(|b| b.first <= at && at <= b.last) else { return false };
    // p2 itself may overwrite the partial.
    if prog.ins[at].w[0] & 255 == reg {
        return true;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut work = vec![(start, at + 1)];
    while let Some((b, from)) = work.pop() {
        let mut killed = false;
        for k in from..=cfg.blocks[b].last {
            let Some(a) = crate::io::interpolation_access(&prog.ins[k]) else { return false };
            if a.reads_v(reg) {
                return false;
            }
            if a.writes_v(reg) {
                killed = true;
                break;
            }
        }
        if !killed {
            for &n in &cfg.blocks[b].succ {
                if seen.insert(n) {
                    work.push((n, cfg.blocks[n].first));
                }
            }
        }
    }
    true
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
