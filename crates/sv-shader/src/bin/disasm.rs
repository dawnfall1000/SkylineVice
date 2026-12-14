//! Dev tool (r38-e1): operand-level listing of a raw RDNA2 code blob (no GPU, no title). `disasm <code.bin>`.
//! Prints `pc name operands` for SALU/VALU/SMEM and the scalar/vector register access of everything else.
use sv_shader::decode::{Enc, Inst, Src, decode_program_general, src9};

fn s(raw: u32, lit: Option<u32>) -> String {
    match src9(raw, lit) {
        Ok(Src::S(106)) => "vcc_lo".into(),
        Ok(Src::S(107)) => "vcc_hi".into(),
        Ok(Src::S(124)) => "m0".into(),
        Ok(Src::S(126)) => "exec_lo".into(),
        Ok(Src::S(127)) => "exec_hi".into(),
        Ok(Src::S(r)) => format!("s{r}"),
        Ok(Src::V(r)) => format!("v{r}"),
        Ok(Src::K(k, _)) if raw == 255 => format!("{k:#x}"),
        Ok(Src::K(k, _)) => match raw {
            128..=208 => format!("{}", k as i32),
            _ => format!("{}", f32::from_bits(k)),
        },
        Ok(Src::Scc) => "scc".into(),
        Ok(Src::Vccz) => "vccz".into(),
        Ok(Src::Execz) => "execz".into(),
        Ok(Src::Null) => "null".into(),
        Err(_) => format!("?{raw}"),
    }
}

/// Source 0 / VSRC1 of a DPP or SDWA form. r388: SDWA (tag 249) S0 (bit 23) / S1 (bit 31) select an SGPR (or
/// constant) source instead of a VGPR; `regs::access` already decodes them this way.
fn sdwa_src(i: &Inst, k: usize) -> String {
    let w1 = i.w[1];
    let sdwa = i.dpp_sdwa().is_some_and(|(t, _)| t == 249);
    let (raw, scalar) = if k == 0 { (w1 & 0xff, sdwa && (w1 >> 23) & 1 == 1) } else { ((i.w[0] >> 9) & 0xff, sdwa && (w1 >> 31) & 1 == 1) };
    if scalar { s(raw, None) } else { format!("v{raw}") }
}

fn compare_dst(i: &Inst) -> String {
    // Match regs::access. CMPX writes EXEC even with an explicit SDWA destination.
    if i.name.starts_with("v_cmpx") {
        return "exec".into();
    }
    let raw = match (i.enc, i.dpp_sdwa()) {
        (Enc::VOP3, _) => i.w[0] & 0xff,
        (Enc::VOPC, Some((249, control))) if control & (1 << 15) != 0 => (control >> 8) & 0x7f,
        _ => 106,
    };
    if raw == 106 { "vcc".into() } else { s(raw, None) }
}

fn modifiers(i: &Inst) -> String {
    match i.dpp_sdwa() {
        Some((249, control)) => {
            let sel = |shift: u32| {
                ["byte0", "byte1", "byte2", "byte3", "word0", "word1", "dword", "reserved"]
                    [((control >> shift) & 7) as usize]
            };
            let mut out = format!(" sdwa:{control:08x} src0_sel:{}", sel(16));
            if i.enc != Enc::VOP1 {
                out.push_str(&format!(" src1_sel:{}", sel(24)));
            }
            if i.enc != Enc::VOPC {
                out.push_str(&format!(" dst_sel:{}", sel(8)));
            }
            out
        }
        Some((tag, control)) => format!(" dpp{tag}:{control:08x}"),
        None => String::new(),
    }
}

fn ops(i: &Inst) -> String {
    let w0 = i.w[0];
    let lit = i.lit();
    match i.enc {
        Enc::SOP1 => format!("{}, {}", s((w0 >> 16) & 0x7f, None), s(w0 & 0xff, lit)),
        Enc::SOP2 => format!("{}, {}, {}", s((w0 >> 16) & 0x7f, None), s(w0 & 0xff, lit), s((w0 >> 8) & 0xff, lit)),
        Enc::SOPC => format!("{}, {}", s(w0 & 0xff, lit), s((w0 >> 8) & 0xff, lit)),
        Enc::SOPK => format!("{}, {:#x}", s((w0 >> 16) & 0x7f, None), w0 & 0xffff),
        Enc::SOPP => {
            if i.name.contains("branch") {
                format!("-> {:#x}", i.branch_target())
            } else {
                format!("{:#x}", w0 & 0xffff)
            }
        }
        Enc::SMEM => format!("s{}, s[{}], off {:#x} soff {}", (w0 >> 6) & 0x7f, (w0 & 0x3f) * 2, i.w[1] & 0x1f_ffff, i.w[1] >> 25),
        Enc::VOP1 => {
            let d = modifiers(i);
            let src = if i.dpp_sdwa().is_some() { sdwa_src(i, 0) } else { s(w0 & 0x1ff, lit) };
            if i.name == "v_readfirstlane_b32" {
                format!("s{}, {src}{d}", (w0 >> 17) & 0xff)
            } else {
                format!("v{}, {src}{d}", (w0 >> 17) & 0xff)
            }
        }
        Enc::VOP2 => {
            let d = modifiers(i);
            let src = if i.dpp_sdwa().is_some() { sdwa_src(i, 0) } else { s(w0 & 0x1ff, lit) };
            let k = if matches!(i.op, 0x20 | 0x21 | 0x2c | 0x2d) { format!(", {:#x}", i.w[i.nw as usize - 1]) } else { String::new() };
            format!("v{}, {src}, {}{k}{d}", (w0 >> 17) & 0xff, sdwa_src(i, 1))
        }
        Enc::VOPC => {
            let src = if i.dpp_sdwa().is_some() { sdwa_src(i, 0) } else { s(w0 & 0x1ff, lit) };
            format!("{}, {src}, {}{}", compare_dst(i), sdwa_src(i, 1), modifiers(i))
        }
        Enc::VOP3 | Enc::VOP3P => {
            let n = (0..3).map(|k| {
                let neg = (i.w[1] >> (29 + k)) & 1 == 1;
                let abs = i.enc == Enc::VOP3 && (w0 >> (8 + k)) & 1 == 1;
                let x = s(i.vop3_src_raw(k), lit);
                let x = if abs { format!("|{x}|") } else { x };
                if neg { format!("-{x}") } else { x }
            });
            let srcs: Vec<String> = n.collect();
            let vop3b = matches!(i.name, "v_add_co_u32" | "v_sub_co_u32" | "v_subrev_co_u32" | "v_addc_co_u32" | "v_subb_co_u32" | "v_subbrev_co_u32" | "v_div_scale_f32" | "v_div_scale_f64" | "v_mad_u64_u32" | "v_mad_i64_i32");
            let dst = if i.enc == Enc::VOP3 && i.op < 0x100 {
                compare_dst(i)
            } else if matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32") {
                s(w0 & 0xff, None)
            } else {
                format!("v{}", w0 & 0xff)
            };
            let sd = if vop3b { format!(" sdst {}", s((w0 >> 8) & 0x7f, None)) } else { String::new() };
            let clamp = if i.enc == Enc::VOP3 && w0 >> 15 & 1 == 1 { " clamp" } else { "" };
            let omod = if i.enc == Enc::VOP3 && i.w[1] >> 27 & 3 != 0 { format!(" omod{}", i.w[1] >> 27 & 3) } else { String::new() };
            format!("{dst}, {}{sd}{clamp}{omod}", srcs.join(", "))
        }
        _ => {
            let w: Vec<String> = i.w[..i.nw as usize].iter().map(|w| format!("{w:08x}")).collect();
            w.join(" ")
        }
    }
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: disasm <code.bin>"))?;
    let bytes = std::fs::read(&path)?;
    // r47-n1: extracted `*.sga` blobs carry the code after their header
    let code = if path.ends_with(".sga") { sv_shader::harness::sga::Sga::parse(&bytes)?.code.to_vec() } else { bytes };
    let p = decode_program_general(&code)?;
    for (k, i) in p.ins.iter().enumerate() {
        let acc = sv_shader::regs::access(i).map(|a| {
            let regs = |m: u128| (0..128).filter(|r| m >> r & 1 == 1).map(|r| r.to_string()).collect::<Vec<_>>().join(",");
            if matches!(i.enc, Enc::MIMG | Enc::MUBUF | Enc::MTBUF | Enc::DS | Enc::EXP | Enc::FLAT | Enc::VINTRP) {
                format!("   ; sr[{}] sw[{}]", regs(a.sread), regs(a.swrite))
            } else {
                String::new()
            }
        });
        println!("{k:4} {:05x} {:<24} {}{}", i.pc, i.name, ops(i), acc.unwrap_or_default());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(body: u32, control: u32) -> String {
        let code: Vec<_> = [body, control, 0xbf81_0000].into_iter().flat_map(u32::to_le_bytes).collect();
        let program = decode_program_general(&code).unwrap();
        let i = &program.ins[0];
        format!("{} {}", i.name, ops(i))
    }

    #[test]
    fn sdwa_compare_uses_authored_mask_unless_cmpx() {
        let line = listing(0x7d8a_08f9, 0x0686_966a);
        assert_eq!(line, "v_cmp_ne_u32 s22, vcc_lo, v4 sdwa:0686966a src0_sel:dword src1_sel:dword");
        assert!(listing(0x7d8a_08f9, 0x0686_166a).starts_with("v_cmp_ne_u32 vcc,"));
        assert!(listing(0x7daa_08f9, 0x0686_966a).starts_with("v_cmpx_ne_u32 exec,"));
    }

    #[test]
    fn sdwa_mov_extracts_byte_three_from_v3() {
        assert_eq!(listing(0x7e00_02f9, 0x0003_0603),
            "v_mov_b32 v0, v3 sdwa:00030603 src0_sel:byte3 dst_sel:dword");
    }
}
