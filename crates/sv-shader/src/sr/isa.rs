//! Shared knowledge of which instructions the lowering implements, and their operand field layout.
use super::cpu::Cpu;
use super::decode::{Enc, Inst, Src, src9};
use anyhow::{Result, bail};
use super::sem::{self, SIn, ValuIn};

/// Mnemonic groups handled outside the backend-generic ALU tables.
pub const WAVE_OPS: &[&str] = &[
    "v_cndmask_b32",
    "v_readlane_b32",
    "v_writelane_b32",
    "v_readfirstlane_b32",
    "v_addc_u32",
    "v_subrev_co_ci_u32",
    "v_pk_add_f16",
    "v_mad_mixlo_f16",
    "v_mad_mixhi_f16",
    "v_movrels_b32",
    "v_permlanex16_b32",
];

/// `v_movrels_b32` reads VGPR `src0 + M0`; M0 values beyond this window read 0 on both backends.
pub const MOVREL_WINDOW: u32 = 64;

pub const SOPP_OK: &[&str] = &[
    "s_nop",
    "s_endpgm",
    "s_branch",
    "s_cbranch_scc0",
    "s_cbranch_scc1",
    "s_cbranch_vccz",
    "s_cbranch_vccnz",
    "s_cbranch_execz",
    "s_cbranch_execnz",
    "s_waitcnt",
    "s_inst_prefetch",
    "s_sendmsg",
    "s_trap",
    "s_barrier",
];

pub const MEM_OK: &[&str] = &[
    "buffer_load_format_x",
    "buffer_load_format_xyz",
    "buffer_store_format_x",
    "buffer_load_dword",
    "buffer_load_dwordx2",
    "buffer_load_dwordx3",
    "buffer_load_dwordx4",
    "buffer_load_ushort",
    "buffer_store_dword",
    "buffer_store_dwordx2",
    "buffer_store_dwordx3",
    "buffer_store_dwordx4",
    "buffer_atomic_add",
    "image_load",
    "image_store",
    "image_sample",
    "image_sample_l",
    "image_sample_lz",
    "image_sample_c_lz",
    "image_gather4_lz",
    "image_get_resinfo",
    "image_atomic_or",
    "ds_add_u32",
    "ds_or_b32",
    "ds_write_b32",
    "ds_write2_b32",
    "ds_write_b64",
    "ds_add_rtn_u32",
    "ds_read_b32",
    "ds_read2_b32",
    "ds_write_addtid_b32",
    "ds_read_addtid_b32",
];

/// `Ok` when both backends implement `i`; otherwise the reason it is a blocker.
pub fn op_support(i: &Inst) -> Result<(), String> {
    let n = i.name;
    match i.enc {
        Enc::SOPP => {
            if SOPP_OK.contains(&n) { Ok(()) } else { Err(format!("SOPP {n}")) }
        }
        Enc::SMEM => {
            if super::plan::smem_dwords(n).is_some() { Ok(()) } else { Err(format!("SMEM {n}")) }
        }
        Enc::SOP1 | Enc::SOP2 => {
            let z = SIn { a: [1u32, 0], b: [1, 0], scc: 0, old: [0, 0], exec: [0, 0] };
            match sem::salu(&mut Cpu, n, z) {
                Ok(Some(_)) => Ok(()),
                _ => Err(format!("SALU {n}")),
            }
        }
        Enc::SOPC | Enc::SOPK => {
            if sem::scmp(&mut Cpu, n, 1, 1).ok().flatten().is_some() {
                return Ok(());
            }
            let z = SIn { a: [1u32, 0], b: [1, 0], scc: 0, old: [0, 0], exec: [0, 0] };
            if matches!(sem::salu(&mut Cpu, n, z), Ok(Some(_))) { Ok(()) } else { Err(format!("SALU {n}")) }
        }
        Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC => {
            if let Err(e) = vop_fields(i) {
                return Err(e.to_string());
            }
            if WAVE_OPS.contains(&n) {
                return Ok(());
            }
            if n.starts_with("v_cmp") {
                return match sem::vcmp(&mut Cpu, n, 0, 0) {
                    Ok(_) => Ok(()),
                    Err(_) => Err(format!("compare {n}")),
                };
            }
            let probe = ValuIn { s: [0u32, 0, 0], old: 0 };
            match sem::valu(&mut Cpu, n, probe) {
                Ok(Some(_)) => Ok(()),
                _ => Err(format!("VALU {n}")),
            }
        }
        Enc::MUBUF | Enc::MIMG | Enc::DS => {
            if MEM_OK.contains(&n) { Ok(()) } else { Err(format!("{:?} {n}", i.enc)) }
        }
        Enc::MTBUF => Err(format!("typed buffer format load {n} (console data/numeric format in the instruction)")),
        Enc::FLAT => super::plan::ensure_flat(i).map_err(|e| e.to_string()),
        // never produced by the SR decoder (`decode_program` has no VINTRP rows); general decoder only
        Enc::VINTRP => Err(format!("interpolation {n}")),
        Enc::EXP => {
            // Only the NULL export (target 9, no components) that opens the tiled-upscale pixel programs is
            // accepted; real colour/position/parameter exports belong to the draw pipeline, not to this lowering.
            let (en, target) = (i.w[0] & 0xf, (i.w[0] >> 4) & 0x3f);
            if target == 9 && en == 0 { Ok(()) } else { Err("export".into()) }
        }
    }
}

/// Resolved operand fields of a VALU instruction (any of VOP1/2/3/C, with SDWA folded in).
#[derive(Clone, Copy, Debug)]
pub struct VOp {
    pub src: [Src; 3],
    pub neg: u8,
    pub abs: u8,
    pub clamp: bool,
    pub omod: u8,
    /// VGPR index (VOP1/2/3) or SGPR index (v_readlane/v_cmp via VOP3) of the destination.
    pub dst: u32,
    /// Explicit SGPR-pair destination of a compare (VOPC with SDWA `SD`, VOP3), None = VCC.
    pub sdst: Option<u32>,
    pub opsel: u8,
    /// SDWA source selects (0..=3 byte, 4/5 word, 6 dword) and sign-extension of sub-dword selects.
    pub ssel: [u8; 2],
    pub ssext: [bool; 2],
    /// SDWA destination select and unused-bits mode (0 pad zero, 1 sign extend, 2 preserve).
    pub dsel: u8,
    pub dunused: u8,
    /// DPP16 control (`dpp_ctrl`, bound_ctrl, fetch-inactive, row_mask, bank_mask) of a VOP1/VOP2/VOPC form.
    pub dpp: Option<Dpp>,
}

#[derive(Clone, Copy, Debug)]
pub struct Dpp {
    pub ctrl: u32,
    pub bound_ctrl: bool,
    pub fi: bool,
    pub row_mask: u32,
    pub bank_mask: u32,
}

pub fn vop_fields(i: &Inst) -> Result<VOp> {
    let w = i.w[0];
    let mut o = VOp { src: [Src::K(0, 0); 3], neg: 0, abs: 0, clamp: false, omod: 0, dst: 0, sdst: None, opsel: 0, ssel: [6, 6], ssext: [false; 2], dsel: 6, dunused: 0, dpp: None };
    match i.enc {
        Enc::VOP1 | Enc::VOP2 | Enc::VOPC => {
            let s0 = w & 0x1ff;
            o.dst = (w >> 17) & 0xff;
            let vsrc1 = (w >> 9) & 0xff;
            let two = i.enc != Enc::VOP1;
            let lit_idx = if matches!(s0, 255 | 249 | 250 | 233 | 234) { 2 } else { 1 };
            let kword = if i.enc == Enc::VOP2 && matches!(i.op, 0x20 | 0x21 | 0x2c | 0x2d) {
                Some(i.w[lit_idx.min(1) + usize::from(s0 == 249)])
            } else {
                None
            };
            if s0 == 249 {
                let d = i.w[1];
                o.ssel = [((d >> 16) & 7) as u8, ((d >> 24) & 7) as u8];
                o.ssext = [(d >> 19) & 1 == 1, (d >> 27) & 1 == 1];
                if o.ssel.iter().any(|&x| x == 7) {
                    bail!("SDWA reserved select in {}", i.name);
                }
                if i.enc != Enc::VOPC {
                    o.dsel = ((d >> 8) & 7) as u8;
                    o.dunused = ((d >> 11) & 3) as u8;
                    if o.dsel == 7 || o.dunused == 3 {
                        bail!("SDWA reserved dst select in {}", i.name);
                    }
                }
                let s0sgpr = (d >> 23) & 1 == 1;
                o.src[0] = if s0sgpr { src9(d & 0xff, None)? } else { Src::V(d & 0xff) };
                if two {
                    o.src[1] = if (d >> 31) & 1 == 1 { src9(vsrc1, None)? } else { Src::V(vsrc1) };
                }
                o.neg = (((d >> 20) & 1) | (((d >> 28) & 1) << 1)) as u8;
                o.abs = (((d >> 21) & 1) | (((d >> 29) & 1) << 1)) as u8;
                if i.enc == Enc::VOPC {
                    if (d >> 15) & 1 == 1 {
                        o.sdst = Some((d >> 8) & 0x7f);
                    }
                } else {
                    o.clamp = (d >> 13) & 1 == 1;
                    o.omod = ((d >> 14) & 3) as u8;
                }
            } else if s0 == 250 {
                let d = i.w[1];
                o.src[0] = Src::V(d & 0xff);
                if two {
                    o.src[1] = Src::V(vsrc1);
                }
                o.dpp = Some(Dpp {
                    ctrl: (d >> 8) & 0x1ff,
                    fi: (d >> 18) & 1 == 1,
                    bound_ctrl: (d >> 19) & 1 == 1,
                    row_mask: (d >> 28) & 0xf,
                    bank_mask: (d >> 24) & 0xf,
                });
                o.neg = (((d >> 20) & 1) | (((d >> 22) & 1) << 1)) as u8;
                o.abs = (((d >> 21) & 1) | (((d >> 23) & 1) << 1)) as u8;
            } else if matches!(s0, 233 | 234) {
                bail!("DPP8 form of {}", i.name);
            } else {
                o.src[0] = src9(s0, if s0 == 255 { Some(i.w[1]) } else { None })?;
                if two {
                    o.src[1] = Src::V(vsrc1);
                }
            }
            if i.enc == Enc::VOPC {
                o.dst = 0;
            }
            if let Some(k) = kword {
                o.src[2] = Src::K(k, 0);
            }
        }
        Enc::VOP3 | Enc::VOP3P => {
            o.dst = w & 0xff;
            o.abs = ((w >> 8) & 7) as u8;
            o.opsel = ((w >> 11) & 0xf) as u8;
            o.clamp = (w >> 15) & 1 == 1;
            o.omod = if i.enc == Enc::VOP3P { 0 } else { ((i.w[1] >> 27) & 3) as u8 };
            o.neg = (i.w[1] >> 29) as u8;
            let lit = i.lit();
            for k in 0..3 {
                o.src[k] = src9(i.vop3_src_raw(k), lit)?;
            }
            if i.name.starts_with("v_cmp") {
                o.sdst = Some(w & 0xff);
            }
            if matches!(i.name, "v_addc_u32" | "v_add_co_u32" | "v_mad_u64_u32") {
                o.sdst = Some((w >> 8) & 0x7f);
            }
            if i.name == "v_mad_u64_u32" {
                // VOP3B: bits 14:8 are SDST, not ABS/OPSEL
                o.abs = 0;
                o.opsel = 0;
            }
        }
        _ => bail!("not a VALU instruction"),
    }
    Ok(o)
}
