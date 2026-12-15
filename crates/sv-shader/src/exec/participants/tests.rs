use super::prove;
use crate::{decode::decode_program_general, wave::reduce};

const END: u32 = 0xbf81_0000;
const NOP: u32 = 0xbf80_0000;
const XOR: u32 = 0x8906_0706; // s_xor_b32 s6, s6, s7
const QUAD: [u32; 2] = [0x7e02_02fa, 0xff00_b100]; // v_mov_b32 v1, v0 quad_perm:[1,0,3,2]

// Reduce a masked v0 into s6. Use the real Wave32 rewrite so the two
// readlanes are only treated as uniform when their reduction was recognized.
fn reduction() -> Vec<u32> {
    let mut w = vec![
        0xbeea_407e, // save EXEC in vcc_lo and enable the whole wave
        0xd501_0004,
        0x01aa_0080, // v_cndmask_b32 v4, 0, v0, vcc_lo
    ];
    for shift in [1, 2, 4, 8] {
        w.extend([0x3808_08fa, 0xff01_1004 | (shift << 8)]); // v_or_b32 row_shr
    }
    w.extend([
        0xbefe_036a, // restore EXEC
        0xd760_0000,
        0x0001_1f04, // s0 = v4[15]
        0xd760_0001,
        0x0001_3f04, // s1 = v4[31]
        0x8806_0100, // s_or_b32 s6, s0, s1
    ]);
    w
}

fn branch(op: u32, at: usize, target: usize) -> u32 {
    let delta = i16::try_from(target as isize - at as isize - 1).unwrap();
    op | u32::from(delta as u16)
}

fn bitset(update: u32) -> Vec<u32> {
    let mut body = QUAD.to_vec();
    body.extend([
        0xbe87_1306, // s_ff1_i32_b32 s7, s6
        0x8f07_0781, // s_lshl_b32 s7, 1, s7
        update,
    ]);
    body
}

// Assemble all branches in dwords, then locate the loop by decoded PCs.
// The outer EXECZ normally skips the entire reduction and loop.
fn admitted(prefix: &[u32], reload: &[u32], body: &[u32], bypass: bool, rewrite: bool) -> bool {
    let mut w = vec![0];
    w.extend_from_slice(prefix);
    let header = w.len();
    w.extend_from_slice(reload);
    w.push(0xbf07_0680); // s_cmp_lg_u32 0, s6
    let exit = w.len();
    w.push(0);
    w.extend_from_slice(body);
    let back = w.len();
    w.push(branch(0xbf82_0000, back, header));
    let done = w.len();
    w.push(END);
    w[0] = branch(0xbf88_0000, 0, if bypass { header } else { done });
    w[exit] = branch(0xbf84_0000, exit, done);
    let bytes = w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
    let mut p = decode_program_general(&bytes).unwrap();
    if rewrite {
        let notes = reduce::rewrite(&mut p).unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(p.ins.iter().filter(|i| i.name == reduce::NAME).count(), 2);
    }
    let h = p.index_of(4 * header as u32).unwrap();
    let b = p.index_of(4 * back as u32).unwrap();
    assert_eq!(p.ins[b].branch_target(), p.ins[h].pc);
    prove(&p, h, b)
}

#[test]
fn reduced_bitset_must_agree_on_every_back_edge() {
    let prefix = reduction();
    assert!(admitted(&prefix, &[], &bitset(XOR), false, true));
    // Unknown s9 first affects the *next* head compare.
    assert!(!admitted(&prefix, &[], &bitset(0x8906_0906), false, true));
    let mut conditional = bitset(XOR);
    conditional.extend([0xbf86_0001, 0xbe86_0380]); // VCCZ may skip s_mov_b32 s6, 0
    assert!(!admitted(&prefix, &[], &conditional, false, true));
}

#[test]
fn reduction_must_be_recognized_and_dominate_the_head() {
    let body = bitset(XOR);
    assert!(!admitted(&[0xbe86_0381], &[], &body, false, false)); // even a known constant
    assert!(!admitted(&reduction(), &[], &body, false, false)); // raw readlanes
    assert!(!admitted(&reduction(), &[], &body, true, true)); // bypass reduction
}

#[test]
fn no_second_exit_or_branch_around_the_head_test() {
    let mut body = bitset(XOR);
    body.push(0xbf86_0001); // VCCZ skips the unconditional back edge to END
    assert!(!admitted(&reduction(), &[], &body, false, true));
    // A branch back to the SCC branch would bypass its compare.
    *body.last_mut().unwrap() = branch(0xbf86_0000, 7, 1);
    assert!(!admitted(&reduction(), &[], &body, false, true));
    let mut no_quad = bitset(XOR);
    no_quad[..2].fill(NOP);
    assert!(!admitted(&reduction(), &[], &no_quad, false, true));
}

#[test]
fn spill_reload_requires_the_same_proven_slot_on_each_trip() {
    let store = [0xd761_0030, 0x0001_0e06]; // v48[7] = s6
    let load = [0xd760_0006, 0x0001_0f30]; // s6 = v48[7]
    let mut prefix = reduction();
    prefix.extend(store);
    let mut body = bitset(XOR);
    body.extend(store);
    assert!(admitted(&prefix, &load, &body, false, true));
    body.extend([0xd761_0030, 0x0001_0e09]); // overwrite v48[7] with unknown s9
    assert!(!admitted(&prefix, &load, &body, false, true));
    *body.last_mut().unwrap() = 0x0001_0c09; // v48[6] is independent
    assert!(admitted(&prefix, &load, &body, false, true));
}
