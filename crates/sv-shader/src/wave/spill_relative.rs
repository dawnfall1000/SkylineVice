//! Bound the relative source window of the compiler's single-block gather waterfall.
//! Keep the stage-independent `regs` model conservative: only the spill proof consumes these bounds.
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
}

impl Slice<'_> {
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
                ("v_lshl_add_u32", Enc::VOP3)
                    if plain3 && i.vop3_src_raw(0) == i.vop3_src_raw(2) =>
                {
                    let shift = self.src(b, k, i, i.vop3_src_raw(1))?;
                    let xs = self.src(b, k, i, i.vop3_src_raw(0))?;
                    combine(xs, shift, |x, n| x.wrapping_shl(n).wrapping_add(x))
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

pub(super) fn prove(p: &Program, cfg: &Cfg) -> Sources {
    let mut sources = Sources::new();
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
        let scalar = (read.w[0] >> 17) & 127;
        if !scalar_move(&p.ins[head + 2], "s_mov_b32", M0, scalar) {
            continue;
        }
        let tail = block.last - 2;
        if tail <= head + 3 {
            continue;
        }
        let remove = &p.ins[tail];
        let mask = remove.sdst7();
        if remove.enc != Enc::SOP2
            || remove.name != "s_andn2_b64"
            || mask >= 104
            || mask & 1 != 0
            || (mask..=mask + 1).contains(&scalar)
            || remove.w[0] & 0xffff != (mask | (126 << 8))
            || !scalar_move(&p.ins[tail + 1], "s_mov_b64", 126, mask)
        {
            continue;
        }
        // The pending mask is initialized from EXEC and every backedge removes
        // exactly the current partition. The preheader cannot change EXEC or
        // the saved mask between this capture and entry into the header.
        let mut captured = false;
        for i in p.ins[pb.first..=pb.last].iter().rev() {
            if scalar_move(i, "s_mov_b64", mask, 126) {
                captured = true;
                break;
            }
            if exec_effect(i) != ExecEffect::None
                || crate::regs::access(i).is_none_or(|a| a.writes_s(mask) || a.writes_s(mask + 1))
            {
                break;
            }
        }
        if !captured
            || !(head + 3..tail).all(|k| {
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
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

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
        prove(&p, &crate::cfg::build(&p).unwrap())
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
