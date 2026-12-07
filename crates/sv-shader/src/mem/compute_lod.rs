//! Implicit-LOD sampling in a compute stage (r63 mem).
//!
//! RDNA2 computes the implicit LOD of `image_sample*` (no `_l`/`_lz`/`_d`) from the coordinates of the 2x2 quad
//! the lane belongs to, in every shader stage: lanes `4k + 0..3` of a wave are the quad's upper-left, upper-right,
//! lower-left and lower-right members, and the texture unit takes `d/dx = c[4k+1] - c[4k]`,
//! `d/dy = c[4k+2] - c[4k]` from the coordinate VGPRs of those lanes *whether or not they are in EXEC*.
//! A compute wave holds workgroup threads in linear thread-id order (x fastest, then y, then z), so console lane
//! `L` of wave `w` is the thread with flat id `w * wave + L` — the same id Vulkan calls `LocalInvocationIndex`
//! (the lowering already reads it that way, `wave64::Transport::init`).
//!
//! `VK_KHR_compute_shader_derivatives` with `DerivativeGroupLinearKHR` defines exactly that grouping: four
//! consecutive `LocalInvocationIndex` values form a derivative group, index `4k + 0/1/2/3` being upper-left,
//! upper-right, lower-left, lower-right. So the native implicit-LOD sample is the console operation for every quad
//! whose four lanes execute it with the coordinates the console holds.
//!
//! The console additionally reads the coordinates of quad members that are *not* in EXEC.
//!
//! * Wave-uniform lowering (no lane-local projection): EXEC is a wave mask, every branch condition is a
//!   wave-uniform SGPR/mask value and every VGPR write is predicated by the lane's EXEC bit. So the SPIR-V control
//!   flow at the sample is uniform over the logical wave (hence over each derivative group), all four members
//!   execute the native sample, and each member's coordinate holds exactly the console register contents —
//!   including console-inactive members. The native derivatives are the console's for every quad.
//! * Lane-local projection (`Ctx::projects_wave`): EXEC is a per-invocation predicate and skips may become
//!   per-invocation branches, so an inactive member need not execute the sample. Its value is then reproduced only
//!   when it is undefined on the console too: [`inactive_quad_coords_undefined`] proves that no
//! lane outside the EXEC in force at the sample ever had the coordinate VGPR written (every writer executes under
//! that same EXEC, and the register is not one of the launch-initialised thread-id VGPRs). Then an active lane of a
//! partially active quad has an undefined console result (it depends on uninitialised register contents), and the
//! Vulkan result for that quad (derivatives in quad-non-uniform control flow) is undefined as well; every other
//! lane is exact. A coordinate that could hold a defined value in an inactive quad member keeps the refusal.
use super::cube::may_write_vgpr;
use crate::decode::{Enc, Program};
use crate::regs;

/// The instruction writes EXEC (same set as the cube face proof).
pub(super) fn writes_exec(i: &crate::decode::Inst) -> Option<bool> {
    let a = regs::access(i)?;
    Some(a.writes_s(126) || a.writes_s(127) || i.name.contains("cmpx") || i.name.contains("saveexec") || i.name.contains("wrexec"))
}

/// `Ok(())` when every quad member that is inactive at `prog.ins[idx]` holds an *uninitialised* value in each of
/// `coords` (see the module comment), or when no path from the entry to `idx` writes EXEC (the launch EXEC is
/// whole-quad because the caller requires `4 | workgroup size`). `launch_vgprs` = number of VGPRs the hardware
/// initialises at launch (thread ids v0..v2).
pub(crate) fn inactive_quad_coords_undefined(prog: &Program, idx: usize, coords: &[u32], launch_vgprs: u32) -> Result<(), &'static str> {
    // Indirect branches have unknown predecessors.
    if prog.ins.iter().any(|i| matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_subvector_loop_begin" | "s_subvector_loop_end")) {
        return Err("indirect or subvector control flow: predecessors are not known");
    }
    let n = prog.ins.len();
    let mut preds: Vec<Vec<usize>> = vec![vec![]; n];
    for (k, i) in prog.ins.iter().enumerate() {
        let falls = !matches!(i.name, "s_endpgm" | "s_branch" | "s_trap");
        if falls && k + 1 < n {
            preds[k + 1].push(k);
        }
        if i.name == "s_branch" || i.name.starts_with("s_cbranch") {
            match prog.index_of(i.branch_target()) {
                Some(t) => preds[t].push(k),
                None => return Err("branch target is not an instruction"),
            }
        }
    }
    let closure = |seeds: &[usize]| {
        let mut seen = vec![false; n];
        let mut work: Vec<usize> = seeds.to_vec();
        while let Some(k) = work.pop() {
            if !std::mem::replace(&mut seen[k], true) {
                work.extend(preds[k].iter().copied());
            }
        }
        seen
    };
    // B: everything that can execute before the sample.
    let before = closure(&preds[idx]);
    let mut exec_writers = vec![];
    for k in (0..n).filter(|&k| before[k]) {
        let i = &prog.ins[k];
        let Some(w) = writes_exec(i) else { return Err("instruction with unknown register access before the sample") };
        if w {
            exec_writers.push(k);
        }
    }
    if exec_writers.is_empty() {
        // EXEC at the sample is the launch EXEC: every quad is whole.
        return Ok(());
    }
    if coords.iter().any(|&r| r < launch_vgprs) {
        return Err("a coordinate is a launch-initialised thread-id VGPR, defined in inactive quad members");
    }
    // A: everything that can execute before some EXEC write that itself precedes the sample.
    let under_other_exec = closure(&exec_writers);
    for k in (0..n).filter(|&k| before[k]) {
        let i = &prog.ins[k];
        // Lane-addressed writes ignore EXEC; relative addressing hides the register.
        if i.name.starts_with("v_writelane") || i.name.starts_with("v_movrel") {
            if i.name.starts_with("v_movrel") || i.enc != Enc::VOP3 || coords.contains(&(i.w[0] & 0xff)) {
                return Err("v_writelane / v_movrel* before the sample");
            }
        }
        if !under_other_exec[k] {
            continue;
        }
        let a = regs::access(i).ok_or("instruction with unknown register access before the sample")?;
        if coords.iter().any(|&r| a.writes_v(r) || (a.reads_v(r) && may_write_vgpr(i))) {
            return Err("a coordinate VGPR is written under a different EXEC, so inactive quad members may hold a defined value");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn prog(words: &[u32]) -> Program {
        let code: Vec<u8> = words.iter().chain(&[0xbf81_0000]).flat_map(|w| w.to_le_bytes()).collect();
        decode_program_general(&code).unwrap()
    }
    // v_mov_b32 v17, v3 (VOP1: 0x7e00_0000 | vdst << 17 | op 1 << 9 | src0)
    const MOV_V17_V3: u32 = 0x7e00_0000 | (17 << 17) | (1 << 9) | (256 + 3);
    // s_mov_b64 exec, vcc (SOP1 op 4: 0xbe80_0000 | sdst << 16 | op << 8 | ssrc0)
    const EXEC_FROM_VCC: u32 = 0xbe80_0000 | (126 << 16) | (4 << 8) | 106;
    const NOP: u32 = 0xbf80_0000;

    #[test]
    fn full_exec_needs_no_coordinate_proof() {
        let p = prog(&[MOV_V17_V3, NOP]);
        assert_eq!(inactive_quad_coords_undefined(&p, 1, &[0], 3), Ok(()));
    }

    #[test]
    fn coordinate_written_after_the_last_exec_write_is_admitted() {
        let p = prog(&[EXEC_FROM_VCC, MOV_V17_V3, NOP]);
        assert_eq!(inactive_quad_coords_undefined(&p, 2, &[17], 3), Ok(()));
    }

    #[test]
    fn coordinate_written_before_an_exec_write_is_refused() {
        let p = prog(&[MOV_V17_V3, EXEC_FROM_VCC, MOV_V17_V3, NOP]);
        assert!(inactive_quad_coords_undefined(&p, 3, &[17], 3).is_err());
    }

    #[test]
    fn thread_id_coordinate_under_narrowed_exec_is_refused() {
        let p = prog(&[EXEC_FROM_VCC, NOP]);
        assert!(inactive_quad_coords_undefined(&p, 1, &[1], 3).is_err());
    }

    #[test]
    fn loop_back_edge_across_the_exec_write_is_refused() {
        // 0: v_mov v17; 1: s_mov exec; 2: nop (sample); 3: s_cbranch_scc0 -> 0
        let back = 0xbf84_0000 | (((-4i16) as u16) as u32);
        let p = prog(&[MOV_V17_V3, EXEC_FROM_VCC, NOP, back]);
        assert!(inactive_quad_coords_undefined(&p, 2, &[17], 3).is_err());
        // a loop around the EXEC write re-runs the in-region writer under the previous iteration's EXEC
        let p = prog(&[NOP, EXEC_FROM_VCC, MOV_V17_V3, NOP, 0xbf84_0000 | (((-5i16) as u16) as u32)]);
        assert_eq!(inactive_quad_coords_undefined(&p, 3, &[17], 3), Err("a coordinate VGPR is written under a different EXEC, so inactive quad members may hold a defined value"));
    }
}
