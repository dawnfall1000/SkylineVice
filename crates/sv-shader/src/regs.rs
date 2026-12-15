//! Conservative register def/use model of RDNA2 instructions, for proofs that a hardware-initialised register
//! (a system SGPR/VGPR the native stage does not have) or a transform-time value is never observed.
//!
//! Soundness direction: `sread`/`vread` OVER-approximate what an instruction reads (unknown operand counts read
//! every field, partial writes read their destination); `swrite`/`vwrite` UNDER-approximate what it fully defines
//! (conditional moves, partial and predicated forms define nothing). `None` = the model does not know the
//! instruction (callers fail closed). Field positions follow the AMD RDNA 2 ISA reference (and `decode.rs`).
use crate::decode::{Enc, Inst};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Access {
    /// SGPRs read (bit r = s_r; 106/107 VCC, 124 M0, 126/127 EXEC).
    pub sread: u128,
    /// SGPRs fully written.
    pub swrite: u128,
    /// VGPRs read (bit r of the 256-bit set).
    pub vread: [u128; 2],
    /// VGPRs written in every lane enabled by EXEC (callers decide whether EXEC covers every lane).
    pub vwrite: [u128; 2],
    pub scc_read: bool,
    pub scc_write: bool,
}

impl Access {
    pub fn reads_s(&self, r: u32) -> bool {
        r < 128 && self.sread >> r & 1 == 1
    }
    pub fn writes_s(&self, r: u32) -> bool {
        r < 128 && self.swrite >> r & 1 == 1
    }
    pub fn reads_v(&self, r: u32) -> bool {
        r < 256 && self.vread[(r / 128) as usize] >> (r % 128) & 1 == 1
    }
    pub fn writes_v(&self, r: u32) -> bool {
        r < 256 && self.vwrite[(r / 128) as usize] >> (r % 128) & 1 == 1
    }
    fn s(&mut self, r: u32, n: u32) {
        for k in r..r.saturating_add(n) {
            if k < 128 && k != 125 {
                self.sread |= 1 << k;
            }
        }
    }
    fn sw(&mut self, r: u32, n: u32) {
        for k in r..r.saturating_add(n) {
            if k < 128 && k != 125 {
                self.swrite |= 1 << k;
            }
        }
    }
    fn v(&mut self, r: u32, n: u32) {
        for k in r..r.saturating_add(n) {
            if k < 256 {
                self.vread[(k / 128) as usize] |= 1 << (k % 128);
            }
        }
    }
    fn vw(&mut self, r: u32, n: u32) {
        for k in r..r.saturating_add(n) {
            if k < 256 {
                self.vwrite[(k / 128) as usize] |= 1 << (k % 128);
            }
        }
    }
    /// A 9-bit VALU source field (8-bit SALU fields pass through unchanged): SGPR, VGPR or constant.
    fn src9(&mut self, raw: u32, n: u32) {
        if raw >= 256 {
            self.v(raw - 256, n);
        } else if raw < 128 {
            self.s(raw, n);
        } else if raw == 251 {
            self.s(106, 2); // VCCZ
        } else if raw == 252 {
            self.s(126, 2); // EXECZ
        } else if raw == 253 {
            self.scc_read = true;
        }
    }
}

fn wide(n: &str) -> bool {
    n.ends_with("_b64") || n.ends_with("_u64") || n.ends_with("_i64") || n.ends_with("_f64")
}

const CARRY_IN: &[&str] = &[
    "v_cndmask_b32",
    "v_addc_u32",
    "v_subb_u32",
    "v_subbrev_u32",
    "v_add_co_ci_u32",
    "v_sub_co_ci_u32",
    "v_subrev_co_ci_u32",
];
const CARRY_OUT: &[&str] = &["v_addc_u32", "v_subb_u32", "v_subbrev_u32", "v_add_co_ci_u32", "v_sub_co_ci_u32", "v_subrev_co_ci_u32"];
/// Destination is also an input (accumulate) or only partially written.
const READS_DST: &[&str] = &[
    "v_mac_f32",
    "v_fmac_f32",
    "v_mac_legacy_f32",
    "v_fmac_legacy_f32",
    "v_mac_f16",
    "v_fmac_f16",
    "v_pk_fmac_f16",
    "v_writelane_b32",
    "v_dot2c_f32_f16",
    "v_dot4c_i32_i8",
];
/// VOP3-only (opcode >= 0x140 outside the VOP1 range) forms with two sources.
const VOP3_TWO: &[&str] = &[
    "v_readlane_b32",
    crate::wave::reduce::NAME,
    "v_writelane_b32",
    "v_ldexp_f32",
    "v_bfm_b32",
    "v_bcnt_u32_b32",
    "v_mbcnt_lo_u32_b32",
    "v_mbcnt_hi_u32_b32",
    "v_lshlrev_b64",
    "v_lshrrev_b64",
    "v_ashrrev_i64",
    "v_mul_lo_u32",
    "v_mul_hi_u32",
    "v_mul_hi_i32",
    "v_cvt_pk_u16_u32",
    "v_cvt_pk_i16_i32",
    "v_cvt_pknorm_i16_f32",
    "v_cvt_pknorm_u16_f32",
    "v_cvt_pknorm_i16_f16",
    "v_cvt_pknorm_u16_f16",
    "v_add_nc_u16",
    "v_sub_nc_u16",
    "v_mul_lo_u16",
    "v_lshlrev_b16",
    "v_lshrrev_b16",
    "v_ashrrev_i16",
    "v_max_u16",
    "v_max_i16",
    "v_min_u16",
    "v_min_i16",
    "v_add_nc_i16",
    "v_sub_nc_i16",
    "v_add_nc_i32",
    "v_sub_nc_i32",
    "v_pack_b32_f16",
    "v_trig_preop_f64",
    "v_ldexp_f64",
    "v_add_f64",
    "v_mul_f64",
    "v_min_f64",
    "v_max_f64",
    "v_add_co_u32",
    "v_sub_co_u32",
    "v_subrev_co_u32",
];
const VOP3B_SDST: &[&str] = &[
    "v_add_co_u32",
    "v_sub_co_u32",
    "v_subrev_co_u32",
    "v_addc_u32",
    "v_subb_u32",
    "v_subbrev_u32",
    "v_add_co_ci_u32",
    "v_sub_co_ci_u32",
    "v_subrev_co_ci_u32",
    "v_div_scale_f32",
    "v_div_scale_f64",
    "v_mad_u64_u32",
    "v_mad_i64_i32",
];

fn narrow_result(n: &str) -> bool {
    // r51-t3: the 32-bit packing conversions write both halves of the destination dword (RDNA2 ISA:
    // `D.u = {cvt(S1), cvt(S0)}`), so they do not read it (PS 1-414 `v_cvt_pkrtz_f16_f32 v2, v3, v4` reuses the
    // ancillary VGPR as an ordinary destination).
    if PACK_FULL_WRITE.contains(&n) {
        return false;
    }
    // r388 follow-up 7: by the DESTINATION type. RDNA2 two-type names are `v_<op>_<dst>_<src>` (`v_cvt_f32_f16` writes
    // a full f32; `v_cvt_f16_f32` an f16): the first of the trailing type tokens is the destination.
    dst_type(n).is_some_and(|t| t.ends_with("16")) || n.contains("_pk") || n.contains("mix") || n.contains("pack")
}

/// Destination type token of a VALU name: the first of its trailing type tokens (`f16`, `u32`, `b64`, ...).
pub(crate) fn dst_type(n: &str) -> Option<&str> {
    const TYPES: &[&str] =
        &["f16", "i16", "u16", "b16", "f32", "i32", "u32", "b32", "f64", "i64", "u64", "b64", "i8", "u8", "b8", "i4", "u4"];
    let toks: Vec<&str> = n.split('_').collect();
    let trailing = toks.iter().rev().take_while(|t| TYPES.contains(t)).count();
    (trailing > 0).then(|| toks[toks.len() - trailing])
}

/// VOP2/VOP3 packing conversions with a full-dword result (see [`narrow_result`]).
pub(crate) const PACK_FULL_WRITE: &[&str] = &[
    "v_cvt_pkrtz_f16_f32",
    "v_cvt_pknorm_i16_f32",
    "v_cvt_pknorm_u16_f32",
    "v_cvt_pk_u16_u32",
    "v_cvt_pk_i16_i32",
];

fn mubuf_dwords(n: &str) -> u32 {
    for (suf, c) in [("_xyzw", 4), ("_xyz", 3), ("_xy", 2), ("_x", 1), ("dwordx4", 4), ("dwordx3", 3), ("dwordx2", 2), ("dword", 1)] {
        if n.ends_with(suf) {
            return c;
        }
    }
    4
}

/// Def/use of one decoded instruction (see the module docs for the approximation directions).
pub fn access(i: &Inst) -> Option<Access> {
    let n = i.name;
    let (w0, w1) = (i.w[0], i.w[1]);
    let mut a = Access::default();
    match i.enc {
        Enc::SOP1 => {
            let d = (w0 >> 16) & 0x7f;
            match n {
                "s_getpc_b64" => a.sw(d, 2),
                "s_swappc_b64" => {
                    a.src9(w0 & 0xff, 2);
                    if d != crate::decode::SGPR_NULL { a.sw(d, 2); }
                }
                "s_movrels_b32" | "s_movrels_b64" | "s_movreld_b32" | "s_movreld_b64" | "s_movrelsd_2_b32" => return None,
                _ => {
                    a.src9(w0 & 0xff, if wide(n) { 2 } else { 1 });
                    let saveexec = n.contains("saveexec") || n.contains("wrexec");
                    let exec_width = if n.ends_with("_b32") { 1 } else { 2 };
                    if saveexec {
                        a.s(126, exec_width);
                    }
                    if n.starts_with("s_cmov") {
                        a.scc_read = true;
                    } else if !matches!(n, "s_setpc_b64" | "s_rfe_b64") {
                        let dw = if saveexec && exec_width == 2
                            || matches!(n, "s_mov_b64" | "s_not_b64" | "s_wqm_b64" | "s_brev_b64" | "s_quadmask_b64" | "s_bitreplicate_b64_b32")
                        {
                            2
                        } else {
                            1
                        };
                        a.sw(d, dw);
                        if saveexec {
                            a.sw(126, exec_width);
                        }
                    }
                    a.scc_write = saveexec
                        || ["s_not", "s_wqm", "s_quadmask", "s_bcnt", "s_abs"].iter().any(|p| n.starts_with(p));
                }
            }
        }
        Enc::SOP2 | Enc::SOPC => {
            let wa = if wide(n) && n != "s_bfm_b64" { 2 } else { 1 };
            let shift_like = ["s_lshl_b64", "s_lshr_b64", "s_ashr_i64", "s_bfe_u64", "s_bfe_i64", "s_bitcmp", "s_bfm_b64"].iter().any(|p| n.starts_with(p));
            let wb = if !wide(n) || shift_like { 1 } else { 2 };
            a.src9(w0 & 0xff, wa);
            a.src9((w0 >> 8) & 0xff, wb);
            if n.starts_with("s_cselect") || n.starts_with("s_addc") || n.starts_with("s_subb") {
                a.scc_read = true;
            }
            if i.enc == Enc::SOP2 {
                a.sw((w0 >> 16) & 0x7f, if wide(n) { 2 } else { 1 });
                a.scc_write = [
                    "s_add", "s_sub", "s_and", "s_or", "s_xor", "s_andn2", "s_orn2", "s_nand", "s_nor", "s_xnor", "s_lshl", "s_lshr", "s_ashr",
                    "s_bfe", "s_min", "s_max", "s_absdiff",
                ]
                .iter()
                .any(|p| n.starts_with(p));
            } else {
                a.scc_write = true;
            }
        }
        Enc::SOPK => {
            let d = (w0 >> 16) & 0x7f;
            match n {
                "s_movk_i32" | "s_getreg_b32" => a.sw(d, 1),
                "s_cmovk_i32" => a.scc_read = true,
                // r44 k1: the SR table spells SOPK 15 `s_add_i32` (= S_ADDK_I32) and SOPK 7/10/11 with the SOPC
                // compare names; both write SCC (and addk its destination) exactly like the `k` spellings.
                "s_addk_i32" | "s_add_i32" | "s_mulk_i32" => {
                    a.s(d, 1);
                    a.sw(d, 1);
                    a.scc_write = n != "s_mulk_i32";
                }
                "s_call_b64" => a.sw(d, 2),
                "s_setreg_b32" => a.s(d, 1),
                _ => {
                    a.s(d, 1);
                    a.scc_write = n.starts_with("s_cmpk") || n.starts_with("s_cmp_");
                }
            }
        }
        Enc::SOPP => match n {
            "s_cbranch_vccz" | "s_cbranch_vccnz" => a.s(106, 2),
            "s_cbranch_execz" | "s_cbranch_execnz" => a.s(126, 2),
            "s_cbranch_scc0" | "s_cbranch_scc1" => a.scc_read = true,
            "s_sendmsg" | "s_sendmsghalt" | "s_ttracedata" => a.s(124, 1),
            _ => {}
        },
        Enc::SMEM => {
            let op = (w0 >> 18) & 0xff;
            let sbase = (w0 & 0x3f) * 2;
            let sdata = (w0 >> 6) & 0x7f;
            let soff = (w1 >> 25) & 0x7f;
            let quad = (0x08..=0x0c).contains(&op) || (0x40..=0x6f).contains(&op);
            a.s(sbase, if quad { 4 } else { 2 });
            if soff != 125 {
                a.s(soff, 1);
            }
            match op {
                0x00..=0x04 => a.sw(sdata, [1, 2, 4, 8, 16][op as usize]),
                0x08..=0x0c => a.sw(sdata, [1, 2, 4, 8, 16][(op - 8) as usize]),
                0x10..=0x1a | 0x40..=0x6f => a.s(sdata, 4),
                _ => {}
            }
        }
        Enc::VOP1 | Enc::VOP2 | Enc::VOPC => {
            if i.enc == Enc::VOP1 && n == "v_movrels_b32" {
                let base = (w0 & 0x1ff).checked_sub(256)?;
                if i.nw != 1 { return None; }
                a.s(crate::decode::M0, 1);
                a.s(126, 2);
                // The hardware reads v0 for an out-of-allocation source. The
                // stage-independent model cannot bound M0 or the allocation.
                a.v(0, 1);
                a.v(base, 256 - base);
                a.vw(w0 >> 17 & 255, 1);
                return Some(a);
            }
            if n.starts_with("v_movrel") || n.starts_with("v_swaprel") {
                return None;
            }
            let s0 = w0 & 0x1ff;
            let vsrc1 = (w0 >> 9) & 0xff;
            let vdst = (w0 >> 17) & 0xff;
            let two = i.enc != Enc::VOP1;
            let sdwa = s0 == 249;
            let dpp = matches!(s0, 250 | 233 | 234);
            let width = if wide(n) { 2 } else { 1 };
            if sdwa {
                let d = w1;
                if (d >> 23) & 1 == 1 { a.src9(d & 0xff, 1) } else { a.v(d & 0xff, 1) }
                if two {
                    if (d >> 31) & 1 == 1 { a.src9(vsrc1, 1) } else { a.v(vsrc1, 1) }
                }
            } else if dpp {
                // DPP/DPP8 read other lanes of src0: every lane of the register is an input
                a.v(w1 & 0xff, width);
                if two {
                    a.v(vsrc1, width);
                }
            } else {
                a.src9(s0, width);
                if two {
                    a.v(vsrc1, width);
                }
            }
            if i.enc == Enc::VOP2 && CARRY_IN.contains(&n) {
                a.s(106, 2);
            }
            a.s(126, 2);
            if i.enc == Enc::VOPC {
                if n.starts_with("v_cmpx") {
                    a.sw(126, 2);
                } else if sdwa && (w1 >> 15) & 1 == 1 {
                    a.sw((w1 >> 8) & 0x7f, 2);
                } else {
                    a.sw(106, 2);
                }
            } else if n == "v_readfirstlane_b32" {
                a.sw(vdst, 1);
            } else {
                if i.enc == Enc::VOP2 && CARRY_OUT.contains(&n) {
                    a.sw(106, 2);
                }
                let sdwa_partial = sdwa && (w1 >> 8) & 7 != 6;
                // PS6184 55CC. A dword SDWA destination takes the entire
                // conversion result (sem::sdwa_dst), including its high bits.
                // Restrict this to the observed pad form and conversion.
                let full_half = sdwa && n == "v_cvt_f16_f32" && (w1 >> 8) & 31 == 6;
                if sdwa_partial || dpp || READS_DST.contains(&n) || (narrow_result(n) && !full_half) {
                    a.v(vdst, width);
                } else {
                    a.vw(vdst, width);
                }
            }
        }
        Enc::VOP3 | Enc::VOP3P => {
            if let Some(p) = crate::interp16::decode(i) {
                a.s(crate::decode::M0, 1);
                a.s(126, 2);
                a.src9(p.ij, 1);
                if p.phase1 {
                    a.vw(p.dst, 1);
                } else {
                    a.src9(p.acc, 1);
                    // P2 only replaces one half and preserves the other.
                    a.v(p.dst, 1);
                }
                return Some(a);
            }
            if n.starts_with("v_movrel") || n.starts_with("v_swaprel") || n.starts_with("v_interp") {
                return None;
            }
            let op = u32::from(i.op);
            let nsrc = if i.enc == Enc::VOP3P {
                if n.starts_with("v_pk_") && !n.contains("mad") && !n.contains("fma") { 2 } else { 3 }
            } else if op < 0x100 {
                2
            } else if op < 0x140 {
                // Preserve the conservative count for other accumulator forms.
                let tied_f32 = matches!(n, "v_mac_f32" | "v_fmac_f32");
                if CARRY_IN.contains(&n) || (READS_DST.contains(&n) && !tied_f32) { 3 } else { 2 }
            } else if (0x180..0x200).contains(&op) {
                1
            } else if VOP3_TWO.contains(&n) {
                2
            } else {
                3
            };
            for k in 0..nsrc {
                let raw = i.vop3_src_raw(k);
                let mask_src = k == 2 && (CARRY_IN.contains(&n) || n.starts_with("v_div_fmas"));
                // V_LSHRREV_B64 reads a single shift count and a two-word payload.
                let count = k == 0 && n == "v_lshrrev_b64";
                a.src9(raw, if (wide(n) && !count) || mask_src { 2 } else { 1 });
            }
            if n.starts_with("v_div_fmas") {
                a.s(106, 2);
            }
            a.s(126, 2);
            let vdst = w0 & 0xff;
            if i.enc == Enc::VOP3 && op < 0x100 {
                if n.starts_with("v_cmpx") {
                    a.sw(126, 2);
                } else {
                    a.sw(vdst, 2);
                }
            } else if matches!(n, "v_readlane_b32" | "v_readfirstlane_b32" | crate::wave::reduce::NAME) {
                a.sw(vdst, 1);
            } else {
                if i.enc == Enc::VOP3 && VOP3B_SDST.contains(&n) {
                    a.sw((w0 >> 8) & 0x7f, 2);
                }
                let opsel_hi_dst = i.enc == Enc::VOP3 && (w0 >> 14) & 1 == 1;
                let w = if wide(n) || matches!(n, "v_mad_u64_u32" | "v_mad_i64_i32") { 2 } else { 1 };
                // VOP3P 0x20 is V_FMA_MIX_F32: a full f32 result (`alu` lowers it as one dword write), unlike
                // the packed and mixlo/mixhi forms that keep the other half of the destination
                let full_mix = i.enc == Enc::VOP3P && i.op == 0x20;
                if !full_mix && (i.enc == Enc::VOP3P || opsel_hi_dst || READS_DST.contains(&n) || narrow_result(n)) {
                    a.v(vdst, w);
                } else {
                    a.vw(vdst, w);
                }
            }
        }
        Enc::MUBUF | Enc::MTBUF => {
            let offen = (w0 >> 12) & 1 == 1;
            let idxen = (w0 >> 13) & 1 == 1;
            let lds = i.enc == Enc::MUBUF && (w0 >> 16) & 1 == 1;
            let tfe = (w1 >> 23) & 1 == 1;
            let vaddr = w1 & 0xff;
            let vdata = (w1 >> 8) & 0xff;
            a.s(((w1 >> 16) & 0x1f) * 4, 4);
            a.src9((w1 >> 24) & 0xff, 1);
            a.s(126, 2);
            if lds {
                a.s(124, 1);
            }
            if offen || idxen {
                a.v(vaddr, if offen && idxen { 2 } else { 1 });
            }
            let cnt = mubuf_dwords(n);
            if n.contains("store") || n.contains("atomic") {
                a.v(vdata, if n.contains("cmpswap") { 2 * cnt } else { cnt });
            } else if n.contains("d16") || n.contains("byte") || n.contains("short") || tfe || lds {
                a.v(vdata, cnt + 1);
            } else {
                a.vw(vdata, cnt);
            }
        }
        Enc::MIMG => {
            use crate::mem::model::{MemEnc, MemInst};
            let Ok(MemInst::Image(img)) = MemInst::decode(MemEnc::Mimg, &i.w[..usize::from(i.nw).min(5)]) else {
                return None;
            };
            // T# (V#-sized with r128); the S# field is an operand of sampling forms only
            a.s(img.srsrc, if img.r128 { 4 } else { 8 });
            if let Some(s) = img.ssamp {
                a.s(s, 4);
            }
            a.s(126, 2);
            mimg_vgprs(&mut a, i, &img);
        }
        Enc::DS if matches!(n, "ds_write_b32" | "ds_read_b32" | "ds_write_addtid_b32" | "ds_read_addtid_b32") => {
            // r66 mesh: the single-dword forms touch exactly one address and one data/destination VGPR
            // (the blanket arm below reads two registers per field, which hides real entry-register proofs).
            a.s(124, 1);
            a.s(126, 2);
            // ADDTID addresses by M0 and the lane id. PS6329 at 1818
            // stores v42 alone. Adjacent v43 holds a live spill bank.
            if !n.contains("addtid") {
                a.v(w1 & 0xff, 1);
            }
            if n.starts_with("ds_write") {
                a.v(w1 >> 8 & 0xff, 1);
            } else {
                a.vw(w1 >> 24 & 0xff, 1);
            }
        }
        Enc::DS => {
            a.s(124, 1);
            a.s(126, 2);
            for s in [0, 8, 16] {
                a.v(w1 >> s & 0xff, 2);
            }
        }
        Enc::FLAT => {
            let seg = (w0 >> 14) & 3;
            let saddr = (w1 >> 16) & 0x7f;
            if seg != 0 && saddr != 125 && saddr != 127 {
                a.s(saddr, 2);
            }
            a.s(126, 2);
            a.v(w1 & 0xff, 2);
            a.v((w1 >> 8) & 0xff, 4);
        }
        Enc::EXP => {
            let en = w0 & 0xf;
            a.s(126, 2);
            let srcs = [w1 & 0xff, (w1 >> 8) & 0xff, (w1 >> 16) & 0xff, (w1 >> 24) & 0xff];
            if (w0 >> 10) & 1 == 1 {
                if en & 3 != 0 {
                    a.v(srcs[0], 1);
                }
                if en & 12 != 0 {
                    a.v(srcs[1], 1);
                }
            } else {
                for (k, s) in srcs.iter().enumerate() {
                    if en >> k & 1 == 1 {
                        a.v(*s, 1);
                    }
                }
            }
        }
        Enc::VINTRP => {
            // Legacy parameter LDS reads implicitly use M0; the low byte is
            // a barycentric VGPR in P1/P2 but an immediate selector in MOV.
            let dst = (w0 >> 18) & 0xff;
            match n {
                "v_interp_p1_f32" => a.v(w0 & 0xff, 1),
                "v_interp_p2_f32" => {
                    a.v(w0 & 0xff, 1);
                    a.v(dst, 1); // P1 accumulator, read before the full write
                }
                "v_interp_mov_f32" => {}
                _ => return None,
            }
            a.s(crate::decode::M0, 1);
            a.s(126, 2);
            a.vw(dst, 1);
        }
    }
    Some(a)
}

/// VGPR footprint of a decoded MIMG instruction (r42-h4). The address registers are exactly the ones the proven
/// `addr_layout` names (a contiguous run, or one register per component with NSA), never a blanket window, so an
/// unrelated live register such as a VINTRP P1 accumulator between an `image_load` and its `image_sample_a`
/// is not reported as read. The data registers follow the instruction kind: stores and atomics read
/// `data_dwords`; loads, samples, gathers, LOD queries and `image_get_resinfo` write `result_dwords`
/// (D16 results may keep the unused half, so they are read-modify-write and define nothing).
/// A layout the model refuses (a16, `_g16`, multisampled sampling, BVH) keeps the old over-approximation:
/// 13 address dwords from `vaddr0` plus every NSA group and a 5-dword data window.
fn mimg_vgprs(a: &mut Access, i: &Inst, img: &crate::mem::model::Image) {
    use crate::mem::model::ImageKind;
    let (w0, w1) = (i.w[0], i.w[1]);
    let vdata = (w1 >> 8) & 0xff;
    let Ok(layout) = img.addr_layout() else {
        a.v(w1 & 0xff, 13);
        for k in 0..((w0 >> 1) & 3) as usize {
            let e = i.w[2 + k];
            for s in [0, 8, 16, 24] {
                a.v(e >> s & 0xff, 1);
            }
        }
        a.v(vdata, 5);
        return;
    };
    for k in 0..layout.len() {
        a.v(img.addr_vgpr(k), 1);
    }
    match img.kind {
        ImageKind::Store { .. } | ImageKind::Atomic(_) => a.v(vdata, img.data_dwords()),
        _ if img.d16 => a.v(vdata, img.result_dwords()),
        _ => a.vw(vdata, img.result_dwords()),
    }
}

/// Must-facts over the set C of lanes with an ordinary (non-spill) value in a bank.
/// `clean` records SGPR pairs M with M ⊆ C. `aliases` records pairs equal to EXEC,
/// so a full vector write can mark both EXEC and its saved copies clean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SpillClean {
    clean: u64,
    aliases: u64,
}

impl SpillClean {
    const EXEC: u64 = 1 << 63;

    fn pair(r: u32) -> u64 {
        if r % 2 == 0 && (r <= 104 || matches!(r, 106 | 126)) {
            1 << (r / 2)
        } else {
            0
        }
    }

    pub(crate) fn exec_is_clean(self) -> bool {
        self.clean & Self::EXEC != 0
    }

    pub(crate) fn join(&mut self, other: Self, all_clean: bool, other_all_clean: bool) {
        let a = if all_clean { u64::MAX } else { self.clean };
        let b = if other_all_clean { u64::MAX } else { other.clean };
        self.clean = a & b;
        self.aliases &= other.aliases;
    }

    pub(crate) fn on_spill_write(&mut self) {
        self.clean = 0;
    }

    pub(crate) fn on_inst(&mut self, i: &Inst, full_bank_write: bool) {
        let Some(a) = access(i) else {
            *self = Self::default();
            return;
        };
        if full_bank_write {
            self.clean |= Self::EXEC | self.aliases;
        }
        let exec = Self::EXEC;
        // Unlike Access::swrite, invalidation needs a *may* write set. Include
        // conditional scalar destinations, and forget all mask facts for
        // scalar-memory instructions other than modeled loads.
        let mut writes = a.swrite;
        match i.enc {
            Enc::SOP1 | Enc::SOP2 | Enc::SOPK => {
                writes |= 1u128 << i.sdst7();
                if wide(i.name) && i.sdst7() < 127 {
                    writes |= 2u128 << i.sdst7();
                }
            }
            Enc::SMEM if !matches!((i.w[0] >> 18) & 255, 0..=4 | 8..=12) => {
                *self = Self::default();
                return;
            }
            _ => {}
        }
        let mut dirtied = 0;
        while writes != 0 {
            let r = writes.trailing_zeros();
            dirtied |= Self::pair(r & !1);
            writes &= writes - 1;
        }
        let pre = *self;
        self.clean &= !dirtied;
        self.aliases &= !dirtied;
        if dirtied & exec != 0 {
            self.aliases = 0;
        }

        let lo = Self::pair(i.w[0] & 255);
        let hi = Self::pair((i.w[0] >> 8) & 255);
        let dst = Self::pair(i.sdst7());
        let known = |mask| pre.clean & mask != 0;
        let mut mark = |reg, proven| {
            if proven { self.clean |= reg; }
        };
        match i.name {
            "s_mov_b64" => {
                mark(dst, known(lo));
                if dst == exec {
                    self.aliases = if lo == exec || pre.aliases & lo != 0 {
                        pre.aliases
                    } else {
                        lo
                    };
                } else if lo == exec || pre.aliases & lo != 0 {
                    self.aliases |= dst;
                }
            }
            "s_and_b64" => mark(dst, known(lo) || known(hi)),
            "s_or_b64" | "s_xor_b64" => mark(dst, known(lo) && known(hi)),
            "s_andn2_b64" => mark(dst, known(lo)),
            "s_and_saveexec_b64" if dst != 0 && dst != exec => {
                mark(dst, known(exec));
                // SAVEEXEC also defines dst; do not rely on the source's
                // clean fact when it aliases that destination.
                mark(exec, (lo != dst && known(lo)) || known(exec));
            }
            "s_andn1_saveexec_b64" if dst != 0 && dst != exec => {
                mark(dst, known(exec));
                mark(exec, known(exec));
            }
            n if n.starts_with("v_cmpx_") => mark(exec, known(exec)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn one(words: &[u32]) -> Inst {
        let b: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).chain(0xbf81_0000u32.to_le_bytes()).collect();
        decode_program_general(&b).unwrap().ins[0]
    }

    #[test]
    fn addtid_uses_one_data_word_and_no_address_vgpr() {
        let store = access(&one(&[0xdac0_0280, 0x0000_2a00])).unwrap();
        let load = access(&one(&[0xdac4_0700, 0x0100_0000])).unwrap();
        for r in 0..256 {
            assert_eq!(store.reads_v(r), r == 42);
            assert!(!store.writes_v(r) && !load.reads_v(r));
            assert_eq!(load.writes_v(r), r == 1);
        }
        for r in [124, 126, 127] {
            assert!(store.reads_s(r) && load.reads_s(r));
        }
    }

    #[test]
    fn mimg_footprint_is_the_decoded_address_and_data_run_only() {
        // retail PS_copyDepth 0x54: image_sample_a (2D array: x, y, slice) vaddr v5, vdata v0. Ancillary v2 and v4
        // are not operands.
        let a = access(&one(&[0xf080_0129, 0x0040_0005])).unwrap();
        assert!(a.reads_v(5) && a.reads_v(6) && a.reads_v(7) && !a.reads_v(2) && !a.reads_v(4) && !a.reads_v(8));
        assert!(a.writes_v(0) && !a.writes_v(1));
        // retail Scaleform PS 103 0x74: image_load 2D array (x, y, slice) vaddr v9, vdata v13 (dmask 1). It must not read v15, the live
        // P1 accumulator of the VINTRP pair at 0x6c/0x98.
        let l = access(&one(&[0xf000_0128, 0x0002_0d09])).unwrap();
        assert!(l.reads_v(9) && l.reads_v(10) && l.reads_v(11) && !l.reads_v(12) && !l.reads_v(15));
        assert!(l.writes_v(13) && !l.writes_v(15));
        // Scaleform PS 103 0x84: image_sample_a 2D vaddr v2, vdata v2, dmask 0xf.
        let m = access(&one(&[0xf080_0f09, 0x0004_0202])).unwrap();
        assert!(m.reads_v(2) && m.reads_v(3) && !m.reads_v(4) && !m.reads_v(8) && !m.reads_v(15));
        assert!(m.writes_v(2) && m.writes_v(5) && !m.writes_v(6));
    }

    #[test]
    fn sdwa_half_conversion_only_kills_the_full_dword_in_pad_form() {
        let convert = |word| access(&one(&[0x7e1e_14f9, word])).unwrap();
        let a = convert(0x0006_0609);
        assert!(a.reads_v(9) && !a.reads_v(15) && a.writes_v(15));
        let alias = convert(0x0006_060f);
        assert!(alias.reads_v(15) && alias.writes_v(15));
        for word in [0x0006_1409, 0x0006_1509] {
            let a = convert(word);
            assert!(a.reads_v(15) && !a.writes_v(15));
        }
    }

    #[test]
    fn sdwa_dword_write_is_a_full_definition() {
        // v_mul_f32 v2, s8, s1 (SDWA dword selects, S0 = S1 = 1: both sources are SGPRs)
        let i = one(&[0x1004_02f9, 0x8686_0608]);
        let a = access(&i).unwrap();
        assert!(a.writes_v(2) && !a.reads_v(2) && a.reads_s(8) && a.reads_s(1) && !a.reads_v(8));
    }

    #[test]
    fn mac_reads_its_destination_and_cndmask_reads_vcc() {
        let mac = access(&one(&[0x3e22_0e1d])).unwrap(); // v_mac_f32 v17, s29, v7
        assert!(mac.reads_v(17) && mac.reads_s(29) && !mac.writes_v(17));
        let sel = access(&one(&[0x020a_0d05])).unwrap(); // v_cndmask_b32 v5, v5, v6
        assert!(sel.reads_s(106) && sel.reads_s(107) && sel.writes_v(5));
    }

    #[test]
    fn vop3_shift_reads_one_count_and_the_full_mask() {
        let a = access(&one(&[0xd700_000f, 0x0000_d500])).unwrap();
        assert!(a.reads_v(0) && !a.reads_v(1) && a.reads_s(106) && a.reads_s(107));
        assert!(a.writes_v(15) && a.writes_v(16) && !a.writes_v(17));
    }

    #[test]
    fn vop3_mac_reads_the_tied_accumulator_not_s0() {
        let src0 = 256 + 2;
        let src1 = 256 + 3;
        let a = access(&one(&[0xd51f_0007, src0 | (src1 << 9) | (1 << 30)])).unwrap();
        assert!(a.reads_v(2) && a.reads_v(3) && a.reads_v(7));
        assert!(!a.reads_s(0)); // zero in unused SRC2 is not SGPR s0
    }

    #[test]
    fn vintrp_reads_barycentrics_and_p2_accumulator_but_mov_uses_a_selector() {
        let w = 0xc800_0000 | (7 << 18) | (3 << 10);
        let p1 = access(&one(&[w | 4])).unwrap();
        let p2 = access(&one(&[w | (1 << 16) | 5])).unwrap();
        let mov = access(&one(&[w | (2 << 16) | 2])).unwrap();
        assert!(p1.reads_v(4) && !p1.reads_v(7));
        assert!(p2.reads_v(5) && p2.reads_v(7));
        assert_eq!(mov.vread, [0; 2]);
        for a in [p1, p2, mov] {
            assert!(
                a.writes_v(7) && a.reads_s(crate::decode::M0) && a.reads_s(126) && a.reads_s(127)
            );
            assert_eq!(a.swrite, 0);
        }
    }

    #[test]
    fn spill_clean_survives_a_restore_but_not_mask_clobber() {
        let mut m = SpillClean::default();
        let snapshot = one(&[0xbe84_047e]); // s_mov_b64 s[4:5], exec
        let restore = one(&[0xbefe_0404]);
        let unrelated_exec = one(&[0xbefe_0406]);
        let vec_write = one(&[0x060a_4cf0]);

        m.on_spill_write();
        m.on_inst(&snapshot, false);
        m.on_inst(&vec_write, true);
        m.on_inst(&unrelated_exec, false);
        assert!(!m.exec_is_clean());
        m.on_inst(&restore, false);
        assert!(m.exec_is_clean());

        m.on_inst(&one(&[0xbe85_0380]), false); // s_mov_b32 s5, 0
        m.on_inst(&restore, false);
        assert!(!m.exec_is_clean());
    }

    #[test]
    fn smem_load_defines_its_run() {
        // s_load_dwordx8 s[0:7], s[10:11], 0x0
        let a = access(&one(&[0xf40c_0005, 0xfa00_0000])).unwrap();
        assert!(a.reads_s(10) && a.reads_s(11) && (0..8).all(|r| a.writes_s(r)) && !a.writes_s(8));
    }

    /// r388 follow-up 7: `narrow_result` classifies by the destination type (first trailing type token).
    #[test]
    fn narrow_result_follows_the_destination_type() {
        // full-dword results of 16-bit-source / mixed-type names (were narrow by their source suffix)
        for n in ["v_cvt_f32_f16", "v_cvt_i32_i16", "v_cvt_u32_u16", "v_mad_u32_u16", "v_mad_i32_i16", "v_dot2_f32_f16",
            "v_dot2_i32_i16", "v_dot2_u32_u16", "v_mul_u32_u24", "v_cvt_f32_u32", "v_add_f32"]
        {
            assert!(!narrow_result(n), "{n}");
        }
        // 16-bit destinations stay narrow, incl. the f32-source conversion
        for n in ["v_cvt_f16_f32", "v_cvt_u16_f16", "v_add_f16", "v_add_nc_u16", "v_lshrrev_b16", "v_fma_f16", "v_sqrt_f16",
            "v_cvt_f16_u16", "v_med3_f16"]
        {
            assert!(narrow_result(n), "{n}");
        }
        // unchanged rules: full-dword packing conversions; packed / mix forms
        for n in PACK_FULL_WRITE {
            assert!(!narrow_result(n), "{n}");
        }
        for n in ["v_pk_add_f16", "v_pk_mul_lo_u16", "v_mad_mixlo_f16", "v_mad_mixhi_f16", "v_pack_b32_f16"] {
            assert!(narrow_result(n), "{n}");
        }
        assert_eq!(dst_type("v_cvt_f32_f16"), Some("f32"));
        assert_eq!(dst_type("v_cvt_f16_f32"), Some("f16"));
        assert_eq!(dst_type("v_readlane_b32"), Some("b32"));
        assert_eq!(dst_type("v_nop"), None);
    }
}
