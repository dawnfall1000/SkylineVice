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

// MS1462 exports 0x300a0a. PS1396 consumes semantic 10 as 0x10000a
// (attr9, PCs 130h/234h). The selector, not the destination half, picks LO.
pub(crate) const F16_LOW_INPUT: u32 = 0x10;

// PS5628 attr6.w (PC38/50) selects the low half of MS5623's 300606.
// Only admit this input flag when the linked producer and all reads prove it.
pub(crate) const F16_INPUT_20: u32 = 0x20;

pub(crate) fn proven_input_20(
    pixel: &crate::StageInput<'_>, prog: &crate::decode::Program, cfg: &crate::cfg::Cfg,
    attr: usize, output: u32,
) -> bool {
    let semantic = location(output);
    let input = F16_INPUT_20 << 16 | semantic;
    output >> 16 == F16_PAIR_FLAG
        && pixel.inputs.get(attr) == Some(&input)
        && pixel.inputs.iter().filter(|w| location(**w) == semantic).count() == 1
        && pixel.interpolants.iter().filter(|(ps, vs)| {
            location(*ps) == semantic || vs.is_some_and(|word| location(word) == semantic)
        }).copied().eq([(input, Some(output))])
        && low_only(prog, cfg, attr, false)
}

pub(crate) fn low_only(
    prog: &crate::decode::Program, cfg: &crate::cfg::Cfg, attr: usize, allow_unread: bool,
) -> bool {
    let mut consumed = false;
    let mut unread = true;
    for idx in cfg.blocks.iter().flat_map(|b| b.first..=b.last) {
        let i = &prog.ins[idx];
        if i.enc == Enc::VINTRP && crate::io::param(i).attr == attr {
            return false;
        }
        if let Some(p) = decode(i).filter(|p| p.attr as usize == attr) {
            unread = false;
            if p.high || p.ij != 256 + u32::from(!p.phase1) || pair(prog, idx, &p).is_none() {
                return false;
            }
            consumed |= !p.phase1;
        }
    }
    consumed || (allow_unread && unread)
}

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
        let low = word >> 16 == F16_LOW_INPUT;
        let input_20 = word >> 16 == F16_INPUT_20;
        if (word >> 16 != F16_PAIR_FLAG && !low && !input_20) || (word >> 8) & 255 != 0 {
            return Err(fail(cx, "attribute is not an is_f16 (packed binary16 pair) semantic"));
        }
        if low && (p.high || cx.input.inputs.iter().filter(|w| location(**w) == location(word)).count() != 1) {
            return Err(fail(cx, "expected a unique low-only is_f16 input"));
        }
        let mut links = cx.input.interpolants.iter().filter(|(ps, _)| *ps == word);
        let Some((_, Some(vs))) = links.next() else {
            return Err(fail(cx, "no matched VS output (lower the VS/PS pair)"));
        };
        let low_producer = *vs >> 16 == F16_LOW_INPUT;
        if links.next().is_some() || location(*vs) != location(word)
            || !(*vs >> 16 == F16_PAIR_FLAG || (low && low_producer))
        {
            return Err(fail(cx, "ambiguous interpolant or VS output is not the same is_f16 semantic"));
        }
        let cfg = crate::cfg::build(cx.prog).map_err(|e| fail(cx, &e.to_string()))?;
        if input_20 && !proven_input_20(cx.input, cx.prog, &cfg, p.attr as usize, *vs) {
            return Err(fail(cx, "flag 0x20 requires a unique packed producer and paired low reads"));
        }
        let (lo, hi) = f16_locations(location(word)).map_err(|e| fail(cx, &e.to_string()))?;
        let var_loc = if low_producer {
            if !low_only(cx.prog, &cfg, p.attr as usize, false) {
                return Err(fail(cx, "low-only output requires paired low-half reads"));
            }
            lo
        } else {
            let hi = crate::varying_link::half_location(cx, lo).unwrap_or(hi);
            if cx.input.inputs.iter().any(|w| *w != word && location(*w) == hi) {
                return Err(fail(cx, "the high-half varying location is used by another input"));
            }
            if p.high { hi } else { lo }
        };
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
        let ty = cx.b.vec(cx.b.t_f32, 4);
        let ptr = location_var(cx, INPUT, slot(var_loc, 4, None), ty);
        let vec = cx.b.emit(LOAD, ty, &[ptr]);
        let val = cx.b.emit(EXTRACT, cx.b.t_f32, &[vec, p.channel]);
        let bits = cx.b.tu(val);
        let half = crate::sem::f32_to_f16_rne(&mut cx.b, bits);
        // PS2383 PC 27c and 284 fill v15 high first, then low.
        let old = cx.v(p.dst);
        let keep = cx.b.ku(if dst_high { 0xffff } else { 0xffff_0000 });
        let old = cx.b.bin(crate::builder::op::BITWISE_AND, old, keep);
        let placed = if dst_high {
            let sixteen = cx.b.ku(16);
            crate::sem::Be::shl(&mut cx.b, half, sixteen)
        } else {
            half
        };
        let out = cx.b.bin(crate::builder::op::BITWISE_OR, old, placed);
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

const LOW: u8 = 1;
const HIGH: u8 = 2;

/// Match alu::packed's per-source precision and half selectors. A repeated
/// register may be read at different precisions in the same instruction.
fn mix_reads(i: &Inst, reg: u32) -> Option<u8> {
    if i.enc != Enc::VOP3P || i.op != 0x20
        || !matches!(i.name, "v_fma_f32" | "v_fma_mix_f32" | "v_mad_mix_f32")
    {
        return None;
    }
    let half = ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2);
    let high = i.w[0] >> 11;
    let mut reads = 0;
    for k in 0..3 {
        if i.vop3_src_raw(k) == 256 + reg {
            reads |= if half & (1 << k) == 0 {
                LOW | HIGH
            } else if high & (1 << k) != 0 {
                HIGH
            } else {
                LOW
            };
        }
    }
    (reads != 0).then_some(reads)
}

/// PS5627 04F0 -> 0538: the taken edge already proves the identical SCC
/// test at 0548. Only shortcut that edge for P1 liveness. Other predecessors
/// still visit the entire second block with both successors.
fn repeated_scc_target(
    prog: &crate::decode::Program, cfg: &crate::cfg::Cfg, b: usize, n: usize, reg: u32,
) -> Option<usize> {
    use crate::cfg::{CondKind, Term};
    use crate::decode::{Src, src9};
    let first = &cfg.blocks[b];
    let second = &cfg.blocks[n];
    let Term::Cond { kind, taken, fall } = first.term else { return None };
    if !matches!(kind, CondKind::Scc0 | CondKind::Scc1) || taken != n || fall == n
        || second.first <= first.last || first.first == first.last || second.first == second.last
    {
        return None;
    }
    let Term::Cond { kind: next, taken: dest, .. } = second.term else { return None };
    if next != kind || cfg.blocks[dest].first <= second.last {
        return None;
    }
    let cmp = &prog.ins[first.last - 1];
    let repeated = &prog.ins[second.last - 1];
    if cmp.enc != Enc::SOPC || cmp.name != "s_cmp_ge_i32" || cmp.w[0] & 255 > 105
        || (cmp.w[0] >> 8) & 255 != 128 || repeated.w[0] != cmp.w[0]
    {
        return None;
    }
    // These moves cannot change EXEC or the compared SGPR, or touch P1.
    for i in &prog.ins[second.first..second.last - 1] {
        if i.enc != Enc::VOP1 || i.name != "v_mov_b32" || i.nw != 1
            || (i.w[0] >> 17) & 255 == reg
            || !matches!(src9(i.w[0] & 511, None), Ok(Src::K(..)))
        {
            return None;
        }
    }
    Some(dest)
}

/// No path after the pair may observe either half of the folded P1 result.
fn p1_dead_after(prog: &crate::decode::Program, cfg: &crate::cfg::Cfg, at: usize, reg: u32) -> bool {
    let Some(start) = cfg.blocks.iter().position(|b| b.first <= at && at <= b.last) else { return false };
    // p2 itself may overwrite the partial.
    if prog.ins[at].w[0] & 255 == reg {
        return true;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut work = vec![(start, at + 1, LOW | HIGH)];
    while let Some((b, from, mut live)) = work.pop() {
        for k in from..=cfg.blocks[b].last {
            let i = &prog.ins[k];
            let Some(a) = crate::io::interpolation_access(i) else { return false };
            // PS5628 PC154c. DPP normally preserves masked destinations. This
            // quad move enables every row and bank, zeroes invalid sources
            // (BOUND_CTRL), and reads a different VGPR without modifiers.
            if i.enc == Enc::VOP1 && i.nw == 2 && i.name == "v_mov_b32"
                && i.w[0] == (0x7e00_02fa | (reg << 17))
                && crate::wave32_dpp::is_quad(i)
                && i.w[1] & 0x00fe_0000 == 1 << 19
                && i.w[1] & 255 != reg
            {
                live = 0;
            } else if let Some(p) = decode(i).filter(|p| !p.phase1 && p.dst == reg) {
                // regs::access includes a destination read for preservation.
                // Actual IJ and accumulator operands consume the full register.
                if p.ij == 256 + reg || p.acc == 256 + reg {
                    return false;
                }
                live &= if i.w[0] & (1 << 14) != 0 { LOW } else { HIGH };
            } else if a.reads_v(reg) && mix_reads(i, reg).unwrap_or(LOW | HIGH) & live != 0 {
                return false;
            }
            if live == 0 || a.writes_v(reg) {
                live = 0;
                break;
            }
        }
        if live != 0 {
            for &n in &cfg.blocks[b].succ {
                let n = repeated_scc_target(prog, cfg, b, n, reg).unwrap_or(n);
                if seen.insert((n, live)) {
                    work.push((n, cfg.blocks[n].first, live));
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

    fn v9_dead(tail: &[u32]) -> bool {
        let mut words = vec![
            0xd742_0009, 0x0002_0004, // PS2383 PC 208 P1 v9
            0xd75a_400f, 0x0426_0204, // PC 27c P2 v15.hi using v9
        ];
        words.extend_from_slice(tail);
        words.push(0xbf81_0000);
        let p = program(&words);
        let cfg = crate::cfg::build(&p).unwrap();
        p1_dead_after(&p, &cfg, 1, 9)
    }

    #[test]
    fn interp16_p1_killed_by_full_dpp16_quad_move() {
        let dead = |op, ext| {
            let p = program(&[
                0xd742_001f, 0x0002_0188, // PS5628 PC1474 P1 v31
                0xd75a_000d, 0x047e_0388, // PC14a4 P2 v13 using v31
                op, ext,                  // PC154c v_mov_b32 v31, v32
                0x7e00_031f, 0xbf81_0000, // read v31, end
            ]);
            p1_dead_after(&p, &crate::cfg::build(&p).unwrap(), 1, 31)
        };
        let mov = 0x7e3e_02fa;
        assert!(dead(mov, 0xff08_5520));
        assert!(!dead(0x7e3c_02fa, 0xff08_5520)); // different destination
        for ext in [
            0xff08_551f, // source aliases v31
            0xef08_5520, // partial rows
            0xfe08_5520, // partial banks
            0xff09_1120, // row shift
            0xff00_5520, // no BOUND_CTRL
            0xff0c_5520, // FI
            0xff18_5520, // source modifier
        ] {
            assert!(!dead(mov, ext), "{ext:08x}");
        }
    }

    #[test]
    fn interp16_repeated_scc_only_correlates_the_taken_edge() {
        let tail = [
            0xbf03_8044, 0xbf84_0002, // s_cmp_ge_i32 s68, 0; skip image if false
            0xf080_0709, 0x0205_0705, // full overwrite of v7..9
            0x7e22_0280, 0x7e24_0280, 0x7e2a_0280,
            0xbf03_8044, 0xbf84_0001, // same test skips the read
            0x7e00_0309, // v_mov_b32 v0, v9
        ];
        assert!(v9_dead(&tail));
        for (k, word) in [
            (7, 0xbf03_8045), // different scalar
            (8, 0xbf85_0001), // opposite branch sense
            (4, 0xbec4_0380), // overwrite s68
            (5, 0xbefe_0380), // overwrite EXEC
            (6, 0x7e2a_0309), // read v9 on the taken path
            (3, 0x0205_0605), // fallthrough image no longer overwrites v9
        ] {
            let mut bad = tail;
            bad[k] = word;
            assert!(!v9_dead(&bad), "unexpected proof for {word:#x}");
        }
        let mut after = tail.to_vec();
        after.push(0x7e00_0309); // the second taken successor remains live
        assert!(!v9_dead(&after));
    }

    #[test]
    fn interp16_flag_20_uses_the_proven_low_selector() -> anyhow::Result<()> {
        let code = [0xd742_0005u32, 0x0002_00c6, 0xd75a_0005, 0x0416_02c6, 0xbf81_0000]
            .into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let mut ps = crate::StageInput::new(crate::StageKey::default(), Stage::Pixel, &code);
        ps.shader_registers.extend([(0x1b3, 2), (0x1b4, 2)]);
        ps.inputs = (0..6).chain([0x200006]).collect();
        ps.interpolants = vec![(0x200006, Some(0x300606))];
        let result = crate::lower(&ps, &crate::Options::default())?;
        assert!(result.inputs.iter().any(|s| s.builtin.is_none() && s.location == 6));
        assert!(!result.inputs.iter().any(|s| s.builtin.is_none() && s.location == 14));
        for output in [0x100606, 0x200606, 0x300607] {
            ps.interpolants[0].1 = Some(output);
            assert!(crate::lower(&ps, &crate::Options::default()).is_err());
        }
        Ok(())
    }

    #[test]
    fn interp16_low_export_does_not_claim_an_occupied_high_location() -> anyhow::Result<()> {
        let code = [0xd742_0007u32, 0x0002_0000, 0xd75a_404f, 0x041e_0200, 0xbf81_0000]
            .into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let mut ps = crate::StageInput::new(crate::StageKey::default(), Stage::Pixel, &code);
        ps.shader_registers.extend([(0x1b3, 2), (0x1b4, 2)]);
        ps.inputs = vec![0x100008, 0];
        ps.interpolants = vec![(0x100008, Some(0x100808))];
        let result = crate::lower(&ps, &crate::Options::default())?;
        assert!(result.inputs.iter().any(|s| s.builtin.is_none() && s.location == 8));
        assert!(!result.inputs.iter().any(|s| s.builtin.is_none() && s.location == 0));
        ps.interpolants[0].1 = Some(0x300808);
        assert!(crate::lower(&ps, &crate::Options::default()).is_err());
        ps.inputs[0] = 0x300008;
        ps.interpolants[0] = (0x300008, Some(0x100808));
        assert!(crate::lower(&ps, &crate::Options::default()).is_err());
        Ok(())
    }

    #[test]
    fn interp16_tracks_reused_low_half_through_mix_reads() {
        let mut tail = [
            0xd75a_000f, 0x042a_0244, // PC 284 P2 v15.lo
            0xd75a_0009, 0x0436_0344, // PC 2c4 P2 v9.lo using v13
            0xcc20_000c, 0x8a02_1909, // PC 2ec reads v9.lo
            0xcc20_000d, 0x8a02_2909, // PC 31c
            0xcc20_000e, 0x8a02_1509, // PC 324
            0xf080_0c09, 0x018f_0905, // PC 330 image_sample_a overwrites v9
            0x7e00_0309,              // v_mov_b32 v0, v9
        ];
        assert!(v9_dead(&tail));
        tail[4] |= 1 << 11; // high source
        assert!(!v9_dead(&tail));
        tail[2] |= 1 << 14; // high P2, remaining mixes still use low
        assert!(!v9_dead(&tail));
        tail[6] |= 1 << 11;
        tail[8] |= 1 << 11;
        assert!(v9_dead(&tail));
        tail[5] &= !(1 << 27); // source 0 uses both halves
        assert!(!v9_dead(&tail));
    }

    #[test]
    fn interp16_preserved_half_is_live_on_each_control_path() {
        assert!(!v9_dead(&[0xd75a_0009, 0x0436_0344, 0x7e00_0309])); // full read
        assert!(!v9_dead(&[0xd75a_0009, 0x0426_0344])); // v9 accumulator
        assert!(!v9_dead(&[0xd75a_0009, 0x0436_1344])); // v9 IJ
        assert!(v9_dead(&[0xd75a_0009, 0x0436_0344, 0xd75a_4009, 0x0436_0344, 0x7e00_0309]));
        // Both paths reach the mix. Only one overwrites the low half.
        assert!(!v9_dead(&[
            0xbf84_0003, 0xd75a_0009, 0x0436_0344, 0xbf82_0002,
            0xd75a_4009, 0x0436_0344, 0xcc20_000c, 0x8a02_1909,
        ]));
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
