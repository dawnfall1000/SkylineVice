//! SPIR-V lowering of the decoded SR programs (Vulkan compute, 32-lane safe).
//!
//! * One invocation per title lane; the workgroup is exactly one logical wave (the SR programs launch <= 64
//!   threads per group), so scalar state is replicated in every invocation and stays workgroup-uniform.
//! * Wave-wide results (compare masks, `readlane`/`readfirstlane`, EXEC initialisation) are exchanged through
//!   workgroup memory with barriers; no subgroup operation is used, so a 64-lane title wave on a 32-lane device
//!   needs no assumption about the subgroup size.
//! * Control flow is a `pc` state machine (`switch` in a loop) whose selector is derived only from scalar,
//!   workgroup-uniform values, so every barrier is reached uniformly.
//! * LDS is lockstep in a Wave64 but not across two 32-lane subgroups: a workgroup barrier brackets every LDS
//!   write/atomic.
use super::decode::{Enc, Inst, Program, Src, src9};
use super::interp::{Meta, dim_coords, mubuf_dwords};
use super::isa::{VOp, vop_fields};
use super::plan::{Origin, Plan, SampSrc, Site, smem_dwords, smem_fields};
use super::sem::{self, Be, FCmp, SIn, ValuIn};
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, HashMap};

pub const PUSH_USER: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindKind {
    /// read-only `uint[]` (scalar-load backing store of a region)
    Region,
    /// read/write `uint[]` (buffer descriptor target)
    Buffer,
    SampledImage { dim: u8, uint: bool },
    StorageImage { dim: u8, uint: bool },
    /// sampler assembled from constants in the shader (static sampler)
    Sampler { words: [u32; 4] },
    /// sampler read from a descriptor at runtime
    SamplerDesc,
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub binding: u32,
    pub kind: BindKind,
    pub path: String,
}

#[derive(Debug)]
pub struct Lowered {
    pub spirv: Vec<u32>,
    pub bindings: Vec<Binding>,
    /// Push constant dwords: `[0, 16)` user SGPRs, then one stride per `Buffer` binding (in binding order),
    /// then three thread-dimension limits (all-ones when the dispatch is in groups).
    pub push_dwords: u32,
    pub strides_at: u32,
    pub limits_at: u32,
    pub barriers: usize,
}

// ---- SPIR-V opcodes used ---------------------------------------------------------------------------------------
mod op {
    pub const EXT_INST_IMPORT: u16 = 11;
    pub const EXT_INST: u16 = 12;
    pub const MEMORY_MODEL: u16 = 14;
    pub const ENTRY_POINT: u16 = 15;
    pub const EXEC_MODE: u16 = 16;
    pub const CAPABILITY: u16 = 17;
    pub const TYPE_VOID: u16 = 19;
    pub const TYPE_BOOL: u16 = 20;
    pub const TYPE_INT: u16 = 21;
    pub const TYPE_FLOAT: u16 = 22;
    pub const TYPE_VECTOR: u16 = 23;
    pub const TYPE_IMAGE: u16 = 25;
    pub const TYPE_SAMPLER: u16 = 26;
    pub const TYPE_SAMPLED_IMAGE: u16 = 27;
    pub const TYPE_ARRAY: u16 = 28;
    pub const TYPE_RUNTIME_ARRAY: u16 = 29;
    pub const TYPE_STRUCT: u16 = 30;
    pub const TYPE_POINTER: u16 = 32;
    pub const TYPE_FUNCTION: u16 = 33;
    pub const CONSTANT: u16 = 43;
    pub const FUNCTION: u16 = 54;
    pub const FUNCTION_END: u16 = 56;
    pub const VARIABLE: u16 = 59;
    pub const LOAD: u16 = 61;
    pub const STORE: u16 = 62;
    pub const ACCESS_CHAIN: u16 = 65;
    pub const DECORATE: u16 = 71;
    pub const MEMBER_DECORATE: u16 = 72;
    pub const COMPOSITE_CONSTRUCT: u16 = 80;
    pub const COMPOSITE_EXTRACT: u16 = 81;
    pub const SAMPLED_IMAGE: u16 = 86;
    pub const IMAGE_SAMPLE_EXPLICIT_LOD: u16 = 88;
    pub const IMAGE_FETCH: u16 = 95;
    pub const IMAGE_GATHER: u16 = 96;
    pub const IMAGE_READ: u16 = 98;
    pub const IMAGE_WRITE: u16 = 99;
    pub const IMAGE_QUERY_SIZE_LOD: u16 = 103;
    pub const IMAGE_QUERY_SIZE: u16 = 104;
    pub const IMAGE_TEXEL_POINTER: u16 = 60;
    pub const ARRAY_LENGTH: u16 = 68;
    pub const CONVERT_F_TO_U: u16 = 109;
    pub const CONVERT_F_TO_S: u16 = 110;
    pub const CONVERT_S_TO_F: u16 = 111;
    pub const CONVERT_U_TO_F: u16 = 112;
    pub const BITCAST: u16 = 124;
    pub const F_NEGATE: u16 = 127;
    pub const I_ADD: u16 = 128;
    pub const F_ADD: u16 = 129;
    pub const I_SUB: u16 = 130;
    pub const F_SUB: u16 = 131;
    pub const I_MUL: u16 = 132;
    pub const F_MUL: u16 = 133;
    pub const F_DIV: u16 = 136;
    pub const U_MUL_EXTENDED: u16 = 151;
    pub const S_MUL_EXTENDED: u16 = 152;
    pub const BIT_COUNT: u16 = 205;
    pub const BIT_REVERSE: u16 = 204;
    pub const SHIFT_RIGHT_LOGICAL: u16 = 194;
    pub const SHIFT_RIGHT_ARITH: u16 = 195;
    pub const SHIFT_LEFT: u16 = 196;
    pub const BITWISE_OR: u16 = 197;
    pub const BITWISE_XOR: u16 = 198;
    pub const BITWISE_AND: u16 = 199;
    pub const NOT: u16 = 200;
    pub const LOGICAL_NOT: u16 = 168;
    pub const SELECT: u16 = 169;
    pub const I_EQUAL: u16 = 170;
    pub const I_NOT_EQUAL: u16 = 171;
    pub const U_GREATER_THAN: u16 = 172;
    pub const U_LESS_THAN: u16 = 176;
    pub const S_LESS_THAN: u16 = 177;
    pub const F_ORD_EQUAL: u16 = 180;
    pub const F_ORD_LESS_THAN: u16 = 184;
    pub const F_ORD_GREATER_THAN: u16 = 186;
    pub const F_ORD_LESS_EQUAL: u16 = 188;
    pub const F_ORD_GREATER_EQUAL: u16 = 190;
    pub const F_UNORD_NOT_EQUAL: u16 = 183;
    pub const CONTROL_BARRIER: u16 = 224;
    pub const ATOMIC_I_ADD: u16 = 234;
    pub const ATOMIC_OR: u16 = 241;
    pub const LOOP_MERGE: u16 = 246;
    pub const SELECTION_MERGE: u16 = 247;
    pub const LABEL: u16 = 248;
    pub const BRANCH: u16 = 249;
    pub const BRANCH_CONDITIONAL: u16 = 250;
    pub const SWITCH: u16 = 251;
    pub const RETURN: u16 = 253;
    pub const MEMBER_NAME: u16 = 6;
    pub const FLOAT_IS_NAN: u16 = 156;
}
const GLSL_FLOOR: u32 = 8;
const GLSL_CEIL: u32 = 9;
const GLSL_TRUNC: u32 = 3;
const GLSL_ROUND_EVEN: u32 = 2;
const GLSL_FABS: u32 = 4;
const GLSL_SIN: u32 = 13;
const GLSL_COS: u32 = 14;
const GLSL_EXP2: u32 = 29;
const GLSL_LOG2: u32 = 30;
const GLSL_SQRT: u32 = 31;
const GLSL_INVSQRT: u32 = 32;
const GLSL_FMA: u32 = 50;
const GLSL_FIND_ILSB: u32 = 73;
const GLSL_NMIN: u32 = 79;
const GLSL_NMAX: u32 = 80;

fn put(sec: &mut Vec<u32>, opc: u16, ops: &[u32]) {
    sec.push((((ops.len() + 1) as u32) << 16) | u32::from(opc));
    sec.extend_from_slice(ops);
}

fn str_words(text: &str) -> Vec<u32> {
    let mut b = text.as_bytes().to_vec();
    b.push(0);
    while b.len() % 4 != 0 {
        b.push(0);
    }
    b.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// The emitter. `V` of the `Be` impl is an SSA id of a 32-bit unsigned integer.
pub struct Em {
    next: u32,
    caps: Vec<u32>,
    ext: Vec<u32>,
    decor: Vec<u32>,
    types: Vec<u32>,
    vars: Vec<u32>,
    body: Vec<u32>,
    ty: HashMap<String, u32>,
    consts: HashMap<(u32, u32), u32>,
    glsl: u32,
    pub barriers: usize,
    // frequently used type ids
    t_void: u32,
    t_bool: u32,
    t_u32: u32,
    t_f32: u32,
    t_v3u: u32,
    t_v4f: u32,
    t_v4u: u32,
    // registers
    svar: HashMap<u32, u32>,
    vvar: HashMap<u32, u32>,
    scc: u32,
    pc_var: u32,
    lane: u32,
    lid3: u32,
    gid3: u32,
    pc_buf: u32,
    lds: u32,
    wave_tmp: u32,
    lane_tmp: u32,
    par_b: u32,
    par_r: u32,
    cur_block_open: bool,
}

impl Em {
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
    fn ty_cached(&mut self, key: &str, make: impl FnOnce(&mut Self, u32)) -> u32 {
        if let Some(&t) = self.ty.get(key) {
            return t;
        }
        let t = self.id();
        make(self, t);
        self.ty.insert(key.to_string(), t);
        t
    }
    fn konst(&mut self, ty: u32, v: u32) -> u32 {
        if let Some(&c) = self.consts.get(&(ty, v)) {
            return c;
        }
        let c = self.id();
        put(&mut self.types, op::CONSTANT, &[ty, c, v]);
        self.consts.insert((ty, v), c);
        c
    }
    fn ku(&mut self, v: u32) -> u32 {
        let t = self.t_u32;
        self.konst(t, v)
    }
    fn kf(&mut self, v: f32) -> u32 {
        let t = self.t_f32;
        self.konst(t, v.to_bits())
    }
    fn emit(&mut self, opc: u16, ty: u32, ops: &[u32]) -> u32 {
        let r = self.id();
        let mut v = vec![ty, r];
        v.extend_from_slice(ops);
        put(&mut self.body, opc, &v);
        r
    }
    fn emit_void(&mut self, opc: u16, ops: &[u32]) {
        put(&mut self.body, opc, ops);
    }
    fn ptr_ty(&mut self, class: u32, t: u32) -> u32 {
        let key = format!("ptr{class}_{t}");
        self.ty_cached(&key, |s, id| put(&mut s.types, op::TYPE_POINTER, &[id, class, t]))
    }
    fn glsl1(&mut self, inst: u32, a: u32) -> u32 {
        let (g, t) = (self.glsl, self.t_f32);
        let fa = self.bitcast(t, a);
        let r = self.emit(op::EXT_INST, t, &[g, inst, fa]);
        self.bitcast(self.t_u32, r)
    }
    fn bitcast(&mut self, ty: u32, a: u32) -> u32 {
        self.emit(op::BITCAST, ty, &[a])
    }
    fn tf(&mut self, a: u32) -> u32 {
        let t = self.t_f32;
        self.bitcast(t, a)
    }
    fn tu(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.bitcast(t, a)
    }
    fn bool_u(&mut self, c: u32) -> u32 {
        let (one, zero) = (self.ku(1), self.ku(0));
        let t = self.t_u32;
        self.emit(op::SELECT, t, &[c, one, zero])
    }
    fn to_bool(&mut self, a: u32) -> u32 {
        let (z, t) = (self.ku(0), self.t_bool);
        self.emit(op::I_NOT_EQUAL, t, &[a, z])
    }
    fn bin(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let t = self.t_u32;
        self.emit(opc, t, &[a, b])
    }
    fn fbin(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let (fa, fb, t) = (self.tf(a), self.tf(b), self.t_f32);
        let r = self.emit(opc, t, &[fa, fb]);
        if opc == op::F_ADD || opc == op::F_SUB || opc == op::F_MUL {
            put(&mut self.decor, op::DECORATE, &[r, 42]); // NoContraction
        }
        self.tu(r)
    }
    fn gl2(&mut self, inst: u32, a: u32, b: u32) -> u32 {
        let (g, t) = (self.glsl, self.t_f32);
        let (fa, fb) = (self.tf(a), self.tf(b));
        let r = self.emit(op::EXT_INST, t, &[g, inst, fa, fb]);
        self.tu(r)
    }
    fn fcmp_raw(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let (fa, fb, t) = (self.tf(a), self.tf(b), self.t_bool);
        self.emit(opc, t, &[fa, fb])
    }
    fn label(&mut self, l: u32) {
        put(&mut self.body, op::LABEL, &[l]);
        self.cur_block_open = true;
    }
    fn branch(&mut self, l: u32) {
        self.emit_void(op::BRANCH, &[l]);
        self.cur_block_open = false;
    }
    fn cond_branch(&mut self, c: u32, t: u32, f: u32) {
        self.emit_void(op::BRANCH_CONDITIONAL, &[c, t, f]);
        self.cur_block_open = false;
    }
    fn func_var(&mut self, ty: u32, init: Option<u32>) -> u32 {
        let p = self.ptr_ty(7, ty);
        let v = self.id();
        let mut ops = vec![p, v, 7];
        let mut late = None;
        if let Some(i) = init {
            // an OpVariable initialiser must be a constant: a computed value is stored at the creation point
            if self.consts.values().any(|&c| c == i) {
                ops.push(i);
            } else {
                late = Some(i);
            }
        }
        put(&mut self.vars, op::VARIABLE, &ops);
        if let Some(i) = late {
            self.store(v, i);
        }
        v
    }
    fn load(&mut self, ty: u32, ptr: u32) -> u32 {
        self.emit(op::LOAD, ty, &[ptr])
    }
    fn store(&mut self, ptr: u32, v: u32) {
        self.emit_void(op::STORE, &[ptr, v]);
    }
    fn barrier(&mut self) {
        let (s2, sem) = (self.ku(2), self.ku(0x108));
        self.emit_void(op::CONTROL_BARRIER, &[s2, s2, sem]);
        self.barriers += 1;
    }
    /// `if (cond) { body }` with a structured merge.
    fn guarded(&mut self, cond: u32, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let (then_l, merge_l) = (self.id(), self.id());
        self.emit_void(op::SELECTION_MERGE, &[merge_l, 0]);
        self.cond_branch(cond, then_l, merge_l);
        self.label(then_l);
        f(self)?;
        self.branch(merge_l);
        self.label(merge_l);
        Ok(())
    }
    fn sreg(&mut self, r: u32) -> u32 {
        if let Some(&v) = self.svar.get(&r) {
            return v;
        }
        let (z, t) = (self.ku(0), self.t_u32);
        let v = self.func_var(t, Some(z));
        self.svar.insert(r, v);
        v
    }
    fn vreg(&mut self, r: u32) -> u32 {
        if let Some(&v) = self.vvar.get(&r) {
            return v;
        }
        let (z, t) = (self.ku(0), self.t_u32);
        let v = self.func_var(t, Some(z));
        self.vvar.insert(r, v);
        v
    }
    fn sget_reg(&mut self, r: u32) -> u32 {
        let v = self.sreg(r);
        let t = self.t_u32;
        self.load(t, v)
    }
    fn sset_reg(&mut self, r: u32, x: u32) {
        let v = self.sreg(r);
        self.store(v, x);
    }
    fn vget_reg(&mut self, r: u32) -> u32 {
        let v = self.vreg(r);
        let t = self.t_u32;
        self.load(t, v)
    }
    /// PC-mask zero test: wave32 uses the low dword only.
    fn mask_zero(&mut self, base: u32, wave32: bool) -> u32 {
        let lo = self.sget_reg(base);
        let m = if wave32 {
            lo
        } else {
            let hi = self.sget_reg(base + 1);
            self.bin(op::BITWISE_OR, lo, hi)
        };
        let z = self.ku(0);
        let t = self.t_bool;
        self.emit(op::I_EQUAL, t, &[m, z])
    }
    /// per-lane active bit (bool) from the uniform EXEC dwords
    fn lane_active(&mut self) -> u32 {
        let (lo, hi) = (self.sget_reg(126), self.sget_reg(127));
        let (k31, k5, k1) = (self.ku(31), self.ku(5), self.ku(1));
        let lane = self.lane;
        let word_sel = self.bin(op::SHIFT_RIGHT_LOGICAL, lane, k5);
        let w = {
            let c = self.to_bool(word_sel);
            let t = self.t_u32;
            self.emit(op::SELECT, t, &[c, hi, lo])
        };
        let bit = self.bin(op::BITWISE_AND, lane, k31);
        let sh = self.bin(op::SHIFT_RIGHT_LOGICAL, w, bit);
        let b1 = self.bin(op::BITWISE_AND, sh, k1);
        self.to_bool(b1)
    }
    /// per-lane bit of a mask pair
    fn mask_bit(&mut self, base: u32) -> u32 {
        let (lo, hi) = (self.sget_reg(base), self.sget_reg(base + 1));
        let (k31, k5, k1) = (self.ku(31), self.ku(5), self.ku(1));
        let lane = self.lane;
        let word_sel = self.bin(op::SHIFT_RIGHT_LOGICAL, lane, k5);
        let c = self.to_bool(word_sel);
        let t = self.t_u32;
        let w = self.emit(op::SELECT, t, &[c, hi, lo]);
        let bit = self.bin(op::BITWISE_AND, lane, k31);
        let sh = self.bin(op::SHIFT_RIGHT_LOGICAL, w, bit);
        self.bin(op::BITWISE_AND, sh, k1)
    }
    fn ptr_to(&mut self, class: u32, ty: u32, base: u32, idx: &[u32]) -> u32 {
        let p = self.ptr_ty(class, ty);
        let mut ops = vec![base];
        ops.extend_from_slice(idx);
        self.emit(op::ACCESS_CHAIN, p, &ops)
    }
    /// Gather one bit per lane into (lo, hi) dwords. Two barriers; double-buffered (dynamic parity).
    fn ballot(&mut self, bit: u32) -> (u32, u32) {
        let t = self.t_u32;
        let (par_v, k1, k2, z, k5, k31, k0) =
            (self.par_b, self.ku(1), self.ku(2), self.ku(0), self.ku(5), self.ku(31), self.ku(0));
        let par = self.load(t, par_v);
        let nxt = self.bin(op::BITWISE_XOR, par, k1);
        self.store(par_v, nxt);
        let base = self.bin(op::SHIFT_LEFT, par, k1); // slot base 0 or 2
        let lane = self.lane;
        let (wt, ptr_t) = (self.wave_tmp, t);
        // zero the slot (lane 0 and 1)
        let lt2 = {
            let tb = self.t_bool;
            self.emit(op::U_LESS_THAN, tb, &[lane, k2])
        };
        self.guarded(lt2, |s| {
            let i = s.bin(op::I_ADD, base, lane);
            let p = s.ptr_to(4, ptr_t, wt, &[i]);
            s.store(p, z);
            Ok(())
        })
        .unwrap();
        self.barrier();
        let word = self.bin(op::SHIFT_RIGHT_LOGICAL, lane, k5);
        let sh = self.bin(op::BITWISE_AND, lane, k31);
        let shifted = self.bin(op::SHIFT_LEFT, bit, sh);
        let idx = self.bin(op::I_ADD, base, word);
        let p = self.ptr_to(4, t, wt, &[idx]);
        let (s2, sem0) = (self.ku(2), self.ku(0));
        self.emit(op::ATOMIC_OR, t, &[p, s2, sem0, shifted]);
        self.barrier();
        let p0 = self.ptr_to(4, t, wt, &[base]);
        let lo = self.load(t, p0);
        let i1 = self.bin(op::I_ADD, base, k1);
        let p1 = self.ptr_to(4, t, wt, &[i1]);
        let hi = self.load(t, p1);
        let _ = k0;
        (lo, hi)
    }
    /// Value of `vsrc` in lane `l` (uniform index) for every invocation.
    fn read_lane(&mut self, v: u32, l: u32) -> u32 {
        let t = self.t_u32;
        let (par_v, k1, k6, k63) = (self.par_r, self.ku(1), self.ku(6), self.ku(63));
        let par = self.load(t, par_v);
        let nxt = self.bin(op::BITWISE_XOR, par, k1);
        self.store(par_v, nxt);
        let base = self.bin(op::SHIFT_LEFT, par, k6);
        let lane = self.lane;
        let i = self.bin(op::I_ADD, base, lane);
        let lt = self.lane_tmp;
        let p = self.ptr_to(4, t, lt, &[i]);
        self.store(p, v);
        self.barrier();
        let li = self.bin(op::BITWISE_AND, l, k63);
        let j = self.bin(op::I_ADD, base, li);
        let q = self.ptr_to(4, t, lt, &[j]);
        self.load(t, q)
    }
}

impl Be for Em {
    type V = u32;
    fn k(&mut self, x: u32) -> u32 {
        self.ku(x)
    }
    fn add(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::I_ADD, a, b)
    }
    fn sub(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::I_SUB, a, b)
    }
    fn mul(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::I_MUL, a, b)
    }
    fn mulhi_u(&mut self, a: u32, b: u32) -> u32 {
        let st = self.ty_cached("st_u32u32", |s, id| {
            let t = s.t_u32;
            put(&mut s.types, op::TYPE_STRUCT, &[id, t, t]);
        });
        let r = self.emit(op::U_MUL_EXTENDED, st, &[a, b]);
        let t = self.t_u32;
        self.emit(op::COMPOSITE_EXTRACT, t, &[r, 1])
    }
    fn mulhi_s(&mut self, a: u32, b: u32) -> u32 {
        let st = self.ty_cached("st_u32u32", |s, id| {
            let t = s.t_u32;
            put(&mut s.types, op::TYPE_STRUCT, &[id, t, t]);
        });
        let r = self.emit(op::S_MUL_EXTENDED, st, &[a, b]);
        let t = self.t_u32;
        self.emit(op::COMPOSITE_EXTRACT, t, &[r, 1])
    }
    fn and(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::BITWISE_AND, a, b)
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::BITWISE_OR, a, b)
    }
    fn xor(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::BITWISE_XOR, a, b)
    }
    fn not(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.emit(op::NOT, t, &[a])
    }
    fn shl(&mut self, a: u32, n: u32) -> u32 {
        let m = self.ku(31);
        let n = self.bin(op::BITWISE_AND, n, m);
        self.bin(op::SHIFT_LEFT, a, n)
    }
    fn shr(&mut self, a: u32, n: u32) -> u32 {
        let m = self.ku(31);
        let n = self.bin(op::BITWISE_AND, n, m);
        self.bin(op::SHIFT_RIGHT_LOGICAL, a, n)
    }
    fn sar(&mut self, a: u32, n: u32) -> u32 {
        let m = self.ku(31);
        let n = self.bin(op::BITWISE_AND, n, m);
        self.bin(op::SHIFT_RIGHT_ARITH, a, n)
    }
    fn ult(&mut self, a: u32, b: u32) -> u32 {
        let t = self.t_bool;
        let c = self.emit(op::U_LESS_THAN, t, &[a, b]);
        self.bool_u(c)
    }
    fn slt(&mut self, a: u32, b: u32) -> u32 {
        let t = self.t_bool;
        let c = self.emit(op::S_LESS_THAN, t, &[a, b]);
        self.bool_u(c)
    }
    fn eq(&mut self, a: u32, b: u32) -> u32 {
        let t = self.t_bool;
        let c = self.emit(op::I_EQUAL, t, &[a, b]);
        self.bool_u(c)
    }
    fn sel(&mut self, c: u32, a: u32, b: u32) -> u32 {
        let cb = self.to_bool(c);
        let t = self.t_u32;
        self.emit(op::SELECT, t, &[cb, a, b])
    }
    fn brev(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.emit(op::BIT_REVERSE, t, &[a])
    }
    fn ctz(&mut self, a: u32) -> u32 {
        let (g, t) = (self.glsl, self.t_u32);
        self.emit(op::EXT_INST, t, &[g, GLSL_FIND_ILSB, a])
    }
    fn popc(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.emit(op::BIT_COUNT, t, &[a])
    }
    fn fadd(&mut self, a: u32, b: u32) -> u32 {
        self.fbin(op::F_ADD, a, b)
    }
    fn fsub(&mut self, a: u32, b: u32) -> u32 {
        self.fbin(op::F_SUB, a, b)
    }
    fn fmul(&mut self, a: u32, b: u32) -> u32 {
        self.fbin(op::F_MUL, a, b)
    }
    fn ffma(&mut self, a: u32, b: u32, c: u32) -> u32 {
        let (g, t) = (self.glsl, self.t_f32);
        let (fa, fb, fc) = (self.tf(a), self.tf(b), self.tf(c));
        let r = self.emit(op::EXT_INST, t, &[g, GLSL_FMA, fa, fb, fc]);
        self.tu(r)
    }
    fn fmin(&mut self, a: u32, b: u32) -> u32 {
        self.gl2(GLSL_NMIN, a, b)
    }
    fn fmax(&mut self, a: u32, b: u32) -> u32 {
        self.gl2(GLSL_NMAX, a, b)
    }
    fn fneg(&mut self, a: u32) -> u32 {
        let k = self.ku(0x8000_0000);
        self.bin(op::BITWISE_XOR, a, k)
    }
    fn fabs(&mut self, a: u32) -> u32 {
        let k = self.ku(0x7fff_ffff);
        self.bin(op::BITWISE_AND, a, k)
    }
    fn frcp(&mut self, a: u32) -> u32 {
        let one = self.kf(1.0);
        let one_u = self.tu(one);
        self.fbin(op::F_DIV, one_u, a)
    }
    fn frsq(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_INVSQRT, a)
    }
    fn fsqrt(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_SQRT, a)
    }
    fn fexp2(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_EXP2, a)
    }
    fn flog2(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_LOG2, a)
    }
    fn fsin(&mut self, a: u32) -> u32 {
        let tau = self.kf(std::f32::consts::TAU);
        let tau_u = self.tu(tau);
        let x = self.fbin(op::F_MUL, a, tau_u);
        self.glsl1(GLSL_SIN, x)
    }
    fn fcos(&mut self, a: u32) -> u32 {
        let tau = self.kf(std::f32::consts::TAU);
        let tau_u = self.tu(tau);
        let x = self.fbin(op::F_MUL, a, tau_u);
        self.glsl1(GLSL_COS, x)
    }
    fn ffloor(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_FLOOR, a)
    }
    fn fceil(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_CEIL, a)
    }
    fn ftrunc(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_TRUNC, a)
    }
    fn frne(&mut self, a: u32) -> u32 {
        self.glsl1(GLSL_ROUND_EVEN, a)
    }
    fn fcmp(&mut self, c: FCmp, a: u32, b: u32) -> u32 {
        let (opc, neg) = match c {
            FCmp::Lt => (op::F_ORD_LESS_THAN, false),
            FCmp::Eq => (op::F_ORD_EQUAL, false),
            FCmp::Le => (op::F_ORD_LESS_EQUAL, false),
            FCmp::Gt => (op::F_ORD_GREATER_THAN, false),
            FCmp::Ge => (op::F_ORD_GREATER_EQUAL, false),
            FCmp::Lg => {
                let l = self.fcmp_raw(op::F_ORD_LESS_THAN, a, b);
                let g = self.fcmp_raw(op::F_ORD_GREATER_THAN, a, b);
                let (lu, gu) = (self.bool_u(l), self.bool_u(g));
                return self.bin(op::BITWISE_OR, lu, gu);
            }
            FCmp::Nge => (op::F_ORD_GREATER_EQUAL, true),
            FCmp::Ngt => (op::F_ORD_GREATER_THAN, true),
            FCmp::Nle => (op::F_ORD_LESS_EQUAL, true),
            FCmp::Nlt => (op::F_ORD_LESS_THAN, true),
            FCmp::Neq => (op::F_ORD_EQUAL, true),
            FCmp::Nlg => {
                let l = self.fcmp_raw(op::F_ORD_LESS_THAN, a, b);
                let g = self.fcmp_raw(op::F_ORD_GREATER_THAN, a, b);
                let (lu, gu) = (self.bool_u(l), self.bool_u(g));
                let o = self.bin(op::BITWISE_OR, lu, gu);
                let one = self.ku(1);
                return self.bin(op::BITWISE_XOR, o, one);
            }
        };
        let c = self.fcmp_raw(opc, a, b);
        let u = self.bool_u(c);
        if neg {
            let one = self.ku(1);
            self.bin(op::BITWISE_XOR, u, one)
        } else {
            u
        }
    }
    fn f2u(&mut self, a: u32) -> u32 {
        let (tb, tu) = (self.t_bool, self.t_u32);
        let f = self.tf(a);
        let (k0, kmax) = (self.kf(0.0), self.kf(4_294_967_296.0));
        let pos = self.emit(op::F_ORD_GREATER_THAN, tb, &[f, k0]);
        let big = self.emit(op::F_ORD_GREATER_EQUAL, tb, &[f, kmax]);
        // clamp the operand into range so the conversion is defined for every lane
        let safe = {
            let (g, tf) = (self.glsl, self.t_f32);
            let lim = self.kf(4_294_967_040.0);
            let c = self.emit(op::EXT_INST, tf, &[g, GLSL_NMIN, f, lim]);
            let c2 = self.emit(op::EXT_INST, tf, &[g, GLSL_NMAX, c, k0]);
            self.emit(op::CONVERT_F_TO_U, tu, &[c2])
        };
        let (z, m) = (self.ku(0), self.ku(u32::MAX));
        let a1 = self.emit(op::SELECT, tu, &[pos, safe, z]);
        self.emit(op::SELECT, tu, &[big, m, a1])
    }
    fn f2i(&mut self, a: u32) -> u32 {
        let (tb, tu, tf) = (self.t_bool, self.t_u32, self.t_f32);
        let f = self.tf(a);
        let g = self.glsl;
        let (lo, hi) = (self.kf(-2_147_483_648.0), self.kf(2_147_483_520.0));
        let nan = self.emit(op::FLOAT_IS_NAN, tb, &[f]);
        let k0 = self.kf(0.0);
        let f0 = self.emit(op::SELECT, tf, &[nan, k0, f]);
        let c1 = self.emit(op::EXT_INST, tf, &[g, GLSL_NMAX, f0, lo]);
        let c2 = self.emit(op::EXT_INST, tf, &[g, GLSL_NMIN, c1, hi]);
        let ti = self.ty_cached("i32", |s, id| put(&mut s.types, op::TYPE_INT, &[id, 32, 1]));
        let r = self.emit(op::CONVERT_F_TO_S, ti, &[c2]);
        self.bitcast(tu, r)
    }
    fn u2f(&mut self, a: u32) -> u32 {
        let t = self.t_f32;
        let r = self.emit(op::CONVERT_U_TO_F, t, &[a]);
        self.tu(r)
    }
    fn i2f(&mut self, a: u32) -> u32 {
        let (t, ti) = (self.t_f32, self.ty_cached("i32", |s, id| put(&mut s.types, op::TYPE_INT, &[id, 32, 1])));
        let si = self.bitcast(ti, a);
        let r = self.emit(op::CONVERT_S_TO_F, t, &[si]);
        self.tu(r)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Program lowering

struct Res {
    var: u32,
    /// image: (dim code, uint-typed texels, storage)
    img: Option<(u8, bool, bool)>,
}

struct Lw<'a> {
    e: Em,
    plan: &'a Plan,
    meta: &'a Meta,
    wave32: bool,
    regions: BTreeMap<usize, u32>,
    bufs: BTreeMap<String, (u32, u32)>, // key -> (var, stride push index)
    imgs: BTreeMap<String, Res>,
    samps: BTreeMap<String, u32>,
    t_i32: u32,
    stride_at: u32,
    pc_n: u32,
}

fn dyn_unsupported(o: &Origin) -> Result<()> {
    ensure!(o.dyn_load.is_none(), "descriptor selected by a runtime table index (bindless array): the descriptor table producer is replaced instead");
    Ok(())
}

impl<'a> Lw<'a> {
    fn sget(&mut self, s: Src) -> u32 {
        match s {
            Src::S(r) => self.e.sget_reg(r),
            Src::K(lo, _) => self.e.ku(lo),
            Src::Scc => {
                let (t, v) = (self.e.t_u32, self.e.scc);
                self.e.load(t, v)
            }
            Src::Vccz => {
                let c = self.e.mask_zero(106, self.wave32);
                self.e.bool_u(c)
            }
            Src::Execz => {
                let c = self.e.mask_zero(126, self.wave32);
                self.e.bool_u(c)
            }
            Src::Null | Src::V(_) => self.e.ku(0),
        }
    }
    fn shi(&mut self, s: Src) -> u32 {
        match s {
            Src::S(r) => self.e.sget_reg((r + 1).min(127)),
            Src::K(_, hi) => self.e.ku(hi),
            _ => self.e.ku(0),
        }
    }
    fn vsrc(&mut self, s: Src) -> u32 {
        match s {
            Src::V(r) => self.e.vget_reg(r),
            o => self.sget(o),
        }
    }
    fn set_scc(&mut self, v: u32) {
        let p = self.e.scc;
        self.e.store(p, v);
    }
    fn write_mask(&mut self, base: u32, lo: u32, hi: u32) {
        self.e.sset_reg(base, lo);
        if !self.wave32 {
            self.e.sset_reg(base + 1, hi);
        }
    }
    fn fmods(&mut self, x: u32, m: &VOp, k: usize) -> u32 {
        let mut x = x;
        if (m.abs >> k) & 1 == 1 {
            x = Be::fabs(&mut self.e, x);
        }
        if (m.neg >> k) & 1 == 1 {
            x = Be::fneg(&mut self.e, x);
        }
        x
    }
    fn vwrite(&mut self, r: u32, new: u32, active: u32) {
        let v = self.e.vreg(r);
        let (t, tb) = (self.e.t_u32, self.e.t_bool);
        let _ = tb;
        let old = self.e.load(t, v);
        let x = self.e.emit(op::SELECT, t, &[active, new, old]);
        self.e.store(v, x);
    }

    fn inst(&mut self, idx: usize, i: &Inst) -> Result<()> {
        let wd = i.w[0];
        match i.enc {
            Enc::SOPP => {
                if i.name == "s_barrier" {
                    self.e.barrier();
                }
                Ok(())
            }
            Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC => {
                let (a, b): (Src, Src) = match i.enc {
                    Enc::SOP1 => (src9(wd & 0xff, i.lit())?, Src::K(0, 0)),
                    Enc::SOP2 | Enc::SOPC => (src9(wd & 0xff, i.lit())?, src9((wd >> 8) & 0xff, i.lit())?),
                    _ => {
                        let imm = i.simm16() as u16 as i16 as i32 as u32;
                        let k = Src::K(imm, if imm >> 31 != 0 { u32::MAX } else { 0 });
                        if i.name == "s_movk_i32" { (k, Src::K(0, 0)) } else { (Src::S((wd >> 16) & 0x7f), k) }
                    }
                };
                let (a0, b0) = (self.sget(a), self.sget(b));
                if let Some(c) = sem::scmp(&mut self.e, i.name, a0, b0)? {
                    self.set_scc(c);
                    return Ok(());
                }
                let d = (wd >> 16) & 0x7f;
                let (a1, b1) = (self.shi(a), self.shi(b));
                let sc = {
                    let (t, v) = (self.e.t_u32, self.e.scc);
                    self.e.load(t, v)
                };
                let old0 = self.e.sget_reg(d);
                let old1 = self.e.sget_reg((d + 1).min(127));
                let (e0, e1) = (self.e.sget_reg(126), self.e.sget_reg(127));
                let out = sem::salu(&mut self.e, i.name, SIn { a: [a0, a1], b: [b0, b1], scc: sc, old: [old0, old1], exec: [e0, e1] })?
                    .with_context(|| format!("unsupported scalar op {}", i.name))?;
                if out.dwords >= 1 {
                    self.e.sset_reg(d, out.d[0]);
                }
                if out.dwords == 2 {
                    self.e.sset_reg(d + 1, out.d[1]);
                }
                if let Some(x) = out.exec {
                    self.e.sset_reg(126, x[0]);
                    let hi = if self.wave32 { self.e.ku(0) } else { x[1] };
                    self.e.sset_reg(127, hi);
                }
                if let Some(c) = out.scc {
                    self.set_scc(c);
                }
                Ok(())
            }
            Enc::SMEM => self.smem(idx, i),
            Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC => self.valu(i),
            Enc::MUBUF => self.mubuf(idx, i),
            Enc::MIMG => self.mimg(idx, i),
            Enc::DS => self.ds(i),
            Enc::EXP => Ok(()), // the accepted NULL export has no effect
            Enc::FLAT => self.flat(idx, i),
            _ => bail!("unsupported {}", i.name),
        }
    }

    fn smem(&mut self, idx: usize, i: &Inst) -> Result<()> {
        let (_, sd, _, soff) = smem_fields(i);
        let n = smem_dwords(i.name).context("smem")?;
        let Site::SLoad { region, byte, soffset, numeric } = self.plan.sites[idx] else { bail!("no site for {}", i.name) };
        if !numeric {
            return Ok(()); // pointer / descriptor: identity only
        }
        let Some(&var) = self.regions.get(&region) else { bail!("region without binding") };
        let t = self.e.t_u32;
        let base = {
            let b = self.e.ku(byte);
            if soffset.is_some() {
                let d = self.e.sget_reg(soff);
                self.e.bin(op::I_ADD, b, d)
            } else {
                b
            }
        };
        let k2 = self.e.ku(2);
        let w0 = self.e.bin(op::SHIFT_RIGHT_LOGICAL, base, k2);
        let z = self.e.ku(0);
        let len = {
            let tl = self.e.t_u32;
            self.e.emit(op::ARRAY_LENGTH, tl, &[var, 0])
        };
        for k in 0..u32::from(n) {
            let kk = self.e.ku(k);
            let wi = self.e.bin(op::I_ADD, w0, kk);
            let tb = self.e.t_bool;
            let ok = self.e.emit(op::U_LESS_THAN, tb, &[wi, len]);
            let tmp = self.e.func_var(t, Some(z));
            self.e.guarded(ok, |s| {
                let zero = s.ku(0);
                let p = s.ptr_to(12, t, var, &[zero, wi]);
                let x = s.load(t, p);
                s.store(tmp, x);
                Ok(())
            })?;
            let x = self.e.load(t, tmp);
            self.e.sset_reg(sd + k, x);
        }
        Ok(())
    }

    fn valu(&mut self, i: &Inst) -> Result<()> {
        let m = vop_fields(i)?;
        let name = i.name;
        let active_b = self.e.lane_active();
        let t = self.e.t_u32;
        if name == "v_readfirstlane_b32" || name == "v_readlane_b32" {
            let v = self.vsrc(m.src[0]);
            let l = if name == "v_readlane_b32" {
                self.sget(m.src[1])
            } else {
                let (lo, hi) = (self.e.sget_reg(126), self.e.sget_reg(127));
                let cl = Be::ctz(&mut self.e, lo);
                let ch = Be::ctz(&mut self.e, hi);
                let k32 = self.e.ku(32);
                let chh = self.e.bin(op::I_ADD, ch, k32);
                let tb = self.e.t_bool;
                let z = self.e.ku(0);
                let lo_nz = self.e.emit(op::I_NOT_EQUAL, tb, &[lo, z]);
                let hi_nz = self.e.emit(op::I_NOT_EQUAL, tb, &[hi, z]);
                let a = self.e.emit(op::SELECT, t, &[hi_nz, chh, z]);
                self.e.emit(op::SELECT, t, &[lo_nz, cl, a])
            };
            let r = self.e.read_lane(v, l);
            self.e.sset_reg(m.dst, r);
            return Ok(());
        }
        if name == "v_writelane_b32" {
            let l = self.sget(m.src[1]);
            let val = self.sget(m.src[0]);
            let k63 = self.e.ku(63);
            let lm = self.e.bin(op::BITWISE_AND, l, k63);
            let lane = self.e.lane;
            let tb = self.e.t_bool;
            let hit = self.e.emit(op::I_EQUAL, tb, &[lane, lm]);
            self.vwrite(m.dst, val, hit);
            return Ok(());
        }
        let wave_lanes = if self.wave32 { 32 } else { 64 };
        let xfer = if let Some(d) = m.dpp {
            let lane = self.e.lane;
            let exec = [self.e.sget_reg(126), self.e.sget_reg(127)];
            Some(sem::dpp_resolve(&mut self.e, d.ctrl, d.bound_ctrl, d.fi, d.row_mask, d.bank_mask, lane, wave_lanes, exec)?)
        } else if name == "v_permlanex16_b32" {
            let lane = self.e.lane;
            let exec = [self.e.sget_reg(126), self.e.sget_reg(127)];
            let (s1, s2) = (self.sget(m.src[1]), self.sget(m.src[2]));
            let o = i.w[0] >> 11;
            Some(sem::permlanex16_resolve(&mut self.e, s1, s2, o & 1 == 1, (o >> 1) & 1 == 1, lane, exec))
        } else {
            None
        };
        let mut s = [0u32; 3];
        for k in 0..3 {
            let mut x = self.vsrc(m.src[k]);
            if k == 0 {
                if let Some(xf) = xfer {
                    let sh = self.e.read_lane(x, xf.src);
                    let z = self.e.ku(0);
                    x = Be::sel(&mut self.e, xf.valid, sh, z);
                }
            }
            if k < 2 {
                x = sem::sdwa_src(&mut self.e, x, m.ssel[k], m.ssext[k]);
            }
            s[k] = if i.enc == Enc::VOP3P { x } else { self.fmods(x, &m, k) };
        }
        let wen_b = match xfer {
            Some(xf) => {
                let au = self.e.bool_u(active_b);
                let c = Be::and(&mut self.e, au, xf.wen);
                self.e.to_bool(c)
            }
            None => active_b,
        };
        if name.starts_with("v_cmp") {
            let c = sem::vcmp(&mut self.e, name, s[0], s[1])?;
            let cb = self.e.to_bool(c);
            let act = active_b;
            let (one, zero) = (self.e.ku(1), self.e.ku(0));
            let sel = self.e.emit(op::SELECT, t, &[cb, one, zero]);
            let bit = self.e.emit(op::SELECT, t, &[act, sel, zero]);
            let (lo, hi) = self.e.ballot(bit);
            if name.starts_with("v_cmpx_") {
                self.e.sset_reg(126, lo);
                let h = if self.wave32 { self.e.ku(0) } else { hi };
                self.e.sset_reg(127, h);
            } else {
                self.write_mask(m.sdst.unwrap_or(106), lo, hi);
            }
            return Ok(());
        }
        let maskbase = if i.enc == Enc::VOP3 {
            match m.src[2] {
                Src::S(r) => r,
                _ => 106,
            }
        } else {
            106
        };
        let old = {
            let v = self.e.vreg(m.dst);
            self.e.load(t, v)
        };
        let float_out = is_float_dst(name);
        let mut r = match name {
            "v_permlanex16_b32" => s[0],
            "v_movrels_b32" => {
                let Src::V(r0) = m.src[0] else { bail!("v_movrels_b32 source is not a VGPR") };
                let m0 = self.e.sget_reg(124);
                let mut acc = self.e.ku(0);
                for j in 0..super::isa::MOVREL_WINDOW.min(256 - r0) {
                    let v = self.e.vreg(r0 + j);
                    let x = self.e.load(t, v);
                    let kj = self.e.ku(j);
                    let tb = self.e.t_bool;
                    let hit = self.e.emit(op::I_EQUAL, tb, &[m0, kj]);
                    acc = self.e.emit(op::SELECT, t, &[hit, x, acc]);
                }
                acc
            }
            "v_mad_mixlo_f16" | "v_mad_mixhi_f16" => {
                let bit = |x: u32, k: usize| (x >> k) & 1 == 1;
                let (os, ohi) = (i.w[0] >> 11, ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2));
                let (ng, ab) = (i.w[1] >> 29, i.w[0] >> 8);
                sem::mad_mix(
                    &mut self.e,
                    s,
                    [bit(os, 0), bit(os, 1), bit(os, 2)],
                    [bit(ohi, 0), bit(ohi, 1), bit(ohi, 2)],
                    [bit(ng, 0), bit(ng, 1), bit(ng, 2)],
                    [bit(ab, 0), bit(ab, 1), bit(ab, 2)],
                    m.clamp,
                    name == "v_mad_mixhi_f16",
                    old,
                )
            }
            "v_cndmask_b32" => {
                let mb = self.e.mask_bit(maskbase);
                let c = self.e.to_bool(mb);
                self.e.emit(op::SELECT, t, &[c, s[1], s[0]])
            }
            "v_subrev_co_ci_u32" => {
                let mb = self.e.mask_bit(maskbase);
                let d0 = Be::sub(&mut self.e, s[1], s[0]);
                let res = Be::sub(&mut self.e, d0, mb);
                let c1 = Be::ult(&mut self.e, s[1], s[0]);
                let c2 = Be::ult(&mut self.e, d0, mb);
                let c = Be::or(&mut self.e, c1, c2);
                let zero = self.e.ku(0);
                let cbit = self.e.emit(op::SELECT, t, &[active_b, c, zero]);
                let (lo, hi) = self.e.ballot(cbit);
                self.write_mask(m.sdst.unwrap_or(106), lo, hi);
                res
            }
            "v_addc_u32" => {
                let mb = self.e.mask_bit(maskbase);
                let s0 = Be::add(&mut self.e, s[0], s[1]);
                let sum = Be::add(&mut self.e, s0, mb);
                let c1 = Be::ult(&mut self.e, s0, s[0]);
                let c2 = Be::ult(&mut self.e, sum, s0);
                let c = Be::or(&mut self.e, c1, c2);
                let zero = self.e.ku(0);
                let cbit = self.e.emit(op::SELECT, t, &[active_b, c, zero]);
                let (lo, hi) = self.e.ballot(cbit);
                self.write_mask(m.sdst.unwrap_or(106), lo, hi);
                sum
            }
            "v_pk_add_f16" => {
                let opsel = i.w[0] >> 11;
                let opsel_hi = ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2);
                let bit = |x: u32, k: usize| (x >> k) & 1 == 1;
                sem::pk_add_f16_sel(
                    &mut self.e,
                    s[0],
                    s[1],
                    [bit(opsel, 0), bit(opsel, 1)],
                    [bit(opsel_hi, 0), bit(opsel_hi, 1)],
                    [bit(i.w[1] >> 29, 0), bit(i.w[1] >> 29, 1)],
                    [bit(i.w[0] >> 8, 0), bit(i.w[0] >> 8, 1)],
                )
            }
            _ => match sem::valu(&mut self.e, name, ValuIn { s, old })? {
                Some(x) => x,
                None => bail!("unsupported VALU {name}"),
            },
        };
        if float_out {
            if m.omod != 0 {
                let k = self.e.kf(match m.omod { 1 => 2.0, 2 => 4.0, _ => 0.5 });
                let ku = self.e.tu(k);
                r = Be::fmul(&mut self.e, r, ku);
            }
            if m.clamp {
                let (k0, k1) = (self.e.kf(0.0), self.e.kf(1.0));
                let (k0u, k1u) = (self.e.tu(k0), self.e.tu(k1));
                let a = Be::fmin(&mut self.e, r, k1u);
                let c = Be::fmax(&mut self.e, a, k0u);
                let eqself = Be::fcmp(&mut self.e, FCmp::Eq, r, r);
                r = Be::sel(&mut self.e, eqself, c, k0u);
            }
        } else if name.starts_with("v_mad_mix") && m.omod == 0 {
        } else if name == "v_pk_add_f16" && m.omod == 0 {
            if m.clamp {
                r = sem::pk_clamp_f16(&mut self.e, r);
            }
        } else if m.clamp || m.omod != 0 {
            bail!("clamp/omod on non-float op {name}");
        }
        r = sem::sdwa_dst(&mut self.e, r, old, m.dsel, m.dunused);
        self.vwrite(m.dst, r, wen_b);
        Ok(())
    }

    fn buf_binding(&mut self, idx: usize) -> Result<(u32, u32)> {
        let Site::Buf { origin } = self.plan.sites[idx] else { bail!("no buffer site") };
        dyn_unsupported(&origin)?;
        let key = self.plan.origin_path(origin);
        self.bufs.get(&key).copied().context("buffer without binding")
    }

    fn mubuf(&mut self, idx: usize, i: &Inst) -> Result<()> {
        let wd = i.w[0];
        let w1 = i.w[1];
        let (off, offen, idxen) = (wd & 0xfff, (wd >> 12) & 1 == 1, (wd >> 13) & 1 == 1);
        let glc = (wd >> 14) & 1 == 1;
        let (vaddr, vdata) = (w1 & 0xff, (w1 >> 8) & 0xff);
        let (var, stride_ix) = self.buf_binding(idx)?;
        let t = self.e.t_u32;
        let soffset = {
            let s = src9((w1 >> 24) & 0xff, None)?;
            self.sget(s)
        };
        let stride = {
            let (pc, k) = (self.e.pc_buf, self.e.ku(stride_ix));
            let z = self.e.ku(0);
            let p = self.e.ptr_to(9, t, pc, &[z, k]);
            self.e.load(t, p)
        };
        let name = i.name;
        let nd = mubuf_dwords(name) as u32;
        let store = name.contains("store");
        let mut r = vaddr;
        let index = if idxen {
            let x = self.e.vget_reg(r);
            r += 1;
            x
        } else {
            self.e.ku(0)
        };
        let voff = if offen { self.e.vget_reg(r) } else { self.e.ku(0) };
        let a0 = Be::mul(&mut self.e, index, stride);
        let a1 = Be::add(&mut self.e, a0, voff);
        let koff = self.e.ku(off);
        let a2 = Be::add(&mut self.e, a1, koff);
        let addr = Be::add(&mut self.e, a2, soffset);
        let k2 = self.e.ku(2);
        let word = self.e.bin(op::SHIFT_RIGHT_LOGICAL, addr, k2);
        let len = self.e.emit(op::ARRAY_LENGTH, t, &[var, 0]);
        let active = self.e.lane_active();
        let tb = self.e.t_bool;
        let last = {
            let kn = self.e.ku(nd - 1);
            self.e.bin(op::I_ADD, word, kn)
        };
        let in_range = self.e.emit(op::U_LESS_THAN, tb, &[last, len]);
        let both = {
            let (a, b) = (self.e.to_bool_u(active), self.e.to_bool_u(in_range));
            let c = self.e.bin(op::BITWISE_AND, a, b);
            self.e.to_bool(c)
        };
        let z = self.e.ku(0);
        if store {
            let mut vals = vec![];
            for k in 0..nd {
                vals.push(self.e.vget_reg(vdata + k));
            }
            self.e.guarded(both, |s| {
                for (k, v) in vals.iter().enumerate() {
                    let kk = s.ku(k as u32);
                    let wi = s.bin(op::I_ADD, word, kk);
                    let zero = s.ku(0);
                    let p = s.ptr_to(12, t, var, &[zero, wi]);
                    s.store(p, *v);
                }
                Ok(())
            })?;
            return Ok(());
        }
        if name == "buffer_atomic_add" {
            let dv = self.e.vget_reg(vdata);
            let old = self.e.vget_reg(vdata);
            let tmp = self.e.func_var(t, Some(old));
            self.e.guarded(both, |s| {
                let zero = s.ku(0);
                let p = s.ptr_to(12, t, var, &[zero, word]);
                let (sc, sm) = (s.ku(1), s.ku(0)); // Device scope, relaxed
                let prev = s.emit(op::ATOMIC_I_ADD, t, &[p, sc, sm, dv]);
                if glc {
                    s.store(tmp, prev);
                }
                Ok(())
            })?;
            let x = self.e.load(t, tmp);
            self.e.store_vreg(vdata, x);
            return Ok(());
        }
        // loads: inactive lanes keep the old value, active out-of-range lanes read zero
        let is_ushort = name == "buffer_load_ushort";
        let mut tmps = vec![];
        for k in 0..nd {
            let old = self.e.vget_reg(vdata + k);
            let init = self.e.emit(op::SELECT, t, &[active, z, old]);
            tmps.push(self.e.func_var(t, Some(init)));
        }
        let tmps2 = tmps.clone();
        self.e.guarded(both, |s| {
            for (k, tmp) in tmps2.iter().enumerate() {
                let kk = s.ku(k as u32);
                let wi = s.bin(op::I_ADD, word, kk);
                let zero = s.ku(0);
                let p = s.ptr_to(12, t, var, &[zero, wi]);
                let mut x = s.load(t, p);
                if is_ushort {
                    let (k1, k16, kff) = (s.ku(2), s.ku(16), s.ku(0xffff));
                    let hi = s.bin(op::BITWISE_AND, addr, k1);
                    let k3 = s.ku(3);
                    let sh = s.bin(op::SHIFT_LEFT, hi, k3);
                    let _ = k16;
                    let y = s.bin(op::SHIFT_RIGHT_LOGICAL, x, sh);
                    x = s.bin(op::BITWISE_AND, y, kff);
                }
                s.store(*tmp, x);
            }
            Ok(())
        })?;
        for (k, tmp) in tmps.iter().enumerate() {
            let x = self.e.load(t, *tmp);
            self.e.store_vreg(vdata + k as u32, x);
        }
        Ok(())
    }

    fn flat(&mut self, idx: usize, i: &Inst) -> Result<()> {
        let Site::Flat { region } = self.plan.sites[idx] else { bail!("no flat site") };
        let Some(&var) = self.regions.get(&region) else { bail!("flat region without binding") };
        let (vaddr, vdst) = (i.w[1] & 0xff, (i.w[1] >> 24) & 0xff);
        let n = super::plan::flat_dwords(i.name) as u32;
        let off = super::plan::flat_offset(i);
        let t = self.e.t_u32;
        let tb = self.e.t_bool;
        let active = self.e.lane_active();
        let a = self.e.vget_reg(vaddr);
        let koff = self.e.ku(off as u32);
        let byte = self.e.bin(op::I_ADD, a, koff);
        // negative byte offsets (wrap-around of the 32-bit sum with a negative immediate) read zero
        let kmax = self.e.ku(0x8000_0000);
        let nonneg = self.e.emit(op::U_LESS_THAN, tb, &[byte, kmax]);
        let k2 = self.e.ku(2);
        let word = self.e.bin(op::SHIFT_RIGHT_LOGICAL, byte, k2);
        let len = self.e.emit(op::ARRAY_LENGTH, t, &[var, 0]);
        let kn = self.e.ku(n - 1);
        let last = self.e.bin(op::I_ADD, word, kn);
        let in_range = self.e.emit(op::U_LESS_THAN, tb, &[last, len]);
        let go = {
            let (x, y, z) = (self.e.to_bool_u(active), self.e.to_bool_u(in_range), self.e.to_bool_u(nonneg));
            let c = self.e.bin(op::BITWISE_AND, x, y);
            let c = self.e.bin(op::BITWISE_AND, c, z);
            self.e.to_bool(c)
        };
        let mut tmps = vec![];
        let z0 = self.e.ku(0);
        for k in 0..n {
            let old = self.e.vget_reg(vdst + k);
            let init = self.e.emit(op::SELECT, t, &[active, z0, old]);
            tmps.push(self.e.func_var(t, Some(init)));
        }
        let tmps2 = tmps.clone();
        self.e.guarded(go, |s| {
            for (k, tmp) in tmps2.iter().enumerate() {
                let kk = s.ku(k as u32);
                let wi = s.bin(op::I_ADD, word, kk);
                let zero = s.ku(0);
                let p = s.ptr_to(12, t, var, &[zero, wi]);
                let x = s.load(t, p);
                s.store(*tmp, x);
            }
            Ok(())
        })?;
        for (k, tmp) in tmps.iter().enumerate() {
            let x = self.e.load(t, *tmp);
            self.e.store_vreg(vdst + k as u32, x);
        }
        Ok(())
    }

    fn ds(&mut self, i: &Inst) -> Result<()> {
        let (o0, o1) = (i.w[0] & 0xff, (i.w[0] >> 8) & 0xff);
        let off16 = i.w[0] & 0xffff;
        let (addr, d0, d1, vdst) = (i.w[1] & 0xff, (i.w[1] >> 8) & 0xff, (i.w[1] >> 16) & 0xff, (i.w[1] >> 24) & 0xff);
        ensure!((i.w[0] >> 17) & 1 == 0, "GDS access in {}", i.name);
        let name = i.name;
        let t = self.e.t_u32;
        let lds = self.e.lds;
        let write = name.contains("write") || name.contains("add") || name.contains("or");
        if write {
            self.e.barrier();
        }
        let active = self.e.lane_active();
        let a = self.e.vget_reg(addr);
        let lane = self.e.lane;
        let k2 = self.e.ku(2);
        let nlds = self.meta.lds_dwords + 1;
        let kn = self.e.ku(nlds);
        let tb = self.e.t_bool;
        let wi_of = |s: &mut Em, byte: u32| -> u32 {
            let b = s.bin(op::I_ADD, a, byte);
            s.bin(op::SHIFT_RIGHT_LOGICAL, b, k2)
        };
        let addtid_base = |s: &mut Em, off: u32| -> u32 {
            let m0 = s.sget_reg(124);
            let km = s.ku(0xffff);
            let b = s.bin(op::BITWISE_AND, m0, km);
            let ko = s.ku(off);
            let ln4 = {
                let k4 = s.ku(4);
                s.bin(op::I_MUL, lane, k4)
            };
            let x = s.bin(op::I_ADD, b, ko);
            s.bin(op::I_ADD, x, ln4)
        };
        // (word index, ds value source / destination) per access
        match name {
            "ds_read_b32" | "ds_read_addtid_b32" | "ds_read2_b32" => {
                let accs: Vec<(u32, u32)> = if name == "ds_read2_b32" {
                    let (k0, k1) = (self.e.ku(o0 * 4), self.e.ku(o1 * 4));
                    vec![(wi_of(&mut self.e, k0), vdst), (wi_of(&mut self.e, k1), vdst + 1)]
                } else if name == "ds_read_addtid_b32" {
                    let b = addtid_base(&mut self.e, off16);
                    let w = self.e.bin(op::SHIFT_RIGHT_LOGICAL, b, k2);
                    vec![(w, vdst)]
                } else {
                    let ko = self.e.ku(off16);
                    vec![(wi_of(&mut self.e, ko), vdst)]
                };
                for (wi, dst) in accs {
                    let in_range = self.e.emit(op::U_LESS_THAN, tb, &[wi, kn]);
                    let old = {
                        // active lanes read 0 out of range, inactive lanes keep their value
                        let o = self.e.vget_reg(dst);
                        let z0 = self.e.ku(0);
                        self.e.emit(op::SELECT, t, &[active, z0, o])
                    };
                    let ok_and = {
                        let (x, y) = (self.e.to_bool_u(active), self.e.to_bool_u(in_range));
                        let c = self.e.bin(op::BITWISE_AND, x, y);
                        self.e.to_bool(c)
                    };
                    let tmp = self.e.func_var(t, Some(old));
                    self.e.guarded(ok_and, |s| {
                        let zero = s.ku(0);
                        let _ = zero;
                        let p = s.ptr_to(4, t, lds, &[wi]);
                        let x = s.load(t, p);
                        s.store(tmp, x);
                        Ok(())
                    })?;
                    let x = self.e.load(t, tmp);
                    self.e.store_vreg(dst, x);
                }
            }
            _ => {
                // writes and atomics
                let rtn = name.ends_with("rtn_u32");
                let accs: Vec<(u32, u32)> = match name {
                    "ds_write2_b32" => {
                        let (k0, k1) = (self.e.ku(o0 * 4), self.e.ku(o1 * 4));
                        vec![(wi_of(&mut self.e, k0), d0), (wi_of(&mut self.e, k1), d1)]
                    }
                    "ds_write_b64" => {
                        let ko = self.e.ku(off16);
                        let w0 = wi_of(&mut self.e, ko);
                        let one = self.e.ku(1);
                        let w1 = self.e.bin(op::I_ADD, w0, one);
                        vec![(w0, d0), (w1, d0 + 1)]
                    }
                    "ds_write_addtid_b32" => {
                        let b = addtid_base(&mut self.e, off16);
                        let w = self.e.bin(op::SHIFT_RIGHT_LOGICAL, b, k2);
                        vec![(w, d0)]
                    }
                    _ => {
                        let ko = self.e.ku(off16);
                        vec![(wi_of(&mut self.e, ko), d0)]
                    }
                };
                for (wi, src) in accs {
                    let in_range = self.e.emit(op::U_LESS_THAN, tb, &[wi, kn]);
                    let val = self.e.vget_reg(src);
                    let ok_and = {
                        let (x, y) = (self.e.to_bool_u(active), self.e.to_bool_u(in_range));
                        let c = self.e.bin(op::BITWISE_AND, x, y);
                        self.e.to_bool(c)
                    };
                    let old = if rtn {
                        let o = self.e.vget_reg(vdst);
                        let z0 = self.e.ku(0);
                        self.e.emit(op::SELECT, t, &[active, z0, o])
                    } else {
                        self.e.ku(0)
                    };
                    let tmp = self.e.func_var(t, Some(old));
                    self.e.guarded(ok_and, |s| {
                        let p = s.ptr_to(4, t, lds, &[wi]);
                        match name {
                            "ds_add_u32" | "ds_add_rtn_u32" => {
                                let (sc, sm) = (s.ku(2), s.ku(0));
                                let prev = s.emit(op::ATOMIC_I_ADD, t, &[p, sc, sm, val]);
                                s.store(tmp, prev);
                            }
                            "ds_or_b32" => {
                                let (sc, sm) = (s.ku(2), s.ku(0));
                                s.emit(op::ATOMIC_OR, t, &[p, sc, sm, val]);
                            }
                            _ => s.store(p, val),
                        }
                        Ok(())
                    })?;
                    if rtn {
                        let x = self.e.load(t, tmp);
                        self.e.store_vreg(vdst, x);
                    }
                }
                self.e.barrier();
            }
        }
        Ok(())
    }

    fn mimg(&mut self, idx: usize, i: &Inst) -> Result<()> {
        let wd = i.w[0];
        let w1 = i.w[1];
        ensure!((wd >> 17) & 1 == 0, "d16 image access");
        let dim = ((wd >> 3) & 7) as u8;
        ensure!(matches!(dim, 0 | 1 | 2 | 5), "unsupported image dim {dim}");
        let dmask = (wd >> 8) & 0xf;
        let (vaddr0, vdata) = (w1 & 0xff, (w1 >> 8) & 0xff);
        let nsa = (wd >> 1) & 3;
        let mut av = [vaddr0, 0, 0, 0, 0];
        if nsa > 0 {
            for k in 0..4 {
                av[1 + k] = (i.w[2] >> (8 * k)) & 0xff;
            }
        }
        let Site::Img { origin, samp } = self.plan.sites[idx] else { bail!("no image site") };
        dyn_unsupported(&origin)?;
        let key = self.plan.origin_path(origin);
        let (ivar, (_, uint, storage)) = {
            let r = self.imgs.get(&key).context("image without binding")?;
            (r.var, r.img.context("image info")?)
        };
        let name = i.name;
        let nc = dim_coords(dim);
        let glc = (wd >> 13) & 1 == 1;
        let arrayed = dim == 5;
        let (t, tf, tb) = (self.e.t_u32, self.e.t_f32, self.e.t_bool);
        let t_i = self.t_i32;
        let active = self.e.lane_active();
        let addr = |s: &mut Self, k: usize| -> u32 {
            let r = if nsa > 0 { av[k.min(4)] } else { vaddr0 + k as u32 };
            s.e.vget_reg(r)
        };
        // image value type
        let tsamp = if uint { t } else { tf };
        let img_ty = self.image_type(dim, uint, storage);
        let iv = self.e.load(img_ty, ivar);
        let vec_i = |s: &mut Self, n: usize| -> u32 { s.vec_ty("i32", t_i, n) };
        let vec_f = |s: &mut Self, n: usize| -> u32 { s.vec_ty("f32", tf, n) };
        let ncoord = nc;
        let mut tmps: Vec<u32> = vec![];
        let ncomp_out = if name.starts_with("image_gather4") { 4 } else { dmask.count_ones() as usize };
        for k in 0..ncomp_out {
            let old = self.e.vget_reg(vdata + k as u32);
            tmps.push(self.e.func_var(t, Some(old)));
        }
        match name {
            "image_load" | "image_store" | "image_atomic_or" => {
                let mut cs = vec![];
                for k in 0..ncoord {
                    let a = addr(self, k);
                    cs.push(self.e.bitcast(t_i, a));
                }
                let ctype = vec_i(self, ncoord);
                let coord = if ncoord == 1 { cs[0] } else { self.e.emit(op::COMPOSITE_CONSTRUCT, ctype, &cs) };
                // bounds
                let size_ty = if ncoord == 1 || (ncoord == 2 && dim == 0) { t_i } else { vec_i(self, if arrayed { 3 } else { ncoord }) };
                let size = if storage {
                    self.e.emit(op::IMAGE_QUERY_SIZE, size_ty, &[iv])
                } else {
                    let l0 = self.e.ku(0);
                    self.e.emit(op::IMAGE_QUERY_SIZE_LOD, size_ty, &[iv, l0])
                };
                let mut ok = self.e.ku(1);
                for k in 0..ncoord {
                    let sz = if ncoord == 1 { size } else { self.e.emit(op::COMPOSITE_EXTRACT, t_i, &[size, k as u32]) };
                    let (szu, cu) = (self.e.bitcast(t, sz), self.e.bitcast(t, cs[k]));
                    let lt = self.e.emit(op::U_LESS_THAN, tb, &[cu, szu]);
                    let b = self.e.bool_u(lt);
                    ok = self.e.bin(op::BITWISE_AND, ok, b);
                }
                let okb = self.e.to_bool(ok);
                let go = {
                    let (x, y) = (self.e.to_bool_u(active), self.e.to_bool_u(okb));
                    let c = self.e.bin(op::BITWISE_AND, x, y);
                    self.e.to_bool(c)
                };
                let v4 = if uint { self.e.t_v4u } else { self.e.t_v4f };
                if name == "image_load" {
                    let tmps2 = tmps.clone();
                    let z = self.e.ku(0);
                    for (k, tmp) in tmps.iter().enumerate() {
                        let old = self.e.vget_reg(vdata + k as u32);
                        let init = self.e.emit(op::SELECT, t, &[active, z, old]);
                        self.e.store(*tmp, init);
                    }
                    self.e.guarded(go, |s| {
                        let texel = if storage {
                            s.emit(op::IMAGE_READ, v4, &[iv, coord])
                        } else {
                            let l0 = s.ku(0);
                            s.emit(op::IMAGE_FETCH, v4, &[iv, coord, 2, l0])
                        };
                        let mut o = 0;
                        for comp in 0..4u32 {
                            if (dmask >> comp) & 1 == 1 {
                                let c = s.emit(op::COMPOSITE_EXTRACT, tsamp, &[texel, comp]);
                                let u = if uint { c } else { s.bitcast(t, c) };
                                s.store(tmps2[o], u);
                                o += 1;
                            }
                        }
                        Ok(())
                    })?;
                } else if name == "image_store" {
                    ensure!(storage, "store to a sampled image binding");
                    let mut vals = [self.e.ku(0); 4];
                    let mut o = 0;
                    for comp in 0..4 {
                        if (dmask >> comp) & 1 == 1 {
                            vals[comp] = self.e.vget_reg(vdata + o);
                            o += 1;
                        }
                    }
                    let comps: Vec<u32> = vals.iter().map(|&u| if uint { u } else { self.e.bitcast(tf, u) }).collect();
                    let texel = self.e.emit(op::COMPOSITE_CONSTRUCT, v4, &comps);
                    self.e.guarded(go, |s| {
                        s.emit_void(op::IMAGE_WRITE, &[iv, coord, texel]);
                        Ok(())
                    })?;
                } else {
                    ensure!(storage && uint, "image atomic needs a uint storage image");
                    let val = self.e.vget_reg(vdata);
                    let old = self.e.vget_reg(vdata);
                    self.e.store(tmps[0], old);
                    let tmp0 = tmps[0];
                    let pty = self.e.ptr_ty(11, t);
                    self.e.guarded(go, |s| {
                        let z = s.ku(0);
                        let ip = s.emit(op::IMAGE_TEXEL_POINTER, pty, &[ivar, coord, z]);
                        let (sc, sm) = (s.ku(1), s.ku(0));
                        let prev = s.emit(op::ATOMIC_OR, t, &[ip, sc, sm, val]);
                        if glc {
                            s.store(tmp0, prev);
                        }
                        Ok(())
                    })?;
                }
            }
            "image_get_resinfo" => {
                let lod = addr(self, 0);
                let size_ty = if ncoord == 1 || dim == 0 { t_i } else { vec_i(self, if arrayed { 3 } else { ncoord }) };
                let go = active;
                let tmps2 = tmps.clone();
                let z = self.e.ku(0);
                let _ = z;
                let size = if storage {
                    self.e.emit(op::IMAGE_QUERY_SIZE, size_ty, &[iv])
                } else {
                    self.e.emit(op::IMAGE_QUERY_SIZE_LOD, size_ty, &[iv, lod])
                };
                let ncomps = if dim == 0 { 1 } else if dim == 1 { 2 } else { 3 };
                let mut sz = vec![];
                for k in 0..ncomps {
                    let c = if ncomps == 1 { size } else { self.e.emit(op::COMPOSITE_EXTRACT, t_i, &[size, k as u32]) };
                    sz.push(self.e.bitcast(t, c));
                }
                let one = self.e.ku(1);
                while sz.len() < 4 {
                    sz.push(one);
                }
                let mut o = 0;
                for comp in 0..4usize {
                    if (dmask >> comp) & 1 == 1 {
                        let old = self.e.vget_reg(vdata + o as u32);
                        let x = self.e.emit(op::SELECT, t, &[go, sz[comp], old]);
                        self.e.store(tmps2[o], x);
                        o += 1;
                    }
                }
            }
            _ => {
                // sampling family
                ensure!(!storage, "sampling a storage image binding");
                let sk = match samp.context("sampling instruction without sampler")? {
                    SampSrc::Const(w) => format!("const:{:08x}{:08x}{:08x}{:08x}", w[0], w[1], w[2], w[3]),
                    SampSrc::Desc(o) => {
                        dyn_unsupported(&o)?;
                        self.plan.origin_path(o)
                    }
                };
                let sv = *self.samps.get(&sk).context("sampler without binding")?;
                let t_s = self.sampler_type();
                let sampler = self.e.load(t_s, sv);
                let sit = self.sampled_image_type(dim, uint);
                let mut cs = vec![];
                for k in 0..ncoord {
                    let a = addr(self, k);
                    cs.push(self.e.tf(a));
                }
                let ctype = vec_f(self, ncoord);
                let coord = if ncoord == 1 { cs[0] } else { self.e.emit(op::COMPOSITE_CONSTRUCT, ctype, &cs) };
                let v4 = if uint { self.e.t_v4u } else { self.e.t_v4f };
                let tmps2 = tmps.clone();
                let z = self.e.ku(0);
                for (k, tmp) in tmps.iter().enumerate() {
                    let old = self.e.vget_reg(vdata + k as u32);
                    let init = self.e.emit(op::SELECT, t, &[active, z, old]);
                    self.e.store(*tmp, init);
                }
                let lod = if name == "image_sample_l" {
                    let a = addr(self, ncoord);
                    self.e.tf(a)
                } else {
                    self.e.kf(0.0)
                };
                let gather = name.starts_with("image_gather4");
                let comp = dmask.trailing_zeros();
                self.e.guarded(active, |s| {
                    let si = s.emit(op::SAMPLED_IMAGE, sit, &[iv, sampler]);
                    if gather {
                        let kc = s.ku(comp);
                        let texel = s.emit(op::IMAGE_GATHER, v4, &[si, coord, kc]);
                        for k in 0..4u32 {
                            let c = s.emit(op::COMPOSITE_EXTRACT, tsamp, &[texel, k]);
                            let u = if uint { c } else { s.bitcast(t, c) };
                            s.store(tmps2[k as usize], u);
                        }
                    } else {
                        let texel = s.emit(op::IMAGE_SAMPLE_EXPLICIT_LOD, v4, &[si, coord, 2, lod]);
                        let mut o = 0;
                        for c4 in 0..4u32 {
                            if (dmask >> c4) & 1 == 1 {
                                let c = s.emit(op::COMPOSITE_EXTRACT, tsamp, &[texel, c4]);
                                let u = if uint { c } else { s.bitcast(t, c) };
                                s.store(tmps2[o], u);
                                o += 1;
                            }
                        }
                    }
                    Ok(())
                })?;
            }
        }
        for (k, tmp) in tmps.iter().enumerate() {
            let x = self.e.load(t, *tmp);
            self.e.store_vreg(vdata + k as u32, x);
        }
        Ok(())
    }

    fn vec_ty(&mut self, name: &str, comp: u32, n: usize) -> u32 {
        let key = format!("v{n}{name}");
        self.e.ty_cached(&key, |s, id| put(&mut s.types, op::TYPE_VECTOR, &[id, comp, n as u32]))
    }
    fn sampler_type(&mut self) -> u32 {
        self.e.ty_cached("sampler", |s, id| put(&mut s.types, op::TYPE_SAMPLER, &[id]))
    }
    fn image_type(&mut self, dim: u8, uint: bool, storage: bool) -> u32 {
        let sampled_ty = if uint { self.e.t_u32 } else { self.e.t_f32 };
        let (spv_dim, arrayed) = match dim {
            0 => (0, 0),
            1 => (1, 0),
            2 => (2, 0),
            _ => (1, 1),
        };
        let key = format!("img{dim}_{uint}_{storage}");
        self.e.ty_cached(&key, |s, id| {
            // uint storage images are R32_UINT (the only atomic-capable format; the engine uses them for bit masks)
            let fmt = if storage && uint { 33 } else { 0 };
            put(&mut s.types, op::TYPE_IMAGE, &[id, sampled_ty, spv_dim, 0, arrayed, 0, if storage { 2 } else { 1 }, fmt])
        })
    }
    fn sampled_image_type(&mut self, dim: u8, uint: bool) -> u32 {
        let it = self.image_type(dim, uint, false);
        let key = format!("simg{dim}_{uint}");
        self.e.ty_cached(&key, |s, id| put(&mut s.types, op::TYPE_SAMPLED_IMAGE, &[id, it]))
    }
}

fn is_float_dst(name: &str) -> bool {
    (name.ends_with("_f32") && !name.starts_with("v_cvt_u32") && !name.starts_with("v_cvt_i32") && !name.starts_with("v_cvt_flr"))
        || name.starts_with("v_cube")
}

impl Em {
    fn to_bool_u(&mut self, b: u32) -> u32 {
        self.bool_u(b)
    }
    fn store_vreg(&mut self, r: u32, x: u32) {
        let v = self.vreg(r);
        self.store(v, x);
    }
}

// ---------------------------------------------------------------------------------------------------------------

pub fn lower(
    prog: &Program,
    plan: &Plan,
    end_pc: u32,
    meta: &Meta,
    uint_hints: &BTreeMap<String, bool>,
) -> Result<Lowered> {
    let n_ins = prog.ins.iter().take_while(|i| i.pc < end_pc).count();
    let n_lanes = meta.workgroup[0] * meta.workgroup[1] * meta.workgroup[2];
    ensure!((1..=64).contains(&n_lanes), "workgroup larger than one logical wave");
    ensure!(meta.user_dwords <= PUSH_USER, "too many user SGPRs");
    // ---- resource scan
    let mut buf_keys: Vec<String> = vec![];
    if meta.debug_dump {
        buf_keys.push("DEBUG".into());
    }
    let mut img_use: BTreeMap<String, (u8, bool, bool)> = BTreeMap::new(); // dim, storage, sampled
    let mut samp_keys: BTreeMap<String, BindKind> = BTreeMap::new();
    let mut atomic_imgs: std::collections::BTreeSet<String> = Default::default();
    for idx in 0..n_ins {
        let i = &prog.ins[idx];
        match plan.sites[idx] {
            Site::Buf { origin } => {
                dyn_unsupported(&origin)?;
                let k = plan.origin_path(origin);
                if !buf_keys.contains(&k) {
                    buf_keys.push(k);
                }
            }
            Site::Img { origin, samp } => {
                dyn_unsupported(&origin)?;
                let k = plan.origin_path(origin);
                let dim = ((i.w[0] >> 3) & 7) as u8;
                let st = i.name == "image_store" || i.name.starts_with("image_atomic");
                let sm = i.name.contains("sample") || i.name.contains("gather");
                let e = img_use.entry(k.clone()).or_insert((dim, false, false));
                ensure!(e.0 == dim, "image {k} used with two dimensions");
                e.1 |= st;
                if i.name.starts_with("image_atomic") {
                    atomic_imgs.insert(k.clone());
                }
                e.2 |= sm;
                match samp {
                    Some(SampSrc::Const(w)) => {
                        samp_keys.insert(format!("const:{:08x}{:08x}{:08x}{:08x}", w[0], w[1], w[2], w[3]), BindKind::Sampler { words: w });
                    }
                    Some(SampSrc::Desc(o)) => {
                        dyn_unsupported(&o)?;
                        samp_keys.insert(plan.origin_path(o), BindKind::SamplerDesc);
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }
    for (k, (_, st, sm)) in &img_use {
        ensure!(!(*st && *sm), "image {k} is both written and sampled");
    }
    // ---- module skeleton
    let mut e = Em {
        next: 0,
        caps: vec![],
        ext: vec![],
        decor: vec![],
        types: vec![],
        vars: vec![],
        body: vec![],
        ty: HashMap::new(),
        consts: HashMap::new(),
        glsl: 0,
        barriers: 0,
        t_void: 0,
        t_bool: 0,
        t_u32: 0,
        t_f32: 0,
        t_v3u: 0,
        t_v4f: 0,
        t_v4u: 0,
        svar: HashMap::new(),
        vvar: HashMap::new(),
        scc: 0,
        pc_var: 0,
        lane: 0,
        lid3: 0,
        gid3: 0,
        pc_buf: 0,
        lds: 0,
        wave_tmp: 0,
        lane_tmp: 0,
        par_b: 0,
        par_r: 0,
        cur_block_open: false,
    };
    e.glsl = e.id();
    put(&mut e.ext, op::EXT_INST_IMPORT, &[[e.glsl].as_slice(), &str_words("GLSL.std.450")].concat());
    e.t_void = e.ty_cached("void", |s, id| put(&mut s.types, op::TYPE_VOID, &[id]));
    e.t_bool = e.ty_cached("bool", |s, id| put(&mut s.types, op::TYPE_BOOL, &[id]));
    e.t_u32 = e.ty_cached("u32", |s, id| put(&mut s.types, op::TYPE_INT, &[id, 32, 0]));
    e.t_f32 = e.ty_cached("f32", |s, id| put(&mut s.types, op::TYPE_FLOAT, &[id, 32]));
    let (tu, tf) = (e.t_u32, e.t_f32);
    e.t_v3u = e.ty_cached("v3u", |s, id| put(&mut s.types, op::TYPE_VECTOR, &[id, tu, 3]));
    e.t_v4f = e.ty_cached("v4f32", |s, id| put(&mut s.types, op::TYPE_VECTOR, &[id, tf, 4]));
    e.t_v4u = e.ty_cached("v4u32", |s, id| put(&mut s.types, op::TYPE_VECTOR, &[id, tu, 4]));
    let t_i32 = e.ty_cached("i32", |s, id| put(&mut s.types, op::TYPE_INT, &[id, 32, 1]));
    let mut bindings: Vec<Binding> = vec![];
    let mut lw = Lw {
        e,
        plan,
        meta,
        wave32: meta.wave32,
        regions: BTreeMap::new(),
        bufs: BTreeMap::new(),
        imgs: BTreeMap::new(),
        samps: BTreeMap::new(),
        t_i32,
        stride_at: PUSH_USER,
        pc_n: 0,
    };
    let mut caps = vec![1u32];
    // push constants
    let nbuf = buf_keys.len() as u32;
    let limits_at = PUSH_USER + nbuf;
    let pc_n = limits_at + 3;
    lw.pc_n = pc_n;
    {
        let e = &mut lw.e;
        let arr_len = e.ku(pc_n);
        let arr = e.id();
        put(&mut e.types, op::TYPE_ARRAY, &[arr, tu, arr_len]);
        put(&mut e.decor, op::DECORATE, &[arr, 6, 4]);
        let st = e.id();
        put(&mut e.types, op::TYPE_STRUCT, &[st, arr]);
        put(&mut e.decor, op::DECORATE, &[st, 2]);
        put(&mut e.decor, op::MEMBER_DECORATE, &[st, 0, 35, 0]);
        let p = e.ptr_ty(9, st);
        e.pc_buf = e.id();
        put(&mut e.types, op::VARIABLE, &[p, e.pc_buf, 9]);
    }
    let mut next_binding = 0u32;
    let mut new_binding = |lw: &mut Lw, var: u32, kind: BindKind, path: String, bindings: &mut Vec<Binding>| {
        put(&mut lw.e.decor, op::DECORATE, &[var, 34, 0]);
        put(&mut lw.e.decor, op::DECORATE, &[var, 33, next_binding]);
        bindings.push(Binding { binding: next_binding, kind, path });
        next_binding += 1;
    };
    // storage buffer struct types
    let (st_ro, st_rw) = {
        let e = &mut lw.e;
        let ra = e.id();
        put(&mut e.types, op::TYPE_RUNTIME_ARRAY, &[ra, tu]);
        put(&mut e.decor, op::DECORATE, &[ra, 6, 4]);
        let mk = |e: &mut Em, ro: bool| {
            let st = e.id();
            put(&mut e.types, op::TYPE_STRUCT, &[st, ra]);
            put(&mut e.decor, op::DECORATE, &[st, 2]);
            put(&mut e.decor, op::MEMBER_DECORATE, &[st, 0, 35, 0]);
            if ro {
                put(&mut e.decor, op::MEMBER_DECORATE, &[st, 0, 24]);
            }
            st
        };
        (mk(e, true), mk(e, false))
    };
    for (r, reg) in plan.regions.iter().enumerate() {
        if !reg.numeric {
            continue;
        }
        let p = lw.e.ptr_ty(12, st_ro);
        let v = lw.e.id();
        put(&mut lw.e.types, op::VARIABLE, &[p, v, 12]);
        new_binding(&mut lw, v, BindKind::Region, plan.path(r), &mut bindings);
        lw.regions.insert(r, v);
    }
    for (j, k) in buf_keys.iter().enumerate() {
        let p = lw.e.ptr_ty(12, st_rw);
        let v = lw.e.id();
        put(&mut lw.e.types, op::VARIABLE, &[p, v, 12]);
        new_binding(&mut lw, v, BindKind::Buffer, k.clone(), &mut bindings);
        lw.bufs.insert(k.clone(), (v, PUSH_USER + j as u32));
    }
    for (k, (dim, storage, _)) in &img_use {
        let uint = uint_hints.get(k).copied().unwrap_or(false) || atomic_imgs.contains(k);
        let it = lw.image_type(*dim, uint, *storage);
        let p = lw.e.ptr_ty(0, it);
        let v = lw.e.id();
        put(&mut lw.e.types, op::VARIABLE, &[p, v, 0]);
        let kind = if *storage { BindKind::StorageImage { dim: *dim, uint } } else { BindKind::SampledImage { dim: *dim, uint } };
        new_binding(&mut lw, v, kind, k.clone(), &mut bindings);
        lw.imgs.insert(k.clone(), Res { var: v, img: Some((*dim, uint, *storage)) });
        if *dim == 0 {
            caps.extend([43, 44]);
        }
        if *storage {
            caps.extend([55, 56]);
        }
        caps.push(50);
    }
    for (k, kind) in &samp_keys {
        let st = lw.sampler_type();
        let p = lw.e.ptr_ty(0, st);
        let v = lw.e.id();
        put(&mut lw.e.types, op::VARIABLE, &[p, v, 0]);
        new_binding(&mut lw, v, kind.clone(), k.clone(), &mut bindings);
        lw.samps.insert(k.clone(), v);
    }
    // builtins and workgroup/private state
    let (lid3, gid3) = {
        let e = &mut lw.e;
        let p = e.ptr_ty(1, e.t_v3u);
        let (l, g) = (e.id(), e.id());
        put(&mut e.types, op::VARIABLE, &[p, l, 1]);
        put(&mut e.types, op::VARIABLE, &[p, g, 1]);
        put(&mut e.decor, op::DECORATE, &[l, 11, 27]);
        put(&mut e.decor, op::DECORATE, &[g, 11, 26]);
        (l, g)
    };
    lw.e.lid3 = lid3;
    lw.e.gid3 = gid3;
    {
        let e = &mut lw.e;
        let mkshared = |e: &mut Em, n: u32| -> u32 {
            let len = e.ku(n);
            let arr = e.id();
            put(&mut e.types, op::TYPE_ARRAY, &[arr, tu, len]);
            let p = e.ptr_ty(4, arr);
            let v = e.id();
            put(&mut e.types, op::VARIABLE, &[p, v, 4]);
            v
        };
        e.lds = mkshared(e, meta.lds_dwords + 1);
        e.wave_tmp = mkshared(e, 4);
        e.lane_tmp = mkshared(e, 128);
    }
    // function
    let main_fn = lw.e.id();
    let fty = lw.e.ty_cached("fn_void", |s, id| put(&mut s.types, op::TYPE_FUNCTION, &[id, s.t_void]));
    let entry = lw.e.id();
    // function-scope state
    {
        let z = lw.e.ku(0);
        let t = lw.e.t_u32;
        lw.e.pc_var = lw.e.func_var(t, Some(z));
        lw.e.scc = lw.e.func_var(t, Some(z));
        lw.e.par_b = lw.e.func_var(t, Some(z));
        lw.e.par_r = lw.e.func_var(t, Some(z));
    }
    lw.e.label(entry);
    // lane id
    {
        let t = lw.e.t_u32;
        let l3 = lw.e.load(lw.e.t_v3u, lid3);
        let g3 = lw.e.load(lw.e.t_v3u, gid3);
        let lx = lw.e.emit(op::COMPOSITE_EXTRACT, t, &[l3, 0]);
        let ly = lw.e.emit(op::COMPOSITE_EXTRACT, t, &[l3, 1]);
        let lz = lw.e.emit(op::COMPOSITE_EXTRACT, t, &[l3, 2]);
        let gx = lw.e.emit(op::COMPOSITE_EXTRACT, t, &[g3, 0]);
        let gy = lw.e.emit(op::COMPOSITE_EXTRACT, t, &[g3, 1]);
        let gz = lw.e.emit(op::COMPOSITE_EXTRACT, t, &[g3, 2]);
        let (wx, wy) = (lw.e.ku(meta.workgroup[0]), lw.e.ku(meta.workgroup[1]));
        let wxy = lw.e.ku(meta.workgroup[0] * meta.workgroup[1]);
        let a = lw.e.bin(op::I_MUL, ly, wx);
        let b = lw.e.bin(op::I_MUL, lz, wxy);
        let ab = lw.e.bin(op::I_ADD, a, b);
        lw.e.lane = lw.e.bin(op::I_ADD, lx, ab);
        let _ = wy;
        for k in 0..meta.user_dwords {
            let kk = lw.e.ku(k);
            let z = lw.e.ku(0);
            let p = lw.e.ptr_to(9, t, lw.e.pc_buf, &[z, kk]);
            let x = lw.e.load(t, p);
            lw.e.sset_reg(k, x);
        }
        let mut sp = meta.user_dwords;
        for (k, on) in meta.wg_id.iter().enumerate() {
            if *on {
                let x = [gx, gy, gz][k];
                lw.e.sset_reg(sp, x);
                sp += 1;
            }
        }
        for (k, x) in [lx, ly, lz].iter().enumerate() {
            if k < meta.id_components as usize && !meta.pixel {
                lw.e.store_vreg(k as u32, *x);
            }
        }
        if meta.pixel {
            // pixel centre = group * workgroup + local + 0.5 (the fullscreen pass maps one lane to one pixel)
            for (k, (gk, lk)) in [(gx, lx), (gy, ly)].iter().enumerate() {
                let base = lw.e.ku(meta.workgroup[k]);
                let gl = lw.e.bin(op::I_MUL, *gk, base);
                let px = lw.e.bin(op::I_ADD, gl, *lk);
                let tf = lw.e.t_f32;
                let f = lw.e.emit(op::CONVERT_U_TO_F, tf, &[px]);
                let half = lw.e.kf(0.5);
                let c = lw.e.emit(op::F_ADD, tf, &[f, half]);
                let cu = lw.e.tu(c);
                lw.e.store_vreg(2 + k as u32, cu);
            }
        }
        // initial EXEC: lanes inside the launched threads, further limited by the thread-dimension window
        let mut in_range = lw.e.ku(1);
        let g = [gx, gy, gz];
        let l = [lx, ly, lz];
        for k in 0..3 {
            let base = lw.e.ku(meta.workgroup[k]);
            let gl = lw.e.bin(op::I_MUL, g[k], base);
            let gt = lw.e.bin(op::I_ADD, gl, l[k]);
            let kk = lw.e.ku(limits_at + k as u32);
            let z = lw.e.ku(0);
            let p = lw.e.ptr_to(9, t, lw.e.pc_buf, &[z, kk]);
            let lim = lw.e.load(t, p);
            let tb = lw.e.t_bool;
            let lt = lw.e.emit(op::U_LESS_THAN, tb, &[gt, lim]);
            let b = lw.e.bool_u(lt);
            in_range = lw.e.bin(op::BITWISE_AND, in_range, b);
        }
        let nl = lw.e.ku(n_lanes);
        let tb = lw.e.t_bool;
        let inside = lw.e.emit(op::U_LESS_THAN, tb, &[lw.e.lane, nl]);
        let ib = lw.e.bool_u(inside);
        let bit = lw.e.bin(op::BITWISE_AND, in_range, ib);
        let (lo, hi) = lw.e.ballot(bit);
        lw.e.sset_reg(126, lo);
        let h = if meta.wave32 { lw.e.ku(0) } else { hi };
        lw.e.sset_reg(127, h);
    }
    // loop skeleton
    let blocks = &plan.blocks;
    let labels: Vec<u32> = blocks.iter().map(|_| lw.e.id()).collect();
    let (header, swblock, swmerge, cont, merge) = (lw.e.id(), lw.e.id(), lw.e.id(), lw.e.id(), lw.e.id());
    let exit_pc = blocks.len() as u32;
    lw.e.branch(header);
    lw.e.label(header);
    lw.e.emit_void(op::LOOP_MERGE, &[merge, cont, 0]);
    lw.e.branch(swblock);
    lw.e.label(swblock);
    {
        let t = lw.e.t_u32;
        let pcv = lw.e.pc_var;
        let pc = lw.e.load(t, pcv);
        lw.e.emit_void(op::SELECTION_MERGE, &[swmerge, 0]);
        let mut ops = vec![pc, swmerge];
        for (b, l) in labels.iter().enumerate() {
            ops.push(b as u32);
            ops.push(*l);
        }
        lw.e.emit_void(op::SWITCH, &ops);
        lw.e.cur_block_open = false;
    }
    let trace_cnt = if meta.debug_dump {
        let (z, t) = (lw.e.ku(0), lw.e.t_u32);
        Some(lw.e.func_var(t, Some(z)))
    } else {
        None
    };
    for (bi, b) in blocks.iter().enumerate() {
        lw.e.label(labels[bi]);
        if let Some(cv) = trace_cnt {
            let (var, _) = lw.bufs["DEBUG"];
            let t = lw.e.t_u32;
            let n = lw.e.load(t, cv);
            let (base, z, k1, cap) = (lw.e.ku(16384), lw.e.ku(0), lw.e.ku(1), lw.e.ku(8000));
            let tb = lw.e.t_bool;
            let inr0 = lw.e.emit(op::U_LESS_THAN, tb, &[n, cap]);
            let lane_now = lw.e.lane;
            let is0 = lw.e.emit(op::I_EQUAL, tb, &[lane_now, z]);
            let (a, b) = (lw.e.bool_u(inr0), lw.e.bool_u(is0));
            let ab = lw.e.bin(op::BITWISE_AND, a, b);
            let inr = lw.e.to_bool(ab);
            let idx = lw.e.bin(op::I_ADD, base, n);
            let bid = lw.e.ku(bi as u32);
            lw.e.guarded(inr, |s| {
                let p = s.ptr_to(12, t, var, &[z, idx]);
                s.store(p, bid);
                Ok(())
            })?;
            let n1 = lw.e.bin(op::I_ADD, n, k1);
            lw.e.store(cv, n1);
        }
        for idx in b.first..=b.last {
            let i = prog.ins[idx];
            lw.inst(idx, &i).with_context(|| format!("lowering {} at {:#x}", i.name, i.pc))?;
        }
        let last = &prog.ins[b.last];
        let next_pc = |lw: &mut Lw| lw.e.ku(if bi + 1 < blocks.len() { (bi + 1) as u32 } else { exit_pc });
        let target = |lw: &mut Lw| -> Result<u32> {
            if last.branch_target() >= end_pc {
                return Ok(lw.e.ku(exit_pc)); // beyond the analysed range (fixture truncation): leave the program
            }
            let ti = prog.index_of(last.branch_target()).context("branch target")?;
            let tb = blocks.iter().position(|x| x.first == ti).context("branch target is not a block start")?;
            Ok(lw.e.ku(tb as u32))
        };
        let t = lw.e.t_u32;
        let new_pc = if last.enc == Enc::SOPP {
            match last.name {
                "s_endpgm" | "s_trap" => lw.e.ku(exit_pc),
                "s_branch" => target(&mut lw)?,
                n if n.starts_with("s_cbranch") => {
                    let tgt = target(&mut lw)?;
                    let nxt = next_pc(&mut lw);
                    let cond = match n {
                        "s_cbranch_scc0" | "s_cbranch_scc1" => {
                            let sv = lw.e.scc;
                            let s = lw.e.load(t, sv);
                            let nz = lw.e.to_bool(s);
                            if n.ends_with('1') { nz } else { lw.e.emit(op::LOGICAL_NOT, lw.e.t_bool, &[nz]) }
                        }
                        "s_cbranch_vccz" => lw.e.mask_zero(106, meta.wave32),
                        "s_cbranch_vccnz" => {
                            let z = lw.e.mask_zero(106, meta.wave32);
                            lw.e.emit(op::LOGICAL_NOT, lw.e.t_bool, &[z])
                        }
                        "s_cbranch_execz" => lw.e.mask_zero(126, meta.wave32),
                        _ => {
                            let z = lw.e.mask_zero(126, meta.wave32);
                            lw.e.emit(op::LOGICAL_NOT, lw.e.t_bool, &[z])
                        }
                    };
                    lw.e.emit(op::SELECT, t, &[cond, tgt, nxt])
                }
                _ => next_pc(&mut lw),
            }
        } else {
            next_pc(&mut lw)
        };
        let pcv = lw.e.pc_var;
        lw.e.store(pcv, new_pc);
        lw.e.branch(swmerge);
    }
    lw.e.label(swmerge);
    lw.e.branch(cont);
    lw.e.label(cont);
    {
        let t = lw.e.t_u32;
        let pcv = lw.e.pc_var;
        let pc = lw.e.load(t, pcv);
        let ex = lw.e.ku(exit_pc);
        let tb = lw.e.t_bool;
        let done = lw.e.emit(op::I_EQUAL, tb, &[pc, ex]);
        lw.e.cond_branch(done, merge, header);
    }
    lw.e.label(merge);
    if meta.debug_dump {
        let (var, _) = lw.bufs["DEBUG"];
        let t = lw.e.t_u32;
        let z = lw.e.ku(0);
        let mut sk: Vec<(u32, u32)> = lw.e.svar.iter().map(|(a, b)| (*a, *b)).collect();
        sk.sort();
        let lane_now = lw.e.lane;
        let tb = lw.e.t_bool;
        let is0 = lw.e.emit(op::I_EQUAL, tb, &[lane_now, z]);
        for (r, v) in sk {
            let x = lw.e.load(t, v);
            let idx = lw.e.ku(r);
            lw.e.guarded(is0, |s| {
                let p = s.ptr_to(12, t, var, &[z, idx]);
                s.store(p, x);
                Ok(())
            })?;
        }
        let mut vk: Vec<(u32, u32)> = lw.e.vvar.iter().map(|(a, b)| (*a, *b)).collect();
        vk.sort();
        for (r, v) in vk {
            let x = lw.e.load(t, v);
            let base = lw.e.ku(128 + r * 64);
            let lane = lw.e.lane;
            let idx = lw.e.bin(op::I_ADD, base, lane);
            let p = lw.e.ptr_to(12, t, var, &[z, idx]);
            lw.e.store(p, x);
        }
    }
    lw.e.emit_void(op::RETURN, &[]);
    // ---- assemble
    let e = lw.e;
    let mut out: Vec<u32> = vec![0x0723_0203, 0x0001_0300, 0, e.next + 2, 0];
    let fp32_ftz = crate::builder::device_fp32_denorm_flush();
    if fp32_ftz {
        caps.push(4465); // DenormFlushToZero
    }
    caps.push(4466); // SignedZeroInfNanPreserve
    caps.sort();
    caps.dedup();
    for c in &caps {
        put(&mut out, op::CAPABILITY, &[*c]);
    }
    put(&mut out, 10, &str_words("SPV_KHR_float_controls"));
    out.extend(&e.ext);
    put(&mut out, op::MEMORY_MODEL, &[0, 1]);
    let mut ep = vec![5u32, main_fn];
    ep.extend(str_words("main"));
    ep.extend([e.lid3, e.gid3]);
    put(&mut out, op::ENTRY_POINT, &ep);
    put(&mut out, op::EXEC_MODE, &[main_fn, 17, meta.workgroup[0], meta.workgroup[1], meta.workgroup[2]]);
    if fp32_ftz {
        put(&mut out, op::EXEC_MODE, &[main_fn, 4460, 32]); // DenormFlushToZero for fp32
    }
    put(&mut out, op::EXEC_MODE, &[main_fn, 4461, 32]); // SignedZeroInfNanPreserve for fp32 (NaN compares as on the console)
    out.extend(&e.decor);
    out.extend(&e.types);
    put(&mut out, op::FUNCTION, &[e.t_void, main_fn, 0, fty]);
    // entry label must precede the variable declarations
    let mut body = e.body.clone();
    ensure!(body[0] & 0xffff == u32::from(op::LABEL), "entry label");
    let label_words = (body[0] >> 16) as usize;
    out.extend(&body[..label_words]);
    out.extend(&e.vars);
    body.drain(..label_words);
    out.extend(&body);
    put(&mut out, op::FUNCTION_END, &[]);
    Ok(Lowered { spirv: out, bindings, push_dwords: pc_n, strides_at: PUSH_USER, limits_at, barriers: e.barriers })
}
