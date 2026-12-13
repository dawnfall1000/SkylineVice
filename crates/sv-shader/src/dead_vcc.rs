//! Drop unused scalar mask updates before resource reflection and wave projection.
//! CS1430 loads a T# at +A8. Dead ANDs at +D8/+DC would otherwise
//! classify that descriptor as ordinary numeric data as well as an image.
use crate::decode::{Enc, Inst, Program, S_NOP_0};
use crate::{cfg, regs};

// Keep the VCC halves separate: overwriting VCC_LO does not kill VCC_HI.
const VCC: u8 = 3;
const SCC: u8 = 4;
const ALL: u8 = VCC | SCC;

fn flags(sgprs: u128, scc: bool) -> u8 {
    ((sgprs >> 106) as u8 & VCC) | if scc { SCC } else { 0 }
}

fn candidate(i: &Inst) -> bool {
    // One word, ordinary aligned register pairs or VCC only. Do not
    // discard literals, special-register reads, or writes to other masks.
    let pair = |r: u32| r <= 106 && r & 1 == 0;
    i.enc == Enc::SOP2
        && i.name == "s_and_b64"
        && i.nw == 1
        && i.sdst7() == 106
        && pair(i.w[0] & 255)
        && pair(i.w[0] >> 8 & 255)
}

#[derive(Clone, Copy)]
struct Effect {
    reads: u8,
    writes: u8,
    removable: bool,
}

impl Effect {
    fn of(i: &Inst) -> Self {
        let Some(a) = regs::access(i) else {
            return Self {
                reads: ALL,
                writes: 0,
                removable: false,
            };
        };
        Self {
            reads: flags(a.sread, a.scc_read),
            writes: flags(a.swrite, a.scc_write),
            removable: candidate(i) && a.swrite == 3u128 << 106 && a.scc_write,
        }
    }

    fn before(self, after: u8) -> u8 {
        if self.removable && after == 0 {
            // A dead update cannot by itself keep an earlier update live.
            0
        } else {
            self.reads | (after & !self.writes)
        }
    }
}

/// Called for compute and fetch-expanded Wave64 vertices. Keep original PCs, branch offsets,
/// decode stop and instruction count intact.
pub(crate) fn erase(prog: &mut Program) -> usize {
    if !prog.ins.iter().any(candidate) {
        return 0;
    }
    let Ok(graph) = cfg::build(prog) else {
        return 0;
    };
    let effects: Vec<_> = prog
        .ins
        .iter()
        .take(graph.end_index)
        .map(Effect::of)
        .collect();
    let mut entry = vec![0u8; graph.blocks.len()];
    let live_out =
        |b: &cfg::Block, entry: &[u8]| b.succ.iter().fold(0u8, |live, &s| live | entry[s]);
    // Monotone least fixed point. Each block gains at most three bits.
    // Mutating instructions before convergence would miss back-edge uses.
    loop {
        let mut changed = false;
        for &idx in graph.rpo.iter().rev() {
            let b = &graph.blocks[idx];
            let mut live = live_out(b, &entry);
            for effect in effects[b.first..=b.last].iter().rev() {
                live = effect.before(live);
            }
            if entry[idx] != live {
                entry[idx] = live;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut erased = 0;
    for b in &graph.blocks {
        let mut live = live_out(b, &entry);
        for idx in (b.first..=b.last).rev() {
            let effect = effects[idx];
            if effect.removable && live == 0 {
                let i = &mut prog.ins[idx];
                *i = Inst {
                    pc: i.pc,
                    enc: Enc::SOPP,
                    op: 0,
                    name: "s_nop",
                    w: [S_NOP_0, 0, 0, 0, 0],
                    nw: 1,
                };
                erased += 1;
            }
            live = effect.before(live);
        }
    }
    erased
}

#[cfg(test)]
mod tests {
    use super::*;

    const AND: u32 = 0x87ea_6a00;
    const END: u32 = 0xbf81_0000;
    const CMP: u32 = 0xbf0a_0c0d;

    fn program(words: &[u32]) -> Program {
        let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        crate::decode::decode_program_general(&bytes).unwrap()
    }

    #[test]
    fn dead_mask_chain_in_loop_preserves_pcs() {
        // SCC is redefined on entry to the loop and VCC is used only
        // by the two updates themselves, including across iterations.
        let mut p = program(&[CMP, 0xbf84_0003, AND, AND, 0xbf82_fffb, END]);
        assert_eq!(erase(&mut p), 2);
        for i in [2, 3] {
            assert_eq!(p.ins[i].w[0], S_NOP_0);
            assert_eq!(p.ins[i].pc, 4 * i as u32);
            assert_eq!(p.ins[i].nw, 1);
        }
        assert_eq!(p.ins[4].branch_target(), 0);
        assert_eq!(erase(&mut p), 0);
    }

    #[test]
    fn either_flag_read_only_on_next_iteration_keeps_both_updates() {
        for branch in [0xbf84_0003, 0xbf86_0003] {
            let mut p = program(&[branch, AND, AND, 0xbf82_fffc, END]);
            assert_eq!(erase(&mut p), 0);
        }
    }

    #[test]
    fn live_on_one_successor_or_only_in_high_half() {
        for branch in [0xbf85_0001, 0xbf87_0001] {
            let mut p = program(&[AND, 0xbf88_0001, END, branch, S_NOP_0, END]);
            assert_eq!(erase(&mut p), 0);
        }
        // s_mov_b32 vcc_lo, 0; s_mov_b32 s0, vcc_hi
        let mut p = program(&[AND, 0xbeea_0380, 0xbe80_036b, END]);
        assert_eq!(erase(&mut p), 0);
    }

    #[test]
    fn preserve_special_operands_unknown_access_and_broken_cfg() {
        for word in [0x87fe_6a00, 0x87ea_7e00, 0x87ea_6a7c, 0x87ea_6a01] {
            assert_eq!(erase(&mut program(&[word, END])), 0);
        }
        let mut unknown = program(&[AND, 0xbe80_0300, END]);
        unknown.ins[1].name = "s_movrels_b32";
        assert!(regs::access(&unknown.ins[1]).is_none());
        assert_eq!(erase(&mut unknown), 0);
        let mut broken = program(&[AND, END]);
        broken.ins.pop();
        assert_eq!(erase(&mut broken), 0);
        assert_eq!(broken.ins[0].w[0], AND);
    }
}
