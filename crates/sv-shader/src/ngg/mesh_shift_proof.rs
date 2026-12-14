//! Correlate repeated tests of one entry USER shift field for the
//! scalar definedness proof only. No shader instruction or emitted edge
//! is rewritten, and both outcomes must independently be safe.
use super::{dead_sgprs, selector_origin};
use crate::cfg::{Block, Cfg, CondKind, Term};
use crate::decode::{Enc, Inst, Program};

fn neutral(i: &Inst) -> bool {
    match i.enc {
        Enc::SOPP => matches!(i.name, "s_waitcnt" | "s_nop"),
        Enc::SOP2 => matches!(i.name, "s_mul_i32" | "s_mul_hi_u32"),
        Enc::VOP1
        | Enc::VOP2
        | Enc::VOP3
        | Enc::VOP3P
        | Enc::VOPC
        | Enc::SMEM
        | Enc::DS
        | Enc::MUBUF
        | Enc::MTBUF
        | Enc::MIMG
        | Enc::FLAT => crate::vs_inputs::access(i).is_some(),
        _ => false,
    }
}

// Return successors indexed by the unsigned comparison result [false, true].
// Stop at the first unproved instruction and never search past the block entry.
fn successors(prog: &Program, block: &Block) -> Option<(u32, [usize; 2])> {
    let Term::Cond { kind, taken, fall } = block.term else {
        return None;
    };
    let edges = match kind {
        CondKind::Scc0 => [taken, fall],
        CondKind::Scc1 => [fall, taken],
        _ => return None,
    };
    let test = (block.first..block.last)
        .rev()
        .find(|&idx| !neutral(&prog.ins[idx]))?;
    let cmp = &prog.ins[test];
    let src = cmp.w[0] & 0xff;
    if cmp.enc != Enc::SOPC
        || cmp.name != "s_cmp_gt_u32"
        || cmp.nw != 2
        || cmp.w[0] & !0xff != 0xbf08_ff00
        || cmp.w[1] != 0x1fff_ffff
        || src >= 106
    {
        return None;
    }
    // A copy in a predecessor is valid only if every reaching definition
    // traces to the same entry word, including across conditional joins.
    let origin = selector_origin(prog, test, prog.ins[block.last].pc, src)?;
    Some((origin, edges))
}

pub(super) fn prove(prog: &Program, cfg: &Cfg, user: u32) -> bool {
    // Prop batches test USER[8], while ordinary models test USER[10].
    // Only tests of the same proven entry value may share a truth value.
    let mut groups = std::collections::BTreeMap::<u32, Vec<_>>::new();
    for (idx, block) in cfg.blocks.iter().enumerate() {
        if let Some((origin, pair)) = successors(prog, block)
            && origin < user
        {
            groups.entry(origin).or_default().push((idx, pair));
        }
    }
    groups
        .values()
        .any(|edges| edges.len() >= 2 && prove_group(prog, cfg, user, edges))
}

fn prove_group(prog: &Program, cfg: &Cfg, user: u32, edges: &[(usize, [usize; 2])]) -> bool {
    // prove_defined follows only Term. Preserve the full graph's indexing
    // and instruction ranges, including every read before each branch.
    let mut proof = Cfg {
        blocks: cfg.blocks.clone(),
        rpo: cfg.rpo.clone(),
        idom: cfg.idom.clone(),
        loops: cfg.loops.clone(),
        end_index: cfg.end_index,
    };
    for outcome in [0, 1] {
        for &(idx, pair) in edges {
            proof.blocks[idx].term = Term::Jump(pair[outcome]);
        }
        if !matches!(
            crate::vs_inputs::prove_defined(prog, &proof, 0, 0, dead_sgprs(user), &[]),
            Ok(Ok(()))
        ) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(src: u32, branch: u32) -> Vec<u32> {
        vec![
            0xbea6_0312, // s_mov_b32 s38, s18
            0xbf08_ff00 | src,
            0x1fff_ffff,
            0xbf80_0000,
            branch,
            0xbe98_0381, // s_mov_b32 s24, 1
            0xbf80_0000, // intervening instruction
            0xbf08_ff00 | src,
            0x1fff_ffff,
            0xbf8c_007f,
            branch,
            0xbe99_0318, // s_mov_b32 s25, s24
            0xbf81_0000,
        ]
    }

    fn program(words: &[u32]) -> (Program, Cfg) {
        let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let p = crate::decode(&bytes).unwrap();
        let cfg = crate::cfg::build(&p).unwrap();
        (p, cfg)
    }

    #[test]
    fn shift_tests_correlate_both_polarities_and_copied_user_words() {
        for src in [18, 38] {
            for branch in [0xbf84_0001, 0xbf85_0001] {
                let (p, cfg) = program(&fixture(src, branch));
                let original = || {
                    crate::vs_inputs::prove_defined(&p, &cfg, 0, 0, dead_sgprs(11), &[]).unwrap()
                };
                assert!(original().is_err());
                assert!(prove(&p, &cfg, 11));
                assert!(original().is_err());
                assert!(!prove(&p, &cfg, 10));
            }
        }
    }

    #[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
    #[test]
    #[ignore = "requires a local retail shaders.rpf via SKYLINEVICE_SHADERS_RPF"]
    fn mounted_prop_shadow_shift() -> anyhow::Result<()> {
        use crate::StageKey;
        use anyhow::Context;
        use std::io::{Read, Seek, SeekFrom};
        use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
        let mut file = std::fs::File::open(std::env::var("SKYLINEVICE_SHADERS_RPF")?)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("decode: {e:?}"))?;
        for ordinal in [1849, 1850, 1852] {
            let program = catalog.stages[0][ordinal as usize]
                .program
                .as_ref()
                .context("missing program")?;
            let input = crate::fxdb::extracted_stage_input(
                StageKey { family: 0, ordinal },
                &catalog.bytes()[program.header.clone()],
                &catalog.bytes()[program.code.clone()],
                None,
            )?;
            let prog = crate::decode(input.code)?;
            let cfg = crate::cfg::build(&prog)?;
            assert!(
                prove(&prog, &cfg, u32::from(input.user_sgprs)),
                "prop stage {ordinal}"
            );
            if matches!(ordinal, 1849 | 1850) {
                let sel =
                    super::super::mesh_list_selector(&input)?.context("missing outer selector")?;
                assert_eq!((sel.user_dword, sel.mask), (8, 1 << 28));
                let mut reflection = crate::reflect::ReflectOptions::default();
                reflection
                    .runtime_typed_vsharp
                    .insert(super::super::LIST_TABLE.into(), crate::Comp::Uint);
                let lowered = super::super::lower_mesh_list_stage(
                    &input,
                    &crate::Options::default(),
                    &reflection,
                )?;
                assert!(lowered.required_zero_user_bits.is_empty());
            }
        }
        Ok(())
    }

    #[test]
    fn prop_batch_shift_uses_user_eight_only_when_declared() {
        let mut words = fixture(16, 0xbf84_0001);
        words[0] = 0xbea6_0310;
        let (p, cfg) = program(&words);
        assert!(prove(&p, &cfg, 9));
        assert!(!prove(&p, &cfg, 8));
        words[7] = 0xbf08_ff12;
        let (p, cfg) = program(&words);
        assert!(!prove(&p, &cfg, 11));
    }

    #[test]
    fn shift_proof_rejects_clobbers_different_literals_and_uncovered_reads() {
        for (index, word) in [
            (3, 0xbf0d_9c12),  // SCC replaced by a bit test
            (6, 0xbea6_0380),  // selector overwritten
            (7, 0xbf08_ff11),  // different entry word
            (8, 0x1fff_fffe),  // different threshold
            (10, 0xbf85_0001), // opposite polarity: undefined on false
            (11, 0xbe99_031a), // s26 never initialized on true
        ] {
            let mut words = fixture(38, 0xbf84_0001);
            words[index] = word;
            let (p, cfg) = program(&words);
            assert!(!prove(&p, &cfg, 11), "instruction {index}");
        }
    }
}
