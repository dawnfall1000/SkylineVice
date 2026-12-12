//! Memory and resource instructions of the RDNA2 (gfx10.3, PS5 "Prospero") ISA: SMEM, MUBUF, MTBUF, MIMG,
//! DS (LDS/GDS), FLAT/GLOBAL/SCRATCH.
//!
//! This module is the *decode and semantic model* half of the memory lowering. It is std-only and does not
//! emit SPIR-V: it turns the raw dwords of one instruction into a typed [`MemInst`] that records exactly
//! which operands the instruction reads and writes (VGPR ranges, SGPR resource quads/octets, immediate
//! offsets, element widths, address component order) so that
//!
//! * [`crate::reflect`] can recover which engine resources a program touches and with what usage, and
//! * the SPIR-V emitter (x1 skeleton) and the CPU reference interpreter (x5) share one description of the
//!   addressing and data-shape rules instead of re-deriving field positions per callsite.
//!
//! Field positions follow the AMD RDNA 2 ISA reference and were cross-checked against the opcode and field
//! tables in `_ref/Darner/.../gfx10` and the KytyPS5 Prospero decoders (reference only, nothing is copied).
//! Disagreements and unverified points are listed in `target/handoff-r31-x3.md` and marked `UNVERIFIED`
//! below. A (encoding, opcode) pair that is not modelled is an error, never a guess.
//!
//! No console word is ever read here: V#/T#/S# contents are not decoded at lowering time (the PC has no
//! console descriptor words; the engine resource arrives through the bind record, see `reflect`).

use std::fmt;

// ------------------------------------------------------------------------------------------------ errors

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemError {
    Truncated(&'static str),
    UnknownOpcode { enc: &'static str, op: u16 },
    /// Encoded form the lowering does not (yet) implement; the string names the exact form.
    Unsupported(String),
    Reserved(&'static str),
}

impl fmt::Display for MemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated(e) => write!(f, "{e}: instruction runs past the end of the code"),
            Self::UnknownOpcode { enc, op } => write!(f, "{enc}: opcode {op:#x} is not modelled"),
            Self::Unsupported(s) => write!(f, "unsupported memory form: {s}"),
            Self::Reserved(s) => write!(f, "reserved encoding: {s}"),
        }
    }
}
impl std::error::Error for MemError {}

fn unsupported<T>(s: impl Into<String>) -> Result<T, MemError> {
    Err(MemError::Unsupported(s.into()))
}

// ---------------------------------------------------------------------------------------------- encodings

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MemEnc {
    Smem,
    Mubuf,
    Mtbuf,
    Mimg,
    Ds,
    Flat,
}

impl MemEnc {
    /// Encoding of the instruction whose first dword is `w0`, if it is one of the memory encodings.
    /// (SMEM `111101`, MUBUF `111000`, MTBUF `111010`, MIMG `111100`, DS `110110`, FLAT `110111`.)
    pub fn of_dword(w0: u32) -> Option<Self> {
        Some(match w0 >> 26 {
            0x3d => Self::Smem,
            0x38 => Self::Mubuf,
            0x3a => Self::Mtbuf,
            0x3c => Self::Mimg,
            0x36 => Self::Ds,
            0x37 => Self::Flat,
            _ => return None,
        })
    }

    /// Dword length of the instruction starting with `w0` (MIMG carries 0..=3 NSA address dwords).
    pub fn dwords(self, w0: u32) -> usize {
        match self {
            Self::Mimg => 2 + ((w0 >> 1) & 3) as usize,
            _ => 2,
        }
    }
}

/// Cache-policy bits. They never change the result on the PC (coherent by construction) but a `glc`
/// bit on an atomic selects "return the pre-op value".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cache {
    pub glc: bool,
    pub slc: bool,
    pub dlc: bool,
}

fn bit(w: u32, n: u32) -> bool {
    (w >> n) & 1 == 1
}

// ------------------------------------------------------------------------------------------------- atomics

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AtomicOp {
    Swap,
    CmpSwap,
    Add,
    Sub,
    CSub,
    SMin,
    UMin,
    SMax,
    UMax,
    And,
    Or,
    Xor,
    Inc,
    Dec,
    FCmpSwap,
    FMin,
    FMax,
}

impl AtomicOp {
    /// MUBUF/FLAT numbering `0x30..=0x40` (32-bit) and `0x50..=0x60` (64-bit, `_x2`).
    fn from_buffer_flat(op: u16) -> Option<(Self, bool)> {
        let (wide, base) = match op {
            0x30..=0x40 => (false, op),
            0x50..=0x60 => (true, op - 0x20),
            _ => return None,
        };
        Some((
            match base {
                0x30 => Self::Swap,
                0x31 => Self::CmpSwap,
                0x32 => Self::Add,
                0x33 => Self::Sub,
                0x34 => Self::CSub,
                0x35 => Self::SMin,
                0x36 => Self::UMin,
                0x37 => Self::SMax,
                0x38 => Self::UMax,
                0x39 => Self::And,
                0x3a => Self::Or,
                0x3b => Self::Xor,
                0x3c => Self::Inc,
                0x3d => Self::Dec,
                0x3e => Self::FCmpSwap,
                0x3f => Self::FMin,
                0x40 => Self::FMax,
                _ => return None,
            },
            wide,
        ))
    }

    fn from_image(op: u16) -> Option<Self> {
        Some(match op {
            0x0f => Self::Swap,
            0x10 => Self::CmpSwap,
            0x11 => Self::Add,
            0x12 => Self::Sub,
            0x14 => Self::SMin,
            0x15 => Self::UMin,
            0x16 => Self::SMax,
            0x17 => Self::UMax,
            0x18 => Self::And,
            0x19 => Self::Or,
            0x1a => Self::Xor,
            0x1b => Self::Inc,
            0x1c => Self::Dec,
            0x1d => Self::FCmpSwap,
            0x1e => Self::FMin,
            0x1f => Self::FMax,
            _ => return None,
        })
    }

    /// Data operand dwords for an atomic of this op (compare-and-swap takes `src` and `cmp`).
    pub fn data_dwords(self, wide: bool) -> u8 {
        let one = if wide { 2 } else { 1 };
        if matches!(self, Self::CmpSwap | Self::FCmpSwap) { 2 * one } else { one }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::FCmpSwap | Self::FMin | Self::FMax)
    }
}

// ------------------------------------------------------------------------------------------------ SMEM

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmemKind {
    /// `s_load_dword*`: base is an SGPR pair holding a 64-bit pointer (engine: a table F buffer address or
    /// a pointer read from another region).
    Load,
    /// `s_buffer_load_dword*`: base is a V# quad.
    BufferLoad,
    /// `s_store`/`s_buffer_store`/`s_scratch_*`/`s_buffer_atomic_*`: writes through the scalar cache.
    Store,
    ScratchLoad,
    ScratchStore,
    BufferAtomic,
    /// `s_memtime`, `s_memrealtime`, `s_dcache_*`, `s_gl1_inv`, `s_atc_probe`, ...: no resource.
    Misc(SmemMisc),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmemMisc {
    MemTime,
    MemRealTime,
    Invalidate,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Smem {
    pub op: u16,
    pub kind: SmemKind,
    pub dwords: u8,
    /// First SGPR of the base: a pair for `Load`, a V# quad for `BufferLoad`.
    pub sbase: u32,
    pub sdata: u32,
    /// Signed 21-bit immediate byte offset.
    pub imm: i32,
    /// `soffset` register (`None` = `null`, field value 125); 7 bits at `[31:25]` of the second dword.
    /// Values `>= 106` name special registers (M0 is 124).
    pub soffset: Option<u32>,
    pub glc: bool,
    pub dlc: bool,
}

impl Smem {
    pub const NULL: u32 = 125;

    fn decode(w: &[u32]) -> Result<Self, MemError> {
        let (w0, w1) = (w[0], w[1]);
        let op = ((w0 >> 18) & 0xff) as u16;
        let (kind, dwords) = match op {
            0x00..=0x04 => (SmemKind::Load, [1, 2, 4, 8, 16][op as usize]),
            0x05..=0x07 => (SmemKind::ScratchLoad, [1, 2, 4][(op - 5) as usize]),
            0x08..=0x0c => (SmemKind::BufferLoad, [1, 2, 4, 8, 16][(op - 8) as usize]),
            0x10..=0x12 => (SmemKind::Store, [1, 2, 4][(op - 0x10) as usize]),
            0x15..=0x17 => (SmemKind::ScratchStore, [1, 2, 4][(op - 0x15) as usize]),
            0x18..=0x1a => (SmemKind::Store, [1, 2, 4][(op - 0x18) as usize]),
            0x1f | 0x20 | 0x21 | 0x28 | 0x29 => (SmemKind::Misc(SmemMisc::Invalidate), 0),
            0x24 => (SmemKind::Misc(SmemMisc::MemTime), 2),
            0x25 => (SmemKind::Misc(SmemMisc::MemRealTime), 2),
            0x26 | 0x27 | 0x2a => (SmemKind::Misc(SmemMisc::Other), 1),
            0x40..=0x6f => (SmemKind::BufferAtomic, 1),
            _ => return Err(MemError::UnknownOpcode { enc: "SMEM", op }),
        };
        let soff = (w1 >> 25) & 0x7f;
        Ok(Self {
            op,
            kind,
            dwords,
            sbase: (w0 & 0x3f) * 2,
            sdata: (w0 >> 6) & 0x7f,
            imm: ((w1 & 0x1f_ffff) as i32) << 11 >> 11,
            soffset: (soff != Self::NULL).then_some(soff),
            glc: bit(w0, 16),
            dlc: bit(w0, 14),
        })
    }

    /// SGPRs of the base operand: pair (pointer) or quad (V#).
    pub fn base_dwords(&self) -> u32 {
        if self.kind == SmemKind::BufferLoad { 4 } else { 2 }
    }
}

// ---------------------------------------------------------------------------------- typed-buffer formats

/// Numeric interpretation of a buffer/image element field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Numeric {
    Unorm,
    Snorm,
    Uscaled,
    Sscaled,
    Uint,
    Sint,
    Float,
}

/// One unified gfx10 buffer format (`MTBUF.format`, 7 bits). `comps` lists `(bit offset, bit width)` of each
/// stored component in memory order X, Y, Z, W.
///
/// UNVERIFIED against the retail dump: the table is the gfx10 unified `BUF_FMT` numbering as published in the
/// AMD RDNA ISA reference; the first MTBUF seen in a menu-path program must be checked against it (witness in
/// the handoff). Only the formats a lowering can unpack exactly are listed; anything else is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufFmt {
    pub code: u8,
    pub numeric: Numeric,
    pub ncomp: u8,
    pub comps: [(u8, u8); 4],
    pub bytes: u8,
}

macro_rules! fmt1 {
    ($code:expr, $num:ident, $n:expr, [$(($o:expr, $w:expr)),*], $bytes:expr) => {{
        let mut c = [(0u8, 0u8); 4];
        let src: &[(u8, u8)] = &[$(($o, $w)),*];
        let mut i = 0;
        while i < src.len() {
            c[i] = src[i];
            i += 1;
        }
        BufFmt { code: $code, numeric: Numeric::$num, ncomp: $n, comps: c, bytes: $bytes }
    }};
}

/// Unified gfx10 buffer formats modelled by the lowering.
pub const BUF_FMTS: &[BufFmt] = &[
    fmt1!(1, Unorm, 1, [(0, 8)], 1),
    fmt1!(2, Snorm, 1, [(0, 8)], 1),
    fmt1!(3, Uscaled, 1, [(0, 8)], 1),
    fmt1!(4, Sscaled, 1, [(0, 8)], 1),
    fmt1!(5, Uint, 1, [(0, 8)], 1),
    fmt1!(6, Sint, 1, [(0, 8)], 1),
    fmt1!(7, Unorm, 1, [(0, 16)], 2),
    fmt1!(8, Snorm, 1, [(0, 16)], 2),
    fmt1!(9, Uscaled, 1, [(0, 16)], 2),
    fmt1!(10, Sscaled, 1, [(0, 16)], 2),
    fmt1!(11, Uint, 1, [(0, 16)], 2),
    fmt1!(12, Sint, 1, [(0, 16)], 2),
    fmt1!(13, Float, 1, [(0, 16)], 2),
    fmt1!(14, Unorm, 2, [(0, 8), (8, 8)], 2),
    fmt1!(15, Snorm, 2, [(0, 8), (8, 8)], 2),
    fmt1!(16, Uscaled, 2, [(0, 8), (8, 8)], 2),
    fmt1!(17, Sscaled, 2, [(0, 8), (8, 8)], 2),
    fmt1!(18, Uint, 2, [(0, 8), (8, 8)], 2),
    fmt1!(19, Sint, 2, [(0, 8), (8, 8)], 2),
    fmt1!(20, Uint, 1, [(0, 32)], 4),
    fmt1!(21, Sint, 1, [(0, 32)], 4),
    fmt1!(22, Float, 1, [(0, 32)], 4),
    fmt1!(23, Unorm, 2, [(0, 16), (16, 16)], 4),
    fmt1!(24, Snorm, 2, [(0, 16), (16, 16)], 4),
    fmt1!(25, Uscaled, 2, [(0, 16), (16, 16)], 4),
    fmt1!(26, Sscaled, 2, [(0, 16), (16, 16)], 4),
    fmt1!(27, Uint, 2, [(0, 16), (16, 16)], 4),
    fmt1!(28, Sint, 2, [(0, 16), (16, 16)], 4),
    fmt1!(29, Float, 2, [(0, 16), (16, 16)], 4),
    // 50 = BUF_FMT_10_10_10_2_UNORM: X/Y/Z 10 bits at 0/10/20, W 2 bits at 30 (the packed A2B10G10R10 word).
    // Retail witness: tbuffer_load_format_xyz e9921000 (rope_standard VS 2543/2545/2562/2564 at 0xb8). KytyPS5
    // `gpu_defs.h` numbers 44..49 as 2_10_10_10 and 50..55 as 10_10_10_2 (agrees). Only 50 is listed: the bit
    // order of the 2_10_10_10 family (44..49) is not established from the dump and stays refused.
    fmt1!(50, Unorm, 4, [(0, 10), (10, 10), (20, 10), (30, 2)], 4),
    fmt1!(56, Unorm, 4, [(0, 8), (8, 8), (16, 8), (24, 8)], 4),
    fmt1!(57, Snorm, 4, [(0, 8), (8, 8), (16, 8), (24, 8)], 4),
    fmt1!(58, Uscaled, 4, [(0, 8), (8, 8), (16, 8), (24, 8)], 4),
    fmt1!(59, Sscaled, 4, [(0, 8), (8, 8), (16, 8), (24, 8)], 4),
    fmt1!(60, Uint, 4, [(0, 8), (8, 8), (16, 8), (24, 8)], 4),
    fmt1!(61, Sint, 4, [(0, 8), (8, 8), (16, 8), (24, 8)], 4),
    fmt1!(62, Uint, 2, [(0, 32), (32, 32)], 8),
    fmt1!(63, Sint, 2, [(0, 32), (32, 32)], 8),
    fmt1!(64, Float, 2, [(0, 32), (32, 32)], 8),
    fmt1!(65, Unorm, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(66, Snorm, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(67, Uscaled, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(68, Sscaled, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(69, Uint, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(70, Sint, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(71, Float, 4, [(0, 16), (16, 16), (32, 16), (48, 16)], 8),
    fmt1!(72, Uint, 3, [(0, 32), (32, 32), (64, 32)], 12),
    fmt1!(73, Sint, 3, [(0, 32), (32, 32), (64, 32)], 12),
    fmt1!(74, Float, 3, [(0, 32), (32, 32), (64, 32)], 12),
    fmt1!(75, Uint, 4, [(0, 32), (32, 32), (64, 32), (96, 32)], 16),
    fmt1!(76, Sint, 4, [(0, 32), (32, 32), (64, 32), (96, 32)], 16),
    fmt1!(77, Float, 4, [(0, 32), (32, 32), (64, 32), (96, 32)], 16),
];

impl BufFmt {
    pub fn lookup(code: u8) -> Option<&'static BufFmt> {
        BUF_FMTS.iter().find(|f| f.code == code)
    }
}

// --------------------------------------------------------------------------------------------- buffers

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum D16 {
    No,
    Lo,
    Hi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferData {
    /// Untyped scalar element: byte/short (sign-extended when `signed`) or 1..=4 dwords.
    Byte { signed: bool, d16: D16 },
    Short { signed: bool, d16: D16 },
    Dwords(u8),
    /// `buffer_*_format_*`: element format comes from the V# (the engine view format: a texel-buffer
    /// binding in the native stack, see `startup_texel_views`).
    Format { comps: u8, d16: bool, hi_single: bool },
    /// `tbuffer_*`: the numeric/data format is in the instruction.
    TFormat { comps: u8, d16: bool, format: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferKind {
    Load,
    Store,
    Atomic { op: AtomicOp, wide: bool },
    /// `buffer_gl0_inv`/`buffer_gl1_inv`: cache maintenance, no data, nothing to lower.
    Invalidate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffer {
    pub op: u16,
    pub kind: BufferKind,
    pub data: BufferData,
    pub offset: u32,
    pub offen: bool,
    pub idxen: bool,
    pub lds: bool,
    pub tfe: bool,
    pub cache: Cache,
    pub vaddr: u32,
    pub vdata: u32,
    /// First SGPR of the V# quad (`srsrc * 4`).
    pub srsrc: u32,
    /// Raw 8-bit `soffset` field (SGPR 0..=105, 124 M0, 125 null, 128..=192 inline constant).
    pub soffset: u32,
}

impl Buffer {
    fn decode(enc: MemEnc, w: &[u32]) -> Result<Self, MemError> {
        let (w0, w1) = (w[0], w[1]);
        let mtbuf = enc == MemEnc::Mtbuf;
        let op = if mtbuf {
            // UNVERIFIED (LLVM gfx10 MTBUF): op[3] is bit 21 of the second dword, op[2:0] are [18:16].
            (((w0 >> 16) & 7) | (((w1 >> 21) & 1) << 3)) as u16
        } else {
            ((w0 >> 18) & 0xff) as u16
        };
        let (kind, data) = if mtbuf {
            let comps = [1, 2, 3, 4][(op & 3) as usize];
            let store = (op & 4) != 0;
            let d16 = op >= 8;
            let format = ((w0 >> 19) & 0x7f) as u8;
            (
                if store { BufferKind::Store } else { BufferKind::Load },
                BufferData::TFormat { comps, d16, format },
            )
        } else {
            Self::decode_mubuf_op(op)?
        };
        Ok(Self {
            op,
            kind,
            data,
            offset: w0 & 0xfff,
            offen: bit(w0, 12),
            idxen: bit(w0, 13),
            lds: !mtbuf && bit(w0, 16),
            tfe: bit(w1, 23),
            cache: Cache { glc: bit(w0, 14), dlc: bit(w0, 15), slc: bit(w1, 22) },
            vaddr: w1 & 0xff,
            vdata: (w1 >> 8) & 0xff,
            srsrc: ((w1 >> 16) & 0x1f) * 4,
            soffset: (w1 >> 24) & 0xff,
        })
    }

    fn decode_mubuf_op(op: u16) -> Result<(BufferKind, BufferData), MemError> {
        use BufferData as D;
        use BufferKind as K;
        Ok(match op {
            0x00..=0x03 => (K::Load, D::Format { comps: (op + 1) as u8, d16: false, hi_single: false }),
            0x04..=0x07 => (K::Store, D::Format { comps: (op - 3) as u8, d16: false, hi_single: false }),
            0x08 => (K::Load, D::Byte { signed: false, d16: D16::No }),
            0x09 => (K::Load, D::Byte { signed: true, d16: D16::No }),
            0x0a => (K::Load, D::Short { signed: false, d16: D16::No }),
            0x0b => (K::Load, D::Short { signed: true, d16: D16::No }),
            0x0c => (K::Load, D::Dwords(1)),
            0x0d => (K::Load, D::Dwords(2)),
            0x0e => (K::Load, D::Dwords(4)),
            0x0f => (K::Load, D::Dwords(3)),
            0x18 => (K::Store, D::Byte { signed: false, d16: D16::No }),
            0x19 => (K::Store, D::Byte { signed: false, d16: D16::Hi }),
            0x1a => (K::Store, D::Short { signed: false, d16: D16::No }),
            0x1b => (K::Store, D::Short { signed: false, d16: D16::Hi }),
            0x1c => (K::Store, D::Dwords(1)),
            0x1d => (K::Store, D::Dwords(2)),
            0x1e => (K::Store, D::Dwords(4)),
            0x1f => (K::Store, D::Dwords(3)),
            0x20 => (K::Load, D::Byte { signed: false, d16: D16::Lo }),
            0x21 => (K::Load, D::Byte { signed: false, d16: D16::Hi }),
            0x22 => (K::Load, D::Byte { signed: true, d16: D16::Lo }),
            0x23 => (K::Load, D::Byte { signed: true, d16: D16::Hi }),
            0x24 => (K::Load, D::Short { signed: false, d16: D16::Lo }),
            0x25 => (K::Load, D::Short { signed: false, d16: D16::Hi }),
            0x26 => (K::Load, D::Format { comps: 1, d16: true, hi_single: true }),
            0x27 => (K::Store, D::Format { comps: 1, d16: true, hi_single: true }),
            0x30..=0x40 | 0x50..=0x60 => {
                let (a, wide) = AtomicOp::from_buffer_flat(op).ok_or(MemError::UnknownOpcode { enc: "MUBUF", op })?;
                (K::Atomic { op: a, wide }, D::Dwords(a.data_dwords(wide)))
            }
            0x71 | 0x72 => (K::Invalidate, D::Dwords(0)),
            0x80..=0x83 => (K::Load, D::Format { comps: (op - 0x7f) as u8, d16: true, hi_single: false }),
            0x84..=0x87 => (K::Store, D::Format { comps: (op - 0x83) as u8, d16: true, hi_single: false }),
            _ => return Err(MemError::UnknownOpcode { enc: "MUBUF", op }),
        })
    }

    /// Data VGPRs read (store/atomic source) or written (load/atomic return), including the TFE status dword.
    pub fn data_dwords(&self) -> u32 {
        let base = match self.data {
            BufferData::Byte { .. } | BufferData::Short { .. } => 1,
            BufferData::Dwords(n) => u32::from(n),
            BufferData::Format { comps, d16, .. } | BufferData::TFormat { comps, d16, .. } => {
                if d16 { u32::from(comps).div_ceil(2) } else { u32::from(comps) }
            }
        };
        base + u32::from(self.tfe)
    }

    /// Address VGPRs: `[index][offset]` in that order (index first when both are enabled).
    pub fn addr_dwords(&self) -> u32 {
        u32::from(self.offen) + u32::from(self.idxen)
    }

    /// Whether this typed or untyped buffer access reads memory.
    pub fn reads(&self) -> bool {
        matches!(self.kind, BufferKind::Load | BufferKind::Atomic { .. })
    }
    pub fn writes(&self) -> bool {
        matches!(self.kind, BufferKind::Store | BufferKind::Atomic { .. })
    }
    /// Bytes touched by one lane (for the range check), `None` for invalidates.
    pub fn access_bytes(&self) -> Option<u32> {
        Some(match self.data {
            BufferData::Byte { .. } => 1,
            BufferData::Short { .. } => 2,
            BufferData::Dwords(0) => return None,
            BufferData::Dwords(n) => 4 * u32::from(n),
            BufferData::Format { .. } => return None, // element size comes from the V# format
            BufferData::TFormat { format, .. } => u32::from(BufFmt::lookup(format)?.bytes),
        })
    }
}

/// `OOB_SELECT` (V# word 3, bits 29:28) range semantics, kept here so the emitter and the interpreter share
/// one definition. Returns `true` when the access is out of range and must read zero / drop the store.
///
/// * 0: structured — `index >= num_records` or (when `stride != 0`) `offset >= stride`
/// * 1: raw with stride — `index * stride + offset >= num_records * stride`... expressed as `index >= num_records`
/// * 2: raw — `offset >= num_records`
/// * 3: strided raw — `offset + size > num_records`
///
/// UNVERIFIED for OOB_SELECT 1: the dump's V# producers are replaced by the engine view, so on the PC
/// `num_records`/`stride` come from the bound range and `oob_select` from the lowered mode (witness in the
/// handoff). `size` is the access size in bytes.
pub fn buffer_oob(oob_select: u8, stride: u32, num_records: u32, index: u32, offset: u32, size: u32) -> bool {
    match oob_select & 3 {
        0 => index >= num_records || (stride != 0 && offset >= stride),
        1 => index >= num_records,
        2 => offset >= num_records,
        _ => u64::from(offset) + u64::from(size) > u64::from(num_records),
    }
}

// ------------------------------------------------------------------------------------------------ images

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ImageDim {
    D1,
    D2,
    D3,
    Cube,
    D1Array,
    D2Array,
    Msaa2D,
    Msaa2DArray,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpvDim {
    D1,
    D2,
    D3,
    Cube,
}

impl ImageDim {
    pub fn from_field(v: u32) -> Self {
        match v & 7 {
            0 => Self::D1,
            1 => Self::D2,
            2 => Self::D3,
            3 => Self::Cube,
            4 => Self::D1Array,
            5 => Self::D2Array,
            6 => Self::Msaa2D,
            _ => Self::Msaa2DArray,
        }
    }
    /// Address coordinate dwords (x, y, z/slice/face/fragment).
    pub fn coords(self) -> u8 {
        match self {
            Self::D1 => 1,
            Self::D2 | Self::D1Array => 2,
            Self::D3 | Self::Cube | Self::D2Array | Self::Msaa2D => 3,
            Self::Msaa2DArray => 4,
        }
    }
    /// Plain derivative components per axis. Cubes need a separate face-plane
    /// transform for explicit Grad and cannot use implicit arm-entry gradients.
    pub fn grads(self) -> Option<u8> {
        match self {
            Self::D1 | Self::D1Array => Some(1),
            Self::D2 | Self::D2Array => Some(2),
            Self::D3 => Some(3),
            Self::Cube | Self::Msaa2D | Self::Msaa2DArray => None,
        }
    }
    pub fn is_array(self) -> bool {
        matches!(self, Self::D1Array | Self::D2Array | Self::Msaa2DArray)
    }
    pub fn is_msaa(self) -> bool {
        matches!(self, Self::Msaa2D | Self::Msaa2DArray)
    }
    /// `(SPIR-V Dim, arrayed, multisampled)`. Cube stays a cube view for sampling; storage access to a cube
    /// goes through a 2D-array view (the emitter converts face/slice).
    pub fn spv(self) -> (SpvDim, bool, bool) {
        match self {
            Self::D1 => (SpvDim::D1, false, false),
            Self::D2 => (SpvDim::D2, false, false),
            Self::D3 => (SpvDim::D3, false, false),
            Self::Cube => (SpvDim::Cube, false, false),
            Self::D1Array => (SpvDim::D1, true, false),
            Self::D2Array => (SpvDim::D2, true, false),
            Self::Msaa2D => (SpvDim::D2, false, true),
            Self::Msaa2DArray => (SpvDim::D2, true, true),
        }
    }
}

/// Modifier set of a `image_sample*` / `image_gather4*` mnemonic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SampleMods {
    /// `_c`: depth compare against the S# compare function.
    pub compare: bool,
    /// `_o`: packed texel offsets dword.
    pub offset: bool,
    /// `_cl`: LOD clamp dword.
    pub clamp: bool,
    /// `_l`: explicit LOD dword.
    pub lod: bool,
    /// `_lz`: LOD zero.
    pub lz: bool,
    /// `_b`: LOD bias dword.
    pub bias: bool,
    pub deriv: Deriv,
    /// `_g16`: 16-bit derivatives packed two per dword.
    pub g16: bool,
    /// `_a` (opcode | 0x80 on the plain/`cl`/`b`/`b_cl` x `c` x `o` sample and gather bases): "adjust". Measured on
    /// RDNA2 hardware (external/AnyPS5/docs/dev/debt/shader.md) to change only how dword 3 of the S# is read, not
    /// the address or the data layout; lowered like the base op. UNVERIFIED for the PS5 gfx1013 part.
    pub adjust: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Deriv {
    #[default]
    None,
    /// Explicit derivatives (`_d`).
    D,
    /// Constant-derivative (`_cd`, per-quad derivative of the coordinates).
    Cd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Load { mip: bool, pck: Option<bool> },
    Store { mip: bool, pck: bool },
    MsaaLoad,
    ResInfo,
    GetLod,
    Sample(SampleMods),
    Gather4(SampleMods),
    Atomic(AtomicOp),
    /// `image_bvh_intersect_ray` / `image_bvh64_intersect_ray`: ray tracing is replaced at the producer.
    Bvh { wide: bool },
}

/// One component of the image address VGPR list, in dword order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrComp {
    Offsets,
    Bias,
    Compare,
    /// Derivative of the coordinate axis `n` with respect to the horizontal screen axis.
    DerivDx(u8),
    /// ... with respect to the vertical screen axis.
    DerivDy(u8),
    Coord(u8),
    Lod,
    Clamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    pub op: u16,
    pub kind: ImageKind,
    pub dim: ImageDim,
    pub dmask: u8,
    /// Unnormalised coordinates (`unorm` bit): maps to a Vulkan sampler with `unnormalizedCoordinates`.
    pub unorm: bool,
    pub cache: Cache,
    pub r128: bool,
    pub tfe: bool,
    pub lwe: bool,
    pub a16: bool,
    pub d16: bool,
    /// Extra NSA dwords (0 = contiguous address VGPRs starting at `vaddr0`).
    pub nsa: u8,
    pub vaddr0: u32,
    /// NSA address bytes from the extra dwords: address `i >= 1` is byte `(i - 1) % 4` of `extra[(i - 1) / 4]`.
    pub extra: [u32; 3],
    pub vdata: u32,
    /// First SGPR of the T# (8 dwords, or 4 with `r128` for a V#-style buffer image).
    pub srsrc: u32,
    /// First SGPR of the S# quad for sampling instructions.
    pub ssamp: Option<u32>,
}

impl Image {
    fn decode(w: &[u32]) -> Result<Self, MemError> {
        let (w0, w1) = (w[0], w[1]);
        let op = (((w0 >> 18) & 0x7f) | ((w0 & 1) << 7)) as u16;
        let kind = Self::decode_op(op)?;
        let nsa = ((w0 >> 1) & 3) as u8;
        let mut extra = [0u32; 3];
        for (k, e) in extra.iter_mut().enumerate().take(nsa as usize) {
            *e = w[2 + k];
        }
        let sampled = matches!(kind, ImageKind::Sample(_) | ImageKind::Gather4(_) | ImageKind::GetLod);
        Ok(Self {
            op,
            kind,
            dim: ImageDim::from_field(w0 >> 3),
            dmask: ((w0 >> 8) & 0xf) as u8,
            unorm: bit(w0, 12),
            cache: Cache { glc: bit(w0, 13), dlc: bit(w0, 7), slc: bit(w0, 25) },
            r128: bit(w0, 15),
            tfe: bit(w0, 16),
            lwe: bit(w0, 17),
            a16: bit(w1, 30),
            d16: bit(w1, 31),
            nsa,
            vaddr0: w1 & 0xff,
            extra,
            vdata: (w1 >> 8) & 0xff,
            srsrc: ((w1 >> 16) & 0x1f) * 4,
            ssamp: sampled.then(|| ((w1 >> 21) & 0x1f) * 4),
        })
    }

    fn decode_op(op: u16) -> Result<ImageKind, MemError> {
        use ImageKind as K;
        Ok(match op {
            0x00 => K::Load { mip: false, pck: None },
            0x01 => K::Load { mip: true, pck: None },
            0x02 => K::Load { mip: false, pck: Some(false) },
            0x03 => K::Load { mip: false, pck: Some(true) },
            0x04 => K::Load { mip: true, pck: Some(false) },
            0x05 => K::Load { mip: true, pck: Some(true) },
            0x08 => K::Store { mip: false, pck: false },
            0x09 => K::Store { mip: true, pck: false },
            0x0a => K::Store { mip: false, pck: true },
            0x0b => K::Store { mip: true, pck: true },
            0x0e => K::ResInfo,
            0x0f..=0x1f => K::Atomic(AtomicOp::from_image(op).ok_or(MemError::UnknownOpcode { enc: "MIMG", op })?),
            0x20..=0x3f => K::Sample(Self::sample_mods(op, false)?),
            0x40..=0x5f => K::Gather4(Self::sample_mods(op, true)?),
            0x60 => K::GetLod,
            0x68..=0x6f => {
                let mut m = SampleMods { deriv: Deriv::Cd, ..Default::default() };
                m.clamp = op & 1 != 0;
                m.compare = op & 2 != 0;
                m.offset = op & 4 != 0;
                K::Sample(m)
            }
            0x80 => K::MsaaLoad,
            0xa0..=0xdf if matches!(op & 7, 0 | 1 | 5 | 6) => {
                let base = op & 0x7f;
                let gather = base >= 0x40;
                let mut m = Self::sample_mods(base, gather)?;
                m.adjust = true;
                if gather { K::Gather4(m) } else { K::Sample(m) }
            }
            0xa2 | 0xa3 | 0xaa | 0xab | 0xb2 | 0xb3 | 0xba | 0xbb => {
                let mut m = Self::sample_mods(op - 0x80, false)?;
                m.g16 = true;
                K::Sample(m)
            }
            0xe6 => K::Bvh { wide: false },
            0xe7 => K::Bvh { wide: true },
            _ => return Err(MemError::UnknownOpcode { enc: "MIMG", op }),
        })
    }

    /// Opcode group `0x20..=0x3f` (sample) and `0x40..=0x5f` (gather4): low three bits select the
    /// lod/bias/derivative form, bit 3 is `_c` and bit 4 is `_o`.
    fn sample_mods(op: u16, gather: bool) -> Result<SampleMods, MemError> {
        let base = op & 7;
        let mut m = SampleMods { compare: op & 8 != 0, offset: op & 16 != 0, ..Default::default() };
        match base {
            0 => {}
            1 => m.clamp = true,
            2 | 3 if !gather => {
                m.deriv = Deriv::D;
                m.clamp = base == 3;
            }
            4 => m.lod = true,
            5 => m.bias = true,
            6 => {
                m.bias = true;
                m.clamp = true;
            }
            7 => m.lz = true,
            _ => return Err(MemError::UnknownOpcode { enc: "MIMG", op }),
        }
        Ok(m)
    }

    pub fn sample_mods_of(&self) -> Option<SampleMods> {
        match self.kind {
            ImageKind::Sample(m) | ImageKind::Gather4(m) => Some(m),
            _ => None,
        }
    }

    /// The address components in VGPR order. Refuses 16-bit address packing (`a16`/`g16`) and cube
    /// derivatives: both change the dword count and are not verified against a dump program.
    pub fn addr_layout(&self) -> Result<Vec<AddrComp>, MemError> {
        use AddrComp as A;
        let n = self.dim.coords();
        let coords = |v: &mut Vec<AddrComp>| v.extend((0..n).map(A::Coord));
        let mut v = Vec::new();
        match self.kind {
            ImageKind::Load { mip, .. } => {
                coords(&mut v);
                if mip {
                    v.push(A::Lod);
                }
            }
            ImageKind::Store { mip, .. } => {
                coords(&mut v);
                if mip {
                    v.push(A::Lod);
                }
            }
            ImageKind::MsaaLoad => {
                if !self.dim.is_msaa() {
                    return Err(MemError::Reserved("image_msaa_load on a non-multisampled dimension"));
                }
                coords(&mut v);
            }
            ImageKind::ResInfo => v.push(A::Lod),
            ImageKind::GetLod => coords(&mut v),
            ImageKind::Atomic(_) => coords(&mut v),
            ImageKind::Bvh { .. } => return unsupported("image_bvh_intersect_ray address layout (replaced at the producer)"),
            ImageKind::Sample(m) | ImageKind::Gather4(m) => {
                if self.a16 {
                    return unsupported("16-bit packed image addresses (a16)");
                }
                if m.g16 {
                    return unsupported("16-bit packed derivatives (_g16)");
                }
                if self.dim.is_msaa() {
                    return Err(MemError::Reserved("sampling a multisampled dimension"));
                }
                if m.offset {
                    v.push(A::Offsets);
                }
                if m.bias {
                    v.push(A::Bias);
                }
                if m.compare {
                    v.push(A::Compare);
                }
                if m.deriv != Deriv::None {
                    // PS3339 2A48 and 3270 carry two face-plane derivatives per
                    // screen axis. The face selector has no derivative operand.
                    let g = if self.dim == ImageDim::Cube && m.deriv == Deriv::D && matches!(self.kind, ImageKind::Sample(_)) {
                        2
                    } else {
                        self.dim.grads().ok_or_else(|| MemError::Unsupported(format!("derivatives on {:?}", self.dim)))?
                    };
                    v.extend((0..g).map(A::DerivDx));
                    v.extend((0..g).map(A::DerivDy));
                }
                coords(&mut v);
                if m.lod {
                    v.push(A::Lod);
                }
                if m.clamp {
                    v.push(A::Clamp);
                }
            }
        }
        Ok(v)
    }

    /// VGPR holding address dword `i` (contiguous run from `vaddr0`, or one register per component with NSA).
    pub fn addr_vgpr(&self, i: usize) -> u32 {
        if self.nsa == 0 || i == 0 {
            return self.vaddr0 + if self.nsa == 0 { i as u32 } else { 0 };
        }
        let k = i - 1;
        (self.extra[(k / 4).min(2)] >> (8 * (k % 4))) & 0xff
    }

    /// Result components (not dwords): 4 for a gather, the atomic data dwords, else `popcount(dmask)`.
    pub fn result_components(&self) -> u32 {
        match self.kind {
            ImageKind::Gather4(_) | ImageKind::Bvh { .. } => 4,
            ImageKind::Atomic(a) => u32::from(a.data_dwords(self.dmask & 3 == 3)),
            _ => self.dmask.count_ones().max(1),
        }
    }

    /// Result dwords written to `vdata` (before the TFE/LWE status dword).
    pub fn result_dwords(&self) -> u32 {
        let comps = match self.kind {
            ImageKind::Gather4(_) => 4,
            ImageKind::Atomic(a) => u32::from(a.data_dwords(self.dmask & 3 == 3)),
            ImageKind::Bvh { .. } => 4,
            _ => self.dmask.count_ones().max(1),
        };
        let comps = if self.d16 { comps.div_ceil(2) } else { comps };
        comps + u32::from(self.tfe || self.lwe)
    }

    /// Source data dwords of a store/atomic.
    pub fn data_dwords(&self) -> u32 {
        match self.kind {
            ImageKind::Store { .. } => {
                let c = self.dmask.count_ones();
                if self.d16 { c.div_ceil(2) } else { c }
            }
            ImageKind::Atomic(a) => u32::from(a.data_dwords(self.dmask & 3 == 3)),
            _ => 0,
        }
    }

    pub fn reads_texels(&self) -> bool {
        !matches!(self.kind, ImageKind::Store { .. } | ImageKind::ResInfo | ImageKind::Bvh { .. })
    }
    pub fn writes_texels(&self) -> bool {
        matches!(self.kind, ImageKind::Store { .. } | ImageKind::Atomic(_))
    }
    pub fn is_sampling(&self) -> bool {
        matches!(self.kind, ImageKind::Sample(_) | ImageKind::Gather4(_) | ImageKind::GetLod)
    }
    /// The gather component selected by `dmask` (`R,G,B,A` = bit 0..3): the lowest set bit.
    pub fn gather_component(&self) -> u32 {
        self.dmask.trailing_zeros().min(3)
    }
}

// ------------------------------------------------------------------------------------------------- DS/LDS

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsKind {
    Read,
    /// `ds_read2*`: two elements at `offset0`/`offset1` (scaled by element size, or by 64 elements for `st64`).
    Read2 { st64: bool },
    Write,
    Write2 { st64: bool },
    /// RMW with a data operand; `ret` = `_rtn`. `src2` forms take the second data operand from LDS and are refused.
    Atomic { op: DsAtomic, ret: bool },
    CmpSt { ret: bool, float: bool },
    /// `ds_swizzle_b32` (offset field is the pattern), `ds_permute_b32`, `ds_bpermute_b32`: cross-lane, lowered
    /// by the wave module with 32-lane subgroup operations.
    Swizzle,
    Permute,
    BPermute,
    /// `ds_{read,write}_addtid_b32`: address = `offset + lane_id * 4`, no address VGPR.
    AddTid { write: bool },
    /// GWS, append/consume/ordered count, nop: global-wave-sync features. Refused.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DsAtomic {
    Add,
    Sub,
    RSub,
    Inc,
    Dec,
    IMin,
    IMax,
    UMin,
    UMax,
    FMin,
    FMax,
    FAdd,
    And,
    Or,
    Xor,
    MskOr,
    WrXchg,
}

/// LDS element shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsElem {
    U8,
    I8,
    U16,
    I16,
    /// 32-bit element.
    B32,
    /// 64-bit element (a VGPR pair).
    B64,
    /// 96-/128-bit contiguous element.
    B96,
    B128,
    /// d16 forms keep the other half of the destination.
    D16 { elem: &'static str, hi: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ds {
    pub op: u16,
    pub kind: DsKind,
    pub elem: DsElem,
    pub offset0: u32,
    pub offset1: u32,
    pub gds: bool,
    pub addr: u32,
    pub data0: u32,
    pub data1: u32,
    pub vdst: u32,
    /// `src2` forms (`ds_*_src2_*`) read their second operand from LDS.
    pub src2: bool,
}

impl Ds {
    fn decode(w: &[u32]) -> Result<Self, MemError> {
        let (w0, w1) = (w[0], w[1]);
        let op = ((w0 >> 18) & 0xff) as u16;
        let (kind, elem, src2) = Self::classify(op)?;
        Ok(Self {
            op,
            kind,
            elem,
            offset0: w0 & 0xff,
            offset1: (w0 >> 8) & 0xff,
            gds: bit(w0, 17),
            addr: w1 & 0xff,
            data0: (w1 >> 8) & 0xff,
            data1: (w1 >> 16) & 0xff,
            vdst: (w1 >> 24) & 0xff,
            src2,
        })
    }

    fn classify(op: u16) -> Result<(DsKind, DsElem, bool), MemError> {
        use DsAtomic as A;
        use DsElem as E;
        use DsKind as K;
        let at = |a, ret| K::Atomic { op: a, ret };
        // 32-bit RMW group: 0x00..=0x0c (no return), 0x20..=0x2c (return), same ordering.
        let rmw32 = |n: u16| -> Option<A> {
            Some(match n {
                0 => A::Add,
                1 => A::Sub,
                2 => A::RSub,
                3 => A::Inc,
                4 => A::Dec,
                5 => A::IMin,
                6 => A::IMax,
                7 => A::UMin,
                8 => A::UMax,
                9 => A::And,
                10 => A::Or,
                11 => A::Xor,
                12 => A::MskOr,
                _ => return None,
            })
        };
        Ok(match op {
            0x00..=0x0c => (at(rmw32(op).unwrap(), false), E::B32, false),
            0x20..=0x2c => (at(rmw32(op - 0x20).unwrap(), true), E::B32, false),
            0x0d => (K::Write, E::B32, false),
            0x0e => (K::Write2 { st64: false }, E::B32, false),
            0x0f => (K::Write2 { st64: true }, E::B32, false),
            0x10 => (K::CmpSt { ret: false, float: false }, E::B32, false),
            0x11 => (K::CmpSt { ret: false, float: true }, E::B32, false),
            0x12 => (at(A::FMin, false), E::B32, false),
            0x13 => (at(A::FMax, false), E::B32, false),
            0x15 => (at(A::FAdd, false), E::B32, false),
            0x1e => (K::Write, E::U8, false),
            0x1f => (K::Write, E::U16, false),
            0x2d => (at(A::WrXchg, true), E::B32, false),
            0x30 => (K::CmpSt { ret: true, float: false }, E::B32, false),
            0x31 => (K::CmpSt { ret: true, float: true }, E::B32, false),
            0x32 => (at(A::FMin, true), E::B32, false),
            0x33 => (at(A::FMax, true), E::B32, false),
            0x35 => (K::Swizzle, E::B32, false),
            0x36 => (K::Read, E::B32, false),
            0x37 => (K::Read2 { st64: false }, E::B32, false),
            0x38 => (K::Read2 { st64: true }, E::B32, false),
            0x39 => (K::Read, E::I8, false),
            0x3a => (K::Read, E::U8, false),
            0x3b => (K::Read, E::I16, false),
            0x3c => (K::Read, E::U16, false),
            0x55 => (at(A::FAdd, true), E::B32, false),
            0x4d => (K::Write, E::B64, false),
            0x4e => (K::Write2 { st64: false }, E::B64, false),
            0x4f => (K::Write2 { st64: true }, E::B64, false),
            0x76 => (K::Read, E::B64, false),
            0x77 => (K::Read2 { st64: false }, E::B64, false),
            0x78 => (K::Read2 { st64: true }, E::B64, false),
            0xa0 => (K::Write, E::D16 { elem: "b8", hi: true }, false),
            0xa1 => (K::Write, E::D16 { elem: "b16", hi: true }, false),
            0xa2 => (K::Read, E::D16 { elem: "u8", hi: false }, false),
            0xa3 => (K::Read, E::D16 { elem: "u8", hi: true }, false),
            0xa4 => (K::Read, E::D16 { elem: "i8", hi: false }, false),
            0xa5 => (K::Read, E::D16 { elem: "i8", hi: true }, false),
            0xa6 => (K::Read, E::D16 { elem: "u16", hi: false }, false),
            0xa7 => (K::Read, E::D16 { elem: "u16", hi: true }, false),
            0xb0 => (K::AddTid { write: true }, E::B32, false),
            0xb1 => (K::AddTid { write: false }, E::B32, false),
            0xb2 => (K::Permute, E::B32, false),
            0xb3 => (K::BPermute, E::B32, false),
            0xde => (K::Write, E::B96, false),
            0xdf => (K::Write, E::B128, false),
            0xfe => (K::Read, E::B96, false),
            0xff => (K::Read, E::B128, false),
            // 64-bit RMW and src2 families, GWS, append/consume, nop.
            0x14 | 0x18..=0x1d | 0x3d..=0x3f | 0x40..=0x75 | 0x79..=0x7f | 0x80..=0x9f | 0xc0..=0xdd => {
                (K::Other, E::B32, (0x80..=0x9f).contains(&op) || (0xc0..=0xdd).contains(&op))
            }
            _ => return Err(MemError::UnknownOpcode { enc: "DS", op }),
        })
    }

    /// Whether this form is lowered by the memory module (everything except [`DsKind::Other`] and `src2`
    /// forms, and except cross-lane forms which `wave.rs` owns).
    pub fn is_plain_lds(&self) -> bool {
        !self.src2
            && !self.gds
            && matches!(
                self.kind,
                DsKind::Read
                    | DsKind::Read2 { .. }
                    | DsKind::Write
                    | DsKind::Write2 { .. }
                    | DsKind::Atomic { .. }
                    | DsKind::CmpSt { .. }
                    | DsKind::AddTid { .. }
            )
    }

    pub fn is_cross_lane(&self) -> bool {
        matches!(self.kind, DsKind::Swizzle | DsKind::Permute | DsKind::BPermute)
    }

    /// Byte size of one element, or `None` for d16/cross-lane forms where it is derived elsewhere.
    pub fn elem_bytes(&self) -> Option<u32> {
        Some(match self.elem {
            DsElem::U8 | DsElem::I8 => 1,
            DsElem::U16 | DsElem::I16 => 2,
            DsElem::B32 => 4,
            DsElem::B64 => 8,
            DsElem::B96 => 12,
            DsElem::B128 => 16,
            DsElem::D16 { .. } => return None,
        })
    }

    /// Byte address(es) of the access for lane address `a`: one entry, or two for `read2`/`write2`. The
    /// `offset` of single-element forms is the 16-bit concatenation `offset1:offset0`.
    pub fn lds_byte_addrs(&self, a: u32, lane: u32) -> Option<[Option<u32>; 2]> {
        let eb = self.elem_bytes()?;
        Some(match self.kind {
            DsKind::Read2 { st64 } | DsKind::Write2 { st64 } => {
                let scale = eb * if st64 { 64 } else { 1 };
                [Some(a.wrapping_add(self.offset0 * scale)), Some(a.wrapping_add(self.offset1 * scale))]
            }
            DsKind::AddTid { .. } => [Some(((self.offset1 << 8) | self.offset0).wrapping_add(lane * 4)), None],
            _ => [Some(a.wrapping_add((self.offset1 << 8) | self.offset0)), None],
        })
    }
}

// ----------------------------------------------------------------------------------------- FLAT/GLOBAL/SCRATCH

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatSeg {
    Flat,
    Scratch,
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatKind {
    Load,
    Store,
    Atomic { op: AtomicOp, wide: bool },
    /// `global_load_dword_addtid` / `global_store_dword_addtid`: address = base + lane_id * 4.
    AddTid { store: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flat {
    pub op: u16,
    pub seg: FlatSeg,
    pub kind: FlatKind,
    pub data: BufferData,
    pub offset: i32,
    pub lds: bool,
    pub cache: Cache,
    pub vaddr: u32,
    pub vdata: u32,
    /// SGPR base (pair) of a global/scratch access, `None` when the address is a full 64-bit VGPR pair.
    pub saddr: Option<u32>,
    pub vdst: u32,
}

impl Flat {
    fn decode(w: &[u32]) -> Result<Self, MemError> {
        let (w0, w1) = (w[0], w[1]);
        let seg = match (w0 >> 14) & 3 {
            0 => FlatSeg::Flat,
            1 => FlatSeg::Scratch,
            2 => FlatSeg::Global,
            _ => return Err(MemError::Reserved("FLAT segment 3")),
        };
        let op = ((w0 >> 18) & 0x7f) as u16;
        let (kind, data) = match op {
            0x08 => (FlatKind::Load, BufferData::Byte { signed: false, d16: D16::No }),
            0x09 => (FlatKind::Load, BufferData::Byte { signed: true, d16: D16::No }),
            0x0a => (FlatKind::Load, BufferData::Short { signed: false, d16: D16::No }),
            0x0b => (FlatKind::Load, BufferData::Short { signed: true, d16: D16::No }),
            0x0c => (FlatKind::Load, BufferData::Dwords(1)),
            0x0d => (FlatKind::Load, BufferData::Dwords(2)),
            0x0e => (FlatKind::Load, BufferData::Dwords(4)),
            0x0f => (FlatKind::Load, BufferData::Dwords(3)),
            0x16 if seg == FlatSeg::Global => (FlatKind::AddTid { store: false }, BufferData::Dwords(1)),
            0x17 if seg == FlatSeg::Global => (FlatKind::AddTid { store: true }, BufferData::Dwords(1)),
            0x18 => (FlatKind::Store, BufferData::Byte { signed: false, d16: D16::No }),
            0x19 => (FlatKind::Store, BufferData::Byte { signed: false, d16: D16::Hi }),
            0x1a => (FlatKind::Store, BufferData::Short { signed: false, d16: D16::No }),
            0x1b => (FlatKind::Store, BufferData::Short { signed: false, d16: D16::Hi }),
            0x1c => (FlatKind::Store, BufferData::Dwords(1)),
            0x1d => (FlatKind::Store, BufferData::Dwords(2)),
            0x1e => (FlatKind::Store, BufferData::Dwords(4)),
            0x1f => (FlatKind::Store, BufferData::Dwords(3)),
            0x20 => (FlatKind::Load, BufferData::Byte { signed: false, d16: D16::Lo }),
            0x21 => (FlatKind::Load, BufferData::Byte { signed: false, d16: D16::Hi }),
            0x22 => (FlatKind::Load, BufferData::Byte { signed: true, d16: D16::Lo }),
            0x23 => (FlatKind::Load, BufferData::Byte { signed: true, d16: D16::Hi }),
            0x24 => (FlatKind::Load, BufferData::Short { signed: false, d16: D16::Lo }),
            0x25 => (FlatKind::Load, BufferData::Short { signed: false, d16: D16::Hi }),
            0x30..=0x40 | 0x50..=0x60 => {
                let (a, wide) = AtomicOp::from_buffer_flat(op).ok_or(MemError::UnknownOpcode { enc: "FLAT", op })?;
                (FlatKind::Atomic { op: a, wide }, BufferData::Dwords(a.data_dwords(wide)))
            }
            _ => return Err(MemError::UnknownOpcode { enc: "FLAT", op }),
        };
        let saddr_raw = (w1 >> 16) & 0x7f;
        // gfx10: 125 (`null`) and 127 mean "no SGPR base" (the VGPR pair is a full address).
        let saddr = (seg != FlatSeg::Flat && saddr_raw != 125 && saddr_raw != 127).then_some(saddr_raw);
        let off12 = (((w0 & 0xfff) << 20) as i32) >> 20;
        Ok(Self {
            op,
            seg,
            kind,
            data,
            // FLAT offsets are 11-bit unsigned (bit 11 ignored); global/scratch are 12-bit signed.
            offset: if seg == FlatSeg::Flat { (w0 & 0x7ff) as i32 } else { off12 },
            lds: bit(w0, 13),
            cache: Cache { glc: bit(w0, 16), slc: bit(w0, 17), dlc: bit(w0, 12) },
            vaddr: w1 & 0xff,
            vdata: (w1 >> 8) & 0xff,
            saddr,
            vdst: (w1 >> 24) & 0xff,
        })
    }

    pub fn reads(&self) -> bool {
        matches!(self.kind, FlatKind::Load | FlatKind::Atomic { .. } | FlatKind::AddTid { store: false })
    }
    pub fn writes(&self) -> bool {
        matches!(self.kind, FlatKind::Store | FlatKind::Atomic { .. } | FlatKind::AddTid { store: true })
    }
}

// -------------------------------------------------------------------------------------------- top level

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemInst {
    Smem(Smem),
    Buffer(Buffer),
    Image(Image),
    Ds(Ds),
    Flat(Flat),
}

/// Operand kind an instruction needs from the descriptor machinery: this is what `reflect` records per
/// recovered origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceUse {
    /// `s_load`: SGPR pair holding a pointer.
    Pointer { sbase: u32 },
    /// `s_buffer_load`: V# quad read through the scalar cache.
    ScalarBuffer { srsrc: u32 },
    /// MUBUF/MTBUF V# quad.
    Buffer { srsrc: u32 },
    /// MIMG T# (8 dwords, 4 with `r128`) and optional S#.
    Image { srsrc: u32, dwords: u8, ssamp: Option<u32> },
    /// FLAT/GLOBAL/SCRATCH with an SGPR pair base.
    GlobalBase { saddr: u32 },
}

impl MemInst {
    /// Decode one memory instruction starting at `words[at]`. `None` = not a memory encoding.
    /// On success returns the instruction and its dword length.
    pub fn decode_at(words: &[u32], at: usize) -> Option<Result<(Self, usize), MemError>> {
        let w0 = *words.get(at)?;
        let enc = MemEnc::of_dword(w0)?;
        let n = enc.dwords(w0);
        let Some(w) = words.get(at..at + n) else {
            return Some(Err(MemError::Truncated(match enc {
                MemEnc::Smem => "SMEM",
                MemEnc::Mubuf => "MUBUF",
                MemEnc::Mtbuf => "MTBUF",
                MemEnc::Mimg => "MIMG",
                MemEnc::Ds => "DS",
                MemEnc::Flat => "FLAT",
            })));
        };
        Some(Self::decode(enc, w).map(|i| (i, n)))
    }

    /// Decode with a known encoding. `w` must hold the full instruction (`enc.dwords(w[0])` dwords).
    pub fn decode(enc: MemEnc, w: &[u32]) -> Result<Self, MemError> {
        if w.len() < enc.dwords(w[0]) {
            return Err(MemError::Truncated("memory instruction"));
        }
        Ok(match enc {
            MemEnc::Smem => Self::Smem(Smem::decode(w)?),
            MemEnc::Mubuf | MemEnc::Mtbuf => Self::Buffer(Buffer::decode(enc, w)?),
            MemEnc::Mimg => Self::Image(Image::decode(w)?),
            MemEnc::Ds => Self::Ds(Ds::decode(w)?),
            MemEnc::Flat => Self::Flat(Flat::decode(w)?),
        })
    }

    /// The descriptor-backed resource this instruction needs, if any.
    pub fn resource_use(&self) -> Option<ResourceUse> {
        match self {
            Self::Smem(s) => match s.kind {
                SmemKind::Load | SmemKind::ScratchLoad => Some(ResourceUse::Pointer { sbase: s.sbase }),
                SmemKind::BufferLoad | SmemKind::BufferAtomic => Some(ResourceUse::ScalarBuffer { srsrc: s.sbase }),
                _ => None,
            },
            Self::Buffer(b) if b.kind != BufferKind::Invalidate => Some(ResourceUse::Buffer { srsrc: b.srsrc }),
            Self::Buffer(_) => None,
            Self::Image(i) => {
                if matches!(i.kind, ImageKind::Bvh { .. }) {
                    return None;
                }
                Some(ResourceUse::Image { srsrc: i.srsrc, dwords: if i.r128 { 4 } else { 8 }, ssamp: i.ssamp })
            }
            Self::Flat(f) => f.saddr.map(|saddr| ResourceUse::GlobalBase { saddr }),
            Self::Ds(_) => None,
        }
    }

    /// Short mnemonic class for census output (`s_load`, `buffer_load_dword`, `image_sample`, `ds_read`, ...).
    pub fn class(&self) -> &'static str {
        match self {
            Self::Smem(s) => match s.kind {
                SmemKind::Load => "smem_load",
                SmemKind::BufferLoad => "smem_buffer_load",
                SmemKind::Misc(_) => "smem_misc",
                _ => "smem_other",
            },
            Self::Buffer(b) => match (b.kind, b.data) {
                (BufferKind::Invalidate, _) => "buffer_inv",
                (BufferKind::Atomic { .. }, _) => "buffer_atomic",
                (_, BufferData::Format { .. }) => "buffer_format",
                (_, BufferData::TFormat { .. }) => "tbuffer",
                (BufferKind::Load, _) => "buffer_load",
                (BufferKind::Store, _) => "buffer_store",
            },
            Self::Image(i) => match i.kind {
                ImageKind::Load { .. } | ImageKind::MsaaLoad => "image_load",
                ImageKind::Store { .. } => "image_store",
                ImageKind::ResInfo => "image_resinfo",
                ImageKind::GetLod => "image_get_lod",
                ImageKind::Sample(_) => "image_sample",
                ImageKind::Gather4(_) => "image_gather4",
                ImageKind::Atomic(_) => "image_atomic",
                ImageKind::Bvh { .. } => "image_bvh",
            },
            Self::Ds(d) => match d.kind {
                DsKind::Read | DsKind::Read2 { .. } => "ds_read",
                DsKind::Write | DsKind::Write2 { .. } => "ds_write",
                DsKind::Atomic { .. } | DsKind::CmpSt { .. } => "ds_atomic",
                DsKind::AddTid { .. } => "ds_addtid",
                DsKind::Swizzle | DsKind::Permute | DsKind::BPermute => "ds_cross_lane",
                DsKind::Other => "ds_other",
            },
            Self::Flat(f) => match (f.seg, f.kind) {
                (FlatSeg::Global, FlatKind::Atomic { .. }) => "global_atomic",
                (FlatSeg::Global, _) => "global",
                (FlatSeg::Scratch, _) => "scratch",
                (FlatSeg::Flat, _) => "flat",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smem_load_x4() {
        // s_load_dwordx4 s[4:7], s[2:3], 0x10: op 2, sbase=1 (s[2:3]), sdata=4, offset 0x10, soffset null.
        let w0 = (0x3d << 26) | (2 << 18) | (4 << 6) | 1;
        let w1 = 0x10 | (125 << 25);
        let (i, n) = MemInst::decode_at(&[w0, w1], 0).unwrap().unwrap();
        assert_eq!(n, 2);
        let MemInst::Smem(s) = i else { panic!() };
        assert_eq!((s.kind, s.dwords, s.sbase, s.sdata, s.imm, s.soffset), (SmemKind::Load, 4, 2, 4, 0x10, None));
    }

    #[test]
    fn mubuf_signed_byte_with_idxen() {
        // First word from 0-5468 at 0xfc8, with synthetic register operands and s_endpgm.
        let words = [0xe024_2024u32, 0x8001_0100, 0xbf81_0000];
        let code: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let program = crate::decode::decode_program_general(&code).unwrap();
        assert_eq!(program.stop, None);
        let i = &program.ins[0];
        assert_eq!((i.enc, i.op, i.name, i.nw), (crate::decode::Enc::MUBUF, 9, "buffer_load_sbyte", 2));
        let MemInst::Buffer(b) = MemInst::decode_at(&words, 0).unwrap().unwrap().0 else { panic!() };
        assert_eq!(b.kind, BufferKind::Load);
        assert_eq!(b.data, BufferData::Byte { signed: true, d16: D16::No });
        assert_eq!((b.idxen, b.offset, b.data_dwords()), (true, 0x24, 1));
    }

    #[test]
    fn mubuf_dword_with_offen() {
        // buffer_load_dword v1, v0, s[4:7], 0 offen offset:8
        let w0 = (0x38 << 26) | (0x0c << 18) | (1 << 12) | 8;
        let w1 = (1 << 8) | (1 << 16) | (128 << 24);
        let MemInst::Buffer(b) = MemInst::decode_at(&[w0, w1], 0).unwrap().unwrap().0 else { panic!() };
        assert_eq!((b.kind, b.data, b.offset, b.offen, b.vaddr, b.vdata, b.srsrc), (BufferKind::Load, BufferData::Dwords(1), 8, true, 0, 1, 4));
        assert_eq!(b.data_dwords(), 1);
        assert_eq!(b.addr_dwords(), 1);
    }

    #[test]
    fn image_sample_order_and_nsa() {
        // image_sample_c_l_o 2D: offsets, compare, coords x y, lod
        let op = 0x2c | 0x10;
        let w0 = (0x3c << 26) | (((op & 0x7f) as u32) << 18) | ((op >> 7) as u32) | (1 << 3) | (0xf << 8);
        let w1 = 4 | (8 << 8) | (2 << 16) | (1 << 21);
        let MemInst::Image(i) = MemInst::decode_at(&[w0, w1], 0).unwrap().unwrap().0 else { panic!() };
        let l = i.addr_layout().unwrap();
        assert_eq!(
            l,
            vec![AddrComp::Offsets, AddrComp::Compare, AddrComp::Coord(0), AddrComp::Coord(1), AddrComp::Lod]
        );
        assert_eq!((i.srsrc, i.ssamp), (8, Some(4)));
        assert_eq!(i.addr_vgpr(3), 7);
    }

    #[test]
    fn image_sample_a_is_the_base_op_with_the_adjust_flag() {
        // retail PS_copyDepth word 0xf0800129 / 0x00400005: opcode 0xA0, dim 2darray, dmask 1
        let MemInst::Image(i) = MemInst::decode_at(&[0xf080_0129, 0x0040_0005], 0).unwrap().unwrap().0 else { panic!() };
        let ImageKind::Sample(m) = i.kind else { panic!("{:?}", i.kind) };
        assert!(m.adjust && !m.lod && !m.lz && !m.compare);
        assert_eq!((i.dim, i.dmask, i.vaddr0, i.ssamp, i.srsrc), (ImageDim::D2Array, 1, 5, Some(8), 0));
        assert_eq!(i.addr_layout().unwrap().len(), 3);
    }

    #[test]
    fn image_d_cube_uses_face_plane_gradients_with_optional_clamp() {
        use AddrComp::*;
        let words = [0xf08c_071c, 0x026b_171a, 0x1c18_1d1b, 0x006d_1719];
        let MemInst::Image(i) = MemInst::decode_at(&words, 0).unwrap().unwrap().0 else { panic!() };
        let components = [DerivDx(0), DerivDx(1), DerivDy(0), DerivDy(1), Coord(0), Coord(1), Coord(2), Clamp];
        assert_eq!(i.addr_layout().unwrap(), components);
        assert_eq!(std::array::from_fn(|k| i.addr_vgpr(k)), [26, 27, 29, 24, 28, 25, 23, 109]);
        assert_eq!(i.dim.grads(), None);
        let MemInst::Image(mut plain) = MemInst::decode_at(&[0xf088_0718, 0x026b_1755], 0).unwrap().unwrap().0 else { panic!() };
        assert_eq!(plain.addr_layout().unwrap(), components[..7]);
        assert_eq!(plain.addr_vgpr(6), 91);
        plain.kind = ImageKind::Sample(SampleMods { deriv: Deriv::Cd, ..Default::default() });
        assert!(matches!(plain.addr_layout(), Err(MemError::Unsupported(_))));
    }

    #[test]
    fn ds_read2_addresses() {
        let w0 = (0x36 << 26) | (0x37 << 18) | 2 | (5 << 8);
        let MemInst::Ds(d) = MemInst::decode_at(&[w0, 0], 0).unwrap().unwrap().0 else { panic!() };
        assert_eq!(d.lds_byte_addrs(16, 0).unwrap(), [Some(24), Some(36)]);
    }

    #[test]
    fn global_load_with_saddr() {
        let w0 = (0x37 << 26) | (2 << 14) | (0x0c << 18) | 0xff8; // offset -8
        let w1 = (6 << 16) | (3 << 24);
        let MemInst::Flat(f) = MemInst::decode_at(&[w0, w1], 0).unwrap().unwrap().0 else { panic!() };
        assert_eq!((f.seg, f.offset, f.saddr, f.vdst), (FlatSeg::Global, -8, Some(6), 3));
    }

    #[test]
    fn oob_modes() {
        assert!(buffer_oob(2, 0, 16, 0, 16, 4));
        assert!(!buffer_oob(2, 0, 16, 0, 15, 4));
        assert!(buffer_oob(3, 0, 16, 0, 13, 4));
        assert!(buffer_oob(0, 16, 4, 4, 0, 4));
    }
}
