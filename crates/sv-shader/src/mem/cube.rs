//! Native seamless cube sampling (r47-n4).
//!
//! The console samples a cube through `v_cubema/cubesc/cubetc/cubeid` face-space coordinates:
//! `s = sc * rcp(ma) + 1.5`, `t = tc * rcp(ma) + 1.5` (`ma` = 2 * |major axis|, so s,t in [1,2]) and the
//! third address dword is the face id `v_cubeid_f32` (+X,-X,+Y,-Y,+Z,-Z = 0..5; arrays add 8 per cube).
//! Vulkan's cube image uses the very same face table (sc/tc/ma of the Vulkan "Cube Map Face Selection"
//! table equals the one `sem::cube` implements), so the exact inverse of the pair (face, s, t) is the
//! direction `(sc, tc, major = 1)` placed on that face's axes; the texture unit then re-derives the same
//! face and face coordinates, and gets the native seamless filtering across face borders for free.
//!
//! A non-arrayed Vulkan view requires a single face in 0..=5. Walk every CFG path
//! backwards to the nearest writer and prove both its range and unchanged EXEC.
use super::{ImageReq, ImgVar, Emitter, op};
use crate::api::ImageDim as ApiDim;
use crate::decode::{Enc, Program};
use super::AddrComp;
use crate::regs;
use crate::sem::Be;
use anyhow::{Result, ensure};
use std::collections::HashSet;

/// Accept a direct cube id or a converted inline face constant.
pub(crate) fn single_cube_face(prog: &Program, idx: usize, r: u32) -> bool {
    // Indirect branches have unknown predecessors.
    if prog.ins.iter().any(|i| matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_subvector_loop_begin")) {
        return false;
    }
    let n = prog.ins.len();
    // predecessor lists
    let mut preds: Vec<Vec<usize>> = vec![vec![]; n];
    for (k, i) in prog.ins.iter().enumerate() {
        let falls = !matches!(i.name, "s_endpgm" | "s_branch" | "s_trap");
        if falls && k + 1 < n {
            preds[k + 1].push(k);
        }
        if i.name == "s_branch" || i.name.starts_with("s_cbranch") {
            match prog.index_of(i.branch_target()) {
                Some(t) => preds[t].push(k),
                None => return false,
            }
        }
    }
    let mut seen: HashSet<usize> = HashSet::new();
    let mut work: Vec<usize> = preds[idx].clone();
    if work.is_empty() {
        return false;
    }
    while let Some(k) = work.pop() {
        if !seen.insert(k) {
            continue;
        }
        let i = &prog.ins[k];
        let Some(a) = regs::access(i) else { return false };
        // PS3339 2744 -> 2770: v_cvt_f32_i32 v25, 5. Only direct VOP1
        // inline integer sources 128..133 denote the six legal face indices.
        if i.enc == Enc::VOP1 && i.name == "v_cvt_f32_i32" && a.writes_v(r)
            && (i.w[0] >> 17) & 0xff == r && matches!(i.w[0] & 0x1ff, 128..=133)
        {
            continue;
        }
        if i.enc == Enc::VOP3 && i.name == "v_cubeid_f32" && a.writes_v(r) && (i.w[0] & 0xff) == r {
            // clamp (bit 15), omod (w1 27..28): none; the VGPR destination only.
            if i.w[0] & 0x8000 != 0 || (i.w[1] >> 27) & 3 != 0 {
                return false;
            }
            continue; // this path is proven
        }
        // EXEC narrowing/widening between the producer and the use would make inactive-lane contents matter.
        if a.writes_s(126) || a.writes_s(127) || i.name.contains("cmpx") || i.name.contains("saveexec") || i.name.contains("wrexec") {
            return false;
        }
        // Any instruction that may write r (fully, or partially/conditionally: those read their destination).
        if a.writes_v(r) || (a.reads_v(r) && may_write_vgpr(i)) {
            return false;
        }
        if preds[k].is_empty() {
            return false;
        }
        work.extend(preds[k].iter().copied());
    }
    true
}

/// Instructions whose reads of a register can coincide with a (partial) write of it.
pub(super) fn may_write_vgpr(i: &crate::decode::Inst) -> bool {
    matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC | Enc::DS | Enc::MUBUF | Enc::MTBUF | Enc::MIMG | Enc::FLAT)
        && !i.name.starts_with("image_store") && !i.name.starts_with("buffer_store") && !i.name.starts_with("ds_write")
        && !i.name.starts_with("global_store") && !i.name.starts_with("v_cmp") && !i.name.starts_with("image_sample")
}

impl Emitter<'_, '_> {
    /// Face-space position and explicit gradients use the same signed axis
    /// permutation. With the major axis normalized to 1, its derivative is 0.
    pub(super) fn cube_vector(&mut self, req: &ImageReq<u32>, img: &ImgVar, kind: CubeVector) -> Result<u32> {
        ensure!(img.dim == ApiDim::Cube && !img.arrayed, "native cube sampling needs a non-arrayed cube descriptor");
        ensure!(self.cube_face_proven, "sampling a cube: unproven face selector");
        let component: fn(u8) -> AddrComp = match kind {
            CubeVector::Direction => AddrComp::Coord,
            CubeVector::Dx => AddrComp::DerivDx,
            CubeVector::Dy => AddrComp::DerivDy,
        };
        let s = Self::addr_of(req, component(0))?;
        let t = Self::addr_of(req, component(1))?;
        // A proven D2 instruction uses face zero relative to T# BASE_ARRAY.
        // There is no face VGPR: the next word may already be MinLod.
        let base_face = req.inst.dim == super::super::model::ImageDim::D2;
        let face = if base_face { self.cx.b.ku(0) } else { Self::addr_of(req, AddrComp::Coord(2))? };
        let b = &mut self.cx.b;
        let (u, f) = (b.t_u32, b.t_f32);
        let two = b.ku(2.0f32.to_bits());
        let mut su = b.fmul(s, two);
        let mut tu = b.fmul(t, two);
        // Direction uses 2*s - 3. Differentiating removes the translation.
        let major = if matches!(kind, CubeVector::Direction) {
            let k3 = b.ku(3.0f32.to_bits());
            su = b.fsub(su, k3);
            tu = b.fsub(tu, k3);
            if base_face {
                // Keep +X strictly dominant even on the edge, while letting
                // the native cube sampler filter seamlessly across it.
                let edge = 1.0f32.to_bits() - 1;
                let lo = b.ku(edge | 0x8000_0000);
                let hi = b.ku(edge);
                for axis in [&mut su, &mut tu] {
                    let inside = b.fmax(*axis, lo);
                    *axis = b.fmin(inside, hi);
                }
            }
            b.ku(1.0f32.to_bits())
        } else {
            b.ku(0)
        };
        let neg_major = b.fneg(major);
        let nsu = b.fneg(su);
        let ntu = b.fneg(tu);
        let ff = b.tf(face);
        let face_i = b.emit(op::CONVERT_F_TO_S, b.t_i32, &[ff]);
        let tag = b.bitcast(u, face_i);
        let five = b.ku(5);
        let low = b.ucmp(op::U_LESS_THAN, tag, five);
        let face = b.emit(op::SELECT, u, &[low, tag, five]);
        let is: Vec<u32> = (0..5u32).map(|k| {
            let kk = b.ku(k);
            b.ucmp(op::I_EQUAL, face, kk)
        }).collect();
        // faces 0..4 tested, face 5 is the default
        let pick = |b: &mut crate::builder::Builder, v: [u32; 6]| {
            let mut r = v[5];
            for k in (0..5).rev() {
                r = b.emit(op::SELECT, u, &[is[k], v[k], r]);
            }
            r
        };
        //            +X      -X      +Y      -Y      +Z      -Z
        let x = pick(b, [major, neg_major, su, su, su, nsu]);
        let y = pick(b, [ntu, ntu, major, neg_major, ntu, ntu]);
        let z = pick(b, [nsu, su, tu, ntu, major, neg_major]);
        let (x, y, z) = (b.tf(x), b.tf(y), b.tf(z));
        let v3 = b.vec(f, 3);
        Ok(b.emit(op::COMPOSITE_CONSTRUCT, v3, &[x, y, z]))
    }
}

#[derive(Clone, Copy)]
pub(super) enum CubeVector { Direction, Dx, Dy }

#[cfg(test)]
mod tests {
    use super::*;

    fn proven(prefix: &[u32]) -> bool {
        let code: Vec<_> = prefix.iter().copied().chain([0xf09c_0718, 0x0029_1717, 0xbf81_0000])
            .flat_map(u32::to_le_bytes).collect();
        let program = crate::decode::decode_program_general(&code).unwrap();
        let idx = program.index_of(prefix.len() as u32 * 4).unwrap();
        single_cube_face(&program, idx, 25)
    }

    #[test]
    fn cube_inline_face_requires_constant_range_and_unchanged_exec() {
        for src in 128..=133 {
            assert!(proven(&[0x7e32_0a00 | src]));
        }
        assert!(!proven(&[0x7e32_0a86])); // 6
        assert!(!proven(&[0x7e32_0a01])); // s1
        assert!(!proven(&[0x7e30_0a85])); // other destination
        assert!(!proven(&[0x7e32_0a85, 0x7c38_0080])); // v_cmpx
        assert!(!proven(&[0x7e32_0a85, 0x7e32_0280])); // overwritten
    }
}
