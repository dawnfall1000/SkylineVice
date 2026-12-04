//! Connect the shared memory semantics to the general SPIR-V emitter.
use super::lower::{BinOp, Cmp, Emit, FOp, ImageReq, LdsRmw, Lowerer};
use super::model::{AtomicOp, DsAtomic, DsKind, MemEnc, MemInst};
use crate::api::{DescKind, Stage};
use crate::builder::{deco, op, sc};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program, src9};
use crate::handlers::InstLower;
use crate::reflect::{Reflection, reflect};
use crate::sem::{self, Be};
use anyhow::{Context, Result, bail, ensure};
use std::rc::Rc;

pub struct Memory;
pub static HANDLER: Memory = Memory;
const KEY: &str = "memory";

struct State {
    reflection: Reflection,
    buffers: Vec<Option<u32>>,
    strides: Vec<Option<u32>>,
}

fn encoding(i: &Inst) -> Option<MemEnc> {
    Some(match i.enc {
        Enc::SMEM => MemEnc::Smem,
        Enc::MUBUF => MemEnc::Mubuf,
        Enc::MTBUF => MemEnc::Mtbuf,
        Enc::MIMG => MemEnc::Mimg,
        Enc::DS => MemEnc::Ds,
        Enc::FLAT => MemEnc::Flat,
        _ => return None,
    })
}

impl InstLower for Memory {
    fn name(&self) -> &'static str {
        KEY
    }

    fn claims(&self, i: &Inst) -> bool {
        encoding(i).is_some()
    }

    fn prepare(&self, cx: &mut Ctx<'_>, prog: &Program) -> Result<()> {
        if !prog.ins.iter().any(|i| self.claims(i)) {
            return Ok(());
        }
        let reflection = reflect(prog, cx.input, &Default::default())?;
        let mut buffers = vec![None; reflection.bindings.len()];
        let mut strides = vec![None; reflection.bindings.len()];
        for (n, binding) in reflection.bindings.iter().enumerate() {
            let desc = binding.origin.to_path();
            // Other descriptor types require native view/format contracts. Never substitute
            // a word buffer for an image or pick a format based on the console encoding.
            if binding.kind != DescKind::StorageBuffer || desc.dynamic {
                continue;
            }
            let (slot, var) = cx.descriptor(binding.kind.clone(), desc, binding.writable, |b| {
                let arr = b.runtime_array(b.t_u32, 4);
                let block = b.struct_ty(&[arr]);
                b.decorate(block, deco::BLOCK, &[]);
                b.member_decorate(block, 0, deco::OFFSET, &[0]);
                b.global_var(sc::STORAGE_BUFFER, block)
            });
            if !binding.writable {
                cx.b.decorate(var, deco::NON_WRITABLE, &[]);
            }
            buffers[n] = Some(var);
            if binding.needs_stride {
                strides[n] = Some(cx.push_field(&format!("buffer_stride_{slot}"), 1));
            }
        }
        cx.scratch.insert(
            KEY,
            Box::new(Rc::new(State {
                reflection,
                buffers,
                strides,
            })),
        );
        Ok(())
    }

    fn lower(&self, cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
        // s_getpc_b64-relative constant-table load (r34-a1): no descriptor, a SPIR-V constant array
        if let Some(r) = crate::pcrel::try_lower_site(cx, idx, i) {
            return r;
        }
        let mut lower = || -> Result<()> {
            // The context's instruction index is set by the driver prior to calling a handler.
            let enc = encoding(i).context("not a memory instruction")?;
            let inst = MemInst::decode(enc, &i.w[..usize::from(i.nw)])?;
            if let MemInst::Ds(ds) = &inst {
                ensure!(
                    cx.input.stage == Stage::Compute
                        && cx.input.compute.as_ref().is_some_and(|c| c.lds_dwords != 0),
                    "LDS requires a compute stage with a declared workgroup allocation"
                );
                match ds.kind {
                    DsKind::Atomic { op, .. } => {
                        ensure!(lds_atomic(op).is_some(), "LDS atomic {op:?} is not lowered")
                    }
                    DsKind::CmpSt { float: true, .. } => {
                        bail!("floating-point LDS compare/store is not lowered")
                    }
                    _ => {}
                }
            }
            let state = cx
                .scratch
                .get(KEY)
                .and_then(|v| v.downcast_ref::<Rc<State>>())
                .context("missing memory reflection")?
                .clone();
            Lowerer {
                refl: &state.reflection,
            }
            .lower(&mut Emitter { cx, state: &state }, i.pc, &inst)
        };
        lower().map_err(|why| cx.unsupported(idx, format!("{why:#}")))
    }
}

struct Emitter<'a, 'b> {
    cx: &'a mut Ctx<'b>,
    state: &'a State,
}

impl Emitter<'_, '_> {
    fn buffer(&self, res: usize) -> Result<u32> {
        self.state
            .buffers
            .get(res)
            .copied()
            .flatten()
            .with_context(|| {
                format!("binding {res} needs an unsupported dynamic or typed resource")
            })
    }

    fn ptr(b: &mut crate::builder::Builder, storage: u32, var: u32, word: u32) -> u32 {
        let ty = b.t_u32;
        if storage == sc::WORKGROUP {
            b.ptr_to(storage, ty, var, &[word])
        } else {
            let zero = b.ku(0);
            b.ptr_to(storage, ty, var, &[zero, word])
        }
    }

    /// The access chain and load are both inside the guard (including for empty buffers).
    fn load(&mut self, storage: u32, var: u32, word: u32, bound: u32) -> u32 {
        let pred = self.cmp(Cmp::Ult, word, bound);
        let zero = self.cx.b.ku(0);
        let ty = self.cx.b.t_u32;
        let tmp = self.cx.b.func_var(ty, None);
        self.cx.b.store(tmp, zero);
        let _: Result<()> = self.cx.b.guarded(pred, |b| {
            let ptr = Self::ptr(b, storage, var, word);
            let val = b.load(ty, ptr);
            b.store(tmp, val);
            Ok(())
        });
        self.cx.b.load(ty, tmp)
    }

    fn store(&mut self, storage: u32, var: u32, word: u32, val: u32, pred: u32) {
        let _: Result<()> = self.cx.b.guarded(pred, |b| {
            let ptr = Self::ptr(b, storage, var, word);
            b.store(ptr, val);
            Ok(())
        });
    }

    fn atomic(
        &mut self,
        storage: u32,
        var: u32,
        opcode: u16,
        word: u32,
        val: u32,
        aux: Option<u32>,
        pred: u32,
    ) -> u32 {
        let b = &mut self.cx.b;
        let ty = b.t_u32;
        let scope = b.ku(if storage == sc::WORKGROUP { 2 } else { 1 });
        let relaxed = b.ku(0);
        let tmp = b.func_var(ty, None);
        b.store(tmp, relaxed);
        let _: Result<()> = b.guarded(pred, |b| {
            let ptr = Self::ptr(b, storage, var, word);
            let old = if let Some(cmp) = aux {
                b.emit(opcode, ty, &[ptr, scope, relaxed, relaxed, val, cmp])
            } else {
                b.emit(opcode, ty, &[ptr, scope, relaxed, val])
            };
            b.store(tmp, old);
            Ok(())
        });
        b.load(ty, tmp)
    }

    fn lds_bound(&mut self) -> u32 {
        self.cx.lds();
        self.cx.b.ku(self.cx.lds_dwords())
    }
}

fn buffer_atomic(op: AtomicOp) -> Option<u16> {
    Some(match op {
        AtomicOp::Swap => op::ATOMIC_EXCHANGE,
        AtomicOp::CmpSwap => op::ATOMIC_COMPARE_EXCHANGE,
        AtomicOp::Add => op::ATOMIC_I_ADD,
        AtomicOp::Sub => op::ATOMIC_I_SUB,
        AtomicOp::SMin => op::ATOMIC_S_MIN,
        AtomicOp::UMin => op::ATOMIC_U_MIN,
        AtomicOp::SMax => op::ATOMIC_S_MAX,
        AtomicOp::UMax => op::ATOMIC_U_MAX,
        AtomicOp::And => op::ATOMIC_AND,
        AtomicOp::Or => op::ATOMIC_OR,
        AtomicOp::Xor => op::ATOMIC_XOR,
        _ => return None,
    })
}

fn lds_atomic(op: DsAtomic) -> Option<u16> {
    buffer_atomic(match op {
        DsAtomic::WrXchg => AtomicOp::Swap,
        DsAtomic::Add => AtomicOp::Add,
        DsAtomic::Sub => AtomicOp::Sub,
        DsAtomic::IMin => AtomicOp::SMin,
        DsAtomic::UMin => AtomicOp::UMin,
        DsAtomic::IMax => AtomicOp::SMax,
        DsAtomic::UMax => AtomicOp::UMax,
        DsAtomic::And => AtomicOp::And,
        DsAtomic::Or => AtomicOp::Or,
        DsAtomic::Xor => AtomicOp::Xor,
        _ => return None,
    })
}

impl Emit for Emitter<'_, '_> {
    type V = u32;

    fn ku(&mut self, x: u32) -> u32 {
        self.cx.b.ku(x)
    }
    fn bin(&mut self, op: BinOp, a: u32, b: u32) -> u32 {
        let cx = &mut self.cx.b;
        let opcode = match op {
            BinOp::Add => op::I_ADD,
            BinOp::Sub => op::I_SUB,
            BinOp::Mul => op::I_MUL,
            BinOp::And => op::BITWISE_AND,
            BinOp::Or => op::BITWISE_OR,
            BinOp::Xor => op::BITWISE_XOR,
            BinOp::Shl => return cx.shl(a, b),
            BinOp::Shr => return cx.shr(a, b),
            BinOp::Sar => return cx.sar(a, b),
            BinOp::UMin => return cx.ext_glsl(38, cx.t_u32, &[a, b]),
            BinOp::SMin => return cx.ext_glsl(39, cx.t_u32, &[a, b]),
            BinOp::UMax => return cx.ext_glsl(41, cx.t_u32, &[a, b]),
            BinOp::SMax => return cx.ext_glsl(42, cx.t_u32, &[a, b]),
            BinOp::UDiv => op::U_DIV,
        };
        cx.bin(opcode, a, b)
    }
    fn cmp(&mut self, op: Cmp, a: u32, b: u32) -> u32 {
        let opcode = match op {
            Cmp::Ult => op::U_LESS_THAN,
            Cmp::Uge => op::U_GREATER_THAN_EQUAL,
            Cmp::Eq => op::I_EQUAL,
            Cmp::Ne => op::I_NOT_EQUAL,
        };
        self.cx.b.ucmp(opcode, a, b)
    }
    fn and_bool(&mut self, a: u32, b: u32) -> u32 {
        self.cx.b.emit(op::LOGICAL_AND, self.cx.b.t_bool, &[a, b])
    }
    fn sel(&mut self, c: u32, a: u32, b: u32) -> u32 {
        self.cx.b.emit(op::SELECT, self.cx.b.t_u32, &[c, a, b])
    }
    fn fop(&mut self, op: FOp, a: u32, b: Option<u32>) -> u32 {
        let cx = &mut self.cx.b;
        match op {
            FOp::UToF => cx.u2f(a),
            FOp::SToF => cx.i2f(a),
            FOp::FToU => cx.f2u(a),
            FOp::FToS => cx.f2i(a),
            FOp::Div => cx.fbin(op::F_DIV, a, b.expect("binary FOp")),
            FOp::Mul => cx.fmul(a, b.expect("binary FOp")),
            FOp::Min => cx.fmin(a, b.expect("binary FOp")),
            FOp::Max => cx.fmax(a, b.expect("binary FOp")),
            FOp::RoundEven => cx.glsl1(crate::builder::glsl::ROUND_EVEN, a),
            FOp::F16ToF32 => sem::f16_to_f32(cx, a),
            FOp::F32ToF16 => sem::f32_to_f16_rne(cx, a),
        }
    }
    fn lane_active(&mut self) -> u32 {
        self.cx.lane_active()
    }
    fn lane_id(&mut self) -> u32 {
        self.cx.lane_id()
    }
    fn vgpr(&mut self, r: u32) -> u32 {
        self.cx.v(r)
    }
    fn set_vgpr(&mut self, r: u32, v: u32) {
        self.cx.set_v(r, v);
    }
    fn sgpr_raw(&mut self, raw: u32) -> Result<u32> {
        Ok(self.cx.src(src9(raw, None)?))
    }
    fn set_sgpr(&mut self, r: u32, v: u32) {
        self.cx.set_s(r, v);
    }
    fn buf_words(&mut self, res: usize) -> Result<u32> {
        let var = self.buffer(res)?;
        Ok(self.cx.b.emit(op::ARRAY_LENGTH, self.cx.b.t_u32, &[var, 0]))
    }
    fn buf_load(&mut self, res: usize, word: u32) -> Result<u32> {
        let var = self.buffer(res)?;
        let bound = self.buf_words(res)?;
        Ok(self.load(sc::STORAGE_BUFFER, var, word, bound))
    }
    fn buf_store(&mut self, res: usize, word: u32, val: u32, pred: u32) -> Result<()> {
        self.store(sc::STORAGE_BUFFER, self.buffer(res)?, word, val, pred);
        Ok(())
    }
    fn buf_atomic(
        &mut self,
        res: usize,
        op: AtomicOp,
        word: u32,
        val: u32,
        aux: Option<u32>,
        pred: u32,
    ) -> Result<u32> {
        let opcode =
            buffer_atomic(op).with_context(|| format!("buffer atomic {op:?} is not lowered"))?;
        Ok(self.atomic(
            sc::STORAGE_BUFFER,
            self.buffer(res)?,
            opcode,
            word,
            val,
            aux,
            pred,
        ))
    }
    fn buf_stride(&mut self, res: usize) -> Result<u32> {
        let at = self
            .state
            .strides
            .get(res)
            .copied()
            .flatten()
            .context("missing native buffer stride")?;
        Ok(self.cx.push_dword(at))
    }
    fn texel(
        &mut self,
        res: usize,
        _elem: u32,
        _store: Option<[u32; 4]>,
        _pred: u32,
    ) -> Result<[u32; 4]> {
        bail!("texel binding {res} has no verified typed view lowering")
    }
    fn lds_words(&mut self) -> u32 {
        self.lds_bound()
    }
    fn lds_load(&mut self, word: u32) -> u32 {
        let var = self.cx.lds();
        let bound = self.lds_bound();
        self.load(sc::WORKGROUP, var, word, bound)
    }
    fn lds_store(&mut self, word: u32, val: u32, pred: u32) {
        let var = self.cx.lds();
        self.store(sc::WORKGROUP, var, word, val, pred);
    }
    fn lds_rmw(&mut self, op: LdsRmw, word: u32, val: u32, aux: Option<u32>, pred: u32) -> u32 {
        let opcode = match op {
            LdsRmw::CmpSt => op::ATOMIC_COMPARE_EXCHANGE,
            LdsRmw::Op(op) => lds_atomic(op).expect("LDS operation checked before emission"),
        };
        let var = self.cx.lds();
        self.atomic(sc::WORKGROUP, var, opcode, word, val, aux, pred)
    }
    fn image(&mut self, req: &ImageReq<u32>) -> Result<Vec<u32>> {
        bail!(
            "image binding {} has no verified typed view lowering for {:?}",
            req.image,
            req.inst.kind
        )
    }
}
