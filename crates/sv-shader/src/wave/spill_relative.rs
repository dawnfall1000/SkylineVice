//! Bound the relative source window of the compiler's single-block gather waterfall.
//! Keep the stage-independent `regs` model conservative. The spill proof uses the bounded sources,
//! and the Wave32 ancillary proof can query the corresponding pending-mask captures.
use super::{ExecEffect, exec_effect, vgpr_writes};
use crate::cfg::{Cfg, CondKind, Term};
use crate::decode::{Enc, Inst, M0, Program, Src, src9};
use std::collections::{BTreeMap, BTreeSet};

const MAX_VALUES: usize = 16;
type Values = BTreeSet<u32>;
pub(super) type Sources = BTreeMap<usize, Values>;

struct Slice<'a> {
    p: &'a Program,
    cfg: &'a Cfg,
    budget: usize,
    wave32: bool,
}

impl Slice<'_> {
    // PS6183 1094..10C0 and PS6165 12A4..12CC. For finite integral
    // f = floor(x), f - 2*trunc(f/2) is in {-1, 0, 1}. The power-of-two
    // scales are exact, even for large f. Nonfinite inputs leave NaN.
    // Both CPU and SPIR-V f2u map negatives and NaN to zero.
    fn floor_parity(&self, b: usize, before: usize, r: u32) -> Option<Values> {
        let mut cursor = (self.cfg.blocks[b].first..before).rev();
        let mut previous = |temp: Option<u32>| {
            for k in cursor.by_ref() {
                let i = &self.p.ins[k];
                if exec_effect(i) != ExecEffect::None {
                    return None;
                }
                if vgpr_writes(i)?.iter().any(|&(first, n)| {
                    let range = first..first + n;
                    range.contains(&r) || temp.is_some_and(|t| range.contains(&t))
                }) {
                    return (i.nw == 1).then_some(i);
                }
            }
            None
        };
        let mac = previous(None)?;
        let t = (mac.w[0] >> 9) & 255;
        if mac.enc != Enc::VOP2 || mac.name != "v_mac_f32" || mac.w[0] & 511 != 245 || t == r {
            return None;
        }
        // The accumulator must still be the same floor used by the
        // multiply. Follow both registers until that multiply is found.
        let trunc = previous(Some(t))?;
        let mul = previous(Some(t))?;
        let floor = previous(None)?;
        if trunc.enc != Enc::VOP1 || trunc.name != "v_trunc_f32"
            || (trunc.w[0] >> 17) & 255 != t || trunc.w[0] & 511 != 256 + t
            || mul.enc != Enc::VOP2 || mul.name != "v_mul_f32"
            || (mul.w[0] >> 17) & 255 != t || mul.w[0] & 511 != 240 || (mul.w[0] >> 9) & 255 != r
            || floor.enc != Enc::VOP1 || floor.name != "v_floor_f32" || floor.w[0] & 511 < 256
        {
            return None;
        }
        Some([0, 1].into())
    }

    fn src(&mut self, b: usize, before: usize, i: &Inst, raw: u32) -> Option<Values> {
        match src9(raw, i.lit()).ok()? {
            Src::K(k, _) => Some([k].into()),
            Src::V(r) => self.vector(b, before, r),
            _ => None,
        }
    }

    fn vector(&mut self, b: usize, before: usize, r: u32) -> Option<Values> {
        self.budget = self.budget.checked_sub(1)?;
        let block = &self.cfg.blocks[b];
        for k in (block.first..before).rev() {
            let i = &self.p.ins[k];
            // Values are about lanes active at the use, not all wave lanes. A
            // widening could activate a lane that missed the defining write.
            if exec_effect(i) == ExecEffect::Widen {
                return None;
            }
            if !vgpr_writes(i)?
                .iter()
                .any(|&(first, n)| (first..first + n).contains(&r))
            {
                continue;
            }
            let a = i.w[0] & 511;
            let c = (i.w[0] >> 9) & 255;
            let plain3 = i.enc == Enc::VOP3 && i.w[0] & 0xff00 == 0 && i.w[1] >> 29 == 0;
            return match (i.name, i.enc) {
                ("v_cndmask_b32", Enc::VOP2) if a == 249 => {
                    let d = i.w[1];
                    if d & 0xff00 != 0x0600 || d & 0x7f7f0000 != 0x06060000 {
                        return None; // full DWORD, no modifiers
                    }
                    let s0 = (d & 255) + if d >> 23 & 1 == 0 { 256 } else { 0 };
                    let s1 = c + if d >> 31 == 0 { 256 } else { 0 };
                    union(self.src(b, k, i, s0)?, self.src(b, k, i, s1)?)
                }
                ("v_cndmask_b32", Enc::VOP2) if !matches!(a, 233 | 234 | 249 | 250) => {
                    union(self.src(b, k, i, a)?, self.src(b, k, i, c + 256)?)
                }
                ("v_cndmask_b32", Enc::VOP3) if plain3 => union(
                    self.src(b, k, i, i.vop3_src_raw(0))?,
                    self.src(b, k, i, i.vop3_src_raw(1))?,
                ),
                ("v_mov_b32", Enc::VOP1) if !matches!(a, 233 | 234 | 249 | 250) => {
                    self.src(b, k, i, a)
                }
                ("v_or_b32", Enc::VOP2) if !matches!(a, 233 | 234 | 249 | 250) => combine(
                    self.src(b, k, i, a)?,
                    self.src(b, k, i, c + 256)?,
                    |a, b| a | b,
                ),
                ("v_ffbl_b32", Enc::VOP1) if !matches!(a, 233 | 234 | 249 | 250) => Some(
                    self.src(b, k, i, a)?
                        .into_iter()
                        .map(|m| if m == 0 { u32::MAX } else { m.trailing_zeros() })
                        .collect(),
                ),
                ("v_cvt_u32_f32", Enc::VOP1) if self.wave32 && i.nw == 1 && a == 256 + r => {
                    self.floor_parity(b, k, r)
                }
                ("v_lshl_add_u32", Enc::VOP3) if plain3 && i.w[1] >> 27 == 0 => {
                    let shift = self.src(b, k, i, i.vop3_src_raw(1))?;
                    let xs = self.src(b, k, i, i.vop3_src_raw(0))?;
                    if i.vop3_src_raw(0) == i.vop3_src_raw(2) {
                        // Keep the correlation: (x << 1) + x is 3*x.
                        combine(xs, shift, |x, n| x.wrapping_shl(n).wrapping_add(x))
                    } else if self.wave32 && i.vop3_src_raw(1) == 129 {
                        let ys = self.src(b, k, i, i.vop3_src_raw(2))?;
                        combine(xs, ys, |x, y| x.wrapping_shl(1).wrapping_add(y))
                    } else {
                        None
                    }
                }
                _ => None,
            };
        }
        if self.cfg.rpo.first() == Some(&b) || block.pred.is_empty() {
            return None;
        }
        let mut values = Values::new();
        for &pred in &block.pred {
            values = union(
                values,
                self.vector(pred, self.cfg.blocks[pred].last + 1, r)?,
            )?;
        }
        Some(values)
    }
}

fn union(mut a: Values, b: Values) -> Option<Values> {
    a.extend(b);
    (a.len() <= MAX_VALUES).then_some(a)
}

fn combine(a: Values, b: Values, f: impl Fn(u32, u32) -> u32) -> Option<Values> {
    let mut values = Values::new();
    for x in a {
        for &y in &b {
            values.insert(f(x, y));
            if values.len() > MAX_VALUES {
                return None;
            }
        }
    }
    Some(values)
}

fn scalar_move(i: &Inst, name: &str, dst: u32, src: u32) -> bool {
    i.enc == Enc::SOP1 && i.name == name && i.sdst7() == dst && i.w[0] & 255 == src
}

pub(super) fn prove(p: &Program, cfg: &Cfg, wave32: bool) -> Sources {
    prove_inner(p, cfg, wave32, |_, _| {})
}

pub(super) fn preheaders(p: &Program, cfg: &Cfg) -> BTreeMap<usize, usize> {
    let mut captures = BTreeMap::new();
    prove_inner(p, cfg, true, |read, save| { captures.insert(read, save); });
    captures
}

fn prove_inner(p: &Program, cfg: &Cfg, wave32: bool, mut capture: impl FnMut(usize, usize)) -> Sources {
    let mut sources = Sources::new();
    let (remove_op, mov_op) = if wave32 {
        ("s_andn2_b32", "s_mov_b32")
    } else {
        ("s_andn2_b64", "s_mov_b64")
    };
    for (b, block) in cfg.blocks.iter().enumerate() {
        // Only a one-block waterfall with a unique, adjacent preheader.
        let Term::Cond {
            kind: CondKind::Scc1,
            taken,
            fall,
        } = block.term
        else {
            continue;
        };
        if taken != b || fall == b || block.pred.len() != 2 || block.last < block.first + 6 {
            continue;
        }
        let Some(&pre) = block.pred.iter().find(|&&q| q != b) else {
            continue;
        };
        let pb = &cfg.blocks[pre];
        if pb.term != Term::Fall(b) || pb.last + 1 != block.first {
            continue;
        }
        let mut head = block.first;
        if p.ins[head].name == "s_waitcnt" {
            head += 1;
        }
        let read = &p.ins[head];
        if crate::wave::waterfall::waterfall_compare(p, head) != Some(head + 1)
            || p.ins[head + 1].name != "v_cmpx_eq_u32"
        {
            continue;
        }
        let reg = (read.w[0] & 511) - 256;
        let scalar = (read.w[0] >> 17) & 255;
        if scalar >= 128 || (wave32 && scalar >= 104)
            || !scalar_move(&p.ins[head + 2], "s_mov_b32", M0, scalar)
        {
            continue;
        }
        let tail = block.last - 2;
        if tail <= head + 3 {
            continue;
        }
        let remove = &p.ins[tail];
        let mask = remove.sdst7();
        // PS4618 0e84 saves EXEC_LO in s101. Its neighbour is an independent
        // scalar. Only the Wave64 form requires an even, two-word mask.
        let aliases = |r| r == mask || (!wave32 && r == mask + 1);
        if remove.enc != Enc::SOP2
            || remove.name != remove_op
            || mask >= 104
            || (!wave32 && mask & 1 != 0)
            || aliases(scalar)
            || remove.w[0] & 0xffff != (mask | (126 << 8))
            || !scalar_move(&p.ins[tail + 1], mov_op, 126, mask)
        {
            continue;
        }
        // The pending mask is initialized from EXEC and every backedge removes
        // exactly the current partition. The preheader cannot change EXEC or
        // the saved mask between this capture and entry into the header.
        let mut captured = None;
        let mut copied = None;
        for j in (pb.first..=pb.last).rev() {
            let i = &p.ins[j];
            if let Some((at, src)) = copied {
                // PS6183 1088 sets EXEC_LO from s17, then 10A0 copies
                // s17 to s18. Report 10A0: EXEC is live at that point,
                // whereas at 1088 the previous EXEC still reaches the move.
                if scalar_move(i, mov_op, 126, src) {
                    captured = Some(at);
                    break;
                }
                if crate::regs::access(i).is_none_or(|a| a.writes_s(src)) {
                    break;
                }
            } else if scalar_move(i, mov_op, mask, 126) {
                captured = Some(j);
                break;
            } else if wave32 && i.enc == Enc::SOP1 && i.name == mov_op && i.sdst7() == mask {
                let src = i.w[0] & 255;
                if src >= 104 || src == mask {
                    break;
                }
                copied = Some((j, src));
                continue;
            }
            // swrite can omit conditional SALU destinations. Only admit
            // known straight-line operations in the new Wave32 preheader.
            if (wave32 && !matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC)
                && !matches!(i.name, "s_mov_b32" | "s_waitcnt" | "s_nop"))
                || exec_effect(i) != ExecEffect::None
                || crate::regs::access(i).is_none_or(|a| a.writes_s(mask) || (!wave32 && a.writes_s(mask + 1)))
            {
                break;
            }
        }
        let Some(saved) = captured else { continue };
        if !(head + 3..tail).all(|k| {
                let i = &p.ins[k];
                i.name == "v_movrels_b32"
                    && i.enc == Enc::VOP1
                    && i.nw == 1
                    && i.w[0] & 511 >= 256
                    && (i.w[0] >> 17) & 255 != reg
            })
        {
            continue;
        }
        let Some(offsets) = (Slice {
            p,
            cfg,
            budget: 128,
            wave32,
        })
        .vector(pre, pb.last + 1, reg) else {
            continue;
        };
        for k in head + 3..tail {
            let base = (p.ins[k].w[0] & 511) - 256;
            // Allocation is not available here, so always include the v0
            // fallback (even when the offset falls inside the architectural file).
            let mut possible = Values::from([0]);
            possible.extend(
                offsets
                    .iter()
                    .filter_map(|&off| base.checked_add(off))
                    .filter(|&r| r < 256),
            );
            sources.insert(k, possible);
            capture(k, saved);
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    // PS4618 0e80..0f50 with unrelated preheader operations removed.
    // Select 8..11, optionally OR 4, then 3 * first-set-bit -> 0/3/6/9.
    const GATHER32: [u32; 26] = [
        0xbee4_037e, 0xbee5_037e, 0xbf8c_3f70,
        0x0229_12f9, 0x8686_0688, 0x022d_16f9, 0x8686_068a,
        0xd501_0014, 0x001e_2d14, 0x382c_2884, 0xd501_0016, 0x0042_2d14,
        0x7e2e_7516, 0xd746_0016, 0x045d_0317,
        0x7e24_0516, 0x7da4_2c12, 0xbefc_0312,
        0x7e26_8704, 0x7e34_8705, 0x7e24_8706,
        0x8a65_7e65, 0xbefe_0365, 0xbf85_fff7, 0xbefe_0364, 0xbf81_0000,
    ];

    fn decode(ws: &[u32]) -> (Program, Cfg) {
        let bytes: Vec<_> = ws.iter().copied().flat_map(u32::to_le_bytes).collect();
        let p = crate::decode::decode_program_general(&bytes).unwrap();
        let cfg = crate::cfg::build(&p).unwrap();
        (p, cfg)
    }

    // PS6183 1088..10F8. Two parity bits select a three-component row.
    const PARITY32: [u32; 30] = [
        0xbefe_0311, 0xbe90_03ff, 0xbe7d_c8b8, 0x7e7a_494a, 0x7e76_494b,
        0x7e9c_0281, 0xbe92_0311, 0x107e_7af0, 0x107c_76f0, 0x7e7e_433f,
        0x7e7c_433e, 0x3e7a_7ef5, 0x3e76_7cf5, 0x7e7a_0f3d, 0x7e76_0f3b,
        0xd746_003b, 0x04ed_033d, 0xd746_003d, 0x04ed_033b, 0x7e26_053d,
        0x7da4_7a13, 0xbefc_0313, 0x7e80_8700, 0x7e7c_8701, 0x7e7e_8702,
        0x8a12_7e12, 0xbefe_0312, 0xbf85_fff7, 0xbefe_0311, 0xbf81_0000,
    ];

    #[test]
    fn wave32_parity_gather_uses_only_four_triples() {
        let (p, cfg) = decode(&PARITY32);
        assert_eq!(prove(&p, &cfg, true), Sources::from([
            (19, Values::from([0, 3, 6, 9])),
            (20, Values::from([0, 1, 4, 7, 10])),
            (21, Values::from([0, 2, 5, 8, 11])),
        ]));
        assert_eq!(preheaders(&p, &cfg), BTreeMap::from([(19, 5), (20, 5), (21, 5)]));
        assert!(prove(&p, &cfg, false).is_empty());
    }

    #[test]
    fn wave32_parity_gather_rejects_changed_masks_and_arithmetic() {
        let reject = |words: &[u32]| {
            let (p, cfg) = decode(words);
            assert!(prove(&p, &cfg, true).is_empty(), "{words:x?}");
            assert!(preheaders(&p, &cfg).is_empty());
        };
        for (index, replacement) in [
            (0, 0xbefe_0310), (5, 0xbe91_0380), (5, 0xbefe_0310), // s17 or EXEC changes
            (6, 0xbe92_0310), (6, 0xbe92_0312), // wrong pending source or self-copy
            (7, 0x107e_7af1), (8, 0x107c_7af0), // wrong factor or other floor
            (9, 0x7e7e_433e), (11, 0x3e7a_7ef4), (13, 0x7e7a_0f3b),
            (15, 0xd746_803b), (16, 0x24ed_033d), (18, 0x0ced_033b), // clamp, negate, omod
        ] {
            let mut changed = PARITY32;
            changed[index] = replacement;
            reject(&changed);
        }
        for clobber in [0x7e7a_0280, 0x7e7e_0280, 0xbe92_0380, 0xbefe_0310] {
            let mut changed = PARITY32.to_vec();
            changed.insert(9, clobber); // floor, temporary, pending mask or EXEC
            reject(&changed);
        }
    }

    #[test]
    fn wave32_relative_gather_bounds_each_source_and_preserves_odd_mask() {
        let (p, cfg) = decode(&GATHER32);
        assert_eq!(prove(&p, &cfg, true), Sources::from([
            (13, Values::from([0, 4, 7, 10, 13])),
            (14, Values::from([0, 5, 8, 11, 14])),
            (15, Values::from([0, 6, 9, 12, 15])),
        ]));
        assert_eq!(preheaders(&p, &cfg), BTreeMap::from([(13, 1), (14, 1), (15, 1)]));
        assert!(prove(&p, &cfg, false).is_empty());
        let mut neighbor = GATHER32;
        neighbor[2] = 0xbee6_0380; // s102 is not part of Wave32's s101
        let (p, cfg) = decode(&neighbor);
        assert_eq!(preheaders(&p, &cfg).len(), 3);
    }

    #[test]
    fn wave32_relative_gather_rejects_mixed_widths_clobbers_and_unknown_keys() {
        for (index, replacement) in [
            (1, 0xbee5_047e), (21, 0x8ae5_7e65), (22, 0xbefe_0465),
            (2, 0xbee5_0380), (2, 0x8565_8180), (2, 0xbefe_0307),
            (4, 0x8686_0488), // partial SDWA destination
            (19, 0x7e2c_8705), // overwrites key VGPR
            (21, 0x8a65_7e64), // removes from a different mask
        ] {
            let mut changed = GATHER32;
            changed[index] = replacement;
            let (p, cfg) = decode(&changed);
            assert!(prove(&p, &cfg, true).is_empty(), "word {index}");
            assert!(preheaders(&p, &cfg).is_empty(), "word {index}");
        }
        let mut alias = GATHER32;
        alias[15..18].copy_from_slice(&[0x7eca_0516, 0x7da4_2c65, 0xbefc_0365]);
        let (p, cfg) = decode(&alias);
        assert!(prove(&p, &cfg, true).is_empty());
    }

    fn gather(key_source: u32) -> Sources {
        let words = [
            0x7e6e_0200 | key_source, // v_mov_b32 v55, <key>
            0xbed4_047e,              // s_mov_b64 s[84:85], exec
            0x7e08_0537,              // v_readfirstlane_b32 s4, v55
            0x7da4_6e04,              // v_cmpx_eq_u32 exec, s4, v55
            0xbefc_0304,              // s_mov_b32 m0, s4
            0x7e34_8703,              // v_movrels_b32 v26, v3
            0x8ad4_7e54,              // s_andn2_b64 s[84:85], s[84:85], exec
            0xbefe_0454,              // s_mov_b64 exec, s[84:85]
            0xbf85_fff9,              // s_cbranch_scc1 to v_readfirstlane_b32
            0xbf81_0000,              // s_endpgm
        ];
        let bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let p = crate::decode::decode_program_general(&bytes).unwrap();
        prove(&p, &crate::cfg::build(&p).unwrap(), false)
    }

    #[test]
    fn relative_read_keeps_v0_plus_the_proven_source() {
        assert_eq!(gather(134).get(&5), Some(&Values::from([0, 9]))); // key = 6
        assert_eq!(gather(193).get(&5), Some(&Values::from([0]))); // key = -1
    }

    #[test]
    fn relative_read_with_unknown_key_keeps_conservative_model() {
        assert!(gather(0).is_empty()); // key = s0
    }
}
