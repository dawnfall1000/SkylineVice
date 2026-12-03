//! SPIR-V lowering of `CS_Reduction_fed21e2b_Wrapped` (workgroup 16x16x1, 1024
//! LDS dwords). One workgroup per picker tile; tile `g` is the 16x16 block of
//! the colour/depth images at `x = 16 g`. Bindings (set 0): 0 = depth image,
//! 1 = colour image (both sampled-image descriptors, `OpImageFetch` LOD 0 which
//! matches the raw `image_load`), 2 = request records (`u32[]`, 9 dwords per
//! tile), 3 = colour table (`u32[]`). Push constant: `{ u32 table_dwords }`.
//!
//! Wave64 -> subgroup rules: no subgroup operation. The original relies on
//! lockstep within each 64-lane wave for its first LDS fold; here every phase
//! is separated by an `OpControlBarrier`, so the result is identical for any
//! subgroup size. Phase order and float association are exactly the ISA's:
//! per-row left folds by `x == 0`, rows folded 0..15 by local index 0.

use crate::spv::*;

struct C<'a> {
    s: &'a mut Spv,
    f32t: u32,
    u32t: u32,
    boolt: u32,
}

impl C<'_> {
    fn fc(&mut self, bits: u32) -> u32 {
        self.s.constant(self.f32t, bits)
    }
    fn uc(&mut self, v: u32) -> u32 {
        self.s.constant(self.u32t, v)
    }
    fn fadd(&mut self, a: u32, b: u32) -> u32 {
        self.s.float_value(129, self.f32t, &[a, b])
    }
    fn fsub(&mut self, a: u32, b: u32) -> u32 {
        self.s.float_value(131, self.f32t, &[a, b])
    }
    fn fmul(&mut self, a: u32, b: u32) -> u32 {
        self.s.float_value(133, self.f32t, &[a, b])
    }
    fn fneg(&mut self, a: u32) -> u32 {
        self.s.value(127, self.f32t, &[a])
    }
    fn lt(&mut self, a: u32, b: u32) -> u32 {
        self.s.value(184, self.boolt, &[a, b])
    }
    fn gt(&mut self, a: u32, b: u32) -> u32 {
        self.s.value(186, self.boolt, &[a, b])
    }
    fn ge(&mut self, a: u32, b: u32) -> u32 {
        self.s.value(190, self.boolt, &[a, b])
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        self.s.value(166, self.boolt, &[a, b])
    }
    fn sel_f(&mut self, c: u32, a: u32, b: u32) -> u32 {
        self.s.value(169, self.f32t, &[c, a, b])
    }
    fn ext(&mut self, inst: u32, args: &[u32]) -> u32 {
        self.s.glsl_ext(self.f32t, inst, args)
    }
    fn fabs(&mut self, a: u32) -> u32 {
        self.ext(4, &[a])
    }
    fn fmin(&mut self, a: u32, b: u32) -> u32 {
        self.ext(37, &[a, b])
    }
    fn fmax(&mut self, a: u32, b: u32) -> u32 {
        self.ext(40, &[a, b])
    }
    fn exp2(&mut self, a: u32) -> u32 {
        self.ext(29, &[a])
    }
    fn log2(&mut self, a: u32) -> u32 {
        self.ext(30, &[a])
    }
    fn rcp(&mut self, one: u32, a: u32) -> u32 {
        self.s.float_value(136, self.f32t, &[one, a])
    }
    fn is_nan(&mut self, a: u32) -> u32 {
        self.s.value(156, self.boolt, &[a])
    }

    fn linear_to_srgb(&mut self, c: u32) -> u32 {
        let k_12_92 = self.fc(0x414e_b852);
        let k_thr = self.fc(0x3b4d_2e1c);
        let k_inv = self.fc(0x3ed5_5555);
        let k_1055 = self.fc(0x3f87_0a3d);
        let k_neg = self.fc(0xbd61_47ae);
        let lo = self.fmul(c, k_12_92);
        let l = self.log2(c);
        let t = self.fmul(l, k_inv);
        let e = self.exp2(t);
        let m = self.fmul(k_1055, e);
        let hi = self.fadd(m, k_neg);
        let small = self.ge(k_thr, c);
        self.sel_f(small, lo, hi)
    }
    fn srgb_to_linear(&mut self, c: u32) -> u32 {
        let k_thr = self.fc(0x3d25_aee6);
        let k_inv_12 = self.fc(0x3d9e_8391);
        let k_inv_1055 = self.fc(0x3f72_a76f);
        let k_off = self.fc(0x3d55_891a);
        let k_24 = self.fc(0x4019_999a);
        let lo = self.fmul(c, k_inv_12);
        let m = self.fmul(c, k_inv_1055);
        let a = self.fadd(m, k_off);
        let l = self.log2(a);
        let t = self.fmul(l, k_24);
        let hi = self.exp2(t);
        let small = self.ge(k_thr, c);
        self.sel_f(small, lo, hi)
    }
    /// `v_cvt_pk_u8_f32` of `255 * clamp01(c)` (round to nearest even).
    fn byte(&mut self, c: u32, zero: u32, one: u32, k255: u32) -> u32 {
        let nan = self.is_nan(c);
        let cl = self.ext(43, &[c, zero, one]);
        let safe = self.sel_f(nan, zero, cl);
        let v = self.fmul(k255, safe);
        let r = self.ext(2, &[v]); // RoundEven
        self.s.value(109, self.u32t, &[r]) // ConvertFToU
    }
}

/// Returns the SPIR-V words of the reduction program.
pub fn spirv() -> Vec<u32> {
    let mut s = Spv::new();
    let entry = s.id();
    let void = s.decl(19, &[]);
    let boolt = s.decl(20, &[]);
    let u32t = s.decl(21, &[32, 0]);
    let i32t = s.decl(21, &[32, 1]);
    let f32t = s.decl(22, &[32]);
    let v2i = s.decl(23, &[i32t, 2]);
    let v3u = s.decl(23, &[u32t, 3]);
    let v4f = s.decl(23, &[f32t, 4]);
    let fun = s.decl(33, &[void]);
    let img = s.decl(25, &[f32t, 1, 0, 0, 0, 1, 0]); // 2D sampled float, unknown format
    let p_img = s.decl(32, &[UNIFORM_CONSTANT, img]);
    let depth_var = s.descriptor(p_img, UNIFORM_CONSTANT, 0);
    let color_var = s.descriptor(p_img, UNIFORM_CONSTANT, 1);
    let arr = s.decl(29, &[u32t]);
    s.decorate(arr, &[6, 4]); // ArrayStride
    let buf = s.decl(30, &[arr]);
    s.decorate(buf, &[2]); // Block
    s.member_decorate(buf, 0, &[35, 0]);
    let buf_ro = s.decl(30, &[arr]);
    s.decorate(buf_ro, &[2]);
    s.member_decorate(buf_ro, 0, &[35, 0]);
    s.member_decorate(buf_ro, 0, &[24]); // NonWritable
    let p_buf = s.decl(32, &[STORAGE_BUFFER, buf]);
    let p_buf_ro = s.decl(32, &[STORAGE_BUFFER, buf_ro]);
    let p_word = s.decl(32, &[STORAGE_BUFFER, u32t]);
    let records = s.descriptor(p_buf_ro, STORAGE_BUFFER, 2);
    let table = s.descriptor(p_buf, STORAGE_BUFFER, 3);
    let pc = s.decl(30, &[u32t]);
    s.decorate(pc, &[2]);
    s.member_decorate(pc, 0, &[35, 0]);
    let p_pc = s.decl(32, &[PUSH_CONSTANT, pc]);
    let p_pc_u = s.decl(32, &[PUSH_CONSTANT, u32t]);
    let push = s.variable(p_pc, PUSH_CONSTANT);
    let c256 = s.constant(u32t, 256);
    let lds_t = s.decl(28, &[v4f, c256]);
    let p_lds = s.decl(32, &[WORKGROUP, lds_t]);
    let p_lds_v = s.decl(32, &[WORKGROUP, v4f]);
    let lds = s.variable(p_lds, WORKGROUP);
    let p_in = s.decl(32, &[INPUT, v3u]);
    let local_id = s.variable(p_in, INPUT);
    s.decorate(local_id, &[11, 27]);
    let group_id = s.variable(p_in, INPUT);
    s.decorate(group_id, &[11, 26]);
    s.entry_point(entry, &[local_id, group_id], [16, 16, 1]);

    op(&mut s.body, 54, &[void, entry, 0, fun]);
    let block = s.id();
    op(&mut s.body, 248, &[block]);
    let c = &mut C {
        s: &mut s,
        f32t,
        u32t,
        boolt,
    };
    let zero_u = c.uc(0);
    let four_u = c.uc(4);
    let one_u = c.uc(1);
    let two_u = c.uc(2);
    let zero_f = c.fc(0);
    let one_f = c.fc(0x3f80_0000);
    let k255 = c.fc(0x437f_0000);
    let k255_inv = c.fc(0x3b80_8081);
    let scope_wg = c.uc(2); // Workgroup
    let sem = c.uc(0x108); // AcquireRelease | WorkgroupMemory

    let lid = c.s.value(61, v3u, &[local_id]);
    let lx = c.s.value(81, u32t, &[lid, 0]);
    let ly = c.s.value(81, u32t, &[lid, 1]);
    let gid = c.s.value(61, v3u, &[group_id]);
    let gx = c.s.value(81, u32t, &[gid, 0]);
    let gy = c.s.value(81, u32t, &[gid, 1]);
    let ly16 = c.s.value(196, u32t, &[ly, four_u]);
    let idx = c.s.value(128, u32t, &[ly16, lx]);
    let gx16 = c.s.value(196, u32t, &[gx, four_u]);
    let gy16 = c.s.value(196, u32t, &[gy, four_u]);
    let px = c.s.value(128, u32t, &[gx16, lx]);
    let py = c.s.value(128, u32t, &[gy16, ly]);
    let pxi = c.s.value(124, i32t, &[px]);
    let pyi = c.s.value(124, i32t, &[py]);
    let coord = c.s.value(80, v2i, &[pxi, pyi]);
    let dimg = c.s.value(61, img, &[depth_var]);
    let cimg = c.s.value(61, img, &[color_var]);
    let zero_i = c.s.constant(i32t, 0);
    let d4 = c.s.value(95, v4f, &[dimg, coord, 2, zero_i]);
    let c4 = c.s.value(95, v4f, &[cimg, coord, 2, zero_i]);
    let d = c.s.value(81, f32t, &[d4, 0]);
    let r = c.s.value(81, f32t, &[c4, 0]);
    let g = c.s.value(81, f32t, &[c4, 1]);
    let b = c.s.value(81, f32t, &[c4, 2]);
    let valid = c.lt(zero_f, d);
    let m = c.sel_f(valid, one_f, zero_f);
    let rm = c.fmul(r, m);
    let gm = c.fmul(g, m);
    let bm = c.fmul(b, m);
    let q = c.s.value(80, v4f, &[rm, gm, bm, m]);
    let slot = c.s.value(65, p_lds_v, &[lds, idx]);
    op(&mut c.s.body, 62, &[slot, q]);
    c.s.barrier(scope_wg, sem);

    // Phase 1: lanes with x == 0 fold their row (16 slots, in order).
    let x0 = c.s.value(170, boolt, &[lx, zero_u]);
    let merge1 = c.s.branch_if(x0);
    let mut sum = c.s.value(61, v4f, &[slot]);
    for k in 1..16u32 {
        let kc = c.uc(k);
        let at = c.s.value(128, u32t, &[idx, kc]);
        let p = c.s.value(65, p_lds_v, &[lds, at]);
        let v = c.s.value(61, v4f, &[p]);
        sum = c.s.float_value(129, v4f, &[sum, v]);
    }
    op(&mut c.s.body, 62, &[slot, sum]);
    c.s.end_if(merge1);
    c.s.barrier(scope_wg, sem);

    // Phase 2: invocation 0 folds rows 0..15 and finishes the tile.
    let i0 = c.s.value(170, boolt, &[idx, zero_u]);
    let merge2 = c.s.branch_if(i0);
    let mut rows = Vec::new();
    for row in 0..16u32 {
        let at = c.uc(row * 16);
        let p = c.s.value(65, p_lds_v, &[lds, at]);
        rows.push(c.s.value(61, v4f, &[p]));
    }
    let mut t = rows[0];
    for row in &rows[1..15] {
        t = c.s.float_value(129, v4f, &[t, *row]);
    }
    let t_w = c.s.value(81, f32t, &[t, 3]);
    let last_w = c.s.value(81, f32t, &[rows[15], 3]);
    let neg_last = c.fneg(last_w);
    let has = c.gt(t_w, neg_last);
    let total = c.s.float_value(129, v4f, &[t, rows[15]]);
    let sr = c.s.value(81, f32t, &[total, 0]);
    let sg = c.s.value(81, f32t, &[total, 1]);
    let sb = c.s.value(81, f32t, &[total, 2]);
    let sw = c.s.value(81, f32t, &[total, 3]);

    // Record fields: rec[g * 9 + i].
    let nine = c.uc(9);
    let base = c.s.value(132, u32t, &[gx, nine]);
    let field = |c: &mut C<'_>, i: u32| {
        let ic = c.uc(i);
        let at = c.s.value(128, u32t, &[base, ic]);
        let p = c.s.value(65, p_word, &[records, zero_u, at]);
        c.s.value(61, u32t, &[p])
    };
    let dest = field(c, 0);
    let fb = field(c, 1);
    let fl = |c: &mut C<'_>, i: u32| {
        let w = field(c, i);
        c.s.value(124, f32t, &[w])
    };
    let hmin = fl(c, 2);
    let smin = fl(c, 3);
    let vmin = fl(c, 4);
    let hmax = fl(c, 5);
    let smax = fl(c, 6);
    let vmax = fl(c, 7);
    let flags = field(c, 8);

    // Fallback colour: ubyte(n) * (1/255).
    let fbc = |c: &mut C<'_>, sh: u32| {
        let shc = c.uc(sh);
        let s8 = c.s.value(194, u32t, &[fb, shc]);
        let mask = c.uc(0xff);
        let byte = c.s.value(199, u32t, &[s8, mask]);
        let f = c.s.value(112, f32t, &[byte]);
        c.fmul(f, k255_inv)
    };
    let fr = fbc(c, 0);
    let fg = fbc(c, 8);
    let fbl = fbc(c, 16);

    // Mean (linear) and its sRGB encoding.
    let rcp = c.rcp(one_f, sw);
    let mr = c.fmul(sr, rcp);
    let mg = c.fmul(sg, rcp);
    let mb = c.fmul(sb, rcp);
    let er = c.linear_to_srgb(mr);
    let eg = c.linear_to_srgb(mg);
    let eb = c.linear_to_srgb(mb);

    // RGB -> (H, S, V), ISA 0x564..0x5F8.
    let k_two_thirds = c.fc(0x3f2a_aaab);
    let k_neg_third = c.fc(0xbeaa_aaab);
    let k_eps = c.fc(0x2edb_e6ff);
    let k_six = c.fc(0x40c0_0000);
    let neg_one = c.fc(0xbf80_0000);
    let g_lt_b = c.lt(eg, eb);
    let px_ = c.fmax(eg, eb);
    let py_ = c.fmin(eg, eb);
    let pz = c.sel_f(g_lt_b, neg_one, zero_f);
    let pw = c.sel_f(g_lt_b, k_two_thirds, k_neg_third);
    let r_lt_px = c.lt(er, px_);
    let qw_min = c.fmin(er, px_);
    let qx = c.fmax(er, px_);
    let c_min = c.fmin(py_, qw_min);
    let chroma = c.fsub(qx, c_min);
    let denom_v = c.fadd(k_eps, qx);
    let qz = c.sel_f(r_lt_px, pw, pz);
    let qwy = c.fsub(qw_min, py_);
    let rcp_v = c.rcp(one_f, denom_v);
    let six_c = c.fmul(k_six, chroma);
    let denom_h = c.fadd(six_c, k_eps);
    let sat = c.fmul(rcp_v, chroma);
    let rcp_h = c.rcp(one_f, denom_h);
    let hq = c.fmul(qwy, rcp_h);
    let h_raw = c.fadd(hq, qz);
    let hue = c.fabs(h_raw);

    // Range test.
    let t0 = c.lt(hue, hmin);
    let t1 = c.lt(sat, smin);
    let t2 = c.lt(qx, vmin);
    let t3 = c.gt(hue, hmax);
    let t4 = c.gt(sat, smax);
    let t5 = c.gt(qx, vmax);
    let o01 = c.or(t0, t1);
    let o012 = c.or(o01, t2);
    let o0123 = c.or(o012, t3);
    let o01234 = c.or(o0123, t4);
    let outside = c.or(o01234, t5);

    // Clamp path: clamp H,S,V into the record box, HSV -> RGB -> linear.
    let hmn = c.fmin(hmax, hue);
    let hc = c.fmax(hmin, hmn);
    let smn = c.fmin(smax, sat);
    let sc = c.fmax(smin, smn);
    let vmn = c.fmin(vmax, qx);
    let vc = c.fmax(vmin, vmn);
    let a = c.fmul(k_six, hc);
    let m3 = c.fc(0xc040_0000);
    let m4 = c.fc(0xc080_0000);
    let m2 = c.fc(0xc000_0000);
    let two = c.fc(0x4000_0000);
    let a3 = c.fadd(a, m3);
    let a4 = c.fadd(a, m4);
    let a2 = c.fadd(a, m2);
    let ab3 = c.fabs(a3);
    let ab4 = c.fabs(a4);
    let ab2 = c.fabs(a2);
    let rp = c.fadd(neg_one, ab3);
    let n4 = c.fneg(ab4);
    let bp = c.fadd(two, n4);
    let n2 = c.fneg(ab2);
    let gp = c.fadd(two, n2);
    let clamp01 = |c: &mut C<'_>, x: u32| {
        let nan = c.is_nan(x);
        let cl = c.ext(43, &[x, zero_f, one_f]);
        c.sel_f(nan, zero_f, cl)
    };
    let rp = clamp01(c, rp);
    let bp = clamp01(c, bp);
    let gp = clamp01(c, gp);
    let sv = c.fmul(sc, vc);
    let rm1 = c.fadd(neg_one, rp);
    let gm1 = c.fadd(neg_one, gp);
    let bm1 = c.fadd(neg_one, bp);
    let rr = c.fmul(sv, rm1);
    let rr = c.fadd(rr, vc);
    let gg = c.fmul(sv, gm1);
    let gg = c.fadd(gg, vc);
    let bb = c.fmul(sv, bm1);
    let bb = c.fadd(bb, vc);
    let lr = c.srgb_to_linear(rr);
    let lg = c.srgb_to_linear(gg);
    let lb = c.srgb_to_linear(bb);

    // Selection: !has -> fallback; has && !outside -> mean; outside -> clamp
    // path when flag bit 0, else fallback.
    let flag_bit = c.s.value(199, u32t, &[flags, one_u]);
    let clamp_mode = c.s.value(171, boolt, &[flag_bit, zero_u]); // INotEqual
    let use_clamp = c.s.value(167, boolt, &[outside, clamp_mode]);
    let pick = |c: &mut C<'_>, mean: u32, clamped: u32, fallback: u32| {
        let inner = c.sel_f(outside, fallback, mean);
        let inner = c.sel_f(use_clamp, clamped, inner);
        c.sel_f(has, inner, fallback)
    };
    let or_ = pick(c, mr, lr, fr);
    let og = pick(c, mg, lg, fg);
    let ob = pick(c, mb, lb, fbl);
    let b0 = c.byte(or_, zero_f, one_f, k255);
    let b1 = c.byte(og, zero_f, one_f, k255);
    let b2 = c.byte(ob, zero_f, one_f, k255);
    let eight = c.uc(8);
    let sixteen = c.uc(16);
    let alpha = c.uc(0xff00_0000);
    let s1 = c.s.value(196, u32t, &[b1, eight]);
    let s2 = c.s.value(196, u32t, &[b2, sixteen]);
    let p01 = c.s.value(197, u32t, &[b0, s1]);
    let p012 = c.s.value(197, u32t, &[p01, s2]);
    let packed = c.s.value(197, u32t, &[p012, alpha]);

    // Structured-buffer store with the original out-of-range drop.
    let lim_ptr = c.s.value(65, p_pc_u, &[push, zero_u]);
    let lim = c.s.value(61, u32t, &[lim_ptr]);
    let inside = c.s.value(176, boolt, &[dest, lim]);
    let merge3 = c.s.branch_if(inside);
    let out = c.s.value(65, p_word, &[table, zero_u, dest]);
    op(&mut c.s.body, 62, &[out, packed]);
    c.s.end_if(merge3);
    c.s.end_if(merge2);
    let _ = two_u;
    op(&mut s.body, 253, &[]);
    op(&mut s.body, 56, &[]);
    s.finish()
}
