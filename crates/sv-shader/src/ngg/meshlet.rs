//! Static evidence for retail fast-launch meshlet wrappers. This recognizes the connectivity
//! export, not the title's vertex body, resource bindings or per-workgroup mesh selection.
use super::{is_prim_export, words_match};
use crate::decode::{Enc, Inst, Program};
use anyhow::{Result, bail, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Topology {
    /// A TRI word is loaded from a buffer and repacked from 7-bit source indices into 9-bit EXP slots.
    TableTriangle { load_pc: u32 },
    /// Each extracted index receives a live base before packing. Only the GPU
    /// path executes these adds, so table_triangle_indices alone cannot decode it.
    BaseAdjustedTriangle { load_pc: u32 },
    /// A second LDS/barrier phase precedes allocation; the primitive payload is generated, not the
    /// table-repack form. The statically linked pass labels these PNTri.
    Generated { second_barrier_pc: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeshletFacts {
    pub distribution_write_pc: u32,
    pub distribution_read_pc: u32,
    pub allocation_pc: u32,
    pub primitive_export_pc: u32,
    pub topology: Topology,
}

/// Classify a decoded wrapper after the caller has verified the FXDB fast-launch context pair.
/// Check reachability so a dead suffix cannot masquerade as a topology operation.
pub fn classify(prog: &Program) -> Result<MeshletFacts> {
    let cfg = crate::cfg::build(prog)?;
    let mut reachable = vec![false; prog.ins.len()];
    for block in &cfg.blocks {
        reachable[block.first..=block.last].fill(true);
    }
    let ops: Vec<_> = (0..prog.ins.len()).filter(|&i| reachable[i]).collect();
    let mut barriers = Vec::new();
    let mut ds = Vec::new();
    let mut send = Vec::new();
    let mut export = Vec::new();
    for &i in &ops {
        let inst = &prog.ins[i];
        match inst.name {
            "s_barrier" => barriers.push(i),
            "s_sendmsg" => send.push(i),
            _ if inst.enc == Enc::DS => ds.push(i),
            _ if is_prim_export(inst) => export.push(i),
            _ => {}
        }
    }
    let [allocation] = send[..] else {
        bail!("expected one reachable GS_ALLOC_REQ")
    };
    let [primitive] = export[..] else {
        bail!("expected one reachable primitive export")
    };
    ensure!(
        allocation < primitive && words_match(&prog.ins[allocation], (0xbf90_0009, None)),
        "primitive export is not preceded by GS_ALLOC_REQ"
    );
    let exp = &prog.ins[primitive];
    ensure!(
        exp.w[0] == 0xf800_0941 && exp.nw == 2 && exp.w[1] <= 0xff,
        "primitive export does not have the one-dword connectivity form at {:#x}",
        exp.pc
    );
    let &[write, read, ..] = ds.as_slice() else {
        bail!("missing initial LDS exchange")
    };
    let Some(&first_barrier) = barriers.first() else {
        bail!("missing distribution barrier")
    };
    let (writer, reader) = (&prog.ins[write], &prog.ins[read]);
    ensure!(
        write < first_barrier
            && first_barrier < read
            && read < allocation
            && writer.name == "ds_write_b32"
            && reader.name == "ds_read_b32"
            && writer.w[0] & 0xffff_0000 == 0xd834_0000
            && reader.w[0] & 0xffff_0000 == 0xd8d8_0000
            && (writer.w[0] ^ reader.w[0]) & 0xffff == 0
            && writer.w[1] == 0x0000_0500,
        "unrecognized distribution LDS write / barrier / read"
    );

    let topology = match &barriers[..] {
        [_] if ds.len() == 2 => table_repack(prog, &cfg, primitive)?,
        [_, b] if read < *b && *b < allocation && ds.len() > 2 => Topology::Generated {
            second_barrier_pc: prog.ins[*b].pc,
        },
        _ => bail!("unrecognized meshlet LDS/barrier schedule at {:#x}", exp.pc),
    };
    Ok(MeshletFacts {
        distribution_write_pc: writer.pc,
        distribution_read_pc: reader.pc,
        allocation_pc: prog.ins[allocation].pc,
        primitive_export_pc: exp.pc,
        topology,
    })
}

fn vgpr(raw: u32) -> Option<u32> {
    (256..512).contains(&raw).then(|| raw - 256)
}

/// Match the connected use-def chain and its EXEC-empty bypass. Registers are allowed to vary,
/// but no fields, load type, def ordering or uses are inferred from the effect/string name.
fn table_repack(prog: &Program, cfg: &crate::cfg::Cfg, at: usize) -> Result<Topology> {
    let err = || {
        anyhow::anyhow!(
            "primitive table repack does not match at {:#x}",
            prog.ins[at].pc
        )
    };
    // Some adjusted wrappers read the predicate at the EXEC-empty join,
    // restore EXEC, then test it. The original form compares at the join.
    let lane_tail = at >= 16 && prog.ins[at - 8].name == "v_or3_b32";
    let adjusted = lane_tail || (at >= 14 && prog.ins[at - 6].name == "v_or3_b32");
    let join = at.checked_sub(if lane_tail { 7 } else { 5 }).ok_or_else(err)?;
    let start = join.checked_sub(if adjusted { 9 } else { 7 }).ok_or_else(err)?;
    let body = cfg
        .blocks
        .iter()
        .position(|b| b.first <= start && b.last == join - 1);
    let tail = cfg.blocks.iter().find(|b| b.first == join && at <= b.last);
    ensure!(
        matches!((body, tail), (Some(body), Some(tail)) if tail.pred.contains(&body)
        && tail.pred.iter().filter(|&&p| p != body).count() == 1
        && tail.pred.iter().filter(|&&p| p != body).all(|&p| {
            let branch = &prog.ins[cfg.blocks[p].last];
            branch.name == "s_cbranch_execz" && branch.branch_target() == prog.ins[join].pc
        })),
        "unrecognized control flow around table repack"
    );
    let [load, wait, mid, high, arithmetic @ .., pack] = &prog.ins[start..join] else {
        return Err(err());
    };
    let [prefix @ .., mask, choose, nop, exp] = &prog.ins[join..=at] else {
        return Err(err());
    };
    let (test, set_exec, predicate_source) = match prefix {
        [test, restore] => (test, restore, None),
        [read, restore, test, delay] => {
            let dst = read.w[0] & 0xff;
            let source = vgpr(read.vop3_src_raw(0)).ok_or_else(err)?;
            let pair = restore.w[0] & 0xff;
            let lane = read.vop3_src_raw(1);
            ensure!(
                read.enc == Enc::VOP3 && read.name == "v_readlane_b32"
                    && dst < 106 && dst != pair && dst != pair + 1
                    && (128..192).contains(&lane)
                    && words_match(read, (0xd760_0000 | dst, Some((lane << 9) | 256 | source)))
                    && words_match(restore, (0xbefe_0400 | pair, None))
                    && words_match(test, (0xbf07_0080 | (dst << 8), None))
                    && words_match(delay, (0xbf80_0000, None)),
                "unrecognized table predicate at {:#x}", read.pc
            );
            // The original lane-7 tail is independently recognized. Other
            // allocations must be scalar spills on every path to this join.
            if lane != 128 + 7 {
                let ops = crate::wave::proven_spill_ops(crate::api::Stage::Mesh, prog, false);
                let slot = (source, lane - 128);
                ensure!(
                    ops.get(&join) == Some(&slot)
                        && ops.range(..join).any(|(&index, &location)| {
                            let write = &prog.ins[index];
                            location == slot && write.name == "v_writelane_b32"
                                && words_match(write, (0xd761_0000 | source,
                                    Some((lane << 9) | write.vop3_src_raw(0))))
                        }),
                    "unproven table predicate v{source} lane {} at {:#x}", slot.1, read.pc
                );
            }
            (test, restore, Some(source))
        }
        _ => return Err(err()),
    };
    let vop3 = |i: &Inst, w0: u32| {
        i.enc == Enc::VOP3 && i.w[0] & !0xff == w0 && i.w[1] & !0x07ff_ffff == 0
    };
    let vsrc = |i: &Inst, k: usize| vgpr(i.vop3_src_raw(k));
    let vd = |i: &Inst| i.w[0] & 0xff;
    let source = (load.w[1] >> 8) & 0xff;
    let packed = vd(pack);
    let exec_pair = set_exec.w[0] & 0xff;
    ensure!(
        load.enc == Enc::MUBUF
            && load.w[0] == 0xe030_100c
            && load.nw == 2
            && words_match(wait, (0xbf8c_3f70, None))
            && vop3(mid, 0xd548_0000)
            && mid.nw == 2
            && vsrc(mid, 0) == Some(source)
            && mid.vop3_src_raw(1) == 135
            && mid.vop3_src_raw(2) == 135
            && vop3(high, 0xd548_0000)
            && high.nw == 2
            && vsrc(high, 0) == Some(source)
            && high.vop3_src_raw(1) == 142
            && high.vop3_src_raw(2) == 135
            && vd(mid) != vd(high)
            && vd(mid) != source
            && test.enc == Enc::SOPC
            && test.name == "s_cmp_lg_u32"
            && test.w[0] & 0xff == 128
            && set_exec.w[0] & !0xff == 0xbefe_0400
            && exec_pair % 2 == 0
            // The adjusted form may save EXEC in VCC. s_mov_b64 reads the
            // pair before s_cselect_b64 replaces VCC for v_cndmask_b32.
            && (exec_pair < 106 || (adjusted && exec_pair == 106))
            && words_match(mask, (0x85ea_8000 | exec_pair, None))
            && choose.enc == Enc::VOP2
            && choose.name == "v_cndmask_b32"
            && choose.nw == 1
            && choose.w[0] & 0x1ff == 128
            && (choose.w[0] >> 9) & 0xff == packed
            && (choose.w[0] >> 17) & 0xff == exp.w[1]
            && words_match(nop, (0xbf80_0000, None)),
        "{}",
        err()
    );
    let load_pc = load.pc;
    let vdst = |i: &Inst| (i.w[0] >> 17) & 0xff;
    let vs1 = |i: &Inst| (i.w[0] >> 9) & 0xff;
    if let [low, add_mid, add_high, add_low] = arithmetic {
        if let Some(predicate) = predicate_source {
            // The readlane source must survive the table work on both edges.
            ensure!(
                ![source, vd(mid), vd(high), vdst(low), vd(add_mid), vd(add_high),
                    vdst(add_low), packed].contains(&predicate),
                "table repack overwrites predicate v{predicate}"
            );
        }
        let base = vsrc(add_mid, 0).ok_or_else(err)?;
        let shifted = |i: &Inst, field: u32, shift: u32| {
            vop3(i, 0xd747_0000)
                && i.nw == 2
                && vsrc(i, 0) == Some(base)
                && vsrc(i, 1) == Some(field)
                && i.vop3_src_raw(2) == 128 + shift
        };
        // BFE and AND still need the load. The base stays live through the
        // final add. Allow in-place updates only after the previous last use.
        ensure!(
            vd(high) != source
                && low.enc == Enc::VOP2
                && low.w[0] & 0xfe00_01ff == 0x3600_00ff
                && low.nw == 2
                && low.lit() == Some(127)
                && vs1(low) == source
                && ![vd(mid), vd(high)].contains(&vdst(low))
                && ![source, vd(mid), vd(high), vdst(low)].contains(&base)
                && shifted(add_mid, vd(mid), 10)
                && ![base, vd(high), vdst(low)].contains(&vd(add_mid))
                && shifted(add_high, vd(high), 20)
                && ![base, vd(add_mid), vdst(low)].contains(&vd(add_high))
                && add_low.enc == Enc::VOP2
                && add_low.nw == 1
                && add_low.w[0] & 0xfe00_01ff == (0x4a00_0100 | base)
                && vs1(add_low) == vdst(low)
                && ![vd(add_mid), vd(add_high)].contains(&vdst(add_low))
                && vop3(pack, 0xd772_0000)
                && pack.nw == 2
                && vsrc(pack, 0) == Some(vdst(add_low))
                && vsrc(pack, 1) == Some(vd(add_mid))
                && vsrc(pack, 2) == Some(vd(add_high)),
            "{}",
            err()
        );
        return Ok(Topology::BaseAdjustedTriangle { load_pc });
    }
    let [sh, low_mid] = arithmetic else { return Err(err()) };
    let sh_dst = vdst(sh);
    ensure!(
        sh.enc == Enc::VOP2
        && sh.name == "v_lshlrev_b32"
        && sh.nw == 1
        && sh.w[0] & 0x1ff == 138
        && ((sh.w[0] >> 9) & 0xff) == vd(mid)
        && sh_dst != source
        && sh_dst != vd(high)
        && vop3(low_mid, 0xd771_0000)
        && low_mid.nw == 3
        && low_mid.lit() == Some(0x7f)
        && low_mid.vop3_src_raw(0) == 255
        && vsrc(low_mid, 1) == Some(source)
        && vsrc(low_mid, 2) == Some(sh_dst)
        && vd(low_mid) != vd(high)
        && vop3(pack, 0xd76f_0000)
        && pack.nw == 2
        && vsrc(pack, 0) == Some(vd(high))
        && pack.vop3_src_raw(1) == 148
        && vsrc(pack, 2) == Some(vd(low_mid)),
        "{}",
        err()
    );
    Ok(Topology::TableTriangle { load_pc })
}

/// The connected ALU above maps source bits [6:0], [13:7], [20:14] to EXP offsets 0, 10, 20.
/// Return native indices in exactly that order; there is no winding normalization or deduplication.
/// This does not decide whether the producer's EXEC and conditional mask actually emit this slot.
pub fn table_triangle_indices(word: u32) -> [u32; 3] {
    [word & 127, (word >> 7) & 127, (word >> 14) & 127]
}


#[cfg(test)]
mod tests {
    use super::*;

    fn adjusted_program() -> Program {
        adjusted_with_tail(&[0xbf07_1880, 0xbefe_046a])
    }

    fn adjusted_with_tail(prefix: &[u32]) -> Program {
        adjusted_with_spill(&[], prefix)
    }

    fn adjusted_with_spill(spill: &[u32], prefix: &[u32]) -> Program {
        // Synthetic VGPRs: v12 base, v18 source/low, v19 mid, v20 high,
        // v21 packed, v22 export. Use VCC to restore EXEC.
        let src = |a: u32, b: u32, c: u32| a | (b << 9) | (c << 18);
        let words = [
            0xbf88_0010,
            0xe030_100c, 0x8004_1203,
            0xbf8c_3f70,
            0xd548_0013, src(274, 135, 135),
            0xd548_0014, src(274, 142, 135),
            0x3600_00ff | (18 << 17) | (18 << 9), 127,
            0xd747_0013, src(268, 275, 138),
            0xd747_0014, src(268, 276, 148),
            0x4a00_010c | (12 << 17) | (18 << 9),
            0xd772_0015, src(268, 275, 276),
        ];
        let tail = [
            0x85ea_806a,
            0x0200_0080 | (22 << 17) | (21 << 9),
            0xbf80_0000,
            0xf800_0941, 22,
            0xbf81_0000,
        ];
        let bytes: Vec<_> = spill.iter().copied().chain(words).chain(prefix.iter().copied()).chain(tail)
            .flat_map(u32::to_le_bytes).collect();
        crate::decode::decode_program_general(&bytes).unwrap()
    }

    fn lane_program() -> Program {
        adjusted_with_tail(&[
            0xd760_0000, 0x0001_0f34, // s0 = readlane(v52, 7)
            0xbefe_046a, 0xbf07_0080, 0xbf80_0000,
        ])
    }

    #[test]
    fn adjusted_table_readlane_tail_tracks_allocated_predicate_and_exec() {
        for (dst, vgpr, pair) in [(0, 52, 106), (23, 42, 16)] {
            let mut prog = lane_program();
            prog.ins[10].w[0] |= dst;
            prog.ins[10].w[1] ^= 52 ^ vgpr;
            prog.ins[11].w[0] ^= 106 ^ pair;
            prog.ins[12].w[0] |= dst << 8;
            prog.ins[14].w[0] ^= 106 ^ pair;
            let cfg = crate::cfg::build(&prog).unwrap();
            assert_eq!(table_repack(&prog, &cfg, 17).unwrap(),
                Topology::BaseAdjustedTriangle { load_pc: 4 });
        }
    }

    #[test]
    fn adjusted_table_allocated_lane_requires_proven_matching_spill() {
        let program = |bank: u32, write_lane: u32, read_lane: u32| {
            adjusted_with_spill(
                &[0xd761_0000 | bank, write_lane << 9],
                &[0xd760_0000, (read_lane << 9) | 0x134, 0xbefe_046a, 0xbf07_0080, 0xbf80_0000],
            )
        };
        for lane in [0, 1, 2, 3, 6, 63] {
            let prog = program(52, 128 + lane, 128 + lane);
            let cfg = crate::cfg::build(&prog).unwrap();
            assert_eq!(table_repack(&prog, &cfg, 18).unwrap(),
                Topology::BaseAdjustedTriangle { load_pc: 12 });
        }
        for (bank, write, read) in [
            (51, 131, 131), // wrong bank
            (52, 130, 131), // wrong slot
            (52, 192, 192), // 64 would wrap to slot 0
            (52, 3, 3),     // dynamic lane
        ] {
            let prog = program(bank, write, read);
            let cfg = crate::cfg::build(&prog).unwrap();
            assert!(table_repack(&prog, &cfg, 18).is_err());
        }
    }

    #[test]
    fn adjusted_table_readlane_tail_rejects_disconnected_or_clobbered_values() {
        for (inst, word, xor) in [
            (0, 0, 2),          // bypass skips readlane
            (6, 1, 1 << 18),    // table shift
            (9, 1, 1 << 9),     // OR source
            (10, 0, 1 << 16),   // readlane opcode
            (10, 1, 1 << 9),    // different lane
            (10, 1, 52 ^ 21),   // predicate overwritten by pack
            (10, 1, 1 << 8),    // scalar source
            (12, 0, 1 << 8),    // wrong predicate SGPR
            (12, 0, 1 << 16),   // compare opcode
            (13, 0, 1),         // delay
            (14, 0, 2),         // mismatched mask
            (15, 0, 1 << 9),    // stale packed value
        ] {
            let mut prog = lane_program();
            prog.ins[inst].w[word] ^= xor;
            let cfg = crate::cfg::build(&prog).unwrap();
            assert!(table_repack(&prog, &cfg, 17).is_err(), "inst {inst} xor {xor:x}");
        }
        for dst in [16, 17] {
            let mut prog = lane_program();
            prog.ins[10].w[0] |= dst;
            prog.ins[11].w[0] ^= 106 ^ 16;
            prog.ins[12].w[0] |= dst << 8;
            prog.ins[14].w[0] ^= 106 ^ 16;
            let cfg = crate::cfg::build(&prog).unwrap();
            assert!(table_repack(&prog, &cfg, 17).is_err());
        }
    }

    #[test]
    fn adjusted_table_keeps_live_base_and_exec_bypass() {
        let prog = adjusted_program();
        let cfg = crate::cfg::build(&prog).unwrap();
        assert_eq!(
            table_repack(&prog, &cfg, 15).unwrap(),
            Topology::BaseAdjustedTriangle { load_pc: 4 }
        );
        for (inst, word, xor) in [
            (0, 0, 1),          // branch misses the join
            (5, 1, 1),          // wrong low mask
            (6, 1, 1 << 18),    // wrong mid shift
            (7, 1, 1),          // different base
            (7, 1, 1 << 18),    // wrong high shift
            (8, 0, 1 << 9),     // wrong low add source
            (9, 1, 1 << 9),     // wrong packed field
            (12, 0, 2),         // EXEC and mask pairs disagree
            (13, 0, 1 << 9),    // stale packed value
        ] {
            let mut mutated = adjusted_program();
            mutated.ins[inst].w[word] ^= xor;
            let cfg = crate::cfg::build(&mutated).unwrap();
            assert!(table_repack(&mutated, &cfg, 15).is_err(), "inst {inst}");
        }
    }

    #[test]
    fn adjusted_table_rejects_clobbers_even_with_matching_consumers() {
        for base in [18, 19, 20] {
            let mut prog = adjusted_program();
            for inst in [6, 7, 8] {
                prog.ins[inst].w[usize::from(inst != 8)] ^= 12 ^ base;
            }
            let cfg = crate::cfg::build(&prog).unwrap();
            assert!(table_repack(&prog, &cfg, 15).is_err());
        }
        let mut prog = adjusted_program();
        // Redirect the shifted middle result and its matching OR input to
        // the register that still holds the unshifted high field.
        prog.ins[6].w[0] ^= 19 ^ 20;
        prog.ins[9].w[1] ^= (19 ^ 20) << 9;
        let cfg = crate::cfg::build(&prog).unwrap();
        assert!(table_repack(&prog, &cfg, 15).is_err());
    }
}
