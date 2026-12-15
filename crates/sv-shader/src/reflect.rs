//! Descriptor reflection: which engine resources does a program touch, and which Vulkan descriptors and
//! engine bind-record slots do they map to.
//!
//! A console shader receives V# (buffer), T# (image) and S# (sampler) descriptors either **directly in user
//! SGPRs** (AGC `SetUserData`-style, what the engine's SH bind builder `002EC680` packs) or **through memory**
//! (`s_load` from a pointer pair in user data). The PC never has console descriptor words: the native owners
//! bind engine resources by their *bind record* (`SlotKey { stage, table, slot, dword }` of
//! `prim/startup_reader_draws.rs`: tables A/C = 16-byte buffer descriptors, B/D = 32-byte image descriptors,
//! F = 8-byte buffer addresses, `dword` = the user-data dword the entry feeds). This module recovers, by a
//! forward SGPR-provenance dataflow over the decoded program, the *identity* of every descriptor the memory
//! instructions use (`Origin`), merges the uses of one identity into one binding, and produces
//!
//! * the Vulkan descriptor list (`api::Descriptor`, set 0, dense bindings in first-use order),
//! * for each binding the engine bind-record class it must be served from ([`EngineWant`]),
//! * [`bind_map`], which joins that list with the pass's decoded slot entries into the `slots` table of a
//!   `NativePipeline`, and [`check_binding_compat`], the bind-time guard against the native binding facts
//!   (format class, dimension, storage usage, multisampling).
//!
//! Nothing here reads shader payload beyond the decoded instruction stream and no console word is decoded
//! except static sampler constants assembled by the shader itself (`s_mov_b32 sN, literal` quads), which are
//! shader constants rather than engine resources.
//!
//! Layout facts for static S# words follow the Prospero sampler resource (KytyPS5
//! `graphics/shader/shaderBindings.h`, reference only); the retail dump has not been used to confirm them
//! yet (witness: the static sampler census rows in `target/census/r31-x3-mem.tsv`).

use crate::api::{Comp, DescKind, Descriptor, ImageDim as ApiDim, ResourcePath, StageInput};
use crate::cpu::Cpu;
use crate::sem::{self, SIn};
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::mem::bindless::{self, IndexLoad};
use crate::mem::model::{
    BufferData, BufferKind, Deriv, ImageDim, ImageKind, MemEnc, MemError, MemInst, ResourceUse, SampleMods, Smem, SmemKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

// ------------------------------------------------------------------------------------------------ errors

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReflectError {
    /// The instruction at `pc` could not be decoded by the memory model.
    Mem { pc: u32, err: MemError },
    /// A descriptor operand of the instruction at `pc` is not a recovered user dword, constant or scalar load.
    Provenance { pc: u32, what: String },
    /// One identity is used in incompatible ways (buffer and image, two dimensions, sampled and written, ...).
    Conflict { key: String, what: String },
    /// A form the reflection has no Vulkan mapping for.
    Unsupported { pc: u32, what: String },
}

impl fmt::Display for ReflectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mem { pc, err } => write!(f, "{pc:#x}: {err}"),
            Self::Provenance { pc, what } => write!(f, "{pc:#x}: descriptor provenance: {what}"),
            Self::Conflict { key, what } => write!(f, "resource {key}: {what}"),
            Self::Unsupported { pc, what } => write!(f, "{pc:#x}: unsupported: {what}"),
        }
    }
}
impl std::error::Error for ReflectError {}

// ----------------------------------------------------------------------------------------------- origins

/// Where a descriptor or pointer comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Root {
    /// The 64-bit pointer held in user dwords `k, k+1` (engine: table F entry or a buffer address).
    UserPointer(u16),
    /// Descriptor words held directly in user dwords starting at `k` (engine: tables A/B/C/D entry).
    UserDescriptor(u16),
    /// The raw byte buffer whose packed qword `(address >> 4) | (16-byte units << 44)` is in user dwords
    /// `k, k+1` (r63-desc). The stock emitter builds exactly this qword for the two inline pointer ranges
    /// `pass[+0x58]`/`pass[+0x5A]` (ELF `0008F590..0008F5DB` from ctx+D9C0/+D9E0, `0008F6C0..0008F70B` from
    /// ctx+DA00/+DA20) and the shader rebuilds the V# from it (see `inline_vsharp`).
    UserInlineBuffer(u16),
}

/// One pointer load from a region: `(byte offset in the parent, the parent is the contents of a V#, runtime index)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hop {
    pub byte: u32,
    pub through_vsharp: bool,
    pub dynamic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Origin {
    pub root: Root,
    pub chain: Vec<Hop>,
    /// Byte offset of the descriptor (or of the region start, for a region origin) in the last region.
    pub byte: u32,
    pub dynamic: bool,
}

/// Sentinel chain entry marking "the register itself", for [`Origin::to_path`].
pub const DIRECT_MARK: u32 = u32::MAX;
/// Sentinel chain entry of a [`Root::UserInlineBuffer`] path (`USER[k][0xfffffffe]+0x0`).
pub const INLINE_MARK: u32 = u32::MAX - 1;
/// V# word 3 the compiler pairs with an inline buffer qword: DST_SEL X/0/0/0, OOB_SELECT 3 (raw: byte
/// bounds against NUM_RECORDS, stride 1). Only this exact word is admitted (`inline_vsharp`).
pub const INLINE_W3: u32 = 0x3000_5004;

impl Origin {
    /// One fixed S# entry behind the global sampler V# at USER[0]{0x0}.
    /// A runtime-indexed bank has its own array and count contract.
    fn fixed_global_sampler(&self) -> bool {
        self.root == Root::UserPointer(0)
            && !self.dynamic
            && self.byte % bindless::SAMPLER_ENTRY_BYTES == 0
            && matches!(self.chain.as_slice(), [Hop { byte: 0, through_vsharp: true, dynamic: false }])
    }

    /// Origin whose descriptor words are not behind any memory read.
    pub fn is_direct(&self) -> bool {
        matches!(self.root, Root::UserDescriptor(_)) && self.chain.is_empty()
    }

    /// `(pointer user dword, dword offset)` of the engine table entry that carries this *descriptor* identity.
    ///
    /// Retail inventory fact (`target/census/r31-x3-origins.tsv`): every program with resources has an inline SRT
    /// of `srt_dwords` user dwords starting at user dword 0 whose pointer pairs open the descriptor tables; a T#/V#
    /// sits at `byte` inside the table behind pointer `k`. The engine's pass-table entry feeding `dword` is taken to
    /// be that byte offset / 4 (INFERENCE from `SlotKey.dword` being a 10-bit user-data offset; `bind_map` fails
    /// with `NoSlot`/`ClassMismatch` at the first bound pass if it is wrong).
    pub fn descriptor_slot(&self) -> Option<(u16, u16)> {
        match (self.root, self.chain.is_empty()) {
            (Root::UserPointer(k), true) if self.byte % 4 == 0 && !self.dynamic => Some((k, (self.byte / 4) as u16)),
            // descriptor words directly in user registers (not used by the retail inventory)
            (Root::UserDescriptor(k), true) if self.byte == 0 => Some((u16::MAX, k)),
            _ => None,
        }
    }

    /// Slot of a *pointer entry*: a region reached through one pointer stored in a table (engine table F entry).
    pub fn pointer_slot(&self) -> Option<(u16, u16)> {
        match (self.root, self.chain.as_slice()) {
            (Root::UserPointer(k), [h]) if !h.through_vsharp && !h.dynamic && h.byte % 4 == 0 && self.byte == 0 => {
                Some((k, (h.byte / 4) as u16))
            }
            _ => None,
        }
    }

    /// The descriptor an s_buffer_load base opened: a region whose last hop is "contents of the V# stored there"
    /// is the same buffer as that V#.
    pub fn canonical_buffer(mut self) -> Origin {
        if let Some(h) = self.chain.last().copied() {
            if h.through_vsharp && self.byte == 0 {
                self.chain.pop();
                self.byte = h.byte;
                self.dynamic = h.dynamic;
            }
        }
        self
    }

    /// `api::ResourcePath` rendering. Direct descriptors use the sentinel chain entry [`DIRECT_MARK`] (the
    /// proposed additive `ResourcePath::direct(k)` of the handoff replaces it).
    pub fn to_path(&self) -> ResourcePath {
        let (user_sgpr, mut chain) = match self.root {
            Root::UserPointer(k) => (k, Vec::new()),
            Root::UserDescriptor(k) => (k, vec![(DIRECT_MARK, false)]),
            Root::UserInlineBuffer(k) => (k, vec![(INLINE_MARK, false)]),
        };
        chain.extend(self.chain.iter().map(|h| (h.byte, h.through_vsharp)));
        ResourcePath { user_sgpr, chain, byte: self.byte, dynamic: self.dynamic }
    }

    pub fn key(&self) -> String {
        self.to_path().key()
    }
}

// ------------------------------------------------------------------------------- SGPR provenance dataflow

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sym {
    Undef,
    /// user dword `k` as passed in at wave start.
    Usr(u16),
    Const(u32),
    /// dword `d` of the scalar load at instruction index `site`.
    Ld(u32, u8),
    /// A dword derived from one load after replacing some of its bits, not an unchanged descriptor word.
    PatchedLd(u32, u8),
    /// Unknown value, but this many low bits are zero on every reaching definition.
    Aligned(u8),
    /// Steps of the V# the compiler rebuilds from an inline buffer qword in user dwords `k, k+1`
    /// ([`Root::UserInlineBuffer`]): low / high dword of `(USER[k+1]:USER[k]) << 4`, that high dword
    /// `& 0xffff` (BASE_ADDRESS_HI), then `| 0x10000` (+ STRIDE 1 = V# word 1), `USER[k+1] >> 12` (16-byte
    /// units), and the low dword of `(units:0) << 4` (NUM_RECORDS in bytes = V# word 2).
    InlineLo(u16),
    InlineHi(u16),
    InlineHiAddr(u16),
    InlineW1(u16),
    InlineUnits(u16),
    InlineW2(u16),
    /// The scalar a constant-lane `v_readlane_b32` at instruction index `idx` reloaded from a spill bank the
    /// CFG proof (`wave::spill`) did not establish as a private scalar: unknown, like `Other`, but the
    /// refusal can name the bank instead of a generic provenance failure (r63-desc).
    UnprovenReload(u32),
    Other,
}

type State = [Sym; 128];

fn alignment_bits(s: Sym) -> u8 {
    match s {
        Sym::Const(n) => n.trailing_zeros() as u8,
        Sym::Aligned(n) => n,
        _ => 0,
    }
}

fn join_sym(a: Sym, b: Sym) -> Sym {
    match (a, b) {
        (x, y) if x == y => x,
        (Sym::Undef, Sym::Aligned(_) | Sym::Const(_)) | (Sym::Aligned(_) | Sym::Const(_), Sym::Undef) => Sym::Other,
        (Sym::Aligned(a), Sym::Aligned(b)) => Sym::Aligned(a.min(b)),
        (Sym::Const(a), Sym::Const(b)) => {
            let bits = a.trailing_zeros().min(b.trailing_zeros()) as u8;
            if bits == 0 { Sym::Other } else { Sym::Aligned(bits) }
        }
        (Sym::Aligned(a), Sym::Const(b)) | (Sym::Const(b), Sym::Aligned(a)) => Sym::Aligned(a.min(b.trailing_zeros() as u8)),
        (Sym::Undef, y) => y,
        (x, Sym::Undef) => x,
        _ => Sym::Other,
    }
}

fn join(a: &mut State, b: &State) -> bool {
    let mut changed = false;
    for k in 0..128 {
        let n = join_sym(a[k], b[k]);
        if n != a[k] {
            a[k] = n;
            changed = true;
        }
    }
    changed
}

fn is_cbranch(n: &str) -> bool {
    n.starts_with("s_cbranch")
}

struct Block {
    first: usize,
    last: usize,
    succ: Vec<usize>,
}

fn build_blocks(p: &Program) -> Vec<Block> {
    let n = p.ins.len();
    if n == 0 {
        return vec![];
    }
    let mut leader = vec![false; n + 1];
    leader[0] = true;
    for (k, i) in p.ins.iter().enumerate() {
        if i.enc == Enc::SOPP && (i.name == "s_branch" || is_cbranch(i.name)) {
            if let Some(t) = p.index_of(i.branch_target()) {
                leader[t] = true;
            }
            leader[k + 1] = true;
        } else if i.name == "s_endpgm" || i.name == "s_trap" {
            leader[k + 1] = true;
        }
    }
    let starts: Vec<usize> = (0..n).filter(|&k| leader[k]).collect();
    let mut blocks: Vec<Block> = starts
        .iter()
        .enumerate()
        .map(|(bi, &s)| Block { first: s, last: starts.get(bi + 1).copied().unwrap_or(n) - 1, succ: vec![] })
        .collect();
    let find = |idx: usize| starts.binary_search(&idx).ok();
    for bi in 0..blocks.len() {
        let last = &p.ins[blocks[bi].last];
        let next = blocks[bi].last + 1;
        let mut succ = vec![];
        if last.enc == Enc::SOPP && last.name == "s_branch" {
            succ.extend(p.index_of(last.branch_target()).and_then(find));
        } else if last.enc == Enc::SOPP && is_cbranch(last.name) {
            succ.extend(p.index_of(last.branch_target()).and_then(find));
            succ.extend(find(next).filter(|_| next < n));
        } else if last.name != "s_endpgm" && last.name != "s_trap" && next < n {
            succ.extend(find(next));
        }
        blocks[bi].succ = succ;
    }
    blocks
}

fn wide(name: &str) -> bool {
    name.ends_with("_b64") || name.ends_with("_u64") || name.ends_with("_i64")
}

/// SGPRs `i` overwrites with something other than a plain move/load: `(first, count)`.
fn clobbers(i: &Inst, wave32: bool) -> Option<(u32, u32)> {
    let w = i.w[0];
    let mask_words = if wave32 { 1 } else { 2 };
    match i.enc {
        Enc::SOP1 | Enc::SOP2 | Enc::SOPK => Some(((w >> 16) & 0x7f, if wide(i.name) { 2 } else { 1 })),
        Enc::SMEM => None, // handled by the caller (writes `Ld`)
        Enc::VOP1 if i.name == "v_readfirstlane_b32" => Some(((w >> 17) & 0xff, 1)),
        Enc::VOP2 if i.name == "v_addc_u32" => Some((106, mask_words)),
        Enc::VOPC => Some(if i.name.starts_with("v_cmpx") {
            (126, mask_words)
        } else if w & 0x1ff == 249 && i.w[1] & (1 << 15) != 0 {
            // VOPC SDWA SD/SDST writes the named mask, not the next scalar
            // in Wave32. CS 69 +0x500 writes s1; s2 is still USER[2].
            ((i.w[1] >> 8) & 0x7f, mask_words)
        } else {
            (106, mask_words)
        }),
        Enc::VOP3 => {
            if i.name == "v_readlane_b32" {
                Some((w & 0xff, 1))
            } else if i.name.starts_with("v_cmp") {
                Some((if i.name.starts_with("v_cmpx") { 126 } else { w & 0xff }, mask_words))
            } else if matches!(i.name, "v_addc_u32" | "v_add_co_u32" | "v_sub_co_u32" | "v_subb_co_u32") {
                Some(((w >> 8) & 0x7f, mask_words))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn sym_of_src(st: &State, s: Src, hi: bool) -> Option<u32> {
    match s {
        Src::K(lo, h) => Some(if hi { h } else { lo }),
        Src::S(r) if r + u32::from(hi) <= 107 || r == 124 && !hi => match st[r as usize + usize::from(hi)] {
            Sym::Const(c) => Some(c),
            _ => None,
        },
        _ => None,
    }
}

/// Constant-fold a scalar ALU instruction whose operands are all known: `(lo, hi, dwords)`. The compiler
/// assembles *static samplers* (and some V#s) this way (`s_bfm_b64`, `s_lshl_b32`, ...), so every sampler use in
/// the menu-path inventory depends on it. SCC-dependent forms are not folded.
fn fold_salu(st: &State, i: &Inst) -> Option<([u32; 2], u8)> {
    let w = i.w[0];
    let lit = i.lit();
    let (a, b): (Src, Src) = match i.enc {
        Enc::SOP1 => (src9(w & 0xff, lit).ok()?, Src::K(0, 0)),
        Enc::SOP2 => (src9(w & 0xff, lit).ok()?, src9((w >> 8) & 0xff, lit).ok()?),
        Enc::SOPK => {
            let imm = i.simm16() as u16 as i16 as i32 as u32;
            (Src::K(imm, if imm >> 31 != 0 { u32::MAX } else { 0 }), Src::K(0, 0))
        }
        _ => return None,
    };
    let d = ((w >> 16) & 0x7f) as usize;
    let (a, b) = if i.enc == Enc::SOPK && matches!(i.name, "s_mulk_i32" | "s_addk_i32") {
        // `dst = dst op imm`
        let Sym::Const(old) = st[d.min(127)] else { return None };
        (Src::K(old, 0), a)
    } else {
        (a, b)
    };
    if i.name.contains("addc") || i.name.contains("subb") || i.name.starts_with("s_cselect") {
        return None; // depend on SCC
    }
    let a0 = sym_of_src(st, a, false)?;
    let b0 = sym_of_src(st, b, false)?;
    let (a1, b1) = (sym_of_src(st, a, true).unwrap_or(0), sym_of_src(st, b, true).unwrap_or(0));
    let old = [match st[d.min(127)] { Sym::Const(c) => c, _ => 0 }, 0];
    let out = sem::salu(&mut Cpu, i.name, SIn { a: [a0, a1], b: [b0, b1], scc: 0, old, exec: [0, 0] }).ok()??;
    if out.exec.is_some() || out.dwords == 0 {
        return None;
    }
    Some((out.d, out.dwords))
}

/// Descriptor provenance can flow through x | 0. SCC is a separate output.
fn or_zero_source(st: &State, i: &Inst) -> Option<Sym> {
    if i.enc != Enc::SOP2 || i.name != "s_or_b32" {
        return None;
    }
    let a = src9(i.w[0] & 0xff, i.lit()).ok()?;
    let b = src9((i.w[0] >> 8) & 0xff, i.lit()).ok()?;
    let source = if sym_of_src(st, a, false) == Some(0) {
        b
    } else if sym_of_src(st, b, false) == Some(0) {
        a
    } else {
        return None;
    };
    Some(match source {
        Src::S(r) if r <= 107 || r == 124 => st[r as usize],
        _ => Sym::Other,
    })
}

/// The SCC produced by a forwarding ALU op must not escape along any path.
fn scc_dead_after(prog: &Program, blocks: &[Block], block: usize, idx: usize) -> bool {
    let mut pending = vec![(block, idx + 1)];
    let mut seen = BTreeSet::new();
    'walk: while let Some((b, start)) = pending.pop() {
        if !seen.insert((b, start)) {
            continue;
        }
        for i in &prog.ins[start..blocks[b].last + 1] {
            if i.name.is_empty() || matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64" | "s_rfe_b64" | "s_cbranch_join" | "s_cbranch_g_fork") {
                return false;
            }
            if i.enc == Enc::SOPP && (i.name == "s_branch" || is_cbranch(i.name))
                && prog.index_of(i.branch_target()).is_none()
            {
                return false;
            }
            let Some(access) = crate::regs::access(i) else { return false };
            if access.scc_read {
                return false;
            }
            if access.scc_write {
                continue 'walk;
            }
        }
        pending.extend(blocks[b].succ.iter().map(|&s| (s, blocks[s].first)));
    }
    true
}

/// One 32-bit step of the inline buffer V# rebuild (see [`Sym::InlineLo`]); `sym_*` are the operands'
/// provenance and `k_*` their constant values.
fn inline_step(name: &str, sym_a: Sym, sym_b: Sym, k_a: Option<u32>, k_b: Option<u32>) -> Option<Sym> {
    match (name, sym_a, sym_b) {
        ("s_and_b32", Sym::InlineHi(k), _) if k_b == Some(0xffff) => Some(Sym::InlineHiAddr(k)),
        ("s_and_b32", _, Sym::InlineHi(k)) if k_a == Some(0xffff) => Some(Sym::InlineHiAddr(k)),
        ("s_or_b32", Sym::InlineHiAddr(k), _) if k_b == Some(0x10000) => Some(Sym::InlineW1(k)),
        ("s_or_b32", _, Sym::InlineHiAddr(k)) if k_a == Some(0x10000) => Some(Sym::InlineW1(k)),
        ("s_lshr_b32", Sym::Usr(hi), _) if hi >= 1 && k_b == Some(12) => Some(Sym::InlineUnits(hi - 1)),
        _ => None,
    }
}

/// `s_lshl_b64 d, s[r:r+1], 4` of the inline qword or of its 16-byte unit count (see [`Sym::InlineLo`]).
fn inline_pair(lo: Sym, hi: Sym, shift: Option<u32>) -> Option<[Sym; 2]> {
    if shift != Some(4) {
        return None;
    }
    match (lo, hi) {
        (Sym::Usr(k), Sym::Usr(k1)) if k1 == k + 1 => Some([Sym::InlineLo(k), Sym::InlineHi(k)]),
        // `USER[k+1] >> 12` has at most 20 bits, so the high dword of `(units:0) << 4` is 0.
        (Sym::InlineUnits(k), Sym::Const(0)) => Some([Sym::InlineW2(k), Sym::Const(0)]),
        _ => None,
    }
}

/// The user dword `k` of an inline buffer whose V# words are exactly the compiler's rebuild of the packed
/// qword: BASE = qword[43:0] << 4, STRIDE 1, NUM_RECORDS = qword[63:44] * 16 bytes, word 3 [`INLINE_W3`].
fn inline_vsharp(syms: &[Sym]) -> Option<u16> {
    match syms {
        [Sym::InlineLo(k), Sym::InlineW1(k1), Sym::InlineW2(k2), Sym::Const(INLINE_W3)] if k == k1 && k == k2 => Some(*k),
        _ => None,
    }
}

/// Apply `i` to `st`. `idx` is the instruction index (the site of a scalar load).
fn step(st: &mut State, idx: usize, i: &Inst, wave32: bool) {
    let w = i.w[0];
    // plain copies keep the source's provenance (user dword, load dword) as well as constants
    if i.enc == Enc::SOP1 && matches!(i.name, "s_mov_b32" | "s_mov_b64") {
        let (d, n) = (((w >> 16) & 0x7f) as usize, if i.name == "s_mov_b64" { 2 } else { 1 });
        if d + n <= 108 || d == 124 && n == 1 {
            let raw = w & 0xff;
            for k in 0..n {
                st[d + k] = match src9(raw, i.lit()) {
                    Ok(Src::K(lo, hi)) => Sym::Const(if k == 0 { lo } else { hi }),
                    Ok(Src::S(r)) if r + k as u32 <= 107 || r == 124 && k == 0 => st[r as usize + k],
                    _ => Sym::Other,
                };
            }
            return;
        }
    }
    if matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK) {
        if let Some(([lo, hi], n)) = fold_salu(st, i) {
            let d = ((w >> 16) & 0x7f) as usize;
            if d + usize::from(n) <= 108 || d == 124 && n == 1 {
                st[d] = Sym::Const(lo);
                if n == 2 {
                    st[d + 1] = Sym::Const(hi);
                }
                return;
            }
        }
    }
    if i.enc == Enc::SMEM {
        if let Ok(MemInst::Smem(s)) = MemInst::decode(MemEnc::Smem, &i.w[..2]) {
            if matches!(s.kind, SmemKind::Load | SmemKind::BufferLoad) {
                for k in 0..u32::from(s.dwords) {
                    let r = (s.sdata + k) as usize;
                    if r < 128 {
                        st[r] = Sym::Ld(idx as u32, k as u8);
                    }
                }
            }
        }
        return;
    }
    if i.enc == Enc::SOP2 {
        let dst = i.sdst7() as usize;
        if dst <= 107 || dst == 124 {
            let a = src9(w & 0xff, i.lit()).ok();
            let b = src9((w >> 8) & 0xff, i.lit()).ok();
            let constant = |s: Option<Src>| s.and_then(|s| sym_of_src(st, s, false));
            let symbol = |s: Option<Src>| match s {
                Some(Src::S(r)) if r <= 107 || r == 124 => st[r as usize],
                _ => Sym::Other,
            };
            // r63-desc: the inline buffer V# rebuild (`Root::UserInlineBuffer`), exact operand forms only.
            if i.name == "s_lshl_b64" && dst + 1 <= 107 {
                if let Some(Src::S(r)) = a.filter(|_| i.w[0] & 0xff <= 106) {
                    if let Some([lo, hi]) = inline_pair(st[r as usize], st[r as usize + 1], constant(b)) {
                        st[dst] = lo;
                        st[dst + 1] = hi;
                        return;
                    }
                }
            }
            if let Some(out) = inline_step(i.name, symbol(a), symbol(b), constant(a), constant(b)) {
                st[dst] = out;
                return;
            }
            // r49-p3: `x | 0` is `x` bit for bit (an `_a` sampler dword 3 whose ballot bits were proven 0 by
            // `quadadj::erase_single_sample`): keep the other operand's provenance.
            if let Some(copy) = or_zero_source(st, i) {
                st[dst] = copy;
                return;
            }
            // Vertex fetch preserves the three address/stride/range words but replaces
            // parts of W3 (format and component selectors), optionally selecting the original.
            let patched = match (i.name, symbol(a), symbol(b)) {
                ("s_and_b32", Sym::Ld(site, 3), _) if constant(b) == Some(0xfff8_0000) => Some(site),
                ("s_and_b32", _, Sym::Ld(site, 3)) if constant(a) == Some(0xfff8_0000) => Some(site),
                ("s_or_b32", Sym::PatchedLd(site, 3), _) | ("s_or_b32", _, Sym::PatchedLd(site, 3)) => Some(site),
                ("s_cselect_b32", Sym::Ld(a, 3), Sym::PatchedLd(b, 3))
                | ("s_cselect_b32", Sym::PatchedLd(a, 3), Sym::Ld(b, 3)) if a == b => Some(a),
                _ => None,
            };
            if let Some(site) = patched {
                st[dst] = Sym::PatchedLd(site, 3);
                return;
            }
            let alignment = |s: Option<Src>| match s {
                Some(Src::S(r)) if r <= 107 || r == 124 => alignment_bits(st[r as usize]),
                _ => constant(s).map_or(0, |v| v.trailing_zeros() as u8),
            };
            let zeros = match i.name {
                "s_lshl_b32" => constant(b).map_or(0, |n| (alignment(a) + (n & 31) as u8).min(32)),
                "s_and_b32" => alignment(a).max(alignment(b)),
                "s_andn2_b32" => alignment(a).max(constant(b).map_or(0, |v| (!v).trailing_zeros() as u8)),
                "s_lshl1_add_u32" | "s_lshl2_add_u32" | "s_lshl3_add_u32" | "s_lshl4_add_u32" => {
                    let shift = i.name.as_bytes()[6] - b'0';
                    (alignment(a) + shift).min(alignment(b))
                }
                "s_or_b32" | "s_xor_b32" | "s_add_u32" | "s_add_i32" | "s_sub_u32" | "s_sub_i32"
                | "s_cselect_b32" => alignment(a).min(alignment(b)),
                "s_mul_i32" => (alignment(a) + alignment(b)).min(32),
                _ => 0,
            };
            if zeros > 0 {
                st[dst] = Sym::Aligned(zeros);
                return;
            }
        }
    }
    if let Some((first, count)) = clobbers(i, wave32) {
        for k in 0..count {
            let r = (first + k) as usize;
            if r < 128 {
                st[r] = Sym::Other;
            }
        }
    }
}

/// Scalar spill slots `(bank VGPR, lane)` -> provenance of the scalar spilled there (r42-h2). Missing = no spill
/// write reached on this path (joined like an undefined SGPR).
type Slots = BTreeMap<(u32, u32), Sym>;

/// Proven constant-lane scalar spill ops (instruction index -> `(bank, slot)`, `wave::proven_spill_ops`).
type SpillOps = BTreeMap<usize, (u32, u32)>;

fn join_slots(a: &mut Slots, b: &Slots) -> bool {
    let mut changed = false;
    for (k, &y) in b {
        let x = a.get(k).copied().unwrap_or(Sym::Undef);
        let n = join_sym(x, y);
        if n != x || !a.contains_key(k) {
            a.insert(*k, n);
            changed = true;
        }
    }
    changed
}

/// [`step`] plus the spill slots: a proven `v_writelane_b32 vB, sX, K` stores `sX`'s provenance in slot
/// `(B, K)`, a proven `v_readlane_b32 sY, vB, K` copies it back. The CFG proof (`wave::spill`) guarantees that
/// every definition reaching such a read is a spill write of that slot, and both instructions ignore EXEC and
/// move one scalar bit-exactly, so the pair is a plain scalar copy (the same rule as `s_mov_b32`).
fn step_spill(st: &mut State, slots: &mut Slots, spill: &SpillOps, idx: usize, i: &Inst, wave32: bool) {
    if let Some(&(bank, slot)) = spill.get(&idx) {
        if i.name == "v_writelane_b32" {
            let v = match src9(i.vop3_src_raw(0), i.lit()) {
                Ok(Src::K(lo, _)) => Sym::Const(lo),
                Ok(Src::S(r)) if r < 128 => st[r as usize],
                _ => Sym::Other,
            };
            slots.insert((bank, slot), v);
            return;
        }
        if i.name == "v_readlane_b32" {
            let d = (i.w[0] & 0xff) as usize;
            if d < 128 {
                st[d] = slots.get(&(bank, slot)).copied().unwrap_or(Sym::Other);
                return;
            }
        }
    }
    if i.name == "v_readlane_b32" && crate::wave::spill_slot(i, wave32).is_some() {
        let d = (i.w[0] & 0xff) as usize;
        if d < 128 {
            st[d] = Sym::UnprovenReload(idx as u32);
            return;
        }
    }
    step(st, idx, i, wave32);
}

/// Number of source operand fields a VOP3 / VOP3P instruction really reads. The unused trailing fields of a
/// two- or one-source encoding are zero in compiler output, and field value 0 is `s0`: counting them would make
/// every VOP3 `v_mul_lo_u32 v, a, b` a numeric read of `s0` (the first dword of a freshly loaded T#/V#).
/// Unknown forms keep the conservative three.
fn vop3_source_count(i: &Inst) -> usize {
    let (op, name) = (i.op, i.name);
    if i.enc == Enc::VOP3P {
        // packed math: only the multiply-add, fma, dot and mix families carry a third source
        return if name.is_empty() || ["mad", "fma", "dot", "mix"].iter().any(|k| name.contains(k)) { 3 } else { 2 };
    }
    match op {
        // VOPC promoted to VOP3 (includes v_cmp_class_*)
        0x000..=0x0ff => 2,
        // VOP2 promoted to VOP3; carry-in / mask forms use `src2`
        0x100..=0x13f => {
            if name.is_empty() || ["cndmask", "addc", "subb"].iter().any(|k| name.contains(k)) { 3 } else { 2 }
        }
        // VOP1 promoted to VOP3
        0x180..=0x1ff => 1,
        // VOP3-only two-source forms
        _ => {
            const TWO: &[&str] = &[
                "v_mul_lo", "v_mul_hi", "v_ldexp", "v_lshlrev", "v_lshrrev", "v_ashrrev", "v_add_f64", "v_mul_f64",
                "v_min_f64", "v_max_f64", "v_bfm", "v_mbcnt", "v_cvt_pkrtz", "v_cvt_pknorm", "v_cvt_pk_u16", "v_cvt_pk_i16", "v_readlane", "v_writelane", "v_trig_preop",
            ];
            if TWO.iter().any(|p| name.starts_with(p)) { 2 } else { 3 }
        }
    }
}

/// SGPR sources read as *values* (not as memory-instruction bases): numeric uses of scalar-load dwords.
fn value_reads(i: &Inst, out: &mut Vec<u32>) {
    let w = i.w[0];
    let mut push = |r: u32, n: u32| {
        for k in 0..n {
            if r + k < 128 {
                out.push(r + k);
            }
        }
    };
    match i.enc {
        // GETPC writes the next PC. Its low encoding byte is not an SGPR
        // source (VS6763 +338h follows a descriptor load into s[0:3]).
        Enc::SOP1 if i.name == "s_getpc_b64" => {}
        Enc::SOP1 => {
            // Ordinary SGPR copies retain provenance. Count the eventual numeric
            // consumers, not the copy (which may only forward a descriptor).
            let dst = (w >> 16) & 0x7f;
            let count = if wide(i.name) { 2 } else { 1 };
            if !matches!(i.name, "s_mov_b32" | "s_mov_b64") || dst + count > 106 {
                push(w & 0xff, count);
            }
        }
        Enc::SOP2 | Enc::SOPC => {
            let n = if wide(i.name) { 2 } else { 1 };
            if i.name.contains("lsh") && wide(i.name) {
                push(w & 0xff, 2);
                push((w >> 8) & 0xff, 1);
            } else {
                push(w & 0xff, n);
                push((w >> 8) & 0xff, n);
            }
        }
        // SOPK immediate producers (e.g. s_movk_i32) do not read their destination.
        Enc::SOPK if matches!(i.name, "s_mulk_i32" | "s_addk_i32") || i.name.starts_with("s_cmpk") => {
            push((w >> 16) & 0x7f, 1)
        }
        Enc::VOP1 | Enc::VOP2 | Enc::VOPC => {
            let s0 = w & 0x1ff;
            if s0 < 128 {
                push(s0, 1);
            } else if s0 == 249 {
                let d = i.w[1];
                if (d >> 23) & 1 == 1 {
                    push(d & 0xff, 1);
                }
                if i.enc != Enc::VOP1 && (d >> 31) & 1 == 1 {
                    push((w >> 9) & 0xff, 1);
                }
            }
        }
        Enc::VOP3 | Enc::VOP3P => {
            // Half interpolation uses SRC0 as an attribute selector. P1
            // leaves SRC2 unused, even when its zero bits resemble s0.
            if let Some(p) = crate::interp16::decode(i) {
                push(p.ij, 1);
                if !p.phase1 {
                    push(p.acc, 1);
                }
                return;
            }
            for k in 0..vop3_source_count(i) {
                let s = i.vop3_src_raw(k);
                if s < 128 {
                    push(s, 1);
                }
            }
        }
        Enc::SMEM => {
            let soff = (i.w[1] >> 25) & 0x7f;
            if soff < 125 {
                push(soff, 1);
            }
        }
        Enc::MUBUF | Enc::MTBUF => push((i.w[1] >> 24) & 0xff, 1),
        _ => {}
    }
}

/// What one memory instruction needs, captured with the SGPR state in front of it.
struct Site {
    idx: usize,
    block: usize,
    syms: Vec<Sym>,
    ssamp: Option<[Sym; 4]>,
}

fn gather(st: &State, base: u32, n: u32) -> Vec<Sym> {
    (0..n).map(|k| st.get((base + k) as usize).copied().unwrap_or(Sym::Other)).collect()
}

// ------------------------------------------------------------------------------------- reflected objects

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EngineClass {
    /// 16-byte buffer descriptor entry (engine tables A and C).
    BufferDesc16,
    /// 32-byte image descriptor entry (tables B and D).
    ImageDesc32,
    /// 8-byte buffer address entry (table F).
    Address8,
    /// Sampler record (no sampler table exists in the decoded slot sets yet: open witness).
    SamplerDesc16,
}

/// How a binding is served.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineWant {
    /// By the pass slot entry: `ptr` = user dword of the SRT pointer whose table holds it (`u16::MAX` = descriptor
    /// words directly in user registers), `dword` = entry offset in that table (`SlotKey.dword`).
    Slot { ptr: u16, dword: u16, class: EngineClass },
    /// A static sampler assembled from shader constants: immutable sampler in the layout, no engine slot.
    StaticSampler,
    /// Descriptor words or region behind a memory read: the console words are not available on the PC.
    /// The native owner that built the table must claim the origin explicitly (SRT-style owners).
    Explicit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReflectedBinding {
    pub origin: Origin,
    pub kind: DescKind,
    pub writable: bool,
    pub want: EngineWant,
    pub first_pc: u32,
    /// MUBUF/MTBUF with `idxen`: the V# stride is needed (engine view stride, push constant of the lowering).
    pub needs_stride: bool,
    /// `buffer_*_format_*` / typed binding: the bound `VkFormat` numeric class must equal `kind`'s `Comp`.
    pub format_from_binding: bool,
    /// Explicit native storage-view proof; absent means all four channels may exist.
    pub storage_format: Option<StorageImageFormat>,
    /// Static sampler words (only for `DescKind::Sampler { static_words: Some(_) }`).
    pub sampler: Option<SamplerDesc>,
    /// Sampler used by `image_sample_c*`/`gather4_c*`: it must compare depth. Image: sampled through such an op.
    pub compare: bool,
    /// Sampled with `unorm` coordinates (sampler: `unnormalizedCoordinates`).
    pub unnormalized: bool,
}

impl ReflectedBinding {
    /// Shared by descriptor reflection and SPIR-V variable declaration.
    pub(crate) fn is_comparison_sampler(&self) -> bool {
        self.compare && matches!(&self.kind, DescKind::Sampler { static_words }
            if static_words.is_some() || self.origin.fixed_global_sampler())
    }
}

/// Which bindings one memory instruction (by pc) uses; indices into [`Reflection::bindings`] (= descriptor
/// binding numbers). `res: None` for scalar loads whose dwords are pointers/descriptor words (nothing is
/// emitted for them: their consumers resolve through the origin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SiteRes {
    pub res: Option<usize>,
    pub samp: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reflection {
    pub bindings: Vec<ReflectedBinding>,
    pub sites: BTreeMap<u32, SiteRes>,
    /// Validated store that also publishes a VkDrawMeshTasksIndirectCommandEXT.
    pub(crate) mesh_tasks_export: Option<u32>,
    pub(crate) buffer_indices: BTreeMap<u32, IndexLoad>,
    pub(crate) image_indices: BTreeMap<u32, IndexLoad>,
    /// Sample-instruction pc -> the S# table index load (runtime-indexed sampler array).
    pub(crate) sampler_indices: BTreeMap<u32, IndexLoad>,
    /// DS instruction pc -> the constant value of M0 in front of it (`None` when not a proven constant).
    pub(crate) ds_m0: BTreeMap<u32, Option<u32>>,
}

impl Reflection {
    pub fn site(&self, pc: u32) -> SiteRes {
        self.sites.get(&pc).copied().unwrap_or_default()
    }
}

impl Reflection {
    /// Dense reflection list (images and buffers first, then samplers and native stride metadata).
    /// The emitted module's authoritative binding numbers are in [`crate::Lowered::descriptors`].
    pub fn descriptors(&self) -> Vec<Descriptor> {
        let mut descriptors: Vec<_> = self.bindings
            .iter()
            .enumerate()
            .map(|(i, b)| Descriptor {
                set: 0,
                binding: i as u32,
                kind: b.kind.clone(),
                source: b.origin.to_path(),
                writable: b.writable,
                detail: if b.origin.dynamic && bindless::table_path(&b.origin.to_path()) {
                    if matches!(b.kind, DescKind::TexelBuffer { .. }) {
                        crate::api::BindingDetail::RuntimeUniformTexelArray { entry_bytes: bindless::ENTRY_BYTES }
                    } else {
                        crate::api::BindingDetail::RuntimeBufferArray { entry_bytes: bindless::ENTRY_BYTES }
                    }
                } else if b.origin.dynamic && b.storage_format == Some(StorageImageFormat::R32Uint)
                    && matches!(&b.kind, DescKind::StorageImage { .. })
                {
                    crate::api::BindingDetail::RuntimeR32UintImageArray { entry_bytes: bindless::IMAGE_ENTRY_BYTES }
                } else if b.origin.dynamic && matches!(&b.kind, DescKind::StorageImage { .. }) {
                    crate::api::BindingDetail::RuntimeR16UintImageArray { entry_bytes: bindless::IMAGE_ENTRY_BYTES }
                } else if b.origin.dynamic && bindless::image_table_path(&b.origin.to_path()) {
                    let dim = match b.kind {
                        DescKind::SampledImage { dim, .. } => dim,
                        _ => ApiDim::D2,
                    };
                    crate::api::BindingDetail::RuntimeSampledImageArray { entry_bytes: bindless::IMAGE_ENTRY_BYTES, dim }
                } else if b.origin.dynamic && matches!(b.kind, DescKind::Sampler { .. }) && bindless::sampler_table_path(&b.origin.to_path()) {
                    crate::api::BindingDetail::RuntimeSamplerArray { entry_bytes: bindless::SAMPLER_ENTRY_BYTES }
                } else if b.is_comparison_sampler() {
                    crate::api::BindingDetail::ComparisonSampler
                } else {
                    Default::default()
                },
            })
            .collect();
        let mut metadata = Vec::new();
        for descriptor in &descriptors {
            use crate::api::BindingDetail;
            let detail = match descriptor.detail {
                BindingDetail::RuntimeBufferArray { .. } => BindingDetail::RuntimeBufferStrides { array_binding: descriptor.binding },
                BindingDetail::RuntimeUniformTexelArray { .. } => BindingDetail::RuntimeUniformTexelCount { array_binding: descriptor.binding },
                BindingDetail::RuntimeSampledImageArray { .. } => BindingDetail::RuntimeSampledImageCount { array_binding: descriptor.binding },
                BindingDetail::RuntimeR16UintImageArray { .. } | BindingDetail::RuntimeR32UintImageArray { .. } =>
                    BindingDetail::RuntimeStorageImageCount { array_binding: descriptor.binding },
                BindingDetail::RuntimeSamplerArray { .. } => BindingDetail::RuntimeSamplerCount { array_binding: descriptor.binding },
                _ => continue,
            };
            metadata.push(Descriptor {
                set: descriptor.set,
                binding: (descriptors.len() + metadata.len()) as u32,
                kind: DescKind::StorageBuffer,
                source: descriptor.source.clone(),
                writable: false,
                detail,
            });
        }
        descriptors.extend(metadata);
        descriptors
    }
}

/// Engine-witnessed storage view formats which do not need formatless access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageImageFormat {
    Rg32Uint,
    R16Uint,
    R32Float,
    R32Uint,
    R8Uint,
    R8Unorm,
    Rg8Unorm,
}

impl StorageImageFormat {
    /// Numeric class required of both the SPIR-V declaration and the native view.
    /// UNORM views expose floating-point values, not their packed integer bits.
    pub const fn comp(self) -> Comp {
        match self {
            Self::Rg32Uint | Self::R16Uint | Self::R32Uint | Self::R8Uint => Comp::Uint,
            Self::R32Float | Self::R8Unorm | Self::Rg8Unorm => Comp::Float,
        }
    }

    /// Channels physically present in the proved identity-mapped native view.
    pub const fn physical_component_mask(self) -> u8 {
        match self {
            Self::Rg32Uint | Self::Rg8Unorm => 0x3,
            Self::R16Uint | Self::R32Float | Self::R32Uint | Self::R8Uint | Self::R8Unorm => 0x1,
        }
    }

    /// SPIR-V Image Format enumerant (not a Vulkan format number).
    pub(crate) const fn spirv_format(self) -> u32 {
        match self {
            Self::Rg32Uint => 35,
            Self::R16Uint => 38,
            Self::R32Float => 3,
            Self::R32Uint => 33,
            Self::R8Uint => 39,
            Self::R8Unorm => 15,
            Self::Rg8Unorm => 13,
        }
    }

    pub(crate) const fn extended_formats(self) -> bool {
        !matches!(self, Self::R32Float | Self::R32Uint)
    }
}

/// The owner proves a 32-byte bin stride, unused bytes 16..28, and X in
/// the first word of the original store. Keep the native command adjacent
/// to the original record so both consumers see one GPU-produced generation.
#[derive(Clone, Debug)]
pub struct MeshTasksExport {
    pub pc: u32,
    pub instruction: [u32; 2],
    pub source: ResourcePath,
}

#[derive(Clone, Debug, Default)]
pub struct ReflectOptions {
    /// Bit i permits unsigned packed 16-bit pixel exports at MRT i.
    /// The pipeline owner must verify an unsigned integer attachment at that location.
    pub uint16_color_targets: u8,
    /// Bit i requires an uncompressed 32_R X export to R32_UINT at MRT i.
    /// The owner verifies the attachment and keys shader and pipeline caches
    /// by this mask independently of packed UINT16 targets.
    pub uint32_color_targets: u8,
    /// Opt in only for the exact mounted producer and its matching indirect bank.
    pub mesh_tasks_export: Option<MeshTasksExport>,
    /// Read-only constant buffers read only by `s_buffer_load` become uniform buffers instead of
    /// read-only storage buffers (off by default: engine views have no 64 KiB range guarantee).
    pub prefer_uniform: bool,
    /// Numeric class of a storage/sampled image or texel buffer where the instruction stream does not say
    /// (loads/stores), keyed by `Origin::key()`.
    pub comp_hints: BTreeMap<String, Comp>,
    /// Proved identity-mapped native storage formats keyed by EXACT `Origin::key()`.
    /// Also selects storage declarations for load-only descriptors. Supply matching
    /// `comp_hints` for integer views (except the legacy auto-UINT R16 array).
    /// A sampled view over the same backing is a separate descriptor/contract.
    /// Include these contracts in the caller's immutable shader/pipeline cache key.
    pub storage_formats: BTreeMap<String, StorageImageFormat>,
    /// Typed R8_UINT MUBUF access on an engine-owned packed byte SSBO.
    pub packed_r8_uint: BTreeSet<String>,
    /// A native UINT texel view exposing the exact half-word representation of
    /// an authored D16 buffer (e.g. identity-swizzled R16 or RGBA16 SFLOAT, viewed
    /// as the matching UINT format). The value is the native channel count.
    /// The recorder must prove the format, storage/texel features, no format
    /// conversion beyond the same-width representation, matching base, stride
    /// and element count, linear addressing without ADD_TID, and the normal
    /// lifetime/dependency obligations.
    pub d16_raw16_buffers: BTreeMap<String, u8>,
    /// Per-program proof for a runtime V# table. Each live slot must supply a native
    /// texel view of this numeric class that is equivalent for X loads (including
    /// component selection, OOB=zero, packed stride, and no ADD_TID/swizzle).
    /// A format hint alone is not sufficient. If the table also has raw readers,
    /// the owner must bind both views from the same slot identities and ranges.
    /// A repacked texel view must represent the same read-only source generation.
    /// Tables with writable aliases are not admitted.
    pub runtime_typed_vsharp: BTreeMap<String, Comp>,
    /// Engine-proven cube-face sampling: complete groups of six layers in a native
    /// 2D-array view (relative to T# BASE_ARRAY), with no cross-face filter taps,
    /// clamp-to-edge XY sampling and finite face coordinates in signed i32 range.
    pub cube_face_arrays: BTreeSet<String>,
    /// Instruction byte PCs where the material proves that a D2 gradient
    /// sample addresses the base face of a runtime cube view. Include these
    /// in the program cache key. Every requested site must be verified.
    pub base_cube_gradients: BTreeSet<u32>,
    /// Pixel PCs reading the terrain indirection table as sampled R16_UINT.
    /// The material owner verifies the view format and keys this site set.
    pub runtime_uint_mip_loads: BTreeSet<u32>,
    /// Pixel PCs writing the terrain feedback table as storage R32_UINT.
    /// Keep these sites in the program key independently of the sampled views.
    pub runtime_r32_stores: BTreeSet<u32>,
    /// Per-program proof for explicit gathers of normalized float 2D red,
    /// integral LOD, transparent-black border and unrestricted mip range.
    /// Include this option in any program cache key.
    pub integral_red_border_gather: bool,
}

// ------------------------------------------------------------------------------------------- the analysis

/// Facts about one scalar load, captured with the SGPR state in front of it.
struct LoadFacts {
    block: usize,
    base: Vec<Sym>,
    imm: u32,
    soff_dynamic: bool,
    soff_alignment_bits: u8,
    smem: Smem,
    buffer_base: bool,
}

/// One table can have separate Vulkan declarations by buffer view or sampled image dimension.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum View {
    Default,
    RuntimeTexel,
    RuntimeD1,
    RuntimeD2Array,
    RuntimeCube,
    RuntimeUintMip,
    RuntimeR32Store,
}

type Resource = (Origin, View);

#[derive(Default)]
struct Acc {
    first_pc: u32,
    is_buffer: bool,
    is_region: bool,
    is_image: bool,
    reads: bool,
    writes: bool,
    atomics: bool,
    vector_access: bool,
    scalar_buffer: bool,
    idxen: bool,
    texel: bool,
    raw_vector_buffer: bool,
    dim: Option<ImageDim>,
    sampled: bool,
    stored: bool,
    atomic_img: bool,
    compare: bool,
    unorm: bool,
}

struct SampEntry {
    first_pc: u32,
    words: Option<[u32; 4]>,
    /// dword 3 (border colour type/pointer) was not recovered
    w3_unknown: bool,
    origin: Option<Origin>,
    compare: bool,
    unorm: bool,
}

enum DescSrc {
    Origin(Origin),
    Const([u32; 4]),
    /// Three constant dwords and a fourth the folding could not recover (border-colour word of a sampler).
    ConstNoW3([u32; 3]),
}

struct Resolver<'a> {
    loads: &'a BTreeMap<usize, LoadFacts>,
    blocks: &'a [Block],
}

impl Resolver<'_> {
    /// Region opened by the pointer pair / V# quad `syms` (byte 0 of the pointed-to memory).
    fn region_of(&self, syms: &[Sym], vsharp: bool, depth: u32, at: (usize, usize)) -> Result<Origin, String> {
        if depth > 16 {
            return Err("scalar-load chain deeper than 16 (cyclic?)".into());
        }
        match syms[0] {
            Sym::Usr(a) if !vsharp && syms.len() >= 2 && syms[1] == Sym::Usr(a + 1) => {
                Ok(Origin { root: Root::UserPointer(a), chain: vec![], byte: 0, dynamic: false })
            }
            Sym::Usr(a) if vsharp && syms.iter().enumerate().all(|(k, s)| *s == Sym::Usr(a + k as u16)) => {
                Ok(Origin { root: Root::UserDescriptor(a), chain: vec![], byte: 0, dynamic: false })
            }
            Sym::InlineLo(_) if vsharp && inline_vsharp(syms).is_some() => {
                let k = inline_vsharp(syms).expect("checked");
                Ok(Origin { root: Root::UserInlineBuffer(k), chain: vec![], byte: 0, dynamic: false })
            }
            Sym::Ld(site, k0) if syms.iter().enumerate().all(|(k, s)| *s == Sym::Ld(site, k0 + k as u8)) => {
                let f = self.loads.get(&(site as usize)).ok_or("load without facts")?;
                let mut o = self.region_of(&f.base, f.buffer_base, depth + 1, (site as usize, f.block))?;
                o.chain.push(Hop {
                    byte: f.imm.wrapping_add(4 * u32::from(k0)),
                    through_vsharp: vsharp,
                    dynamic: f.soff_dynamic,
                });
                Ok(o)
            }
            _ => {
                // A pointer pair (or V# consumed by SMEM) can also be formed
                // by adjacent static loads; apply the same proof at this use.
                let mut origin = self.split_descriptor(syms, at, depth)
                    .ok_or_else(|| format!("base dwords {syms:?} are not a user pointer/descriptor or a proven scalar-load run"))?;
                let byte = std::mem::take(&mut origin.byte);
                origin.chain.push(Hop { byte, through_vsharp: vsharp, dynamic: false });
                Ok(origin)
            }
        }
    }

    /// Adjacent static scalar loads can assemble one resource. For a computed
    /// base restrict the proof to one block, so equal symbolic bases cannot
    /// denote different iterations of a pointer-producing load. A direct user
    /// pointer is immutable and the constituent loads may dominate across blocks.
    fn block_dominates(&self, load: usize, use_block: usize) -> bool {
        let mut seen = BTreeSet::new();
        let mut pending = vec![0];
        while let Some(block) = pending.pop() {
            if block == load || !seen.insert(block) {
                continue;
            }
            if block == use_block {
                return false;
            }
            pending.extend(&self.blocks[block].succ);
        }
        true
    }

    /// Find a common latest load when the consumer reads the original destination SGPRs.
    /// A static load id alone does not distinguish an old loop-carried copy from a fresh value.
    fn direct_snapshot_is_fresh(&self, prog: &Program, at: &Site, load_idx: usize, load: Smem) -> bool {
        let first = load.sdata;
        let end_reg = first + u32::from(load.dwords);
        let mut pending = vec![(at.block, at.idx)];
        let mut seen = BTreeSet::new();
        let mut reached_load = false;
        while let Some((b, end)) = pending.pop() {
            if !seen.insert((b, end)) {
                continue;
            }
            let start = self.blocks[b].first;
            for idx in (start..end).rev() {
                if idx == load_idx {
                    reached_load = true;
                    break;
                }
                let i = &prog.ins[idx];
                // The read/write model alone reports only full writes. Include
                // possible scalar writes (such as conditional SALU destinations).
                let Some(a) = crate::regs::access(i) else { return false };
                if (first..end_reg).any(|r| a.writes_s(r))
                    || clobbers(i, false).is_some_and(|(lo, n)| first < lo + n && lo < end_reg)
                {
                    return false;
                }
            }
            if (start..end).contains(&load_idx) {
                continue;
            }
            if b == 0 {
                return false;
            }
            // Include the full predecessor, even a backedge from the use
            // block itself: its suffix can have run on an earlier iteration.
            pending.extend(self.blocks.iter().enumerate().filter(|(_, p)| p.succ.contains(&b)).map(|(i, p)| (i, p.last + 1)));
        }
        reached_load
    }

    /// The first unproven spill reload (`Sym::UnprovenReload`) among `syms` or behind the bases of the scalar
    /// loads they come from: the root cause when such an operand has no recoverable provenance.
    fn unproven_reload(&self, syms: &[Sym], depth: u32) -> Option<u32> {
        if depth > 16 {
            return None;
        }
        syms.iter().find_map(|s| match *s {
            Sym::UnprovenReload(idx) => Some(idx),
            Sym::Ld(site, _) | Sym::PatchedLd(site, _) => {
                self.loads.get(&(site as usize)).and_then(|f| self.unproven_reload(&f.base, depth + 1))
            }
            _ => None,
        })
    }

    /// Recover the static origin of an ordered set of descriptor words.
    fn split_descriptor(&self, syms: &[Sym], (use_idx, use_block): (usize, usize), depth: u32) -> Option<Origin> {
        let Sym::Ld(first, dword) = *syms.first()? else { return None };
        let first = first as usize;
        let load = self.loads.get(&first)?;
        let byte = load.imm.checked_add(4 * u32::from(dword))?;
        // SRT resources are packed at dword offsets rather than native array strides.
        if byte % 4 != 0 {
            return None;
        }
        let direct = !load.buffer_base && matches!(load.base.as_slice(), [Sym::Usr(lo), Sym::Usr(hi)] if *hi == lo + 1);
        let mut checked_blocks = BTreeSet::new();
        for (k, sym) in syms.iter().enumerate() {
            let Sym::Ld(idx, dword) = *sym else { return None };
            let idx = idx as usize;
            let f = self.loads.get(&idx)?;
            if idx >= use_idx || f.soff_dynamic
                || f.buffer_base != load.buffer_base || f.base != load.base
                || f.imm.checked_add(4 * u32::from(dword))? != byte.checked_add(4 * k as u32)?
            {
                return None;
            }
            if f.block != use_block && (!direct || (checked_blocks.insert(f.block)
                && !self.block_dominates(f.block, use_block)))
            {
                return None;
            }
        }
        let mut origin = self.region_of(&load.base, load.buffer_base, depth + 1, (first, load.block)).ok()?;
        origin.byte = byte;
        Some(origin)
    }

    /// A descriptor operand: direct user dwords, a run loaded from a region, or shader constants.
    fn descriptor(&self, syms: &[Sym], site: &Site) -> Result<DescSrc, String> {
        if let Some(k) = inline_vsharp(syms) {
            return Ok(DescSrc::Origin(Origin { root: Root::UserInlineBuffer(k), chain: vec![], byte: 0, dynamic: false }));
        }
        if let Sym::Usr(a) = syms[0] {
            if syms.iter().enumerate().all(|(k, s)| *s == Sym::Usr(a + k as u16)) {
                return Ok(DescSrc::Origin(Origin {
                    root: Root::UserDescriptor(a),
                    chain: vec![],
                    byte: 0,
                    dynamic: false,
                }));
            }
        }
        if let Sym::Ld(site, k0) = syms[0] {
            if syms.iter().enumerate().all(|(k, s)| *s == Sym::Ld(site, k0 + k as u8)) {
                let f = self.loads.get(&(site as usize)).ok_or("load without facts")?;
                let mut o = self.region_of(&f.base, f.buffer_base, 0, (site as usize, f.block))?;
                o.byte = f.imm.wrapping_add(4 * u32::from(k0));
                o.dynamic = f.soff_dynamic;
                return Ok(DescSrc::Origin(o));
            }
        }
        if let Some(origin) = self.split_descriptor(syms, (site.idx, site.block), 0) {
            return Ok(DescSrc::Origin(origin));
        }
        if syms.len() == 4 && syms[..3].iter().all(|s| matches!(s, Sym::Const(_))) && !matches!(syms[3], Sym::Const(_)) {
            let c = |k: usize| if let Sym::Const(c) = syms[k] { c } else { 0 };
            return Ok(DescSrc::ConstNoW3([c(0), c(1), c(2)]));
        }
        if syms.iter().all(|s| matches!(s, Sym::Const(_))) {
            let mut w = [0u32; 4];
            for (k, s) in syms.iter().enumerate().take(4) {
                if let Sym::Const(c) = s {
                    w[k] = *c;
                }
            }
            return Ok(DescSrc::Const(w));
        }
        Err(format!("{} dwords {syms:?} do not come from one source", syms.len()))
    }
}

/// Reflect `prog` against the stage's user-data size. `input.user_sgprs` is the user-data dword count.
pub fn reflect(prog: &Program, input: &StageInput<'_>, opts: &ReflectOptions) -> Result<Reflection, ReflectError> {
    if let Some(export) = &opts.mesh_tasks_export {
        let pc = export.pc;
        if input.stage != crate::api::Stage::Compute
            || !input.compute.as_ref().is_some_and(|c| c.workgroup == [32, 1, 1])
            || !prog.ins.iter().any(|i| i.pc == pc && i.enc == Enc::MUBUF
                && i.name == "buffer_store_dwordx4" && i.nw == 2 && i.w[..2] == export.instruction)
        {
            return Err(ReflectError::Unsupported { pc, what: "mesh task export stage or store changed".into() });
        }
    }
    let blocks = build_blocks(prog);
    let mut pending_uint_mip = opts.runtime_uint_mip_loads.clone();
    let mut pending_r32 = opts.runtime_r32_stores.clone();
    let verify_typed_sites = |loads: &BTreeSet<u32>, stores: &BTreeSet<u32>| -> Result<(), ReflectError> {
        for (pending, what) in [(loads, "runtime UINT mip load"), (stores, "runtime R32_UINT store")] {
            if let Some(&pc) = pending.first() {
                return Err(ReflectError::Unsupported { pc, what: format!("no verified {what} at requested PC") });
            }
        }
        Ok(())
    };
    if blocks.is_empty() {
        verify_typed_sites(&pending_uint_mip, &pending_r32)?;
        if let Some(&pc) = opts.base_cube_gradients.first() {
            return Err(ReflectError::Unsupported { pc, what: "missing base-face cube gradient site".into() });
        }
        return Ok(Reflection::default());
    }
    let user = usize::from(input.user_sgprs).min(16);
    // NGG (merged GS) stages receive user dword k in s8 + k (r34-a1, `ngg::user_sgpr_base`)
    let base = crate::ngg::user_sgpr_base(input) as usize;
    let mut init: State = [Sym::Undef; 128];
    for (k, s) in init.iter_mut().skip(base).enumerate().take(user) {
        *s = Sym::Usr(k as u16);
    }
    // s_getpc_b64-relative constant-table loads have no descriptor (r34-a1, `pcrel`)
    let code_sites = crate::pcrel::code_sites(prog);
    // r42-h2: proven constant-lane SGPR spills (`v_writelane`/`v_readlane` private scalars) forward provenance
    let spill_plan = crate::wave::spill_proof(input.stage, prog, input.wave32);
    let spill = &spill_plan.ops;
    // forward dataflow (reaching definitions)
    let mut state_in: Vec<Option<(State, Slots)>> = vec![None; blocks.len()];
    state_in[0] = Some((init, Slots::new()));
    let mut work = vec![0usize];
    while let Some(b) = work.pop() {
        let (mut st, mut slots) = state_in[b].clone().unwrap();
        for idx in blocks[b].first..=blocks[b].last {
            step_spill(&mut st, &mut slots, &spill, idx, &prog.ins[idx], input.wave32);
        }
        for &s in &blocks[b].succ {
            match &mut state_in[s] {
                None => {
                    state_in[s] = Some((st, slots.clone()));
                    work.push(s);
                }
                Some((t, ts)) => {
                    let a = join(t, &st);
                    if join_slots(ts, &slots) | a {
                        work.push(s);
                    }
                }
            }
        }
    }

    // capture memory instructions with the state in front of each
    let mut loads: BTreeMap<usize, LoadFacts> = BTreeMap::new();
    let mut sites: Vec<(Site, MemInst)> = vec![];
    let mut numeric_loads: BTreeSet<usize> = BTreeSet::new();
    let mut load_blocks = BTreeMap::new();
    let mut ds_m0 = BTreeMap::new();
    for (b, blk) in blocks.iter().enumerate() {
        let Some((mut st, mut slots)) = state_in[b].clone() else { continue };
        for idx in blk.first..=blk.last {
            let i = &prog.ins[idx];
            let enc = match i.enc {
                Enc::SMEM => Some(MemEnc::Smem),
                Enc::MUBUF => Some(MemEnc::Mubuf),
                Enc::MTBUF => Some(MemEnc::Mtbuf),
                Enc::MIMG => Some(MemEnc::Mimg),
                Enc::FLAT => Some(MemEnc::Flat),
                _ => None,
            };
            if i.enc == Enc::DS {
                ds_m0.insert(i.pc, if let Sym::Const(c) = st[124] { Some(c) } else { None });
            }
            let enc = enc.filter(|_| !code_sites.contains(&idx));
            if let Some(enc) = enc {
                let m = MemInst::decode(enc, &i.w[..usize::from(i.nw)]).map_err(|err| ReflectError::Mem { pc: i.pc, err })?;
                if let MemInst::Smem(s) = &m {
                    if matches!(s.kind, SmemKind::Load | SmemKind::BufferLoad) {
                        let (soff_dynamic, extra) = match s.soffset {
                            None => (false, 0),
                            Some(r) if r <= 107 || r == 124 => match st[r as usize] {
                                Sym::Const(c) => (false, c),
                                _ => (true, 0),
                            },
                            Some(_) => (true, 0),
                        };
                        load_blocks.insert(idx, b);
                        loads.insert(
                            idx,
                            LoadFacts {
                                block: b,
                                base: gather(&st, s.sbase, s.base_dwords()),
                                imm: (s.imm as u32).wrapping_add(extra),
                                soff_dynamic,
                                soff_alignment_bits: s.soffset.map_or(0, |r| alignment_bits(st[r as usize])),
                                smem: *s,
                                buffer_base: s.kind == SmemKind::BufferLoad,
                            },
                        );
                    }
                }
                if let Some(ru) = m.resource_use() {
                    let (syms, ssamp) = match ru {
                        ResourceUse::Pointer { sbase } => (gather(&st, sbase, 2), None),
                        ResourceUse::ScalarBuffer { srsrc } | ResourceUse::Buffer { srsrc } => (gather(&st, srsrc, 4), None),
                        ResourceUse::Image { srsrc, dwords, ssamp } => {
                            let s = ssamp.map(|b| {
                                let g = gather(&st, b, 4);
                                [g[0], g[1], g[2], g[3]]
                            });
                            (gather(&st, srsrc, u32::from(dwords)), s)
                        }
                        ResourceUse::GlobalBase { saddr } => (gather(&st, saddr, 2), None),
                    };
                    sites.push((Site { idx, block: b, syms, ssamp }, m));
                }
            }
            let mut rd = vec![];
            // A proven spill forwards provenance without observing the value.
            // An identity SALU op also forwards provenance, but unlike s_mov it
            // also sets SCC. PS2383 forwards word 3 of fixed, aligned S#
            // entries after the single-sample transform. As for dynamic
            // entries, any later numeric use still observes the original load.
            let descriptor_copy = i.sdst7() < 106
                && matches!(or_zero_source(&st, i), Some(Sym::Ld(load, 3)) if loads.get(&(load as usize))
                    .is_some_and(|f| f.buffer_base && f.smem.dwords == 4
                        && (f.soff_dynamic || f.imm % bindless::SAMPLER_ENTRY_BYTES == 0)))
                && scc_dead_after(prog, &blocks, b, idx);
            if !spill.contains_key(&idx) && !descriptor_copy {
                value_reads(i, &mut rd);
            }
            for r in rd {
                if let Sym::Ld(site, _) = st[r as usize] {
                    numeric_loads.insert(site as usize);
                }
            }
            step_spill(&mut st, &mut slots, &spill, idx, i, input.wave32);
        }
    }

    let rs = Resolver { loads: &loads, blocks: &blocks };
    let mut accs: BTreeMap<Resource, Acc> = BTreeMap::new();
    let mut samps: BTreeMap<String, SampEntry> = BTreeMap::new();
    let mut site_keys: Vec<(u32, Option<Resource>, Option<String>)> = vec![];
    let mut pending_cube_gradients = opts.base_cube_gradients.clone();
    // A snapshot must execute on every path to its use. A cross-block reaching Ld by
    // itself is not enough: the provenance join can merge Ld with Undef.
    let mut bypass_cache: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut cyclic_loads: BTreeMap<usize, bool> = BTreeMap::new();
    // All supported table classes snapshot the index at a load that must
    // execute along every path to the use, not at the later consumer.
    let mut index_at = |site: &Site, first: Sym, o: &Origin, class: u8, consumer_base: u32| {
        let Sym::Ld(idx, 0) = first else { return Err("no complete load starts at this descriptor operand") };
        let idx = idx as usize;
        let load_block = *load_blocks.get(&idx).ok_or("descriptor load has no reachable block")?;
        let f = loads.get(&idx).ok_or("descriptor load has no facts")?;
        if site.block != load_block && *cyclic_loads.entry(load_block).or_insert_with(|| {
            // A saved copy from an earlier iteration must not see the newest
            // snapshot of the same static load site.
            let mut seen = BTreeSet::new();
            let mut todo = blocks[load_block].succ.clone();
            while let Some(b) = todo.pop() {
                if b == load_block {
                    return true;
                }
                if seen.insert(b) {
                    todo.extend(&blocks[b].succ);
                }
            }
            false
        }) && (consumer_base != f.smem.sdata || !rs.direct_snapshot_is_fresh(prog, site, idx, f.smem)) {
            return Err("a saved copy may outlive the snapshot across a loop backedge");
        }
        let dominates = if site.block == load_block {
            idx < site.idx
        } else {
            !bypass_cache.entry(load_block).or_insert_with(|| {
                let mut reached = BTreeSet::new();
                let mut todo = vec![0];
                while let Some(b) = todo.pop() {
                    if b != load_block && reached.insert(b) {
                        todo.extend(&blocks[b].succ);
                    }
                }
                reached
            }).contains(&site.block)
        };
        if !dominates {
            return Err("descriptor load does not dominate its consumer");
        }
        if numeric_loads.contains(&idx) {
            return Err("descriptor words also have numeric consumers");
        }
        IndexLoad::new(prog.ins[idx].pc, &f.smem, f.soff_alignment_bits, &o.to_path(), class)
            .ok_or("table path, complete entry, zero immediate or byte alignment unproven")
    };
    let mut buffer_indices = BTreeMap::new();
    let mut image_indices = BTreeMap::new();
    let mut sampler_indices = BTreeMap::new();
    for (site, m) in &sites {
        let pc = prog.ins[site.idx].pc;
        // A provenance failure whose operand is a reload from an unproven spill bank is that bank's refusal:
        // the descriptor words are lost in the spill lanes, not assembled from an unknown source.
        let perr_of = |syms: &[Sym], what: String| match rs.unproven_reload(syms, 0) {
            Some(idx) => {
                let reload = &prog.ins[idx as usize];
                let (bank, lane) = crate::wave::spill_slot(reload, input.wave32).unwrap_or((u32::MAX, u32::MAX));
                let why = spill_plan.refused.get(&bank).map_or_else(
                    || "no refusal recorded".to_string(),
                    |(at, why)| format!("at {:#x}: {why}", prog.ins[*at].pc),
                );
                ReflectError::Unsupported { pc, what: format!(
                    "descriptor operand reloaded by v_readlane_b32 at {:#x} from spill bank v{bank} lane {lane}, which is not proven a private scalar ({why}); {what}",
                    reload.pc) }
            }
            None => ReflectError::Provenance { pc, what },
        };
        let unsup = |what: &str| ReflectError::Unsupported { pc, what: what.into() };
        match m {
            MemInst::Smem(s) => {
                // Only loads whose dwords are used as values need the region itself: pointer and descriptor
                // words are consumed by the instructions that use them.
                if !numeric_loads.contains(&site.idx) {
                    continue;
                }
                let f = &loads[&site.idx];
                let region = rs.region_of(&f.base, f.buffer_base, 0, (site.idx, site.block)).map_err(|w| perr_of(&f.base, w))?;
                let region = if f.buffer_base { region.canonical_buffer() } else { region };
                if f.buffer_base && region.dynamic {
                    let index = index_at(site, f.base[0], &region, 0, s.sbase).map_err(|why|
                        unsup(&format!("runtime-indexed scalar buffer needs an aligned dominating V# table load: {why}")))?;
                    buffer_indices.insert(pc, index);
                }
                let res = (region, View::Default);
                site_keys.push((pc, Some(res.clone()), None));
                let acc = accs.entry(res).or_default();
                if !acc.is_buffer && !acc.is_region {
                    acc.first_pc = pc;
                }
                if s.kind == SmemKind::BufferLoad {
                    acc.is_buffer = true;
                    acc.scalar_buffer = true;
                } else {
                    acc.is_region = true;
                }
                acc.reads = true;
            }
            MemInst::Buffer(b) => {
                if let [Sym::Ld(site, 0), Sym::Ld(w1, 1), Sym::Ld(w2, 2), Sym::PatchedLd(w3, 3)] = site.syms.as_slice() {
                    if site == w1 && site == w2 && site == w3 {
                        let load_pc = prog.ins[*site as usize].pc;
                        return Err(ReflectError::Unsupported { pc, what: format!(
                            "shader reformats V# from load at {load_pc:#x}: native typed-buffer selection must reproduce its runtime format, channel selectors and byte offset") });
                    }
                }
                let DescSrc::Origin(o) = rs.descriptor(&site.syms, site).map_err(|w| perr_of(&site.syms, w))? else {
                    return Err(unsup("buffer descriptor assembled from shader constants"));
                };
                let key = o.key();
                let typed_table = o.dynamic && opts.runtime_typed_vsharp.contains_key(&key)
                    && matches!((b.kind, b.data), (BufferKind::Load, BufferData::Format { comps: 1, d16: false, hi_single: false }))
                    && b.idxen && !b.offen && b.offset == 0 && b.soffset == 128 && !b.tfe && !b.lds;
                if o.dynamic {
                    let index = index_at(site, site.syms[0], &o, 0, b.srsrc).and_then(|index| {
                        // `tbuffer_*` carries its format in the instruction: the binding stays the raw word
                        // array of the selected table element (`mem::lower::tbuffer` reads/writes through the
                        // same selected `buf_words`/`buf_load`/`buf_store`/`buf_stride` as a dword access).
                        // `buffer_load_format_x` uses a separate native texel-view contract.
                        if typed_table || matches!((b.kind, b.data),
                            (BufferKind::Load | BufferKind::Store, BufferData::Dwords(_))
                            | (BufferKind::Load | BufferKind::Store, BufferData::TFormat { d16: false, .. }))
                        {
                            Ok(index)
                        } else {
                            Err("access is neither a raw dword nor a non-D16 tbuffer load/store")
                        }
                    }).map_err(|why| unsup(&format!(
                        "runtime-indexed descriptor {} needs an aligned dominating V# table load and raw dword accesses: {why}", o.key())))?;
                    buffer_indices.insert(pc, index);
                }
                let raw16 = opts.d16_raw16_buffers.get(&key).copied();
                match (b.data, raw16) {
                    (BufferData::Format { comps, d16: true, .. }, Some(channels))
                        if matches!(channels, 1..=4) && !opts.packed_r8_uint.contains(&key)
                            && !b.offen && b.offset == 0 && b.soffset == 128 && !b.tfe && !b.lds
                            && match b.kind {
                                BufferKind::Load => comps <= channels,
                                BufferKind::Store => comps >= channels,
                                _ => false,
                            } => {}
                    (BufferData::Format { comps, d16: true, .. }, _) => {
                        return Err(unsup(&format!("d16 typed buffer access ({:?}, {comps}) at {key} needs an engine-proven raw16 UINT view and compatible channels/element address", b.kind)));
                    }
                    (_, Some(_)) => return Err(unsup("raw16 UINT alias has a non-D16 buffer consumer")),
                    _ => {}
                }
                let view = if typed_table { View::RuntimeTexel } else { View::Default };
                let res = (o, view);
                site_keys.push((pc, Some(res.clone()), None));
                let acc = accs.entry(res).or_default();
                if !acc.is_buffer && !acc.is_region && !acc.is_image {
                    acc.first_pc = pc;
                }
                acc.is_buffer = true;
                acc.vector_access = true;
                acc.reads |= b.reads();
                acc.writes |= b.writes();
                acc.atomics |= matches!(b.kind, BufferKind::Atomic { .. });
                // needs the V# stride: structured access, or the byte->element division of typed views
                acc.idxen |= raw16.is_none() && !typed_table
                    && (b.idxen || (matches!(b.data, BufferData::Format { .. }) && (b.offen || b.offset != 0)));
                // `buffer_*_format_*` take the element format from the V# (the engine view: a texel-buffer
                // binding); `tbuffer_*` carries it in the instruction (raw storage + in-shader unpack).
                acc.texel |= matches!(b.data, BufferData::Format { .. });
                acc.raw_vector_buffer |= !matches!(b.data, BufferData::Format { .. });
            }
            MemInst::Image(img) => {
                if img.r128 {
                    return Err(unsup("image access through a 4-dword resource (r128)"));
                }
                let DescSrc::Origin(o) = rs.descriptor(&site.syms, site).map_err(|w| perr_of(&site.syms, w))? else {
                    return Err(unsup("image descriptor assembled from shader constants"));
                };
                let mut view_dim = img.dim;
                let mut typed_view = None;
                if o.dynamic {
                    let storage = opts.storage_formats.get(&o.key());
                    let r16 = storage == Some(&StorageImageFormat::R16Uint);
                    let index = index_at(site, site.syms[0], &o, 1, img.srsrc).map_err(|why|
                        unsup(&format!("runtime-indexed descriptor {} needs an aligned dominating T# table load: {why}", o.key())))?;
                    // r388: a runtime-indexed cube sample (tl.bin 0x2f38 `image_sample_lz`, dim 3): explicit LOD, or
                    // implicit LOD in a pixel stage; PS3339 also supplies explicit face-plane gradients and optional MinLod
                    let cube_sample = img.dim == ImageDim::Cube && !r16 && match img.kind {
                        ImageKind::Sample(m) => (m.lz || m.lod || input.stage == crate::api::Stage::Pixel)
                            && !m.compare && !m.offset && !m.bias && !m.g16 && !img.unorm
                            && ((!m.clamp && m.deriv == Deriv::None)
                                || (input.stage == crate::api::Stage::Pixel && m.deriv == Deriv::D
                                    && !img.a16 && !img.d16 && !img.tfe && !img.lwe && img.dmask != 0
                                    && storage.is_none() && opts.comp_hints.get(&o.key()).is_none_or(|c| *c == Comp::Float))),
                        _ => false,
                    };
                    // VS6257 queries the width of a 1D table entry at 0x4c8, then fetches a texel at 0x6a0.
                    let d1_read = img.dim == ImageDim::D1 && storage.is_none() && !img.d16 && match img.kind {
                        ImageKind::ResInfo => img.dmask == 1,
                        ImageKind::Load { pck: None, mip: false } => true,
                        _ => false,
                    };
                    // PS3302/3303/3309 supply XY gradients and UV to image_sample_d.
                    // PS2007 PCs 460/470 also supply a layer. Its array sample at
                    // PC 4d4 uses implicit derivatives, subject to quad checks.
                    let pixel = input.stage == crate::api::Stage::Pixel;
                    // PS5197/5198 use one T# origin for filtered terrain, mip
                    // indirection and feedback. Only the supplied PCs change
                    // view. Freeze D2, R-only, contiguous full-width operands,
                    // no cache/status modifiers, leaving register numbers free.
                    let mip = pending_uint_mip.remove(&pc);
                    let store = pending_r32.remove(&pc);
                    if mip || store {
                        let inst = &prog.ins[site.idx];
                        let opcode = if mip { 0xf004_0108 } else { 0xf020_0108 };
                        if mip == store || !pixel || !bindless::image_table_path(&o.to_path())
                            || storage.is_some() || opts.comp_hints.contains_key(&o.key())
                            || opts.cube_face_arrays.contains(&o.key()) || inst.nw != 2
                            || inst.w[0] != opcode || inst.w[1] & 0xffe0_0000 != 0
                        {
                            return Err(unsup("typed terrain T# requires an exact pixel D2 R-only image_load_mip or image_store on USER[0]{0x10}+0x0[]"));
                        }
                        typed_view = Some(if mip { View::RuntimeUintMip } else { View::RuntimeR32Store });
                    }
                    let grad = img.kind == ImageKind::Sample(SampleMods { deriv: Deriv::D, ..Default::default() });
                    let grad_or_array_sample = match img.dim {
                        ImageDim::D2 => pixel && (grad || img.kind == ImageKind::Sample(SampleMods {
                            deriv: Deriv::D, clamp: true, ..Default::default()
                        })),
                        // PS5627 PCs 1124/1138/1A0C/1D00 select RG, GB, B, RG
                        // from the same view. The nonempty mask only selects result lanes.
                        // PS5627 PC1700 also uses image_sample_lz (f09c0728).
                        ImageDim::D2Array => grad || (pixel
                            && (img.kind == ImageKind::Sample(SampleMods { adjust: true, ..Default::default() })
                                || img.kind == ImageKind::Sample(SampleMods { lz: true, ..Default::default() }))),
                        _ => false,
                    } && storage.is_none()
                        && opts.comp_hints.get(&o.key()).is_none_or(|c| *c == Comp::Float)
                        && !img.unorm && !img.a16 && !img.d16 && !img.tfe && !img.lwe && img.dmask != 0;
                    // The address layout stays D2 (four gradients and two
                    // coordinates, optionally MinLod). Only the T# view changes.
                    if pending_cube_gradients.remove(&pc) {
                        if !grad_or_array_sample || img.dim != ImageDim::D2
                            || o.key() != "USER[0]{0x10}+0x0[]" || opts.cube_face_arrays.contains(&o.key())
                        {
                            return Err(unsup("base-face cube gradient needs a normalized float pixel D2 sample_d or sample_d_cl on USER[0]{0x10}+0x0[]"));
                        }
                        view_dim = ImageDim::Cube;
                    }
                    // PS 1-1418 +D0. Bias is an implicit-LOD operand. The SPIR-V
                    // owner still checks lane uniformity or a single-trip waterfall.
                    let biased_pixel = pixel && img.dim == ImageDim::D2 && storage.is_none()
                        && img.kind == ImageKind::Sample(SampleMods { bias: true, adjust: true, ..Default::default() })
                        && !img.unorm && !img.a16 && !img.d16 && !img.tfe && !img.lwe && img.dmask != 0
                        && opts.comp_hints.get(&o.key()).is_none_or(|c| *c == Comp::Float);
                    let supported_image_use = typed_view.is_some() || d1_read || cube_sample || grad_or_array_sample || biased_pixel ||
                        img.dim == ImageDim::D2 && if r16 {
                            img.dmask == 1 && matches!(img.kind,
                                ImageKind::Load { pck: None, mip: false } | ImageKind::Store { pck: false, mip: false })
                        } else {
                            match img.kind {
                                ImageKind::Load { pck: None, .. } => true,
                                ImageKind::ResInfo => img.dmask & 4 == 0,
                                // r49 integration: an implicit-LOD pixel sample through an invocation-varying index
                                // (the NonUniformResourceIndex waterfall) is admitted here; `mem::spirv` prepare checks
                                // the derivative obligation (the site lies in a proven single-trip waterfall body).
                                ImageKind::Sample(m) => (m.lz || m.lod || input.stage == crate::api::Stage::Pixel) && !m.offset
                                    && !m.bias && !m.clamp && m.deriv == crate::mem::model::Deriv::None && !img.unorm
                                    && (!m.compare || opts.comp_hints.get(&o.key()).is_none_or(|c| *c == Comp::Float)),
                                ImageKind::Gather4(m) => m.lz && !m.compare && !m.offset
                                    && !m.lod && !m.bias && !m.clamp && m.deriv == crate::mem::model::Deriv::None && !img.unorm,
                                _ => false,
                            }
                        };
                    if !supported_image_use {
                        return Err(unsup(&format!(
                            "runtime-indexed descriptor {} has unsupported T# access {:?} on {:?} (dmask {:#x}); stores require a proven R16_UINT single-mip array or R32_UINT feedback site",
                            o.key(), img.kind, img.dim, img.dmask)));
                    }
                    image_indices.insert(pc, index);
                }
                let mods = img.sample_mods_of();
                if img.dim == ImageDim::Cube && opts.cube_face_arrays.contains(&o.key()) {
                    if !matches!(img.kind, ImageKind::Sample(m) if (m.lz || m.lod)
                        && !m.compare && !m.offset && !m.clamp && !m.bias && m.deriv == crate::mem::model::Deriv::None)
                        || img.unorm || o.dynamic
                    {
                        return Err(unsup("native cube-face arrays require normalized, direct, explicit-LOD color sampling"));
                    }
                }
                let mut samp_key = None;
                if let Some(sy) = site.ssamp {
                    let (mut key, origin, words, w3_unknown) = match rs.descriptor(&sy, site).map_err(|w| perr_of(&sy, w))? {
                        DescSrc::Const(w) => (format!("const:{:08x}{:08x}{:08x}{:08x}", w[0], w[1], w[2], w[3]), None, Some(w), false),
                        DescSrc::ConstNoW3(w) => {
                            (format!("const3:{:08x}{:08x}{:08x}", w[0], w[1], w[2]), None, Some([w[0], w[1], w[2], 0]), true)
                        }
                        DescSrc::Origin(so) => {
                            if so.dynamic {
                                // Runtime-indexed sampler table: one aligned dominating `s_buffer_load_dwordx4`
                                // of a 16-byte S# entry from the V# at USER[0]{0x0}, used by sampling only.
                                let index = index_at(site, sy[0], &so, 2, img.ssamp.expect("sampler operand")).map_err(|why| unsup(&format!(
                                    "runtime-indexed sampler {} needs an aligned dominating S# table load: {why}", so.key())))?;
                                sampler_indices.insert(pc, index);
                            }
                            (format!("samp:{}", so.key()), Some(so), None, false)
                        }
                    };
                    // A constant S# or a fixed global entry can feed regular and
                    // Dref samples. Each needs its own native compare-enable state.
                    let compare = mods.is_some_and(|m| m.compare);
                    if compare && (words.is_some() || origin.as_ref().is_some_and(Origin::fixed_global_sampler)) {
                        key.push_str(":dref");
                    }
                    samp_key = Some(key.clone());
                    let e = samps.entry(key).or_insert(SampEntry { first_pc: pc, words, w3_unknown, origin, compare: false, unorm: false });
                    e.first_pc = e.first_pc.min(pc);
                    e.compare |= compare;
                    e.unorm |= img.unorm;
                }
                let view = typed_view.unwrap_or(match (o.dynamic, view_dim) {
                    (true, ImageDim::D1) => View::RuntimeD1,
                    (true, ImageDim::D2Array) => View::RuntimeD2Array,
                    (true, ImageDim::Cube) => View::RuntimeCube,
                    _ => View::Default,
                });
                let res = (o, view);
                site_keys.push((pc, Some(res.clone()), samp_key));
                let acc = accs.entry(res).or_default();
                if !acc.is_image {
                    acc.first_pc = pc;
                }
                acc.is_image = true;
                match acc.dim {
                    Some(d) if d != view_dim => {
                        return Err(ReflectError::Conflict {
                            key: format!("pc {pc:#x}"),
                            what: format!("descriptor used with two dimensions ({d:?} and {view_dim:?})"),
                        });
                    }
                    _ => acc.dim = Some(view_dim),
                }
                match img.kind {
                    ImageKind::Store { .. } => acc.stored = true,
                    ImageKind::Atomic(_) => acc.atomic_img = true,
                    ImageKind::Sample(_) | ImageKind::Gather4(_) | ImageKind::GetLod => acc.sampled = true,
                    ImageKind::Load { .. } | ImageKind::MsaaLoad | ImageKind::ResInfo => {}
                    ImageKind::Bvh { .. } => return Err(unsup("image_bvh_intersect_ray is replaced at the ray-query producer")),
                }
                acc.compare |= mods.is_some_and(|m| m.compare);
                acc.unorm |= img.unorm;
            }
            MemInst::Flat(f) => {
                let region = rs.region_of(&site.syms, false, 0, (site.idx, site.block)).map_err(|w| perr_of(&site.syms, w))?;
                let res = (region, View::Default);
                site_keys.push((pc, Some(res.clone()), None));
                let acc = accs.entry(res).or_default();
                if !acc.is_region && !acc.is_buffer {
                    acc.first_pc = pc;
                }
                acc.is_region = true;
                acc.reads |= f.reads();
                acc.writes |= f.writes();
                acc.atomics |= matches!(f.kind, crate::mem::model::FlatKind::Atomic { .. });
            }
            MemInst::Ds(_) => {}
        }
    }

    verify_typed_sites(&pending_uint_mip, &pending_r32)?;
    if let Some(&pc) = pending_cube_gradients.first() {
        return Err(ReflectError::Unsupported { pc, what: "no verified runtime base-face cube gradient at requested PC".into() });
    }

    // ---- bindings: buffers and images in first-use order, then samplers
    let mut out: Vec<ReflectedBinding> = vec![];
    let mut res_index = BTreeMap::new();
    let mut order: Vec<_> = accs.iter().map(|(res, a)| (a.first_pc, res.clone())).collect();
    order.sort();
    for (_, res) in order {
        let (o, view) = (&res.0, res.1);
        let a = &accs[&res];
        res_index.insert(res.clone(), out.len());
        let key = o.key();
        let r16_array = o.dynamic && a.is_image
            && opts.storage_formats.get(&key) == Some(&StorageImageFormat::R16Uint);
        let r32_array = view == View::RuntimeR32Store;
        let typed_table = view == View::RuntimeTexel;
        if typed_table && (opts.packed_r8_uint.contains(&key) || accs.get(&(o.clone(), View::Default))
            .is_some_and(|alias| alias.writes || alias.atomics || alias.is_region || alias.is_image))
        {
            return Err(ReflectError::Conflict { key, what: "runtime texel array has a writable or incompatible alias".into() });
        }
        if o.chain.iter().any(|h| h.dynamic) || (o.dynamic && (a.is_region || a.atomics || (a.texel && !typed_table)
            || (a.stored && !r16_array && !r32_array) || a.atomic_img || !(a.is_buffer || a.is_image))) {
            return Err(ReflectError::Unsupported { pc: a.first_pc, what: format!("runtime-indexed descriptor array at {key}") });
        }
        if matches!(o.root, Root::UserInlineBuffer(_)) && (a.texel || a.is_image) {
            // The rebuilt word 3 is the raw-buffer form: no engine view format to select a texel view from.
            return Err(ReflectError::Unsupported { pc: a.first_pc, what: format!("inline buffer {key} used through a typed format or as an image") });
        }
        if (a.is_buffer || a.is_region) && a.is_image {
            return Err(ReflectError::Conflict { key, what: "used both as a buffer and as an image".into() });
        }
        let want = want_for(o, a);
        if a.is_image {
            let dim = a.dim.expect("an image use records its dimension");
            let (mut spv_dim, mut arrayed, ms) = dim.spv();
            if opts.cube_face_arrays.contains(&key) {
                if dim != ImageDim::Cube || a.stored || a.atomic_img || !a.sampled {
                    return Err(ReflectError::Conflict { key, what: "native cube-face array needs a sample-only descriptor".into() });
                }
                spv_dim = crate::mem::model::SpvDim::D2;
                arrayed = true;
            }
            let written = a.stored || a.atomic_img;
            if written && a.sampled {
                return Err(ReflectError::Conflict { key, what: "written and sampled through the same descriptor".into() });
            }
            let storage_format = if r32_array {
                Some(StorageImageFormat::R32Uint)
            } else {
                opts.storage_formats.get(&key).copied()
            };
            let comp = if a.atomic_img || r16_array || r32_array || view == View::RuntimeUintMip {
                Comp::Uint
            } else {
                opts.comp_hints.get(&key).copied().unwrap_or(Comp::Float)
            };
            if let Some(format) = storage_format {
                let conflict = if comp != format.comp()
                    || opts.comp_hints.get(&key).is_some_and(|c| *c != format.comp()) {
                    Some("storage format and component hint disagree")
                } else if a.sampled || ms {
                    Some("typed storage format requires non-MS storage operations, not sampling")
                } else if a.atomic_img && format != StorageImageFormat::R32Uint {
                    Some("image atomics require R32_UINT")
                } else if format == StorageImageFormat::R32Float
                    && (o.dynamic || dim != ImageDim::D2) {
                    Some("R32Float requires a static non-MS D2 storage view")
                } else if o.dynamic && !r16_array && !r32_array {
                    Some("runtime storage formats require the R16_UINT array or R32_UINT feedback contract")
                } else {
                    None
                };
                if let Some(what) = conflict {
                    return Err(ReflectError::Conflict { key, what: what.into() });
                }
            }
            let dim = api_dim(spv_dim);
            let kind = if written || r16_array || storage_format.is_some() {
                DescKind::StorageImage { dim, arrayed, comp }
            } else {
                DescKind::SampledImage { dim, arrayed, ms, comp }
            };
            out.push(ReflectedBinding {
                origin: o.clone(),
                kind,
                writable: written,
                want,
                first_pc: a.first_pc,
                needs_stride: false,
                format_from_binding: false,
                storage_format,
                sampler: None,
                compare: a.compare,
                unnormalized: a.unorm,
            });
        } else {
            let read_only = !(a.writes || a.atomics);
            let packed_r8 = a.texel && opts.packed_r8_uint.contains(&key);
            let kind = if packed_r8 {
                DescKind::StorageBuffer
            } else if a.texel {
                let comp = if opts.d16_raw16_buffers.contains_key(&key) {
                    if a.scalar_buffer || a.is_region || a.raw_vector_buffer {
                        return Err(ReflectError::Conflict { key, what: "raw16 UINT alias has a scalar/raw consumer".into() });
                    }
                    Comp::Uint
                } else if typed_table {
                    opts.runtime_typed_vsharp[&key]
                } else {
                    opts.comp_hints.get(&key).copied().unwrap_or(Comp::Float)
                };
                DescKind::TexelBuffer { storage: !read_only, comp }
            } else if opts.prefer_uniform && !o.dynamic && read_only && a.scalar_buffer && !a.vector_access {
                DescKind::UniformBuffer
            } else {
                DescKind::StorageBuffer
            };
            out.push(ReflectedBinding {
                origin: o.clone(),
                kind,
                writable: !read_only,
                want,
                first_pc: a.first_pc,
                needs_stride: a.idxen && !packed_r8,
                format_from_binding: a.texel && !packed_r8,
                storage_format: None,
                sampler: None,
                compare: false,
                unnormalized: false,
            });
        }
    }
    let mut samp_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut sv: Vec<(String, SampEntry)> = samps.into_iter().collect();
    sv.sort_by(|a, b| (a.1.first_pc, &a.0).cmp(&(b.1.first_pc, &b.0)));
    for (key, e) in sv {
        samp_index.insert(key, out.len());
        let w3_unknown = e.w3_unknown;
        let (kind, want, origin, sampler) = match (e.words, e.origin) {
            (Some(w), _) => (
                DescKind::Sampler { static_words: Some(w) },
                EngineWant::StaticSampler,
                // a static sampler has no engine origin; identify it by the (never rendered) direct slot 0
                Origin { root: Root::UserDescriptor(u16::MAX), chain: vec![], byte: 0, dynamic: false },
                Some(SamplerDesc { border_known: !w3_unknown, ..SamplerDesc::from_words(w) }),
            ),
            (None, Some(so)) => {
                let want = match so.descriptor_slot() {
                    Some((ptr, dword)) => EngineWant::Slot { ptr, dword, class: EngineClass::SamplerDesc16 },
                    None => EngineWant::Explicit,
                };
                (DescKind::Sampler { static_words: None }, want, so, None)
            }
            (None, None) => unreachable!("a sampler entry has words or an origin"),
        };
        out.push(ReflectedBinding {
            origin,
            kind,
            writable: false,
            want,
            first_pc: e.first_pc,
            needs_stride: false,
            format_from_binding: false,
            storage_format: None,
            sampler,
            compare: e.compare,
            unnormalized: e.unorm,
        });
    }
    let mut site_map = BTreeMap::new();
    for (pc, o, sk) in site_keys {
        let res = o.and_then(|o| res_index.get(&o).copied());
        let samp = sk.and_then(|k| samp_index.get(&k).copied());
        site_map.insert(pc, SiteRes { res, samp });
    }
    let mesh_tasks_export = if let Some(export) = &opts.mesh_tasks_export {
        let pc = export.pc;
        let binding = site_map.get(&pc).and_then(|site| site.res).and_then(|res| out.get(res));
        if !binding.is_some_and(|b| b.writable && b.kind == DescKind::StorageBuffer
            && !b.origin.dynamic && b.origin.to_path() == export.source)
        {
            return Err(ReflectError::Unsupported { pc, what: "mesh task export needs its proven writable bank".into() });
        }
        Some(pc)
    } else {
        None
    };
    Ok(Reflection { bindings: out, sites: site_map, buffer_indices, image_indices, sampler_indices, ds_m0, mesh_tasks_export })
}

fn api_dim(d: crate::mem::model::SpvDim) -> ApiDim {
    use crate::mem::model::SpvDim as S;
    match d {
        S::D1 => ApiDim::D1,
        S::D2 => ApiDim::D2,
        S::D3 => ApiDim::D3,
        S::Cube => ApiDim::Cube,
    }
}

fn want_for(o: &Origin, a: &Acc) -> EngineWant {
    let region_only = a.is_region && !a.is_buffer && !a.is_image;
    if region_only {
        // pointer-chased memory: the entry holding the pointer is an 8-byte address entry; the table itself
        // (empty chain) is engine-built memory with no slot of its own
        return match o.pointer_slot() {
            Some((ptr, dword)) => EngineWant::Slot { ptr, dword, class: EngineClass::Address8 },
            None => EngineWant::Explicit,
        };
    }
    match o.descriptor_slot() {
        Some((ptr, dword)) => EngineWant::Slot {
            ptr,
            dword,
            class: if a.is_image { EngineClass::ImageDesc32 } else { EngineClass::BufferDesc16 },
        },
        None => EngineWant::Explicit,
    }
}

// ------------------------------------------------------------------------------------- S# (static sampler)

/// Decoded Prospero sampler resource (KytyPS5 `ShaderSamplerResource` field layout, reference only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamplerDesc {
    pub clamp: [u8; 3],
    pub max_aniso_ratio: u8,
    pub depth_compare_func: u8,
    pub force_unnormalized: bool,
    pub filter_mode: u8,
    pub min_lod: u16,
    pub max_lod: u16,
    /// 14-bit signed fixed point (8 fractional bits).
    pub lod_bias: u16,
    pub xy_mag_filter: u8,
    pub xy_min_filter: u8,
    pub z_filter: u8,
    pub mip_filter: u8,
    pub border_color_type: u8,
    /// Dword 3 was recovered (always true for a decoded engine/constant S#; false when the shader derives it).
    pub border_known: bool,
}

/// Vulkan sampler parameters as raw enum values (`Vk*` numeric values), so the crate needs no Vulkan binding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplerParams {
    /// `VkFilter`: 0 NEAREST, 1 LINEAR.
    pub mag_filter: i32,
    pub min_filter: i32,
    /// `VkSamplerMipmapMode`: 0 NEAREST, 1 LINEAR.
    pub mipmap_mode: i32,
    /// `VkSamplerAddressMode`: 0 REPEAT, 1 MIRRORED_REPEAT, 2 CLAMP_TO_EDGE, 3 CLAMP_TO_BORDER, 4 MIRROR_CLAMP_TO_EDGE.
    pub address: [i32; 3],
    pub mip_lod_bias: f32,
    pub anisotropy: Option<f32>,
    /// `VkCompareOp` of the S# function, applied by `_c` instructions only (0 NEVER .. 7 ALWAYS).
    pub compare_op: i32,
    pub min_lod: f32,
    pub max_lod: f32,
    /// `VkBorderColor`: 0 FLOAT_TRANSPARENT_BLACK, 2 FLOAT_OPAQUE_BLACK, 4 FLOAT_OPAQUE_WHITE (integer variants +1).
    pub border_color: i32,
    pub unnormalized: bool,
    /// `VkSamplerReductionMode`: 0 WEIGHTED_AVERAGE, 1 MIN, 2 MAX (needs `samplerFilterMinmax`).
    pub reduction: i32,
    /// Encodings the mapping approximates (half-border / mirror-once-border clamps, table border colours).
    pub approximate: bool,
}

impl SamplerDesc {
    pub fn from_words(w: [u32; 4]) -> Self {
        Self {
            clamp: [(w[0] & 7) as u8, ((w[0] >> 3) & 7) as u8, ((w[0] >> 6) & 7) as u8],
            max_aniso_ratio: ((w[0] >> 9) & 7) as u8,
            depth_compare_func: ((w[0] >> 12) & 7) as u8,
            force_unnormalized: (w[0] >> 15) & 1 == 1,
            filter_mode: ((w[0] >> 29) & 3) as u8,
            min_lod: (w[1] & 0xfff) as u16,
            max_lod: ((w[1] >> 12) & 0xfff) as u16,
            lod_bias: (w[2] & 0x3fff) as u16,
            xy_mag_filter: ((w[2] >> 20) & 3) as u8,
            xy_min_filter: ((w[2] >> 22) & 3) as u8,
            z_filter: ((w[2] >> 24) & 3) as u8,
            mip_filter: ((w[2] >> 26) & 3) as u8,
            border_color_type: ((w[3] >> 30) & 3) as u8,
            border_known: true,
        }
    }

    pub fn params(&self, integer_border: bool, unnormalized_from_instruction: bool) -> SamplerParams {
        let mut approximate = false;
        let mut addr = |c: u8| match c {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => 4,
            4 | 6 => {
                approximate |= c == 4;
                3
            }
            _ => {
                approximate = true;
                4
            }
        };
        let address = [addr(self.clamp[0]), addr(self.clamp[1]), addr(self.clamp[2])];
        let aniso = self.xy_mag_filter >= 2 || self.xy_min_filter >= 2;
        let ratio = match self.max_aniso_ratio {
            0 => 1.0,
            1 => 2.0,
            2 => 4.0,
            3 => 8.0,
            _ => 16.0,
        };
        let mip = self.mip_filter != 0;
        let bias = ((i32::from(self.lod_bias) ^ 0x2000) - 0x2000) as f32 / 256.0;
        if !self.border_known && self.clamp.iter().any(|c| matches!(c, 4 | 5 | 6 | 7)) {
            approximate = true; // border colour word unknown: transparent black assumed
        }
        let border = match self.border_color_type {
            0 => 0,
            1 => 2,
            2 => 4,
            _ => {
                approximate = true;
                0
            }
        } + i32::from(integer_border);
        SamplerParams {
            mag_filter: i32::from(self.xy_mag_filter & 1),
            min_filter: i32::from(self.xy_min_filter & 1),
            mipmap_mode: i32::from(self.mip_filter == 2),
            address,
            mip_lod_bias: bias,
            anisotropy: aniso.then_some(ratio),
            compare_op: i32::from(self.depth_compare_func),
            min_lod: if mip { f32::from(self.min_lod) / 256.0 } else { 0.0 },
            max_lod: if mip { f32::from(self.max_lod) / 256.0 } else { 0.0 },
            border_color: border,
            unnormalized: self.force_unnormalized || unnormalized_from_instruction,
            reduction: i32::from(self.filter_mode.min(2)),
            approximate,
        }
    }
}

// ------------------------------------------------------------------------------------- engine slot join

/// Mirror of `prim::startup_reader_draws::Table`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EngineTable {
    A,
    B,
    C,
    D,
    F,
}

impl EngineTable {
    pub fn class(self) -> EngineClass {
        match self {
            Self::A | Self::C => EngineClass::BufferDesc16,
            Self::B | Self::D => EngineClass::ImageDesc32,
            Self::F => EngineClass::Address8,
        }
    }
}

/// Mirror of `prim::startup_reader_draws::SlotKey` (`slot` = ctx slot index, `dword` = fed user-data dword).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EngineSlot {
    pub stage: u8,
    pub table: EngineTable,
    pub slot: u16,
    pub dword: u16,
}

/// Mirror of the descriptor arm of `SlotTarget`.
#[derive(Clone, Debug, PartialEq)]
pub enum SlotPlan {
    Descriptor {
        set: u32,
        binding: u32,
        /// Raw `VkDescriptorType`.
        vk_type: i32,
        /// The lowered shader adds the owner's `shader_offset` itself: always false here (the lowering does not
        /// carry a base bias; a nonzero native `shader_offset` is refused by `buffer_slice`).
        shader_offset_ok: bool,
    },
    /// Bound by the engine but not read by this program.
    Unused,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BindMap {
    pub slots: Vec<(EngineSlot, SlotPlan)>,
    /// `(binding, params)` of static samplers: immutable samplers of the descriptor set layout, no write.
    pub immutable_samplers: Vec<(u32, SamplerParams)>,
    /// Bindings that need an owner-supplied sampler or an explicit claim (no slot can serve them).
    pub unserved: Vec<(u32, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindError {
    /// The shader reads a resource the pass has no slot for.
    NoSlot { binding: u32, key: String, dword: u16, class: EngineClass },
    /// A slot with the right user dword exists but in a table of another class.
    ClassMismatch { binding: u32, key: String, slot: EngineSlot, want: EngineClass },
    /// Two slots feed the same user dword.
    DuplicateDword { stage: u8, dword: u16 },
}

impl fmt::Display for BindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSlot { binding, key, dword, class } => {
                write!(f, "binding {binding} ({key}) wants a {class:?} slot at user dword {dword}; the pass has none")
            }
            Self::ClassMismatch { binding, key, slot, want } => {
                write!(f, "binding {binding} ({key}) wants {want:?} but slot {slot:?} is a {:?} entry", slot.table.class())
            }
            Self::DuplicateDword { stage, dword } => write!(f, "two pass slots of stage {stage} feed user dword {dword}"),
        }
    }
}
impl std::error::Error for BindError {}

/// Raw `VkDescriptorType` of a reflected kind.
pub fn vk_descriptor_type(k: &DescKind) -> i32 {
    match k {
        DescKind::Sampler { .. } => 0,
        DescKind::SampledImage { .. } => 2,
        DescKind::StorageImage { .. } => 3,
        DescKind::TexelBuffer { storage: false, .. } => 4,
        DescKind::TexelBuffer { storage: true, .. } => 5,
        DescKind::UniformBuffer => 6,
        DescKind::StorageBuffer => 7,
    }
}

/// Join a reflection with the decoded slot entries of one stage of a linked pass: produces the `slots` of the
/// `NativePipeline`. Every binding served by a slot must find one (the shader reads it); slots that feed no
/// binding are [`SlotPlan::Unused`] (the engine binds more than a given variant reads).
pub fn bind_map(refl: &Reflection, stage: u8, slots: &[EngineSlot]) -> Result<BindMap, BindError> {
    let mut by_dword: BTreeMap<u16, EngineSlot> = BTreeMap::new();
    for s in slots.iter().filter(|s| s.stage == stage) {
        if by_dword.insert(s.dword, *s).is_some() {
            return Err(BindError::DuplicateDword { stage, dword: s.dword });
        }
    }
    let mut used: BTreeSet<u16> = BTreeSet::new();
    let mut plans: Vec<(EngineSlot, SlotPlan)> = vec![];
    let mut immutable = vec![];
    let mut unserved = vec![];
    for (i, b) in refl.bindings.iter().enumerate() {
        let binding = i as u32;
        match &b.want {
            EngineWant::StaticSampler => {
                if let Some(d) = &b.sampler {
                    immutable.push((binding, d.params(false, b.unnormalized)));
                }
            }
            EngineWant::Explicit => unserved.push((binding, format!("{}: console words behind memory: owner must claim the path", b.origin.key()))),
            EngineWant::Slot { dword, class, .. } => {
                let key = b.origin.key();
                let Some(slot) = by_dword.get(dword) else {
                    if *class == EngineClass::SamplerDesc16 {
                        unserved.push((binding, format!("{key}: no sampler table in the decoded pass slots (owner-supplied sampler)")));
                        continue;
                    }
                    return Err(BindError::NoSlot { binding, key, dword: *dword, class: *class });
                };
                if slot.table.class() != *class {
                    return Err(BindError::ClassMismatch { binding, key, slot: *slot, want: *class });
                }
                used.insert(*dword);
                plans.push((
                    *slot,
                    SlotPlan::Descriptor { set: 0, binding, vk_type: vk_descriptor_type(&b.kind), shader_offset_ok: false },
                ));
            }
        }
    }
    for s in slots.iter().filter(|s| s.stage == stage) {
        if !used.contains(&s.dword) {
            plans.push((*s, SlotPlan::Unused));
        }
    }
    for descriptor in refl.descriptors().into_iter().skip(refl.bindings.len()) {
        unserved.push((descriptor.binding, format!("{}: owner must publish native array metadata ({:?})",
            descriptor.source.key(), descriptor.detail)));
    }
    Ok(BindMap { slots: plans, immutable_samplers: immutable, unserved })
}

// --------------------------------------------------------------------------------- bind-time compatibility

/// Plain facts about the native binding that will back a descriptor, filled by the arena-host adapter from
/// `NativeBinding` (no Vulkan types here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingFacts {
    Image {
        /// 2D/3D/1D/cube per the view type, arrayed, multisampled.
        dim: ApiDim,
        arrayed: bool,
        samples: u32,
        /// Numeric class of the view format (`vk_formats` table): float/uint/sint.
        comp: Comp,
        storage_capable: bool,
        sampled_capable: bool,
    },
    Buffer {
        /// `Some(class)` for a typed binding (`NativeBinding::Buffer { format: Some(f) }`).
        texel_comp: Option<Comp>,
        shader_offset: u32,
    },
}

/// Bind-time guard: a mismatch is a focused refusal at the bind, never a silently wrong descriptor.
pub fn check_binding_compat(b: &ReflectedBinding, facts: &BindingFacts) -> Result<(), String> {
    match (&b.kind, facts) {
        (DescKind::SampledImage { dim, arrayed, ms, comp }, BindingFacts::Image { dim: d, arrayed: a, samples, comp: c, sampled_capable, .. }) => {
            if !sampled_capable {
                return Err("view lacks sampled usage".into());
            }
            if dim != d || arrayed != a {
                return Err(format!("view shape {d:?}/arrayed={a} but the shader reads {dim:?}/arrayed={arrayed}"));
            }
            if *ms != (*samples > 1) {
                return Err(format!("multisample mismatch: shader ms={ms}, view samples={samples}"));
            }
            if comp != c && !(b.compare && *c == Comp::Float) {
                return Err(format!("numeric class {c:?} but the shader samples as {comp:?}"));
            }
            Ok(())
        }
        (DescKind::StorageImage { dim, arrayed, comp }, BindingFacts::Image { dim: d, arrayed: a, comp: c, storage_capable, .. }) => {
            if !storage_capable {
                return Err("view lacks storage usage".into());
            }
            if dim != d || arrayed != a {
                return Err(format!("view shape {d:?}/arrayed={a} but the shader writes {dim:?}/arrayed={arrayed}"));
            }
            if comp != c {
                return Err(format!("numeric class {c:?} but the shader stores as {comp:?}"));
            }
            Ok(())
        }
        (DescKind::StorageBuffer | DescKind::UniformBuffer, BindingFacts::Buffer { shader_offset, .. }) => {
            if *shader_offset != 0 {
                return Err(format!("native buffer carries shader offset {shader_offset}; the lowering does not add it"));
            }
            Ok(())
        }
        (DescKind::TexelBuffer { comp, .. }, BindingFacts::Buffer { texel_comp, shader_offset }) => {
            if *shader_offset != 0 {
                return Err(format!("native buffer carries shader offset {shader_offset}; a texel view has none"));
            }
            match texel_comp {
                None => Err("typed access through an untyped buffer binding (no format)".into()),
                Some(c) if c != comp => Err(format!("typed binding class {c:?} but the shader reads {comp:?}")),
                Some(_) => Ok(()),
            }
        }
        (DescKind::Sampler { .. }, _) => Ok(()),
        (k, f) => Err(format!("descriptor {k:?} cannot be backed by {f:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_tasks_export_requires_exact_live_store_and_source() {
        let words = [
            0xf408_0000u32, 0xfa00_0020, // s_load_dwordx4 s[0:3], s[0:1], 0x20
            0xe078_1000, 0x8000_1506, // buffer_store_dwordx4 v[21:24], v6, s[0:3], 0 offen
            0xbf81_0000,
        ];
        let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let mut input = StageInput::new(crate::StageKey::default(), crate::Stage::Compute, &code);
        input.user_sgprs = 2;
        input.compute = Some(crate::ComputeIn { workgroup: [32, 1, 1], ..Default::default() });
        let mut opts = ReflectOptions::default();
        assert_eq!(reflect(&prog, &input, &opts).unwrap().mesh_tasks_export, None);
        let export = MeshTasksExport {
            pc: 8,
            instruction: [words[2], words[3]],
            source: ResourcePath::user(0, 0x20),
        };
        opts.mesh_tasks_export = Some(export.clone());
        assert_eq!(reflect(&prog, &input, &opts).unwrap().mesh_tasks_export, Some(8));
        for invalid in [
            MeshTasksExport { pc: 16, ..export.clone() },
            MeshTasksExport { source: ResourcePath::user(0, 0x10), ..export.clone() },
            MeshTasksExport { instruction: [words[2] ^ 4, words[3]], ..export.clone() },
            MeshTasksExport { instruction: [words[2], words[3] ^ 1], ..export.clone() },
        ] {
            opts.mesh_tasks_export = Some(invalid);
            assert!(reflect(&prog, &input, &opts).is_err());
        }
        opts.mesh_tasks_export = Some(export);
        input.compute.as_mut().unwrap().workgroup[0] = 64;
        assert!(reflect(&prog, &input, &opts).is_err());
    }

    fn terrain_roles(stage: crate::api::Stage, table: u32, mip: u32, store: u32, opts: &ReflectOptions)
        -> Result<Reflection, ReflectError>
    {
        let words = [
            0xf408_0200, table, // V# from USER[0]+0x10
            0x8f6a_8502, 0xf42c_0204, 0xd400_0000, // s[8:15] at s2 << 5
            mip, 0x0002_0900, // 14: indirection
            store, 0x0002_0500, // 1c: feedback
            0xf004_0108, 0x0002_0800, // 24: ordinary unmarked float mip load
            0xf408_0400, 0xfa00_0040, // sampler s[16:19]
            0xf088_0728, 0x0082_0b00, // 34: layered terrain sample
            0xbf81_0000,
        ];
        let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let prog = crate::decode::decode_program_general(&code).unwrap();
        assert!(prog.index_of(0x3c).is_some());
        let mut input = StageInput::new(crate::StageKey::default(), stage, &code);
        input.user_sgprs = 3;
        reflect(&prog, &input, opts)
    }

    #[test]
    fn terrain_roles_keep_private_image_views_and_counts_on_one_path() {
        use crate::api::{BindingDetail, Stage};
        let mut opts = ReflectOptions::default();
        opts.runtime_uint_mip_loads.insert(0x14);
        opts.runtime_r32_stores.insert(0x1c);
        let r = terrain_roles(Stage::Pixel, 0xfa00_0010, 0xf004_0108, 0xf020_0108, &opts).unwrap();
        let descriptors = r.descriptors();
        let dim = ApiDim::D2;
        let mut bindings = BTreeSet::new();
        for (pc, kind) in [
            (0x14, DescKind::SampledImage { dim, arrayed: false, ms: false, comp: Comp::Uint }),
            (0x1c, DescKind::StorageImage { dim, arrayed: false, comp: Comp::Uint }),
            (0x24, DescKind::SampledImage { dim, arrayed: false, ms: false, comp: Comp::Float }),
            (0x34, DescKind::SampledImage { dim, arrayed: true, ms: false, comp: Comp::Float }),
        ] {
            let index = r.site(pc).res.unwrap();
            assert!(bindings.insert(index));
            let d = &descriptors[index];
            assert_eq!(d.source.key(), "USER[0]{0x10}+0x0[]");
            assert_eq!(d.kind, kind);
            assert_eq!(d.writable, pc == 0x1c);
            assert_eq!(r.bindings[index].storage_format, (pc == 0x1c).then_some(StorageImageFormat::R32Uint));
            let array_binding = d.binding;
            let count = if pc == 0x1c {
                assert_eq!(d.detail, BindingDetail::RuntimeR32UintImageArray { entry_bytes: 32 });
                BindingDetail::RuntimeStorageImageCount { array_binding }
            } else {
                assert_eq!(d.detail, BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim });
                BindingDetail::RuntimeSampledImageCount { array_binding }
            };
            assert_eq!(descriptors.iter().filter(|v| v.detail == count && v.source == d.source).count(), 1);
        }
    }

    #[test]
    fn terrain_roles_require_exact_reachable_pixel_accesses() {
        use crate::api::Stage;
        let mut opts = ReflectOptions::default();
        opts.runtime_uint_mip_loads.insert(0x14);
        opts.runtime_r32_stores.insert(0x1c);
        let (table, mip, store) = (0xfa00_0010, 0xf004_0108, 0xf020_0108);
        let run = |options: &ReflectOptions| terrain_roles(Stage::Pixel, table, mip, store, options);
        assert!(run(&ReflectOptions::default()).is_err());
        assert!(terrain_roles(Stage::Compute, table, mip, store, &opts).is_err());
        assert!(terrain_roles(Stage::Pixel, 0xfa00_0020, mip, store, &opts).is_err());
        assert!(terrain_roles(Stage::Pixel, table, 0xf000_0108, store, &opts).is_err());
        assert!(terrain_roles(Stage::Pixel, table, mip, mip, &opts).is_err());
        for bit in [0x20, 0x200, 0x1000, 0x10000] {
            assert!(terrain_roles(Stage::Pixel, table, mip ^ bit, store, &opts).is_err());
            assert!(terrain_roles(Stage::Pixel, table, mip, store ^ bit, &opts).is_err());
        }
        for pc in [0x1c, 0x34, 0x3c, 0x40] {
            let mut bad = opts.clone();
            bad.runtime_uint_mip_loads.insert(pc);
            assert!(run(&bad).is_err());
        }
        opts.runtime_r32_stores.insert(0x40);
        assert!(run(&opts).is_err());
    }

    #[test]
    fn runtime_2d_pixel_grad_requires_plain_normalized_float_sample() {
        use crate::api::{BindingDetail, Stage};
        let sample = |stage, access, operands, opts: &ReflectOptions| -> anyhow::Result<_> {
            let words = [
                0xf408_0200, 0xfa00_0010, // T# table V# from USER[0]+0x10
                0x8f6a_8502, 0xf42c_0204, 0xd400_0000, // T# at s2 << 5
                0xf408_0400, 0xfa00_0040, // sampler s[16:19]
                access, operands, 0xbf81_0000,
            ];
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut input = StageInput::new(crate::StageKey::default(), stage, &code);
            input.user_sgprs = 3;
            anyhow::ensure!(prog.index_of(0x24).is_some(), "sample did not decode through endpgm");
            Ok(reflect(&prog, &input, opts)?)
        };
        let mut opts = ReflectOptions::default();
        let (grad, regs) = (0xf088_0408, 0x0082_0b00); // image_sample_d, blue only
        let bias = 0xf094_0109; // image_sample_b_a with contiguous address VGPRs
        assert!(sample(Stage::Pixel, bias, regs, &opts).is_ok());
        assert!(sample(Stage::Compute, bias, regs, &opts).is_err());
        assert!(sample(Stage::Pixel, bias | 0x1000, regs, &opts).is_err());
        assert!(sample(Stage::Pixel, bias, regs | 0x8000_0000, &opts).is_err());
        let descriptors = sample(Stage::Pixel, grad, regs, &opts).unwrap().descriptors();
        let [image, sampler, count] = descriptors.as_slice() else { panic!("expected image, sampler and count") };
        assert_eq!(image.kind, DescKind::SampledImage { dim: ApiDim::D2, arrayed: false, ms: false, comp: Comp::Float });
        assert!(matches!(sampler.kind, DescKind::Sampler { .. }));
        assert_eq!(count.detail, BindingDetail::RuntimeSampledImageCount { array_binding: image.binding });

        assert!(sample(Stage::Compute, grad, regs, &opts).is_err());
        assert!(sample(Stage::Pixel, 0xf08c_0f08, regs, &opts).is_ok());
        assert!(sample(Stage::Compute, 0xf08c_0f08, regs, &opts).is_err());
        for (access, operands) in [
            (0xf088_0008, regs), // no channels
            (0xf088_1408, regs), // unnormalized
            (0xf089_0408, regs), // TFE
            (0xf08a_0408, regs), // LWE
            (0xf08c_1408, regs), // clamp with unnormalized coordinates
            (0xf088_0409, regs), // G16
            (grad, 0x4082_0b00), // A16
            (grad, 0x8082_0b00), // D16
        ] {
            assert!(sample(Stage::Pixel, access, operands, &opts).is_err(), "{access:#x} {operands:#x}");
        }
        let key = "USER[0]{0x10}+0x0[]";
        opts.comp_hints.insert(key.into(), Comp::Uint);
        assert!(sample(Stage::Pixel, grad, regs, &opts).is_err());
        opts.comp_hints.insert(key.into(), Comp::Float);
        assert!(sample(Stage::Pixel, grad, regs, &opts).is_ok());
        opts.storage_formats.insert(key.into(), StorageImageFormat::R32Float);
        assert!(sample(Stage::Pixel, grad, regs, &opts).is_err());
    }

    #[test]
    fn getpc_does_not_consume_a_descriptor_as_numbers() {
        for (word, expected) in [(0xbe84_1f00u32, vec![]), (0xbe84_0800, vec![0, 1])] {
            let code: Vec<_> = [word, 0xbf81_0000].into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut reads = Vec::new();
            value_reads(&prog.ins[0], &mut reads);
            assert_eq!(reads, expected);
        }
    }

    #[test]
    fn half_interp_does_not_read_table_f_pointer_as_numeric_data() {
        let check = |dst: u32, op: u32, src: u32, numeric: bool| {
            let words = [
                0xf404_0003 | (dst << 6), 0xfa00_0000, // s_load_dwordx2 from USER[6]+0
                op, src, 0xbf81_0000,
            ];
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut input = StageInput::new(crate::StageKey::default(), crate::Stage::Pixel, &code);
            input.user_sgprs = 8;
            let r = reflect(&prog, &input, &ReflectOptions::default()).unwrap();
            assert_eq!(r.site(0).res.is_some(), numeric, "{op:08x} {src:08x}");
        };
        check(0, 0xd742_0006, 0x0002_0104, false); // PS2585: unused SRC2
        check(70, 0xd742_000e, 0x0002_0047, false); // PS2076: attribute selector 0x47
        check(4, 0xd75a_0008, 0x041a_0304, false); // P2: v1 and v6
        check(4, 0xd75a_0008, 0x041a_0204, false); // P2: low-half attribute 4
        check(70, 0xd742_0006, (70 << 9) | 0x104, true); // P1: scalar I in s70
        check(0, 0xd75a_0008, 0x0418_0104, true); // P2: scalar J in s0
        check(70, 0xd75a_0008, (71 << 18) | 0x0002_0304, true); // P2: accumulator in s71
    }

    #[test]
    fn split_static_descriptor_requires_adjacent_dwords_from_one_base() {
        let reflect_words = |tail_offset: u32| {
            let words = [
                0xf40c_0101u32, 0xfa00_0000, // s_load_dwordx8 s[4:11], s[2:3], 0
                0xf408_0301, 0xfa00_0000 | tail_offset, // s_load_dwordx4 s[12:15], same base
                0xf000_0108, 0x0002_0500, // image_load through s[8:15]
                0xbf81_0000,
            ];
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut input = StageInput::new(crate::StageKey { family: 5, ordinal: 0 }, crate::Stage::Compute, &code);
            input.user_sgprs = 4;
            reflect(&prog, &input, &ReflectOptions::default())
        };
        let r = reflect_words(0x20).unwrap();
        assert_eq!(r.bindings[0].origin.key(), "USER[2]+0x10");
        assert!(matches!(reflect_words(0x24), Err(ReflectError::Provenance { pc: 0x10, .. })));
    }

    #[test]
    fn split_pointer_pair_requires_adjacent_static_loads() {
        let reflect_words = |high_offset: u32| {
            let words = [
                0xf400_0080u32, 0xfa00_0030, // s_load_dword s2, s[0:1], 0x30
                0xf400_00c0, 0xfa00_0000 | high_offset, // s_load_dword s3, s[0:1], high_offset
                0xf400_0101, 0xfa00_0000, // s_load_dword s4, s[2:3], 0
                0x7e00_0204, // v_mov_b32 v0, s4
                0xbf81_0000,
            ];
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut input = StageInput::new(crate::StageKey { family: 5, ordinal: 0 }, crate::Stage::Compute, &code);
            input.user_sgprs = 2;
            reflect(&prog, &input, &ReflectOptions::default())
        };
        let r = reflect_words(0x34).unwrap();
        assert_eq!(r.bindings[0].origin.key(), "USER[0][0x30]+0x0");
        assert!(matches!(reflect_words(0x38), Err(ReflectError::Provenance { pc: 0x10, .. })));
    }

    #[test]
    fn fixed_global_sampler_requires_one_static_aligned_global_hop() {
        let hop = Hop { byte: 0, through_vsharp: true, dynamic: false };
        let fixed = Origin { root: Root::UserPointer(0), chain: vec![hop], byte: 0x420, dynamic: false };
        assert!(fixed.fixed_global_sampler());
        for origin in [
            Origin { byte: 0x424, ..fixed.clone() },
            Origin { byte: 0, dynamic: true, ..fixed.clone() },
            Origin { root: Root::UserPointer(2), ..fixed.clone() },
            Origin { root: Root::UserDescriptor(0), ..fixed.clone() },
            Origin { root: Root::UserInlineBuffer(0), ..fixed.clone() },
            Origin { chain: vec![], ..fixed.clone() },
            Origin { chain: vec![hop, hop], ..fixed.clone() },
            Origin { chain: vec![Hop { dynamic: true, ..hop }], ..fixed.clone() },
            Origin { chain: vec![Hop { through_vsharp: false, ..hop }], ..fixed.clone() },
            Origin { chain: vec![Hop { byte: 16, ..hop }], ..fixed.clone() },
        ] {
            assert!(!origin.fixed_global_sampler(), "{origin:?}");
        }
    }

    #[test]
    fn fixed_global_sampler_or_zero_keeps_only_real_numeric_reads() {
        let check = |offset: u32, tail: &[u32], numeric: bool| {
            let mut words = vec![
                0xf408_0100, 0xfa00_0000, // s_load_dwordx4 s[4:7], s[0:1], 0
                0xf40c_0201, 0xfa00_0000, // s_load_dwordx8 s[8:15], s[2:3], 0
                0xf428_0402, 0xfa00_0000 | offset, // s_buffer_load_dwordx4 s[16:19], s[4:7]
                0xbe94_0380, // s_mov_b32 s20, 0
                0x8813_1413, // s_or_b32 s19, s19, s20
            ];
            words.extend_from_slice(tail);
            let sample_pc = words.len() as u32 * 4;
            words.extend([0xf09c_0108, 0x0082_0400, 0xbf81_0000]); // image_sample_lz, s_endpgm
            let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut input = StageInput::new(crate::StageKey { family: 1, ordinal: 2383 }, crate::Stage::Pixel, &code);
            input.user_sgprs = 4;
            let r = reflect(&prog, &input, &ReflectOptions::default()).unwrap();
            let sampler = r.site(sample_pc).samp.unwrap();
            assert_eq!(r.descriptors()[sampler].source.key(), format!("USER[0]{{0x0}}+{offset:#x}"));
            assert_eq!(r.site(0x10).res.is_some(), numeric);
        };
        for offset in [0x4b0, 0x430, 0x520] {
            check(offset, &[], false);
        }
        check(0x430, &[0x7e00_0213], true); // v_mov_b32 v0, s19
        check(0x430, &[0xbf84_0000], true); // s_cbranch_scc0 reads the OR's SCC
        check(0x434, &[], true); // unaligned sampler entry
    }

    #[test]
    fn sampler_fields_follow_prospero_layout() {
        // clamp x = 2 (clamp to last texel), y = 0, z = 6; aniso ratio 2 (4x); compare func 3;
        let w0 = 2 | (0 << 3) | (6 << 6) | (2 << 9) | (3 << 12);
        let w2 = (1 << 20) | (1 << 22) | (2 << 26) | 0x100; // bilinear, linear mips, bias +1.0
        let d = SamplerDesc::from_words([w0, (1024 << 12) | 0x080, w2, 2 << 30]); // MIN_LOD 0x080, MAX_LOD 1024: 4.8 fixed point at bits 0..11 / 12..23 (KytyPS5 shaderBindings.h)
        let p = d.params(false, false);
        assert_eq!((p.address, p.mag_filter, p.min_filter, p.mipmap_mode), ([2, 0, 3], 1, 1, 1));
        assert_eq!((p.compare_op, p.mip_lod_bias, p.border_color), (3, 1.0, 4));
        assert_eq!((p.min_lod, p.max_lod), (0.5, 4.0));
        assert!(p.anisotropy.is_none());
    }

    #[test]
    fn ssharp_or_zero_forwards_only_when_scc_is_dead() {
        // PostFX footage PS 425: s83 = s3 | s23; s23 is zero only after
        // the sample-count-qualified transform. A later SCC branch may not
        // observe this OR unless an intervening comparison first resets SCC.
        let check = |tail: &[u32], dead: bool| {
            let bytes: Vec<_> = [0x8853_1703u32].iter().chain(tail).flat_map(|w| w.to_le_bytes()).collect();
            let prog = crate::decode::decode_program_general(&bytes).unwrap();
            let mut st = [Sym::Undef; 128];
            st[3] = Sym::Ld(7, 3);
            st[23] = Sym::Const(0);
            assert_eq!(or_zero_source(&st, &prog.ins[0]), Some(Sym::Ld(7, 3)));
            assert_eq!(scc_dead_after(&prog, &build_blocks(&prog), 0, 0), dead);
            st[23] = Sym::Const(1 << 12);
            assert_eq!(or_zero_source(&st, &prog.ins[0]), None);
        };
        check(&[0xbf07_5480, 0xbf84_0000, 0xbf81_0000], true);
        check(&[0xbf84_0000, 0xbf81_0000], false);
        // An EXEC branch can skip the SCC-overwriting comparison.
        check(&[0xbf88_0001, 0xbf07_5480, 0xbf84_0000, 0xbf81_0000], false);
    }

    #[test]
    fn sdwa_compare_overwrites_only_the_authored_mask_width() {
        // s_load_dwordx8 opens a T#, then a compare's SDWA scalar destination
        // overwrites s[0:1] in Wave64, but only s0 in Wave32. A later use
        // must not resurrect the clobbered half of the descriptor.
        let words = [0xf40c_0000u32, 0xfa00_0000, 0x7c0c_02f9, 0x0606_8002, 0xbf81_0000];
        let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let prog = crate::decode::decode_program_general(&bytes).unwrap();
        for wave32 in [false, true] {
            let mut st = [Sym::Undef; 128];
            for (idx, i) in prog.ins.iter().enumerate() {
                step(&mut st, idx, i, wave32);
            }
            let hi = if wave32 { Sym::Ld(0, 1) } else { Sym::Other };
            assert_eq!(st[..3], [Sym::Other, hi, Sym::Ld(0, 2)]);
        }
    }

    #[test]
    fn proven_scalar_spill_forwards_descriptor_provenance() {
        // r42-h2 (weathering PS, e.g. ec8d29ffe142adea @0x510..0x904): S#/T# dwords spilled with
        // v_writelane_b32 v15, sN, K and reloaded with v_readlane_b32 sM, v15, K keep their source.
        // s_load_dwordx4 s[4:7], s[0:1], 0; v_writelane v48, s4..s7 @ lanes 32..35;
        // v_readlane s8..s11 <- v48 @ 32..35; s_endpgm
        // writelane: src0 = s(4+k), src1 = inline constant 32+k; readlane: src0 = v48 (256+48)
        let mut words = vec![0xf408_0100u32, 0xfa00_0000];
        for k in 0..4u32 {
            words.extend([0xd761_0030, (4 + k) | ((128 + 32 + k) << 9)]);
        }
        for k in 0..4u32 {
            words.extend([0xd760_0008 + k, (256 + 48) | ((128 + 32 + k) << 9)]);
        }
        words.push(0xbf81_0000);
        let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let prog = crate::decode::decode_program_general(&bytes).unwrap();
        let spill = crate::wave::proven_spill_ops(crate::api::Stage::Pixel, &prog, false);
        assert_eq!(spill.len(), 8, "{:?}", crate::wave::spill_refusals(crate::api::Stage::Pixel, &prog));
        let (mut st, mut slots) = ([Sym::Undef; 128], Slots::new());
        for (idx, i) in prog.ins.iter().enumerate() {
            step_spill(&mut st, &mut slots, &spill, idx, i, false);
        }
        assert_eq!(st[8..12], [Sym::Ld(0, 0), Sym::Ld(0, 1), Sym::Ld(0, 2), Sym::Ld(0, 3)]);
        // without the proof the reload is an unknown scalar (the r38 refusal)
        let (mut st, mut slots) = ([Sym::Undef; 128], Slots::new());
        for (idx, i) in prog.ins.iter().enumerate() {
            step_spill(&mut st, &mut slots, &SpillOps::new(), idx, i, false);
        }
        // r63-desc: still an unknown scalar, but it names the reload so a refusal can name the bank
        assert_eq!(st[8], Sym::UnprovenReload(5));
    }

    /// r63-desc (VS_Transform_PositionOnly 0-2536 @0x40..0x9c, user dwords 8/9 there; here a compute stage
    /// with the qword in s[0:1]): the raw V# rebuilt from an inline buffer qword is that inline buffer.
    fn inline_rebuild(shift: u32, w3: u32) -> Result<Reflection, ReflectError> {
        let words = [
            0x8f94_8400 | (shift << 8),  // s_lshl_b64 s[20:21], s[0:1], shift
            0x9002_8c01,                 // s_lshr_b32 s2, s1, 12
            0xbe83_0380,                 // s_mov_b32 s3, 0
            0x876a_15ff, 0xffff,         // s_and_b32 vcc_lo, 0xffff, s21
            0x8f96_8402,                 // s_lshl_b64 s[22:23], s[2:3], 4
            0x8815_ff6a, 0x10000,        // s_or_b32 s21, vcc_lo, 0x10000
            0xbe97_03ff, w3,             // s_mov_b32 s23, w3
            0xf420_010a, 0xfa00_0000,    // s_buffer_load_dword s4, s[20:23], 0
            0x7e00_0204,                 // v_mov_b32 v0, s4
            0xe030_1000, 0x8005_0100,    // buffer_load_dword v1, v0, s[20:23], 0 offen
            0xbf81_0000,
        ];
        let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut input = StageInput::new(crate::StageKey { family: 5, ordinal: 0 }, crate::api::Stage::Compute, &code);
        input.user_sgprs = 2;
        input.compute = Some(crate::ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 1, ..Default::default() });
        let prog = crate::decode::decode_program_general(&code).unwrap();
        reflect(&prog, &input, &ReflectOptions::default())
    }

    #[test]
    fn inline_buffer_vsharp_rebuild_is_the_user_inline_buffer() {
        let r = inline_rebuild(4, INLINE_W3).unwrap();
        let [b] = r.bindings.as_slice() else { panic!("{:?}", r.bindings) };
        assert_eq!(b.origin.root, Root::UserInlineBuffer(0));
        assert_eq!(b.origin.key(), "USER[0][0xfffffffe]+0x0");
        assert_eq!((b.kind.clone(), b.want.clone()), (DescKind::StorageBuffer, EngineWant::Explicit));
        // any other shift or word 3 is not the packed-qword rebuild
        assert!(matches!(inline_rebuild(3, INLINE_W3), Err(ReflectError::Provenance { .. })));
        assert!(matches!(inline_rebuild(4, INLINE_W3 ^ 1), Err(ReflectError::Provenance { .. })));
    }

    #[test]
    fn descriptor_reloaded_from_an_unproven_spill_bank_names_the_bank() {
        // r63-desc (shape of sr_tracing CS 2576 @0x51c..0x544): the SRT pointer s[4:5] is spilled to v48 lanes
        // 0/1, the bank is read as an ordinary vector (v_mov_b32 v0, v48) while it holds the spill lanes, and the
        // reloaded pair is the base of the V# load: the refusal is the spill bank, not a generic provenance gap.
        let words = [
            0xd761_0030u32, (128 << 9) | 4,       // v_writelane_b32 v48, s4, 0
            0xd761_0030, (129 << 9) | 5,          // v_writelane_b32 v48, s5, 1
            0x7e00_0330,                          // v_mov_b32 v0, v48 (ordinary read of the spill lanes)
            0xd760_0004, (128 << 9) | (256 + 48), // v_readlane_b32 s4, v48, 0
            0xd760_0005, (129 << 9) | (256 + 48), // v_readlane_b32 s5, v48, 1
            0xf408_0202, 0xfa00_0000,             // s_load_dwordx4 s[8:11], s[4:5], 0
            0xe030_2000, 0x8002_0100,             // buffer_load_dword v1, v0, s[8:11], 0 idxen
            0xbf81_0000,
        ];
        let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut input = StageInput::new(crate::StageKey { family: 5, ordinal: 0 }, crate::api::Stage::Compute, &code);
        input.user_sgprs = 6;
        input.compute = Some(crate::ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 1, ..Default::default() });
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let err = reflect(&prog, &input, &ReflectOptions::default()).unwrap_err();
        let text = err.to_string();
        assert!(matches!(err, ReflectError::Unsupported { .. }), "{text}");
        assert!(text.contains("from spill bank v48 lane 0") && text.contains("ordinary read of the bank may observe a spill lane"), "{text}");
    }

    #[test]
    fn engine_join_matches_class_and_marks_unused() {
        let img = |k: u16| ReflectedBinding {
            origin: Origin { root: Root::UserDescriptor(k), chain: vec![], byte: 0, dynamic: false },
            kind: DescKind::SampledImage { dim: ApiDim::D2, arrayed: false, ms: false, comp: Comp::Float },
            writable: false,
            want: EngineWant::Slot { ptr: u16::MAX, dword: k, class: EngineClass::ImageDesc32 },
            first_pc: 0,
            needs_stride: false,
            format_from_binding: false,
            storage_format: None,
            sampler: None,
            compare: false,
            unnormalized: false,
        };
        let r = Reflection { bindings: vec![img(4)], ..Default::default() };
        let slots = [
            EngineSlot { stage: 1, table: EngineTable::B, slot: 7, dword: 4 },
            EngineSlot { stage: 1, table: EngineTable::A, slot: 0, dword: 8 },
        ];
        let m = bind_map(&r, 1, &slots).unwrap();
        assert_eq!(m.slots.len(), 2);
        assert!(matches!(m.slots[0].1, SlotPlan::Descriptor { binding: 0, vk_type: 2, .. }));
        assert_eq!(m.slots[1].1, SlotPlan::Unused);
        let bad = [EngineSlot { stage: 1, table: EngineTable::A, slot: 0, dword: 4 }];
        assert!(matches!(bind_map(&r, 1, &bad), Err(BindError::ClassMismatch { .. })));
        assert!(matches!(bind_map(&r, 1, &[]), Err(BindError::NoSlot { .. })));
    }

    /// AA3b: a per-draw component signature (`comp_hints`) declares a sampled image bound to an
    /// R16_UINT view as `Uint`; the module stays valid (VUID-vkCmdDispatch-format-07753).
    #[test]
    fn uint_bound_sampled_image_lowers_to_uint_image_type_and_validates() {
        let words = [
            0xf40c_0200u32, 0xfa00_0010, // s_load_dwordx8 s[8:15], s[0:1], 0x10: T# at USER[0]+0x10
            0xf000_0108, 0x0002_0800, // image_load v8, v[0:1], s[8:15] dmask 0x1 2D
            0xbf81_0000,
        ];
        let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut input = StageInput::new(crate::StageKey { family: 5, ordinal: 1 }, crate::Stage::Compute, &code);
        input.user_sgprs = 2;
        input.compute = Some(crate::ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 3, ..Default::default() });
        let path = ResourcePath::user(0, 0x10).key();
        let image = |opts: &ReflectOptions| {
            let lowered = crate::lower_with_reflection(&input, &crate::Options::default(), opts).unwrap();
            let kinds: Vec<_> = lowered.descriptors.iter().filter(|d| d.source.key() == path).map(|d| d.kind.clone()).collect();
            (lowered, kinds)
        };
        let (_, default) = image(&ReflectOptions::default());
        assert_eq!(default, [DescKind::SampledImage { dim: ApiDim::D2, arrayed: false, ms: false, comp: Comp::Float }]);
        let mut opts = ReflectOptions::default();
        opts.comp_hints.insert(path.clone(), Comp::Uint);
        let (lowered, typed) = image(&opts);
        assert_eq!(typed, [DescKind::SampledImage { dim: ApiDim::D2, arrayed: false, ms: false, comp: Comp::Uint }]);
        // OpTypeImage %uint 2D ... Sampled=1: word 2 is the sampled type, an OpTypeInt with signedness 0.
        let mut ints = std::collections::BTreeMap::new();
        let mut sampled_types = Vec::new();
        let mut stream = &lowered.spirv[5..];
        while let Some(&head) = stream.first() {
            let (count, opcode) = ((head >> 16) as usize, head & 0xffff);
            assert!(count != 0 && count <= stream.len(), "malformed module");
            match opcode {
                21 => { ints.insert(stream[1], (stream[2], stream[3])); } // OpTypeInt id width signedness
                25 => sampled_types.push((stream[2], stream[7])), // OpTypeImage sampled-type, Sampled
                _ => {}
            }
            stream = &stream[count..];
        }
        assert!(sampled_types.iter().any(|&(ty, sampled)| sampled == 1 && ints.get(&ty) == Some(&(32, 0))),
            "no unsigned sampled OpTypeImage in {sampled_types:?}");
        let check = crate::harness::spvcheck::check_module(&lowered.spirv);
        assert!(check.ok(), "{:?}", check.errors);
        if let Some(tool) = crate::harness::spvcheck::find_spirv_val() {
            let file = std::env::temp_dir().join(format!("sv-aa3b-uint-sampled-{}.spv", std::process::id()));
            std::fs::write(&file, crate::harness::spvcheck::bytes_from_words(&lowered.spirv)).unwrap();
            let result = crate::harness::spvcheck::run_external(&tool, &file, "vulkan1.3");
            let _ = std::fs::remove_file(&file);
            assert!(matches!(result, crate::harness::spvcheck::ExtResult::Pass), "spirv-val: {result:?}");
        }
    }
}
