//! SPIR-V lowering of `CS_SetPickedColors_eb6743fa_Wrapped` (workgroup 64x1x1).
//! Thread `i < count` copies the second dword of request `i` to the table
//! dword named by the first. Bindings (set 0): 0 = requests (`u32[]`,
//! `{dest, packed}` pairs), 1 = colour table (`u32[]`). Push constants:
//! `{ u32 count, u32 table_dwords }`. `count` replaces the SRT cbuffer load at
//! ISA `0x18`; `table_dwords` replaces the output V# record limit.

use crate::spv::*;

pub fn spirv() -> Vec<u32> {
    let mut s = Spv::new();
    let entry = s.id();
    let void = s.decl(19, &[]);
    let boolt = s.decl(20, &[]);
    let u32t = s.decl(21, &[32, 0]);
    let v3u = s.decl(23, &[u32t, 3]);
    let fun = s.decl(33, &[void]);
    let arr = s.decl(29, &[u32t]);
    s.decorate(arr, &[6, 4]);
    let buf = s.decl(30, &[arr]);
    s.decorate(buf, &[2]);
    s.member_decorate(buf, 0, &[35, 0]);
    let buf_ro = s.decl(30, &[arr]);
    s.decorate(buf_ro, &[2]);
    s.member_decorate(buf_ro, 0, &[35, 0]);
    s.member_decorate(buf_ro, 0, &[24]);
    let p_buf = s.decl(32, &[STORAGE_BUFFER, buf]);
    let p_buf_ro = s.decl(32, &[STORAGE_BUFFER, buf_ro]);
    let p_word = s.decl(32, &[STORAGE_BUFFER, u32t]);
    let requests = s.descriptor(p_buf_ro, STORAGE_BUFFER, 0);
    let table = s.descriptor(p_buf, STORAGE_BUFFER, 1);
    let pc = s.decl(30, &[u32t, u32t]);
    s.decorate(pc, &[2]);
    s.member_decorate(pc, 0, &[35, 0]);
    s.member_decorate(pc, 1, &[35, 4]);
    let p_pc = s.decl(32, &[PUSH_CONSTANT, pc]);
    let p_pc_u = s.decl(32, &[PUSH_CONSTANT, u32t]);
    let push = s.variable(p_pc, PUSH_CONSTANT);
    let p_in = s.decl(32, &[INPUT, v3u]);
    let gid_var = s.variable(p_in, INPUT);
    s.decorate(gid_var, &[11, 28]); // GlobalInvocationId
    s.entry_point(entry, &[gid_var], [64, 1, 1]);
    let zero = s.constant(u32t, 0);
    let one = s.constant(u32t, 1);
    op(&mut s.body, 54, &[void, entry, 0, fun]);
    let block = s.id();
    op(&mut s.body, 248, &[block]);
    let gid = s.value(61, v3u, &[gid_var]);
    let i = s.value(81, u32t, &[gid, 0]);
    let count_p = s.value(65, p_pc_u, &[push, zero]);
    let count = s.value(61, u32t, &[count_p]);
    let lim_p = s.value(65, p_pc_u, &[push, one]);
    let lim = s.value(61, u32t, &[lim_p]);
    let two = s.constant(u32t, 2);
    let live = s.value(176, boolt, &[i, count]);
    let merge = s.branch_if(live);
    let two_i = s.value(132, u32t, &[i, two]);
    let dest_p = s.value(65, p_word, &[requests, zero, two_i]);
    let dest = s.value(61, u32t, &[dest_p]);
    let color_at = s.value(128, u32t, &[two_i, one]);
    let color_p = s.value(65, p_word, &[requests, zero, color_at]);
    let color = s.value(61, u32t, &[color_p]);
    let inside = s.value(176, boolt, &[dest, lim]);
    let merge2 = s.branch_if(inside);
    let out = s.value(65, p_word, &[table, zero, dest]);
    op(&mut s.body, 62, &[out, color]);
    s.end_if(merge2);
    s.end_if(merge);
    op(&mut s.body, 253, &[]);
    op(&mut s.body, 56, &[]);
    s.finish()
}
