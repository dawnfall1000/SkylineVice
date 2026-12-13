//! Lowering of the memory instructions, generic over an [`Emit`] backend.
//!
//! The backend (x1's `Ctx` adapter in the integrated crate, a single-lane reference machine in the tests below)
//! supplies SSA values and the primitive resource operations; this module owns everything that is *semantics*:
//! buffer address and bounds math, sub-dword extraction and insertion, typed-buffer (`tbuffer_*`) unpack and
//! pack, the LDS addressing forms (`read2`, `st64`, `addtid`, d16), SMEM loads from region bindings and the
//! shaping of image requests. Resource identity comes from [`crate::reflect::Reflection::site`]; the binding
//! indices it returns are the descriptor binding numbers.
//!
//! Backend contract (every operation is per lane, SGPR values are wave-uniform):
//!
//! * Loads (`buf_load`, `lds_load`, `texel`) must be memory-safe for any index: the value for an index at or past
//!   the end is unspecified and the caller selects zero. (Vulkan `robustBufferAccess`, or a clamped access.)
//! * Every side effect carries a `pred` (bool): the operation happens only where it is true. `pred` already
//!   includes the lane's EXEC bit and the range check. Atomics return the previous value (0 where `pred` is false).
//! * `set_vgpr` is EXEC-predicated by the backend; `set_sgpr` is not.
//! * Floating-point values travel as their `u32` bit patterns.

use super::model::*;
use crate::reflect::Reflection;
use anyhow::{Context, Result, anyhow, bail, ensure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    /// logical shift right
    Shr,
    /// arithmetic shift right
    Sar,
    UMin,
    UMax,
    SMin,
    SMax,
    /// unsigned division (divisor nonzero: callers guard)
    UDiv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Ult,
    Uge,
    Eq,
    Ne,
}

/// Floating-point conversions and arithmetic on `u32` bit patterns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FOp {
    UToF,
    SToF,
    /// float -> unsigned, saturating, NaN -> 0
    FToU,
    /// float -> signed, saturating, NaN -> 0
    FToS,
    Div,
    Mul,
    Min,
    Max,
    /// round to nearest even
    RoundEven,
    /// low 16 bits -> f32
    F16ToF32,
    /// f32 -> binary16 in the low 16 bits (round to nearest even)
    F32ToF16,
}

/// LDS read-modify-write operations beyond the plain atomics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LdsRmw {
    Op(DsAtomic),
    /// `if mem == aux { mem = val }`; returns the old value (`ds_cmpst_*`).
    CmpSt,
}

/// One image operation for the backend, with the address already gathered in instruction order.
#[derive(Clone, Debug)]
pub struct ImageReq<V> {
    pub inst: Image,
    /// Binding number of the image descriptor.
    pub image: usize,
    /// Binding number of the sampler (sampling instructions).
    pub sampler: Option<usize>,
    pub addr: Vec<(AddrComp, V)>,
    /// Store / atomic source dwords.
    pub data: Vec<V>,
    /// EXEC bit of the lane.
    pub pred: V,
}

pub trait Emit {
    type V: Copy;

    fn ku(&mut self, x: u32) -> Self::V;
    fn bin(&mut self, op: BinOp, a: Self::V, b: Self::V) -> Self::V;
    /// Comparison producing a bool.
    fn cmp(&mut self, op: Cmp, a: Self::V, b: Self::V) -> Self::V;
    fn and_bool(&mut self, a: Self::V, b: Self::V) -> Self::V;
    /// `c ? a : b`, `c` a bool.
    fn sel(&mut self, c: Self::V, a: Self::V, b: Self::V) -> Self::V;
    fn fop(&mut self, op: FOp, a: Self::V, b: Option<Self::V>) -> Self::V;
    /// The lane's EXEC bit as a bool.
    fn lane_active(&mut self) -> Self::V;
    fn lane_id(&mut self) -> Self::V;

    fn vgpr(&mut self, r: u32) -> Self::V;
    fn set_vgpr(&mut self, r: u32, v: Self::V);
    /// An 8-bit scalar source field: SGPR 0..=105, M0 (124), inline constants. `null` reads 0.
    fn sgpr_raw(&mut self, raw: u32) -> Result<Self::V>;
    fn set_sgpr(&mut self, r: u32, v: Self::V);

    /// Word count of the binding's `uint[]` backing store.
    fn buf_words(&mut self, res: usize) -> Result<Self::V>;
    fn buf_load(&mut self, res: usize, word: Self::V) -> Result<Self::V>;
    fn buf_store(&mut self, res: usize, word: Self::V, val: Self::V, pred: Self::V) -> Result<()>;
    /// Returns the old value. `aux` is the compare value of the compare-and-swap forms.
    fn buf_atomic(&mut self, res: usize, op: AtomicOp, word: Self::V, val: Self::V, aux: Option<Self::V>, pred: Self::V) -> Result<Self::V>;
    /// V# stride of the binding (push constant fed from the engine view).
    fn buf_stride(&mut self, res: usize) -> Result<Self::V>;
    /// Typed texel-buffer access of element `elem`: loads return the four components (as the binding's numeric
    /// class); stores write `store` where `pred`.
    fn texel(&mut self, res: usize, elem: Self::V, store: Option<[Self::V; 4]>, pred: Self::V) -> Result<[Self::V; 4]>;

    /// The LDS is a lane-private slot array (non-compute stage; see `mem::addtid`): `ds_*_addtid` addresses map to
    /// slots `base >> 8` instead of `base + lane * 4`.
    fn addtid_private(&mut self) -> bool {
        false
    }
    /// log2 bytes of one private slot (wave lanes * 4): 8 for Wave64, 7 for Wave32.
    fn addtid_slot_shift(&mut self) -> u32 {
        8
    }
    fn lds_words(&mut self) -> Self::V;
    fn lds_load(&mut self, word: Self::V) -> Self::V;
    fn lds_store(&mut self, word: Self::V, val: Self::V, pred: Self::V);
    fn lds_rmw(&mut self, op: LdsRmw, word: Self::V, val: Self::V, aux: Option<Self::V>, pred: Self::V) -> Self::V;

    /// Returns `inst.result_components()` values *as 32-bit components* (floats as bit patterns, regardless of
    /// `d16`: the lowering packs `d16` results and unpacks `d16` store data around this call); empty for stores.
    /// Out-of-range coordinates read zero and drop stores. `ImageKind::GetLod` returns (clamped, unclamped) LOD.
    fn image(&mut self, req: &ImageReq<Self::V>) -> Result<Vec<Self::V>>;
}

pub struct Lowerer<'a> {
    pub refl: &'a Reflection,
}

// ---------------------------------------------------------------------------------------------- helpers

struct Bits<'a, E: Emit>(&'a mut E);

impl<E: Emit> Bits<'_, E> {
    fn k(&mut self, x: u32) -> E::V {
        self.0.ku(x)
    }
    fn add(&mut self, a: E::V, b: E::V) -> E::V {
        self.0.bin(BinOp::Add, a, b)
    }
    fn addk(&mut self, a: E::V, k: u32) -> E::V {
        if k == 0 {
            return a;
        }
        let c = self.0.ku(k);
        self.0.bin(BinOp::Add, a, c)
    }
    fn and(&mut self, a: E::V, k: u32) -> E::V {
        let c = self.0.ku(k);
        self.0.bin(BinOp::And, a, c)
    }
    fn shr(&mut self, a: E::V, k: u32) -> E::V {
        let c = self.0.ku(k);
        self.0.bin(BinOp::Shr, a, c)
    }
    fn shl(&mut self, a: E::V, k: u32) -> E::V {
        let c = self.0.ku(k);
        self.0.bin(BinOp::Shl, a, c)
    }
    fn bin(&mut self, op: BinOp, a: E::V, b: E::V) -> E::V {
        self.0.bin(op, a, b)
    }
    fn fk(&mut self, x: f32) -> E::V {
        self.0.ku(x.to_bits())
    }
    /// Sign-extend the low `w` bits of `v`.
    fn sext(&mut self, v: E::V, w: u8) -> E::V {
        if w >= 32 {
            return v;
        }
        let s = self.0.ku(u32::from(32 - w));
        let t = self.0.bin(BinOp::Shl, v, s);
        self.0.bin(BinOp::Sar, t, s)
    }
    fn mask_bits(&mut self, v: E::V, w: u8) -> E::V {
        if w >= 32 { v } else { self.and(v, (1u32 << w) - 1) }
    }
}

fn mask_of(w: u8) -> u32 {
    if w >= 32 { u32::MAX } else { (1u32 << w) - 1 }
}

// ------------------------------------------------------------------------------------------------ driver

impl Lowerer<'_> {
    pub fn lower<E: Emit>(&self, em: &mut E, pc: u32, m: &MemInst) -> Result<()> {
        match m {
            MemInst::Smem(s) => self.smem(em, pc, s),
            MemInst::Buffer(b) => self.buffer(em, pc, b),
            MemInst::Image(i) => self.image(em, pc, i),
            MemInst::Ds(d) => self.ds(em, d),
            MemInst::Flat(f) => self.flat(em, pc, f),
        }
    }

    // ------------------------------------------------------------------------------------------- SMEM

    fn smem<E: Emit>(&self, em: &mut E, pc: u32, s: &Smem) -> Result<()> {
        match s.kind {
            SmemKind::Load | SmemKind::BufferLoad => {
                // A load whose dwords are only pointers or descriptor words has no binding: nothing to
                // materialise, the instructions that consume those SGPRs resolve through the origin.
                let Some(res) = self.refl.site(pc).res else { return Ok(()) };
                let mut b = Bits(em);
                let mut byte = b.k(s.imm as u32);
                if let Some(r) = s.soffset {
                    let so = b.0.sgpr_raw(r)?;
                    byte = b.add(byte, so);
                }
                let word = b.shr(byte, 2);
                let len = b.0.buf_words(res)?;
                let zero = b.k(0);
                for k in 0..u32::from(s.dwords) {
                    let idx = b.addk(word, k);
                    let v = b.0.buf_load(res, idx)?;
                    let ok = b.0.cmp(Cmp::Ult, idx, len);
                    let v = b.0.sel(ok, v, zero);
                    b.0.set_sgpr(s.sdata + k, v);
                }
                Ok(())
            }
            SmemKind::Misc(SmemMisc::Invalidate) => Ok(()),
            k => bail!("SMEM {k:?}: not lowered (scalar stores, scratch and timers have no PC resource)"),
        }
    }

    // ---------------------------------------------------------------------------------------- buffers

    fn buffer<E: Emit>(&self, em: &mut E, pc: u32, b: &Buffer) -> Result<()> {
        if b.kind == BufferKind::Invalidate {
            return Ok(());
        }
        if b.tfe {
            bail!("buffer access with TFE (status dword)");
        }
        if b.lds {
            bail!("buffer load straight to LDS");
        }
        let res = self.refl.site(pc).res.ok_or_else(|| anyhow!("{pc:#x}: buffer instruction without a reflected binding"))?;
        let mut x = Bits(em);
        // byte = index * stride + voffset + soffset + imm  (V# swizzle is assumed off: UNVERIFIED, no console V#)
        let mut r = b.vaddr;
        let index = if b.idxen {
            let v = x.0.vgpr(r);
            r += 1;
            Some(v)
        } else {
            None
        };
        let voff = if b.offen { Some(x.0.vgpr(r)) } else { None };
        let soff = x.0.sgpr_raw(b.soffset)?;
        let mut byte = x.addk(soff, b.offset);
        if let Some(v) = voff {
            byte = x.add(byte, v);
        }
        if let BufferData::Format { comps, d16, hi_single } = b.data {
            // The only formatted operation reflected as an SSBO is an
            // engine-witnessed R8_UINT packed byte buffer. Preserve its one
            // byte per element without a Vulkan texel-buffer size limit.
            if self.refl.bindings[res].kind == crate::api::DescKind::StorageBuffer {
                ensure!(comps == 1 && !d16 && !hi_single && !b.offen && b.offset == 0 && b.soffset == 128,
                    "packed R8_UINT buffer needs scalar zero-offset format_x");
                let elem = index.context("packed R8_UINT access without an element index")?;
                return self.access(x.0, res, b.kind, &BufferData::Byte { signed: false, d16: D16::No }, elem, b.vdata, false);
            }
            return self.texel_format(x.0, res, b, comps, d16, hi_single, index, byte);
        }
        if let Some(i) = index {
            let stride = x.0.buf_stride(res)?;
            let prod = x.bin(BinOp::Mul, i, stride);
            byte = x.add(byte, prod);
        }
        match b.data {
            BufferData::TFormat { comps, d16, format } => {
                self.tbuffer(x.0, res, b, comps, d16, format, byte)
            }
            BufferData::Dwords(4) if b.kind == BufferKind::Store && self.refl.mesh_tasks_export == Some(pc) => {
                let word = x.shr(byte, 2);
                let len = x.0.buf_words(res)?;
                Self::store_dwords(x.0, res, word, len, b.vdata, 4, true)
            }
            ref d => self.access(x.0, res, b.kind, d, byte, b.vdata, b.cache.glc),
        }
    }

    fn store_dwords<E: Emit>(
        em: &mut E, res: usize, word: E::V, len: E::V, vdata: u32, n: u32, export: bool,
    ) -> Result<()> {
        let mut x = Bits(em);
        let active = x.0.lane_active();
        let last = x.addk(word, n - 1);
        let ok = x.0.cmp(Cmp::Ult, last, len);
        let pred = x.0.and_bool(active, ok);
        for k in 0..n {
            let idx = x.addk(word, k);
            let v = x.0.vgpr(vdata + k);
            x.0.buf_store(res, idx, v, pred)?;
        }
        if export {
            // Preserve the original predicate even on truncated banks. Only
            // publish XYZ if the entire command fits, leaving word 7 alone.
            let end = x.addk(word, 6);
            let fits = x.0.cmp(Cmp::Ult, end, len);
            let publish = x.0.and_bool(pred, fits);
            let count = x.0.vgpr(vdata);
            let one = x.k(1);
            for (k, value) in [(4, count), (5, one), (6, one)] {
                let idx = x.addk(word, k);
                x.0.buf_store(res, idx, value, publish)?;
            }
        }
        Ok(())
    }

    /// Untyped dword/byte/short access through a word array: shared by MUBUF and global memory.
    #[allow(clippy::too_many_arguments)]
    fn access<E: Emit>(&self, em: &mut E, res: usize, kind: BufferKind, data: &BufferData, byte: E::V, vdata: u32, glc: bool) -> Result<()> {
        let mut x = Bits(em);
        let word = x.shr(byte, 2);
        let len = x.0.buf_words(res)?;
        if let (BufferKind::Store, BufferData::Dwords(n)) = (kind, *data) {
            return Self::store_dwords(x.0, res, word, len, vdata, u32::from(n), false);
        }
        let active = x.0.lane_active();
        let zero = x.k(0);
        match (kind, *data) {
            (BufferKind::Load, BufferData::Dwords(n)) => {
                let last = x.addk(word, u32::from(n) - 1);
                let ok = x.0.cmp(Cmp::Ult, last, len);
                for k in 0..u32::from(n) {
                    let idx = x.addk(word, k);
                    let v = x.0.buf_load(res, idx)?;
                    let v = x.0.sel(ok, v, zero);
                    x.0.set_vgpr(vdata + k, v);
                }
            }
            (BufferKind::Load, BufferData::Byte { signed, d16 }) | (BufferKind::Load, BufferData::Short { signed, d16 }) => {
                let bits: u8 = if matches!(data, BufferData::Byte { .. }) { 8 } else { 16 };
                let ok = x.0.cmp(Cmp::Ult, word, len);
                let w = x.0.buf_load(res, word)?;
                let sh = {
                    let lowbits = x.and(byte, if bits == 8 { 3 } else { 2 });
                    x.shl(lowbits, 3)
                };
                let v = if signed {
                    // move the field to the top, then arithmetic shift down
                    let top = x.k(u32::from(32 - bits));
                    let up = x.bin(BinOp::Sub, top, sh);
                    let t = x.bin(BinOp::Shl, w, up);
                    x.bin(BinOp::Sar, t, top)
                } else {
                    let t = x.bin(BinOp::Shr, w, sh);
                    x.mask_bits(t, bits)
                };
                let v = x.0.sel(ok, v, zero);
                let out = match d16 {
                    D16::No => v,
                    D16::Lo => {
                        let old = x.0.vgpr(vdata);
                        let keep = x.and(old, 0xffff_0000);
                        let lo = x.and(v, 0xffff);
                        x.bin(BinOp::Or, keep, lo)
                    }
                    D16::Hi => {
                        let old = x.0.vgpr(vdata);
                        let keep = x.and(old, 0x0000_ffff);
                        let lo = x.and(v, 0xffff);
                        let hi = x.shl(lo, 16);
                        x.bin(BinOp::Or, keep, hi)
                    }
                };
                x.0.set_vgpr(vdata, out);
            }
            (BufferKind::Store, BufferData::Byte { d16, .. }) | (BufferKind::Store, BufferData::Short { d16, .. }) => {
                let bits: u8 = if matches!(data, BufferData::Byte { .. }) { 8 } else { 16 };
                let ok = x.0.cmp(Cmp::Ult, word, len);
                let pred = x.0.and_bool(active, ok);
                let v0 = x.0.vgpr(vdata);
                let v1 = if d16 == D16::Hi { x.shr(v0, 16) } else { v0 };
                let v2 = x.mask_bits(v1, bits);
                let sh = {
                    let lowbits = x.and(byte, if bits == 8 { 3 } else { 2 });
                    x.shl(lowbits, 3)
                };
                let m = x.k(mask_of(bits));
                let field = x.bin(BinOp::Shl, m, sh);
                let inv = {
                    let all = x.k(u32::MAX);
                    x.bin(BinOp::Xor, field, all)
                };
                let ins = x.bin(BinOp::Shl, v2, sh);
                // two commuting atomics: lanes writing other fields of the same word cannot be lost
                x.0.buf_atomic(res, AtomicOp::And, word, inv, None, pred)?;
                x.0.buf_atomic(res, AtomicOp::Or, word, ins, None, pred)?;
            }
            (BufferKind::Atomic { op, wide }, _) => {
                if wide {
                    bail!("64-bit buffer/global atomic {op:?}");
                }
                let ok = x.0.cmp(Cmp::Ult, word, len);
                let pred = x.0.and_bool(active, ok);
                let val = x.0.vgpr(vdata);
                let aux = if matches!(op, AtomicOp::CmpSwap | AtomicOp::FCmpSwap) { Some(x.0.vgpr(vdata + 1)) } else { None };
                let old = x.0.buf_atomic(res, op, word, val, aux, pred)?;
                if glc {
                    x.0.set_vgpr(vdata, old);
                }
            }
            (k, d) => bail!("untyped access {k:?} {d:?} is not lowered here"),
        }
        Ok(())
    }

    /// `buffer_{load,store}_format_*`: element format from the engine view (texel-buffer binding).
    #[allow(clippy::too_many_arguments)]
    fn texel_format<E: Emit>(&self, em: &mut E, res: usize, b: &Buffer, comps: u8, d16: bool, hi_single: bool, index: Option<E::V>, byte: E::V) -> Result<()> {
        let mut x = Bits(em);
        if d16 {
            // Reflection has admitted a native UINT view of the exact 16-bit
            // representation. No float widening/narrowing or NaN canonicalization.
            // Reflection proves zero byte operands. A missing IDXEN means texel zero.
            let elem = index.unwrap_or_else(|| x.k(0));
            let active = x.0.lane_active();
            match b.kind {
                BufferKind::Load => {
                    let vals = x.0.texel(res, elem, None, active)?;
                    for (word, pair) in vals[..usize::from(comps)].chunks(2).enumerate() {
                        let dst = b.vdata + word as u32;
                        let lo = x.and(pair[0], 0xffff);
                        let result = if pair.len() == 2 {
                            let hi = x.shl(pair[1], 16);
                            x.bin(BinOp::Or, lo, hi)
                        } else {
                            let old = x.0.vgpr(dst);
                            let kept = x.and(old, if hi_single { 0xffff } else { 0xffff_0000 });
                            let new = if hi_single { x.shl(lo, 16) } else { lo };
                            x.bin(BinOp::Or, kept, new)
                        };
                        x.0.set_vgpr(dst, result);
                    }
                }
                BufferKind::Store => {
                    let mut vals = [x.k(0); 4];
                    for (c, val) in vals.iter_mut().take(usize::from(comps)).enumerate() {
                        let word = x.0.vgpr(b.vdata + (c / 2) as u32);
                        *val = if hi_single || c % 2 == 1 { x.shr(word, 16) } else { x.and(word, 0xffff) };
                    }
                    x.0.texel(res, elem, Some(vals), active)?;
                }
                k => bail!("D16 typed buffer {k:?}"),
            }
            return Ok(());
        }
        // element = index + byte / stride (UNVERIFIED: no menu-path program uses the offen form yet)
        // With no address operands the descriptor's first element is selected,
        // even if its native view has no stride push field (e.g. a one-texel UAV).
        let elem = match (index, b.offen || b.offset != 0) {
            (Some(i), false) => i,
            (None, false) if b.soffset == 128 => x.k(0),
            (idx, _) => {
                let stride = x.0.buf_stride(res)?;
                let q = x.bin(BinOp::UDiv, byte, stride);
                match idx {
                    Some(i) => x.add(i, q),
                    None => q,
                }
            }
        };
        let active = x.0.lane_active();
        match b.kind {
            BufferKind::Load => {
                let v = x.0.texel(res, elem, None, active)?;
                for c in 0..u32::from(comps) {
                    x.0.set_vgpr(b.vdata + c, v[c as usize]);
                }
            }
            BufferKind::Store => {
                let zero = x.k(0);
                let mut vals = [zero; 4];
                for c in 0..usize::from(comps) {
                    vals[c] = x.0.vgpr(b.vdata + c as u32);
                }
                x.0.texel(res, elem, Some(vals), active)?;
            }
            k => bail!("typed buffer {k:?}"),
        }
        Ok(())
    }

    /// `tbuffer_{load,store}_format_*`: the format is in the instruction; the binding is a raw word array.
    #[allow(clippy::too_many_arguments)]
    fn tbuffer<E: Emit>(&self, em: &mut E, res: usize, b: &Buffer, comps: u8, d16: bool, format: u8, byte: E::V) -> Result<()> {
        let f = BufFmt::lookup(format).ok_or_else(|| anyhow!("tbuffer format {format}: not in the modelled gfx10 BUF_FMT table"))?;
        let mut x = Bits(em);
        let word = x.shr(byte, 2);
        let len = x.0.buf_words(res)?;
        let active = x.0.lane_active();
        let zero = x.k(0);
        let nwords = u32::from(f.bytes).div_ceil(4);
        let last = x.addk(word, nwords - 1);
        let ok = x.0.cmp(Cmp::Ult, last, len);
        let small = f.bytes < 4;
        // bit offset of the element start inside its first word (small elements only)
        let base_bits = if small {
            let lo = x.and(byte, 3);
            Some(x.shl(lo, 3))
        } else {
            None
        };
        match b.kind {
            BufferKind::Load => {
                let mut out: Vec<E::V> = vec![];
                for c in 0..usize::from(comps) {
                    if c >= usize::from(f.ncomp) {
                        // missing components read as (0, 0, 0, 1) of the numeric type
                        let v = if c == 3 {
                            match f.numeric {
                                Numeric::Uint | Numeric::Sint => x.k(1),
                                _ => x.fk(1.0),
                            }
                        } else {
                            zero
                        };
                        out.push(v);
                        continue;
                    }
                    let (off, width) = f.comps[c];
                    let raw = if small {
                        let w = x.0.buf_load(res, word)?;
                        let sh = {
                            let o = x.k(u32::from(off));
                            x.add(base_bits.unwrap(), o)
                        };
                        let t = x.bin(BinOp::Shr, w, sh);
                        x.mask_bits(t, width)
                    } else {
                        let w = x.addk(word, u32::from(off) / 32);
                        let v = x.0.buf_load(res, w)?;
                        let t = if u32::from(off) % 32 != 0 { x.shr(v, u32::from(off) % 32) } else { v };
                        x.mask_bits(t, width)
                    };
                    let v = unpack(&mut x, f, raw, width)?;
                    let v = x.0.sel(ok, v, zero);
                    out.push(v);
                }
                if d16 {
                    // each component to binary16 (numeric formats) or truncated (integers), two per dword
                    let mut halves: Vec<E::V> = vec![];
                    for (c, v) in out.iter().enumerate() {
                        let h = match f.numeric {
                            Numeric::Uint | Numeric::Sint => x.and(*v, 0xffff),
                            _ if c < usize::from(f.ncomp) => x.0.fop(FOp::F32ToF16, *v, None),
                            _ => x.0.fop(FOp::F32ToF16, *v, None),
                        };
                        halves.push(h);
                    }
                    for (j, pair) in halves.chunks(2).enumerate() {
                        let lo = pair[0];
                        let hi = pair.get(1).copied().unwrap_or(zero);
                        let hi = x.shl(hi, 16);
                        let w = x.bin(BinOp::Or, lo, hi);
                        x.0.set_vgpr(b.vdata + j as u32, w);
                    }
                } else {
                    for (c, v) in out.into_iter().enumerate() {
                        x.0.set_vgpr(b.vdata + c as u32, v);
                    }
                }
            }
            BufferKind::Store => {
                if d16 {
                    bail!("d16 tbuffer store");
                }
                let pred = x.0.and_bool(active, ok);
                let n = usize::from(comps.min(f.ncomp));
                let mut packed: Vec<E::V> = vec![];
                for c in 0..n {
                    let v = x.0.vgpr(b.vdata + c as u32);
                    packed.push(pack(&mut x, f, v, f.comps[c].1)?);
                }
                if small {
                    // sub-word element: and/or into the one word under the element's bit offset
                    let mut insert = zero;
                    let mut fieldmask = 0u32;
                    for c in 0..n {
                        let (off, width) = f.comps[c];
                        let m = mask_of(width) << off;
                        fieldmask |= m;
                        let s = x.shl(packed[c], u32::from(off));
                        insert = x.bin(BinOp::Or, insert, s);
                    }
                    let sh = base_bits.unwrap();
                    let km = x.k(fieldmask);
                    let field = x.bin(BinOp::Shl, km, sh);
                    let all = x.k(u32::MAX);
                    let inv = x.bin(BinOp::Xor, field, all);
                    let ins = x.bin(BinOp::Shl, insert, sh);
                    x.0.buf_atomic(res, AtomicOp::And, word, inv, None, pred)?;
                    x.0.buf_atomic(res, AtomicOp::Or, word, ins, None, pred)?;
                } else {
                    // whole-word elements: assemble each word from the components it holds (dword-aligned)
                    let mut words: Vec<Option<E::V>> = vec![None; nwords as usize];
                    for c in 0..n {
                        let (off, _) = f.comps[c];
                        let wi = usize::from(off / 32);
                        let s = if off % 32 != 0 { x.shl(packed[c], u32::from(off % 32)) } else { packed[c] };
                        words[wi] = Some(match words[wi] {
                            Some(prev) => x.bin(BinOp::Or, prev, s),
                            None => s,
                        });
                    }
                    for (wi, w) in words.into_iter().enumerate() {
                        if let Some(w) = w {
                            let idx = x.addk(word, wi as u32);
                            x.0.buf_store(res, idx, w, pred)?;
                        }
                    }
                }
            }
            k => bail!("tbuffer {k:?}"),
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------ global memory

    fn flat<E: Emit>(&self, em: &mut E, pc: u32, f: &Flat) -> Result<()> {
        if f.seg != FlatSeg::Global {
            bail!("{:?} segment: only global memory with an SGPR base is lowered (scratch/flat use console addresses)", f.seg);
        }
        if f.saddr.is_none() {
            bail!("global access through a 64-bit VGPR address (console GPU virtual address)");
        }
        if f.lds {
            bail!("global load to LDS");
        }
        let res = self.refl.site(pc).res.ok_or_else(|| anyhow!("{pc:#x}: global access without a reflected region"))?;
        let mut x = Bits(em);
        let byte = match f.kind {
            FlatKind::AddTid { .. } => {
                let lane = x.0.lane_id();
                let b4 = x.shl(lane, 2);
                x.addk(b4, f.offset as u32)
            }
            _ => {
                let v = x.0.vgpr(f.vaddr);
                x.addk(v, f.offset as u32)
            }
        };
        match f.kind {
            FlatKind::Load | FlatKind::AddTid { store: false } => {
                self.access(x.0, res, BufferKind::Load, &f.data, byte, f.vdst, false)
            }
            FlatKind::Store | FlatKind::AddTid { store: true } => {
                self.access(x.0, res, BufferKind::Store, &f.data, byte, f.vdata, false)
            }
            FlatKind::Atomic { op, wide } => {
                self.access(x.0, res, BufferKind::Atomic { op, wide }, &f.data, byte, f.vdata, f.cache.glc)?;
                Ok(())
            }
        }
    }

    // --------------------------------------------------------------------------------------------- LDS

    fn ds<E: Emit>(&self, em: &mut E, d: &Ds) -> Result<()> {
        if d.is_cross_lane() {
            bail!("cross-lane DS op {:?} is lowered by the wave module", d.kind);
        }
        if !d.is_plain_lds() {
            bail!("DS op {:#x} ({:?}, gds={}, src2={}) is not lowered", d.op, d.kind, d.gds, d.src2);
        }
        let mut x = Bits(em);
        let len = x.0.lds_words();
        let active = x.0.lane_active();
        let zero = x.k(0);
        let off16 = (d.offset1 << 8) | d.offset0;
        // helpers over word indexes
        let read = |x: &mut Bits<'_, E>, byte: E::V, n: u32| -> Vec<E::V> {
            let word = x.shr(byte, 2);
            (0..n)
                .map(|k| {
                    let idx = x.addk(word, k);
                    let v = x.0.lds_load(idx);
                    let ok = x.0.cmp(Cmp::Ult, idx, len);
                    x.0.sel(ok, v, zero)
                })
                .collect()
        };
        let write = |x: &mut Bits<'_, E>, byte: E::V, vals: &[E::V]| {
            let word = x.shr(byte, 2);
            for (k, v) in vals.iter().enumerate() {
                let idx = x.addk(word, k as u32);
                let ok = x.0.cmp(Cmp::Ult, idx, len);
                let pred = x.0.and_bool(active, ok);
                x.0.lds_store(idx, *v, pred);
            }
        };
        let eb = d.elem_bytes();
        match d.kind {
            DsKind::Read => {
                let a = x.0.vgpr(d.addr);
                let byte = x.addk(a, off16);
                match d.elem {
                    DsElem::B32 | DsElem::B64 | DsElem::B96 | DsElem::B128 => {
                        let n = eb.unwrap() / 4;
                        let vals = read(&mut x, byte, n);
                        for (k, v) in vals.into_iter().enumerate() {
                            x.0.set_vgpr(d.vdst + k as u32, v);
                        }
                    }
                    DsElem::U8 | DsElem::I8 | DsElem::U16 | DsElem::I16 | DsElem::D16 { .. } => {
                        let (bits, signed, d16hi) = sub_elem(d.elem)?;
                        let w = read(&mut x, byte, 1)[0];
                        let sh = {
                            let lowbits = x.and(byte, if bits == 8 { 3 } else { 2 });
                            x.shl(lowbits, 3)
                        };
                        let v = extract(&mut x, w, sh, bits, signed);
                        let out = match d16hi {
                            None => v,
                            Some(hi) => {
                                let old = x.0.vgpr(d.vdst);
                                let v16 = x.and(v, 0xffff);
                                if hi {
                                    let keep = x.and(old, 0x0000_ffff);
                                    let up = x.shl(v16, 16);
                                    x.bin(BinOp::Or, keep, up)
                                } else {
                                    let keep = x.and(old, 0xffff_0000);
                                    x.bin(BinOp::Or, keep, v16)
                                }
                            }
                        };
                        x.0.set_vgpr(d.vdst, out);
                    }
                }
            }
            DsKind::Read2 { st64 } => {
                let eb = eb.ok_or_else(|| anyhow!("read2 on a sub-dword element"))?;
                let scale = eb * if st64 { 64 } else { 1 };
                let a = x.0.vgpr(d.addr);
                let b0 = x.addk(a, d.offset0 * scale);
                let b1 = x.addk(a, d.offset1 * scale);
                let n = eb / 4;
                let v0 = read(&mut x, b0, n);
                let v1 = read(&mut x, b1, n);
                for (k, v) in v0.into_iter().chain(v1).enumerate() {
                    x.0.set_vgpr(d.vdst + k as u32, v);
                }
            }
            DsKind::Write => {
                let a = x.0.vgpr(d.addr);
                let byte = x.addk(a, off16);
                match d.elem {
                    DsElem::B32 | DsElem::B64 | DsElem::B96 | DsElem::B128 => {
                        let n = eb.unwrap() / 4;
                        let vals: Vec<E::V> = (0..n).map(|k| x.0.vgpr(d.data0 + k)).collect();
                        write(&mut x, byte, &vals);
                    }
                    DsElem::U8 | DsElem::U16 | DsElem::I8 | DsElem::I16 | DsElem::D16 { .. } => {
                        let (bits, _, hi) = sub_elem(d.elem)?;
                        let v0 = x.0.vgpr(d.data0);
                        let v1 = if hi == Some(true) { x.shr(v0, 16) } else { v0 };
                        let v2 = x.mask_bits(v1, bits);
                        let word = x.shr(byte, 2);
                        let ok = x.0.cmp(Cmp::Ult, word, len);
                        let pred = x.0.and_bool(active, ok);
                        let sh = {
                            let lowbits = x.and(byte, if bits == 8 { 3 } else { 2 });
                            x.shl(lowbits, 3)
                        };
                        let m = x.k(mask_of(bits));
                        let field = x.bin(BinOp::Shl, m, sh);
                        let all = x.k(u32::MAX);
                        let inv = x.bin(BinOp::Xor, field, all);
                        let ins = x.bin(BinOp::Shl, v2, sh);
                        x.0.lds_rmw(LdsRmw::Op(DsAtomic::And), word, inv, None, pred);
                        x.0.lds_rmw(LdsRmw::Op(DsAtomic::Or), word, ins, None, pred);
                    }
                }
            }
            DsKind::Write2 { st64 } => {
                let eb = eb.ok_or_else(|| anyhow!("write2 on a sub-dword element"))?;
                let scale = eb * if st64 { 64 } else { 1 };
                let a = x.0.vgpr(d.addr);
                let b0 = x.addk(a, d.offset0 * scale);
                let b1 = x.addk(a, d.offset1 * scale);
                let n = eb / 4;
                let v0: Vec<E::V> = (0..n).map(|k| x.0.vgpr(d.data0 + k)).collect();
                let v1: Vec<E::V> = (0..n).map(|k| x.0.vgpr(d.data1 + k)).collect();
                write(&mut x, b0, &v0);
                write(&mut x, b1, &v1);
            }
            DsKind::AddTid { write: w } => {
                // ADDR = (M0 & 0xffff) + offset + lane * 4 (RDNA2 ISA; KytyPS5 bugs.rs documents the M0 term)
                let m0 = x.0.sgpr_raw(124)?;
                let m0 = x.and(m0, 0xffff);
                let base = x.addk(m0, off16);
                let byte = if x.0.addtid_private() {
                    // every access of the program is a lane-private slot: slot = base >> log2(lanes * 4), one dword per lane
                    let shift = x.0.addtid_slot_shift();
                    let slot = x.shr(base, shift);
                    x.shl(slot, 2)
                } else {
                    let lane = x.0.lane_id();
                    let b4 = x.shl(lane, 2);
                    x.add(base, b4)
                };
                if w {
                    let v = x.0.vgpr(d.data0);
                    write(&mut x, byte, &[v]);
                } else {
                    let v = read(&mut x, byte, 1)[0];
                    x.0.set_vgpr(d.vdst, v);
                }
            }
            DsKind::Atomic { op, ret } => {
                if d.elem != DsElem::B32 {
                    bail!("64-bit LDS atomic");
                }
                let a = x.0.vgpr(d.addr);
                let byte = x.addk(a, off16);
                let word = x.shr(byte, 2);
                let ok = x.0.cmp(Cmp::Ult, word, len);
                let pred = x.0.and_bool(active, ok);
                let val = x.0.vgpr(d.data0);
                // mskor: MEM = (MEM & ~data0) | data1
                let aux = if op == DsAtomic::MskOr { Some(x.0.vgpr(d.data1)) } else { None };
                let old = x.0.lds_rmw(LdsRmw::Op(op), word, val, aux, pred);
                if ret {
                    x.0.set_vgpr(d.vdst, old);
                }
            }
            DsKind::CmpSt { ret, .. } => {
                // ds_cmpst: cmp = DATA, src = DATA2 (UNVERIFIED operand order, from the RDNA2 ISA pseudo-code)
                let a = x.0.vgpr(d.addr);
                let byte = x.addk(a, off16);
                let word = x.shr(byte, 2);
                let ok = x.0.cmp(Cmp::Ult, word, len);
                let pred = x.0.and_bool(active, ok);
                let cmpv = x.0.vgpr(d.data0);
                let src = x.0.vgpr(d.data1);
                let old = x.0.lds_rmw(LdsRmw::CmpSt, word, src, Some(cmpv), pred);
                if ret {
                    x.0.set_vgpr(d.vdst, old);
                }
            }
            DsKind::Swizzle | DsKind::Permute | DsKind::BPermute | DsKind::Other => unreachable!("filtered above"),
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------------ images

    fn image<E: Emit>(&self, em: &mut E, pc: u32, i: &Image) -> Result<()> {
        if i.tfe || i.lwe {
            bail!("image access with TFE/LWE (status dword)");
        }
        if i.r128 {
            bail!("image access through a 4-dword resource");
        }
        if matches!(i.kind, ImageKind::Load { pck: Some(_), .. } | ImageKind::Store { pck: true, .. }) {
            bail!("packed image load/store (_pck)");
        }
        if i.d16 && matches!(i.kind, ImageKind::Atomic(_) | ImageKind::ResInfo) {
            bail!("d16 on {:?}", i.kind);
        }
        let site = self.refl.site(pc);
        let image = site.res.ok_or_else(|| anyhow!("{pc:#x}: image instruction without a reflected binding"))?;
        if i.is_sampling() && site.samp.is_none() {
            bail!("{pc:#x}: sampling instruction without a reflected sampler");
        }
        let addr = if i.a16 {
            // AMD RDNA2 ISA, MIMG A16: normalized 2D color SAMPLE_LZ has only
            // U/V, packed as binary16 in the low/high halves of one VGPR.
            // Keep the other A16 operand maps (depth refs, bias, gradients,
            // array layers, integer coordinates, etc.) explicitly refused.
            ensure!(i.dim == ImageDim::D2 && i.nsa == 0 && !i.unorm && !i.d16
                && matches!(i.kind, ImageKind::Sample(m) if m == (SampleMods { lz: true, ..Default::default() })),
                "16-bit packed image addresses (a16) outside plain normalized 2D image_sample_lz");
            let packed = em.vgpr(i.vaddr0);
            let mask = em.ku(0xffff);
            let shift = em.ku(16);
            let lo = em.bin(BinOp::And, packed, mask);
            let hi = em.bin(BinOp::Shr, packed, shift);
            vec![(AddrComp::Coord(0), em.fop(FOp::F16ToF32, lo, None)),
                 (AddrComp::Coord(1), em.fop(FOp::F16ToF32, hi, None))]
        } else {
            i.addr_layout()?.into_iter().enumerate()
                .map(|(k, c)| (c, em.vgpr(i.addr_vgpr(k))))
                .collect()
        };
        // store / atomic source components; d16 data is binary16 pairs (float images: UNVERIFIED for integer d16)
        let mut data: Vec<E::V> = vec![];
        match i.kind {
            ImageKind::Store { .. } if i.d16 => {
                for j in 0..i.dmask.count_ones() {
                    let w = em.vgpr(i.vdata + j / 2);
                    let half = if j % 2 == 0 {
                        let m = em.ku(0xffff);
                        em.bin(BinOp::And, w, m)
                    } else {
                        let s = em.ku(16);
                        em.bin(BinOp::Shr, w, s)
                    };
                    data.push(em.fop(FOp::F16ToF32, half, None));
                }
            }
            _ => {
                for k in 0..i.data_dwords() {
                    data.push(em.vgpr(i.vdata + k));
                }
            }
        }
        let pred = em.lane_active();
        let out = em.image(&ImageReq { inst: *i, image, sampler: site.samp, addr, data, pred })?;
        let returns = !matches!(i.kind, ImageKind::Store { .. }) && (!matches!(i.kind, ImageKind::Atomic(_)) || i.cache.glc);
        if returns {
            if out.len() as u32 != i.result_components() {
                bail!("backend returned {} components for an op with {}", out.len(), i.result_components());
            }
            if i.d16 {
                let zero = em.ku(0);
                for (j, pair) in out.chunks(2).enumerate() {
                    let lo = em.fop(FOp::F32ToF16, pair[0], None);
                    let hi = match pair.get(1) {
                        Some(h) => {
                            let h = em.fop(FOp::F32ToF16, *h, None);
                            let s = em.ku(16);
                            em.bin(BinOp::Shl, h, s)
                        }
                        None => zero,
                    };
                    let w = em.bin(BinOp::Or, lo, hi);
                    em.set_vgpr(i.vdata + j as u32, w);
                }
            } else {
                for (k, v) in out.into_iter().enumerate() {
                    em.set_vgpr(i.vdata + k as u32, v);
                }
            }
        }
        Ok(())
    }
}

/// `(bits, signed, d16 half)` of a sub-dword LDS element.
fn sub_elem(e: DsElem) -> Result<(u8, bool, Option<bool>)> {
    Ok(match e {
        DsElem::U8 => (8, false, None),
        DsElem::I8 => (8, true, None),
        DsElem::U16 => (16, false, None),
        DsElem::I16 => (16, true, None),
        DsElem::D16 { elem, hi } => match elem {
            "u8" | "b8" => (8, false, Some(hi)),
            "i8" => (8, true, Some(hi)),
            "u16" | "b16" => (16, false, Some(hi)),
            other => bail!("d16 element {other}"),
        },
        other => bail!("not a sub-dword element: {other:?}"),
    })
}

/// Extract the `bits`-wide field at bit `sh` of `w` (sign-extended when `signed`).
fn extract<E: Emit>(x: &mut Bits<'_, E>, w: E::V, sh: E::V, bits: u8, signed: bool) -> E::V {
    if signed {
        let top = x.k(u32::from(32 - bits));
        let up = x.bin(BinOp::Sub, top, sh);
        let t = x.bin(BinOp::Shl, w, up);
        x.bin(BinOp::Sar, t, top)
    } else {
        let t = x.bin(BinOp::Shr, w, sh);
        x.mask_bits(t, bits)
    }
}

// ----------------------------------------------------------------------------------- typed format codec

/// Raw field (zero-extended to `width` bits) -> the instruction's result value.
fn unpack<E: Emit>(x: &mut Bits<'_, E>, f: &BufFmt, raw: E::V, width: u8) -> Result<E::V> {
    Ok(match f.numeric {
        Numeric::Float => match width {
            32 => raw,
            16 => x.0.fop(FOp::F16ToF32, raw, None),
            w => bail!("float field of {w} bits"),
        },
        Numeric::Uint => raw,
        Numeric::Sint => x.sext(raw, width),
        Numeric::Uscaled => x.0.fop(FOp::UToF, raw, None),
        Numeric::Sscaled => {
            let s = x.sext(raw, width);
            x.0.fop(FOp::SToF, s, None)
        }
        Numeric::Unorm => {
            let fl = x.0.fop(FOp::UToF, raw, None);
            let m = x.fk(mask_of(width) as f32);
            x.0.fop(FOp::Div, fl, Some(m))
        }
        Numeric::Snorm => {
            let s = x.sext(raw, width);
            let fl = x.0.fop(FOp::SToF, s, None);
            let m = x.fk(((1u32 << (width - 1)) - 1) as f32);
            let q = x.0.fop(FOp::Div, fl, Some(m));
            let lo = x.fk(-1.0);
            x.0.fop(FOp::Max, q, Some(lo))
        }
    })
}

/// Instruction operand -> raw field bits (masked to `width`).
fn pack<E: Emit>(x: &mut Bits<'_, E>, f: &BufFmt, v: E::V, width: u8) -> Result<E::V> {
    Ok(match f.numeric {
        Numeric::Float => match width {
            32 => v,
            16 => x.0.fop(FOp::F32ToF16, v, None),
            w => bail!("float field of {w} bits"),
        },
        Numeric::Uint => {
            if width >= 32 {
                v
            } else {
                let m = x.k(mask_of(width));
                x.bin(BinOp::UMin, v, m)
            }
        }
        Numeric::Sint => {
            if width >= 32 {
                v
            } else {
                let hi = x.k((1u32 << (width - 1)) - 1);
                let lo = x.k(!((1u32 << (width - 1)) - 1));
                let a = x.bin(BinOp::SMin, v, hi);
                let b = x.bin(BinOp::SMax, a, lo);
                x.mask_bits(b, width)
            }
        }
        Numeric::Uscaled => {
            let u = x.0.fop(FOp::FToU, v, None);
            let m = x.k(mask_of(width));
            x.bin(BinOp::UMin, u, m)
        }
        Numeric::Sscaled => {
            let s = x.0.fop(FOp::FToS, v, None);
            let hi = x.k((1u32 << (width - 1)) - 1);
            let lo = x.k(!((1u32 << (width - 1)) - 1));
            let a = x.bin(BinOp::SMin, s, hi);
            let b = x.bin(BinOp::SMax, a, lo);
            x.mask_bits(b, width)
        }
        Numeric::Unorm => {
            let one = x.fk(1.0);
            let zero = x.fk(0.0);
            let a = x.0.fop(FOp::Min, v, Some(one));
            let c = x.0.fop(FOp::Max, a, Some(zero));
            let m = x.fk(mask_of(width) as f32);
            let s = x.0.fop(FOp::Mul, c, Some(m));
            let r = x.0.fop(FOp::RoundEven, s, None);
            x.0.fop(FOp::FToU, r, None)
        }
        Numeric::Snorm => {
            let one = x.fk(1.0);
            let neg = x.fk(-1.0);
            let a = x.0.fop(FOp::Min, v, Some(one));
            let c = x.0.fop(FOp::Max, a, Some(neg));
            let m = x.fk(((1u32 << (width - 1)) - 1) as f32);
            let s = x.0.fop(FOp::Mul, c, Some(m));
            let r = x.0.fop(FOp::RoundEven, s, None);
            let i = x.0.fop(FOp::FToS, r, None);
            x.mask_bits(i, width)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reflect::SiteRes;
    use std::collections::BTreeMap;

    /// Single-lane reference machine: the semantics the SPIR-V backend has to reproduce (x5 generalises it).
    struct Ref {
        active: bool,
        v: [u32; 256],
        s: [u32; 128],
        bufs: Vec<Vec<u32>>,
        stride: u32,
        lds: Vec<u32>,
    }

    impl Ref {
        fn new() -> Self {
            Ref { active: true, v: [0; 256], s: [0; 128], bufs: vec![], stride: 0, lds: vec![] }
        }
    }

    impl Emit for Ref {
        type V = u32;
        fn ku(&mut self, x: u32) -> u32 {
            x
        }
        fn bin(&mut self, op: BinOp, a: u32, b: u32) -> u32 {
            match op {
                BinOp::Add => a.wrapping_add(b),
                BinOp::Sub => a.wrapping_sub(b),
                BinOp::Mul => a.wrapping_mul(b),
                BinOp::And => a & b,
                BinOp::Or => a | b,
                BinOp::Xor => a ^ b,
                BinOp::Shl => a.checked_shl(b).unwrap_or(0),
                BinOp::Shr => a.checked_shr(b).unwrap_or(0),
                BinOp::Sar => ((a as i32) >> b.min(31)) as u32,
                BinOp::UMin => a.min(b),
                BinOp::UMax => a.max(b),
                BinOp::SMin => (a as i32).min(b as i32) as u32,
                BinOp::SMax => (a as i32).max(b as i32) as u32,
                BinOp::UDiv => a / b,
            }
        }
        fn cmp(&mut self, op: Cmp, a: u32, b: u32) -> u32 {
            u32::from(match op {
                Cmp::Ult => a < b,
                Cmp::Uge => a >= b,
                Cmp::Eq => a == b,
                Cmp::Ne => a != b,
            })
        }
        fn and_bool(&mut self, a: u32, b: u32) -> u32 {
            a & b
        }
        fn sel(&mut self, c: u32, a: u32, b: u32) -> u32 {
            if c != 0 { a } else { b }
        }
        fn fop(&mut self, op: FOp, a: u32, b: Option<u32>) -> u32 {
            let (fa, fb) = (f32::from_bits(a), b.map(f32::from_bits).unwrap_or(0.0));
            match op {
                FOp::UToF => (a as f32).to_bits(),
                FOp::SToF => (a as i32 as f32).to_bits(),
                FOp::FToU => fa as u32,
                FOp::FToS => (fa as i32) as u32,
                FOp::Div => (fa / fb).to_bits(),
                FOp::Mul => (fa * fb).to_bits(),
                FOp::Min => fa.min(fb).to_bits(),
                FOp::Max => fa.max(fb).to_bits(),
                FOp::RoundEven => fa.round_ties_even().to_bits(),
                FOp::F16ToF32 | FOp::F32ToF16 => unimplemented!("binary16 in the reference machine"),
            }
        }
        fn lane_active(&mut self) -> u32 {
            u32::from(self.active)
        }
        fn lane_id(&mut self) -> u32 {
            0
        }
        fn vgpr(&mut self, r: u32) -> u32 {
            self.v[r as usize]
        }
        fn set_vgpr(&mut self, r: u32, v: u32) {
            self.v[r as usize] = v;
        }
        fn sgpr_raw(&mut self, raw: u32) -> Result<u32> {
            Ok(match raw {
                0..=105 | 124 => self.s[raw as usize],
                125 => 0,
                128..=192 => raw - 128,
                _ => bail!("scalar source {raw}"),
            })
        }
        fn set_sgpr(&mut self, r: u32, v: u32) {
            self.s[r as usize] = v;
        }
        fn buf_words(&mut self, res: usize) -> Result<u32> {
            Ok(self.bufs[res].len() as u32)
        }
        fn buf_load(&mut self, res: usize, word: u32) -> Result<u32> {
            Ok(self.bufs[res].get(word as usize).copied().unwrap_or(0))
        }
        fn buf_store(&mut self, res: usize, word: u32, val: u32, pred: u32) -> Result<()> {
            if pred != 0 {
                self.bufs[res][word as usize] = val;
            }
            Ok(())
        }
        fn buf_atomic(&mut self, res: usize, op: AtomicOp, word: u32, val: u32, _aux: Option<u32>, pred: u32) -> Result<u32> {
            if pred == 0 {
                return Ok(0);
            }
            let old = self.bufs[res][word as usize];
            self.bufs[res][word as usize] = match op {
                AtomicOp::And => old & val,
                AtomicOp::Or => old | val,
                AtomicOp::Add => old.wrapping_add(val),
                AtomicOp::Swap => val,
                other => bail!("reference machine: {other:?}"),
            };
            Ok(old)
        }
        fn buf_stride(&mut self, _res: usize) -> Result<u32> {
            Ok(self.stride)
        }
        fn texel(&mut self, _: usize, _: u32, _: Option<[u32; 4]>, _: u32) -> Result<[u32; 4]> {
            bail!("reference machine: texel buffers")
        }
        fn lds_words(&mut self) -> u32 {
            self.lds.len() as u32
        }
        fn lds_load(&mut self, word: u32) -> u32 {
            self.lds.get(word as usize).copied().unwrap_or(0)
        }
        fn lds_store(&mut self, word: u32, val: u32, pred: u32) {
            if pred != 0 {
                self.lds[word as usize] = val;
            }
        }
        fn lds_rmw(&mut self, op: LdsRmw, word: u32, val: u32, aux: Option<u32>, pred: u32) -> u32 {
            if pred == 0 {
                return 0;
            }
            let old = self.lds[word as usize];
            self.lds[word as usize] = match op {
                LdsRmw::Op(DsAtomic::And) => old & val,
                LdsRmw::Op(DsAtomic::Or) => old | val,
                LdsRmw::Op(DsAtomic::Add) => old.wrapping_add(val),
                LdsRmw::CmpSt => if Some(old) == aux { val } else { old },
                other => unimplemented!("{other:?}"),
            };
            old
        }
        fn image(&mut self, _: &ImageReq<u32>) -> Result<Vec<u32>> {
            bail!("reference machine: images")
        }
    }

    fn refl() -> Reflection {
        Reflection { sites: BTreeMap::from([(0u32, SiteRes { res: Some(0), samp: None })]), ..Default::default() }
    }

    fn run(m: &mut Ref, words: &[u32]) {
        let r = refl();
        let (inst, _) = MemInst::decode_at(words, 0).unwrap().unwrap();
        Lowerer { refl: &r }.lower(m, 0, &inst).unwrap();
    }

    #[test]
    fn mesh_tasks_export_keeps_original_store_predicate_and_neighbor_bins() {
        let (inst, _) = MemInst::decode_at(&[0xe078_1000, 0x8000_1506], 0).unwrap().unwrap();
        let raw = [37, 1, 0, 0];
        for (export, active, words) in [
            (true, true, 24), (false, true, 24), (true, false, 24),
            (true, true, 11), (true, true, 14), (true, true, 15),
        ] {
            let mut r = refl();
            r.mesh_tasks_export = export.then_some(0);
            let mut m = Ref::new();
            m.active = active;
            m.v[6] = 32;
            m.v[21..25].copy_from_slice(&raw);
            let mut expected = vec![0xabba_abba; words];
            m.bufs.push(expected.clone());
            Lowerer { refl: &r }.lower(&mut m, 0, &inst).unwrap();
            if active && words >= 12 {
                expected[8..12].copy_from_slice(&raw);
                if export && words >= 15 {
                    expected[12..15].copy_from_slice(&[37, 1, 1]);
                }
            }
            assert_eq!(m.bufs[0], expected, "export={export} active={active} words={words}");
        }
    }

    #[test]
    fn mubuf_idxen_load_uses_stride_and_offset() {
        let mut m = Ref::new();
        m.bufs = vec![(10..18).collect()];
        m.stride = 8; // bytes per record
        m.v[0] = 1; // index
        // buffer_load_dword v2, v0, s[4:7], 0 idxen offset:4  -> byte 1*8 + 4 = 12 -> word 3
        run(&mut m, &[(0x38 << 26) | (0x0c << 18) | (1 << 13) | 4, (2 << 8) | (1 << 16) | (128 << 24)]);
        assert_eq!(m.v[2], 13);
    }

    #[test]
    fn mubuf_store_byte_replaces_only_its_field() {
        let mut m = Ref::new();
        m.bufs = vec![vec![0, 0x1122_3344, 0]];
        m.v[0] = 5; // byte address (offen)
        m.v[1] = 0xab;
        // buffer_store_byte v1, v0, s[4:7], 0 offen
        run(&mut m, &[(0x38 << 26) | (0x18 << 18) | (1 << 12), (1 << 8) | (1 << 16) | (128 << 24)]);
        assert_eq!(m.bufs[0][1], 0x1122_ab44);
    }

    #[test]
    fn tbuffer_load_format_x_tessellation_unorm8_offen() {
        use crate::decode::{Enc, decode_program_general};

        for (w1, addr, dst) in [
            (0x8012_0d07, 7, 13), // CS2309 +0x48c
            (0x800b_0803, 3, 8),  // CS2319 +0x428
            (0x8014_0707, 7, 7),  // CS2374 +0x55c overwrites its address
        ] {
            let words = [0xe9c0_1000u32, w1, 0xbf81_0000];
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = decode_program_general(&code).unwrap();
            assert_eq!(prog.stop, None);
            assert_eq!(prog.ins[0].enc, Enc::MTBUF);
            assert_eq!(prog.ins[0].name, "tbuffer_load_format_x");
            let MemInst::Buffer(b) = MemInst::decode_at(&words, 0).unwrap().unwrap().0 else { panic!() };
            assert!(b.offen && !b.idxen);
            assert_eq!(b.data, BufferData::TFormat { comps: 1, d16: false, format: 56 });

            let mut m = Ref::new();
            m.bufs = vec![vec![0xffff_ffff, 0x1122_3380]];
            m.v.fill(0xdead_beef);
            m.v[addr] = 4;
            let mut expected = m.v;
            expected[dst] = (128.0f32 / 255.0).to_bits();
            run(&mut m, &words[..2]);
            assert_eq!(m.v, expected, "MTBUF second word {w1:#x}");
        }
    }

    #[test]
    fn tbuffer_unorm8_unpack_and_missing_defaults() {
        let mut m = Ref::new();
        m.bufs = vec![vec![0x0000_00ff]];
        // tbuffer_load_format_xyzw v[4:7], off, s[4:7], 0 format:8_8_8_8_UNORM(56)
        run(&mut m, &[(0x3a << 26) | (3 << 16) | (56 << 19), (4 << 8) | (1 << 16) | (128 << 24)]);
        assert_eq!(f32::from_bits(m.v[4]), 1.0);
        assert_eq!(f32::from_bits(m.v[5]), 0.0);
        assert_eq!(f32::from_bits(m.v[6]), 0.0);
        assert_eq!(f32::from_bits(m.v[7]), 0.0);
    }

    #[test]
    fn ds_read2_b32_reads_both_elements() {
        let mut m = Ref::new();
        m.lds = (0..16).collect();
        m.v[0] = 8; // byte address
        // ds_read2_b32 v[4:5], v0 offset0:1 offset1:3  -> bytes 12 and 20 -> words 3 and 5
        run(&mut m, &[(0x36 << 26) | (0x37 << 18) | 1 | (3 << 8), 4 << 24]);
        assert_eq!((m.v[4], m.v[5]), (3, 5));
    }

    #[test]
    fn s_buffer_load_without_binding_emits_nothing() {
        let mut m = Ref::new();
        let r = Reflection::default();
        // s_buffer_load_dword s8, s[4:7], 0x0
        let (inst, _) = MemInst::decode_at(&[(0x3d << 26) | (8 << 18) | (8 << 6) | 2, 125 << 25], 0).unwrap().unwrap();
        Lowerer { refl: &r }.lower(&mut m, 0, &inst).unwrap();
        assert_eq!(m.s[8], 0);
    }
}
