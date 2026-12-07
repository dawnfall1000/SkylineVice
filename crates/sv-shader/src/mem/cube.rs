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
//! Soundness: the face dword must be proven to be a plain `v_cubeid_f32` result (no per-cube array
//! offset, which a non-arrayed Vulkan cube view cannot express). `face_is_cubeid` walks every CFG path
//! backwards to the face VGPR and requires the nearest writer to be an unmodified `v_cubeid_f32` with
//! EXEC unchanged since. Anything else keeps the original refusal.
use super::{ImageReq, ImgVar, Emitter, op};
use crate::api::ImageDim as ApiDim;
use crate::decode::{Enc, Program};
use super::AddrComp;
use crate::regs;
use crate::sem::Be;
use anyhow::{Result, ensure};
use std::collections::HashSet;

/// True when VGPR `r` read by `prog.ins[idx]` holds, on every path from the entry, the result of an
/// unmodified `v_cubeid_f32` that executed under the EXEC value still in force at `idx`.
pub(crate) fn face_is_cubeid(prog: &Program, idx: usize, r: u32) -> bool {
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
    /// Direction vector for a native Vulkan cube from console face-space `(s, t, face)`.
    pub(super) fn cube_direction(&mut self, req: &ImageReq<u32>, img: &ImgVar) -> Result<u32> {
        ensure!(img.dim == ApiDim::Cube && !img.arrayed, "native cube sampling needs a non-arrayed cube descriptor");
        ensure!(self.cube_face_proven, "sampling a cube: the face dword is not proven to be a plain v_cubeid_f32 result");
        let s = Self::addr_of(req, AddrComp::Coord(0))?;
        let t = Self::addr_of(req, AddrComp::Coord(1))?;
        let face = Self::addr_of(req, AddrComp::Coord(2))?;
        let b = &mut self.cx.b;
        let (u, f) = (b.t_u32, b.t_f32);
        let k3 = b.ku(3.0f32.to_bits());
        let two = b.ku(2.0f32.to_bits());
        // 2*s - 3 = (s - 1.5) / 0.5 = sc / major, major normalised to 1
        let su = b.fmul(s, two);
        let su = b.fsub(su, k3);
        let tu = b.fmul(t, two);
        let tu = b.fsub(tu, k3);
        let one = b.ku(1.0f32.to_bits());
        let m_one = b.fneg(one);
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
        let x = pick(b, [one, m_one, su, su, su, nsu]);
        let y = pick(b, [ntu, ntu, one, m_one, ntu, ntu]);
        let z = pick(b, [nsu, su, tu, ntu, one, m_one]);
        let (x, y, z) = (b.tf(x), b.tf(y), b.tf(z));
        let v3 = b.vec(f, 3);
        Ok(b.emit(op::COMPOSITE_CONSTRUCT, v3, &[x, y, z]))
    }
}
