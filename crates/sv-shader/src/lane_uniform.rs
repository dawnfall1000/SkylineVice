//! Lane-uniform scalar state at one instruction (r53-g5).
//!
//! Question answered: "is SGPR `r` at instruction `idx` provably the same for every lane of the wave?". The
//! SGPRs of one wave are shared by its lanes, so only a value that VALU / `v_readfirstlane` / `v_readlane` /
//! VCC-EXEC lane masks / lane-derived memory feeds can differ between the lanes' *iterations* of a waterfall
//! loop. A scalar built from the user SGPRs, constants and SALU/SMEM results of such values is one value for the
//! whole wave (and the whole draw: scalar loads read the dispatch-constant tables, the scalar-cache contract
//! already assumed by `sgpr_uniform`). An implicit-LOD sample whose T# index is such a value needs no waterfall:
//! every lane of every quad samples the same descriptor, so the native derivative equals the console texture
//! unit's and the index is dynamically uniform.
//!
//! Same transfer function and merge rule as `sgpr_uniform` (forward must-analysis, anything unproven is
//! lane-derived), differing only in the entry state: every user SGPR is uniform, with no workgroup-id term.
//!
//! First consumer: `terrain_virtual_texture` PS 6100 at `0x318`: `s_buffer_load_dword s106, s[32:35], 0x14c`
//! -> `s_lshl_b32 s106, s106, 5` -> `s_buffer_load_dwordx8 s[0:7], s[16:19], s106`; s[32:35] comes from
//! `s_load_dwordx4 s32, s[4:5]` (user SGPRs). The waterfall loops earlier in the program also write `s106`
//! (`v_readfirstlane_b32 s106`), which is why this must be flow-sensitive.
use crate::api::StageInput;
use crate::cfg::Cfg;
use crate::decode::{Enc, Inst, Program};
use crate::regs;

#[derive(Clone, Copy, PartialEq, Eq)]
struct State {
    sgpr: u128,
    scc: bool,
}

const NEVER_UNIFORM: u128 = (1 << 126) | (1 << 127) | (1 << 124) | (1 << 125);

fn initial(input: &StageInput<'_>) -> State {
    let n = u32::from(input.user_sgprs);
    let mask = if n >= 128 { u128::MAX } else { (1u128 << n) - 1 };
    State { sgpr: mask & !NEVER_UNIFORM, scc: false }
}

fn transfer(i: &Inst, mut st: State, wave32: bool) -> State {
    let Some(a) = regs::access(i) else {
        return State { sgpr: 0, scc: false };
    };
    // SOPP (s_waitcnt, s_nop, branches, s_endpgm ...) defines no SGPR; control flow is the CFG's business.
    if matches!(i.enc, Enc::SOPP) {
        return st;
    }
    let scalar = matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SMEM);
    if !scalar {
        // regs::access conservatively describes a full Wave64 compare.
        // PS5197 3BF0 names s10, leaving USER11 intact for 3C10.
        let writes = if wave32 && i.enc == Enc::VOPC && i.w[0] & 0x1ff == 249
            && i.w[1] & (1 << 15) != 0 && !i.name.starts_with("v_cmpx")
        {
            a.swrite & (1u128 << ((i.w[1] >> 8) & 127))
        } else { a.swrite };
        st.sgpr &= !writes;
        if may_write_vcc(i) {
            st.sgpr &= !((1 << 106) | (1 << 107));
        }
        return st;
    }
    let uniform_in = a.sread & !st.sgpr == 0 && (!a.scc_read || st.scc);
    if matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK) {
        let d = (i.w[0] >> 16) & 0x7f;
        // PS3309 PC270 saves M0 in s10. PS5628 PC364 shifts VCC_LO
        // into s10. Both leave the adjacent USER11 material offset intact.
        // swrite is a lower bound, so rely on it only for known single-word
        // destinations. Keep the pair kill for conditional and unknown forms.
        // SAVEEXEC_B32 also defines EXEC_LO but leaves d+1 alone.
        let single = (i.name == "s_and_saveexec_b32" && a.swrite == ((1u128 << d) | (1u128 << 126)))
            || a.swrite == 1u128 << d && match i.enc {
            Enc::SOP1 => i.name == "s_mov_b32",
            Enc::SOP2 => matches!(i.name,
                "s_lshl_b32" | "s_lshr_b32" | "s_ashr_i32" | "s_bfe_i32" | "s_bfe_u32" | "s_bfm_b32"
                | "s_and_b32" | "s_or_b32" | "s_xor_b32" | "s_andn2_b32" | "s_orn2_b32" | "s_nand_b32" | "s_nor_b32"
                | "s_add_i32" | "s_add_u32" | "s_sub_i32" | "s_sub_u32" | "s_mul_i32" | "s_mul_hi_u32"
                | "s_min_i32" | "s_min_u32" | "s_max_i32" | "s_max_u32"
                | "s_lshl1_add_u32" | "s_lshl2_add_u32" | "s_lshl3_add_u32" | "s_lshl4_add_u32"
                | "s_pack_ll_b32_b16" | "s_pack_lh_b32_b16" | "s_pack_hh_b32_b16"),
            _ => false,
        };
        if !uniform_in && d < 126 && !single {
            st.sgpr &= !(0b11u128 << d);
        }
    }
    st.sgpr &= !a.swrite;
    if uniform_in {
        st.sgpr |= a.swrite & !NEVER_UNIFORM;
    }
    st.sgpr &= !NEVER_UNIFORM;
    if a.scc_write {
        st.scc = uniform_in;
    }
    st
}

/// Vector-class instructions that cannot define VCC implicitly. `regs::access` under-approximates `swrite`, so
/// everything not named here (implicit VOPC, VOP3 with an SDST, carry-out/carry-in VOP2 forms, `v_readlane`, anything
/// unknown) is assumed to clobber VCC.
fn may_write_vcc(i: &Inst) -> bool {
    let n = i.name;
    match i.enc {
        Enc::MIMG | Enc::MUBUF | Enc::MTBUF | Enc::DS | Enc::EXP | Enc::FLAT | Enc::VINTRP | Enc::VOP1 => false,
        Enc::VOP2 => n.contains("_co_") || n.contains("addc") || n.contains("subb") || n.contains("cndmask_b64"),
        // PS2421 at 0xbec names s[34:35] via SDWA.SD. transfer already
        // invalidates the named mask via swrite, including an explicit VCC.
        Enc::VOPC => !(i.w[0] & 0x1ff == 249 && i.w[1] & (1 << 15) != 0),
        // PS5996 keeps the table offset in VCC_LO from 0x644 through 0x744.
        // PS2421 at 0xc14 and PS2438 at 0x528 also write only a VGPR.
        // PS4329/4330 interpolate f16 in both phases while s106 holds the material index.
        Enc::VOP3 => !matches!((i.op, n),
            (0x360, "v_readlane_b32") | (0x361, "v_writelane_b32") | (0x141, "v_mad_f32") | (0x11f, "v_mac_f32") |
            (0x101, "v_cndmask_b32") | (0x342, "v_interp_p1ll_f16") |
            // PS 1-1418 +113C computes a VGPR address while VCC_LO holds the texture index.
            (0x346, "v_lshl_add_u32") | (0x35a, "v_interp_p2_f16")),
        // PS2383 PC 0x2ec..0x2fc uses V_FMA_MIX_F32 between the index
        // shift and the T# fetch. Its sole destination is a VGPR.
        Enc::VOP3P => !matches!((i.op, n), (0x20, "v_fma_f32")),
        _ => true,
    }
}

/// True when SGPR `sgpr` read by instruction `idx` holds one value in every lane of the wave (see module docs).
/// False when unproven, unreachable, or the register is outside `0..126`.
pub(crate) fn sgpr_lane_uniform_at(prog: &Program, cfg: &Cfg, input: &StageInput<'_>, idx: usize, sgpr: u32) -> bool {
    if sgpr >= 126 {
        return false;
    }
    let n = cfg.blocks.len();
    let Some(target) = cfg.blocks.iter().position(|b| b.first <= idx && idx <= b.last) else {
        return false;
    };
    let mut at_in: Vec<Option<State>> = vec![None; n];
    if n == 0 {
        return false;
    }
    at_in[0] = Some(initial(input));
    let mut work = vec![0usize];
    let mut guard = 0usize;
    while let Some(b) = work.pop() {
        guard += 1;
        if guard > 64 * n + 1024 {
            return false;
        }
        let Some(inp) = at_in[b] else { continue };
        let mut out = inp;
        let blk = &cfg.blocks[b];
        for k in blk.first..=blk.last {
            out = transfer(&prog.ins[k], out, input.wave32);
        }
        for &s in &blk.succ {
            let merged = match at_in[s] {
                None => out,
                Some(old) => State { sgpr: old.sgpr & out.sgpr, scc: old.scc && out.scc },
            };
            if at_in[s] != Some(merged) {
                at_in[s] = Some(merged);
                work.push(s);
            }
        }
    }
    let Some(mut st) = at_in[target] else { return false };
    for k in cfg.blocks[target].first..idx {
        st = transfer(&prog.ins[k], st, input.wave32);
    }
    st.sgpr >> sgpr & 1 == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Stage, StageKey};

    // PS5996 reads the index at material offset +4, scales it by 32 and
    // reads the descriptor using VCC_LO. Keep both intervening VOP3 forms.
    fn uniform_texture_offset(before_shift: &[u32], after_shift: &[u32]) -> bool {
        let mut words = vec![
            0xf408_1301u32, 0xfa00_0540, // s_load_dwordx4 s76, s[2], 0x540
            0xf408_1400, 0xfa00_0010, // s_load_dwordx4 s80, s[0], 0x10
            0xbf8c_c07f, // s_waitcnt
            0xf424_0026, 0x1600_0000, // s_buffer_load_dwordx2 s0, s[76], s11
            0xbf8c_c07f,
        ];
        words.extend_from_slice(before_shift);
        words.extend([
            0x8f6a_8501, // s_lshl_b32 vcc_lo, s1, 5
            0xd541_000b, 0x007e_361c, // v_mad_f32
            0xd51f_8021, 0x0002_311b, // v_mac_f32
        ]);
        words.extend_from_slice(after_shift);
        uniform_at_fetch(words)
    }

    fn uniform_at_fetch(mut words: Vec<u32>) -> bool {
        let pc = (words.len() * 4) as u32;
        words.extend([0xf42c_0528, 0xd400_0000, 0xbf81_0000]); // T# fetch, s_endpgm
        let bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let prog = crate::decode::decode_program_general(&bytes).unwrap();
        let cfg = crate::cfg::build(&prog).unwrap();
        let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &bytes);
        input.user_sgprs = 12;
        sgpr_lane_uniform_at(&prog, &cfg, &input, prog.index_of(pc).unwrap(), 106)
    }

    #[test]
    fn ps5628_single_word_shift_preserves_adjacent_material_index() {
        let uniform = |write| uniform_at_fetch(vec![
            0xf408_0901, 0xfa00_0560, // PC084 material s[36:39] from USER[2]
            0xbf8c_c07f,
            write, // PC364, VCC_LO not known uniform
            0xf424_0712, 0x1600_000c, // PCA64 load s[28:29] via s11 + 12
            0xbf8c_c07f,
            0x8f6a_851d, // PCAA8 scale s29 by 32 for the T# lookup
        ]);
        assert!(uniform(0xbe8a_3c0a)); // PS5197 329C saves EXEC_LO into s10
        assert!(!uniform(0xbe8b_3c0a));
        assert!(uniform(0x8f0a_9c6a)); // s_lshl_b32 s10, vcc_lo, 28
        assert!(!uniform(0x8f0b_9c6a)); // writes s11 itself
        assert!(!uniform(0x8f8a_9c6a)); // s_lshl_b64 s[10:11], vcc, 28
        assert!(!uniform(0x850a_9c6a)); // s_cselect_b32 remains conservative
        assert!(!uniform_at_fetch(vec![0x8f0a_9c6a, 0x8f6a_850a])); // s10 itself was killed
    }

    #[test]
    fn single_word_move_preserves_adjacent_user_offset() {
        let shifted = |mov| uniform_at_fetch(vec![mov, 0x8f6a_850b]); // s106 = s11 << 5
        assert!(shifted(0xbe8a_037c)); // s_mov_b32 s10, m0
        assert!(!shifted(0xbe8b_037c)); // s_mov_b32 s11, m0
    }

    #[test]
    fn wave32_sdwa_compare_preserves_only_the_adjacent_word() {
        let bytes: Vec<u8> = [0x7c09_e4f9u32, 0x8686_8a09, 0xbf81_0000].into_iter()
            .flat_map(u32::to_le_bytes).collect();
        let prog = crate::decode::decode_program_general(&bytes).unwrap();
        let cfg = crate::cfg::build(&prog).unwrap();
        let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &bytes);
        input.user_sgprs = 12;
        assert!(!sgpr_lane_uniform_at(&prog, &cfg, &input, 1, 11));
        input.wave32 = true;
        assert!(!sgpr_lane_uniform_at(&prog, &cfg, &input, 1, 10));
        assert!(sgpr_lane_uniform_at(&prog, &cfg, &input, 1, 11));
    }

    #[test]
    fn lane_uniform_material_offset_survives_scalar_spill_to_vgpr() {
        // PS5198 0090 saves s8 into v49, leaving the VCC_LO index untouched.
        assert!(uniform_texture_offset(&[0xd7610031, 0x00011408], &[]));
        assert!(uniform_texture_offset(&[0xd7600008, 0x00010131], &[]));
        assert!(!uniform_texture_offset(&[], &[0xd760006a, 0x00010131]));
    }

    #[test]
    fn lane_uniform_material_offset_survives_vop3_mad_and_mac() {
        assert!(uniform_texture_offset(&[], &[]));
        assert!(!uniform_texture_offset(&[], &[0x7d84_0081])); // v_cmp_eq_u32 1, v0
        assert!(!uniform_texture_offset(&[], &[0x5000_0100])); // v_addc_u32 with carry
        assert!(!uniform_texture_offset(&[0x7e02_0523], &[])); // v_readfirstlane_b32 s1, v35
    }

    #[test]
    fn lane_uniform_material_offset_survives_vop3p_mix_until_vcc_write() {
        let mut after_shift = vec![
            0xcc20_000c, 0x8a02_1909,
            0xcc20_1814, 0x5c3a_1f11,
            0xcc20_000a, 0x5c2a_2111,
        ];
        assert!(uniform_texture_offset(&[], &after_shift));
        after_shift.push(0x7d84_0081); // v_cmp_eq_u32 1, v0
        assert!(!uniform_texture_offset(&[], &after_shift));
    }

    #[test]
    fn lane_uniform_material_offset_respects_sdwa_mask_destination() {
        let compare_select = [
            0x7c08_38f9, 0x1606_a219, // SDWA compare into s[34:35]
            0xd501_0016, 0x008a_2680, // v_cndmask_b32 v22
        ];
        assert!(uniform_texture_offset(&[], &compare_select));
        assert!(!uniform_texture_offset(&[], &[0x7c08_38f9, 0x1606_ea19])); // explicit s[106:107]
        assert!(!uniform_texture_offset(&[], &[0x7c08_38f9, 0x1606_2219])); // SD clear, implicit VCC
        assert!(!uniform_texture_offset(&[0x7c08_38f9, 0x1606_8019], &[])); // s[0:1] kills shift input
    }

    #[test]
    fn lane_uniform_material_offset_survives_vgpr_shift_add() {
        assert!(uniform_texture_offset(&[], &[0xd746_0003, 0x0161_091e]));
    }

    #[test]
    fn lane_uniform_material_offset_survives_interp_until_vcc_write() {
        assert!(uniform_texture_offset(&[], &[0xd742_000d, 0x0002_0085])); // v_interp_p1ll_f16 v13
        assert!(!uniform_texture_offset(&[], &[0xd742_000d, 0x0002_0085, 0x7d84_0081]));
    }

    #[test]
    fn lane_uniform_material_offset_survives_both_interp_phases_around_in_place_shift() {
        // PS4329/4330 PC574..5C4. Use the fixture's material and T# bases,
        // preserving the s106 load, in-place shift and intervening VALU words.
        let mut words = vec![
            0xf408_1301, 0xfa00_0540, // s[76:79] material
            0xf408_1400, 0xfa00_0010, // s[80:83] T# table
            0xbf8c_c07f,
            0xf420_1aa6, 0x1600_0004, // s_buffer_load_dword s106, s[76:79], s11 + 4
            0xd75a_400c, 0x041e_0305,
            0xd75a_000c, 0x0416_0245,
            0xd742_0005, 0x0002_0005,
            0xd75a_400b, 0x041a_0345,
            0xbf8c_c07f,
        ];
        let shift = words.len();
        words.extend([
            0x8f6a_856a, // s_lshl_b32 s106, s106, 5
            0xcc20_1006, 0x9a02_1915,
            0xcc20_000a, 0x9a02_1916,
            0xd75a_0019, 0x0416_0205,
        ]);
        assert!(uniform_at_fetch(words.clone()));
        for at in [shift, words.len()] {
            let mut overwritten = words.clone();
            overwritten.insert(at, 0x7d84_0081); // v_cmp_eq_u32 1, v0 writes VCC
            assert!(!uniform_at_fetch(overwritten));
        }
    }
}
