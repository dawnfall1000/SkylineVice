//! Conservative NGG entry-register proof for bodies with loops.
//!
//! The original entry-block scan can't see even the unconditional M0 write
//! immediately before a relative read when they sit in a loop. A may-be-entry
//! set with a union at every join handles both forward edges and back edges.
use crate::cfg::Cfg;
use crate::decode::Program;
use anyhow::{Result, ensure};

#[derive(Clone, Copy, PartialEq, Eq)]
struct State {
    sgprs: u128,
    vgprs: u128,
    full_exec: bool,
}

pub(super) fn prove(
    prog: &Program,
    cfg: &Cfg,
    prologue_block: usize,
    first: usize,
    sgprs: u128,
    vgprs: u128,
) -> Result<()> {
    let mut entry = vec![None; cfg.blocks.len()];
    entry[prologue_block] = Some(State {
        sgprs,
        vgprs,
        full_exec: true,
    });
    let mut work = vec![prologue_block];
    while let Some(b) = work.pop() {
        let block = &cfg.blocks[b];
        let Some(mut s) = entry[b] else { continue };
        let start = if b == prologue_block {
            first
        } else {
            block.first
        };
        for i in &prog.ins[start..=block.last] {
            let a = super::register_access(i).ok_or_else(|| {
                anyhow::anyhow!("register model does not know {} at {:#x}", i.name, i.pc)
            })?;
            let r = if a.sread & s.sgprs != 0 {
                Some(format!("s{}", (a.sread & s.sgprs).trailing_zeros()))
            } else if a.vread[0] & s.vgprs != 0 {
                Some(format!("v{}", (a.vread[0] & s.vgprs).trailing_zeros()))
            } else {
                None
            };
            if let Some(r) = r {
                return Err(super::unavailable(i, r));
            }
            s.sgprs &= !a.swrite;
            if s.full_exec {
                s.vgprs &= !a.vwrite[0];
            }
            s.full_exec &= a.swrite & (3 << 126) == 0;
        }
        for &to in &block.succ {
            ensure!(
                to != prologue_block && cfg.blocks[to].first >= first,
                "control flow re-enters the NGG prologue"
            );
            let merged = match entry[to] {
                Some(p) => State {
                    sgprs: p.sgprs | s.sgprs,
                    vgprs: p.vgprs | s.vgprs,
                    full_exec: p.full_exec && s.full_exec,
                },
                None => s,
            };
            if entry[to] != Some(merged) {
                entry[to] = Some(merged);
                work.push(to);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_local_getpc_defines_both_halves_before_use() {
        let check = |write| {
            let words: [u32; 7] = [
                0xbf80_0000, 0xbf82_0000, write,
                0x8004_0481, // s_add_u32 s4, 1, s4
                0x8205_0580, // s_addc_u32 s5, 0, s5
                0xbf85_fffc, 0xbf81_0000,
            ];
            let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let p = crate::decode::decode_program_general(&bytes).unwrap();
            let cfg = crate::cfg::build(&p).unwrap();
            assert_eq!(cfg.loops.len(), 1);
            prove(&p, &cfg, 0, 1, 3 << 4, 0)
        };
        assert!(check(0xbe84_1f00).is_ok());
        assert!(check(0xbf80_0000).is_err());
    }

    #[test]
    fn m0_must_be_defined_on_the_loop_entry_and_backedge() {
        let check = |write| {
            let words: [u32; 6] = [
                0xbf80_0000, // placeholder for already checked prologue
                0xbf82_0000, // s_branch +0; loop starts at 8
                write,
                0x7e1e_8704, // v_movrels_b32 v15, v4
                0xbf85_fffd, // s_cbranch_scc1 -> 8
                0xbf81_0000, // s_endpgm
            ];
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let p = crate::decode::decode_program_general(&code).unwrap();
            let cfg = crate::cfg::build(&p).unwrap();
            assert_eq!(cfg.loops.len(), 1);
            prove(&p, &cfg, 0, 1, 1 << crate::decode::M0, 0)
        };
        assert!(check(0xbefc_0304).is_ok()); // s_mov_b32 m0, s4
        assert!(check(0xbf80_0000).unwrap_err().to_string().contains("s124"));
    }
}
