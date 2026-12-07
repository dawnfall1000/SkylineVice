//! r63 branch: regression for the r43 census class `decode: invalid branch boundary` (782 programs, e.g.
//! vfx_proj_decal_hit_detection 5-2827, vfx_proj_decal_trail 5-2828/2829/2830).
//!
//! Root cause: the general decoder's linear sweep stopped at the first (encoding, opcode) pair missing from
//! `optab*.inc` (5-2827 stopped at 0x6ac `s_andn1_saveexec_b32` be914408; 5-2828/2829/2830 at
//! 0xdc/0xdc/0xec `v_xor3_b32` d578xxxx). A forward `s_cbranch_execz` to the final `s_endpgm` then pointed past
//! the decoded span and `cfg::build` reported "branch target .. is not an instruction". There was no
//! instruction-length, literal or jump-table defect: the r44 k1 gfx1013 rows close the class. These tests pin
//! both halves: the instruction words the class stopped at decode and a branch over them resolves, and a branch
//! over a word that is still deliberately absent (PS5 BVH8 intersect, MIMG 0xe5) keeps naming the table gap.
//! Instruction words are ISA encodings written here by hand, not title payloads.
use crate::cfg;
use crate::decode::decode_program_general;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// `s_cbranch_execz` at pc 0 over `body` to an `s_endpgm`, followed by one trailer dword.
fn skip_over(body: &[u32]) -> Vec<u8> {
    let end_pc = 4 + 4 * body.len() as u32;
    let simm16 = ((end_pc - 4) / 4) as u16;
    let mut w = vec![0xbf88_0000 | u32::from(simm16)];
    w.extend_from_slice(body);
    w.push(0xbf81_0000); // s_endpgm
    w.push(0x0000_0000); // linker trailer
    bytes(&w)
}

#[test]
fn branch_over_k1_rows_resolves() {
    let body = [
        0xd578_0001, 0x0416_0ebd, // v_xor3_b32 (5-2828 0xdc)
        0xbe91_4408, // s_andn1_saveexec_b32 (5-2827 0x6ac)
        0xd52f_0001, 0x0000_0100, // v_cvt_pkrtz_f16_f32
        0xd771_0008, 0x0412_06ff, 0x03ff_0000, // v_and_or_b32 with literal (5-2828 0xec)
    ];
    let p = decode_program_general(&skip_over(&body)).unwrap();
    let names: Vec<_> = p.ins.iter().map(|i| i.name).collect();
    assert_eq!(
        names[..6],
        ["s_cbranch_execz", "v_xor3_b32", "s_andn1_saveexec_b32", "v_cvt_pkrtz_f16_f32", "v_and_or_b32", "s_endpgm"]
    );
    let target = p.ins[0].branch_target();
    assert_eq!(p.ins[p.index_of(target).expect("branch target is an instruction")].name, "s_endpgm");
    let g = cfg::build(&p).unwrap();
    assert_eq!(g.end_index, 6);
}

#[test]
fn branch_past_table_gap_names_the_gap() {
    // MIMG 0xe5 (PS5 BVH8 intersect, 5-285 0x190 f1949f05): no public table row; RT stages need a native ray query.
    let body = [0xf194_9f05, 0x0000_0000];
    let p = decode_program_general(&skip_over(&body)).unwrap();
    let e = format!("{:#}", cfg::build(&p).err().expect("refused"));
    assert!(e.contains("is not an instruction"), "{e}");
    assert!(e.contains("MIMG opcode 0xe5"), "{e}");
}
