//! Static evidence for retail fast-launch meshlet wrappers. This recognizes the connectivity
//! export, not the title's vertex body, resource bindings or per-workgroup mesh selection.
use super::{is_prim_export, words_match};
use crate::decode::{Enc, Inst, Program};
use anyhow::{Result, bail, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Topology {
    /// A TRI word is loaded from a buffer and repacked from 7-bit source indices into 9-bit EXP slots.
    TableTriangle { load_pc: u32 },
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
        [_] if ds.len() == 2 => {
            let load = immutable_table_repack(prog, &cfg, primitive)?;
            Topology::TableTriangle { load_pc: load }
        }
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
fn immutable_table_repack(prog: &Program, cfg: &crate::cfg::Cfg, at: usize) -> Result<u32> {
    let err = || {
        anyhow::anyhow!(
            "primitive table repack does not match at {:#x}",
            prog.ins[at].pc
        )
    };
    let start = at.checked_sub(12).ok_or_else(err)?;
    let join = at - 5; // EXEC-empty edge skips exactly the table read and repack.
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
    let [
        load,
        wait,
        mid,
        high,
        sh,
        low_mid,
        pack,
        test,
        set_exec,
        mask,
        choose,
        nop,
        exp,
    ] = &prog.ins[start..=at]
    else {
        return Err(err());
    };
    let vop3 = |i: &Inst, w0: u32| {
        i.enc == Enc::VOP3 && i.w[0] & !0xff == w0 && i.w[1] & !0x07ff_ffff == 0
    };
    let vsrc = |i: &Inst, k: usize| vgpr(i.vop3_src_raw(k));
    let vd = |i: &Inst| i.w[0] & 0xff;
    let source = (load.w[1] >> 8) & 0xff;
    let sh_dst = (sh.w[0] >> 17) & 0xff;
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
            && sh.enc == Enc::VOP2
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
            && vsrc(pack, 2) == Some(vd(low_mid))
            && test.enc == Enc::SOPC
            && test.name == "s_cmp_lg_u32"
            && test.w[0] & 0xff == 128
            && set_exec.w[0] & !0xff == 0xbefe_0400
            && exec_pair % 2 == 0
            && exec_pair < 106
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
    Ok(load.pc)
}

/// The connected ALU above maps source bits [6:0], [13:7], [20:14] to EXP offsets 0, 10, 20.
/// Return native indices in exactly that order; there is no winding normalization or deduplication.
/// This does not decide whether the producer's EXEC and conditional mask actually emit this slot.
pub fn table_triangle_indices(word: u32) -> [u32; 3] {
    [word & 127, (word >> 7) & 127, (word >> 14) & 127]
}
