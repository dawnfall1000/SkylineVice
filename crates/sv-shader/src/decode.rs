//! Strict RDNA2 (gfx10.3, PS5) instruction decoder for the SR (`sr_tracing` / `sr_denoising`) programs.
//!
//! Encodings and field positions follow the AMD RDNA 2 ISA reference. The (encoding, opcode) -> mnemonic table
//! `optab.inc` was produced from the 108,973 instructions of the 71 SR compute programs and the 8 tiled-upscale
//! pixel programs as decoded by the pinned AnyPS5 decoder; `decode_program` is validated against that decode
//! (word counts and mnemonics) by `test_ps5_rt_sr_lower.py`. Any (encoding, opcode) pair outside the table is
//! refused, never guessed.
use anyhow::{Context, Result, bail, ensure};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Enc {
    SOP1,
    SOP2,
    SOPK,
    SOPC,
    SOPP,
    SMEM,
    VOP1,
    VOP2,
    VOP3,
    VOP3P,
    VOPC,
    DS,
    MUBUF,
    MTBUF,
    MIMG,
    FLAT,
    EXP,
    /// Pixel-shader parameter interpolation (`v_interp_p1/p2/mov_f32`). Not in the SR table: the SR decoder stops
    /// at such a word exactly as before (its mnemonic lookup fails).
    VINTRP,
}

pub const OPTAB: &[(Enc, u16, &str)] = include!("optab.inc");

pub fn mnemonic(enc: Enc, op: u16) -> Option<&'static str> {
    OPTAB
        .iter()
        .find(|e| e.0 == enc && e.1 == op)
        .map(|e| e.2)
}

/// Rows beyond the SR table, used only by the general decoder (`decode_program_general`). Generated from the
/// independent pinned-AnyPS5 decode of the menu-path inventory (r31 x2) plus documented RDNA2 VINTRP rows; never
/// guessed. `optab_conflicts()` must be empty (checked by the general decoder on first use).
pub const OPTAB_EXT: &[(Enc, u16, &str)] = include!("optab_ext.inc");

/// SR table first, then the extension table.
pub fn mnemonic_general(enc: Enc, op: u16) -> Option<&'static str> {
    mnemonic(enc, op).or_else(|| OPTAB_EXT.iter().find(|e| e.0 == enc && e.1 == op).map(|e| e.2))
}

/// Extension rows that disagree with the SR table or with each other on an (encoding, opcode) pair.
pub fn optab_conflicts() -> Vec<(Enc, u16, &'static str, &'static str)> {
    let mut out = vec![];
    for (k, e) in OPTAB_EXT.iter().enumerate() {
        let prior = mnemonic(e.0, e.1).or_else(|| OPTAB_EXT[..k].iter().find(|x| x.0 == e.0 && x.1 == e.1).map(|x| x.2));
        if let Some(p) = prior {
            if p != e.2 {
                out.push((e.0, e.1, p, e.2));
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct Inst {
    /// Byte offset in the program.
    pub pc: u32,
    pub enc: Enc,
    pub op: u16,
    pub name: &'static str,
    /// Raw dwords (extra dwords: literal, NSA addresses, DPP/SDWA control).
    pub w: [u32; 5],
    pub nw: u8,
}

pub const SGPR_NULL: u32 = 125;
pub const M0: u32 = 124;

impl Inst {
    pub fn lit(&self) -> Option<u32> {
        // Literal constant follows the instruction body (VOP3 carries it as the third dword).
        let body = match self.enc {
            Enc::VOP3 | Enc::VOP3P => 2,
            _ => 1,
        };
        (self.nw as usize > body && self.has_literal_flag()).then(|| self.w[body])
    }
    fn has_literal_flag(&self) -> bool {
        match self.enc {
            Enc::SOP1 => self.w[0] & 0xff == 255,
            Enc::SOPC | Enc::SOP2 => self.w[0] & 0xff == 255 || (self.w[0] >> 8) & 0xff == 255,
            Enc::SOPK => true,
            Enc::VOP1 | Enc::VOPC => self.w[0] & 0x1ff == 255,
            Enc::VOP2 => self.w[0] & 0x1ff == 255 || vop2_mandatory_literal(u32::from(self.op)),
            Enc::VOP3 | Enc::VOP3P => (0..3).any(|k| self.vop3_src_raw(k) == 255),
            _ => false,
        }
    }
    /// DPP / SDWA / DPP8 control word following a VOP1/VOP2/VOPC body.
    pub fn dpp_sdwa(&self) -> Option<(u32, u32)> {
        match self.enc {
            Enc::VOP1 | Enc::VOP2 | Enc::VOPC => {
                let s = self.w[0] & 0x1ff;
                matches!(s, 249 | 250 | 233 | 234).then(|| (s, self.w[1]))
            }
            _ => None,
        }
    }
    pub fn vop3_src_raw(&self, k: usize) -> u32 {
        (self.w[1] >> (9 * k)) & 0x1ff
    }
    pub fn sdst7(&self) -> u32 {
        (self.w[0] >> 16) & 0x7f
    }
    pub fn simm16(&self) -> u32 {
        self.w[0] & 0xffff
    }
    /// Branch target (byte pc) of a SOPP branch.
    pub fn branch_target(&self) -> u32 {
        (self.pc as i64 + 4 + 4 * i64::from(self.w[0] as u16 as i16)) as u32
    }
}

/// VOP2 opcodes whose literal K follows the body unconditionally (gfx1013 forms "mandatory literal" rows):
/// `v_madmk_f32` 0x20, `v_madak_f32` 0x21, `v_fmamk_f32` 0x2c, `v_fmaak_f32` 0x2d, `v_fmamk_f16` 0x37,
/// `v_fmaak_f16` 0x38 (r44 k1 adds the two f16 forms so a later table row cannot shift the decode by a dword).
fn vop2_mandatory_literal(op: u32) -> bool {
    matches!(op, 0x20 | 0x21 | 0x2c | 0x2d | 0x37 | 0x38)
}

fn extra_words(w0: u32, w1: u32, enc: Enc, op: u32) -> usize {
    let s0 = w0 & 0x1ff;
    match enc {
        Enc::SOP1 => usize::from(w0 & 0xff == 255),
        Enc::SOPC | Enc::SOP2 => usize::from(w0 & 0xff == 255 || (w0 >> 8) & 0xff == 255),
        Enc::SOPK => usize::from(op == 0x14),
        Enc::VOP1 | Enc::VOPC => usize::from(matches!(s0, 255 | 250 | 249 | 233 | 234)),
        Enc::VOP2 => {
            usize::from(matches!(s0, 255 | 250 | 249 | 233 | 234)) + usize::from(vop2_mandatory_literal(op))
        }
        // For VOP3 interpolation on FP16 parameters, SRC0 is nine bits of
        // attribute selector (including 0x0ff), not a literal operand.
        Enc::VOP3 if matches!(op, 0x342 | 0x35a) => 0,
        Enc::VOP3 | Enc::VOP3P => usize::from((0..3).any(|k| (w1 >> (9 * k)) & 0x1ff == 255)),
        Enc::MIMG => ((w0 >> 1) & 3) as usize,
        _ => 0,
    }
}

/// Classify one instruction: (encoding, opcode field, dwords).
pub fn classify(w: u32, w1: u32) -> Option<(Enc, u32, usize)> {
    let t9 = w >> 23;
    let (enc, op) = if t9 == 0x17d {
        (Enc::SOP1, (w >> 8) & 0xff)
    } else if t9 == 0x17e {
        (Enc::SOPC, (w >> 16) & 0x7f)
    } else if t9 == 0x17f {
        (Enc::SOPP, (w >> 16) & 0x7f)
    } else if w >> 28 == 0xb {
        (Enc::SOPK, (w >> 23) & 0x1f)
    } else if w >> 30 == 2 {
        (Enc::SOP2, (w >> 23) & 0x7f)
    } else if w >> 31 == 0 {
        if w >> 25 == 0x3f {
            (Enc::VOP1, (w >> 9) & 0xff)
        } else if w >> 25 == 0x3e {
            (Enc::VOPC, (w >> 17) & 0xff)
        } else {
            (Enc::VOP2, (w >> 25) & 0x3f)
        }
    } else {
        match w >> 26 {
            0x35 => (Enc::VOP3, (w >> 16) & 0x3ff),
            0x33 => (Enc::VOP3P, (w >> 16) & 0x7f),
            0x3d => (Enc::SMEM, (w >> 18) & 0xff),
            0x38 => (Enc::MUBUF, (w >> 18) & 0x7f),
            0x3a => (Enc::MTBUF, (w >> 16) & 7),
            0x3c => (Enc::MIMG, ((w >> 18) & 0x7f) | ((w & 1) << 7)),
            0x36 => (Enc::DS, (w >> 18) & 0xff),
            0x37 => (Enc::FLAT, (w >> 18) & 0x7f),
            0x3e => (Enc::EXP, 0),
            0x32 => (Enc::VINTRP, (w >> 16) & 3),
            _ => return None,
        }
    };
    let base = match enc {
        Enc::SMEM | Enc::MUBUF | Enc::MTBUF | Enc::MIMG | Enc::DS | Enc::FLAT | Enc::EXP | Enc::VOP3 | Enc::VOP3P => 2,
        _ => 1,
    };
    Some((enc, op, base + extra_words(w, w1, enc, op)))
}

/// Resolved scalar/vector source operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// SGPR index 0..=127 (106/107 vcc, 124 m0, 126/127 exec).
    S(u32),
    /// 32-bit constant (inline or literal). `hi` is the upper half when used in a 64-bit operand.
    K(u32, u32),
    Scc,
    Vccz,
    Execz,
    V(u32),
    Null,
}

/// Decode a 9-bit source field (8-bit SALU fields are passed as is: bit 8 clear). `lit` is the literal dword.
pub fn src9(raw: u32, lit: Option<u32>) -> Result<Src> {
    Ok(match raw {
        0..=105 | 106 | 107 | 124 | 126 | 127 => Src::S(raw),
        125 => Src::Null,
        128..=192 => Src::K(raw - 128, 0),
        193..=208 => {
            let v = (-(raw as i32 - 192)) as u32;
            Src::K(v, u32::MAX)
        }
        240 => Src::K(0.5f32.to_bits(), 0),
        241 => Src::K((-0.5f32).to_bits(), 0),
        242 => Src::K(1.0f32.to_bits(), 0),
        243 => Src::K((-1.0f32).to_bits(), 0),
        244 => Src::K(2.0f32.to_bits(), 0),
        245 => Src::K((-2.0f32).to_bits(), 0),
        246 => Src::K(4.0f32.to_bits(), 0),
        247 => Src::K((-4.0f32).to_bits(), 0),
        248 => Src::K(0x3e22_f983, 0),
        251 => Src::Vccz,
        252 => Src::Execz,
        253 => Src::Scc,
        255 => {
            let l = lit.context("literal operand without literal dword")?;
            Src::K(l, if l >> 31 != 0 { u32::MAX } else { 0 })
        }
        256..=511 => Src::V(raw - 256),
        _ => bail!("unsupported operand encoding {raw}"),
    })
}

pub struct Program {
    pub ins: Vec<Inst>,
    /// Byte length of the decoded code (up to and including the last reachable instruction; the
    /// linker-data trailer after the final `s_endpgm`/`s_branch` is not code).
    pub code_len: u32,
    /// Why the linear sweep stopped before the end of the code (None when every dword decoded). Reachable code
    /// running into this point is reported with it (r44 k1), so a table gap is never mistaken for a CFG property.
    pub stop: Option<DecodeStop>,
}

/// First dword the linear sweep could not decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeStop {
    pub pc: u32,
    pub word: u32,
    /// (encoding, opcode) of an unknown table entry; None when no encoding matches or the instruction is truncated.
    pub op: Option<(Enc, u16)>,
    pub truncated: bool,
}

impl std::fmt::Display for DecodeStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.op {
            _ if self.truncated => write!(f, "decode stopped at {:#x}: instruction {:08x} runs past the code", self.pc, self.word),
            Some((e, op)) => write!(f, "decode stopped at {:#x}: {e:?} opcode {op:#x} ({:08x}) is not in the table", self.pc, self.word),
            None => write!(f, "decode stopped at {:#x}: {:08x} is not an instruction encoding", self.pc, self.word),
        }
    }
}

impl Program {
    /// Suffix for a reachability error at `pc_past` (a branch target or fall-through at or after the span end).
    pub fn stop_note(&self, pc_past: u32) -> String {
        match self.stop {
            Some(s) if pc_past >= s.pc => format!(" ({s})"),
            _ => String::new(),
        }
    }

    pub fn index_of(&self, pc: u32) -> Option<usize> {
        self.ins.binary_search_by_key(&pc, |i| i.pc).ok()
    }
}

/// `s_nop 0`.
pub const S_NOP_0: u32 = 0xbf80_0000;

/// `s_cbranch_cdbgsys` / `_cdbguser` / `_cdbgsys_or_user` / `_cdbgsys_and_user` (SOPP 0x17..=0x1a): branch when
/// the wave STATUS COND_DBG_SYS / COND_DBG_USER bits are set. Those bits are written only by a host debugger
/// through the SQ command interface; no shader instruction sets them. With no debugger attached (retail and the
/// native runtime) the branch is never taken (AnyPS5 execution test ScalarProgramFlow `cdbg_not_taken`). Title use
/// (r44 k1): 62 stages `s_cbranch_cdbgsys` before an `exp` into a debug block (e.g. MSNC_VS_TransformUnlit 0x184 ->
/// 0x6a0), 32 stages `s_cbranch_cdbgsys_or_user` at pc 0x8 of the bvh8 ray-tracing programs.
pub fn is_cdbg_branch(name: &str) -> bool {
    name.starts_with("s_cbranch_cdbg")
}

/// Strictly decode `code`: linear sweep from pc 0, stopping at the first dword that is not an instruction of the
/// table (the SR programs end with a trailer of padding/linker data after the last `s_endpgm`). Every
/// instruction before that point must decode; the stop pc must come after the last `s_endpgm` and after every
/// branch target (checked by `check_reach`).
pub fn decode_program(code: &[u8]) -> Result<Program> {
    decode_with(code, mnemonic, false)
}

/// `decode_program` over the SR table plus `OPTAB_EXT` (the general transformer's decoder).
pub fn decode_program_general(code: &[u8]) -> Result<Program> {
    let bad = optab_conflicts();
    ensure!(bad.is_empty(), "optab_ext.inc conflicts with the SR table: {bad:?}");
    decode_with(code, mnemonic_general, true)
}

fn decode_with(code: &[u8], mnemonic: fn(Enc, u16) -> Option<&'static str>, general: bool) -> Result<Program> {
    ensure!(code.len() % 4 == 0, "code length");
    let words: Vec<u32> = code
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    let mut ins = Vec::new();
    let mut at = 0usize;
    let mut last_end = 0usize;
    let mut stop = None;
    while at < words.len() {
        let w0 = words[at];
        let w1 = words.get(at + 1).copied().unwrap_or(0);
        let here = DecodeStop { pc: (at * 4) as u32, word: w0, op: None, truncated: false };
        let Some((enc, mut op, nw)) = classify(w0, w1) else {
            stop = Some(here);
            break;
        };
        if general {
            match enc {
                Enc::MUBUF => op = (w0 >> 18) & 0xff,
                Enc::MTBUF => op |= ((w1 >> 21) & 1) << 3,
                _ => {}
            }
        }
        let Some(mut name) = mnemonic(enc, op as u16) else {
            stop = Some(DecodeStop { op: Some((enc, op as u16)), ..here });
            break;
        };
        if at + nw > words.len() {
            stop = Some(DecodeStop { truncated: true, ..here });
            break;
        }
        let mut w = [0u32; 5];
        w[..nw.min(5)].copy_from_slice(&words[at..at + nw.min(5)]);
        if general && enc == Enc::SOPP && is_cdbg_branch(name) {
            // r44 k1: see `is_cdbg_branch`. The branch is exactly a no-op on this runtime; it is lowered as
            // `s_nop 0` so every consumer (CFG, EXEC planner, reflection, interpreters) agrees on the edge.
            name = "s_nop";
            w[0] = S_NOP_0;
        }
        ins.push(Inst {
            pc: (at * 4) as u32,
            enc,
            op: op as u16,
            name,
            w,
            nw: nw as u8,
        });
        at += nw;
        if name == "s_endpgm" {
            last_end = at;
        }
    }
    let _ = last_end;
    Ok(Program {
        code_len: (at * 4) as u32,
        ins,
        stop,
    })
}

/// Reachability check on the decoded program: the linker-data trailer must start after the last reachable
/// instruction, i.e. every branch target is an instruction boundary inside the decoded span, and the decoded span's
/// final reachable instruction is `s_endpgm` or an unconditional `s_branch`.
pub fn check_reach(p: &Program) -> Result<u32> {
    let mut seen = vec![false; p.ins.len()];
    let mut work = vec![0usize];
    let mut last = 0usize;
    while let Some(i) = work.pop() {
        if i >= p.ins.len() || seen[i] {
            continue;
        }
        seen[i] = true;
        last = last.max(i);
        let x = &p.ins[i];
        if matches!(x.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64" | "s_rfe_b64") {
            bail!("unresolved PC transfer {} at {:#x}", x.name, x.pc);
        }
        if x.enc == Enc::SOPP {
            match x.name {
                "s_endpgm" => continue,
                "s_branch" => {
                    let t = p
                        .index_of(x.branch_target())
                        .with_context(|| format!("branch target {:#x} at {:#x}", x.branch_target(), x.pc))?;
                    work.push(t);
                    continue;
                }
                n if n.starts_with("s_cbranch") => {
                    let t = p
                        .index_of(x.branch_target())
                        .with_context(|| format!("branch target {:#x} at {:#x}", x.branch_target(), x.pc))?;
                    work.push(t);
                }
                _ => {}
            }
        }
        work.push(i + 1);
    }
    let end = &p.ins[last];
    ensure!(
        end.name == "s_endpgm" || end.name == "s_branch",
        "reachable code falls off the decoded span at {:#x}",
        end.pc
    );
    Ok(end.pc + 4 * u32::from(end.nw))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classify_basic() {
        // s_endpgm
        let (e, op, n) = classify(0xbf81_0000, 0).unwrap();
        assert_eq!((e, op, n), (Enc::SOPP, 1, 1));
        assert_eq!(mnemonic(e, op as u16), Some("s_endpgm"));
        // v_madak_f32 with literal
        let (e, _, n) = classify(0x4200_0000 | (0x21 << 25) | 0, 0).unwrap_or((Enc::SOPP, 0, 0));
        assert_eq!((e, n), (Enc::VOP2, 2));
        // r44 k1: v_fmaak_f16 (VOP2 0x38) carries its literal
        assert_eq!(classify(0x38 << 25, 0).map(|c| c.2), Some(2));
    }

    fn bytes(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// r44 k1: the general decoder lowers the debugger branches to `s_nop 0` (never taken without a debugger).
    #[test]
    fn cdbg_branch_is_a_nop() {
        // MSNC_VS_TransformUnlit 0x184 shape: s_cbranch_cdbgsys +0x146; s_endpgm
        let p = decode_program_general(&bytes(&[0xbf97_0146, 0xbf81_0000])).unwrap();
        assert_eq!((p.ins[0].name, p.ins[0].w[0]), ("s_nop", S_NOP_0));
        assert!(p.stop.is_none());
    }

    /// r44 k1: a decode stop is recorded and reported by the CFG.
    #[test]
    fn decode_stop_is_reported() {
        // s_cbranch_scc0 +2 (past the stop); 0x00000081 (VOP2 opcode 0: no row); s_endpgm
        let p = decode_program_general(&bytes(&[0xbf84_0002, 0x0000_0081, 0xbf81_0000])).unwrap();
        let s = p.stop.unwrap();
        assert_eq!((s.pc, s.op), (4, Some((Enc::VOP2, 0))));
        let e = crate::cfg::build(&p).err().unwrap().to_string();
        assert!(e.contains("decode stopped at 0x4"), "{e}");
    }

    /// r44 k1: S_SWAPPC_B64 with a null destination is an indirect jump out of the program.
    #[test]
    fn swappc_null_is_refused() {
        // bvh_build_callbacks VertexShaderCallback323232 0x4c: s_swappc_b64 null, s[14:15]; s_code_end
        let p = decode_program_general(&bytes(&[0xbefd_210e, 0xbf9f_0000])).unwrap();
        let e = crate::cfg::build(&p).err().unwrap().to_string();
        assert!(e.contains("indirect jump s_swappc_b64 null, s[14:15]"), "{e}");
    }
}
