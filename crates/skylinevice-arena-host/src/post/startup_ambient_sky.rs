//! Native compute lowering of the four `ambient_map` SkyClassified programs
//! (passes 10..=13, retail ELF scheduler arm `02D75D6F..02D75E19`, see
//! target/handoff-ambient-compute.md and target/handoff-ambient-sky.md).
//!
//! Pipeline: strict RDNA2 decoder (encodings and opcode numbers from AMD's
//! machine-readable RDNA 2 ISA, MIT; three PS5 compiler opcodes absent from that
//! XML are listed in `decode`) -> `Program` (straight-line IR + forward-branch
//! regions) -> static binding plan -> either the Wave64 reference interpreter
//! (`interp`) or SPIR-V (`lower`).
//!
//! Wave64 -> 32-lane rules enforced by the lowering (ISA behaviour per op):
//! * One invocation per title lane. Logical wave = `local_index / 64`, which is
//!   independent of the device subgroup size (no subgroup capability is used).
//! * EXEC and every SGPR-pair mask are per-lane booleans; scalar registers are
//!   uniform values computed redundantly by every invocation. Forward
//!   `s_cbranch_*` regions are predicated (never branched) so every
//!   `OpControlBarrier` stays in uniform control flow.
//! * Wave-wide reductions (`s_cbranch_execz/vccnz`, `v_readfirstlane_b32`)
//!   gather the 64 logical lanes through workgroup memory with barriers on both
//!   sides, so they stay uniform across the 64-lane wave even when the wave spans
//!   two 32-lane subgroups.
//! * LDS is lockstep within a Wave64 but not across 32-lane subgroups: a
//!   workgroup barrier is inserted between every LDS write and a later read or
//!   write of another access (RAW/WAR; see `barrier_points`). Programs that
//!   already contain `s_barrier` keep them.
#![cfg_attr(not(test), allow(dead_code))]

use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;

pub(crate) const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
pub(crate) fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Mounted SkyClassified program identities (`ambient_map`, mode-one `sga_ps5.fxdb`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SkySpec {
    pub pass: usize,
    pub name: &'static str,
    pub workgroup: [u16; 3],
    pub lds_dwords: u32,
    /// `workitem_id_components` of the dispatch metadata (v0 only, or v0 and v1).
    pub id_components: u8,
    pub code_fnv: u64,
}
pub(crate) const SKY_SPECS: [SkySpec; 4] = [
    SkySpec {
        pass: 10,
        name: "ambient_map:CS_AmbientMapSkyClassified16_5761c336_Wrapped",
        workgroup: [16, 4, 1],
        lds_dwords: 896,
        id_components: 2,
        code_fnv: 0x9f63_9855_71a1_0280,
    },
    SkySpec {
        pass: 11,
        name: "ambient_map:CS_AmbientMapSkyClassified32_5761c336_Wrapped",
        workgroup: [32, 2, 1],
        lds_dwords: 896,
        id_components: 2,
        code_fnv: 0x8f64_dc25_8adf_f3c3,
    },
    SkySpec {
        pass: 12,
        name: "ambient_map:CS_AmbientMapSkyClassified64_5761c336_Wrapped",
        workgroup: [64, 1, 1],
        lds_dwords: 896,
        id_components: 1,
        code_fnv: 0xc8fd_2362_8c81_bfe6,
    },
    SkySpec {
        pass: 13,
        name: "ambient_map:CS_AmbientMapSkyClassified128_5761c336_Wrapped",
        workgroup: [128, 1, 1],
        lds_dwords: 896,
        id_components: 1,
        code_fnv: 0xb5d8_2d8a_885e_6d92,
    },
];

// ---------------------------------------------------------------------------
// IR

pub(crate) const VCC: u8 = 106;
pub(crate) const EXEC: u8 = 126;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opd {
    None,
    /// SGPR 0..=105, 106/107 = vcc_lo/hi, 126/127 = exec_lo/hi (a pair names its low half).
    S(u8),
    V(u8),
    K(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cmp {
    LeU32,
    GtU32,
    NeU32,
    GtF32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DsKind {
    Write2B32,
    Write2B64,
    WriteB64,
    WriteB128,
    Read2B64,
    ReadB64,
    ReadB128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    // SOP1 / SOP2 / SOPK
    SMovB32,
    SMovB64,
    SBrevB32,
    SNotB64,
    SBitReplicateB64B32,
    SAddI32,
    SSubI32,
    SMulI32,
    SMulHiU32,
    SAndB32,
    SLshrB32,
    SBfmB32,
    SBfmB64,
    SPackLlB32B16,
    SMovkI32,
    // SOPP
    SNop,
    SBarrier,
    SEndPgm,
    SCbranchExecz,
    SCbranchVccnz,
    // SMEM: `n` dwords from sbase pair + imm offset (`SBufferLoad`: sbase is a V# quad)
    SLoad(u8),
    SBufferLoad,
    // VALU
    VMov,
    VAnd,
    VLshrrev,
    VAddU32,
    VSubU32,
    VSubrevU32,
    VMulU32U24,
    VMulLoU32,
    VMulHiU32,
    VLshlAdd,
    VBfrev,
    VCndmask,
    VCvtF32U32,
    VCvtF32I32,
    VCvtU32F32,
    VCvtI32F32,
    VCvtF16F32,
    VMed3F32,
    VMed3F16,
    VFmaMixF32,
    VMulF32,
    VAddF32,
    VSubF32,
    VSubrevF32,
    VMadF32,
    VMacF32,
    VMadakF32,
    VFmaakF32,
    VMinF32,
    VMaxF32,
    VFractF32,
    VRcpF32,
    VRcpIflagF32,
    VSqrtF32,
    VSinF32,
    VCosF32,
    /// Wave mask compare; `x` = also writes EXEC.
    VCmp(Cmp, bool),
    VReadFirstLane,
    // memory
    BufferLoadFormatX,
    ImageSampleLz,
    ImageStore,
    Ds(DsKind),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mods {
    pub neg: u8,
    pub abs: u8,
    pub omod: u8,
    pub clamp: bool,
    pub op_sel: u8,
    pub op_sel_hi: u8,
    /// SDWA source selects (6 = dword, 4 = word0, 5 = word1).
    pub sel: [u8; 2],
}

/// Memory operand descriptor of MUBUF/MIMG/DS/SMEM instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mem {
    /// First SGPR of the base pair (SMEM) / resource (MUBUF, MIMG).
    pub rsrc: u8,
    pub samp: u8,
    pub vaddr: [u8; 5],
    pub naddr: u8,
    pub vdata: u8,
    pub dmask: u8,
    pub d16: bool,
    pub dim: u8,
    pub off: u32,
    pub off1: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ins {
    /// Byte offset in the program.
    pub pc: u32,
    pub op: Op,
    /// SGPR index (0..127) for scalar results, `256 + n` for VGPRs.
    pub dst: u16,
    pub src: [Opd; 3],
    pub m: Mods,
    pub mem: Mem,
    /// Branch target (byte pc) for the two conditional branches.
    pub target: u32,
}

impl Ins {
    fn new(pc: u32, op: Op) -> Self {
        Ins {
            pc,
            op,
            dst: 0,
            src: [Opd::None; 3],
            m: Mods {
                sel: [6, 6],
                ..Mods::default()
            },
            mem: Mem::default(),
            target: 0,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Program {
    pub ins: Vec<Ins>,
}

fn sgpr_src(v: u32, literal: &mut impl FnMut() -> Result<u32>) -> Result<Opd> {
    Ok(match v {
        0..=107 => Opd::S(v as u8),
        126 | 127 => Opd::S(v as u8),
        128..=192 => Opd::K(v - 128),
        193..=208 => Opd::K((-(v as i32 - 192)) as u32),
        240 => Opd::K(0.5f32.to_bits()),
        241 => Opd::K((-0.5f32).to_bits()),
        242 => Opd::K(1.0f32.to_bits()),
        243 => Opd::K((-1.0f32).to_bits()),
        244 => Opd::K(2.0f32.to_bits()),
        245 => Opd::K((-2.0f32).to_bits()),
        246 => Opd::K(4.0f32.to_bits()),
        247 => Opd::K((-4.0f32).to_bits()),
        248 => Opd::K(0x3e22_f983),
        255 => Opd::K(literal()?),
        256..=511 => Opd::V((v - 256) as u8),
        _ => bail!("unsupported operand encoding {v}"),
    })
}

/// Strictly decode a SkyClassified program (up to and including the first `s_endpgm`).
/// Anything outside the exact shapes the four mounted programs use is refused.
pub(crate) fn decode(code: &[u8]) -> Result<Program> {
    ensure!(code.len() % 4 == 0 && !code.is_empty(), "program size");
    let words: Vec<u32> = code
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect();
    let mut at = 0usize;
    let mut ins = Vec::new();
    loop {
        let pc = (at * 4) as u32;
        let w0 = *words.get(at).context("truncated program (no s_endpgm)")?;
        let mut used = 1usize;
        // Fetches the next dword of the same instruction.
        let next = |used: &mut usize| -> Result<u32> {
            let w = *words.get(at + *used).context("truncated instruction")?;
            *used += 1;
            Ok(w)
        };
        let i: Ins;
        if w0 >> 23 == 0x17f {
            // SOPP
            let (op, imm) = ((w0 >> 16) & 0x7f, w0 & 0xffff);
            let mut x = Ins::new(
                pc,
                match op {
                    1 => Op::SEndPgm,
                    10 => Op::SBarrier,
                    12 | 32 => Op::SNop,
                    7 => Op::SCbranchVccnz,
                    8 => Op::SCbranchExecz,
                    _ => bail!("SOPP op {op} at {pc:#x}"),
                },
            );
            if matches!(x.op, Op::SCbranchVccnz | Op::SCbranchExecz) {
                x.target = (pc as i32 + 4 + 4 * i32::from(imm as u16 as i16)) as u32;
            }
            i = x;
        } else if w0 >> 23 == 0x17d {
            // SOP1
            let (op, sdst, ssrc) = ((w0 >> 8) & 0xff, (w0 >> 16) & 0x7f, w0 & 0xff);
            let o = match op {
                3 => Op::SMovB32,
                4 => Op::SMovB64,
                8 => Op::SNotB64,
                11 => Op::SBrevB32,
                59 => Op::SBitReplicateB64B32,
                _ => bail!("SOP1 op {op} at {pc:#x}"),
            };
            let mut x = Ins::new(pc, o);
            x.dst = sdst as u16;
            x.src[0] = sgpr_src(ssrc, &mut || next(&mut used))?;
            i = x;
        } else if w0 >> 23 == 0x17e {
            bail!("SOPC at {pc:#x}");
        } else if w0 >> 28 == 0xb {
            // SOPK
            let (op, sdst, imm) = ((w0 >> 23) & 0x1f, (w0 >> 16) & 0x7f, w0 & 0xffff);
            match op {
                0 => {
                    let mut x = Ins::new(pc, Op::SMovkI32);
                    x.dst = sdst as u16;
                    x.src[0] = Opd::K(imm as u16 as i16 as i32 as u32);
                    i = x;
                }
                23 | 26 => i = Ins::new(pc, Op::SNop),
                _ => bail!("SOPK op {op} at {pc:#x}"),
            }
        } else if w0 >> 30 == 2 {
            // SOP2
            let (op, sdst) = ((w0 >> 23) & 0x7f, (w0 >> 16) & 0x7f);
            let o = match op {
                2 => Op::SAddI32,
                3 => Op::SSubI32,
                14 => Op::SAndB32,
                32 => Op::SLshrB32,
                36 => Op::SBfmB32,
                37 => Op::SBfmB64,
                38 => Op::SMulI32,
                50 => Op::SPackLlB32B16,
                53 => Op::SMulHiU32,
                _ => bail!("SOP2 op {op} at {pc:#x}"),
            };
            let mut x = Ins::new(pc, o);
            x.dst = sdst as u16;
            x.src[0] = sgpr_src(w0 & 0xff, &mut || next(&mut used))?;
            x.src[1] = sgpr_src((w0 >> 8) & 0xff, &mut || next(&mut used))?;
            i = x;
        } else if w0 >> 26 == 0x3d {
            // SMEM
            let w1 = next(&mut used)?;
            let op = (w0 >> 18) & 0xff;
            ensure!(
                w0 & ((1 << 16) | (1 << 14)) == 0 && (w1 >> 25) == 125,
                "SMEM modifiers at {pc:#x}"
            );
            let o = match op {
                0 => Op::SLoad(1),
                1 => Op::SLoad(2),
                2 => Op::SLoad(4),
                3 => Op::SLoad(8),
                8 => Op::SBufferLoad,
                _ => bail!("SMEM op {op} at {pc:#x}"),
            };
            let mut x = Ins::new(pc, o);
            x.dst = ((w0 >> 6) & 0x7f) as u16;
            x.mem.rsrc = ((w0 & 0x3f) * 2) as u8;
            x.mem.off = w1 & 0x1f_ffff;
            ensure!(x.mem.off % 4 == 0, "SMEM offset alignment at {pc:#x}");
            i = x;
        } else if w0 >> 25 == 0x3f || w0 >> 25 == 0x3e || w0 >> 31 == 0 {
            // VOP1 / VOPC / VOP2 (+ SDWA and literals)
            let (class, src0, vsrc1, vdst) =
                (w0 >> 25, w0 & 0x1ff, (w0 >> 9) & 0xff, (w0 >> 17) & 0xff);
            let is1 = class == 0x3f;
            let isc = class == 0x3e;
            let op = if is1 {
                (w0 >> 9) & 0xff
            } else if isc {
                (w0 >> 17) & 0xff
            } else {
                (w0 >> 25) & 0x3f
            };
            let mut x = Ins::new(pc, Op::SNop);
            let a;
            let mut b = Opd::None;
            let mut sdst: Option<u8> = None;
            if src0 == 249 {
                let e = next(&mut used)?;
                let (a0, a1) = (
                    e & 0xff,
                    if isc {
                        vsrc1
                    } else if is1 {
                        0
                    } else {
                        vsrc1
                    },
                );
                a = if (e >> 23) & 1 == 1 {
                    sgpr_src(a0, &mut || bail!("literal in SDWA"))?
                } else {
                    Opd::V(a0 as u8)
                };
                if !is1 {
                    b = if (e >> 31) & 1 == 1 {
                        sgpr_src(a1, &mut || bail!("literal in SDWA"))?
                    } else {
                        Opd::V(a1 as u8)
                    };
                }
                x.m.sel = [((e >> 16) & 7) as u8, ((e >> 24) & 7) as u8];
                x.m.neg = (((e >> 20) & 1) | (((e >> 28) & 1) << 1)) as u8;
                x.m.abs = (((e >> 21) & 1) | (((e >> 29) & 1) << 1)) as u8;
                ensure!(
                    (e >> 19) & 1 == 0 && (e >> 27) & 1 == 0,
                    "SDWA sign extension at {pc:#x}"
                );
                if isc {
                    if (e >> 15) & 1 == 1 {
                        sdst = Some(((e >> 8) & 0x7f) as u8);
                    }
                    ensure!(e & (1 << 13) == 0, "SDWA clamp at {pc:#x}");
                } else {
                    // dst_sel must be DWORD; dst_unused is irrelevant for DWORD writes.
                    ensure!(
                        (e >> 8) & 7 == 6 && e & (1 << 13) == 0,
                        "SDWA destination select at {pc:#x}"
                    );
                }
                if is1 {
                    x.m.sel[1] = 6;
                }
                ensure!(
                    x.m.sel.iter().all(|s| matches!(s, 4..=6)),
                    "SDWA byte select at {pc:#x}"
                );
            } else {
                ensure!(!matches!(src0, 233 | 234 | 250), "DPP at {pc:#x}");
                a = sgpr_src(src0, &mut || next(&mut used))?;
                if !is1 {
                    b = Opd::V(vsrc1 as u8);
                }
            }
            if isc {
                let (cmp, xx) = match op {
                    4 => (Cmp::GtF32, false),
                    195 => (Cmp::LeU32, false),
                    197 => (Cmp::NeU32, false),
                    212 => (Cmp::GtU32, true),
                    211 => (Cmp::LeU32, true),
                    _ => bail!("VOPC op {op} at {pc:#x}"),
                };
                x.op = Op::VCmp(cmp, xx);
                x.dst = u16::from(sdst.unwrap_or(VCC));
                x.src[0] = a;
                x.src[1] = b;
                // VOPC compares src0 against the VGPR in the instruction word (vsrc1 field at [16:9]).
                if src0 != 249 {
                    x.src[1] = Opd::V(((w0 >> 9) & 0xff) as u8);
                }
            } else if is1 {
                x.op = match op {
                    1 => Op::VMov,
                    2 => Op::VReadFirstLane,
                    5 => Op::VCvtF32I32,
                    6 => Op::VCvtF32U32,
                    7 => Op::VCvtU32F32,
                    8 => Op::VCvtI32F32,
                    10 => Op::VCvtF16F32,
                    32 => Op::VFractF32,
                    42 => Op::VRcpF32,
                    43 => Op::VRcpIflagF32,
                    51 => Op::VSqrtF32,
                    53 => Op::VSinF32,
                    54 => Op::VCosF32,
                    56 => Op::VBfrev,
                    _ => bail!("VOP1 op {op} at {pc:#x}"),
                };
                x.dst = if x.op == Op::VReadFirstLane {
                    vdst as u16
                } else {
                    256 + vdst as u16
                };
                x.src[0] = a;
            } else {
                x.op = match op {
                    1 => Op::VCndmask,
                    3 => Op::VAddF32,
                    4 => Op::VSubF32,
                    5 => Op::VSubrevF32,
                    8 => Op::VMulF32,
                    11 => Op::VMulU32U24,
                    15 => Op::VMinF32,
                    16 => Op::VMaxF32,
                    22 => Op::VLshrrev,
                    27 => Op::VAnd,
                    37 => Op::VAddU32,
                    38 => Op::VSubU32,
                    39 => Op::VSubrevU32,
                    // Three opcodes the PS5 compiler emits are absent from AMD's RDNA 2 XML but are in LLVM's
                    // gfx10 tables (VOP2Instructions.td `V_MAC_F32` 0x01f, `V_MADAK_F32` 0x021;
                    // VOP3Instructions.td `V_MAD_F32` 0x141): v_mac_f32 D += S0*S1, v_madak_f32 D = S0*S1+K,
                    // v_mad_f32 D = S0*S1+S2 (not fused). 45 v_fmaak_f32 is in the XML.
                    31 => Op::VMacF32,
                    33 => Op::VMadakF32,
                    45 => Op::VFmaakF32,
                    _ => bail!("VOP2 op {op} at {pc:#x}"),
                };
                x.dst = 256 + vdst as u16;
                x.src[0] = a;
                x.src[1] = b;
                if matches!(x.op, Op::VMadakF32 | Op::VFmaakF32) {
                    x.src[2] = Opd::K(next(&mut used)?);
                }
                if x.op == Op::VCndmask {
                    x.src[2] = Opd::S(VCC);
                }
            }
            i = x;
        } else if w0 >> 26 == 0x35 || w0 >> 26 == 0x33 {
            // VOP3 / VOP3P
            let w1 = next(&mut used)?;
            let p = w0 >> 26 == 0x33;
            let op = if p {
                (w0 >> 16) & 0x7f
            } else {
                (w0 >> 16) & 0x3ff
            };
            let srcs = [w1 & 0x1ff, (w1 >> 9) & 0x1ff, (w1 >> 18) & 0x1ff];
            let mut lit: Option<u32> = None;
            let mut x = Ins::new(pc, Op::SNop);
            let mut lit_ctr = 0usize;
            for (k, s) in srcs.iter().enumerate() {
                if *s == 255 && lit.is_none() {
                    lit = Some(next(&mut used)?);
                    lit_ctr += 1;
                }
                x.src[k] = sgpr_src(*s, &mut || lit.context("literal"))?;
            }
            let _ = lit_ctr;
            x.m.neg = (w1 >> 29) as u8;
            x.m.clamp = (w0 >> 15) & 1 == 1;
            if p {
                ensure!(op == 32, "VOP3P op {op} at {pc:#x}");
                x.op = Op::VFmaMixF32;
                ensure!(w0 & 0x700 == 0, "v_fma_mix neg_hi/abs at {pc:#x}");
                x.m.op_sel = ((w0 >> 11) & 7) as u8;
                x.m.op_sel_hi = (((w1 >> 27) & 3) | (((w0 >> 14) & 1) << 2)) as u8;
                x.dst = 256 + (w0 & 0xff) as u16;
            } else {
                x.m.abs = ((w0 >> 8) & 7) as u8;
                x.m.op_sel = ((w0 >> 11) & 0xf) as u8;
                x.m.omod = ((w1 >> 27) & 3) as u8;
                let vd = (w0 & 0xff) as u16;
                x.dst = 256 + vd;
                x.op = match op {
                    // VOPC promoted: op 0..255 (sdst in vdst field)
                    4 => {
                        x.dst = vd;
                        Op::VCmp(Cmp::GtF32, false)
                    }
                    195 => {
                        x.dst = vd;
                        Op::VCmp(Cmp::LeU32, false)
                    }
                    197 => {
                        x.dst = vd;
                        Op::VCmp(Cmp::NeU32, false)
                    }
                    211 => {
                        x.dst = vd;
                        Op::VCmp(Cmp::LeU32, true)
                    }
                    212 => {
                        x.dst = vd;
                        Op::VCmp(Cmp::GtU32, true)
                    }
                    257 => Op::VCndmask,
                    259 => Op::VAddF32,
                    260 => Op::VSubF32,
                    261 => Op::VSubrevF32,
                    264 => Op::VMulF32,
                    267 => Op::VMulU32U24,
                    271 => Op::VMinF32,
                    272 => Op::VMaxF32,
                    278 => Op::VLshrrev,
                    283 => Op::VAnd,
                    287 => Op::VMacF32,
                    293 => Op::VAddU32,
                    294 => Op::VSubU32,
                    295 => Op::VSubrevU32,
                    321 => Op::VMadF32,
                    343 => Op::VMed3F32,
                    361 => Op::VMulLoU32,
                    362 => Op::VMulHiU32,
                    385 => Op::VMov,
                    386 => {
                        x.dst = vd;
                        Op::VReadFirstLane
                    }
                    838 => Op::VLshlAdd,
                    855 => Op::VMed3F16,
                    _ => bail!("VOP3 op {op} at {pc:#x}"),
                };
            }
            i = x;
        } else if w0 >> 26 == 0x36 {
            // DS
            let w1 = next(&mut used)?;
            let op = (w0 >> 18) & 0xff;
            ensure!(w0 & (1 << 17) == 0, "GDS at {pc:#x}");
            let kind = match op {
                14 => DsKind::Write2B32,
                78 => DsKind::Write2B64,
                77 => DsKind::WriteB64,
                223 => DsKind::WriteB128,
                119 => DsKind::Read2B64,
                118 => DsKind::ReadB64,
                255 => DsKind::ReadB128,
                _ => bail!("DS op {op} at {pc:#x}"),
            };
            let mut x = Ins::new(pc, Op::Ds(kind));
            x.mem.vaddr[0] = (w1 & 0xff) as u8;
            x.mem.vdata = ((w1 >> 8) & 0xff) as u8;
            x.mem.samp = ((w1 >> 16) & 0xff) as u8; // data1
            x.dst = 256 + ((w1 >> 24) & 0xff) as u16;
            x.mem.off = w0 & 0xff;
            x.mem.off1 = (w0 >> 8) & 0xff;
            i = x;
        } else if w0 >> 26 == 0x38 {
            // MUBUF buffer_load_format_x idxen
            let w1 = next(&mut used)?;
            let op = ((w0 >> 18) & 0x7f) | (((w0 >> 25) & 1) << 7);
            ensure!(
                op == 0
                    && w0 & 0xffff_f000 == 0xe000_2000 | (w0 & 0x0c00_0000)
                    && w0 & (0x0001_c000 | 0x1000) == 0,
                "MUBUF form at {pc:#x}"
            );
            ensure!(
                (w1 >> 24) == 0x80 && (w1 >> 22) & 3 == 0,
                "MUBUF soffset/slc/tfe at {pc:#x}"
            );
            let mut x = Ins::new(pc, Op::BufferLoadFormatX);
            x.mem.off = w0 & 0xfff;
            x.mem.vaddr[0] = (w1 & 0xff) as u8;
            x.dst = 256 + ((w1 >> 8) & 0xff) as u16;
            x.mem.rsrc = (((w1 >> 16) & 0x1f) * 4) as u8;
            i = x;
        } else if w0 >> 26 == 0x3c {
            // MIMG
            let w1 = next(&mut used)?;
            let nsa = (w0 >> 1) & 3;
            let op = ((w0 >> 18) & 0x7f) | ((w0 & 1) << 7);
            let o = match op {
                39 => Op::ImageSampleLz,
                8 => Op::ImageStore,
                _ => bail!("MIMG op {op} at {pc:#x}"),
            };
            ensure!(
                w0 & (1 << 12 | 1 << 13 | 1 << 15 | 1 << 16 | 1 << 17 | 1 << 25 | 1 << 7) == 0,
                "MIMG modifiers at {pc:#x}"
            );
            ensure!(
                w1 >> 30 == (if o == Op::ImageStore { 2 } else { 0 }),
                "MIMG a16/d16 at {pc:#x}"
            );
            let mut x = Ins::new(pc, o);
            x.mem.dim = ((w0 >> 3) & 7) as u8;
            x.mem.dmask = ((w0 >> 8) & 0xf) as u8;
            x.mem.d16 = w1 >> 31 == 1;
            let ncoord = match (o, x.mem.dim) {
                (Op::ImageSampleLz, 1) => 2,
                (Op::ImageStore, 5) => 3,
                _ => bail!("MIMG dim {} at {pc:#x}", x.mem.dim),
            };
            x.mem.vaddr[0] = (w1 & 0xff) as u8;
            let vdata = ((w1 >> 8) & 0xff) as u8;
            x.mem.rsrc = (((w1 >> 16) & 0x1f) * 4) as u8;
            x.mem.samp = (((w1 >> 21) & 0x1f) * 4) as u8;
            x.mem.naddr = ncoord;
            if nsa > 0 {
                let extra = next(&mut used)?;
                ensure!(nsa == 1 && ncoord <= 5, "MIMG NSA words at {pc:#x}");
                for k in 1..ncoord as usize {
                    x.mem.vaddr[k] = ((extra >> (8 * (k - 1))) & 0xff) as u8;
                }
            } else {
                for k in 1..ncoord as usize {
                    x.mem.vaddr[k] = x.mem.vaddr[0] + k as u8;
                }
            }
            if o == Op::ImageStore {
                x.mem.vdata = vdata;
            } else {
                x.dst = 256 + u16::from(vdata);
            }
            i = x;
        } else {
            bail!("unsupported encoding {w0:08x} at {pc:#x}");
        }
        ins.push(i);
        at += used;
        if i.op == Op::SEndPgm {
            break;
        }
    }
    Ok(Program { ins })
}

// ---------------------------------------------------------------------------
// Static binding plan: symbolic provenance of every scalar load.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sym {
    Unk,
    Const(u32),
    Root(u8),
    Word { load: u32, k: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegionKind {
    /// `s[0:1]`: the engine's global table.
    Table,
    /// `s[2:3]`: the shader record table (SRT).
    Srt,
    /// 64-bit pointer loaded from another region.
    Ptr,
    /// 4-dword buffer descriptor (V#) loaded from another region.
    Vsharp,
}

#[derive(Clone, Debug)]
pub(crate) struct Region {
    pub kind: RegionKind,
    /// Where the pointer/descriptor lives: (parent region, byte offset).
    pub parent: Option<(usize, u32)>,
    /// Byte offsets of the dwords the program reads numerically from this region.
    pub words: std::collections::BTreeSet<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SamplerState {
    pub clamp: [u8; 3],
    pub min_lod: u32,
    pub max_lod: u32,
    pub mag_bilinear: bool,
    pub min_bilinear: bool,
}

/// Per-instruction memory annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Site {
    None,
    /// Numeric scalar load: `n` dwords from `(region, byte)` into consecutive SGPRs.
    Words {
        region: usize,
        byte: u32,
    },
    /// Pointer or descriptor load: structural only, destination SGPRs are opaque.
    Opaque,
    List {
        region: usize,
    },
    Texture,
    Uav,
}

#[derive(Debug)]
pub(crate) struct Plan {
    pub regions: Vec<Region>,
    pub sites: Vec<Site>,
    /// (parent region, byte offset) of the three image/buffer descriptors.
    pub list: (usize, u32),
    pub texture: (usize, u32),
    pub uav: (usize, u32),
    pub sampler: SamplerState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoadClass {
    Unknown,
    Ptr,
    Desc,
    Numeric,
}

struct LoadInfo {
    parent: usize,
    byte: u32,
    n: u8,
    class: LoadClass,
}

pub(crate) fn plan(prog: &Program) -> Result<Plan> {
    let mut regions = vec![
        Region {
            kind: RegionKind::Table,
            parent: None,
            words: Default::default(),
        },
        Region {
            kind: RegionKind::Srt,
            parent: None,
            words: Default::default(),
        },
    ];
    let mut sym = [Sym::Unk; 128];
    sym[0] = Sym::Root(0);
    sym[1] = Sym::Root(0);
    sym[2] = Sym::Root(1);
    sym[3] = Sym::Root(1);
    let mut loads: Vec<LoadInfo> = Vec::new();
    let mut child: BTreeMap<(usize, u32, bool), usize> = BTreeMap::new();
    let mut sites = vec![Site::None; prog.ins.len()];
    let mut list = None;
    let mut texture = None;
    let mut uav = None;
    let mut sampler = None;
    let mut numeric_reads: Vec<(u32, u8)> = Vec::new();

    // Resolve `n` consecutive SGPRs that must all come from one load at consecutive words.
    fn words_of(sym: &[Sym; 128], base: u8, n: usize) -> Option<(u32, u8)> {
        let Sym::Word { load, k } = sym[base as usize] else {
            return None;
        };
        for i in 1..n {
            if sym[base as usize + i]
                != (Sym::Word {
                    load,
                    k: k + i as u8,
                })
            {
                return None;
            }
        }
        Some((load, k))
    }
    let region_of = |regions: &mut Vec<Region>,
                     loads: &mut Vec<LoadInfo>,
                     child: &mut BTreeMap<(usize, u32, bool), usize>,
                     load: u32,
                     k: u8,
                     vsharp: bool|
     -> Result<usize> {
        let l = &mut loads[load as usize];
        let want = if vsharp {
            LoadClass::Desc
        } else {
            LoadClass::Ptr
        };
        ensure!(
            l.class == LoadClass::Unknown || l.class == want,
            "scalar load used as both pointer and descriptor"
        );
        l.class = want;
        let key = (l.parent, l.byte + 4 * u32::from(k), vsharp);
        Ok(*child.entry(key).or_insert_with(|| {
            regions.push(Region {
                kind: if vsharp {
                    RegionKind::Vsharp
                } else {
                    RegionKind::Ptr
                },
                parent: Some((key.0, key.1)),
                words: Default::default(),
            });
            regions.len() - 1
        }))
    };

    for (idx, ins) in prog.ins.iter().enumerate() {
        // Numeric reads of loaded words by ALU instructions.
        let reads_numeric = !matches!(
            ins.op,
            Op::SLoad(_)
                | Op::SBufferLoad
                | Op::BufferLoadFormatX
                | Op::ImageSampleLz
                | Op::ImageStore
                | Op::Ds(_)
        );
        if reads_numeric {
            for s in ins.src {
                if let Opd::S(r) = s {
                    let wide = matches!(ins.op, Op::SMovB64 | Op::SNotB64 | Op::VCndmask)
                        && (r == VCC || r == EXEC || ins.op == Op::SMovB64);
                    let _ = wide;
                    if let Sym::Word { load, k } = sym[r as usize] {
                        numeric_reads.push((load, k));
                    }
                }
            }
        }
        match ins.op {
            Op::SLoad(n) => {
                let base = ins.mem.rsrc;
                let (parent_region, byte) = match (sym[base as usize], sym[base as usize + 1]) {
                    (Sym::Root(a), Sym::Root(b)) if a == b => (a as usize, ins.mem.off),
                    (Sym::Word { load, k }, Sym::Word { load: l2, k: k2 })
                        if load == l2 && k2 == k + 1 =>
                    {
                        // The loaded pair is a pointer; this load reads from the child region.
                        (
                            region_of(&mut regions, &mut loads, &mut child, load, k, false)?,
                            ins.mem.off,
                        )
                    }
                    other => bail!(
                        "scalar load base s{base} has no known provenance at {:#x}: {other:?}",
                        ins.pc
                    ),
                };
                let id = loads.len() as u32;
                loads.push(LoadInfo {
                    parent: parent_region,
                    byte,
                    n,
                    class: LoadClass::Unknown,
                });
                for i in 0..n {
                    let d = ins.dst as usize + i as usize;
                    ensure!(
                        d < 106 || (106..108).contains(&d),
                        "scalar load destination s{d}"
                    );
                    sym[d] = Sym::Word { load: id, k: i };
                }
                sites[idx] = Site::Words {
                    region: parent_region,
                    byte,
                };
            }
            Op::SBufferLoad => {
                let (load, k) =
                    words_of(&sym, ins.mem.rsrc, 4).context("s_buffer_load without a loaded V#")?;
                let vs = region_of(&mut regions, &mut loads, &mut child, load, k, true)?;
                regions[vs].words.insert(ins.mem.off);
                sites[idx] = Site::Words {
                    region: vs,
                    byte: ins.mem.off,
                };
                sym[ins.dst as usize] = Sym::Unk;
            }
            Op::BufferLoadFormatX => {
                let (load, k) =
                    words_of(&sym, ins.mem.rsrc, 4).context("buffer load without a loaded V#")?;
                let vs = region_of(&mut regions, &mut loads, &mut child, load, k, true)?;
                let at = (regions[vs].parent.unwrap().0, regions[vs].parent.unwrap().1);
                ensure!(
                    list.map_or(true, |l| l == at),
                    "two different list descriptors"
                );
                list = Some(at);
                sites[idx] = Site::List { region: vs };
            }
            Op::ImageSampleLz | Op::ImageStore => {
                let (load, k) =
                    words_of(&sym, ins.mem.rsrc, 8).context("image op without a loaded T#")?;
                let l = &mut loads[load as usize];
                ensure!(
                    l.class == LoadClass::Unknown || l.class == LoadClass::Desc,
                    "T# load reused"
                );
                l.class = LoadClass::Desc;
                let at = (l.parent, l.byte + 4 * u32::from(k));
                if ins.op == Op::ImageSampleLz {
                    ensure!(texture.map_or(true, |t| t == at), "two different textures");
                    texture = Some(at);
                    let s = ins.mem.samp as usize;
                    let c = |i: usize| {
                        if let Sym::Const(v) = sym[s + i] {
                            Some(v)
                        } else {
                            None
                        }
                    };
                    let (w0, w1, w2, w3) = (
                        c(0).context("sampler word 0 is not an immediate")?,
                        c(1).context("sampler word 1")?,
                        c(2).context("sampler word 2")?,
                        c(3).context("sampler word 3")?,
                    );
                    let st = SamplerState {
                        clamp: [(w0 & 7) as u8, ((w0 >> 3) & 7) as u8, ((w0 >> 6) & 7) as u8],
                        min_lod: w1 & 0xfff,
                        max_lod: (w1 >> 12) & 0xfff,
                        mag_bilinear: (w2 >> 20) & 3 == 1,
                        min_bilinear: (w2 >> 22) & 3 == 1,
                    };
                    // Remaining word-0..3 bits must be the plain sampler: no unnormalized coords, no aniso/compare/border, no bias.
                    ensure!(
                        w0 & !0x1ff == 0 && w2 & 0x3fff == 0 && w3 == 0,
                        "sampler state outside the plain bilinear form: {w0:#x} {w1:#x} {w2:#x} {w3:#x}"
                    );
                    ensure!(
                        st.clamp == [2, 2, 2] && st.mag_bilinear && st.min_bilinear,
                        "sampler is not clamp-to-edge bilinear"
                    );
                    ensure!(sampler.map_or(true, |p| p == st), "two different samplers");
                    sampler = Some(st);
                    sites[idx] = Site::Texture;
                } else {
                    ensure!(
                        uav.map_or(true, |t| t == at),
                        "two different storage images"
                    );
                    uav = Some(at);
                    sites[idx] = Site::Uav;
                }
            }
            _ => {}
        }
        // Scalar destination bookkeeping.
        let writes_sgpr = match ins.op {
            Op::SMovB32
            | Op::SBrevB32
            | Op::SAddI32
            | Op::SSubI32
            | Op::SMulI32
            | Op::SMulHiU32
            | Op::SAndB32
            | Op::SLshrB32
            | Op::SBfmB32
            | Op::SPackLlB32B16
            | Op::SMovkI32
            | Op::VReadFirstLane => 1,
            Op::SMovB64 | Op::SNotB64 | Op::SBitReplicateB64B32 | Op::SBfmB64 | Op::VCmp(..) => 2,
            _ => 0,
        };
        if writes_sgpr > 0 {
            let d = ins.dst as usize;
            let cv = |o: Opd| if let Opd::K(v) = o { Some(v) } else { None };
            let new = match ins.op {
                Op::SMovB32 | Op::SMovkI32 => cv(ins.src[0]).map(Sym::Const),
                Op::SBfmB32 => match (cv(ins.src[0]), cv(ins.src[1])) {
                    (Some(a), Some(b)) => Some(Sym::Const(
                        ((1u64 << (a & 31)) as u32).wrapping_sub(1) << (b & 31),
                    )),
                    _ => None,
                },
                _ => None,
            };
            if writes_sgpr == 2 {
                match (ins.op, cv(ins.src[0])) {
                    (Op::SMovB64, Some(k)) if d != EXEC as usize => {
                        sym[d] = Sym::Const(k);
                        sym[d + 1] = Sym::Const(((k as i32) >> 31) as u32);
                    }
                    _ => {
                        sym[d] = Sym::Unk;
                        sym[d + 1] = Sym::Unk;
                    }
                }
            } else {
                sym[d] = new.unwrap_or(Sym::Unk);
            }
        }
    }
    // Classify loads and register numeric reads.
    for (load, k) in numeric_reads {
        let l = &mut loads[load as usize];
        ensure!(
            matches!(l.class, LoadClass::Unknown | LoadClass::Numeric),
            "a pointer/descriptor load is also read as a number"
        );
        l.class = LoadClass::Numeric;
        regions[l.parent].words.insert(l.byte + 4 * u32::from(k));
    }
    for (i, s) in sites.iter_mut().enumerate() {
        if let Site::Words { region, byte } = *s {
            if prog.ins[i].op == Op::SBufferLoad {
                continue;
            }
            let _ = (region, byte);
        }
    }
    // Pointer and descriptor loads carry no numeric payload.
    let mut idx = 0u32;
    for (i, ins) in prog.ins.iter().enumerate() {
        if matches!(ins.op, Op::SLoad(_)) {
            if loads[idx as usize].class != LoadClass::Numeric {
                sites[i] = Site::Opaque;
            }
            idx += 1;
        }
    }
    let mut plan = Plan {
        regions,
        sites,
        list: list.context("no list buffer")?,
        texture: texture.context("no texture")?,
        uav: uav.context("no storage image")?,
        sampler: sampler.context("no sampler")?,
    };
    plan.canonicalize();
    Ok(plan)
}

impl Plan {
    /// Human readable path of a region, e.g. `table+0xb60->+0xadc`.
    pub(crate) fn path(&self, region: usize) -> String {
        match self.regions[region].parent {
            None => {
                if region == 0 {
                    "table(s0:1)".into()
                } else {
                    "srt(s2:3)".into()
                }
            }
            Some((p, off)) => format!("{}[+{off:#x}]", self.path(p)),
        }
    }
}

impl Plan {
    /// Renumber regions by path so every SkyClassified program shares one binding table.
    fn canonicalize(&mut self) {
        let n = self.regions.len();
        let mut order: Vec<usize> = (0..n).collect();
        let keys: Vec<String> = (0..n).map(|i| self.path(i)).collect();
        order.sort_by(|&a, &b| {
            let key = |i: usize| (i >= 2, if i >= 2 { keys[i].as_str() } else { "" }, i);
            key(a).cmp(&key(b))
        });
        let mut new_of = vec![0usize; n];
        for (new, &old) in order.iter().enumerate() {
            new_of[old] = new;
        }
        let old_regions = std::mem::take(&mut self.regions);
        self.regions = order
            .iter()
            .map(|&old| {
                let mut r = old_regions[old].clone();
                r.parent = r.parent.map(|(p, o)| (new_of[p], o));
                r
            })
            .collect();
        for s in &mut self.sites {
            match s {
                Site::Words { region, .. } | Site::List { region } => *region = new_of[*region],
                _ => {}
            }
        }
        for t in [&mut self.list, &mut self.texture, &mut self.uav] {
            t.0 = new_of[t.0];
        }
    }

    pub(crate) fn region_by_path(&self, path: &str) -> Option<usize> {
        (0..self.regions.len()).find(|&i| self.path(i) == path)
    }
}

// ---------------------------------------------------------------------------
// Scalar helpers shared by the reference interpreter and the test oracles.

pub(crate) fn f16_to_f32(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) & 1, (h >> 10) & 0x1f, h & 0x3ff);
    let sign = if s == 1 { -1.0f32 } else { 1.0 };
    match e {
        0 => sign * (m as f32) * 2f32.powi(-24),
        31 => {
            if m == 0 {
                sign * f32::INFINITY
            } else {
                f32::NAN
            }
        }
        _ => sign * (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15),
    }
}

/// Round-to-nearest-even f32 -> f16 (the `v_cvt_f16_f32` default round mode).
pub(crate) fn f32_to_f16(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32;
    let man = b & 0x7f_ffff;
    if exp == 0xff {
        return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 31 {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = man | 0x80_0000;
        let shift = (14 - e) as u32;
        let half = m >> shift;
        let rem = m & ((1 << shift) - 1);
        let mid = 1 << (shift - 1);
        let r = if rem > mid || (rem == mid && half & 1 == 1) {
            half + 1
        } else {
            half
        };
        return sign | r as u16;
    }
    let half = ((e as u32) << 10) | (man >> 13);
    let rem = man & 0x1fff;
    let r = if rem > 0x1000 || (rem == 0x1000 && half & 1 == 1) {
        half + 1
    } else {
        half
    };
    sign | r as u16
}

fn med3(a: f32, b: f32, c: f32) -> f32 {
    a.min(b).max(a.max(b).min(c))
}

// ---------------------------------------------------------------------------
// Wave64 reference interpreter (lockstep lanes, per-wave scalar state, LDS and barriers).

#[derive(Clone, Debug, Default)]
pub(crate) struct Tex {
    pub w: usize,
    pub h: usize,
    pub texels: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Uav {
    pub w: usize,
    pub h: usize,
    pub layers: usize,
    /// RGBA f16 bit patterns, `(layer * h + y) * w + x`.
    pub texels: Vec<[u16; 4]>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Env {
    /// Dword contents of each plan region (`regions[i][byte / 4]`); missing dwords read as 0.
    pub regions: Vec<Vec<u32>>,
    pub list: Vec<u32>,
    pub tex: Tex,
    pub uav: Uav,
}

impl Env {
    pub(crate) fn word(&self, region: usize, byte: u32) -> u32 {
        self.regions
            .get(region)
            .and_then(|r| r.get(byte as usize / 4))
            .copied()
            .unwrap_or(0)
    }
    /// Bilinear clamp-to-edge sample at normalized coordinates (level 0).
    pub(crate) fn sample(&self, s: f32, t: f32) -> [f32; 4] {
        let (w, h) = (self.tex.w as i64, self.tex.h as i64);
        if w == 0 || h == 0 {
            return [0.0; 4];
        }
        let (x, y) = (s * w as f32 - 0.5, t * h as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |xi: i64, yi: i64| {
            self.tex.texels[(yi.clamp(0, h - 1) * w + xi.clamp(0, w - 1)) as usize]
        };
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (a, b, c, d) = (
            at(x0, y0),
            at(x0 + 1, y0),
            at(x0, y0 + 1),
            at(x0 + 1, y0 + 1),
        );
        let mut out = [0.0; 4];
        for k in 0..4 {
            out[k] =
                (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LdsAccess {
    pub ins: usize,
    /// Flat local invocation index of the accessing lane.
    pub lid: u32,
    pub dword: u32,
    pub write: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Trace {
    pub lds: Vec<LdsAccess>,
    pub undefined_vgpr_reads: usize,
    pub undefined_sgpr_reads: usize,
    /// One record per executed `v_readfirstlane_b32`: (instruction, first active lane, value
    /// identical across all active lanes of the wave).
    pub readfirstlane: Vec<(usize, usize, bool)>,
}

struct Wave {
    pc: usize,
    sgpr: [u32; 128],
    sdef: [bool; 128],
    vgpr: Vec<[u32; 64]>,
    vdef: Vec<[bool; 64]>,
    exec: u64,
    done: bool,
    at_barrier: bool,
}

pub(crate) struct GroupCfg {
    pub workgroup: [u16; 3],
    pub id_components: u8,
    pub tgid_x: u32,
    /// `Some(barrier instruction indices)`: model the 32-lane port instead of Wave64 lockstep.
    /// Each 32-lane half sees its own LDS writes immediately but other halves' writes only after a
    /// publication point (the given barriers, `s_barrier`, and the wave-reduction barriers). This is
    /// the adversarial visibility any legal subgroup schedule may produce.
    pub port_barriers: Option<Vec<usize>>,
}

/// LDS with optional per-half write buffering (see `GroupCfg::port_barriers`).
struct LdsModel {
    lds: Vec<u32>,
    pend: Vec<BTreeMap<u32, u32>>,
    port: bool,
}
impl LdsModel {
    fn read(&self, half: usize, d: u32) -> u32 {
        if self.port {
            if let Some(v) = self.pend[half].get(&d) {
                return *v;
            }
        }
        self.lds.get(d as usize).copied().unwrap_or(0)
    }
    fn write(&mut self, half: usize, d: u32, v: u32) {
        if (d as usize) < self.lds.len() {
            if self.port {
                self.pend[half].insert(d, v);
            } else {
                self.lds[d as usize] = v;
            }
        }
    }
    fn publish(&mut self) {
        for h in 0..self.pend.len() {
            for (d, v) in std::mem::take(&mut self.pend[h]) {
                self.lds[d as usize] = v;
            }
        }
    }
}

pub(crate) fn interpret(
    prog: &Program,
    plan: &Plan,
    env: &mut Env,
    cfg: &GroupCfg,
    lds_dwords: usize,
) -> Result<Trace> {
    let threads = cfg.workgroup.iter().map(|&d| d as usize).product::<usize>();
    ensure!(threads % 64 == 0, "workgroup is not a multiple of 64 lanes");
    let mut lds = LdsModel {
        lds: vec![0u32; lds_dwords],
        pend: vec![BTreeMap::new(); threads / 32],
        port: cfg.port_barriers.is_some(),
    };
    let port_set: std::collections::BTreeSet<usize> =
        cfg.port_barriers.iter().flatten().copied().collect();
    let mut trace = Trace::default();
    let pc_to_idx: BTreeMap<u32, usize> = prog
        .ins
        .iter()
        .enumerate()
        .map(|(i, x)| (x.pc, i))
        .collect();
    let mut waves: Vec<Wave> = (0..threads / 64)
        .map(|_| {
            let mut sgpr = [0u32; 128];
            let mut sdef = [false; 128];
            sgpr[4] = cfg.tgid_x;
            for r in [0usize, 1, 2, 3, 4] {
                sdef[r] = true;
            }
            Wave {
                pc: 0,
                sgpr,
                sdef,
                vgpr: vec![[0; 64]; 256],
                vdef: vec![[false; 64]; 256],
                exec: !0,
                done: false,
                at_barrier: false,
            }
        })
        .collect();
    for (wi, w) in waves.iter_mut().enumerate() {
        for lane in 0..64 {
            let lid = wi * 64 + lane;
            let (x, y) = (
                lid % cfg.workgroup[0] as usize,
                lid / cfg.workgroup[0] as usize,
            );
            w.vgpr[0][lane] = x as u32;
            w.vdef[0][lane] = true;
            if cfg.id_components >= 2 {
                w.vgpr[1][lane] = y as u32;
                w.vdef[1][lane] = true;
            }
        }
    }
    let mut steps = 0usize;
    loop {
        let mut progressed = false;
        for wi in 0..waves.len() {
            while !waves[wi].done && !waves[wi].at_barrier {
                steps += 1;
                ensure!(steps < 5_000_000, "interpreter step budget exhausted");
                if lds.port {
                    let idx = waves[wi].pc;
                    let op = prog.ins[idx].op;
                    if port_set.contains(&idx)
                        || matches!(
                            op,
                            Op::SBarrier
                                | Op::SCbranchExecz
                                | Op::SCbranchVccnz
                                | Op::VReadFirstLane
                        )
                    {
                        lds.publish();
                    }
                }
                step(
                    prog, plan, env, &mut waves, wi, &mut lds, &mut trace, cfg, &pc_to_idx,
                )?;
                progressed = true;
            }
        }
        if waves.iter().all(|w| w.done) {
            break;
        }
        if waves.iter().all(|w| w.done || w.at_barrier) {
            ensure!(
                waves.iter().all(|w| w.at_barrier),
                "s_barrier with a finished wave"
            );
            for w in &mut waves {
                w.at_barrier = false;
            }
        } else if !progressed {
            bail!("wave scheduling made no progress");
        }
    }
    Ok(trace)
}

#[allow(clippy::too_many_arguments)]
fn step(
    prog: &Program,
    plan: &Plan,
    env: &mut Env,
    waves: &mut [Wave],
    wi: usize,
    lds: &mut LdsModel,
    trace: &mut Trace,
    cfg: &GroupCfg,
    pc_to_idx: &BTreeMap<u32, usize>,
) -> Result<()> {
    let idx = waves[wi].pc;
    let ins = prog.ins[idx];
    let w = &mut waves[wi];
    w.pc += 1;
    let exec = w.exec;
    // --- operand access -------------------------------------------------------------------
    macro_rules! sget {
        ($r:expr) => {{
            let r = $r as usize;
            if r == EXEC as usize {
                exec as u32
            } else if r == EXEC as usize + 1 {
                (exec >> 32) as u32
            } else {
                if !w.sdef[r] {
                    trace.undefined_sgpr_reads += 1;
                }
                w.sgpr[r]
            }
        }};
    }
    let sel = |v: u32, s: u8| match s {
        4 => v & 0xffff,
        5 => v >> 16,
        _ => v,
    };
    macro_rules! src {
        ($i:expr, $lane:expr) => {{
            match ins.src[$i] {
                Opd::K(k) => k,
                Opd::S(r) => sel(sget!(r), ins.m.sel[$i.min(1)]),
                Opd::V(v) => {
                    if !w.vdef[v as usize][$lane] {
                        trace.undefined_vgpr_reads += 1;
                    }
                    sel(w.vgpr[v as usize][$lane], ins.m.sel[$i.min(1)])
                }
                Opd::None => 0,
            }
        }};
    }
    // 32-bit scalar value of an operand for SALU instructions.
    let sval = |w: &Wave, o: Opd| -> u32 {
        match o {
            Opd::K(k) => k,
            Opd::S(r) => w.sgpr[r as usize],
            _ => 0,
        }
    };
    let mask_of = |w: &Wave, r: u8| -> u64 {
        if r == EXEC {
            w.exec
        } else {
            u64::from(w.sgpr[r as usize]) | (u64::from(w.sgpr[r as usize + 1]) << 32)
        }
    };
    let set_mask = |w: &mut Wave, r: u8, m: u64| {
        if r == EXEC {
            w.exec = m;
        } else {
            w.sgpr[r as usize] = m as u32;
            w.sgpr[r as usize + 1] = (m >> 32) as u32;
            w.sdef[r as usize] = true;
            w.sdef[r as usize + 1] = true;
        }
    };
    let set_s = |w: &mut Wave, r: u16, v: u32| {
        w.sgpr[r as usize] = v;
        w.sdef[r as usize] = true;
    };
    match ins.op {
        Op::SNop => {}
        Op::SEndPgm => w.done = true,
        Op::SBarrier => w.at_barrier = true,
        Op::SMovB32 | Op::SMovkI32 => {
            let v = sval(w, ins.src[0]);
            set_s(w, ins.dst, v);
        }
        Op::SMovB64 => {
            let m = match ins.src[0] {
                Opd::K(k) => (k as i32 as i64) as u64,
                Opd::S(r) => mask_of(w, r),
                _ => bail!("s_mov_b64 source"),
            };
            set_mask(w, ins.dst as u8, m);
        }
        Op::SNotB64 => {
            let Opd::S(r) = ins.src[0] else {
                bail!("s_not_b64 source")
            };
            let m = !mask_of(w, r);
            set_mask(w, ins.dst as u8, m);
        }
        Op::SBitReplicateB64B32 => {
            let v = sval(w, ins.src[0]);
            let mut m = 0u64;
            for i in 0..32 {
                if (v >> i) & 1 == 1 {
                    m |= 3 << (2 * i);
                }
            }
            set_mask(w, ins.dst as u8, m);
        }
        Op::SBrevB32 => {
            let v = sval(w, ins.src[0]).reverse_bits();
            set_s(w, ins.dst, v);
        }
        Op::SAddI32
        | Op::SSubI32
        | Op::SMulI32
        | Op::SMulHiU32
        | Op::SAndB32
        | Op::SLshrB32
        | Op::SBfmB32
        | Op::SPackLlB32B16 => {
            let (a, b) = (sval(w, ins.src[0]), sval(w, ins.src[1]));
            let v = match ins.op {
                Op::SAddI32 => a.wrapping_add(b),
                Op::SSubI32 => a.wrapping_sub(b),
                Op::SMulI32 => a.wrapping_mul(b),
                Op::SMulHiU32 => ((u64::from(a) * u64::from(b)) >> 32) as u32,
                Op::SAndB32 => a & b,
                Op::SLshrB32 => a >> (b & 31),
                Op::SBfmB32 => (((1u64 << (a & 31)) - 1) as u32) << (b & 31),
                Op::SPackLlB32B16 => (a & 0xffff) | (b << 16),
                _ => unreachable!(),
            };
            set_s(w, ins.dst, v);
        }
        Op::SBfmB64 => {
            let (a, b) = (sval(w, ins.src[0]), sval(w, ins.src[1]));
            let m = ((1u128 << (a & 63)) as u64).wrapping_sub(1) << (b & 63);
            set_mask(w, ins.dst as u8, m);
        }
        Op::SCbranchExecz | Op::SCbranchVccnz => {
            let taken = if ins.op == Op::SCbranchExecz {
                w.exec == 0
            } else {
                mask_of(w, VCC) != 0
            };
            if taken {
                w.pc = *pc_to_idx
                    .get(&ins.target)
                    .context("branch target is not an instruction")?;
                ensure!(w.pc > idx, "backward branch");
            }
        }
        Op::SLoad(n) => match plan.sites[idx] {
            Site::Words { region, byte } => {
                for i in 0..n as u32 {
                    let v = env.word(region, byte + 4 * i);
                    set_s(w, ins.dst + i as u16, v);
                }
            }
            _ => {
                for i in 0..n as u16 {
                    w.sdef[(ins.dst + i) as usize] = false;
                }
            }
        },
        Op::SBufferLoad => {
            let Site::Words { region, byte } = plan.sites[idx] else {
                bail!("s_buffer_load site")
            };
            let v = env.word(region, byte);
            set_s(w, ins.dst, v);
        }
        Op::VReadFirstLane => {
            let lane = if exec == 0 {
                0
            } else {
                exec.trailing_zeros() as usize
            };
            let Opd::V(v) = ins.src[0] else {
                bail!("v_readfirstlane source")
            };
            let val = w.vgpr[v as usize][lane];
            let uniform = (0..64)
                .filter(|l| (exec >> l) & 1 == 1)
                .all(|l| w.vgpr[v as usize][l] == val);
            trace.readfirstlane.push((idx, lane, uniform));
            set_s(w, ins.dst, val);
        }
        Op::VCmp(cmp, x) => {
            let mut m = 0u64;
            for lane in 0..64 {
                if (exec >> lane) & 1 == 0 {
                    continue;
                }
                let (a, b) = (src!(0, lane), src!(1, lane));
                let r = match cmp {
                    Cmp::LeU32 => a <= b,
                    Cmp::GtU32 => a > b,
                    Cmp::NeU32 => a != b,
                    Cmp::GtF32 => fmod(a, ins.m, 0) > fmod(b, ins.m, 1),
                };
                if r {
                    m |= 1 << lane;
                }
            }
            // v_cmpx writes EXEC only (AMD RDNA 2 ISA XML: operand OPR_EXEC); v_cmp writes its SGPR pair.
            if x {
                w.exec = m;
            } else {
                set_mask(w, ins.dst as u8, m);
            }
        }
        Op::BufferLoadFormatX => {
            for lane in 0..64 {
                if (exec >> lane) & 1 == 0 {
                    continue;
                }
                let i =
                    src_vaddr(w, ins.mem.vaddr[0], lane, trace) as usize + ins.mem.off as usize / 4;
                let v = env.list.get(i).copied().unwrap_or(0);
                w.vgpr[ins.dst as usize - 256][lane] = v;
                w.vdef[ins.dst as usize - 256][lane] = true;
            }
        }
        Op::ImageSampleLz => {
            for lane in 0..64 {
                if (exec >> lane) & 1 == 0 {
                    continue;
                }
                let s = f32::from_bits(src_vaddr(w, ins.mem.vaddr[0], lane, trace));
                let t = f32::from_bits(src_vaddr(w, ins.mem.vaddr[1], lane, trace));
                let px = env.sample(s, t);
                let mut o = 0;
                for ch in 0..4 {
                    if (ins.mem.dmask >> ch) & 1 == 1 {
                        w.vgpr[ins.dst as usize - 256 + o][lane] = px[ch].to_bits();
                        w.vdef[ins.dst as usize - 256 + o][lane] = true;
                        o += 1;
                    }
                }
            }
        }
        Op::ImageStore => {
            ensure!(ins.mem.d16 && ins.mem.dmask == 0xf, "image_store form");
            for lane in 0..64 {
                if (exec >> lane) & 1 == 0 {
                    continue;
                }
                let (x, y, z) = (
                    src_vaddr(w, ins.mem.vaddr[0], lane, trace),
                    src_vaddr(w, ins.mem.vaddr[1], lane, trace),
                    src_vaddr(w, ins.mem.vaddr[2], lane, trace),
                );
                let (d0, d1) = (
                    w.vgpr[ins.mem.vdata as usize][lane],
                    w.vgpr[ins.mem.vdata as usize + 1][lane],
                );
                let u = &mut env.uav;
                if (x as usize) < u.w && (y as usize) < u.h && (z as usize) < u.layers {
                    u.texels[(z as usize * u.h + y as usize) * u.w + x as usize] =
                        [d0 as u16, (d0 >> 16) as u16, d1 as u16, (d1 >> 16) as u16];
                }
            }
        }
        Op::Ds(kind) => {
            let lid_base = (wi * 64) as u32;
            let rec = |lane: usize, dword: u32, write: bool, trace: &mut Trace| {
                trace.lds.push(LdsAccess {
                    ins: idx,
                    lid: lid_base + lane as u32,
                    dword,
                    write,
                });
            };
            for lane in 0..64 {
                if (exec >> lane) & 1 == 0 {
                    continue;
                }
                let base = src_vaddr(w, ins.mem.vaddr[0], lane, trace);
                let (o0, o1) = (ins.mem.off, ins.mem.off1);
                let off16 = o0 | (o1 << 8);
                let data = |w: &Wave, reg: u8, k: usize| w.vgpr[reg as usize + k][lane];
                let half = wi * 2 + lane / 32;
                let write = |lds: &mut LdsModel,
                             w: &Wave,
                             byte: u32,
                             reg: u8,
                             count: usize,
                             trace: &mut Trace| {
                    for k in 0..count {
                        let d = byte / 4 + k as u32;
                        rec(lane, d, true, trace);
                        lds.write(half, d, data(w, reg, k));
                    }
                };
                match kind {
                    DsKind::Write2B32 => {
                        write(lds, w, base + o0 * 4, ins.mem.vdata, 1, trace);
                        write(lds, w, base + o1 * 4, ins.mem.samp, 1, trace);
                    }
                    DsKind::Write2B64 => {
                        write(lds, w, base + o0 * 8, ins.mem.vdata, 2, trace);
                        write(lds, w, base + o1 * 8, ins.mem.samp, 2, trace);
                    }
                    DsKind::WriteB64 => write(lds, w, base + off16, ins.mem.vdata, 2, trace),
                    DsKind::WriteB128 => write(lds, w, base + off16, ins.mem.vdata, 4, trace),
                    DsKind::Read2B64 | DsKind::ReadB64 | DsKind::ReadB128 => {
                        let (chunks, count): (&[u32], usize) = match kind {
                            DsKind::Read2B64 => (&[o0 * 8, o1 * 8], 2),
                            DsKind::ReadB64 => (&[off16], 2),
                            _ => (&[off16], 4),
                        };
                        let mut out = Vec::new();
                        for c in chunks {
                            for k in 0..count {
                                let d = (base + c) / 4 + k as u32;
                                rec(lane, d, false, trace);
                                out.push(lds.read(half, d));
                            }
                        }
                        for (k, v) in out.into_iter().enumerate() {
                            w.vgpr[ins.dst as usize - 256 + k][lane] = v;
                            w.vdef[ins.dst as usize - 256 + k][lane] = true;
                        }
                    }
                }
            }
        }
        _ => {
            // Per-lane VALU.
            for lane in 0..64 {
                if (exec >> lane) & 1 == 0 {
                    continue;
                }
                let m = ins.m;
                let (a, b, c) = (src!(0, lane), src!(1, lane), src!(2, lane));
                let dst = ins.dst as usize - 256;
                let old = w.vgpr[dst][lane];
                let f = |x: u32, i: usize| fmod(x, m, i);
                let omod = |v: f32| -> f32 {
                    let v = match m.omod {
                        1 => v * 2.0,
                        2 => v * 4.0,
                        3 => v * 0.5,
                        _ => v,
                    };
                    if m.clamp { v.clamp(0.0, 1.0) } else { v }
                };
                let r: u32 = match ins.op {
                    Op::VMov => a,
                    Op::VAnd => a & b,
                    Op::VLshrrev => b >> (a & 31),
                    Op::VAddU32 => a.wrapping_add(b),
                    Op::VSubU32 => a.wrapping_sub(b),
                    Op::VSubrevU32 => b.wrapping_sub(a),
                    Op::VMulU32U24 => (a & 0xff_ffff).wrapping_mul(b & 0xff_ffff),
                    Op::VMulLoU32 => a.wrapping_mul(b),
                    Op::VMulHiU32 => ((u64::from(a) * u64::from(b)) >> 32) as u32,
                    Op::VLshlAdd => (a << (b & 31)).wrapping_add(c),
                    Op::VBfrev => a.reverse_bits(),
                    Op::VCndmask => {
                        let Opd::S(mr) = ins.src[2] else {
                            bail!("v_cndmask mask")
                        };
                        if (mask_of(w, mr) >> lane) & 1 == 1 {
                            b
                        } else {
                            a
                        }
                    }
                    Op::VCvtF32U32 => (a as f32).to_bits(),
                    Op::VCvtF32I32 => ((a as i32) as f32).to_bits(),
                    Op::VCvtU32F32 => f(a, 0) as u32,
                    Op::VCvtI32F32 => (f(a, 0) as i32) as u32,
                    Op::VCvtF16F32 => u32::from(f32_to_f16(f(a, 0))),
                    Op::VMed3F32 => omod(med3(f(a, 0), f(b, 1), f(c, 2))).to_bits(),
                    Op::VMed3F16 => {
                        let h = |x: u32, i: usize| {
                            let half = if (m.op_sel >> i) & 1 == 1 {
                                x >> 16
                            } else {
                                x & 0xffff
                            };
                            let half = if (m.neg >> i) & 1 == 1 {
                                half ^ 0x8000
                            } else {
                                half
                            };
                            f16_to_f32(half as u16)
                        };
                        u32::from(f32_to_f16(med3(h(a, 0), h(b, 1), h(c, 2))))
                    }
                    Op::VFmaMixF32 => {
                        let x = |v: u32, i: usize| -> f32 {
                            let t = if (m.op_sel_hi >> i) & 1 == 1 {
                                let half = if (m.op_sel >> i) & 1 == 1 {
                                    v >> 16
                                } else {
                                    v & 0xffff
                                };
                                f16_to_f32(half as u16)
                            } else {
                                f32::from_bits(v)
                            };
                            if (m.neg >> i) & 1 == 1 { -t } else { t }
                        };
                        x(a, 0).mul_add(x(b, 1), x(c, 2)).to_bits()
                    }
                    Op::VMulF32 => omod(f(a, 0) * f(b, 1)).to_bits(),
                    Op::VAddF32 => omod(f(a, 0) + f(b, 1)).to_bits(),
                    Op::VSubF32 => omod(f(a, 0) - f(b, 1)).to_bits(),
                    Op::VSubrevF32 => omod(f(b, 1) - f(a, 0)).to_bits(),
                    Op::VMadF32 => omod(f(a, 0) * f(b, 1) + f(c, 2)).to_bits(),
                    Op::VMacF32 => omod(f(a, 0) * f(b, 1) + f32::from_bits(old)).to_bits(),
                    Op::VMadakF32 | Op::VFmaakF32 => {
                        (f(a, 0) * f(b, 1) + f32::from_bits(c)).to_bits()
                    }
                    Op::VMinF32 => omod(f(a, 0).min(f(b, 1))).to_bits(),
                    Op::VMaxF32 => omod(f(a, 0).max(f(b, 1))).to_bits(),
                    Op::VFractF32 => {
                        let x = f(a, 0);
                        (x - x.floor()).to_bits()
                    }
                    Op::VRcpF32 | Op::VRcpIflagF32 => (1.0 / f(a, 0)).to_bits(),
                    Op::VSqrtF32 => f(a, 0).sqrt().to_bits(),
                    Op::VSinF32 => (f(a, 0) * std::f32::consts::TAU).sin().to_bits(),
                    Op::VCosF32 => (f(a, 0) * std::f32::consts::TAU).cos().to_bits(),
                    other => bail!("interpreter: unhandled {other:?}"),
                };
                w.vgpr[dst][lane] = r;
                w.vdef[dst][lane] = true;
            }
        }
    }
    let _ = cfg;
    Ok(())
}

fn src_vaddr(w: &Wave, v: u8, lane: usize, trace: &mut Trace) -> u32 {
    if !w.vdef[v as usize][lane] {
        trace.undefined_vgpr_reads += 1;
    }
    w.vgpr[v as usize][lane]
}

/// Apply per-source float modifiers (abs then neg).
fn fmod(x: u32, m: Mods, i: usize) -> f32 {
    let mut v = f32::from_bits(x);
    if (m.abs >> i) & 1 == 1 {
        v = v.abs();
    }
    if (m.neg >> i) & 1 == 1 {
        v = -v;
    }
    v
}

// ---------------------------------------------------------------------------
// LDS publication points (Wave64 lockstep -> 32-lane subgroups).

/// Instruction indices before which the 32-lane lowering emits a workgroup barrier
/// in addition to the program's own `s_barrier`s and the wave-reduction barriers.
/// A barrier separates every LDS write from a later read (RAW) and every LDS read
/// from a later write (WAR) since the previous barrier. WAW is not separated: the
/// dynamic check in the tests proves no two lanes write one dword between barriers.
pub(crate) fn barrier_points(prog: &Program) -> Vec<usize> {
    let (mut pending_write, mut pending_read) = (false, false);
    let mut out = Vec::new();
    for (i, ins) in prog.ins.iter().enumerate() {
        match ins.op {
            Op::SBarrier => {
                pending_write = false;
                pending_read = false;
            }
            Op::SCbranchExecz | Op::SCbranchVccnz | Op::VReadFirstLane => {
                // wave reductions contain their own barriers
                pending_write = false;
                pending_read = false;
            }
            Op::Ds(k) => {
                let write = matches!(
                    k,
                    DsKind::Write2B32 | DsKind::Write2B64 | DsKind::WriteB64 | DsKind::WriteB128
                );
                if (write && pending_read) || (!write && pending_write) {
                    out.push(i);
                    pending_write = false;
                    pending_read = false;
                }
                if write {
                    pending_write = true;
                } else {
                    pending_read = true;
                }
            }
            _ => {}
        }
    }
    out
}

/// Cross-subgroup LDS dependences (reader/writer in different 32-lane halves of the
/// workgroup) that are not ordered by a barrier. `barriers` are the instruction
/// indices before which a barrier runs; `Op::SBarrier` instructions count as well.
pub(crate) fn unordered_hazards(
    prog: &Program,
    trace: &Trace,
    barriers: &[usize],
) -> Vec<(LdsAccess, LdsAccess)> {
    // Barrier positions in half-instruction units: before ins i = 2*i - 1, s_barrier at j = 2*j.
    let mut pos: Vec<usize> = barriers.iter().map(|&i| 2 * i - 1).collect();
    for (i, ins) in prog.ins.iter().enumerate() {
        if matches!(
            ins.op,
            Op::SBarrier | Op::SCbranchExecz | Op::SCbranchVccnz | Op::VReadFirstLane
        ) {
            pos.push(2 * i);
        }
    }
    pos.sort_unstable();
    let ordered = |a: usize, b: usize| pos.iter().any(|&p| p > 2 * a && p < 2 * b);
    let mut by_dword: BTreeMap<u32, Vec<LdsAccess>> = BTreeMap::new();
    for a in &trace.lds {
        by_dword.entry(a.dword).or_default().push(*a);
    }
    let mut bad = Vec::new();
    for list in by_dword.values() {
        for (i, a) in list.iter().enumerate() {
            for b in &list[i + 1..] {
                if (!a.write && !b.write) || a.lid / 32 == b.lid / 32 {
                    continue;
                }
                let (first, second) = if a.ins <= b.ins { (a, b) } else { (b, a) };
                if first.ins == second.ins || !ordered(first.ins, second.ins) {
                    bad.push((*first, *second));
                }
            }
        }
    }
    bad
}

// ---------------------------------------------------------------------------
// SPIR-V lowering (SIMT, one invocation per title lane; see the module docs).

#[derive(Clone, Copy, Debug)]
pub(crate) struct LowerOptions {
    /// Insert the LDS publication barriers of `barrier_points`. Disabling it exists only
    /// for the negative probe that demonstrates why the port needs them.
    pub publish_barriers: bool,
}
impl Default for LowerOptions {
    fn default() -> Self {
        LowerOptions {
            publish_barriers: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BindingKind {
    /// `buffer_load_format_x` list: R32_UINT elements, bound as a read-only `uint[]` storage buffer.
    List,
    /// Read-only `uint[]` storage buffer holding the dwords the program reads from a table region.
    Words { region: usize },
    /// `image_sample_lz` source: combined image sampler (immutable clamp-to-edge bilinear sampler).
    Texture,
    /// `image_store` target: `Rgba16f` storage image, 2D array.
    Uav,
}

#[derive(Clone, Debug)]
pub(crate) struct BindingDesc {
    pub binding: u32,
    pub kind: BindingKind,
    pub path: String,
    /// Byte offsets read from a `Words` region (the buffer must cover `max + 4` bytes).
    pub words: Vec<u32>,
}

#[derive(Debug)]
pub(crate) struct Lowered {
    pub spirv: Vec<u32>,
    pub bindings: Vec<BindingDesc>,
    pub workgroup: [u16; 3],
    pub inserted_barriers: usize,
    pub wave_gathers: usize,
}

/// The binding table of a plan (stable across the four programs: shared region paths).
pub(crate) fn binding_table(plan: &Plan) -> Vec<BindingDesc> {
    let mut out = vec![BindingDesc {
        binding: 0,
        kind: BindingKind::List,
        path: plan.path(plan.list_region()),
        words: vec![],
    }];
    for (i, r) in plan.regions.iter().enumerate() {
        if !r.words.is_empty() {
            out.push(BindingDesc {
                binding: out.len() as u32,
                kind: BindingKind::Words { region: i },
                path: plan.path(i),
                words: r.words.iter().copied().collect(),
            });
        }
    }
    let n = out.len() as u32;
    out.push(BindingDesc {
        binding: n,
        kind: BindingKind::Texture,
        path: format!("{}[+{:#x}]", plan.path(plan.texture.0), plan.texture.1),
        words: vec![],
    });
    out.push(BindingDesc {
        binding: n + 1,
        kind: BindingKind::Uav,
        path: format!("{}[+{:#x}]", plan.path(plan.uav.0), plan.uav.1),
        words: vec![],
    });
    out
}

impl Plan {
    /// The V# region that backs the `buffer_load_format_x` list.
    pub(crate) fn list_region(&self) -> usize {
        self.sites
            .iter()
            .find_map(|s| {
                if let Site::List { region } = s {
                    Some(*region)
                } else {
                    None
                }
            })
            .expect("plan has a list")
    }
}

mod spv {
    pub const EXT_INST_IMPORT: u16 = 11;
    pub const EXT_INST: u16 = 12;
    pub const MEMORY_MODEL: u16 = 14;
    pub const ENTRY_POINT: u16 = 15;
    pub const EXECUTION_MODE: u16 = 16;
    pub const CAPABILITY: u16 = 17;
    pub const TYPE_VOID: u16 = 19;
    pub const TYPE_BOOL: u16 = 20;
    pub const TYPE_INT: u16 = 21;
    pub const TYPE_FLOAT: u16 = 22;
    pub const TYPE_VECTOR: u16 = 23;
    pub const TYPE_IMAGE: u16 = 25;
    pub const TYPE_SAMPLED_IMAGE: u16 = 27;
    pub const TYPE_ARRAY: u16 = 28;
    pub const TYPE_RUNTIME_ARRAY: u16 = 29;
    pub const TYPE_STRUCT: u16 = 30;
    pub const TYPE_POINTER: u16 = 32;
    pub const TYPE_FUNCTION: u16 = 33;
    pub const CONSTANT_TRUE: u16 = 41;
    pub const CONSTANT_FALSE: u16 = 42;
    pub const CONSTANT: u16 = 43;
    pub const FUNCTION: u16 = 54;
    pub const FUNCTION_END: u16 = 56;
    pub const VARIABLE: u16 = 59;
    pub const LOAD: u16 = 61;
    pub const STORE: u16 = 62;
    pub const ACCESS_CHAIN: u16 = 65;
    pub const ARRAY_LENGTH: u16 = 68;
    pub const DECORATE: u16 = 71;
    pub const MEMBER_DECORATE: u16 = 72;
    pub const COMPOSITE_CONSTRUCT: u16 = 80;
    pub const COMPOSITE_EXTRACT: u16 = 81;
    pub const IMAGE_SAMPLE_EXPLICIT_LOD: u16 = 88;
    pub const IMAGE_WRITE: u16 = 99;
    pub const IMAGE_QUERY_SIZE: u16 = 104;
    pub const CONVERT_F_TO_U: u16 = 109;
    pub const CONVERT_F_TO_S: u16 = 110;
    pub const CONVERT_S_TO_F: u16 = 111;
    pub const CONVERT_U_TO_F: u16 = 112;
    pub const BITCAST: u16 = 124;
    pub const F_NEGATE: u16 = 127;
    pub const I_ADD: u16 = 128;
    pub const F_ADD: u16 = 129;
    pub const I_SUB: u16 = 130;
    pub const F_SUB: u16 = 131;
    pub const I_MUL: u16 = 132;
    pub const F_MUL: u16 = 133;
    pub const F_DIV: u16 = 136;
    pub const U_MUL_EXTENDED: u16 = 151;
    pub const IS_NAN: u16 = 156;
    pub const LOGICAL_OR: u16 = 166;
    pub const LOGICAL_AND: u16 = 167;
    pub const LOGICAL_NOT: u16 = 168;
    pub const SELECT: u16 = 169;
    pub const I_NOT_EQUAL: u16 = 171;
    pub const U_GREATER_THAN: u16 = 172;
    pub const U_GREATER_THAN_EQUAL: u16 = 174;
    pub const U_LESS_THAN: u16 = 176;
    pub const U_LESS_THAN_EQUAL: u16 = 178;
    pub const F_ORD_GREATER_THAN: u16 = 186;
    pub const F_ORD_GREATER_THAN_EQUAL: u16 = 190;
    pub const SHIFT_RIGHT_LOGICAL: u16 = 194;
    pub const SHIFT_LEFT_LOGICAL: u16 = 196;
    pub const BITWISE_OR: u16 = 197;
    pub const BITWISE_XOR: u16 = 198;
    pub const BITWISE_AND: u16 = 199;
    pub const BIT_REVERSE: u16 = 204;
    pub const CONTROL_BARRIER: u16 = 224;
    pub const SELECTION_MERGE: u16 = 247;
    pub const LABEL: u16 = 248;
    pub const BRANCH: u16 = 249;
    pub const BRANCH_CONDITIONAL: u16 = 250;
    pub const RETURN: u16 = 253;
    // GLSL.std.450
    pub const G_FABS: u32 = 4;
    pub const G_FRACT: u32 = 10;
    pub const G_SIN: u32 = 13;
    pub const G_COS: u32 = 14;
    pub const G_SQRT: u32 = 31;
    pub const G_FMIN: u32 = 37;
    pub const G_FMAX: u32 = 40;
    pub const G_FCLAMP: u32 = 43;
    pub const G_FMA: u32 = 50;
    pub const G_PACK_HALF: u32 = 58;
    pub const G_UNPACK_HALF: u32 = 62;
    pub const G_NMIN: u32 = 79;
    pub const G_NMAX: u32 = 80;
}

use spv as s;

const WORKGROUP: u32 = 4;
const STORAGE_BUFFER: u32 = 12;
const UNIFORM_CONSTANT: u32 = 0;
const INPUT: u32 = 1;

struct B {
    next: u32,
    deco: Vec<u32>,
    globals: Vec<u32>,
    body: Vec<u32>,
    memo: BTreeMap<(u16, Vec<u32>), u32>,
}

fn put(sec: &mut Vec<u32>, op: u16, ops: &[u32]) {
    sec.push(((ops.len() as u32 + 1) << 16) | u32::from(op));
    sec.extend_from_slice(ops);
}

impl B {
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
    fn ty(&mut self, op: u16, ops: &[u32]) -> u32 {
        if let Some(&i) = self.memo.get(&(op, ops.to_vec())) {
            return i;
        }
        let id = self.id();
        let mut all = vec![id];
        all.extend_from_slice(ops);
        put(&mut self.globals, op, &all);
        self.memo.insert((op, ops.to_vec()), id);
        id
    }
    /// Memoized constant: `OpConstant* %type %id operands`.
    fn k(&mut self, op: u16, ty: u32, ops: &[u32]) -> u32 {
        let mut key = vec![ty];
        key.extend_from_slice(ops);
        if let Some(&i) = self.memo.get(&(op, key.clone())) {
            return i;
        }
        let id = self.id();
        let mut all = vec![ty, id];
        all.extend_from_slice(ops);
        put(&mut self.globals, op, &all);
        self.memo.insert((op, key), id);
        id
    }
    fn uniq(&mut self, op: u16, ops: &[u32]) -> u32 {
        let id = self.id();
        let mut all = vec![id];
        all.extend_from_slice(ops);
        put(&mut self.globals, op, &all);
        id
    }
    fn val(&mut self, op: u16, ty: u32, ops: &[u32]) -> u32 {
        let id = self.id();
        let mut all = vec![ty, id];
        all.extend_from_slice(ops);
        put(&mut self.body, op, &all);
        id
    }
    fn emit(&mut self, op: u16, ops: &[u32]) {
        put(&mut self.body, op, ops);
    }
    fn deco(&mut self, ops: &[u32]) {
        put(&mut self.deco, s::DECORATE, ops);
    }
}

#[derive(Clone, Copy)]
struct Layout {
    t_void: u32,
    t_bool: u32,
    t_u32: u32,
    t_i32: u32,
    t_f32: u32,
    t_v2f: u32,
    t_v4f: u32,
    t_v3u: u32,
    t_v3i: u32,
    t_umul: u32,
    p_wg_u32: u32,
}

struct L<'a> {
    b: B,
    lay: Layout,
    glsl: u32,
    sg: Vec<Option<u32>>,
    /// Compile-time scalar constants (for lane masks built with scalar moves).
    sk: Vec<Option<u32>>,
    vg: Vec<Option<u32>>,
    masks: BTreeMap<u8, u32>,
    exec: Option<u32>,
    flags: Vec<(u32, u32)>,
    lid: u32,
    lane: u32,
    wave: u32,
    tgid: u32,
    lds: u32,
    balx: u32,
    balv: u32,
    list: (u32, u32),
    words: BTreeMap<usize, (u32, u32)>,
    tex: u32,
    tex_ty: u32,
    uav: u32,
    uav_ty: u32,
    lds_dwords: u32,
    wave_gathers: usize,
    _p: std::marker::PhantomData<&'a ()>,
}

fn str_words(text: &str) -> Vec<u32> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
    bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

pub(crate) fn lower(
    prog: &Program,
    plan: &Plan,
    spec: &SkySpec,
    opt: LowerOptions,
) -> Result<Lowered> {
    let threads: u32 = spec.workgroup.iter().map(|&d| u32::from(d)).product();
    ensure!(
        threads % 64 == 0 && threads <= 1024,
        "workgroup is not a multiple of one Wave64"
    );
    let mut b = B {
        next: 0,
        deco: vec![],
        globals: vec![],
        body: vec![],
        memo: BTreeMap::new(),
    };
    let t_void = b.ty(s::TYPE_VOID, &[]);
    let t_bool = b.ty(s::TYPE_BOOL, &[]);
    let t_u32 = b.ty(s::TYPE_INT, &[32, 0]);
    let t_i32 = b.ty(s::TYPE_INT, &[32, 1]);
    let t_f32 = b.ty(s::TYPE_FLOAT, &[32]);
    let t_v2f = b.ty(s::TYPE_VECTOR, &[t_f32, 2]);
    let t_v4f = b.ty(s::TYPE_VECTOR, &[t_f32, 4]);
    let t_v3u = b.ty(s::TYPE_VECTOR, &[t_u32, 3]);
    let t_v3i = b.ty(s::TYPE_VECTOR, &[t_i32, 3]);
    let t_umul = b.ty(s::TYPE_STRUCT, &[t_u32, t_u32]);
    let p_wg_u32 = b.ty(s::TYPE_POINTER, &[WORKGROUP, t_u32]);
    let p_in_u32 = b.ty(s::TYPE_POINTER, &[INPUT, t_u32]);
    let p_in_v3u = b.ty(s::TYPE_POINTER, &[INPUT, t_v3u]);
    let lay = Layout {
        t_void,
        t_bool,
        t_u32,
        t_i32,
        t_f32,
        t_v2f,
        t_v4f,
        t_v3u,
        t_v3i,
        t_umul,
        p_wg_u32,
    };
    let glsl = b.id();

    let bindings = binding_table(plan);
    let storage_words = |b: &mut B, binding: u32| -> (u32, u32) {
        let arr = b.uniq(s::TYPE_RUNTIME_ARRAY, &[t_u32]);
        b.deco(&[arr, 6, 4]);
        let st = b.uniq(s::TYPE_STRUCT, &[arr]);
        b.deco(&[st, 2]);
        put(&mut b.deco, s::MEMBER_DECORATE, &[st, 0, 35, 0]);
        put(&mut b.deco, s::MEMBER_DECORATE, &[st, 0, 24]); // NonWritable
        let ptr = b.uniq(s::TYPE_POINTER, &[STORAGE_BUFFER, st]);
        let var = b.id();
        put(&mut b.globals, s::VARIABLE, &[ptr, var, STORAGE_BUFFER]);
        b.deco(&[var, 34, 0]);
        b.deco(&[var, 33, binding]);
        let elem = b.ty(s::TYPE_POINTER, &[STORAGE_BUFFER, t_u32]);
        (var, elem)
    };
    let mut list = (0, 0);
    let mut words = BTreeMap::new();
    let (mut tex, mut tex_ty, mut uav, mut uav_ty) = (0, 0, 0, 0);
    for d in &bindings {
        match d.kind {
            BindingKind::List => list = storage_words(&mut b, d.binding),
            BindingKind::Words { region } => {
                words.insert(region, storage_words(&mut b, d.binding));
            }
            BindingKind::Texture => {
                let img = b.uniq(s::TYPE_IMAGE, &[t_f32, 1, 0, 0, 0, 1, 0]);
                let si = b.uniq(s::TYPE_SAMPLED_IMAGE, &[img]);
                let p = b.uniq(s::TYPE_POINTER, &[UNIFORM_CONSTANT, si]);
                tex = b.id();
                put(&mut b.globals, s::VARIABLE, &[p, tex, UNIFORM_CONSTANT]);
                b.deco(&[tex, 34, 0]);
                b.deco(&[tex, 33, d.binding]);
                tex_ty = si;
            }
            BindingKind::Uav => {
                let img = b.uniq(s::TYPE_IMAGE, &[t_f32, 1, 0, 1, 0, 2, 2]);
                let p = b.uniq(s::TYPE_POINTER, &[UNIFORM_CONSTANT, img]);
                uav = b.id();
                put(&mut b.globals, s::VARIABLE, &[p, uav, UNIFORM_CONSTANT]);
                b.deco(&[uav, 34, 0]);
                b.deco(&[uav, 33, d.binding]);
                uav_ty = img;
            }
        }
    }
    let mk_in = |b: &mut B, ptr: u32, builtin: u32| -> u32 {
        let v = b.id();
        put(&mut b.globals, s::VARIABLE, &[ptr, v, INPUT]);
        b.deco(&[v, 11, builtin]);
        v
    };
    let v_lid3 = mk_in(&mut b, p_in_v3u, 27);
    let v_lidx = mk_in(&mut b, p_in_u32, 29);
    let v_wg = mk_in(&mut b, p_in_v3u, 26);
    let mk_shared = |b: &mut B, len: u32| -> u32 {
        let c = b.k(s::CONSTANT, t_u32, &[len]);
        let arr = b.uniq(s::TYPE_ARRAY, &[t_u32, c]);
        let p = b.uniq(s::TYPE_POINTER, &[WORKGROUP, arr]);
        let v = b.id();
        put(&mut b.globals, s::VARIABLE, &[p, v, WORKGROUP]);
        v
    };
    let lds = mk_shared(&mut b, spec.lds_dwords);
    let balx = mk_shared(&mut b, threads);
    let balv = mk_shared(&mut b, threads);

    let main = b.id();
    let sig = b.ty(s::TYPE_FUNCTION, &[t_void]);
    let label = b.id();
    put(&mut b.body, s::FUNCTION, &[t_void, main, 0, sig]);
    put(&mut b.body, s::LABEL, &[label]);

    let mut l = L {
        b,
        lay,
        glsl,
        sg: vec![None; 128],
        sk: vec![None; 128],
        vg: vec![None; 256],
        masks: BTreeMap::new(),
        exec: None,
        flags: vec![],
        lid: 0,
        lane: 0,
        wave: 0,
        tgid: 0,
        lds,
        balx,
        balv,
        list,
        words,
        tex,
        tex_ty,
        uav,
        uav_ty,
        lds_dwords: spec.lds_dwords,
        wave_gathers: 0,
        _p: std::marker::PhantomData,
    };
    let lid = l.b.val(s::LOAD, t_u32, &[v_lidx]);
    let v3 = l.b.val(s::LOAD, t_v3u, &[v_lid3]);
    let id_x = l.b.val(s::COMPOSITE_EXTRACT, t_u32, &[v3, 0]);
    let id_y = l.b.val(s::COMPOSITE_EXTRACT, t_u32, &[v3, 1]);
    let wg = l.b.val(s::LOAD, t_v3u, &[v_wg]);
    l.tgid = l.b.val(s::COMPOSITE_EXTRACT, t_u32, &[wg, 0]);
    l.lid = lid;
    let c63 = l.u(63);
    let c6 = l.u(6);
    l.lane = l.b.val(s::BITWISE_AND, t_u32, &[lid, c63]);
    l.wave = l.b.val(s::SHIFT_RIGHT_LOGICAL, t_u32, &[lid, c6]);
    l.vg[0] = Some(id_x);
    if spec.id_components >= 2 {
        l.vg[1] = Some(id_y);
    }
    l.sg[4] = Some(l.tgid);
    let barriers: std::collections::BTreeSet<usize> = if opt.publish_barriers {
        barrier_points(prog).into_iter().collect()
    } else {
        Default::default()
    };
    let mut inserted = 0usize;
    for (i, ins) in prog.ins.iter().enumerate() {
        l.flags.retain(|&(t, _)| t != ins.pc);
        if barriers.contains(&i) {
            l.barrier();
            inserted += 1;
        }
        l.instruction(i, ins, plan)
            .with_context(|| format!("lowering {:?} at {:#x}", ins.op, ins.pc))?;
    }
    ensure!(
        l.flags.is_empty(),
        "a forward branch target was never reached"
    );
    let gathers = l.wave_gathers;
    let mut b = l.b;
    put(&mut b.body, s::RETURN, &[]);
    put(&mut b.body, s::FUNCTION_END, &[]);

    let mut out = vec![0x0723_0203, 0x0001_0300, 0, b.next + 1, 0];
    put(&mut out, s::CAPABILITY, &[1]); // Shader
    put(&mut out, s::CAPABILITY, &[50]); // ImageQuery
    let mut imp = vec![glsl];
    imp.extend(str_words("GLSL.std.450"));
    put(&mut out, s::EXT_INST_IMPORT, &imp);
    put(&mut out, s::MEMORY_MODEL, &[0, 1]);
    let mut entry = vec![5, main];
    entry.extend(str_words("main"));
    entry.extend([v_lid3, v_lidx, v_wg]);
    put(&mut out, s::ENTRY_POINT, &entry);
    put(
        &mut out,
        s::EXECUTION_MODE,
        &[
            main,
            17,
            u32::from(spec.workgroup[0]),
            u32::from(spec.workgroup[1]),
            u32::from(spec.workgroup[2]),
        ],
    );
    out.extend(b.deco);
    out.extend(b.globals);
    out.extend(b.body);
    Ok(Lowered {
        spirv: out,
        bindings,
        workgroup: spec.workgroup,
        inserted_barriers: inserted,
        wave_gathers: gathers,
    })
}

impl L<'_> {
    fn u(&mut self, v: u32) -> u32 {
        let t = self.lay.t_u32;
        self.b.k(s::CONSTANT, t, &[v])
    }
    fn f(&mut self, v: f32) -> u32 {
        let t = self.lay.t_f32;
        self.b.k(s::CONSTANT, t, &[v.to_bits()])
    }
    fn bool_c(&mut self, v: bool) -> u32 {
        let t = self.lay.t_bool;
        self.b.k(
            if v {
                s::CONSTANT_TRUE
            } else {
                s::CONSTANT_FALSE
            },
            t,
            &[],
        )
    }
    fn uop(&mut self, op: u16, a: u32, bb: u32) -> u32 {
        let t = self.lay.t_u32;
        self.b.val(op, t, &[a, bb])
    }
    fn fop2(&mut self, op: u16, a: u32, bb: u32) -> u32 {
        let t = self.lay.t_f32;
        self.b.val(op, t, &[a, bb])
    }
    fn bop(&mut self, op: u16, a: u32, bb: u32) -> u32 {
        let t = self.lay.t_bool;
        self.b.val(op, t, &[a, bb])
    }
    fn not(&mut self, a: u32) -> u32 {
        let t = self.lay.t_bool;
        self.b.val(s::LOGICAL_NOT, t, &[a])
    }
    fn sel(&mut self, c: u32, a: u32, bb: u32, ty: u32) -> u32 {
        self.b.val(s::SELECT, ty, &[c, a, bb])
    }
    fn to_f(&mut self, a: u32) -> u32 {
        let t = self.lay.t_f32;
        self.b.val(s::BITCAST, t, &[a])
    }
    fn to_u(&mut self, a: u32) -> u32 {
        let t = self.lay.t_u32;
        self.b.val(s::BITCAST, t, &[a])
    }
    fn ext(&mut self, ty: u32, inst: u32, args: &[u32]) -> u32 {
        let mut ops = vec![self.glsl, inst];
        ops.extend_from_slice(args);
        self.b.val(s::EXT_INST, ty, &ops)
    }
    fn barrier(&mut self) {
        let (w, sem) = (self.u(2), self.u(0x108));
        self.b.emit(s::CONTROL_BARRIER, &[w, w, sem]);
    }
    fn if_begin(&mut self, cond: u32) -> u32 {
        let (then, merge) = (self.b.id(), self.b.id());
        self.b.emit(s::SELECTION_MERGE, &[merge, 0]);
        self.b.emit(s::BRANCH_CONDITIONAL, &[cond, then, merge]);
        self.b.emit(s::LABEL, &[then]);
        merge
    }
    fn if_end(&mut self, merge: u32) {
        self.b.emit(s::BRANCH, &[merge]);
        self.b.emit(s::LABEL, &[merge]);
    }
    fn shared_ptr(&mut self, var: u32, index: u32) -> u32 {
        let p = self.lay.p_wg_u32;
        self.b.val(s::ACCESS_CHAIN, p, &[var, index])
    }

    /// Region-active predicate: `None` = statically true.
    fn active(&mut self) -> Option<u32> {
        let mut acc: Option<u32> = None;
        for k in 0..self.flags.len() {
            let n = self.not(self.flags[k].1);
            acc = Some(match acc {
                None => n,
                Some(a) => self.bop(s::LOGICAL_AND, a, n),
            });
        }
        acc
    }
    fn lane_pred(&mut self) -> Option<u32> {
        let a = self.active();
        match (self.exec, a) {
            (None, None) => None,
            (Some(e), None) => Some(e),
            (None, Some(a)) => Some(a),
            (Some(e), Some(a)) => Some(self.bop(s::LOGICAL_AND, e, a)),
        }
    }
    fn exec_or_true(&mut self) -> u32 {
        match self.exec {
            Some(e) => e,
            None => self.bool_c(true),
        }
    }
    fn sget(&mut self, r: u8) -> Result<u32> {
        ensure!(r != EXEC && r != EXEC + 1, "exec read as a scalar");
        ensure!(
            !self.masks.contains_key(&(r & !1)),
            "mask register s{r} read as a scalar"
        );
        Ok(match self.sg[r as usize] {
            Some(v) => v,
            None => self.u(0),
        })
    }
    fn sset_k(&mut self, r: u16, v: u32, k: Option<u32>) {
        let uniform = self.active().is_none();
        self.sset(r, v);
        self.sk[r as usize] = if uniform { k } else { None };
    }
    fn sset(&mut self, r: u16, v: u32) {
        let r = r as usize;
        self.sk[r] = None;
        self.masks.remove(&((r as u8) & !1));
        let t = self.lay.t_u32;
        let new = match (self.active(), self.sg[r]) {
            (None, _) => v,
            (Some(a), Some(old)) => self.sel(a, v, old, t),
            (Some(a), None) => {
                let z = self.u(0);
                self.sel(a, v, z, t)
            }
        };
        self.sg[r] = Some(new);
    }
    fn vget(&mut self, r: u8) -> u32 {
        match self.vg[r as usize] {
            Some(v) => v,
            None => self.u(0),
        }
    }
    fn vset(&mut self, r: u16, v: u32) {
        let r = (r - 256) as usize;
        let t = self.lay.t_u32;
        let new = match (self.lane_pred(), self.vg[r]) {
            (None, _) => v,
            (Some(p), Some(old)) => self.sel(p, v, old, t),
            (Some(p), None) => {
                let z = self.u(0);
                self.sel(p, v, z, t)
            }
        };
        self.vg[r] = Some(new);
    }
    /// Operand bits (SDWA selects applied).
    fn opd(&mut self, ins: &Ins, i: usize) -> Result<u32> {
        let v = match ins.src[i] {
            Opd::K(k) => self.u(k),
            Opd::S(r) => self.sget(r)?,
            Opd::V(r) => self.vget(r),
            Opd::None => self.u(0),
        };
        Ok(match ins.m.sel[i.min(1)] {
            4 => {
                let m = self.u(0xffff);
                self.uop(s::BITWISE_AND, v, m)
            }
            5 => {
                let c = self.u(16);
                self.uop(s::SHIFT_RIGHT_LOGICAL, v, c)
            }
            _ => v,
        })
    }
    /// Float operand with abs/neg modifiers.
    fn fopd(&mut self, ins: &Ins, i: usize) -> Result<u32> {
        let bits = self.opd(ins, i)?;
        let mut v = self.to_f(bits);
        let t = self.lay.t_f32;
        if (ins.m.abs >> i) & 1 == 1 {
            v = self.ext(t, s::G_FABS, &[v]);
        }
        if (ins.m.neg >> i) & 1 == 1 {
            v = self.b.val(s::F_NEGATE, t, &[v]);
        }
        Ok(v)
    }
    /// omod then clamp, as the interpreter's `omod`; returns bits.
    fn fres(&mut self, ins: &Ins, v: u32) -> u32 {
        let t = self.lay.t_f32;
        let mut v = v;
        match ins.m.omod {
            1 => {
                let c = self.f(2.0);
                v = self.fop2(s::F_MUL, v, c)
            }
            2 => {
                let c = self.f(4.0);
                v = self.fop2(s::F_MUL, v, c)
            }
            3 => {
                let c = self.f(0.5);
                v = self.fop2(s::F_MUL, v, c)
            }
            _ => {}
        }
        if ins.m.clamp {
            let (z, o) = (self.f(0.0), self.f(1.0));
            v = self.ext(t, s::G_FCLAMP, &[v, z, o]);
        }
        self.to_u(v)
    }
    fn const_mask_bit(&mut self, m: u64) -> u32 {
        let (lo, hi) = (self.u(m as u32), self.u((m >> 32) as u32));
        let c32 = self.u(32);
        let c31 = self.u(31);
        let lane = self.lane;
        let upper = self.bop(s::U_GREATER_THAN_EQUAL, lane, c32);
        let t = self.lay.t_u32;
        let word = self.sel(upper, hi, lo, t);
        let sh = self.uop(s::BITWISE_AND, lane, c31);
        let shifted = self.uop(s::SHIFT_RIGHT_LOGICAL, word, sh);
        let one = self.u(1);
        let bit = self.uop(s::BITWISE_AND, shifted, one);
        let z = self.u(0);
        self.bop(s::I_NOT_EQUAL, bit, z)
    }
    /// Gathers one bit (and optionally one value) from each of the 64 logical lanes of this wave.
    /// Returns (any lane's bit, value of the lowest set-bit lane or of lane 0 if none).
    fn wave_gather(&mut self, bit: u32, val: Option<u32>) -> (u32, u32) {
        self.wave_gathers += 1;
        let (one, zero) = (self.u(1), self.u(0));
        let t = self.lay.t_u32;
        let bu = self.sel(bit, one, zero, t);
        let (lid, balx, balv) = (self.lid, self.balx, self.balv);
        let p = self.shared_ptr(balx, lid);
        self.b.emit(s::STORE, &[p, bu]);
        if let Some(v) = val {
            let p = self.shared_ptr(balv, lid);
            self.b.emit(s::STORE, &[p, v]);
        }
        self.barrier();
        let base = {
            let (w, c6) = (self.wave, self.u(6));
            self.uop(s::SHIFT_LEFT_LOGICAL, w, c6)
        };
        let mut any = self.bool_c(false);
        let mut first = zero;
        for k in (0..64u32).rev() {
            let kc = self.u(k);
            let idx = self.uop(s::I_ADD, base, kc);
            let px = self.shared_ptr(balx, idx);
            let x = self.b.val(s::LOAD, t, &[px]);
            let xb = self.bop(s::I_NOT_EQUAL, x, zero);
            any = self.bop(s::LOGICAL_OR, any, xb);
            if val.is_some() {
                let pv = self.shared_ptr(balv, idx);
                let v = self.b.val(s::LOAD, t, &[pv]);
                first = if k == 63 {
                    v
                } else {
                    self.sel(xb, v, first, t)
                };
            }
        }
        if val.is_some() {
            // No set lane: v_readfirstlane reads lane 0.
            let p0 = self.shared_ptr(balv, base);
            let v0 = self.b.val(s::LOAD, t, &[p0]);
            first = self.sel(any, first, v0, t);
        }
        self.barrier();
        (any, first)
    }
    fn mask_get(&self, r: u8) -> Result<u32> {
        self.masks
            .get(&r)
            .copied()
            .with_context(|| format!("s{r} is not a wave mask here"))
    }
    fn set_mask(&mut self, r: u8, v: u32) {
        let t = self.lay.t_bool;
        let new = match self.active() {
            None => v,
            Some(a) => {
                let old = match self.masks.get(&r) {
                    Some(o) => *o,
                    None => self.bool_c(false),
                };
                self.sel(a, v, old, t)
            }
        };
        self.masks.insert(r, new);
        self.sg[r as usize] = None;
        self.sg[r as usize + 1] = None;
    }
    fn set_exec(&mut self, v: Option<u32>) {
        let t = self.lay.t_bool;
        self.exec = match (self.active(), v) {
            (None, v) => v,
            (Some(a), v) => {
                let new = match v {
                    Some(v) => v,
                    None => self.bool_c(true),
                };
                let old = self.exec_or_true();
                Some(self.sel(a, new, old, t))
            }
        };
    }
    fn mask_src(&mut self, o: Opd) -> Result<u32> {
        match o {
            Opd::S(r) if r == EXEC => Ok(self.exec_or_true()),
            Opd::S(r) if !self.masks.contains_key(&r) => {
                match (self.sk[r as usize], self.sk[r as usize + 1]) {
                    (Some(lo), Some(hi)) => {
                        Ok(self.const_mask_bit(u64::from(lo) | (u64::from(hi) << 32)))
                    }
                    _ => self.mask_get(r),
                }
            }
            Opd::S(r) => self.mask_get(r),
            _ => bail!("mask source operand"),
        }
    }

    fn instruction(&mut self, idx: usize, ins: &Ins, plan: &Plan) -> Result<()> {
        let t_u32 = self.lay.t_u32;
        let t_f32 = self.lay.t_f32;
        match ins.op {
            Op::SNop | Op::SEndPgm => {}
            Op::SBarrier => self.barrier(),
            Op::SMovB32 | Op::SMovkI32 => {
                let v = self.opd(ins, 0)?;
                let k = match ins.src[0] {
                    Opd::K(k) => Some(k),
                    Opd::S(r) => self.sk[r as usize],
                    _ => None,
                };
                self.sset_k(ins.dst, v, k);
            }
            Op::SBrevB32 => {
                let a = self.opd(ins, 0)?;
                let v = self.b.val(s::BIT_REVERSE, t_u32, &[a]);
                self.sset(ins.dst, v);
            }
            Op::SAddI32
            | Op::SSubI32
            | Op::SMulI32
            | Op::SMulHiU32
            | Op::SAndB32
            | Op::SLshrB32
            | Op::SBfmB32
            | Op::SPackLlB32B16 => {
                let (a, bb) = (self.opd(ins, 0)?, self.opd(ins, 1)?);
                let v = self.int2(ins.op, a, bb);
                let k = match (ins.op, ins.src[0], ins.src[1]) {
                    (Op::SPackLlB32B16, Opd::K(x), Opd::K(y)) => Some((x & 0xffff) | (y << 16)),
                    _ => None,
                };
                self.sset_k(ins.dst, v, k);
            }
            Op::SMovB64 => match (ins.dst as u8, ins.src[0]) {
                (EXEC, Opd::K(k)) => {
                    let m = (k as i32 as i64) as u64;
                    let v = if m == !0 {
                        None
                    } else {
                        Some(self.const_mask_bit(m))
                    };
                    self.set_exec(v);
                }
                (EXEC, src) => {
                    let m = self.mask_src(src)?;
                    self.set_exec(Some(m));
                }
                (d, Opd::K(k)) => {
                    // Scalar pair constant (sampler words and the like).
                    let hi = self.u(((k as i32) >> 31) as u32);
                    let lo = self.u(k);
                    self.sset(u16::from(d), lo);
                    self.sset(u16::from(d) + 1, hi);
                }
                (d, src) => {
                    let m = self.mask_src(src)?;
                    self.set_mask(d, m);
                }
            },
            Op::SNotB64 => {
                let m = self.mask_src(ins.src[0])?;
                let n = self.not(m);
                if ins.dst as u8 == EXEC {
                    self.set_exec(Some(n))
                } else {
                    self.set_mask(ins.dst as u8, n)
                }
            }
            Op::SBitReplicateB64B32 | Op::SBfmB64 => {
                let m: u64 = match (ins.op, ins.src[0], ins.src[1]) {
                    (Op::SBitReplicateB64B32, Opd::K(v), _) => (0..32)
                        .filter(|i| (v >> i) & 1 == 1)
                        .fold(0u64, |a, i| a | (3 << (2 * i))),
                    (Op::SBfmB64, Opd::K(a), Opd::K(b)) => {
                        ((1u128 << (a & 63)) as u64).wrapping_sub(1) << (b & 63)
                    }
                    _ => bail!("non-constant lane mask at {:#x}", ins.pc),
                };
                let bit = if m == !0 {
                    None
                } else {
                    Some(self.const_mask_bit(m))
                };
                if ins.dst as u8 == EXEC {
                    self.set_exec(bit);
                } else {
                    let v = match bit {
                        Some(v) => v,
                        None => self.bool_c(true),
                    };
                    self.set_mask(ins.dst as u8, v);
                }
            }
            Op::SCbranchExecz | Op::SCbranchVccnz => {
                let bit = if ins.op == Op::SCbranchExecz {
                    self.exec_or_true()
                } else {
                    self.mask_get(VCC)?
                };
                let (any, _) = self.wave_gather(bit, None);
                let taken = if ins.op == Op::SCbranchExecz {
                    self.not(any)
                } else {
                    any
                };
                ensure!(ins.target > ins.pc, "backward branch at {:#x}", ins.pc);
                let eff = match self.active() {
                    Some(a) => self.bop(s::LOGICAL_AND, a, taken),
                    None => taken,
                };
                self.flags.push((ins.target, eff));
            }
            Op::SLoad(n) => {
                if let Site::Words { region, byte } = plan.sites[idx] {
                    for i in 0..u32::from(n) {
                        let v = self.region_word(region, byte / 4 + i);
                        self.sset(ins.dst + i as u16, v);
                    }
                } else {
                    for i in 0..u16::from(n) {
                        self.sg[(ins.dst + i) as usize] = None;
                    }
                }
            }
            Op::SBufferLoad => {
                let Site::Words { region, byte } = plan.sites[idx] else {
                    bail!("s_buffer_load site")
                };
                let v = self.region_word(region, byte / 4);
                self.sset(ins.dst, v);
            }
            Op::VReadFirstLane => {
                let Opd::V(r) = ins.src[0] else {
                    bail!("v_readfirstlane source")
                };
                let val = self.vget(r);
                let e = self.exec_or_true();
                let (_, first) = self.wave_gather(e, Some(val));
                self.sset(ins.dst, first);
            }
            Op::VCmp(cmp, x) => {
                let res = match cmp {
                    Cmp::GtF32 => {
                        let (a, bb) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?);
                        self.bop(s::F_ORD_GREATER_THAN, a, bb)
                    }
                    other => {
                        let (a, bb) = (self.opd(ins, 0)?, self.opd(ins, 1)?);
                        let op = match other {
                            Cmp::LeU32 => s::U_LESS_THAN_EQUAL,
                            Cmp::GtU32 => s::U_GREATER_THAN,
                            _ => s::I_NOT_EQUAL,
                        };
                        self.bop(op, a, bb)
                    }
                };
                let e = self.exec_or_true();
                let masked = self.bop(s::LOGICAL_AND, res, e);
                if x {
                    self.set_exec(Some(masked))
                } else {
                    self.set_mask(ins.dst as u8, masked)
                }
            }
            Op::BufferLoadFormatX => {
                let (var, elem) = self.list;
                let base = self.vget(ins.mem.vaddr[0]);
                let off = self.u(ins.mem.off / 4);
                let i = self.uop(s::I_ADD, base, off);
                let len = self.b.val(s::ARRAY_LENGTH, t_u32, &[var, 0]);
                let one = self.u(1);
                let in_range = self.bop(s::U_LESS_THAN, i, len);
                let last = self.uop(s::I_SUB, len, one);
                let ic = self.sel(in_range, i, last, t_u32);
                let zero = self.u(0);
                let p = self.b.val(s::ACCESS_CHAIN, elem, &[var, zero, ic]);
                let v = self.b.val(s::LOAD, t_u32, &[p]);
                let v = self.sel(in_range, v, zero, t_u32);
                self.vset(ins.dst, v);
            }
            Op::ImageSampleLz => {
                let (s0, s1) = (self.vget(ins.mem.vaddr[0]), self.vget(ins.mem.vaddr[1]));
                let (fs, ft) = (self.to_f(s0), self.to_f(s1));
                let v2 = self.lay.t_v2f;
                let coord = self.b.val(s::COMPOSITE_CONSTRUCT, v2, &[fs, ft]);
                let (tex, tty) = (self.tex, self.tex_ty);
                let si = self.b.val(s::LOAD, tty, &[tex]);
                let zero = self.f(0.0);
                let v4 = self.lay.t_v4f;
                let px = self
                    .b
                    .val(s::IMAGE_SAMPLE_EXPLICIT_LOD, v4, &[si, coord, 2, zero]);
                let mut o = 0u16;
                for ch in 0..4u32 {
                    if (ins.mem.dmask >> ch) & 1 == 1 {
                        let c = self.b.val(s::COMPOSITE_EXTRACT, t_f32, &[px, ch]);
                        let bits = self.to_u(c);
                        self.vset(ins.dst + o, bits);
                        o += 1;
                    }
                }
            }
            Op::ImageStore => self.image_store(ins)?,
            Op::Ds(kind) => self.ds(ins, kind)?,
            _ => self.valu(ins)?,
        }
        Ok(())
    }

    fn int2(&mut self, op: Op, a: u32, bb: u32) -> u32 {
        let t = self.lay.t_u32;
        match op {
            Op::SAddI32 | Op::VAddU32 => self.uop(s::I_ADD, a, bb),
            Op::SSubI32 | Op::VSubU32 => self.uop(s::I_SUB, a, bb),
            Op::VSubrevU32 => self.uop(s::I_SUB, bb, a),
            Op::SMulI32 | Op::VMulLoU32 => self.uop(s::I_MUL, a, bb),
            Op::SMulHiU32 | Op::VMulHiU32 => {
                let ty = self.lay.t_umul;
                let r = self.b.val(s::U_MUL_EXTENDED, ty, &[a, bb]);
                self.b.val(s::COMPOSITE_EXTRACT, t, &[r, 1])
            }
            Op::SAndB32 | Op::VAnd => self.uop(s::BITWISE_AND, a, bb),
            Op::SLshrB32 => {
                let c = self.u(31);
                let sh = self.uop(s::BITWISE_AND, bb, c);
                self.uop(s::SHIFT_RIGHT_LOGICAL, a, sh)
            }
            Op::VLshrrev => {
                let c = self.u(31);
                let sh = self.uop(s::BITWISE_AND, a, c);
                self.uop(s::SHIFT_RIGHT_LOGICAL, bb, sh)
            }
            Op::SBfmB32 => {
                let (c31, one) = (self.u(31), self.u(1));
                let la = self.uop(s::BITWISE_AND, a, c31);
                let lb = self.uop(s::BITWISE_AND, bb, c31);
                let sh = self.uop(s::SHIFT_LEFT_LOGICAL, one, la);
                let m = self.uop(s::I_SUB, sh, one);
                self.uop(s::SHIFT_LEFT_LOGICAL, m, lb)
            }
            Op::SPackLlB32B16 => {
                let (m, c16) = (self.u(0xffff), self.u(16));
                let lo = self.uop(s::BITWISE_AND, a, m);
                let hi = self.uop(s::SHIFT_LEFT_LOGICAL, bb, c16);
                self.uop(s::BITWISE_OR, lo, hi)
            }
            Op::VMulU32U24 => {
                let m = self.u(0xff_ffff);
                let (x, y) = (
                    self.uop(s::BITWISE_AND, a, m),
                    self.uop(s::BITWISE_AND, bb, m),
                );
                self.uop(s::I_MUL, x, y)
            }
            _ => unreachable!("int2 {op:?}"),
        }
    }

    fn region_word(&mut self, region: usize, dword: u32) -> u32 {
        let (var, elem) = self.words[&region];
        let (zero, idx) = (self.u(0), self.u(dword));
        let t = self.lay.t_u32;
        let p = self.b.val(s::ACCESS_CHAIN, elem, &[var, zero, idx]);
        self.b.val(s::LOAD, t, &[p])
    }

    fn unpack_half(&mut self, bits: u32, comp: u32) -> u32 {
        let (v2, tf) = (self.lay.t_v2f, self.lay.t_f32);
        let v = self.ext(v2, s::G_UNPACK_HALF, &[bits]);
        self.b.val(s::COMPOSITE_EXTRACT, tf, &[v, comp])
    }
    fn pack_half_lo(&mut self, x: u32) -> u32 {
        let (v2, tu) = (self.lay.t_v2f, self.lay.t_u32);
        let z = self.f(0.0);
        let vec = self.b.val(s::COMPOSITE_CONSTRUCT, v2, &[x, z]);
        let p = self.ext(tu, s::G_PACK_HALF, &[vec]);
        let m = self.u(0xffff);
        self.uop(s::BITWISE_AND, p, m)
    }

    fn valu(&mut self, ins: &Ins) -> Result<()> {
        let (t_u32, t_f32, t_bool) = (self.lay.t_u32, self.lay.t_f32, self.lay.t_bool);
        let r: u32 = match ins.op {
            Op::VMov => self.opd(ins, 0)?,
            Op::VAnd
            | Op::VLshrrev
            | Op::VAddU32
            | Op::VSubU32
            | Op::VSubrevU32
            | Op::VMulU32U24
            | Op::VMulLoU32
            | Op::VMulHiU32 => {
                let (a, bb) = (self.opd(ins, 0)?, self.opd(ins, 1)?);
                self.int2(ins.op, a, bb)
            }
            Op::VLshlAdd => {
                let (a, bb, c) = (self.opd(ins, 0)?, self.opd(ins, 1)?, self.opd(ins, 2)?);
                let c31 = self.u(31);
                let sh = self.uop(s::BITWISE_AND, bb, c31);
                let l = self.uop(s::SHIFT_LEFT_LOGICAL, a, sh);
                self.uop(s::I_ADD, l, c)
            }
            Op::VBfrev => {
                let a = self.opd(ins, 0)?;
                self.b.val(s::BIT_REVERSE, t_u32, &[a])
            }
            Op::VCndmask => {
                let (a, bb) = (self.opd(ins, 0)?, self.opd(ins, 1)?);
                let Opd::S(mr) = ins.src[2] else {
                    bail!("v_cndmask mask")
                };
                let m = self.mask_get(mr)?;
                self.sel(m, bb, a, t_u32)
            }
            Op::VCvtF32U32 => {
                let a = self.opd(ins, 0)?;
                let f = self.b.val(s::CONVERT_U_TO_F, t_f32, &[a]);
                self.to_u(f)
            }
            Op::VCvtF32I32 => {
                let a = self.opd(ins, 0)?;
                let ti = self.lay.t_i32;
                let i = self.b.val(s::BITCAST, ti, &[a]);
                let f = self.b.val(s::CONVERT_S_TO_F, t_f32, &[i]);
                self.to_u(f)
            }
            Op::VCvtU32F32 => {
                let x = self.fopd(ins, 0)?;
                let (lo, hi) = (self.f(0.0), self.f(4_294_967_040.0));
                let y = self.ext(t_f32, s::G_FCLAMP, &[x, lo, hi]);
                let u = self.b.val(s::CONVERT_F_TO_U, t_u32, &[y]);
                let big = self.f(4_294_967_296.0);
                let ge = self.bop(s::F_ORD_GREATER_THAN_EQUAL, x, big);
                let max = self.u(u32::MAX);
                let u = self.sel(ge, max, u, t_u32);
                let nan = self.b.val(s::IS_NAN, t_bool, &[x]);
                let zero = self.u(0);
                self.sel(nan, zero, u, t_u32)
            }
            Op::VCvtI32F32 => {
                let x = self.fopd(ins, 0)?;
                let (lo, hi) = (self.f(-2_147_483_648.0), self.f(2_147_483_520.0));
                let y = self.ext(t_f32, s::G_FCLAMP, &[x, lo, hi]);
                let ti = self.lay.t_i32;
                let i = self.b.val(s::CONVERT_F_TO_S, ti, &[y]);
                let u = self.to_u(i);
                let big = self.f(2_147_483_648.0);
                let ge = self.bop(s::F_ORD_GREATER_THAN_EQUAL, x, big);
                let max = self.u(0x7fff_ffff);
                let u = self.sel(ge, max, u, t_u32);
                let nan = self.b.val(s::IS_NAN, t_bool, &[x]);
                let zero = self.u(0);
                self.sel(nan, zero, u, t_u32)
            }
            Op::VCvtF16F32 => {
                let x = self.fopd(ins, 0)?;
                self.pack_half_lo(x)
            }
            Op::VMed3F32 => {
                let (a, bb, c) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?, self.fopd(ins, 2)?);
                let m = self.med3(a, bb, c);
                self.fres(ins, m)
            }
            Op::VMed3F16 => {
                let mut v = [0u32; 3];
                for i in 0..3 {
                    let bits = self.opd(ins, i)?;
                    let half = if (ins.m.op_sel >> i) & 1 == 1 {
                        let c = self.u(16);
                        self.uop(s::SHIFT_RIGHT_LOGICAL, bits, c)
                    } else {
                        let m = self.u(0xffff);
                        self.uop(s::BITWISE_AND, bits, m)
                    };
                    let half = if (ins.m.neg >> i) & 1 == 1 {
                        let c = self.u(0x8000);
                        self.uop(s::BITWISE_XOR, half, c)
                    } else {
                        half
                    };
                    v[i] = self.unpack_half(half, 0);
                }
                let m = self.med3(v[0], v[1], v[2]);
                self.pack_half_lo(m)
            }
            Op::VFmaMixF32 => {
                let mut v = [0u32; 3];
                for i in 0..3 {
                    let bits = self.opd(ins, i)?;
                    let mut x = if (ins.m.op_sel_hi >> i) & 1 == 1 {
                        self.unpack_half(bits, u32::from((ins.m.op_sel >> i) & 1))
                    } else {
                        self.to_f(bits)
                    };
                    if (ins.m.neg >> i) & 1 == 1 {
                        x = self.b.val(s::F_NEGATE, t_f32, &[x]);
                    }
                    v[i] = x;
                }
                let f = self.ext(t_f32, s::G_FMA, &v);
                self.to_u(f)
            }
            Op::VMulF32 | Op::VAddF32 | Op::VSubF32 | Op::VSubrevF32 => {
                let (a, bb) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?);
                let f = match ins.op {
                    Op::VMulF32 => self.fop2(s::F_MUL, a, bb),
                    Op::VAddF32 => self.fop2(s::F_ADD, a, bb),
                    Op::VSubF32 => self.fop2(s::F_SUB, a, bb),
                    _ => self.fop2(s::F_SUB, bb, a),
                };
                self.fres(ins, f)
            }
            Op::VMadF32 => {
                let (a, bb, c) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?, self.fopd(ins, 2)?);
                let m = self.fop2(s::F_MUL, a, bb);
                let f = self.fop2(s::F_ADD, m, c);
                self.fres(ins, f)
            }
            Op::VMacF32 => {
                let (a, bb) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?);
                let old = self.vget((ins.dst - 256) as u8);
                let acc = self.to_f(old);
                let m = self.fop2(s::F_MUL, a, bb);
                let f = self.fop2(s::F_ADD, m, acc);
                self.fres(ins, f)
            }
            Op::VMadakF32 | Op::VFmaakF32 => {
                let (a, bb) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?);
                let k = self.fopd(ins, 2)?;
                let m = self.fop2(s::F_MUL, a, bb);
                let f = self.fop2(s::F_ADD, m, k);
                self.to_u(f)
            }
            Op::VMinF32 | Op::VMaxF32 => {
                let (a, bb) = (self.fopd(ins, 0)?, self.fopd(ins, 1)?);
                let f = self.ext(
                    t_f32,
                    if ins.op == Op::VMinF32 {
                        s::G_NMIN
                    } else {
                        s::G_NMAX
                    },
                    &[a, bb],
                );
                self.fres(ins, f)
            }
            Op::VFractF32 => {
                let a = self.fopd(ins, 0)?;
                let f = self.ext(t_f32, s::G_FRACT, &[a]);
                self.to_u(f)
            }
            Op::VRcpF32 | Op::VRcpIflagF32 => {
                let a = self.fopd(ins, 0)?;
                let one = self.f(1.0);
                let f = self.fop2(s::F_DIV, one, a);
                self.to_u(f)
            }
            Op::VSqrtF32 => {
                let a = self.fopd(ins, 0)?;
                let f = self.ext(t_f32, s::G_SQRT, &[a]);
                self.to_u(f)
            }
            Op::VSinF32 | Op::VCosF32 => {
                let a = self.fopd(ins, 0)?;
                let tau = self.f(std::f32::consts::TAU);
                let x = self.fop2(s::F_MUL, a, tau);
                let f = self.ext(
                    t_f32,
                    if ins.op == Op::VSinF32 {
                        s::G_SIN
                    } else {
                        s::G_COS
                    },
                    &[x],
                );
                self.to_u(f)
            }
            other => bail!("lowering: unhandled {other:?} at {:#x}", ins.pc),
        };
        self.vset(ins.dst, r);
        Ok(())
    }

    fn med3(&mut self, a: u32, bb: u32, c: u32) -> u32 {
        let t = self.lay.t_f32;
        let lo = self.ext(t, s::G_FMIN, &[a, bb]);
        let hi = self.ext(t, s::G_FMAX, &[a, bb]);
        let mid = self.ext(t, s::G_FMIN, &[hi, c]);
        self.ext(t, s::G_FMAX, &[lo, mid])
    }

    fn image_store(&mut self, ins: &Ins) -> Result<()> {
        ensure!(ins.mem.d16 && ins.mem.dmask == 0xf, "image_store form");
        let t_f32 = self.lay.t_f32;
        let (x, y, z) = (
            self.vget(ins.mem.vaddr[0]),
            self.vget(ins.mem.vaddr[1]),
            self.vget(ins.mem.vaddr[2]),
        );
        let (d0, d1) = (self.vget(ins.mem.vdata), self.vget(ins.mem.vdata + 1));
        let (uav, uty) = (self.uav, self.uav_ty);
        let img = self.b.val(s::LOAD, uty, &[uav]);
        let v3i = self.lay.t_v3i;
        let size = self.b.val(s::IMAGE_QUERY_SIZE, v3i, &[img]);
        let ti = self.lay.t_i32;
        let mut ok = match self.lane_pred() {
            Some(p) => p,
            None => self.bool_c(true),
        };
        for (k, c) in [x, y, z].into_iter().enumerate() {
            let lim = self.b.val(s::COMPOSITE_EXTRACT, ti, &[size, k as u32]);
            let limu = self.to_u(lim);
            let lt = self.bop(s::U_LESS_THAN, c, limu);
            ok = self.bop(s::LOGICAL_AND, ok, lt);
        }
        let mut comps = [0u32; 4];
        for (k, d) in [d0, d1].into_iter().enumerate() {
            comps[2 * k] = self.unpack_half(d, 0);
            comps[2 * k + 1] = self.unpack_half(d, 1);
        }
        let _ = t_f32;
        let v4 = self.lay.t_v4f;
        let texel = self.b.val(s::COMPOSITE_CONSTRUCT, v4, &comps);
        let ci: Vec<u32> = [x, y, z]
            .into_iter()
            .map(|c| self.b.val(s::BITCAST, ti, &[c]))
            .collect();
        let coord = self.b.val(s::COMPOSITE_CONSTRUCT, v3i, &ci);
        let merge = self.if_begin(ok);
        self.b.emit(s::IMAGE_WRITE, &[img, coord, texel]);
        self.if_end(merge);
        Ok(())
    }

    fn ds(&mut self, ins: &Ins, kind: DsKind) -> Result<()> {
        let t_u32 = self.lay.t_u32;
        let base = self.vget(ins.mem.vaddr[0]);
        let (o0, o1) = (ins.mem.off, ins.mem.off1);
        let off16 = o0 | (o1 << 8);
        let write = matches!(
            kind,
            DsKind::Write2B32 | DsKind::Write2B64 | DsKind::WriteB64 | DsKind::WriteB128
        );
        // (byte offset, first data register, dword count) per access chunk.
        let chunks: Vec<(u32, u8, u32)> = match kind {
            DsKind::Write2B32 => vec![(o0 * 4, ins.mem.vdata, 1), (o1 * 4, ins.mem.samp, 1)],
            DsKind::Write2B64 => vec![(o0 * 8, ins.mem.vdata, 2), (o1 * 8, ins.mem.samp, 2)],
            DsKind::WriteB64 => vec![(off16, ins.mem.vdata, 2)],
            DsKind::WriteB128 => vec![(off16, ins.mem.vdata, 4)],
            DsKind::Read2B64 => vec![(o0 * 8, 0, 2), (o1 * 8, 0, 2)],
            DsKind::ReadB64 => vec![(off16, 0, 2)],
            DsKind::ReadB128 => vec![(off16, 0, 4)],
        };
        let lds_len = self.u(self.lds_dwords);
        let two = self.u(2);
        let mut out_k = 0u16;
        for (off, reg, count) in chunks {
            let byte = {
                let c = self.u(off);
                self.uop(s::I_ADD, base, c)
            };
            let dword = self.uop(s::SHIFT_RIGHT_LOGICAL, byte, two);
            for k in 0..count {
                let kc = self.u(k);
                let d = self.uop(s::I_ADD, dword, kc);
                let in_range = self.bop(s::U_LESS_THAN, d, lds_len);
                if write {
                    let data = self.vget(reg + k as u8);
                    let pred = match self.lane_pred() {
                        Some(p) => self.bop(s::LOGICAL_AND, p, in_range),
                        None => in_range,
                    };
                    let merge = self.if_begin(pred);
                    let p = self.shared_ptr(self.lds, d);
                    self.b.emit(s::STORE, &[p, data]);
                    self.if_end(merge);
                } else {
                    let one = self.u(1);
                    let last = self.uop(s::I_SUB, lds_len, one);
                    let dc = self.sel(in_range, d, last, t_u32);
                    let p = self.shared_ptr(self.lds, dc);
                    let v = self.b.val(s::LOAD, t_u32, &[p]);
                    let z = self.u(0);
                    let v = self.sel(in_range, v, z, t_u32);
                    self.vset(ins.dst + out_k, v);
                    out_k += 1;
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Vulkan pipeline builder and binding API (for `startup_ambient_compute::record_arm`).

use ash::{Device, vk};
use std::sync::Arc;

/// Resources the caller supplies for one SkyClassified dispatch. Every method corresponds to one
/// entry of `SkyPipe::bindings()`; the lowering never imports guest memory.
pub(crate) trait SkyResources {
    /// The R32_UINT list read by `buffer_load_format_x` (semantic `0x2759CE56`, root inline view
    /// of `[D0B5510]`): tile entries `x | y << 16`.
    fn list(&self) -> vk::DescriptorBufferInfo;
    /// Dwords of a console table region, laid out at the console byte offsets of
    /// `BindingDesc::words` (`range >= max(words) + 4`).
    fn words(&self, binding: &BindingDesc) -> Result<vk::DescriptorBufferInfo>;
    /// `image_sample_lz` source view (sampled, shader-read layout) and its layout.
    fn texture(&self) -> (vk::ImageView, vk::ImageLayout);
    /// `image_store` target view: `R16G16B16A16_SFLOAT` 2D array, `GENERAL` layout.
    fn uav(&self) -> (vk::ImageView, vk::ImageLayout);
}

pub(crate) struct SkyExecutable {
    device: Device,
    set_layout: vk::DescriptorSetLayout,
    pub layout: vk::PipelineLayout,
    pub pipeline: vk::Pipeline,
    sampler: vk::Sampler,
    pub pass: usize,
    pub workgroup: [u16; 3],
    pub bindings: Vec<BindingDesc>,
    pub inserted_barriers: usize,
    pub wave_gathers: usize,
}

pub(crate) struct SkyPipe {
    executable: Arc<SkyExecutable>,
    pool: vk::DescriptorPool,
    pub set: vk::DescriptorSet,
}

impl std::ops::Deref for SkyPipe {
    type Target = SkyExecutable;

    fn deref(&self) -> &Self::Target {
        &self.executable
    }
}

impl SkyPipe {
    /// Decode, plan and lower the mounted program `code` of `spec` and build the compute pipeline.
    /// `dispatch_base` allows `vkCmdDispatchBase` (used by tests to run one chosen group).
    ///
    /// # Safety
    /// `device` is live and outlives the pipe and every recording that uses it.
    pub(crate) unsafe fn new(
        device: &Device,
        spec: &SkySpec,
        code: &[u8],
        opt: LowerOptions,
        dispatch_base: bool,
    ) -> Result<Arc<Self>> {
        let executable = unsafe { SkyExecutable::new(device, spec, code, opt, dispatch_base)? };
        unsafe { Self::allocate(executable) }
    }

    /// Allocate a fresh writable set for a single recording on this device.
    pub(super) unsafe fn allocate(executable: Arc<SkyExecutable>) -> Result<Arc<Self>> {
        let mut pipe = Self { executable, pool: vk::DescriptorPool::null(), set: vk::DescriptorSet::null() };
        unsafe {
            let sizes = [
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(pipe.bindings.len() as u32),
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(1),
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::STORAGE_IMAGE)
                    .descriptor_count(1),
            ];
            pipe.pool = pipe.device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            let layouts = [pipe.set_layout];
            pipe.set = pipe.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pipe.pool)
                    .set_layouts(&layouts),
            )?[0];
        }
        Ok(Arc::new(pipe))
    }

    pub(crate) fn bindings(&self) -> &[BindingDesc] {
        &self.bindings
    }

    /// Point the descriptor set at the caller's resources.
    ///
    /// # Safety
    /// The resources outlive every command buffer that uses this pipe.
    pub(crate) unsafe fn write(&self, res: &dyn SkyResources) -> Result<()> {
        let mut buffers: Vec<(u32, vk::DescriptorBufferInfo)> = Vec::new();
        let mut tex = None;
        let mut uav = None;
        for d in &self.bindings {
            match d.kind {
                BindingKind::List => buffers.push((d.binding, res.list())),
                BindingKind::Words { .. } => {
                    let info = res.words(d)?;
                    let need = u64::from(d.words.iter().copied().max().unwrap_or(0)) + 4;
                    ensure!(
                        info.range >= need,
                        "{} needs {need} bytes, got {}",
                        d.path,
                        info.range
                    );
                    buffers.push((d.binding, info));
                }
                BindingKind::Texture => {
                    let (view, layout) = res.texture();
                    tex = Some((
                        d.binding,
                        vk::DescriptorImageInfo::default()
                            .image_view(view)
                            .image_layout(layout),
                    ));
                }
                BindingKind::Uav => {
                    let (view, layout) = res.uav();
                    ensure!(
                        layout == vk::ImageLayout::GENERAL,
                        "UAV must be in GENERAL layout"
                    );
                    uav = Some((
                        d.binding,
                        vk::DescriptorImageInfo::default()
                            .image_view(view)
                            .image_layout(layout),
                    ));
                }
            }
        }
        let infos: Vec<[vk::DescriptorBufferInfo; 1]> = buffers.iter().map(|(_, i)| [*i]).collect();
        let mut writes: Vec<vk::WriteDescriptorSet> = buffers
            .iter()
            .zip(&infos)
            .map(|((b, _), i)| {
                vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(*b)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(i)
            })
            .collect();
        let (tb, ti) = tex.context("texture binding")?;
        let (ub, ui) = uav.context("uav binding")?;
        let ti = [ti];
        let ui = [ui];
        writes.push(
            vk::WriteDescriptorSet::default()
                .dst_set(self.set)
                .dst_binding(tb)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&ti),
        );
        writes.push(
            vk::WriteDescriptorSet::default()
                .dst_set(self.set)
                .dst_binding(ub)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .image_info(&ui),
        );
        unsafe { self.device.update_descriptor_sets(&writes, &[]) };
        Ok(())
    }

    /// Record the program as one indirect dispatch whose `{x, y, z}` group counts are read from
    /// `args + offset` (the arm's `vkCmdDispatchIndirect(args + 0)` / `(args + 0x20)`).
    ///
    /// # Safety
    /// `cmd` is recording on this pipe's device; `args` has `DRAW_INDIRECT` usage and 12 readable bytes
    /// at `offset`, and the descriptor set was written with `write`.
    pub(crate) unsafe fn record_indirect(
        &self,
        cmd: vk::CommandBuffer,
        args: vk::Buffer,
        offset: u64,
    ) {
        unsafe {
            self.bind(cmd);
            self.device.cmd_dispatch_indirect(cmd, args, offset);
        }
    }

    /// Bind pipeline and descriptor set.
    ///
    /// # Safety
    /// `cmd` is recording on this pipe's device.
    pub(crate) unsafe fn bind(&self, cmd: vk::CommandBuffer) {
        unsafe {
            self.device
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            self.device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.layout,
                0,
                &[self.set],
                &[],
            );
        }
    }
}

impl Drop for SkyPipe {
    fn drop(&mut self) {
        unsafe {
            if self.pool != vk::DescriptorPool::null() {
                self.device.destroy_descriptor_pool(self.pool, None);
            }
        }
    }
}

impl SkyExecutable {
    /// Realize the verified mounted stage without allocating any writable descriptor set.
    pub(super) unsafe fn new(
        device: &Device,
        spec: &SkySpec,
        code: &[u8],
        opt: LowerOptions,
        dispatch_base: bool,
    ) -> Result<Arc<Self>> {
        ensure!(fnv(code) == spec.code_fnv, "{} code changed", spec.name);
        let prog = decode(code)?;
        let plan = plan(&prog)?;
        let lowered = lower(&prog, &plan, spec, opt)?;
        let mut pipe = Self {
            device: device.clone(),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            sampler: vk::Sampler::null(),
            pass: spec.pass,
            workgroup: spec.workgroup,
            bindings: lowered.bindings.clone(),
            inserted_barriers: lowered.inserted_barriers,
            wave_gathers: lowered.wave_gathers,
        };
        unsafe {
            // Plan-verified sampler: clamp-to-edge bilinear, level zero (`image_sample_lz`).
            pipe.sampler = device.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .min_lod(0.0)
                    .max_lod(0.0),
                None,
            )?;
            let samplers = [pipe.sampler];
            let slots: Vec<vk::DescriptorSetLayoutBinding> = pipe
                .bindings
                .iter()
                .map(|d| {
                    let b = vk::DescriptorSetLayoutBinding::default()
                        .binding(d.binding)
                        .descriptor_count(1)
                        .stage_flags(vk::ShaderStageFlags::COMPUTE);
                    match d.kind {
                        BindingKind::List | BindingKind::Words { .. } => {
                            b.descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                        }
                        BindingKind::Texture => b
                            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                            .immutable_samplers(&samplers),
                        BindingKind::Uav => b.descriptor_type(vk::DescriptorType::STORAGE_IMAGE),
                    }
                })
                .collect();
            pipe.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&slots),
                None,
            )?;
            let layouts = [pipe.set_layout];
            pipe.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts),
                None,
            )?;
            let module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&lowered.spirv), None,
            ).context("create SkyClassified module")?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main");
            let flags = if dispatch_base {
                vk::PipelineCreateFlags::DISPATCH_BASE
            } else {
                vk::PipelineCreateFlags::empty()
            };
            let info = vk::ComputePipelineCreateInfo::default()
                .flags(flags)
                .stage(stage)
                .layout(pipe.layout);
            let result = device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None);
            device.destroy_shader_module(module, None);
            pipe.pipeline = result.map_err(|(partial, error)| {
                for pipeline in partial {
                    device.destroy_pipeline(pipeline, None);
                }
                error
            }).context("create SkyClassified pipeline")?[0];
        }
        Ok(Arc::new(pipe))
    }
}

impl Drop for SkyExecutable {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device
                    .destroy_descriptor_set_layout(self.set_layout, None);
            }
            if self.sampler != vk::Sampler::null() {
                self.device.destroy_sampler(self.sampler, None);
            }
        }
    }
}

/// Barrier the arm records between the Classify/list producer and a SkyClassified dispatch.
pub(crate) fn sky_input_barriers() -> [vk::MemoryBarrier2<'static>; 1] {
    [vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .dst_access_mask(
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_SAMPLED_READ,
        )]
}

// ---------------------------------------------------------------------------
// Resolving the mounted programs from the retained effect database.

/// Binding record and header identities of the four mounted programs (FNV-1a 64).
const SKY_HEADER_FNV: [u64; 4] = [
    0x178a_3a3e_bb05_c1c3,
    0xffbb_fdd8_b7c5_f2a7,
    0xc6d2_6992_f566_ebce,
    0x47d4_3558_014a_3adc,
];
const SKY_SIDE_FNV: u64 = 0x018e_02bb_a7e5_360b;
const SKY_SIDE_INDEX: usize = 7;

/// Verified mounted code of passes 10..=13, in `SKY_SPECS` order.
pub(crate) struct SkyPrograms<'a> {
    pub code: [&'a [u8]; 4],
}

/// Resolve the four programs from the retained `ambient_map` effect and verify layout, workgroup,
/// LDS, binding records, header and code. Any other mount is refused.
pub(crate) fn resolve_sky(
    readiness: &sv_effects::startup_effect_readiness::EffectReadiness,
) -> Result<SkyPrograms<'_>> {
    use sv_effects::startup_effect_readiness::{PassStages, SideSource};
    let bytes = readiness.catalog().bytes();
    let effect = readiness
        .effect("ambient_map")
        .context("missing mounted ambient_map")?;
    ensure!(
        effect.techniques.len() == 1 && effect.passes.len() == 20,
        "ambient_map technique/pass layout changed"
    );
    ensure!(
        effect.techniques[0].word == 0x1400_0001
            && &bytes[effect.techniques[0].name.clone()] == b"AmbientMapTechnique"
            && effect.techniques[0].passes == (0..20),
        "AmbientMapTechnique changed"
    );
    let mut code = [&bytes[..0]; 4];
    for (n, spec) in SKY_SPECS.iter().enumerate() {
        let pass = effect
            .pass(0, spec.pass)
            .with_context(|| format!("missing ambient_map pass {}", spec.pass))?;
        let PassStages::Compute(id) = pass.stages else {
            bail!("ambient_map pass {} is not compute", spec.pass)
        };
        ensure!(
            pass.side_indices == [Some(1), Some(SKY_SIDE_INDEX as u8), None, None],
            "ambient_map pass {} binding records changed",
            spec.pass
        );
        let Some(SideSource::Inline(side)) = effect.side_records.get(SKY_SIDE_INDEX) else {
            bail!("ambient_map pass {} has no inline bindings", spec.pass)
        };
        ensure!(
            fnv(&bytes[side.clone()]) == SKY_SIDE_FNV,
            "ambient_map pass {} binding layout changed",
            spec.pass
        );
        let stage = readiness.stage(id).context("missing ambient_map stage")?;
        ensure!(
            &bytes[stage.name.clone()] == spec.name.as_bytes(),
            "ambient_map pass {} is not {}",
            spec.pass,
            spec.name
        );
        let program = stage
            .program
            .as_ref()
            .with_context(|| format!("{} is an intentional skip", spec.name))?;
        let compute = program
            .reflection
            .compute
            .as_ref()
            .context("compute stage without dispatch metadata")?;
        ensure!(
            program.binary_type == 0
                && compute.workgroup == spec.workgroup
                && compute.lds_dwords == spec.lds_dwords
                && compute.scratch_dwords_per_thread == 0
                && compute.workitem_id_components == spec.id_components
                && compute.workgroup_id == [true, false, false]
                && program.reflection.user_data_dwords == (0..4)
                && program.reflection.srt_dwords == 4,
            "{} dispatch metadata changed",
            spec.name
        );
        ensure!(
            fnv(&bytes[program.header.clone()]) == SKY_HEADER_FNV[n],
            "{} header changed",
            spec.name
        );
        code[n] = &bytes[program.code.clone()];
        ensure!(fnv(code[n]) == spec.code_fnv, "{} code changed", spec.name);
    }
    Ok(SkyPrograms { code })
}

/// Decode + plan + lower one mounted program (no device needed): the SPIR-V and its binding table.
pub(crate) fn lower_program(
    spec: &SkySpec,
    code: &[u8],
    opt: LowerOptions,
) -> Result<(Program, Plan, Lowered)> {
    ensure!(fnv(code) == spec.code_fnv, "{} code changed", spec.name);
    let prog = decode(code)?;
    let plan = plan(&prog)?;
    let lowered = lower(&prog, &plan, spec, opt)?;
    Ok((prog, plan, lowered))
}

// ---------------------------------------------------------------------------
// Tests. The CPU tests and the RTX 5080 dispatch tests read the local dump
// (`$SKYLINEVICE_DUMP/shaders.rpf`, or `SKYLINEVICE_SHADERS_RPF`); no title bytes are stored.

#[cfg(test)]
mod tests {
    use super::*;
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
    use sv_effects::startup_effect_readiness::EffectReadiness;
    use std::io::{Read, Seek, SeekFrom};

    fn mounted() -> Option<Arc<EffectReadiness>> {
        let path = sv_core::dump::shaders_rpf_for_test()?;
        let mut file = std::fs::File::open(path).ok()?;
        file.seek(SeekFrom::Start(0x40000)).ok()?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes).ok()?;
        let p = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember {
                expected_path: p,
                opened_path: p,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .ok()?;
        EffectReadiness::build_for_effect(Arc::new(catalog), false, "ambient_map")
            .ok()
            .map(Arc::new)
    }

    fn lcg(state: &mut u32) -> u32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *state >> 8
    }
    fn unit(state: &mut u32) -> f32 {
        lcg(state) as f32 / 16_777_216.0
    }

    /// Synthetic inputs: three integer words get small positive values, one float margin is large so
    /// the sampling arm runs, the rest are floats in [0.1, 0.9]; the list holds small `x | y << 16` tiles; the texture is a smooth gradient.
    fn synth_env(
        plan: &Plan,
        seed: u32,
        uav: (usize, usize, usize),
        tex: (usize, usize),
        margin: f32,
    ) -> Env {
        let mut st = seed.wrapping_mul(2_654_435_761).wrapping_add(7);
        let mut env = Env::default();
        for (i, r) in plan.regions.iter().enumerate() {
            let path = plan.path(i);
            let top = r.words.iter().next_back().copied().unwrap_or(0) as usize / 4 + 1;
            let mut v = vec![0u32; top];
            for &w in &r.words {
                let int = match (path.as_str(), w) {
                    ("srt(s2:3)[+0x38]", 0xc) => Some(8),
                    ("table(s0:1)[+0xb60]", 0xadc) => Some(16),
                    ("table(s0:1)[+0xb60]", 0xb10) => Some(4),
                    // Large float margin so the in-range (sampling) arm runs for most lanes.
                    ("table(s0:1)[+0xb60]", 0xae0) => Some(margin.to_bits()),
                    _ => None,
                };
                v[w as usize / 4] = int.unwrap_or_else(|| (0.1 + 0.8 * unit(&mut st)).to_bits());
            }
            env.regions.push(v);
        }
        env.list = (0..4096)
            .map(|_| (lcg(&mut st) % 6) | ((lcg(&mut st) % 6) << 16))
            .collect();
        let (tw, th) = tex;
        env.tex = Tex {
            w: tw,
            h: th,
            texels: (0..tw * th)
                .map(|i| {
                    let (x, y) = ((i % tw) as f32 / tw as f32, (i / tw) as f32 / th as f32);
                    [
                        0.2 + 0.5 * x + 0.1 * y,
                        0.3 + 0.2 * x + 0.4 * y,
                        0.6 - 0.3 * x + 0.2 * y,
                        1.0,
                    ]
                })
                .collect(),
        };
        env.uav = Uav {
            w: uav.0,
            h: uav.1,
            layers: uav.2,
            texels: vec![SENTINEL; uav.0 * uav.1 * uav.2],
        };
        env
    }
    const SENTINEL: [u16; 4] = [0xdead; 4];

    fn programs() -> Option<(Arc<EffectReadiness>, [Vec<u8>; 4])> {
        let r = mounted()?;
        let code = resolve_sky(&r)
            .expect("mounted SkyClassified programs")
            .code
            .map(|c| c.to_vec());
        Some((r, code))
    }

    #[test]
    fn f16_helpers() {
        for (x, h) in [
            (1.0f32, 0x3c00u16),
            (65504.0, 0x7bff),
            (-2.0, 0xc000),
            (0.0, 0),
            (1e-8, 0),
            (6.0e-8, 1),
            (1e9, 0x7c00),
        ] {
            assert_eq!(f32_to_f16(x), h, "{x}");
        }
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0x7bff), 65504.0);
        assert_eq!(f16_to_f32(f32_to_f16(0.333_333)), 0.333_251_95);
        // Round to nearest even at the midpoint 1 + 2^-11.
        assert_eq!(f32_to_f16(1.0 + 2f32.powi(-11)), 0x3c00);
        assert_eq!(f32_to_f16(1.0 + 3.0 * 2f32.powi(-11)), 0x3c02);
    }

    #[test]
    fn decoder_refuses_unknown_forms() {
        // s_endpgm alone decodes; an unmapped SOP2 opcode, truncated literal and DPP are refused.
        assert_eq!(decode(&0xbf81_0000u32.to_le_bytes()).unwrap().ins.len(), 1);
        assert!(decode(&0x9f00_0000u32.to_le_bytes()).is_err());
        assert!(
            decode(&[0x00, 0x00, 0x80, 0xbe, 0xff, 0x00, 0x00, 0x00]).is_err(),
            "s_mov_b32 with a missing literal"
        );
        let mut dpp = Vec::new();
        dpp.extend_from_slice(&(0x7e00_0200u32 | 0xfa).to_le_bytes());
        dpp.extend_from_slice(&0u32.to_le_bytes());
        assert!(decode(&dpp).is_err(), "DPP is refused");
    }

    #[test]
    fn mounted_programs_decode_plan_and_share_one_binding_table() {
        let Some((_, code)) = programs() else {
            eprintln!("local shaders.rpf not present; skipped");
            return;
        };
        let mut table = None;
        let mut counts = Vec::new();
        for (spec, code) in SKY_SPECS.iter().zip(&code) {
            let (prog, plan, lowered) = lower_program(spec, code, LowerOptions::default()).unwrap();
            counts.push(prog.ins.len());
            let sig: Vec<(u32, String, Vec<u32>)> = lowered
                .bindings
                .iter()
                .map(|d| (d.binding, d.path.clone(), d.words.clone()))
                .collect();
            match &table {
                None => table = Some(sig),
                Some(t) => assert_eq!(*t, sig, "pass {} binding table differs", spec.pass),
            }
            assert_eq!(plan.sampler.clamp, [2, 2, 2]);
            assert_eq!(lowered.spirv[0], 0x0723_0203);
            // Every program: 7 image_stores, 4 samples, 1 list load.
            assert_eq!(
                prog.ins.iter().filter(|i| i.op == Op::ImageStore).count(),
                7
            );
            assert_eq!(
                prog.ins
                    .iter()
                    .filter(|i| i.op == Op::ImageSampleLz)
                    .count(),
                4
            );
            assert_eq!(
                prog.ins
                    .iter()
                    .filter(|i| i.op == Op::BufferLoadFormatX)
                    .count(),
                1
            );
        }
        assert_eq!(counts, [804, 923, 1040, 1187]);
        let t = table.unwrap();
        let paths: Vec<&str> = t.iter().map(|d| d.1.as_str()).collect();
        assert_eq!(
            paths,
            [
                "srt(s2:3)[+0x0]",
                "srt(s2:3)[+0x30]",
                "srt(s2:3)[+0x38]",
                "table(s0:1)[+0x60]",
                "table(s0:1)[+0x80]",
                "table(s0:1)[+0xb60]",
                "table(s0:1)[+0x710]",
                "srt(s2:3)[+0x10]"
            ]
        );
    }

    /// The reference interpreter runs every program on synthetic inputs and (a) every UAV store is
    /// in range, (b) no uninitialised register is read, (c) with the inserted publication barriers
    /// no cross-subgroup LDS dependence is unordered, and (d) for SkyClassified64 (one wave shared
    /// by two 32-lane subgroups) removing them leaves cross-subgroup dependences unordered, so the
    /// port without the barriers would race.
    #[test]
    fn wave64_reference_barrier_requirement() {
        let Some((_, code)) = programs() else { return };
        let mut unordered_without = Vec::new();
        for (spec, code) in SKY_SPECS.iter().zip(&code) {
            let prog = decode(code).unwrap();
            let plan = plan(&prog).unwrap();
            let bp = barrier_points(&prog);
            let mut without = 0;
            for tgid in 0..3u32 {
                let mut env = synth_env(&plan, 5 + tgid, (64, 64, 8), (16, 16), 100.0);
                let cfg = GroupCfg {
                    workgroup: spec.workgroup,
                    id_components: spec.id_components,
                    tgid_x: tgid,
                    port_barriers: None,
                };
                let trace =
                    interpret(&prog, &plan, &mut env, &cfg, spec.lds_dwords as usize).unwrap();
                assert_eq!(trace.undefined_sgpr_reads, 0, "pass {}", spec.pass);
                assert_eq!(trace.undefined_vgpr_reads, 0, "pass {}", spec.pass);
                let stores = env.uav.texels.iter().filter(|t| **t != SENTINEL).count();
                assert!(stores > 0, "pass {} stored nothing", spec.pass);
                // The 7 image_stores of every program address array layers 0..=6 of the UAV.
                let layers: std::collections::BTreeSet<usize> = env
                    .uav
                    .texels
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| **t != SENTINEL)
                    .map(|(i, _)| i / (env.uav.w * env.uav.h))
                    .collect();
                assert_eq!(layers, (0..7).collect(), "pass {} UAV layers", spec.pass);
                if tgid == 0 {
                    let non_uniform = trace.readfirstlane.iter().filter(|r| !r.2).count();
                    let upper = trace.readfirstlane.iter().filter(|r| r.1 >= 32).count();
                    eprintln!(
                        "pass {}: {} v_readfirstlane executions, {} with lane-varying sources, {} read from the upper 32 lanes",
                        spec.pass,
                        trace.readfirstlane.len(),
                        non_uniform,
                        upper
                    );
                }
                assert!(
                    unordered_hazards(&prog, &trace, &bp).is_empty(),
                    "pass {} has an unordered cross-subgroup LDS dependence",
                    spec.pass
                );
                without += unordered_hazards(&prog, &trace, &[]).len();
            }
            unordered_without.push((spec.pass, without));
        }
        eprintln!(
            "unordered cross-subgroup LDS dependences without inserted barriers: {unordered_without:?}"
        );
        assert!(
            unordered_without.iter().any(|&(p, n)| p == 12 && n > 0),
            "SkyClassified64 must need the barriers"
        );
    }

    /// Functional proof of the barrier requirement, independent of GPU warp timing: the 32-lane port
    /// model (each half sees other halves' LDS writes only after a publication point) reproduces the
    /// Wave64 reference exactly with the inserted barriers, and for SkyClassified64 (a 64-lane
    /// reduction across two halves) it diverges without them.
    #[test]
    fn port_model_needs_the_publication_barriers() {
        let Some((_, code)) = programs() else { return };
        for (spec, code) in SKY_SPECS.iter().zip(&code) {
            let prog = decode(code).unwrap();
            let plan = plan(&prog).unwrap();
            let bp = barrier_points(&prog);
            let mut differs_without = false;
            for tgid in 0..3u32 {
                let base = synth_env(&plan, 40 + tgid, (64, 64, 8), (16, 16), 100.0);
                let run = |port: Option<Vec<usize>>| {
                    let mut env = base.clone();
                    let cfg = GroupCfg {
                        workgroup: spec.workgroup,
                        id_components: spec.id_components,
                        tgid_x: tgid,
                        port_barriers: port,
                    };
                    interpret(&prog, &plan, &mut env, &cfg, spec.lds_dwords as usize).unwrap();
                    env.uav.texels
                };
                let reference = run(None);
                assert_eq!(
                    run(Some(bp.clone())),
                    reference,
                    "pass {}: port with barriers differs from Wave64",
                    spec.pass
                );
                differs_without |= run(Some(vec![])) != reference;
            }
            eprintln!(
                "pass {}: port without inserted barriers differs from Wave64: {differs_without}",
                spec.pass
            );
            if spec.pass == 12 {
                assert!(
                    differs_without,
                    "SkyClassified64 must diverge without the barriers"
                );
            }
        }
    }

    // ----- RTX 5080 dispatch ----------------------------------------------------------------

    #[test]
    #[ignore = "uses the user's mounted FXDB; opens a Vulkan device"]
    fn prebuilt_sky_pipeline_uses_distinct_writable_sets() -> Result<()> {
        if sv_core::dump::shaders_rpf_for_test().is_none() {
            return Ok(());
        }
        let readiness = mounted().context("missing mounted FXDB")?;
        let programs = resolve_sky(&readiness)?;
        let g = unsafe { Gpu::new()? };
        let exe = unsafe {
            SkyExecutable::new(&g.device, &SKY_SPECS[0], programs.code[0], LowerOptions::default(), false)?
        };
        let a = unsafe { SkyPipe::allocate(Arc::clone(&exe))? };
        let b = unsafe { SkyPipe::allocate(Arc::clone(&exe))? };
        assert_eq!(a.pipeline, b.pipeline);
        assert_ne!(a.set, b.set);
        drop(exe);
        assert_ne!(b.pipeline, vk::Pipeline::null());
        Ok(())
    }

    struct Gpu {
        _entry: ash::Entry,
        inst: ash::Instance,
        device: Device,
        queue: vk::Queue,
        pool: vk::CommandPool,
        props: vk::PhysicalDeviceMemoryProperties,
    }

    struct Buf {
        buf: vk::Buffer,
        mem: vk::DeviceMemory,
        ptr: *mut u8,
        size: u64,
    }
    struct Img {
        img: vk::Image,
        mem: vk::DeviceMemory,
        view: vk::ImageView,
    }

    impl Gpu {
        unsafe fn new() -> Result<Self> {
            unsafe {
                let entry = ash::Entry::load()?;
                let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
                let inst = entry.create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )?;
                let physical = inst
                    .enumerate_physical_devices()?
                    .into_iter()
                    .find(|&p| {
                        inst.get_physical_device_properties(p)
                            .device_name_as_c_str()
                            .is_ok_and(|s| s.to_string_lossy().contains("RTX 5080"))
                    })
                    .context("RTX 5080 not present")?;
                let props = inst.get_physical_device_properties(physical);
                eprintln!(
                    "Device: {}",
                    props.device_name_as_c_str()?.to_string_lossy()
                );
                let family = inst
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                    .context("compute queue")? as u32;
                let queues = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&[1.0])];
                let device = inst.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )?;
                let queue = device.get_device_queue(family, 0);
                let pool = device.create_command_pool(
                    &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                    None,
                )?;
                let props = inst.get_physical_device_memory_properties(physical);
                Ok(Gpu {
                    _entry: entry,
                    inst,
                    device,
                    queue,
                    pool,
                    props,
                })
            }
        }
        fn mem_type(&self, bits: u32, want: vk::MemoryPropertyFlags) -> Result<u32> {
            (0..self.props.memory_type_count)
                .find(|&i| {
                    bits & (1 << i) != 0
                        && self.props.memory_types[i as usize]
                            .property_flags
                            .contains(want)
                })
                .context("memory type")
        }
        unsafe fn buffer(&self, size: u64, usage: vk::BufferUsageFlags) -> Result<Buf> {
            unsafe {
                let buf = self.device.create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size.max(16))
                        .usage(usage),
                    None,
                )?;
                let req = self.device.get_buffer_memory_requirements(buf);
                let ty = self.mem_type(
                    req.memory_type_bits,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                let mem = self.device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(ty),
                    None,
                )?;
                self.device.bind_buffer_memory(buf, mem, 0)?;
                let ptr =
                    self.device
                        .map_memory(mem, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?
                        as *mut u8;
                std::ptr::write_bytes(ptr, 0, size.max(16) as usize);
                Ok(Buf {
                    buf,
                    mem,
                    ptr,
                    size: size.max(16),
                })
            }
        }
        unsafe fn image(
            &self,
            format: vk::Format,
            w: u32,
            h: u32,
            layers: u32,
            usage: vk::ImageUsageFlags,
        ) -> Result<Img> {
            unsafe {
                let info = vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: w,
                        height: h,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(layers)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .initial_layout(vk::ImageLayout::UNDEFINED);
                let img = self.device.create_image(&info, None)?;
                let req = self.device.get_image_memory_requirements(img);
                let ty =
                    self.mem_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
                let mem = self.device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(ty),
                    None,
                )?;
                self.device.bind_image_memory(img, mem, 0)?;
                let view = self.device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(img)
                        .view_type(if layers > 1 {
                            vk::ImageViewType::TYPE_2D_ARRAY
                        } else {
                            vk::ImageViewType::TYPE_2D
                        })
                        .format(format)
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: layers,
                        }),
                    None,
                )?;
                Ok(Img { img, mem, view })
            }
        }
    }

    fn barrier_img(
        g: &Gpu,
        cmd: vk::CommandBuffer,
        img: vk::Image,
        layers: u32,
        from: vk::ImageLayout,
        to: vk::ImageLayout,
        src: (vk::PipelineStageFlags, vk::AccessFlags),
        dst: (vk::PipelineStageFlags, vk::AccessFlags),
    ) {
        let b = vk::ImageMemoryBarrier::default()
            .old_layout(from)
            .new_layout(to)
            .src_access_mask(src.1)
            .dst_access_mask(dst.1)
            .image(img)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: layers,
            });
        unsafe {
            g.device.cmd_pipeline_barrier(
                cmd,
                src.0,
                dst.0,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[b],
            )
        };
    }

    struct Res<'a> {
        list: &'a Buf,
        words: BTreeMap<String, Buf>,
        tex: &'a Img,
        uav: &'a Img,
    }
    impl SkyResources for Res<'_> {
        fn list(&self) -> vk::DescriptorBufferInfo {
            vk::DescriptorBufferInfo {
                buffer: self.list.buf,
                offset: 0,
                range: self.list.size,
            }
        }
        fn words(&self, binding: &BindingDesc) -> Result<vk::DescriptorBufferInfo> {
            let b = self
                .words
                .get(&binding.path)
                .with_context(|| format!("no buffer for {}", binding.path))?;
            Ok(vk::DescriptorBufferInfo {
                buffer: b.buf,
                offset: 0,
                range: b.size,
            })
        }
        fn texture(&self) -> (vk::ImageView, vk::ImageLayout) {
            (self.tex.view, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
        }
        fn uav(&self) -> (vk::ImageView, vk::ImageLayout) {
            (self.uav.view, vk::ImageLayout::GENERAL)
        }
    }

    /// Dispatch one group (`tgid`) of the lowered program on the GPU against `env`; returns the UAV.
    unsafe fn run_gpu(
        g: &Gpu,
        pipe: &SkyPipe,
        plan: &Plan,
        env: &Env,
        tgid: u32,
    ) -> Result<Vec<[u16; 4]>> {
        unsafe {
            let d = &g.device;
            let sbuf = vk::BufferUsageFlags::STORAGE_BUFFER;
            let list = g.buffer(env.list.len() as u64 * 4, sbuf)?;
            std::ptr::copy_nonoverlapping(
                env.list.as_ptr() as *const u8,
                list.ptr,
                env.list.len() * 4,
            );
            let mut words = BTreeMap::new();
            for bd in pipe.bindings() {
                if let BindingKind::Words { region } = bd.kind {
                    let src = &env.regions[region];
                    let b = g.buffer(src.len() as u64 * 4, sbuf)?;
                    std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, b.ptr, src.len() * 4);
                    words.insert(bd.path.clone(), b);
                }
            }
            let (tw, th) = (env.tex.w as u32, env.tex.h as u32);
            let (uw, uh, ul) = (env.uav.w as u32, env.uav.h as u32, env.uav.layers as u32);
            let tex = g.image(
                vk::Format::R32G32B32A32_SFLOAT,
                tw,
                th,
                1,
                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            )?;
            let uav = g.image(
                vk::Format::R16G16B16A16_SFLOAT,
                uw,
                uh,
                ul,
                vk::ImageUsageFlags::STORAGE
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC,
            )?;
            let tex_stage =
                g.buffer(u64::from(tw * th) * 16, vk::BufferUsageFlags::TRANSFER_SRC)?;
            std::ptr::copy_nonoverlapping(
                env.tex.texels.as_ptr() as *const u8,
                tex_stage.ptr,
                (tw * th) as usize * 16,
            );
            let uav_bytes = (uw * uh * ul) as usize * 8;
            let uav_stage = g.buffer(
                uav_bytes as u64,
                vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
            )?;
            std::ptr::copy_nonoverlapping(
                env.uav.texels.as_ptr() as *const u8,
                uav_stage.ptr,
                uav_bytes,
            );
            let res = Res {
                list: &list,
                words,
                tex: &tex,
                uav: &uav,
            };
            pipe.write(&res)?;
            let cmd = d.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(g.pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            d.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let sub = |layers| vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: layers,
            };
            let top = (
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::AccessFlags::empty(),
            );
            let xfer_w = (
                vk::PipelineStageFlags::TRANSFER,
                vk::AccessFlags::TRANSFER_WRITE,
            );
            barrier_img(
                g,
                cmd,
                tex.img,
                1,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                top,
                xfer_w,
            );
            d.cmd_copy_buffer_to_image(
                cmd,
                tex_stage.buf,
                tex.img,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(sub(1))
                    .image_extent(vk::Extent3D {
                        width: tw,
                        height: th,
                        depth: 1,
                    })],
            );
            barrier_img(
                g,
                cmd,
                tex.img,
                1,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                xfer_w,
                (
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::AccessFlags::SHADER_READ,
                ),
            );
            barrier_img(
                g,
                cmd,
                uav.img,
                ul,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                top,
                xfer_w,
            );
            d.cmd_copy_buffer_to_image(
                cmd,
                uav_stage.buf,
                uav.img,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(sub(ul))
                    .image_extent(vk::Extent3D {
                        width: uw,
                        height: uh,
                        depth: 1,
                    })],
            );
            barrier_img(
                g,
                cmd,
                uav.img,
                ul,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::GENERAL,
                xfer_w,
                (
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::AccessFlags::SHADER_WRITE,
                ),
            );
            pipe.bind(cmd);
            d.cmd_dispatch_base(cmd, tgid, 0, 0, 1, 1, 1);
            barrier_img(
                g,
                cmd,
                uav.img,
                ul,
                vk::ImageLayout::GENERAL,
                vk::ImageLayout::GENERAL,
                (
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::AccessFlags::SHADER_WRITE,
                ),
                (
                    vk::PipelineStageFlags::TRANSFER,
                    vk::AccessFlags::TRANSFER_READ,
                ),
            );
            d.cmd_copy_image_to_buffer(
                cmd,
                uav.img,
                vk::ImageLayout::GENERAL,
                uav_stage.buf,
                &[vk::BufferImageCopy::default()
                    .image_subresource(sub(ul))
                    .image_extent(vk::Extent3D {
                        width: uw,
                        height: uh,
                        depth: 1,
                    })],
            );
            let host = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ);
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[host],
                &[],
                &[],
            );
            d.end_command_buffer(cmd)?;
            let cmds = [cmd];
            d.queue_submit(
                g.queue,
                &[vk::SubmitInfo::default().command_buffers(&cmds)],
                vk::Fence::null(),
            )?;
            d.queue_wait_idle(g.queue)?;
            let mut out = vec![[0u16; 4]; (uw * uh * ul) as usize];
            std::ptr::copy_nonoverlapping(uav_stage.ptr, out.as_mut_ptr() as *mut u8, uav_bytes);
            d.free_command_buffers(g.pool, &cmds);
            for b in std::iter::once(&list)
                .chain(res.words.values())
                .chain([&tex_stage, &uav_stage])
            {
                d.unmap_memory(b.mem);
                d.destroy_buffer(b.buf, None);
                d.free_memory(b.mem, None);
            }
            for i in [&tex, &uav] {
                d.destroy_image_view(i.view, None);
                d.destroy_image(i.img, None);
                d.free_memory(i.mem, None);
            }
            let _ = plan;
            Ok(out)
        }
    }

    /// f16 texels agree within 4 half-precision ulps (relative 4 * 2^-10) plus an absolute 3e-4 (one half ulp at 0.5; cancellation of f16 partial sums):
    /// GPU transcendentals, 8-bit texture filter weights and f16 rounding differ in the last bits.
    fn close(a: [u16; 4], b: [u16; 4]) -> bool {
        a.iter().zip(&b).all(|(&x, &y)| {
            let (x, y) = (f16_to_f32(x), f16_to_f32(y));
            (x - y).abs() <= 4.0 * 2f32.powi(-10) * x.abs().max(y.abs()) + 3e-4
        })
    }

    #[test]
    #[ignore = "requires RTX 5080 and the local shaders.rpf"]
    fn rtx5080_sky_dispatch_matches_wave64_reference() -> Result<()> {
        let Some((_, code)) = programs() else {
            bail!("local shaders.rpf not present")
        };
        unsafe {
            let g = Gpu::new()?;
            let mut summary = Vec::new();
            for (spec, code) in SKY_SPECS.iter().zip(&code) {
                let pipe = SkyPipe::new(&g.device, spec, code, LowerOptions::default(), true)?;
                let prog = decode(code)?;
                let plan = plan(&prog)?;
                let (mut worst, mut texels, mut bad) = (0f32, 0usize, 0usize);
                let (mut max_abs, mut max_ref, mut big) = (0f32, 0f32, 0usize);
                // Groups alternate between a large margin (the in-range sampling arm runs) and a
                // tiny one (the arm is skipped through `s_cbranch_*` regions and only defaults reach LDS).
                for tgid in [0u32, 1, 2, 5, 9, 13, 14, 15] {
                    let margin = if tgid >= 14 { 0.05 } else { 100.0 };
                    let mut env = synth_env(&plan, 11 + tgid, (64, 64, 8), (16, 16), margin);
                    let gpu_env = env.clone();
                    let cfg = GroupCfg {
                        workgroup: spec.workgroup,
                        id_components: spec.id_components,
                        tgid_x: tgid,
                        port_barriers: None,
                    };
                    interpret(&prog, &plan, &mut env, &cfg, spec.lds_dwords as usize)?;
                    let gpu = run_gpu(&g, &pipe, &plan, &gpu_env, tgid)?;
                    for (r, h) in env.uav.texels.iter().zip(&gpu) {
                        if *r == SENTINEL && *h == SENTINEL {
                            continue;
                        }
                        texels += 1;
                        if *r == SENTINEL || *h == SENTINEL || !close(*r, *h) {
                            bad += 1;
                            eprintln!(
                                "  pass {} tgid {tgid}: ref {:?} gpu {:?}",
                                spec.pass,
                                r.map(f16_to_f32),
                                h.map(f16_to_f32)
                            );
                        } else {
                            for k in 0..4 {
                                let (x, y) = (f16_to_f32(r[k]), f16_to_f32(h[k]));
                                worst = worst.max((x - y).abs() / x.abs().max(y.abs()).max(1e-3));
                                max_abs = max_abs.max((x - y).abs());
                                max_ref = max_ref.max(x.abs());
                                big += usize::from(x.abs() > 0.05);
                            }
                        }
                    }
                }
                eprintln!(
                    "pass {}: {} written texels over 8 groups, {} outside tolerance, worst relative {:.2e}, max abs diff {:.2e}, max |ref| {:.2e}, {} channels above 0.05; {} barriers inserted, {} wave gathers",
                    spec.pass,
                    texels,
                    bad,
                    worst,
                    max_abs,
                    max_ref,
                    big,
                    pipe.inserted_barriers,
                    pipe.wave_gathers
                );
                assert!(texels >= 7, "pass {} wrote nothing", spec.pass);
                assert_eq!(
                    bad, 0,
                    "pass {} diverges from the Wave64 reference",
                    spec.pass
                );
                summary.push((spec.pass, texels));
            }
            eprintln!("{summary:?}");
            g.device.destroy_command_pool(g.pool, None);
            g.device.destroy_device(None);
            g.inst.destroy_instance(None);
        }
        Ok(())
    }

    /// Negative probe (informational): SkyClassified64 lowered *without* the publication barriers.
    /// The hazard check above proves the dependences are unordered; whether the 2-warp race
    /// actually corrupts output on a given run depends on warp timing, so the count is reported,
    /// not asserted.
    #[test]
    #[ignore = "requires RTX 5080 and the local shaders.rpf"]
    fn rtx5080_sky64_without_publication_barriers_probe() -> Result<()> {
        let Some((_, code)) = programs() else {
            bail!("local shaders.rpf not present")
        };
        unsafe {
            let g = Gpu::new()?;
            let spec = &SKY_SPECS[2];
            let prog = decode(&code[2])?;
            let plan = plan(&prog)?;
            let with = SkyPipe::new(&g.device, spec, &code[2], LowerOptions::default(), true)?;
            let without = SkyPipe::new(
                &g.device,
                spec,
                &code[2],
                LowerOptions {
                    publish_barriers: false,
                },
                true,
            )?;
            let (mut bad_with, mut bad_without, mut total) = (0usize, 0usize, 0usize);
            for tgid in 0..16u32 {
                let mut env = synth_env(&plan, 100 + tgid, (64, 64, 8), (16, 16), 100.0);
                let gpu_env = env.clone();
                let cfg = GroupCfg {
                    workgroup: spec.workgroup,
                    id_components: spec.id_components,
                    tgid_x: tgid,
                    port_barriers: None,
                };
                interpret(&prog, &plan, &mut env, &cfg, spec.lds_dwords as usize)?;
                for (pipe, bad) in [(&with, &mut bad_with), (&without, &mut bad_without)] {
                    let gpu = run_gpu(&g, pipe, &plan, &gpu_env, tgid)?;
                    for (r, h) in env.uav.texels.iter().zip(&gpu) {
                        if *r != SENTINEL || *h != SENTINEL {
                            if *r == SENTINEL || *h == SENTINEL || !close(*r, *h) {
                                *bad += 1;
                            }
                        }
                    }
                }
                total += env.uav.texels.iter().filter(|t| **t != SENTINEL).count();
            }
            eprintln!(
                "SkyClassified64 over 16 groups ({total} reference texels): {bad_with} bad with barriers, {bad_without} bad without"
            );
            assert_eq!(bad_with, 0);
            Ok(())
        }
    }
}
