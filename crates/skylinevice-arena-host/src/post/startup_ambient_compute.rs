//! Native compute recording for the `ambient_map` typed-grid arm of the grid
//! pass callback `sub_2D73FC0` (retail ELF `02D75B5E..02D75E1F`, joined at
//! `02D75ECB`). See target/handoff-ambient-compute.md.
//!
//! Stock order in the selected arm (`byte D0B5605 == 1`):
//!
//! | ELF | Operation | Native lowering |
//! |---|---|---|
//! | `02D75B72/8C` | `+98` semantic `D0B55D6` = list view `D0B5538`, `D0B55D4` = args view `D0B5540` | descriptor bindings of the recorded passes |
//! | `02D75BDB/F3` | `+68` pass 9 `CS_AmbientMapClassifyClear`, `+168 (1,1,1)` | runtime variant from the mounted payload |
//! | `02D75C0B/23` | `+1B0(view, 5)` on both views | compute write -> compute read/write barrier |
//! | `02D75C97/CA` | `+68` pass `7 + q`, `+168 (n,n,1)`, `n=((w>>mip)/2+7)/8` | runtime variant from the mounted payload; live inputs not wired |
//! | `02D75CE1/F9` | `+2A0` root inline view, `+198(args view, 6)` | compute write -> indirect/compute read barrier |
//! | `02D75D6F..9F` | `+68` pass `0x0B + 2q`, `+D8 D0B55B2` = root inline, `+170(args, 0)` | **not lowered** |
//! | `02D75DE6..E19` | `+68` pass `0x0A + 2q`, `+D8 D0B55B2`, `+170(args, 0x20)` | **not lowered** |
//!
//! `q` is the byte at `B3EDC90[16 * clamp(D0B548C, 0, 3) + 0xC]`.
//! The original workgroup sizes are kept. Classify uses no subgroup operations.
//! SkyClassified16 (16x4) is one Wave64 sharing LDS without `s_barrier`;
//! SkyClassified128 does use `s_barrier`. SkyClassified's `v_readfirstlane`
//! must stay uniform across the whole logical wave, not one native subgroup.
#![cfg_attr(not(test), allow(dead_code))]

use crate::startup_ambient_sky::{
    self as sky, BindingDesc, BindingKind, LowerOptions, SKY_SPECS, SkyPipe, SkyResources, SkySpec,
};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, SideSource};
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_prim_typedgrid::{self as grid, Binding, Cell};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
const STOCK: u32 = 0;
#[allow(dead_code)] // Reserved for the complete lowered arm; never returned yet.
const NATIVE: u32 = 1;
const STOP: u32 = 2;

pub(crate) static ARM: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientGridArm") as u32);
pub(crate) static JOIN: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeJoin") as u32);
static ROOT_LIST: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimTypedgridLifecycleThunkGlobal17") as u32);
static ROOT_ARGS: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimTypedgridDirectArgsRoot") as u32);
static VIEW_LIST: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimTypedgridDirectAlias") as u32);
static VIEW_ARGS: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimTypedgridDirectArgsAlias") as u32);
static EFFECT: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeEffect") as u32);
static TECHNIQUE_INDEX: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeTechniqueIndex") as u32);
static QUALITY: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeQuality") as u32);
static SIZE_SOURCE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeSizeSource") as u32);
static QUALITY_TABLE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeQualityTable") as u32);
/// Byte at `ymmword D0B5604 + 1`; the stock arm runs when it is 1.
static MODE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeMode") as u32);

/// Verified mounted identity of one compute program of this arm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProgramSpec {
    pub pass: usize,
    pub name: &'static str,
    pub workgroup: [u16; 3],
    pub lds_dwords: u32,
    key: u64,
    header: u64,
    code: u64,
    side: usize,
    side_fingerprint: u64,
}

const CLASSIFY_CLEAR: usize = 0;
// FNV-1a 64 fingerprints of the local mounted bytes (sga_ps5.fxdb, mode one).
// SHA-256 digests are recorded in the handoff. Payloads are not shipped.
pub(crate) const PROGRAMS: [ProgramSpec; 7] = [
    ProgramSpec {
        pass: 9,
        name: "ambient_map:CS_AmbientMapClassifyClear_2b2a5ce7_Wrapped",
        workgroup: [1, 1, 1],
        lds_dwords: 0,
        key: 0x37d3_495d_625e_3146,
        header: 0x958a_f5d0_7bc6_00dd,
        code: 0x6dad_2950_9ecf_6f7b,
        side: 6,
        side_fingerprint: 0xafad_2ba2_b418_0432,
    },
    ProgramSpec {
        pass: 7,
        name: "ambient_map:CS_AmbientMapClassify16_32_b11cd4f9_Wrapped",
        workgroup: [8, 8, 1],
        lds_dwords: 0,
        key: 0x4bf8_e9d0_b1ec_e4ad,
        header: 0xbf9a_11a0_c5ac_6895,
        code: 0xcf66_f985_2b0b_8d50,
        side: 3,
        side_fingerprint: 0xbfff_2335_3cdb_a1ca,
    },
    ProgramSpec {
        pass: 8,
        name: "ambient_map:CS_AmbientMapClassify64_128_b11cd4f9_Wrapped",
        workgroup: [8, 8, 1],
        lds_dwords: 0,
        key: 0x52cd_84a2_e3da_b3e2,
        header: 0xc930_1343_56f0_f40f,
        code: 0x3537_7bc8_7fb2_c27e,
        side: 3,
        side_fingerprint: 0xbfff_2335_3cdb_a1ca,
    },
    ProgramSpec {
        pass: 10,
        name: "ambient_map:CS_AmbientMapSkyClassified16_5761c336_Wrapped",
        workgroup: [16, 4, 1],
        lds_dwords: 896,
        key: 0xb2a5_cb0f_1e2c_c461,
        header: 0x178a_3a3e_bb05_c1c3,
        code: 0x9f63_9855_71a1_0280,
        side: 7,
        side_fingerprint: 0x018e_02bb_a7e5_360b,
    },
    ProgramSpec {
        pass: 11,
        name: "ambient_map:CS_AmbientMapSkyClassified32_5761c336_Wrapped",
        workgroup: [32, 2, 1],
        lds_dwords: 896,
        key: 0x75a9_e200_cae3_5bf1,
        header: 0xffbb_fdd8_b7c5_f2a7,
        code: 0x8f64_dc25_8adf_f3c3,
        side: 7,
        side_fingerprint: 0x018e_02bb_a7e5_360b,
    },
    ProgramSpec {
        pass: 12,
        name: "ambient_map:CS_AmbientMapSkyClassified64_5761c336_Wrapped",
        workgroup: [64, 1, 1],
        lds_dwords: 896,
        key: 0xa900_314a_e5c0_f9d1,
        header: 0xc6d2_6992_f566_ebce,
        code: 0xc8fd_2362_8c81_bfe6,
        side: 7,
        side_fingerprint: 0x018e_02bb_a7e5_360b,
    },
    ProgramSpec {
        pass: 13,
        name: "ambient_map:CS_AmbientMapSkyClassified128_5761c336_Wrapped",
        workgroup: [128, 1, 1],
        lds_dwords: 896,
        key: 0x1ffb_dc2e_972d_76cd,
        header: 0x47d4_3558_014a_3adc,
        code: 0xb5d8_2d8a_885e_6d92,
        side: 7,
        side_fingerprint: 0x018e_02bb_a7e5_360b,
    },
];

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Verified mounted code of this arm's programs, borrowed from the retained catalog.
pub(crate) struct ArmPrograms<'a> {
    pub code: [&'a [u8]; PROGRAMS.len()],
}

/// Resolve the arm's programs from the retained full effect database. The
/// mounted layout, workgroups, binding records and bytes must all match.
pub(crate) fn resolve(readiness: &EffectReadiness) -> Result<ArmPrograms<'_>> {
    let bytes = readiness.catalog().bytes();
    let effect = readiness
        .effect("ambient_map")
        .context("missing mounted ambient_map")?;
    ensure!(
        effect.techniques.len() == 1 && effect.passes.len() == 20,
        "ambient_map technique/pass layout changed"
    );
    let technique = &effect.techniques[0];
    ensure!(
        technique.word == 0x1400_0001
            && &bytes[technique.name.clone()] == b"AmbientMapTechnique"
            && technique.passes == (0..20),
        "AmbientMapTechnique changed"
    );
    let Some(SideSource::Shared { key, bytes: shared }) = effect.side_records.get(1) else {
        bail!("ambient_map shared user-data record missing");
    };
    ensure!(
        *key == 0x1f92_5605 && fingerprint(&bytes[shared.clone()]) == 0x1eed_9d8f_c512_fb85,
        "ambient_map shared user-data layout changed"
    );
    let mut code = [&bytes[..0]; PROGRAMS.len()];
    for (slot, spec) in code.iter_mut().zip(PROGRAMS) {
        let pass = effect
            .pass(0, spec.pass)
            .with_context(|| format!("missing ambient_map pass {}", spec.pass))?;
        let PassStages::Compute(id) = pass.stages else {
            bail!("ambient_map pass {} is not compute", spec.pass);
        };
        ensure!(
            pass.side_indices == [Some(1), Some(spec.side as u8), None, None],
            "ambient_map pass {} binding records changed",
            spec.pass
        );
        let Some(SideSource::Inline(side)) = effect.side_records.get(spec.side) else {
            bail!("ambient_map pass {} has no inline bindings", spec.pass);
        };
        ensure!(
            fingerprint(&bytes[side.clone()]) == spec.side_fingerprint,
            "ambient_map pass {} binding layout changed",
            spec.pass
        );
        let stage = readiness.stage(id).context("missing ambient_map stage")?;
        ensure!(
            stage.key == spec.key && &bytes[stage.name.clone()] == spec.name.as_bytes(),
            "ambient_map pass {} is not {}",
            spec.pass,
            spec.name
        );
        let program = stage
            .program
            .as_ref()
            .with_context(|| format!("{} is an intentional skip", spec.name))?;
        let compute = program
            .reflection
            .compute
            .as_ref()
            .context("compute stage without dispatch metadata")?;
        ensure!(
            program.binary_type == 0
                && compute.workgroup == spec.workgroup
                && compute.lds_dwords == spec.lds_dwords
                && compute.scratch_dwords_per_thread == 0
                && program.reflection.user_data_dwords == (0..4)
                && program.reflection.srt_dwords == 4,
            "{} dispatch metadata changed",
            spec.name
        );
        ensure!(
            fingerprint(&bytes[program.header.clone()]) == spec.header,
            "{} header changed",
            spec.name
        );
        *slot = &bytes[program.code.clone()];
        ensure!(fingerprint(slot) == spec.code, "{} code changed", spec.name);
    }
    Ok(ArmPrograms { code })
}

// ---------------------------------------------------------------------------
// Runtime variant of CS_AmbientMapClassifyClear.

/// Recovered semantics of the mounted ClassifyClear program.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ClassifyClear {
    /// SRT byte offset of the written buffer descriptor (semantic `D0B55D4`).
    pub srt_offset: u32,
    /// `buffer_store_dwordx3` immediate byte offsets, in program order.
    pub offsets: [u32; 2],
    /// Stored dwords (`v_mov_b32 v0..v2` inline integers).
    pub words: [u32; 3],
}

fn inline_int(source: u32) -> Option<u32> {
    match source {
        0x80..=0xc0 => Some(source - 0x80),
        _ => None,
    }
}

/// Decode the exact instruction shapes; any other program is refused.
pub(crate) fn decode_classify_clear(code: &[u8]) -> Result<ClassifyClear> {
    ensure!(
        code.len() % 4 == 0 && code.len() >= 44,
        "short ClassifyClear"
    );
    let w = |i: usize| u32::from_le_bytes(code[4 * i..4 * i + 4].try_into().unwrap());
    let mut words = [0; 3];
    for (vgpr, word) in words.iter_mut().enumerate() {
        let i = w(vgpr);
        // VOP1: 0111111 | vdst | op | src0. op 1 = v_mov_b32.
        ensure!(
            i >> 25 == 0x3f && (i >> 9) & 0xff == 1 && (i >> 17) & 0xff == vgpr as u32,
            "ClassifyClear instruction {vgpr} is not v_mov_b32 v{vgpr}"
        );
        *word = inline_int(i & 0x1ff).context("ClassifyClear source is not an inline integer")?;
    }
    // SMEM s_load_dwordx4 s[0:3], s[2:3], imm (soffset null).
    let (s0, s1) = (w(3), w(4));
    ensure!(
        s0 >> 26 == 0x3d
            && (s0 >> 18) & 0xff == 2
            && (s0 >> 6) & 0x7f == 0
            && s0 & 0x3f == 1
            && (s0 >> 16) & 1 == 0
            && s1 >> 25 == 0x7d,
        "ClassifyClear descriptor load changed"
    );
    let srt_offset = s1 & 0x1f_ffff;
    ensure!(w(5) == 0xbf8c_c07f, "ClassifyClear wait changed");
    let mut offsets = [0; 2];
    for (n, offset) in offsets.iter_mut().enumerate() {
        let (m0, m1) = (w(6 + 2 * n), w(7 + 2 * n));
        // MUBUF op 0x1f buffer_store_dwordx3, no offen/idxen/glc/slc/lds,
        // vaddr v0, vdata v0, srsrc s[0:3], soffset inline 0, no tfe.
        ensure!(
            m0 >> 26 == 0x38
                && (m0 >> 18) & 0x7f == 0x1f
                && (m0 >> 12) & 0x3f == 0
                && (m0 >> 16) & 3 == 0
                && m1 == 0x8000_0000,
            "ClassifyClear store {n} changed"
        );
        *offset = m0 & 0xfff;
    }
    ensure!(
        w(10) == 0xbf81_0000,
        "ClassifyClear does not end after two stores"
    );
    Ok(ClassifyClear {
        srt_offset,
        offsets,
        words,
    })
}

/// Minimal SPIR-V 1.3 module writer (logical addressing, GLSL450 memory model).
#[derive(Default)]
pub(crate) struct Module {
    bound: u32,
    pub capabilities: Vec<u32>,
    pub entry: Vec<u32>,
    pub modes: Vec<u32>,
    pub annotations: Vec<u32>,
    pub globals: Vec<u32>,
    pub body: Vec<u32>,
}

pub(crate) mod op {
    pub const ENTRY_POINT: u16 = 15;
    pub const EXECUTION_MODE: u16 = 16;
    pub const CAPABILITY: u16 = 17;
    pub const TYPE_VOID: u16 = 19;
    pub const TYPE_INT: u16 = 21;
    pub const TYPE_VECTOR: u16 = 23;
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
    pub const COMPOSITE_EXTRACT: u16 = 81;
    pub const I_ADD: u16 = 128;
    pub const I_MUL: u16 = 132;
    pub const SHIFT_RIGHT_LOGICAL: u16 = 194;
    pub const SHIFT_LEFT_LOGICAL: u16 = 196;
    pub const BITWISE_OR: u16 = 197;
    pub const BITWISE_AND: u16 = 199;
    pub const ATOMIC_I_ADD: u16 = 234;
    pub const LABEL: u16 = 248;
    pub const RETURN: u16 = 253;
}

pub(crate) const STORAGE_BUFFER: u32 = 12;
pub(crate) const INPUT: u32 = 1;

fn push(section: &mut Vec<u32>, opcode: u16, operands: &[u32]) {
    section.push(((operands.len() as u32 + 1) << 16) | u32::from(opcode));
    section.extend_from_slice(operands);
}

impl Module {
    pub(crate) fn id(&mut self) -> u32 {
        self.bound += 1;
        self.bound
    }
    pub(crate) fn global(&mut self, opcode: u16, operands: &[u32]) -> u32 {
        let id = self.id();
        let mut all = vec![id];
        all.extend_from_slice(operands);
        push(&mut self.globals, opcode, &all);
        id
    }
    pub(crate) fn constant(&mut self, ty: u32, value: u32) -> u32 {
        let id = self.id();
        push(&mut self.globals, op::CONSTANT, &[ty, id, value]);
        id
    }
    pub(crate) fn value(&mut self, opcode: u16, ty: u32, operands: &[u32]) -> u32 {
        let id = self.id();
        let mut all = vec![ty, id];
        all.extend_from_slice(operands);
        push(&mut self.body, opcode, &all);
        id
    }
    pub(crate) fn emit(&mut self, opcode: u16, operands: &[u32]) {
        push(&mut self.body, opcode, operands);
    }
    pub(crate) fn decorate(&mut self, operands: &[u32]) {
        push(&mut self.annotations, op::DECORATE, operands);
    }
    /// `uint[]` storage buffer at (set 0, `binding`), returning (variable, uint pointer).
    pub(crate) fn storage_words(&mut self, uint: u32, binding: u32) -> (u32, u32) {
        let array = self.global(op::TYPE_RUNTIME_ARRAY, &[uint]);
        self.decorate(&[array, 6, 4]); // ArrayStride 4
        let block = self.global(op::TYPE_STRUCT, &[array]);
        push(
            &mut self.annotations,
            op::MEMBER_DECORATE,
            &[block, 0, 35, 0],
        );
        self.decorate(&[block, 2]); // Block
        let pointer = self.global(op::TYPE_POINTER, &[STORAGE_BUFFER, block]);
        let variable = self.id();
        push(
            &mut self.globals,
            op::VARIABLE,
            &[pointer, variable, STORAGE_BUFFER],
        );
        self.decorate(&[variable, 34, 0]); // DescriptorSet 0
        self.decorate(&[variable, 33, binding]);
        let element = self.global(op::TYPE_POINTER, &[STORAGE_BUFFER, uint]);
        (variable, element)
    }
    pub(crate) fn begin_main(&mut self) -> u32 {
        let void = self.global(op::TYPE_VOID, &[]);
        let signature = self.global(op::TYPE_FUNCTION, &[void]);
        let main = self.id();
        let label = self.id();
        push(&mut self.body, op::FUNCTION, &[void, main, 0, signature]);
        push(&mut self.body, op::LABEL, &[label]);
        main
    }
    pub(crate) fn finish(mut self, main: u32, workgroup: [u16; 3], interface: &[u32]) -> Vec<u32> {
        push(&mut self.body, op::RETURN, &[]);
        push(&mut self.body, op::FUNCTION_END, &[]);
        let mut words = vec![0x0723_0203, 0x0001_0300, 0, self.bound + 1, 0];
        push(&mut words, op::CAPABILITY, &[1]); // Shader
        words.extend(self.capabilities);
        push(&mut words, 14, &[0, 1]); // Logical GLSL450
        let mut entry = vec![5, main, u32::from_le_bytes(*b"main"), 0];
        entry.extend_from_slice(interface);
        push(&mut words, op::ENTRY_POINT, &entry);
        let [x, y, z] = workgroup.map(u32::from);
        push(&mut words, op::EXECUTION_MODE, &[main, 17, x, y, z]);
        words.extend(self.modes);
        words.extend(self.annotations);
        words.extend(self.globals);
        words.extend(self.body);
        words
    }
}

/// SPIR-V for the recovered ClassifyClear: binding 0 is the SRT descriptor at
/// `srt_offset` (the indirect-args view), with the original 1x1x1 workgroup.
pub(crate) fn lower_classify_clear(
    decoded: &ClassifyClear,
    workgroup: [u16; 3],
) -> Result<Vec<u32>> {
    ensure!(workgroup == [1, 1, 1], "ClassifyClear workgroup changed");
    ensure!(
        decoded.offsets.iter().all(|o| o % 4 == 0),
        "unaligned ClassifyClear store"
    );
    let mut m = Module::default();
    let uint = m.global(op::TYPE_INT, &[32, 0]);
    let (args, element) = m.storage_words(uint, 0);
    let zero = m.constant(uint, 0);
    let mut stores = Vec::new();
    for offset in decoded.offsets {
        for (i, word) in decoded.words.iter().enumerate() {
            let index = m.constant(uint, offset / 4 + i as u32);
            let value = m.constant(uint, *word);
            stores.push((index, value));
        }
    }
    let main = m.begin_main();
    for (index, value) in stores {
        let pointer = m.value(op::ACCESS_CHAIN, element, &[args, zero, index]);
        m.emit(op::STORE, &[pointer, value]);
    }
    Ok(m.finish(main, workgroup, &[]))
}

// Strict straight-line gfx1013 decoder for the two mounted Classify programs.
// SGPR compare pairs below are lane-local predicates in the IR: no instruction
// in either stream reads, shifts, branches on or reduces the mask as a wave.
#[derive(Clone, Copy, Debug)]
enum Arg {
    Reg(usize),
    Imm(u32),
    Neg(usize),
}
#[derive(Clone, Copy, Debug)]
enum Alu {
    Mov,
    Neg,
    IToFHalf,
    UToF,
    FToU,
    Rcp,
    FAdd,
    FSub,
    FMul,
    Mad,
    Max,
    Max3,
    Lt,
    Le,
    Gt,
    Ge,
    UGe,
    Select,
    Shl,
    Shr,
    ShlAdd,
    ShlOr,
    Or,
    And,
    Mul,
    MulHi,
    Add,
    Sub,
    AddCi,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ConstBlock {
    Shared,
    Ambient,
    Table,
}
#[derive(Clone, Copy, Debug)]
enum Inst {
    Alu(Alu, usize, [Arg; 3]),
    Load(ConstBlock, usize, u32),
    Atomic { data: usize, byte: usize },
    Store { data: usize, index: usize },
    Kill(usize),
}
struct Classify {
    instructions: Vec<Inst>,
}
const VCC: usize = 106;
const V: usize = 256;

fn decode_classify(code: &[u8], pass: usize) -> Result<Classify> {
    let spec = PROGRAMS
        .iter()
        .find(|s| s.pass == pass && matches!(pass, 7 | 8))
        .context("not a Classify pass")?;
    ensure!(
        fingerprint(code) == spec.code,
        "Classify program fingerprint changed"
    );
    let words: Vec<_> = code
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect();
    let mut pc = 0;
    let mut ir = Vec::new();
    // Record pointer provenance without ever importing the guest V# or CPU/GPU addresses.
    // 1=user table, 2=SRT, 3=args V#, 4=list V#, 5=shared pointer, 6=ambient pointer, 7=table V#.
    let mut address = [0; 128];
    address[0] = 1;
    address[2] = 2;
    let mut counters = (0, 0, 0);
    let mut ended = false;
    let scalar = |x: u32| -> Result<Arg> {
        Ok(match x {
            0..=105 | 106 => Arg::Reg(x as usize),
            128..=192 => Arg::Imm(x - 128),
            193..=208 => Arg::Imm(192u32.wrapping_sub(x)),
            240 => Arg::Imm(0.5f32.to_bits()),
            256..=511 => Arg::Reg(x as usize),
            _ => bail!("unsupported Classify operand {x}"),
        })
    };
    while pc < words.len() {
        let at = pc;
        let mut next = || -> Result<u32> {
            let x = *words.get(pc).context("truncated Classify instruction")?;
            pc += 1;
            Ok(x)
        };
        let w = next()?;
        let vd = V + ((w >> 17) & 255) as usize;
        let vs = V + ((w >> 9) & 255) as usize;
        let src = w & 511;
        let zero = Arg::Imm(0);
        let reg = |i| Arg::Reg(i);
        let mut alu = |op, dst: usize, a, b, c| {
            if dst < 128 {
                address[dst] = 0;
            }
            ir.push(Inst::Alu(op, dst, [a, b, c]));
        };
        use Alu::*;
        if w == 0xbf81_0000 {
            ended = true;
            break;
        }
        if matches!(w, 0xbfa0_0003 | 0xbf8c_c07f | 0xbf8c_3f70) {
            counters.0 += 1;
        } else if w >> 26 == 0x3d {
            let e = next()?;
            ensure!(
                w & 0x03c3_e000 == 0 && e >> 21 == 0x7d0,
                "Classify SMEM modifiers at {at:#x}"
            );
            let base = ((w & 63) * 2) as usize;
            let dst = ((w >> 6) & 127) as usize;
            let offset = e & 0x1f_ffff;
            let op = (w >> 18) & 0xff;
            let count = match op {
                0..=4 => 1 << op,
                8 => 1,
                _ => bail!("Classify SMEM op {op}"),
            };
            ensure!(
                dst + count <= 128 && offset % 4 == 0,
                "Classify SMEM bounds"
            );
            let provenance = address[base];
            address[dst..dst + count].fill(0);
            let block = match (provenance, offset, count, op) {
                (1, 0x90, 4, 2) => {
                    address[dst] = 7;
                    continue;
                }
                (2, 0, 8, 3) => {
                    address[dst] = 3;
                    address[dst + 4] = 4;
                    continue;
                }
                (2, 32, 4, 2) => {
                    address[dst] = 5;
                    address[dst + 2] = 6;
                    continue;
                }
                (5, 192, 2, 1) => ConstBlock::Shared,
                (6, off, n, _)
                    if matches!(
                        (off, n),
                        (12, 1) | (104, 8) | (136, 4) | (152, 2) | (160, 16) | (224, 4) | (256, 4)
                    ) =>
                {
                    ConstBlock::Ambient
                }
                (7, 0x6d0 | 0x6dc, 1, 8) => ConstBlock::Table,
                _ => bail!(
                    "unexpected Classify load at {:x}: slot {provenance}, offset {offset}, words {count}",
                    at * 4
                ),
            };
            for i in 0..count {
                ir.push(Inst::Load(block, dst + i, offset / 4 + i as u32));
            }
        } else if w >> 26 == 0x38 {
            let e = next()?;
            ensure!(e & 0xffe0_0000 == 0x8000_0000, "Classify MUBUF modifiers");
            let index = V + (e & 255) as usize;
            let data = V + ((e >> 8) & 255) as usize;
            match (w, address[(((e >> 16) & 31) * 4) as usize]) {
                (0xe0c8_5000, 3) => {
                    ir.push(Inst::Atomic { data, byte: index });
                    counters.1 += 1;
                }
                (0xe010_2000, 4) => {
                    ir.push(Inst::Store { data, index });
                    counters.2 += 1;
                }
                _ => bail!("invalid Classify MUBUF at {at:#x}"),
            }
        } else if w >> 23 == 0x17d {
            ensure!(w & 0xffff == 0x03ff, "unsupported Classify SOP1");
            alu(
                Mov,
                ((w >> 16) & 127) as usize,
                Arg::Imm(next()?),
                zero,
                zero,
            );
        } else if w >> 30 == 2 {
            let op = match (w >> 23) & 127 {
                15 => And,
                17 => Or,
                32 => Shr,
                _ => bail!("unknown Classify SOP2 {w:08x}"),
            };
            alu(
                op,
                ((w >> 16) & 127) as usize,
                scalar(w & 255)?,
                scalar((w >> 8) & 255)?,
                zero,
            );
        } else if w >> 26 == 0x35 {
            let e = next()?;
            let op = (w >> 16) & 1023;
            ensure!(
                e & 0x1800_0000 == 0 && w & 0xff00 == if op == 296 { 0x6a00 } else { 0 },
                "Classify VOP3 modifiers"
            );
            let operands = [e & 511, (e >> 9) & 511, (e >> 18) & 511];
            let literal = if operands.contains(&255) {
                Some(next()?)
            } else {
                None
            };
            let a = |i: u32| -> Result<Arg> {
                let a = if operands[i as usize] == 255 {
                    Arg::Imm(literal.context("missing VOP3 literal")?)
                } else {
                    scalar(operands[i as usize])?
                };
                if (e >> (29 + i)) & 1 == 0 {
                    return Ok(a);
                }
                Ok(match a {
                    Arg::Reg(r) => Arg::Neg(r),
                    Arg::Imm(k) => Arg::Imm(k ^ 0x8000_0000),
                    _ => unreachable!(),
                })
            };
            let op = match op {
                257 => Select,
                296 => AddCi,
                321 => Mad,
                340 => Max3,
                361 => Mul,
                362 => MulHi,
                838 => ShlAdd,
                879 => ShlOr,
                _ => bail!("unknown Classify VOP3 {op}"),
            };
            alu(op, V + (w & 255) as usize, a(0)?, a(1)?, a(2)?);
            // VOP3B v_add_co_ci writes VCC too; both mounted streams overwrite
            // or end before any use of that carry-out (checked during lowering).
            if matches!(op, AddCi) {
                address[VCC] = 0;
                ir.push(Inst::Kill(VCC));
            }
        } else if w >> 25 == 0x3f {
            let (op, a) = match ((w >> 9) & 255, src) {
                (5, 249) => {
                    let e = next()?;
                    ensure!(e & !255 == 0x0086_c600, "Classify convert SDWA");
                    (IToFHalf, scalar(e & 255)?)
                }
                (1, _) => (Mov, scalar(src)?),
                (6, _) => (UToF, scalar(src)?),
                (7, _) => (FToU, scalar(src)?),
                (42 | 43, _) => (Rcp, scalar(src)?),
                _ => bail!("unknown Classify VOP1 {w:08x}"),
            };
            alu(op, vd, a, zero, zero);
        } else if w >> 25 == 0x3e {
            let op = match (w >> 17) & 255 {
                1 => Lt,
                3 => Le,
                4 => Gt,
                6 => Ge,
                198 => UGe,
                _ => bail!("unknown Classify compare {w:08x}"),
            };
            let (dst, a, b) = if src == 249 {
                let e = next()?;
                ensure!(e & 0x7f7f_0000 == 0x0606_0000, "Classify VOPC SDWA");
                (
                    if e & 0x8000 != 0 {
                        ((e >> 8) & 127) as usize
                    } else {
                        VCC
                    },
                    scalar((e & 255) + if e & (1 << 23) != 0 { 0 } else { 256 })?,
                    scalar(((w >> 9) & 255) + if e >> 31 != 0 { 0 } else { 256 })?,
                )
            } else {
                (VCC, scalar(src)?, reg(vs))
            };
            alu(op, dst, a, b, zero);
        } else if w >> 31 == 0 {
            let op = w >> 25;
            let (a, b) = if src == 249 {
                let e = next()?;
                ensure!(
                    matches!(e & !255, 0x8686_0600 | 0x8696_0600),
                    "Classify VOP2 SDWA"
                );
                (
                    if e & (1 << 20) != 0 {
                        Arg::Neg((e & 255) as usize)
                    } else {
                        scalar(e & 255)?
                    },
                    scalar((w >> 9) & 255)?,
                )
            } else if src == 255 {
                (Arg::Imm(next()?), reg(vs))
            } else {
                (scalar(src)?, reg(vs))
            };
            let (op, a, b, c) = match op {
                1 => (Select, a, b, reg(VCC)),
                3 => (FAdd, a, b, zero),
                4 => (FSub, a, b, zero),
                8 => (FMul, a, b, zero),
                16 => (Max, a, b, zero),
                22 => (Shr, b, a, zero),
                26 => (Shl, b, a, zero),
                31 => (Mad, a, b, reg(vd)),
                32 => (Mad, a, Arg::Imm(next()?), b),
                37 => (Add, a, b, zero),
                38 => (Sub, a, b, zero),
                40 => (AddCi, a, b, reg(VCC)),
                _ => bail!("unknown Classify VOP2 {w:08x}"),
            };
            alu(op, vd, a, b, c);
            if matches!(op, AddCi) {
                ir.push(Inst::Kill(VCC));
            }
        } else {
            bail!("unknown Classify encoding {w:08x}");
        }
    }
    ensure!(
        ended && counters.0 > 0 && counters.1 == 1 && counters.2 == 1,
        "incomplete Classify stream"
    );
    Ok(Classify { instructions: ir })
}

// One execution of the decoded IR. All memory access is explicit in the backend.
trait ClassifyMachine {
    type Word: Copy;
    fn imm(&mut self, value: u32) -> Self::Word;
    fn load(&mut self, block: ConstBlock, word: u32) -> Result<Self::Word>;
    fn alu(&mut self, op: Alu, a: Self::Word, b: Self::Word, c: Self::Word) -> Self::Word;
    fn atomic(&mut self, byte: Self::Word, add: Self::Word) -> Result<Self::Word>;
    fn store(&mut self, index: Self::Word, value: Self::Word) -> Result<()>;
}
impl Classify {
    fn execute<M: ClassifyMachine>(
        &self,
        m: &mut M,
        group: [M::Word; 2],
        local: [M::Word; 2],
    ) -> Result<()> {
        let mut r = [None; 512];
        r[4] = Some(group[0]);
        r[5] = Some(group[1]);
        r[V] = Some(local[0]);
        r[V + 1] = Some(local[1]);
        for (i, inst) in self.instructions.iter().enumerate() {
            let get = |reg: usize| {
                r[reg].with_context(|| format!("Classify IR {i} reads undefined register {reg}"))
            };
            match *inst {
                Inst::Alu(op, d, args) => {
                    let mut values = [m.imm(0); 3];
                    for (dst, src) in values.iter_mut().zip(args) {
                        *dst = match src {
                            Arg::Imm(v) => m.imm(v),
                            Arg::Reg(reg) => get(reg)?,
                            Arg::Neg(reg) => m.alu(Alu::Neg, get(reg)?, *dst, *dst),
                        };
                    }
                    let [a, b, c] = values;
                    r[d] = Some(m.alu(op, a, b, c));
                }
                Inst::Load(block, d, offset) => r[d] = Some(m.load(block, offset)?),
                Inst::Atomic { data, byte } => r[data] = Some(m.atomic(get(byte)?, get(data)?)?),
                Inst::Store { data, index } => m.store(get(index)?, get(data)?)?,
                Inst::Kill(d) => r[d] = None,
            }
        }
        Ok(())
    }
}

/// Bindings: args storage, list storage, shared 2 words, row189 uniform, global 2 words.
/// The two compact storage snapshots contain only the words the shader reads.
struct ClassifySpirv {
    m: Module,
    u: u32,
    i: u32,
    f: u32,
    boolean: u32,
    pair: u32,
    buffers: [(u32, u32); 5],
    constants: std::collections::BTreeMap<u32, u32>,
}
impl ClassifySpirv {
    fn as_type(&mut self, ty: u32, value: u32) -> u32 {
        self.m.value(124, ty, &[value])
    }
    fn float_calc(&mut self, op: u16, a: u32, b: u32) -> u32 {
        let a = self.as_type(self.f, a);
        let b = self.as_type(self.f, b);
        let v = self.m.value(op, self.f, &[a, b]);
        self.m.decorate(&[v, 42]); // NoContraction: gfx1013 MAD is not FMA
        self.as_type(self.u, v)
    }
    fn select(&mut self, b: u32, a: u32, c: u32) -> u32 {
        self.m.value(169, self.u, &[b, a, c])
    }
    fn ptr(&mut self, binding: usize, word: u32) -> u32 {
        let zero = self.imm(0);
        let (var, ptr) = self.buffers[binding];
        self.m.value(op::ACCESS_CHAIN, ptr, &[var, zero, word])
    }
}
impl ClassifyMachine for ClassifySpirv {
    type Word = u32;
    fn imm(&mut self, value: u32) -> u32 {
        *self
            .constants
            .entry(value)
            .or_insert_with(|| self.m.constant(self.u, value))
    }
    fn load(&mut self, block: ConstBlock, word: u32) -> Result<u32> {
        let ptr = match block {
            ConstBlock::Shared => {
                let n = self.imm(word - 48);
                self.ptr(2, n)
            }
            ConstBlock::Ambient => {
                let a = self.imm(word / 4);
                let b = self.imm(word % 4);
                let zero = self.imm(0);
                let (var, ptr) = self.buffers[3];
                self.m.value(op::ACCESS_CHAIN, ptr, &[var, zero, a, b])
            }
            ConstBlock::Table => {
                let n = self.imm(u32::from(word == 0x6dc / 4));
                self.ptr(4, n)
            }
        };
        Ok(self.m.value(op::LOAD, self.u, &[ptr]))
    }
    fn alu(&mut self, op: Alu, a: u32, b: u32, c: u32) -> u32 {
        use Alu::*;
        match op {
            Mov => a,
            Neg => {
                let mask = self.imm(0x8000_0000);
                self.m.value(198, self.u, &[a, mask])
            }
            IToFHalf => {
                let i = self.as_type(self.i, a);
                let f = self.m.value(111, self.f, &[i]);
                let v = self.as_type(self.u, f);
                let half = self.imm(0.5f32.to_bits());
                self.float_calc(133, v, half)
            }
            UToF => {
                let f = self.m.value(112, self.f, &[a]);
                self.as_type(self.u, f)
            }
            FToU => {
                let f = self.as_type(self.f, a);
                self.m.value(109, self.u, &[f])
            }
            Rcp => {
                let one = self.imm(1f32.to_bits());
                self.float_calc(136, one, a)
            }
            FAdd => self.float_calc(129, a, b),
            FSub => self.float_calc(131, a, b),
            FMul => self.float_calc(133, a, b),
            Mad => {
                let p = self.float_calc(133, a, b);
                self.float_calc(129, p, c)
            }
            Max => {
                let af = self.as_type(self.f, a);
                let bf = self.as_type(self.f, b);
                let cmp = self.m.value(186, self.boolean, &[af, bf]);
                let a_nan = self.m.value(156, self.boolean, &[af]);
                let b_nan = self.m.value(156, self.boolean, &[bf]);
                let plain = self.select(cmp, a, b);
                let x = self.select(b_nan, a, plain);
                self.select(a_nan, b, x)
            }
            Max3 => {
                let ab = self.alu(Max, a, b, c);
                self.alu(Max, ab, c, c)
            }
            Lt | Le | Gt | Ge | UGe => {
                let (tag, a, b) = match op {
                    UGe => (174, a, b),
                    _ => (
                        match op {
                            Lt => 184,
                            Le => 188,
                            Gt => 186,
                            Ge => 190,
                            _ => unreachable!(),
                        },
                        self.as_type(self.f, a),
                        self.as_type(self.f, b),
                    ),
                };
                let v = self.m.value(tag, self.boolean, &[a, b]);
                let one = self.imm(1);
                let zero = self.imm(0);
                self.select(v, one, zero)
            }
            Select => {
                let zero = self.imm(0);
                let yes = self.m.value(171, self.boolean, &[c, zero]);
                self.select(yes, b, a)
            }
            ShlAdd | ShlOr => {
                let x = self.alu(Shl, a, b, c);
                self.alu(if matches!(op, ShlAdd) { Add } else { Or }, x, c, c)
            }
            MulHi => {
                let p = self.m.value(151, self.pair, &[a, b]);
                self.m.value(op::COMPOSITE_EXTRACT, self.u, &[p, 1])
            }
            AddCi => {
                let x = self.alu(Add, a, b, c);
                self.alu(Add, x, c, c)
            }
            _ => self.m.value(
                match op {
                    Shl => 196,
                    Shr => 194,
                    Or => 197,
                    And => 199,
                    Mul => 132,
                    Add => 128,
                    Sub => 130,
                    _ => unreachable!(),
                },
                self.u,
                &[a, b],
            ),
        }
    }
    fn atomic(&mut self, byte: u32, add: u32) -> Result<u32> {
        let two = self.imm(2);
        let word = self.alu(Alu::Shr, byte, two, two);
        let ptr = self.ptr(0, word);
        let scope = self.imm(1);
        let semantics = self.imm(0); // Device, relaxed; ordered across dispatches separately.
        Ok(self
            .m
            .value(op::ATOMIC_I_ADD, self.u, &[ptr, scope, semantics, add]))
    }
    fn store(&mut self, index: u32, value: u32) -> Result<()> {
        let p = self.ptr(1, index);
        self.m.emit(op::STORE, &[p, value]);
        Ok(())
    }
}

fn lower_classify(program: &Classify, workgroup: [u16; 3]) -> Result<Vec<u32>> {
    ensure!(workgroup == [8, 8, 1], "changed Classify workgroup");
    let mut m = Module::default();
    let u = m.global(op::TYPE_INT, &[32, 0]);
    let i = m.global(op::TYPE_INT, &[32, 1]);
    let f = m.global(22, &[32]); // OpTypeFloat
    let boolean = m.global(20, &[]); // OpTypeBool
    let pair = m.global(op::TYPE_STRUCT, &[u, u]);
    let u3 = m.global(op::TYPE_VECTOR, &[u, 3]);
    let u4 = m.global(op::TYPE_VECTOR, &[u, 4]);
    let uniform = 2;
    let n = m.constant(u, 18);
    let array = m.global(28, &[u4, n]); // OpTypeArray
    m.decorate(&[array, 6, 16]);
    let block = m.global(op::TYPE_STRUCT, &[array]);
    push(&mut m.annotations, op::MEMBER_DECORATE, &[block, 0, 35, 0]);
    m.decorate(&[block, 2]);
    let pointer = m.global(op::TYPE_POINTER, &[uniform, block]);
    let ambient = m.id();
    push(&mut m.globals, op::VARIABLE, &[pointer, ambient, uniform]);
    m.decorate(&[ambient, 34, 0]);
    m.decorate(&[ambient, 33, 3]);
    let element = m.global(op::TYPE_POINTER, &[uniform, u]);
    let buffers = [
        m.storage_words(u, 0),
        m.storage_words(u, 1),
        m.storage_words(u, 2),
        (ambient, element),
        m.storage_words(u, 4),
    ];
    let input = m.global(op::TYPE_POINTER, &[INPUT, u3]);
    let interface = [26, 27].map(|builtin| {
        // WorkgroupId and LocalInvocationId
        let var = m.id();
        push(&mut m.globals, op::VARIABLE, &[input, var, INPUT]);
        m.decorate(&[var, 11, builtin]);
        var
    });
    let main = m.begin_main();
    let [group, local] = interface.map(|var| {
        let v = m.value(op::LOAD, u3, &[var]);
        [0, 1].map(|axis| m.value(op::COMPOSITE_EXTRACT, u, &[v, axis]))
    });
    let mut backend = ClassifySpirv {
        m,
        u,
        i,
        f,
        boolean,
        pair,
        buffers,
        constants: Default::default(),
    };
    program.execute(&mut backend, group, local)?;
    Ok(backend.m.finish(main, workgroup, &interface))
}

// ---------------------------------------------------------------------------
// Pipelines and recording.

/// One compute pipeline with `bindings` storage-buffer descriptors in set 0.
/// Device-owned immutable compute state. Each recording gets a separate set.
pub(crate) struct ComputeExecutable {
    device: Device,
    set_layout: vk::DescriptorSetLayout,
    pub layout: vk::PipelineLayout,
    pub pipeline: vk::Pipeline,
    bindings: Box<[vk::DescriptorType]>,
}

pub(crate) struct ComputePipe {
    executable: Arc<ComputeExecutable>,
    pool: vk::DescriptorPool,
    pub set: vk::DescriptorSet,
    constants: Vec<Arc<sv_vkcore::vk_buffers::OwnedBuffer>>,
    classify_budget: Option<ClassifyBudget>,
}

impl std::ops::Deref for ComputePipe {
    type Target = ComputeExecutable;

    fn deref(&self) -> &Self::Target {
        &self.executable
    }
}

struct ClassifyBudget {
    args: vk::DescriptorBufferInfo,
    list: vk::DescriptorBufferInfo,
    groups: u32,
    max_indirect_x: u64,
}

impl ComputePipe {
    /// # Safety
    /// `device` is live and outlives the pipe and every recording that uses it.
    pub(crate) unsafe fn new(device: &Device, spirv: &[u32], bindings: u32) -> Result<Arc<Self>> {
        unsafe {
            Self::new_bound(
                device,
                spirv,
                &vec![vk::DescriptorType::STORAGE_BUFFER; bindings as usize],
                Vec::new(),
            )
        }
    }

    unsafe fn new_bound(
        device: &Device,
        spirv: &[u32],
        bindings: &[vk::DescriptorType],
        constants: Vec<Arc<sv_vkcore::vk_buffers::OwnedBuffer>>,
    ) -> Result<Arc<Self>> {
        let executable = unsafe { ComputeExecutable::new(device, spirv, bindings)? };
        unsafe { Self::allocate(executable, constants) }
    }

    unsafe fn allocate(
        executable: Arc<ComputeExecutable>,
        constants: Vec<Arc<OwnedBuffer>>,
    ) -> Result<Arc<Self>> {
        let mut pipe = Self {
            executable,
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            constants,
            classify_budget: None,
        };
        unsafe {
            let mut sizes = Vec::new();
            for ty in [
                vk::DescriptorType::STORAGE_BUFFER,
                vk::DescriptorType::UNIFORM_BUFFER,
            ] {
                let count = pipe.bindings.iter().filter(|&&b| b == ty).count() as u32;
                if count != 0 {
                    sizes.push(
                        vk::DescriptorPoolSize::default()
                            .ty(ty)
                            .descriptor_count(count),
                    );
                }
            }
            pipe.pool = pipe.device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            let set_layouts = [pipe.set_layout];
            pipe.set = pipe.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pipe.pool)
                    .set_layouts(&set_layouts),
            )?[0];
        }
        Ok(Arc::new(pipe))
    }

    /// Write every binding. Call only while no recording that uses the set is pending.
    ///
    /// # Safety
    /// The set is not in use by a pending submission.
    pub(crate) unsafe fn write(&self, buffers: &[vk::DescriptorBufferInfo]) -> Result<()> {
        ensure!(
            buffers.len() == self.bindings.len(),
            "ambient compute binding count mismatch"
        );
        let writes: Vec<_> = buffers
            .iter()
            .enumerate()
            .map(|(binding, info)| {
                vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(binding as u32)
                    .descriptor_type(self.bindings[binding])
                    .buffer_info(std::slice::from_ref(info))
            })
            .collect();
        unsafe { self.device.update_descriptor_sets(&writes, &[]) };
        Ok(())
    }
}

impl ComputeExecutable {
    unsafe fn new(device: &Device, spirv: &[u32], bindings: &[vk::DescriptorType]) -> Result<Arc<Self>> {
        let mut executable = Self {
            device: device.clone(),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            bindings: bindings.into(),
        };
        unsafe {
            let slots: Vec<_> = bindings
                .iter()
                .copied()
                .enumerate()
                .map(|(binding, ty)| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(binding as u32)
                        .descriptor_type(ty)
                        .descriptor_count(1)
                        .stage_flags(vk::ShaderStageFlags::COMPUTE)
                })
                .collect();
            executable.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&slots),
                None,
            )?;
            let set_layouts = [executable.set_layout];
            executable.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts),
                None,
            )?;
            let module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(spirv), None,
            ).context("create ambient compute module")?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main");
            let result = device
                .create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default()
                        .stage(stage)
                        .layout(executable.layout)],
                    None,
                );
            device.destroy_shader_module(module, None);
            executable.pipeline = result
                .map_err(|(made, e)| {
                    for p in made {
                        device.destroy_pipeline(p, None);
                    }
                    e
                })
                .context("create ambient compute pipeline")?[0];
        }
        Ok(Arc::new(executable))
    }
}

impl Drop for ComputePipe {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) }
    }
}

impl Drop for ComputeExecutable {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

/// Build the ClassifyClear pipeline from the verified mounted program.
///
/// # Safety
/// See `ComputePipe::new`.
pub(crate) unsafe fn classify_clear_pipe(
    device: &Device,
    programs: &ArmPrograms<'_>,
) -> Result<Arc<ComputePipe>> {
    let executable = unsafe { compile_clear(device, programs)? };
    unsafe { ComputePipe::allocate(executable, Vec::new()) }
}

unsafe fn compile_clear(device: &Device, programs: &ArmPrograms<'_>) -> Result<Arc<ComputeExecutable>> {
    let spec = PROGRAMS[CLASSIFY_CLEAR];
    let decoded = decode_classify_clear(programs.code[CLASSIFY_CLEAR])?;
    // Side record 6 binds D0B55D4 (args view) at SRT byte 0.
    ensure!(
        decoded.srt_offset == 0,
        "ClassifyClear reads another SRT slot"
    );
    let spirv = lower_classify_clear(&decoded, spec.workgroup)?;
    unsafe { ComputeExecutable::new(device, &spirv, &[vk::DescriptorType::STORAGE_BUFFER]) }
}

/// Live camera inputs for semantic 0x07487391, before command preparation.
/// `position` and `packed_origin` come from the engine camera's origin record.
#[derive(Clone, Copy)]
pub(crate) struct ClassifyCameraOrigin {
    pub position: [f32; 2],
    pub packed_origin: [i16; 2],
    /// Derived words exactly as the engine published them into the bound
    /// `07487391` block (`+0xC0/+0xC4`); overrides the recomputation.
    published: Option<[u32; 2]>,
}
impl ClassifyCameraOrigin {
    pub(crate) fn new(position: [f32; 2], packed_origin: [i16; 2]) -> Self {
        Self {
            position,
            packed_origin,
            published: None,
        }
    }

    /// The two floats at `+0xC0/+0xC4` of the 0x1E0-byte camera block the
    /// engine copied at `0013792A` and bound at `ctx+0x5540+8*(E3D1D12>>2)`.
    pub(crate) fn from_published_block(words: [u32; 2]) -> Self {
        Self {
            position: [0.0; 2],
            packed_origin: [0; 2],
            published: Some(words),
        }
    }

    /// Original engine `camera+0x400` record, before projection packing.
    pub(crate) fn from_camera_origin(record: &[u8; 16]) -> Self {
        let position = std::array::from_fn(|i| {
            f32::from_le_bytes(record[4 * i..4 * i + 4].try_into().unwrap())
        });
        let packed_origin = std::array::from_fn(|i| {
            i16::from_le_bytes(record[12 + 2 * i..14 + 2 * i].try_into().unwrap())
        });
        Self::new(position, packed_origin)
    }

    fn words(self) -> [u32; 2] {
        if let Some(words) = self.published {
            return words;
        }
        std::array::from_fn(|i| {
            f32::from(self.packed_origin[i])
                .mul_add(-32.0, -self.position[i])
                .to_bits()
        })
    }
}

/// The two engine values read via the user-data constant table V#.
/// Shared FXDB key 0x1F925605, semantic 0x6E8725E4, record +0x90.
/// `0132577C/9A` convert the authored signed bounds at `E773DF8/E773E04`;
/// `01325883/5962` write floats to the CPU mapping `C036978` of ring `C036980`.
/// The native route consumes the bounds before mapping or console publication.
#[derive(Clone, Copy)]
pub(crate) struct ClassifyTableWords {
    at_6d0: f32,
    at_6dc: f32,
}
impl ClassifyTableWords {
    pub(crate) fn from_engine_bounds(z: [i32; 2]) -> Self {
        let [at_6d0, at_6dc] = z.map(|v| v as f32);
        Self { at_6d0, at_6dc }
    }

    /// # Safety
    /// `image` is the mapped retail image. Invoke in the engine's frame constant
    /// publication phase (0132577C/9A) while both authored bounds are stable;
    /// the resulting pair belongs to that frame, not to an arbitrary later arm.
    pub(crate) unsafe fn at_frame_publish(image: usize) -> Result<Self> {
        ensure!(image != 0, "missing title image for Classify bounds");
        let z = [sv_core::sym!("AmbientZLowerBound"), sv_core::sym!("AmbientZUpperBound")]
            .map(|elf| unsafe { ((image + SHIFT + elf) as *const i32).read_unaligned() });
        Ok(Self::from_engine_bounds(z))
    }

    fn words(self) -> [u32; 2] {
        [self.at_6d0.to_bits(), self.at_6dc.to_bits()]
    }
}

/// Build a fresh immutable descriptor set (retained by `record_arm`) from the
/// mounted program and engine constants, without re-reading console descriptors.
/// `ambient` must be the current row189_rest `D0B54A8` uniform backing, not a
/// newly constructed Vulkan owner for the same object. The caller must pass
/// the generation corresponding to its engine-side payload at dispatch time.
/// # Safety
/// Live device, matching memory properties, and valid storage args/list ranges.
/// The owners of `args` and `list` must be retained for their GPU last use.
pub(crate) unsafe fn classify_pipe(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    programs: &ArmPrograms<'_>,
    pass: u8,
    args: vk::DescriptorBufferInfo,
    list: vk::DescriptorBufferInfo,
    ambient: Arc<sv_vkcore::vk_buffers::OwnedBuffer>,
    ambient_width: u32,
    camera: ClassifyCameraOrigin,
    table: ClassifyTableWords,
) -> Result<Arc<ComputePipe>> {
    use sv_vkcore::vk_buffers::OwnedBuffer;
    let index = match pass {
        7 => 1,
        8 => 2,
        _ => bail!("not a Classify pass: {pass}"),
    };
    let executable = unsafe { compile_classify(device, programs, index)? };
    unsafe { bind_classify(executable, memory, pass, args, list, ambient, ambient_width, camera, table) }
}

unsafe fn compile_classify(device: &Device, programs: &ArmPrograms<'_>, index: usize) -> Result<Arc<ComputeExecutable>> {
    let spec = PROGRAMS[index];
    let decoded = decode_classify(programs.code[index], spec.pass)?;
    let spirv = lower_classify(&decoded, spec.workgroup)?;
    use vk::DescriptorType as T;
    unsafe { ComputeExecutable::new(device, &spirv, &[
        T::STORAGE_BUFFER, T::STORAGE_BUFFER, T::STORAGE_BUFFER,
        T::UNIFORM_BUFFER, T::STORAGE_BUFFER,
    ]) }
}

unsafe fn bind_classify(
    executable: Arc<ComputeExecutable>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    pass: u8,
    args: vk::DescriptorBufferInfo,
    list: vk::DescriptorBufferInfo,
    ambient: Arc<OwnedBuffer>,
    ambient_width: u32,
    camera: ClassifyCameraOrigin,
    table: ClassifyTableWords,
) -> Result<Arc<ComputePipe>> {
    let device = &executable.device;
    ensure!(
        camera.position.iter().all(|v| v.is_finite())
            && table.at_6d0.is_finite()
            && table.at_6dc.is_finite(),
        "non-finite Classify constants"
    );
    // The title has no per-lane tail predicate. Require a fully tiled square
    // and sufficient capacity even if every tile selects the same class.
    ensure!(
        ambient_width != 0 && ambient_width <= 65536 && ambient_width % 16 == 0,
        "Classify requires a fully tiled width from the current D0B54A8 upload"
    );
    let tiles = u64::from(ambient_width / 2).pow(2);
    ensure!(
        list.range != vk::WHOLE_SIZE && list.range >= 8 * tiles && args.range == 64,
        "Classify ranges cannot hold both lists and two indirect records"
    );
    let budget = ClassifyBudget {
        args,
        list,
        groups: ambient_width / 16,
        max_indirect_x: tiles * if pass == 7 { 2 } else { 4 },
    };
    let mut constants = Vec::new();
    for words in [camera.words(), table.words()] {
        let bytes = words
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                8,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        };
        unsafe { buffer.write_full(&bytes)? };
        constants.push(Arc::new(buffer));
    }
    let info = |owner: &OwnedBuffer, size| {
        vk::DescriptorBufferInfo::default()
            .buffer(owner.handle())
            .range(size)
    };
    let buffers = [
        args,
        list,
        info(&constants[0], 8),
        info(&ambient, 0x120),
        info(&constants[1], 8),
    ];
    constants.push(ambient);
    let mut pipe = unsafe { ComputePipe::allocate(executable, constants)? };
    Arc::get_mut(&mut pipe)
        .context("new Classify pipe unexpectedly shared")?
        .classify_budget = Some(budget);
    unsafe { pipe.write(&buffers)? };
    Ok(pipe)
}

/// SkyClassified provider: implement on the immutable pipeline/set owner, with
/// the list inline, output image, shared camera, ambient uniform and textures
/// retained by that same owner. No fallible work after arm recording starts.
pub(crate) trait SkyClassified: Send + Sync {
    /// # Safety
    /// `cb` is actively recording compute work on the owner's logical device.
    unsafe fn bind(&self, device: &Device, cb: vk::CommandBuffer);
}

impl SkyClassified for ComputePipe {
    unsafe fn bind(&self, device: &Device, cb: vk::CommandBuffer) {
        unsafe {
            device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            device.cmd_bind_descriptor_sets(
                cb,
                vk::PipelineBindPoint::COMPUTE,
                self.layout,
                0,
                &[self.set],
                &[],
            );
        }
    }
}

/// Engine values of one SkyClassified pair, read from their engine owners
/// (never from console descriptors or the null guest publications). Each field
/// documents the retail producer that makes it the stock input.
pub(crate) struct SkyConstants {
    /// `SRT+0x30`: semantic `07487391`, the 0x1E0-byte camera block the engine
    /// copied at `0013792A` and bound at `ctx+0x5540+8*(E3D1D12>>2)`; the
    /// shaders read floats at `+0xC0/+0xC4`.
    pub camera: ClassifyCameraOrigin,
    /// `SRT+0x38`: the live `D0B54A8` payload (0x120 bytes) captured at
    /// `03184B3A`. Created with UNIFORM|STORAGE usage (Classify binds it as a
    /// uniform, the Sky programs as a sparse console-layout storage region).
    pub ambient: Arc<OwnedBuffer>,
    /// `table+0x60` (semantic `DAAF2AC8`, id `C036B20`): the average-luminance
    /// result buffer `[BF03728 + 0x38 + 8 * BF03ABC]` (16 bytes; floats at
    /// `+8/+0xC`). Bound by `0164EBFB..0164EC52` (frame-global binder).
    pub luminance: (vk::DescriptorBufferInfo, Arc<dyn Send + Sync>),
    /// `table+0x80` dword `+0x728` (semantic `0048742C`, id `C036A96`): the
    /// 0x7FC-byte rotating frame-constant row `C032C40 + 0x7FC * (tls[-0x144] +
    /// tls[-0x3F8])` that `UploadRetailRotatingFrameConstantRows` memcpy's.
    pub frame_row_728: u32,
    /// `table+0xB60` pointer (semantic `B78C557C`, class 3, id `BE4542E`)
    /// bound by `0164F222 +A0(ctx, id, &BE3CE20)`: dwords `+0xADC, +0xAE0,
    /// +0xB10` of the engine CPU block `BE3CE20`.
    pub block_words: [u32; 3],
}

/// The two images of the Sky programs, as views the caller created and owns
/// through `keep`. `texture` = semantic `25C9B0D4` (id `BE453D0`), view record
/// `[[[BE45A28]+8]+0x28]`; `uav` = `[D0B5520]`, a default alias of `[D0B54E8]`'s
/// backing (engine format 0x0A = R16G16B16A16_SFLOAT, 7 layers).
pub(crate) struct SkyImages {
    pub texture: (vk::ImageView, vk::ImageLayout),
    pub uav: (vk::ImageView, vk::ImageLayout),
    pub keep: Vec<Arc<dyn Send + Sync>>,
}

/// One SkyClassified dispatch with every resource its descriptor set names.
pub(crate) struct SkyDispatch {
    pipe: Arc<SkyPipe>,
    _buffers: Vec<Arc<OwnedBuffer>>,
    _keep: Vec<Arc<dyn Send + Sync>>,
}

impl SkyDispatch {
    pub(crate) fn pipe(&self) -> &SkyPipe {
        &self.pipe
    }
}

struct Wired {
    list: vk::DescriptorBufferInfo,
    words: std::collections::BTreeMap<String, vk::DescriptorBufferInfo>,
    texture: (vk::ImageView, vk::ImageLayout),
    uav: (vk::ImageView, vk::ImageLayout),
}

impl SkyResources for Wired {
    fn list(&self) -> vk::DescriptorBufferInfo {
        self.list
    }
    fn words(&self, binding: &BindingDesc) -> Result<vk::DescriptorBufferInfo> {
        self.words
            .get(&binding.path)
            .copied()
            .with_context(|| format!("no engine source for SkyClassified region {}", binding.path))
    }
    fn texture(&self) -> (vk::ImageView, vk::ImageLayout) {
        self.texture
    }
    fn uav(&self) -> (vk::ImageView, vk::ImageLayout) {
        self.uav
    }
}

/// Sparse console-layout storage region: dword at byte `o` lives at byte `o`.
unsafe fn sparse_region(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    values: &[(u32, u32)],
) -> Result<Arc<OwnedBuffer>> {
    let end = values.iter().map(|&(o, _)| o + 4).max().context("empty region")?;
    let size = u64::from(end.next_multiple_of(16));
    let mut bytes = vec![0u8; size as usize];
    for &(offset, value) in values {
        bytes[offset as usize..offset as usize + 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            memory,
            size,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?
    };
    unsafe { buffer.write_full(&bytes)? };
    Ok(Arc::new(buffer))
}

/// Build one SkyClassified pipeline with its descriptor set written for this
/// frame's engine values. `list` is the root inline view of the typed list.
///
/// # Safety
/// `device` is live and outlives the result; `list`, `images` and `constants`
/// name resources of that device and stay alive through `keep`.
pub(crate) unsafe fn sky_dispatch(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    spec: &SkySpec,
    code: &[u8],
    list: vk::DescriptorBufferInfo,
    constants: &SkyConstants,
    images: SkyImages,
) -> Result<Arc<SkyDispatch>> {
    let executable = unsafe { sky::SkyExecutable::new(device, spec, code, LowerOptions::default(), false)? };
    unsafe { bind_sky(device, memory, executable, list, constants, images) }
}

unsafe fn bind_sky(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    executable: Arc<sky::SkyExecutable>,
    list: vk::DescriptorBufferInfo,
    constants: &SkyConstants,
    images: SkyImages,
) -> Result<Arc<SkyDispatch>> {
    ensure!(
        constants.camera.words().iter().all(|w| f32::from_bits(*w).is_finite())
            && constants.ambient.handle() != vk::Buffer::null(),
        "invalid SkyClassified constants"
    );
    let pipe = unsafe { SkyPipe::allocate(executable)? };
    let mut buffers = vec![constants.ambient.clone()];
    let mut keep = images.keep;
    keep.push(constants.luminance.1.clone());
    let mut words = std::collections::BTreeMap::new();
    for desc in pipe.bindings() {
        let BindingKind::Words { .. } = desc.kind else {
            continue;
        };
        let have = |known: &[u32]| desc.words.iter().all(|w| known.contains(w));
        let info = match desc.path.as_str() {
            "srt(s2:3)[+0x30]" => {
                ensure!(have(&[0xc0, 0xc4]), "unexpected camera words {:x?}", desc.words);
                let [x, y] = constants.camera.words();
                let owner = unsafe { sparse_region(device, memory, &[(0xc0, x), (0xc4, y)])? };
                let info = vk::DescriptorBufferInfo::default()
                    .buffer(owner.handle())
                    .range(0xd0);
                buffers.push(owner);
                info
            }
            "srt(s2:3)[+0x38]" => {
                ensure!(
                    have(&[0xc, 0x100, 0x104, 0x108, 0x10c]),
                    "unexpected ambient words {:x?}",
                    desc.words
                );
                vk::DescriptorBufferInfo::default()
                    .buffer(constants.ambient.handle())
                    .range(0x120)
            }
            "table(s0:1)[+0x60]" => {
                ensure!(have(&[8, 0xc]), "unexpected luminance words {:x?}", desc.words);
                ensure!(
                    constants.luminance.0.range >= 16,
                    "luminance buffer cannot hold its two floats"
                );
                constants.luminance.0
            }
            "table(s0:1)[+0x80]" => {
                ensure!(have(&[0x728]), "unexpected frame-row words {:x?}", desc.words);
                let owner =
                    unsafe { sparse_region(device, memory, &[(0x728, constants.frame_row_728)])? };
                let info = vk::DescriptorBufferInfo::default()
                    .buffer(owner.handle())
                    .range(0x730);
                buffers.push(owner);
                info
            }
            "table(s0:1)[+0xb60]" => {
                ensure!(
                    have(&[0xadc, 0xae0, 0xb10]),
                    "unexpected block words {:x?}",
                    desc.words
                );
                let [a, b, c] = constants.block_words;
                let owner = unsafe {
                    sparse_region(device, memory, &[(0xadc, a), (0xae0, b), (0xb10, c)])?
                };
                let info = vk::DescriptorBufferInfo::default()
                    .buffer(owner.handle())
                    .range(0xb20);
                buffers.push(owner);
                info
            }
            other => bail!("SkyClassified region {other} has no engine producer"),
        };
        words.insert(desc.path.clone(), info);
    }
    let wired = Wired {
        list,
        words,
        texture: images.texture,
        uav: images.uav,
    };
    unsafe { pipe.write(&wired)? };
    Ok(Arc::new(SkyDispatch {
        pipe,
        _buffers: buffers,
        _keep: keep,
    }))
}

/// The indirect-args range viewed by `D0B5540` (sibling root `D0B5518`).
#[derive(Clone)]
pub(crate) struct ArgsRange {
    pub buffer: vk::Buffer,
    pub buffer_size: u64,
    pub usage: vk::BufferUsageFlags,
    pub offset: u64,
    pub size: u64,
    pub owner: Arc<dyn Send + Sync>,
}

impl ArgsRange {
    pub(crate) fn from_binding(args: Binding) -> Result<Self> {
        let (buffer_size, usage) = args.buffer_size_and_usage();
        let info = args.descriptor();
        let range = Self {
            buffer: info.buffer,
            buffer_size,
            usage,
            offset: info.offset,
            size: info.range,
            owner: args.into_frame_lease(),
        };
        range.validate()?;
        Ok(range)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.buffer != vk::Buffer::null()
                && self.usage.contains(
                    vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER
                ),
            "ambient args need storage and indirect usage"
        );
        // Two VkDispatchIndirectCommand records at +0 and +0x20.
        ensure!(
            self.offset % 4 == 0
                && self.size >= 0x2c
                && self
                    .offset
                    .checked_add(self.size)
                    .is_some_and(|end| end <= self.buffer_size),
            "ambient args range cannot hold both indirect records"
        );
        Ok(())
    }
    fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer)
            .offset(self.offset)
            .range(self.size)
    }
}

/// Everything one execution of the arm consumes. Pipelines arrive with their
/// descriptor sets already written for these exact resources.
pub(crate) struct ArmRecording<'a> {
    pub clear: Option<&'a Arc<ComputePipe>>,
    pub classify: Option<&'a Arc<ComputePipe>>,
    /// `[pass 0x0B + 2q at args+0, pass 0x0A + 2q at args+0x20]`.
    pub classified: [Option<Arc<dyn SkyClassified>>; 2],
    pub classify_groups: u32,
    pub list: &'a Binding,
    pub list_inline: &'a Binding,
    pub args: &'a ArgsRange,
    pub group_limits: [u32; 3],
}

fn barrier(
    src_stage: vk::PipelineStageFlags2,
    src_access: vk::AccessFlags2,
    dst_stage: vk::PipelineStageFlags2,
    dst_access: vk::AccessFlags2,
) -> vk::MemoryBarrier2<'static> {
    vk::MemoryBarrier2::default()
        .src_stage_mask(src_stage)
        .src_access_mask(src_access)
        .dst_stage_mask(dst_stage)
        .dst_access_mask(dst_access)
}

/// Barriers for the stock access operations, in order.
pub(crate) fn arm_barriers() -> [vk::MemoryBarrier2<'static>; 3] {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    [
        // Prior frame's indirect read of the args and compute reads of the list
        // (02D75983..A10 record the 85h access before the arm) before rewrite;
        // also orders the Sky texture/UAV layout transitions and every earlier
        // producer of the sampled texture before the compute reads/writes.
        barrier(
            S::ALL_COMMANDS,
            A::MEMORY_READ | A::MEMORY_WRITE,
            S::COMPUTE_SHADER,
            A::SHADER_STORAGE_WRITE | A::SHADER_STORAGE_READ | A::SHADER_SAMPLED_READ,
        ),
        // 02D75C0B/02D75C23 `+1B0(view, 5)`: cleared args -> classify atomics.
        barrier(
            S::COMPUTE_SHADER,
            A::SHADER_STORAGE_WRITE,
            S::COMPUTE_SHADER,
            A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE,
        ),
        // 02D75CE1 `+2A0(root inline)` and 02D75CF9 `+198(args view, 6)`:
        // classify writes -> indirect parameters and classified reads.
        barrier(
            S::COMPUTE_SHADER,
            A::SHADER_STORAGE_WRITE,
            S::DRAW_INDIRECT | S::COMPUTE_SHADER,
            A::INDIRECT_COMMAND_READ | A::SHADER_STORAGE_READ,
        ),
    ]
}

/// Between the two SkyClassified dispatches: both store to the same output
/// image (the stock arm has no access between them), so order the writes
/// unless disjoint texels are proven. Compute write -> compute write/read.
pub(crate) fn between_sky_barrier() -> vk::MemoryBarrier2<'static> {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    barrier(
        S::COMPUTE_SHADER,
        A::SHADER_STORAGE_WRITE,
        S::COMPUTE_SHADER,
        A::SHADER_STORAGE_WRITE | A::SHADER_STORAGE_READ,
    )
}

/// After the last SkyClassified dispatch: the output image is visible to any
/// later reader (the stock `+170` has no explicit publication; the title's own
/// next access declaration supplies it).
pub(crate) fn arm_output_barrier() -> vk::MemoryBarrier2<'static> {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    barrier(
        S::COMPUTE_SHADER,
        A::SHADER_STORAGE_WRITE,
        S::ALL_COMMANDS,
        A::MEMORY_READ | A::MEMORY_WRITE,
    )
}

impl SkyClassified for SkyDispatch {
    unsafe fn bind(&self, _device: &Device, cb: vk::CommandBuffer) {
        unsafe { self.pipe.bind(cb) }
    }
}

/// Record the arm into the active generation. Every operation is validated
/// before any command is emitted; a missing lowering refuses the whole arm.
///
/// # Safety
/// Exclusive host access to `commands`; no rendering scope is open; all
/// resources and pipelines belong to `device` and stay alive (they are
/// retained here through the generation's fence).
pub(crate) unsafe fn record_arm(
    device: &Device,
    commands: &mut FrameCommands,
    generation: FrameGeneration,
    arm: &ArmRecording<'_>,
) -> Result<()> {
    let cb = commands
        .active()
        .filter(|frame| frame.key() == generation)
        .context("missing or stale ambient recording")?
        .command_buffer();
    validate_arm(arm)?;
    arm.list.retain_for_recording(commands, generation)?;
    arm.list_inline.retain_for_recording(commands, generation)?;
    unsafe {
        record_arm_into(device, cb, arm, &mut |owner| {
            commands.retain(generation, owner)
        })
    }
}

fn validate_arm(arm: &ArmRecording<'_>) -> Result<()> {
    ensure!(arm.clear.is_some(), "{} not lowered", PROGRAMS[0].name);
    let classify = arm
        .classify
        .context("ambient_map Classify16_32/64_128 not lowered")?;
    ensure!(
        arm.classified[0].is_some(),
        "ambient_map SkyClassified (args+0) not lowered"
    );
    ensure!(
        arm.classified[1].is_some(),
        "ambient_map SkyClassified (args+0x20) not lowered"
    );
    arm.args.validate()?;
    ensure!(
        arm.classify_groups != 0
            && arm.classify_groups <= arm.group_limits[0]
            && arm.classify_groups <= arm.group_limits[1],
        "ambient classify group count exceeds native limits"
    );
    ensure!(
        arm.list.access().root == arm.list_inline.access().root,
        "list view and inline root view belong to different grid roots"
    );
    if let Some(budget) = &classify.classify_budget {
        let binding = |v: vk::DescriptorBufferInfo| (v.buffer, v.offset, v.range);
        ensure!(
            binding(budget.args) == binding(arm.args.descriptor())
                && binding(budget.list) == binding(arm.list.descriptor())
                && binding(budget.list) == binding(arm.list_inline.descriptor()),
            "stale Classify args/list descriptor set"
        );
        ensure!(
            arm.classify_groups == budget.groups
                && budget.max_indirect_x <= u64::from(arm.group_limits[0])
                && arm.group_limits[2] >= 1,
            "Classify cannot guarantee valid indirect workgroup counts"
        );
    }
    Ok(())
}

/// Record the validated arm into `cb` (an open command buffer outside any
/// rendering scope). `retain` keeps an owner alive until the recording's fence.
/// The list view/root leases are the caller's to retain (the engine-side
/// binding types differ between the fixture and the active-recording route).
///
/// # Safety
/// See `record_arm`.
pub(crate) unsafe fn record_arm_into(
    device: &Device,
    cb: vk::CommandBuffer,
    arm: &ArmRecording<'_>,
    retain: &mut dyn FnMut(Arc<dyn Send + Sync>) -> Result<()>,
) -> Result<()> {
    validate_arm(arm)?;
    let (Some(clear), Some(classify)) = (arm.clear, arm.classify) else {
        bail!("ambient arm pipelines missing");
    };
    let [Some(first), Some(second)] = &arm.classified else {
        bail!("ambient SkyClassified owners missing");
    };
    use crate::startup_menu_emitters::DirectCompute;
    fn direct(pipe: &ComputePipe, limits: [u32; 3]) -> DirectCompute<'_> {
        DirectCompute {
            pipeline: pipe.pipeline,
            layout: pipe.layout,
            sets: std::slice::from_ref(&pipe.set),
            push: &[],
            limits,
        }
    }
    let clear_dispatch = direct(clear, arm.group_limits);
    let classify_dispatch = direct(classify, arm.group_limits);
    let clear_grid = [1, 1, 1];
    let classify_grid = [arm.classify_groups, arm.classify_groups, 1];
    clear_dispatch.validate(cb, clear_grid)?;
    classify_dispatch.validate(cb, classify_grid)?;
    retain(clear.clone())?;
    retain(classify.clone())?;
    retain(first.clone())?;
    retain(second.clone())?;
    retain(arm.args.owner.clone())?;

    let [before, after_clear, after_classify] = arm_barriers();
    let (between, output) = (between_sky_barrier(), arm_output_barrier());
    let fence = |b: vk::MemoryBarrier2<'_>| unsafe {
        device.cmd_pipeline_barrier2(
            cb,
            &vk::DependencyInfo::default().memory_barriers(std::slice::from_ref(&b)),
        )
    };

    unsafe {
        fence(before);
        clear_dispatch.encode(device, cb, clear_grid);
        fence(after_clear);
        classify_dispatch.encode(device, cb, classify_grid);
        fence(after_classify);
        first.bind(device, cb);
        device.cmd_dispatch_indirect(cb, arm.args.buffer, arm.args.offset);
        fence(between);
        second.bind(device, cb);
        device.cmd_dispatch_indirect(cb, arm.args.buffer, arm.args.offset + 0x20);
        fence(output);
    }
    Ok(())
}

/// Signal completion of a native compute generation on an engine lane of the
/// frame-completion ledger (`E3BED00` publication and timeline value).
///
/// # Safety
/// See `startup_cmd_recorders::submit_engine_lane`.
pub(crate) unsafe fn submit_on_lane(
    image: *mut u8,
    lane: usize,
    commands: &mut FrameCommands,
    generation: FrameGeneration,
) -> Result<sv_frame::startup_frame_commands::SubmittedFrame> {
    unsafe {
        sv_frame::startup_cmd_recorders::submit_engine_lane(
            image,
            lane,
            sv_frame::startup_cmd_recorders::BinarySync::default(),
            commands, generation,
        )
    }
}

// ---------------------------------------------------------------------------
// Engine inputs of the arm (read exactly as the stock arm does).

/// Selection read from engine state, before any console preparation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArmShape {
    pub quality: u32,
    pub classifier: u8,
    /// Mounted pass ordinals: ClassifyClear, Classify, classified at +0, +0x20.
    pub passes: [u8; 4],
    pub classify_groups: u32,
}

/// # Safety
/// `image` is the mapped title image and the effect/size objects are live.
pub(crate) unsafe fn arm_shape(image: usize) -> Result<ArmShape> {
    let at = |elf: u32| image + SHIFT + elf as usize;
    let read_u64 = |a: usize| -> usize { (unsafe { (a as *const u64).read_unaligned() }) as usize };
    let read_u32 = |a: usize| -> u32 { unsafe { (a as *const u32).read_unaligned() } };
    let read_u16 = |a: usize| -> u16 { unsafe { (a as *const u16).read_unaligned() } };
    let read_u8 = |a: usize| -> u8 { unsafe { (a as *const u8).read() } };
    // 02D75C29..5B: quality clamped to [0, 3] (cmovge 3, andn sign).
    let quality = (read_u32(at(*QUALITY)) as i32).clamp(0, 3) as u32;
    let classifier = read_u8(at(*QUALITY_TABLE) + 16 * quality as usize + 0xc);
    let effect = read_u64(at(*EFFECT));
    ensure!(effect != 0, "ambient_map effect is not published");
    let technique = read_u8(at(*TECHNIQUE_INDEX)) as usize;
    let words = read_u64(effect + 0xc68);
    let entries = read_u64(effect + 0xc70);
    ensure!(
        words != 0 && entries != 0,
        "ambient_map technique tables are null"
    );
    // bextr 0x90F: 9 bits from bit 15.
    let base = (read_u32(words + 4 * technique) >> 15) & 0x1ff;
    let pass = |k: u32| read_u8(entries + 24 * (base + k) as usize + 5);
    let c = u32::from(classifier);
    let passes = [pass(9), pass(7 + c), pass(0x0b + 2 * c), pass(0x0a + 2 * c)];
    // 02D75C9A..CC8: ((width >> mip) >> 1 + 7) >> 3, square dispatch.
    let source = read_u64(at(*SIZE_SOURCE));
    ensure!(source != 0, "ambient size source is not published");
    let descriptor = read_u64(source + 8);
    ensure!(descriptor != 0, "ambient size source has no descriptor");
    let width = u32::from(read_u16(descriptor + 0x38));
    let mip = (u32::from(read_u8(source + 0x12)) >> 1) & 0xf;
    let classify_groups = ((width >> mip) >> 1).wrapping_add(7) >> 3;
    Ok(ArmShape {
        quality,
        classifier,
        passes,
        classify_groups,
    })
}

// ---------------------------------------------------------------------------
// Arm entry.

#[path = "startup_ambient_prebuild.rs"]
mod prebuild;
pub(crate) use prebuild::{prepare, retire_device};

/// Early tile-list descriptor bookkeeping. The replacement arm acquires the
/// actual generation and records its storage dependency; this stock region
/// would otherwise try to use a console access identifier for the same view.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ambient_list_root_access(image: usize) -> u32 {
    if image == 0 { return STOP; }
    match grid::direct_binding(image, false) {
        Ok(None) => STOCK,
        Ok(Some(_)) => NATIVE,
        Err(e) => {
            eprintln!("SkylineVice ambient list access: {e:#}");
            STOP
        }
    }
}

/// Early stock `+8` dereference is safe only when the args alias is stock.
/// # Safety
/// Installed only at 02D759CC with the live title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ambient_args_access(image: usize) -> u32 {
    if image == 0 {
        return STOP;
    }
    match grid::direct_args_binding(image) {
        Ok(None) => STOCK,
        Ok(Some(_)) => NATIVE,
        Err(e) => {
            eprintln!("SkylineVice ambient args access: {e:#}");
            STOP
        }
    }
}

// ---------------------------------------------------------------------------
// Live frame constants (captured where the engine produces them).

#[cfg(test)]
static FORCE_NATIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const LIVE_BYTES: usize = 0x120;
/// `03184B3A..03184C03`: console access bookkeeping + the copy builder call
/// that uploads the 0x120-byte payload of `[rbp-0x760]` into `D0B54A8`.
pub(crate) static LIVE_UPLOAD: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeLiveWindowAnchor9") as u32);
pub(crate) static LIVE_UPLOAD_JOIN: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("AmbientComputeLiveJoin") as u32);
const LIVE_PAYLOAD_BELOW_RBP: usize = 0x760;

/// One frame's `D0B54A8` payload, copied at the engine's upload phase.
struct LivePayload {
    bytes: [u8; LIVE_BYTES],
}
static LIVE: Mutex<std::collections::BTreeMap<usize, LivePayload>> =
    Mutex::new(std::collections::BTreeMap::new());

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// The width the engine writes at payload `+0xC` (`0318459A..031845C3`): the
/// `D0B54E8` descriptor width shifted by its mip, at least 1.
unsafe fn authored_width(image: usize) -> Result<u32> {
    let source = unsafe { rd::<usize>(image + SHIFT + *SIZE_SOURCE as usize) };
    ensure!(source != 0, "ambient size source is not published");
    let descriptor = unsafe { rd::<usize>(source + 8) };
    ensure!(descriptor != 0, "ambient size source has no descriptor");
    let width = u32::from(unsafe { rd::<u16>(descriptor + 0x38) });
    let mip = (u32::from(unsafe { rd::<u8>(source + 0x12) }) >> 1) & 0xf;
    Ok((width >> mip).max(1))
}

/// Snapshot the payload the engine is about to upload to `D0B54A8`.
///
/// # Safety
/// `image` is the mapped title image; `frame` is the guest RBP of `03180380`
/// at `03184B3A`, where `[rbp-0x760, +0x120)` is the complete payload.
unsafe fn capture_live(image: usize, frame: usize) -> Result<()> {
    let mut bytes = [0u8; LIVE_BYTES];
    unsafe {
        std::ptr::copy_nonoverlapping(
            (frame - LIVE_PAYLOAD_BELOW_RBP) as *const u8,
            bytes.as_mut_ptr(),
            LIVE_BYTES,
        );
    }
    let width = u32::from_le_bytes(bytes[0xc..0x10].try_into().unwrap());
    ensure!(
        width == unsafe { authored_width(image)? },
        "ambient payload width {width} is not the engine's D0B54E8 width: wrong capture phase"
    );
    LIVE.lock()
        .map_err(|_| anyhow::anyhow!("ambient live payload lock poisoned"))?
        .insert(image, LivePayload { bytes });
    Ok(())
}

/// Capture the admitted upload using the scheduler’s current owner probe.
/// The probe is called at the stock gate, before touching guest TLS/frame memory.
pub(crate) unsafe fn capture_ambient_upload(
    image: usize,
    frame: usize,
    tls: usize,
    has_ambient_owner: impl FnOnce(usize) -> bool,
) -> u32 {
    // A native row-189 A8 allocation alone does not opt into the ambient arm.
    // While the arm is off, replay the whole stock upload without touching TLS,
    // frame memory, the dirty byte, or the capture bank.
    #[cfg(not(test))]
    let admitted = grid::ambient_arm_admitted(image);
    #[cfg(test)]
    let admitted = FORCE_NATIVE.load(std::sync::atomic::Ordering::Relaxed);
    if !admitted {
        return STOCK;
    }
    if image == 0 || frame == 0 || tls == 0 {
        return STOP;
    }
    if !has_ambient_owner(image) {
        return STOCK;
    }
    let result = std::panic::catch_unwind(|| unsafe {
        // The stock path sets `byte [ctx+0x12124] = 1` (ctx = [fs:-0x28]) at
        // 03184B75 and 03184BBF before the skipped upload; keep that effect.
        let ctx = rd::<usize>(tls - 0x28);
        ensure!(ctx != 0, "no renderer context at TLS-0x28 for the upload");
        capture_live(image, frame)?;
        ((ctx + 0x12124) as *mut u8).write(1);
        Ok::<(), anyhow::Error>(())
    });
    match result {
        Ok(Ok(())) => NATIVE,
        Ok(Err(e)) => {
            eprintln!("SkylineVice ambient live upload stopped: {e:#}");
            STOP
        }
        Err(_) => STOP,
    }
}

fn take_live(image: usize) -> Result<[u8; LIVE_BYTES]> {
    LIVE.lock()
        .map_err(|_| anyhow::anyhow!("ambient live payload lock poisoned"))?
        .remove(&image)
        .map(|live| live.bytes)
        .context("D0B54A8 was not uploaded this frame (03184B3A capture missing)")
}

pub(crate) fn clear_live() {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn native_cells(image: usize) -> bool {
    [*ROOT_LIST, *VIEW_LIST, *ROOT_ARGS, *VIEW_ARGS]
        .into_iter()
        .any(|elf| grid::identity(Cell { image, elf }).is_some())
}

// ---------------------------------------------------------------------------
// Production assembly (active recording, engine owners). Not part of the
// device-only fixtures.

#[cfg(not(test))]
struct OwnedView {
    device: Device,
    handle: vk::ImageView,
}
#[cfg(not(test))]
impl Drop for OwnedView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.handle, None) }
    }
}

/// Engine inputs of one arm execution, resolved in stock order. Any input
/// without a native owner is a focused error naming it.
#[cfg(not(test))]
struct ArmInputs {
    shape: ArmShape,
    payload: [u8; LIVE_BYTES],
    camera: ClassifyCameraOrigin,
    table: ClassifyTableWords,
    luminance: Arc<crate::startup_luminance_resources::LuminanceBuffer>,
    frame_row_728: u32,
    block_words: [u32; 3],
}

#[cfg(not(test))]
unsafe fn arm_inputs(image: usize, tls: usize) -> Result<ArmInputs> {
    ensure!(tls != 0, "missing guest TLS for the ambient arm");
    let shape = unsafe { arm_shape(image)? };
    ensure!(
        shape.classifier <= 1
            && shape.passes
                == [
                    9,
                    7 + shape.classifier,
                    0x0b + 2 * shape.classifier,
                    0x0a + 2 * shape.classifier,
                ],
        "unexpected ambient_map pass selection {shape:?}"
    );
    let payload = take_live(image)?;
    let ctx = unsafe { rd::<usize>(tls - 0x28) };
    ensure!(ctx != 0, "no renderer context at TLS-0x28");
    // SRT+0x30: the bound camera block (0013799D/001379A5 publish it).
    let semantic = usize::from(unsafe { rd::<u16>(image + SHIFT + sv_core::sym!("AmbientLiveUploadSemantic")) });
    ensure!(semantic != 0, "camera block semantic 07487391 is unresolved");
    let slot = semantic >> 2;
    let block = unsafe { rd::<usize>(ctx + 0x5540 + 8 * slot) };
    ensure!(
        block != 0 && unsafe { rd::<u16>(ctx + 0x7080 + 2 * slot) } == 0x1e0,
        "the 0x1E0-byte camera block is not bound in this context"
    );
    let camera = ClassifyCameraOrigin::from_published_block(unsafe {
        [rd::<u32>(block + 0xc0), rd::<u32>(block + 0xc4)]
    });
    let table = unsafe { ClassifyTableWords::at_frame_publish(image)? };
    // table+0x60: the average-luminance ring element the frame binder chose.
    let ring = unsafe { rd::<u32>(image + SHIFT + sv_core::sym!("AmbientLiveUploadRingIndex")) } as usize;
    ensure!(ring < 2, "luminance ring index {ring} out of range");
    let luminance = crate::startup_luminance_resources::luminance_buffer(
        image,
        0x38 + 8 * ring,
    )?
    .with_context(|| format!("luminance buffer {:#x} has no native owner", 0x38 + 8 * ring))?;
    // table+0x80: the rotating frame-constant row of this thread's phase.
    let phase = usize::from(unsafe { rd::<u8>(tls - 324) })
        + usize::from(unsafe { rd::<u8>(tls - 1016) });
    let frame_row_728 = unsafe { rd::<u32>(image + SHIFT + sv_core::sym!("AmbientLiveUploadFrameRows") + 2044 * phase + 0x728) };
    // table+0xb60: the engine CPU block BE3CE20.
    let base = image + SHIFT + sv_core::sym!("MenuWitnessR56MenuN5Operand0BE3CE20");
    let block_words = unsafe { [rd::<u32>(base + 0xadc), rd::<u32>(base + 0xae0), rd::<u32>(base + 0xb10)] };
    Ok(ArmInputs {
        shape,
        payload,
        camera,
        table,
        luminance,
        frame_row_728,
        block_words,
    })
}

/// First unmet operation of the native arm, or `Ok` after the whole arm was
/// recorded into the active frame.
#[cfg(not(test))]
unsafe fn native_arm(image: usize, tls: usize) -> Result<()> {
    use crate::startup_reader_chokes::{self as chokes, ImageUse, NativeBinding};
    let list = grid::direct_binding(image, false)?
        .context("native list alias D0B5538 is not published")?;
    let root =
        grid::direct_binding(image, true)?.context("native list root D0B5510 is not published")?;
    let args = ArgsRange::from_binding(
        grid::direct_args_binding(image)?.context("ambient args D0B5518/D0B5540 are not published")?,
    )?;
    // A Binding is not Clone: take fresh leases of the same exact roots.
    let list_lease = grid::direct_binding(image, false)?
        .context("list alias vanished")?
        .into_frame_lease();
    let root_lease = grid::direct_binding(image, true)?
        .context("list root vanished")?
        .into_frame_lease();
    let inputs = unsafe { arm_inputs(image, tls)? };
    let shape = inputs.shape;
    let ambient_width = u32::from_le_bytes(inputs.payload[0xc..0x10].try_into().unwrap());

    // Sampled `25C9B0D4` (id BE453D0): BE45A28, created at 06418B02 (format 0x1A).
    let wrapper = unsafe { rd::<usize>(image + SHIFT + sv_core::sym!("AmbientLiveUploadWrapperCell")) };
    ensure!(wrapper != 0, "sky texture BE45A28 is not published");
    ensure!(
        unsafe { rd::<u8>(wrapper + 0x13) } == 0x1a,
        "sky texture BE45A28 is not engine format 0x1A"
    );
    let backing = unsafe { rd::<usize>(wrapper + 8) };
    ensure!(backing != 0, "sky texture has no backing");
    let texture = chokes::resolve_binding(image, unsafe { rd::<usize>(backing + 0x28) })?
        .context("sky texture BE45A28 is a stock texture")?;
    // Output UAV `[D0B5520]`: default alias of `[D0B54E8]`'s backing (format 0x0A).
    let output_object = unsafe { rd::<usize>(image + SHIFT + *SIZE_SOURCE as usize) };
    ensure!(
        output_object != 0 && unsafe { rd::<u8>(output_object + 0x13) } == 0x0a,
        "ambient output texture D0B54E8 is not engine format 0x0A"
    );
    let uav_record = unsafe { rd::<usize>(image + SHIFT + sv_core::sym!("AmbientLiveUploadUavRecord")) };
    ensure!(uav_record != 0, "ambient output alias D0B5520 is not published");
    let uav = chokes::resolve_binding(image, uav_record)?
        .context("ambient output alias D0B5520 is a stock view")?;
    let (
        NativeBinding::Image {
            image: tex_image,
            format: tex_format,
            usage: tex_usage,
            range: tex_range,
            lease: tex_lease,
            ..
        },
        NativeBinding::Image {
            image: uav_image,
            format: uav_format,
            usage: uav_usage,
            range: uav_range,
            lease: uav_lease,
            ..
        },
    ) = (&texture, &uav)
    else {
        bail!("ambient Sky images resolved to buffers");
    };
    let engine_format = |code: u8| {
        sv_vkcore::vk_formats::engine_format_to_vk(code, 0)
            .map(|f| f.format)
            .with_context(|| format!("engine format {code:#x} has no Vulkan mapping"))
    };
    ensure!(
        *tex_format == engine_format(0x1a)? && tex_usage.contains(vk::ImageUsageFlags::SAMPLED),
        "sky texture format/usage {tex_format:?} {tex_usage:?}"
    );
    ensure!(
        *uav_format == engine_format(0x0a)?
            && *uav_format == vk::Format::R16G16B16A16_SFLOAT
            && uav_usage.contains(vk::ImageUsageFlags::STORAGE)
            && uav_range.layer_count >= 7,
        "ambient output format/usage/layers {uav_format:?} {uav_usage:?} {}",
        uav_range.layer_count
    );

    // Device objects first (the device lock must not nest the recorder's).
    struct Built {
        clear: Arc<ComputePipe>,
        classify: Arc<ComputePipe>,
        classified: [Arc<dyn SkyClassified>; 2],
        group_limits: [u32; 3],
    }
    let built = sv_vkcore::vk_device::with_startup_device(|instance, physical, device| {
        let bank = prebuild::lookup(image, device)?;
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let mut a8 = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                LIVE_BYTES as u64,
                vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        };
        unsafe { a8.write_full(&inputs.payload)? };
        let a8 = Arc::new(a8);
        let clear = unsafe { ComputePipe::allocate(Arc::clone(&bank.clear), Vec::new())? };
        unsafe { clear.write(&[args.descriptor()])? };
        let classify = unsafe {
            bind_classify(
                Arc::clone(&bank.classify[shape.classifier as usize]),
                &memory,
                shape.passes[1],
                args.descriptor(),
                list.descriptor(),
                a8.clone(),
                ambient_width,
                inputs.camera,
                inputs.table,
            )?
        };
        let make_view = |ty, layers, image, format, range: &vk::ImageSubresourceRange| -> Result<Arc<OwnedView>> {
            let info = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(ty)
                .format(format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: range.base_mip_level,
                    level_count: 1,
                    base_array_layer: range.base_array_layer,
                    layer_count: layers,
                });
            let handle = unsafe { device.create_image_view(&info, None) }?;
            Ok(Arc::new(OwnedView {
                device: device.clone(),
                handle,
            }))
        };
        let tex_owner = make_view(vk::ImageViewType::TYPE_2D, 1, *tex_image, *tex_format, tex_range)?;
        let uav_owner = make_view(
            vk::ImageViewType::TYPE_2D_ARRAY,
            7,
            *uav_image,
            *uav_format,
            uav_range,
        )?;
        let make = |index: usize| -> Result<Arc<dyn SkyClassified>> {
            let pass = shape.passes[2 + index];
            let executable = bank.sky_pass(pass)?;
            let dispatch = unsafe {
                bind_sky(
                    device,
                    &memory,
                    executable,
                    root.descriptor(),
                    &SkyConstants {
                        camera: inputs.camera,
                        ambient: a8.clone(),
                        luminance: (inputs.luminance.range(), inputs.luminance.clone()),
                        frame_row_728: inputs.frame_row_728,
                        block_words: inputs.block_words,
                    },
                    SkyImages {
                        texture: (tex_owner.handle, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                        uav: (uav_owner.handle, vk::ImageLayout::GENERAL),
                        keep: vec![
                            tex_owner.clone(),
                            uav_owner.clone(),
                            tex_lease.clone(),
                            uav_lease.clone(),
                        ],
                    },
                )?
            };
            Ok(dispatch)
        };
        Ok(Built {
            clear,
            classify,
            classified: [make(0)?, make(1)?],
            group_limits: limits.max_compute_work_group_count,
        })
    })?;
    let arm = ArmRecording {
        clear: Some(&built.clear),
        classify: Some(&built.classify),
        classified: built.classified.clone().map(Some),
        classify_groups: shape.classify_groups,
        list: &list,
        list_inline: &root,
        args: &args,
        group_limits: built.group_limits,
    };
    validate_arm(&arm)?;
    let mut leases = vec![list_lease, root_lease];
    chokes::with_recording(image, &mut |rec| {
        chokes::use_image(rec, image, &texture, ImageUse::Sampled)?;
        chokes::use_image(rec, image, &uav, ImageUse::Storage)?;
        for lease in leases.drain(..) {
            (rec.retain)(lease)?;
        }
        unsafe { record_arm_into(rec.device, rec.command, &arm, &mut |owner| (rec.retain)(owner)) }
    })?;
    chokes::adopt_layout(
        image,
        *uav_image,
        vk::ImageLayout::GENERAL,
        vk::PipelineStageFlags2::COMPUTE_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_WRITE,
    )?;
    Ok(())
}

#[cfg(test)]
unsafe fn native_arm(_image: usize, _tls: usize) -> Result<()> {
    bail!("the active-recording route is not part of the device fixtures")
}

/// Arm detour at ELF `02D75B5E`. 0 = stock arm, 1 = recorded natively (resume
/// at `02D75ECB`), 2 = focused stop.
///
/// # Safety
/// Called only from the installed thunk with the live mapped image, the live
/// pass-context wrapper and guest TLS (`fs:0`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ambient_grid_arm(
    image: usize,
    wrapper: usize,
    tls: usize,
) -> u32 {
    if image == 0 || wrapper == 0 {
        return STOP;
    }
    let mode = unsafe { ((image + SHIFT + *MODE as usize) as *const u8).read() };
    if mode != 1 {
        return STOP; // The thunk is placed after the stock mode test.
    }
    if !native_cells(image) {
        return STOCK;
    }
    // The native roots do not carry console descriptors. The stock arm may
    // not run for them even when their CPU shell publications are non-null.
    match std::panic::catch_unwind(|| unsafe { native_arm(image, tls) }) {
        Ok(Ok(())) => NATIVE,
        Ok(Err(e)) => {
            eprintln!("SkylineVice ambient grid arm stopped: {e:#}");
            STOP
        }
        Err(_) => STOP,
    }
}

/// Local retail fixture shared by the ambient tests: the `ambient_map` effect of the mounted full FXDB
/// (`None` when no shader archive is configured).
#[cfg(test)]
pub(crate) fn mounted_ambient_map_for_test() -> Option<Arc<EffectReadiness>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = sv_core::dump::open_shaders_rpf_for_test()?;
    file.seek(SeekFrom::Start(0x40000)).ok()?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes).ok()?;
    let p = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = sv_effects::startup_effect_db::decode_mode_one(
        sv_effects::startup_effect_db::MountedMember {
            expected_path: p,
            opened_path: p,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )
    .ok()?;
    EffectReadiness::build_for_effect(Arc::new(catalog), false, "ambient_map")
        .ok()
        .map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_vkcore::vk_buffers::OwnedBuffer;
    use crate::startup_prim_typedgrid::{Bank, Geometry, Recipe, ViewKind};

    #[test]
    fn mounted_programs_and_classify_clear_semantics() {
        let Some(readiness) = mounted_ambient_map_for_test() else {
            eprintln!("local shaders.rpf not present; skipped");
            return;
        };
        let programs = resolve(&readiness).unwrap();
        let decoded = decode_classify_clear(programs.code[CLASSIFY_CLEAR]).unwrap();
        assert_eq!(
            decoded,
            ClassifyClear {
                srt_offset: 0,
                offsets: [0, 0x20],
                words: [0, 1, 1]
            }
        );
        // Mutations in memory only: a changed store offset or count is refused.
        let mut code = programs.code[CLASSIFY_CLEAR].to_vec();
        code[0x24] ^= 0x04;
        assert!(decode_classify_clear(&code).is_err());
        let mut code = programs.code[CLASSIFY_CLEAR].to_vec();
        code[0x1a] = 0x78; // store_dwordx4 instead of x3
        assert!(decode_classify_clear(&code).is_err());
        let spirv = lower_classify_clear(&decoded, [1, 1, 1]).unwrap();
        assert_eq!(spirv[0], 0x0723_0203);
        assert!(lower_classify_clear(&decoded, [64, 1, 1]).is_err());
    }

    #[test]
    fn classify_decodes_both_programs() -> Result<()> {
        if sv_core::dump::open_shaders_rpf_for_test().is_none() {
            return Ok(());
        }
        let readiness = mounted_ambient_map_for_test().context("local shaders.rpf required")?;
        let programs = resolve(&readiness)?;
        for (index, pass) in [(1, 7), (2, 8)] {
            let code = programs.code[index];
            let decoded = decode_classify(code, pass)?;
            assert!(lower_classify(&decoded, [8, 8, 1])?.len() > 1000);
            let mut corrupted = code.to_vec();
            corrupted[0] ^= 1;
            assert!(decode_classify(&corrupted, pass).is_err());
        }
        Ok(())
    }

    #[test]
    fn live_upload_captures_the_engine_payload() {
        use std::sync::atomic::Ordering;
        let mut image = vec![0u8; SHIFT + *SIZE_SOURCE as usize + 0x100];
        let base = image.as_mut_ptr() as usize;
        let put = |a: usize, v: &[u8]| unsafe {
            std::ptr::copy_nonoverlapping(v.as_ptr(), a as *mut u8, v.len())
        };
        // D0B54E8 -> source object (+8 descriptor, +0x12 mip bits); width at descriptor+0x38.
        let mut object = vec![0u8; 0x100];
        let mut descriptor = vec![0u8; 0x100];
        let (obj, desc) = (object.as_mut_ptr() as usize, descriptor.as_mut_ptr() as usize);
        put(obj + 8, &desc.to_le_bytes());
        put(obj + 0x12, &[1 << 1]); // mip 1
        put(desc + 0x38, &64u16.to_le_bytes());
        put(base + SHIFT + *SIZE_SOURCE as usize, &obj.to_le_bytes());
        // Guest frame: payload at RBP-0x760; TLS-0x28 -> renderer context.
        let mut stack = vec![0u8; 0x900];
        let frame = stack.as_mut_ptr() as usize + 0x800;
        let payload: Vec<u8> = (0..LIVE_BYTES).map(|i| (i * 7 + 1) as u8).collect();
        let mut payload = payload;
        payload[0xc..0x10].copy_from_slice(&32u32.to_le_bytes()); // 64 >> 1
        put(frame - 0x760, &payload);
        let mut ctx = vec![0u8; 0x13000];
        let mut tls_block = vec![0u8; 0x100];
        let tls = tls_block.as_mut_ptr() as usize + 0x80;
        put(tls - 0x28, &(ctx.as_mut_ptr() as usize).to_le_bytes());
        FORCE_NATIVE.store(false, Ordering::Relaxed);
        assert_eq!(unsafe { capture_ambient_upload(base, frame, tls, |_| true) }, STOCK);
        assert!(take_live(base).is_err());
        FORCE_NATIVE.store(true, Ordering::Relaxed);
        // Wrong width: the capture phase is refused (focused stop), nothing retained.
        put(frame - 0x760 + 0xc, &31u32.to_le_bytes());
        assert_eq!(unsafe { capture_ambient_upload(base, frame, tls, |_| true) }, STOP);
        assert!(take_live(base).is_err());
        put(frame - 0x760 + 0xc, &32u32.to_le_bytes());
        assert_eq!(unsafe { capture_ambient_upload(base, frame, tls, |_| true) }, NATIVE);
        assert_eq!(ctx[0x12124], 1, "stock dirty byte kept");
        assert_eq!(take_live(base).unwrap().as_slice(), payload.as_slice());
        assert!(take_live(base).is_err(), "one capture per upload");
        // No context: stop, never a null write.
        put(tls - 0x28, &0usize.to_le_bytes());
        assert_eq!(unsafe { capture_ambient_upload(base, frame, tls, |_| true) }, STOP);
        FORCE_NATIVE.store(false, Ordering::Relaxed);
        clear_live();
        drop((image, object, descriptor, stack, ctx, tls_block));
    }

    #[test]
    fn arm_shape_reads_engine_selection() {
        // Sparse image covering the cells the arm reads.
        let len = SHIFT + *EFFECT as usize + 0x200;
        let mut image = vec![0u8; len];
        let base = image.as_mut_ptr() as usize;
        let mut object = vec![0u8; 0x2000];
        let obj = object.as_mut_ptr() as usize;
        let put = |a: usize, v: &[u8]| unsafe {
            std::ptr::copy_nonoverlapping(v.as_ptr(), a as *mut u8, v.len())
        };
        let cell = |elf: u32| base + SHIFT + elf as usize;
        // Effect object at obj: +C68 words, +C70 pass entries.
        put(obj + 0xc68, &(obj + 0x100).to_le_bytes());
        put(obj + 0xc70, &(obj + 0x400).to_le_bytes());
        put(obj + 0x100, &(0u32).to_le_bytes()); // technique word 0x14000001 -> base 0
        put(obj + 0x100, &0x1400_0001u32.to_le_bytes());
        for k in 0..20usize {
            put(obj + 0x400 + 24 * k + 5, &[k as u8]);
        }
        // Size source at obj+0x1000 with descriptor at obj+0x1800.
        put(obj + 0x1008, &(obj + 0x1800).to_le_bytes());
        put(obj + 0x1012, &[2 << 1]); // mip 2
        put(obj + 0x1838, &512u16.to_le_bytes());
        put(cell(*EFFECT), &obj.to_le_bytes());
        put(cell(*SIZE_SOURCE), &(obj + 0x1000).to_le_bytes());
        put(cell(*QUALITY), &7u32.to_le_bytes()); // clamps to 3
        put(cell(*QUALITY_TABLE) + 16 * 3 + 0xc, &[1]);
        let shape = unsafe { arm_shape(base) }.unwrap();
        assert_eq!(
            shape,
            ArmShape {
                quality: 3,
                classifier: 1,
                passes: [9, 8, 13, 12],
                classify_groups: (512 / 4 / 2 + 7) / 8,
            }
        );
        put(cell(*QUALITY), &(-5i32).to_le_bytes());
        put(cell(*QUALITY_TABLE) + 0xc, &[0]);
        let shape = unsafe { arm_shape(base) }.unwrap();
        assert_eq!((shape.quality, shape.passes), (0, [9, 7, 11, 10]));
        // Stock grid cells: the arm entry keeps stock without reading further.
        put(cell(*MODE), &[1]);
        assert_eq!(unsafe { skylinevice_ambient_grid_arm(base, 1, 0) }, STOCK);
        put(cell(*MODE), &[0]);
        assert_eq!(unsafe { skylinevice_ambient_grid_arm(base, 1, 0) }, STOP);
        drop(object);
    }

    // Fixture-only consumers (not title programs) that exercise the recorded
    // barrier chain and both indirect records. Classify stand-in: 8x8x1,
    // idx = atomicAdd(args[0], 1); list[idx] = gid.x | gid.y << 16.
    fn fixture_classify() -> Vec<u32> {
        let mut m = Module::default();
        let uint = m.global(op::TYPE_INT, &[32, 0]);
        let uvec3 = m.global(op::TYPE_VECTOR, &[uint, 3]);
        let (args, element) = m.storage_words(uint, 0);
        let (list, _) = m.storage_words(uint, 1);
        let input = m.global(op::TYPE_POINTER, &[INPUT, uvec3]);
        let gid = m.id();
        m.globals.extend([(4 << 16) | 59, input, gid, INPUT]);
        m.decorate(&[gid, 11, 28]); // GlobalInvocationId
        let zero = m.constant(uint, 0);
        let one = m.constant(uint, 1);
        let sixteen = m.constant(uint, 16);
        let main = m.begin_main();
        let g = m.value(op::LOAD, uvec3, &[gid]);
        let x = m.value(op::COMPOSITE_EXTRACT, uint, &[g, 0]);
        let y = m.value(op::COMPOSITE_EXTRACT, uint, &[g, 1]);
        let counter = m.value(op::ACCESS_CHAIN, element, &[args, zero, zero]);
        let index = m.value(op::ATOMIC_I_ADD, uint, &[counter, one, zero, one]);
        let high = m.value(op::SHIFT_LEFT_LOGICAL, uint, &[y, sixteen]);
        let packed = m.value(op::BITWISE_OR, uint, &[x, high]);
        let slot = m.value(op::ACCESS_CHAIN, element, &[list, zero, index]);
        m.emit(op::STORE, &[slot, packed]);
        m.finish(main, [8, 8, 1], &[gid])
    }

    // Classified stand-in: 1x1x1 per listed tile; out[x + y * width] += marker.
    fn fixture_consumer(width: u32, marker: u32) -> Vec<u32> {
        let mut m = Module::default();
        let uint = m.global(op::TYPE_INT, &[32, 0]);
        let uvec3 = m.global(op::TYPE_VECTOR, &[uint, 3]);
        let (list, element) = m.storage_words(uint, 0);
        let (out, _) = m.storage_words(uint, 1);
        let input = m.global(op::TYPE_POINTER, &[INPUT, uvec3]);
        let wg = m.id();
        m.globals.extend([(4 << 16) | 59, input, wg, INPUT]);
        m.decorate(&[wg, 11, 26]); // WorkgroupId
        let zero = m.constant(uint, 0);
        let one = m.constant(uint, 1);
        let sixteen = m.constant(uint, 16);
        let mask = m.constant(uint, 0xffff);
        let w = m.constant(uint, width);
        let mark = m.constant(uint, marker);
        let main = m.begin_main();
        let g = m.value(op::LOAD, uvec3, &[wg]);
        let i = m.value(op::COMPOSITE_EXTRACT, uint, &[g, 0]);
        let at = m.value(op::ACCESS_CHAIN, element, &[list, zero, i]);
        let v = m.value(op::LOAD, uint, &[at]);
        let x = m.value(op::BITWISE_AND, uint, &[v, mask]);
        let y = m.value(op::SHIFT_RIGHT_LOGICAL, uint, &[v, sixteen]);
        let row = m.value(op::I_MUL, uint, &[y, w]);
        let tile = m.value(op::I_ADD, uint, &[x, row]);
        let target = m.value(op::ACCESS_CHAIN, element, &[out, zero, tile]);
        m.value(op::ATOMIC_I_ADD, uint, &[target, one, zero, mark]);
        m.finish(main, [1, 1, 1], &[wg])
    }

    struct CpuClassify {
        blocks: ([u32; 2], [u32; 72], [u32; 2]),
        args: [u32; 16],
        list: Vec<u32>,
    }
    impl ClassifyMachine for CpuClassify {
        type Word = u32;
        fn imm(&mut self, value: u32) -> u32 {
            value
        }
        fn load(&mut self, block: ConstBlock, word: u32) -> Result<u32> {
            Ok(match block {
                ConstBlock::Shared => self.blocks.0[(word - 48) as usize],
                ConstBlock::Ambient => self.blocks.1[word as usize],
                ConstBlock::Table => self.blocks.2[usize::from(word == 0x6dc / 4)],
            })
        }
        fn alu(&mut self, op: Alu, a: u32, b: u32, c: u32) -> u32 {
            let [x, y, z] = [a, b, c].map(f32::from_bits);
            use Alu::*;
            match op {
                Mov => a,
                Neg => a ^ 0x80000000,
                IToFHalf => ((a as i32 as f32) * 0.5).to_bits(),
                UToF => (a as f32).to_bits(),
                FToU => x as u32,
                Rcp => (1.0 / x).to_bits(),
                FAdd => (x + y).to_bits(),
                FSub => (x - y).to_bits(),
                FMul => (x * y).to_bits(),
                Mad => (x * y + z).to_bits(),
                Max => x.max(y).to_bits(),
                Max3 => x.max(y).max(z).to_bits(),
                Lt => u32::from(x < y),
                Le => u32::from(x <= y),
                Gt => u32::from(x > y),
                Ge => u32::from(x >= y),
                UGe => u32::from(a >= b),
                Select => {
                    if c != 0 {
                        b
                    } else {
                        a
                    }
                }
                Shl => a << b,
                Shr => a >> b,
                ShlAdd => (a << b).wrapping_add(c),
                ShlOr => (a << b) | c,
                Or => a | b,
                And => a & b,
                Mul => a.wrapping_mul(b),
                MulHi => ((u64::from(a) * u64::from(b)) >> 32) as u32,
                Add => a.wrapping_add(b),
                Sub => a.wrapping_sub(b),
                AddCi => a.wrapping_add(b).wrapping_add(c),
            }
        }
        fn atomic(&mut self, byte: u32, add: u32) -> Result<u32> {
            ensure!(matches!(byte, 0 | 32), "bad CPU indirect slot");
            let dst = &mut self.args[(byte / 4) as usize];
            let old = *dst;
            *dst = dst.wrapping_add(add);
            Ok(old)
        }
        fn store(&mut self, index: u32, value: u32) -> Result<()> {
            let dst = self
                .list
                .get_mut(index as usize)
                .context("CPU Classify wrote out of range")?;
            ensure!(
                *dst == u32::MAX,
                "CPU Classify wrote the same list element twice"
            );
            *dst = value;
            Ok(())
        }
    }

    unsafe fn classify_readback(
        device: &Device,
        physical: vk::PhysicalDevice,
        instance: &ash::Instance,
        family: u32,
        programs: &ArmPrograms<'_>,
    ) -> Result<()> {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let uniform = vk::BufferUsageFlags::UNIFORM_BUFFER;
        let groups = 2;
        let side = groups * 8;
        let list_count = 2 * side * side;
        let camera = ClassifyCameraOrigin::new([-512.0, 0.0], [0, 0]);
        let table = ClassifyTableWords::from_engine_bounds([-1, 2]);
        let mut words = [0u32; 72];
        words[3] = 2 * side;
        words[20 + 6] = (0.25f32).to_bits(); // +104, first texel extent
        words[21 + 6] = (0.25f32).to_bits();
        for (off, value) in [
            (160, -1.0f32),
            (164, 1.0),
            (256, -768.0),
            (260, -768.0),
            (264, 768.0),
            (268, 768.0),
        ] {
            words[off / 4] = value.to_bits();
        }
        unsafe {
            let mut ambient = OwnedBuffer::allocate(device, &memory, 0x120, uniform, host)?;
            let bytes = words
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>();
            ambient.write_full(&bytes)?;
            let ambient = Arc::new(ambient);
            let mut args = OwnedBuffer::allocate(
                device,
                &memory,
                64,
                storage | vk::BufferUsageFlags::INDIRECT_BUFFER,
                host,
            )?;
            let mut list =
                OwnedBuffer::allocate(device, &memory, u64::from(4 * list_count), storage, host)?;
            let info = |b: &OwnedBuffer, size| {
                vk::DescriptorBufferInfo::default()
                    .buffer(b.handle())
                    .range(size)
            };
            let args_info = info(&args, 64);
            let list_info = info(&list, u64::from(4 * list_count));
            let clear = classify_clear_pipe(device, programs)?;
            clear.write(&[args_info])?;
            let queue = device.get_device_queue(family, 0);
            let mut frames = FrameCommands::new(device, queue, family)?;
            let a = args.map_coherent()?.cast::<u32>();
            let l = list.map_coherent()?.cast::<u32>();
            for (pass, index) in [(7, 1), (8, 2)] {
                a.write_bytes(0xa5, 16);
                l.write_bytes(0xff, list_count as usize);
                let classify = classify_pipe(
                    device,
                    &memory,
                    programs,
                    pass,
                    args_info,
                    list_info,
                    ambient.clone(),
                    words[3],
                    camera,
                    table,
                )?;
                let frame = frames.begin(0)?.context("classify readback frame")?;
                let cb = frame.command_buffer();
                let dep = |barrier: vk::MemoryBarrier2<'_>| {
                    device.cmd_pipeline_barrier2(
                        cb,
                        &vk::DependencyInfo::default()
                            .memory_barriers(std::slice::from_ref(&barrier)),
                    )
                };
                clear.bind(device, cb);
                device.cmd_dispatch(cb, 1, 1, 1);
                dep(arm_barriers()[1]);
                classify.bind(device, cb);
                device.cmd_dispatch(cb, groups, groups, 1);
                dep(barrier(
                    vk::PipelineStageFlags2::COMPUTE_SHADER,
                    vk::AccessFlags2::SHADER_STORAGE_WRITE,
                    vk::PipelineStageFlags2::HOST,
                    vk::AccessFlags2::HOST_READ,
                ));
                let submitted = frames.submit(frame.key(), Default::default())?;
                assert!(frames.wait_complete(submitted, 10_000_000_000)?);
                let gpu_args = std::slice::from_raw_parts(a, 16);
                let gpu_list = std::slice::from_raw_parts(l, list_count as usize);
                let decoded = decode_classify(programs.code[index], pass as usize)?;
                let mut cpu = CpuClassify {
                    blocks: (camera.words(), words, table.words()),
                    args: [0xa5a5a5a5; 16],
                    list: vec![u32::MAX; list_count as usize],
                };
                cpu.args[..3].copy_from_slice(&[0, 1, 1]);
                cpu.args[8..11].copy_from_slice(&[0, 1, 1]);
                for y in 0..side {
                    for x in 0..side {
                        decoded.execute(&mut cpu, [x / 8, y / 8], [x % 8, y % 8])?;
                    }
                }
                assert_eq!(gpu_args, &cpu.args, "pass {pass} indirect counters");
                let n = (side * side) as usize;
                for (cpu, gpu) in cpu.list.chunks(n).zip(gpu_list.chunks(n)) {
                    let mut gpu = gpu.to_vec();
                    let mut cpu = cpu.to_vec();
                    cpu.sort_unstable();
                    gpu.sort_unstable();
                    assert_eq!(gpu, cpu, "pass {pass} list membership");
                }
                eprintln!(
                    "Classify pass {pass}: {} tiles match CPU IR; indirect X = [{}, {}]",
                    side * side,
                    gpu_args[0],
                    gpu_args[8]
                );
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Whole arm: ClassifyClear -> Classify -> two indirect SkyClassified
    // dispatches on real mounted programs, read back and compared with the
    // CPU reference interpreters (Classify IR executor, Wave64 Sky interpreter).

    const SENTINEL: [u16; 4] = [0xdead; 4];

    fn memory_type(
        memory: &vk::PhysicalDeviceMemoryProperties,
        bits: u32,
        want: vk::MemoryPropertyFlags,
    ) -> Result<u32> {
        (0..memory.memory_type_count)
            .find(|&i| {
                bits & (1 << i) != 0 && memory.memory_types[i as usize].property_flags.contains(want)
            })
            .context("memory type")
    }

    struct TestImage {
        device: Device,
        image: vk::Image,
        memory: vk::DeviceMemory,
        view: vk::ImageView,
    }
    impl Drop for TestImage {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_image_view(self.view, None);
                self.device.destroy_image(self.image, None);
                self.device.free_memory(self.memory, None);
            }
        }
    }

    unsafe fn test_image(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        format: vk::Format,
        (width, height, layers): (u32, u32, u32),
        usage: vk::ImageUsageFlags,
    ) -> Result<TestImage> {
        unsafe {
            let image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width,
                        height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(layers)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?;
            let need = device.get_image_memory_requirements(image);
            let ty = memory_type(
                memory,
                need.memory_type_bits,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            let mem = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(need.size)
                    .memory_type_index(ty),
                None,
            )?;
            device.bind_image_memory(image, mem, 0)?;
            let view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(if layers > 1 {
                        vk::ImageViewType::TYPE_2D_ARRAY
                    } else {
                        vk::ImageViewType::TYPE_2D
                    })
                    .format(format)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: layers,
                    }),
                None,
            )?;
            Ok(TestImage {
                device: device.clone(),
                image,
                memory: mem,
                view,
            })
        }
    }

    fn image_barrier(
        image: vk::Image,
        layers: u32,
        (from, to): (vk::ImageLayout, vk::ImageLayout),
        (src, src_access): (vk::PipelineStageFlags2, vk::AccessFlags2),
        (dst, dst_access): (vk::PipelineStageFlags2, vk::AccessFlags2),
    ) -> vk::ImageMemoryBarrier2<'static> {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(src)
            .src_access_mask(src_access)
            .dst_stage_mask(dst)
            .dst_access_mask(dst_access)
            .old_layout(from)
            .new_layout(to)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: layers,
            })
    }

    fn f16_close(a: [u16; 4], b: [u16; 4]) -> bool {
        a.iter().zip(&b).all(|(&x, &y)| {
            let (x, y) = (sky::f16_to_f32(x), sky::f16_to_f32(y));
            (x - y).abs() <= 4.0 * 2f32.powi(-10) * x.abs().max(y.abs()) + 3e-4
        })
    }

    /// One classifier selection (`q`) over the real mounted programs.
    unsafe fn whole_arm(
        device: &Device,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        frames: &mut FrameCommands,
        stand_in: &mut [u8],
        programs: &ArmPrograms<'_>,
        sky_programs: &sky::SkyPrograms<'_>,
        classifier: usize,
    ) -> Result<()> {
        use crate::startup_ambient_sky as sk;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let props = unsafe { instance.get_physical_device_properties(physical) };
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let groups = 2u32;
        let side = groups * 8;
        let width = 2 * side; // D0B54A8 +0xC
        let list_count = 2 * side * side;
        let pass = 7 + classifier as u8;
        let sky_passes = [0x0b + 2 * classifier, 0x0a + 2 * classifier];
        eprintln!("-- classifier {classifier}: Classify pass {pass}, Sky passes {sky_passes:?}");

        // Engine inputs (synthetic, finite). Camera block words and the A8
        // payload are exactly what the production route snapshots.
        let camera = ClassifyCameraOrigin::new([-512.0, 0.0], [0, 0]);
        let published = ClassifyCameraOrigin::from_published_block(camera.words());
        assert_eq!(published.words(), camera.words());
        let table = ClassifyTableWords::from_engine_bounds([-1, 2]);
        let mut a8 = [0u32; 72];
        a8[3] = width;
        a8[26] = 0.25f32.to_bits();
        a8[27] = 0.25f32.to_bits();
        for (off, value) in [
            (160, -1.0f32),
            (164, 1.0),
            (256, -768.0),
            (260, -768.0),
            (264, 768.0),
            (268, 768.0),
        ] {
            a8[off / 4] = value.to_bits();
        }
        let a8_bytes = a8.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let lum = [0.37f32, 0.61];
        let frame_row_728 = 0.5f32.to_bits();
        let block_words = [16u32, 100.0f32.to_bits(), 4];

        // Typed list root/alias through the real grid owner.
        let mut bank = Bank::default();
        let mut cells = vec![0usize; 4];
        let image = cells.as_mut_ptr() as usize;
        let root = unsafe {
            bank.create(
                Cell { image, elf: 8 },
                Geometry {
                    count: list_count,
                    stride: 4,
                    flags: 0x88,
                    kind: 1,
                    mode: 0,
                    selector: 0x2a,
                },
                None,
                instance,
                physical,
                device,
            )?
        };
        let (alias, _) = bank.alias(
            root,
            Cell { image, elf: 16 },
            Recipe {
                first: 0,
                count: u32::MAX,
                selector: 0,
            },
            ViewKind::Raw,
            instance,
            physical,
        )?;
        let list = bank.lookup(alias).context("list alias")?;
        let list_inline = bank.lookup(root).context("list root")?;

        let args_usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::INDIRECT_BUFFER
            | vk::BufferUsageFlags::TRANSFER_DST;
        let mut args_buffer = unsafe { OwnedBuffer::allocate(device, &memory, 64, args_usage, host)? };
        unsafe { args_buffer.write_full(&[0xa5; 64])? };
        let args_mapped = unsafe { args_buffer.map_coherent()? }.cast::<u32>();
        let args_handle = args_buffer.handle();
        let args = ArgsRange {
            buffer: args_handle,
            buffer_size: 64,
            usage: args_usage,
            offset: 0,
            size: 64,
            owner: Arc::new(args_buffer),
        };
        let mut a8_buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                0x120,
                vk::BufferUsageFlags::UNIFORM_BUFFER | storage,
                host,
            )?
        };
        unsafe { a8_buffer.write_full(&a8_bytes)? };
        let a8_buffer = Arc::new(a8_buffer);
        let mut lum_buffer = unsafe { OwnedBuffer::allocate(device, &memory, 16, storage, host)? };
        let mut lum_bytes = [0u8; 16];
        lum_bytes[8..12].copy_from_slice(&lum[0].to_le_bytes());
        lum_bytes[12..].copy_from_slice(&lum[1].to_le_bytes());
        unsafe { lum_buffer.write_full(&lum_bytes)? };
        let lum_info = vk::DescriptorBufferInfo::default()
            .buffer(lum_buffer.handle())
            .range(16);
        let lum_owner: Arc<dyn Send + Sync> = Arc::new(lum_buffer);

        // Sky texture (16x16 RGBA32F gradient) and output (128x128x7 RGBA16F).
        let (tw, th, uw, uh, ul) = (16u32, 16u32, 128u32, 128u32, 7u32);
        let texels: Vec<[f32; 4]> = (0..tw * th)
            .map(|i| {
                let (x, y) = ((i % tw) as f32 / tw as f32, (i / tw) as f32 / th as f32);
                [
                    0.2 + 0.5 * x + 0.1 * y,
                    0.3 + 0.2 * x + 0.4 * y,
                    0.6 - 0.3 * x + 0.2 * y,
                    1.0,
                ]
            })
            .collect();
        let tex = unsafe {
            test_image(
                device,
                &memory,
                vk::Format::R32G32B32A32_SFLOAT,
                (tw, th, 1),
                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            )?
        };
        let uav = unsafe {
            test_image(
                device,
                &memory,
                vk::Format::R16G16B16A16_SFLOAT,
                (uw, uh, ul),
                vk::ImageUsageFlags::STORAGE
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC,
            )?
        };
        let mut tex_stage = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                u64::from(tw * th) * 16,
                vk::BufferUsageFlags::TRANSFER_SRC,
                host,
            )?
        };
        let tex_bytes: Vec<u8> = texels.iter().flat_map(|t| t.iter().flat_map(|f| f.to_le_bytes())).collect();
        unsafe { tex_stage.write_full(&tex_bytes)? };
        let uav_bytes = (uw * uh * ul) as usize * 8;
        let mut uav_stage = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                uav_bytes as u64,
                vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
                host,
            )?
        };
        let sentinel: Vec<u8> = (0..uav_bytes / 8).flat_map(|_| SENTINEL.iter().flat_map(|h| h.to_le_bytes())).collect();
        unsafe { uav_stage.write_full(&sentinel)? };
        let uav_mapped = unsafe { uav_stage.map_coherent()? };

        // Pipelines exactly as the production route builds them.
        let clear = unsafe { classify_clear_pipe(device, programs)? };
        unsafe { clear.write(&[args.descriptor()])? };
        let classify = unsafe {
            classify_pipe(
                device,
                &memory,
                programs,
                pass,
                args.descriptor(),
                list.descriptor(),
                a8_buffer.clone(),
                width,
                camera,
                table,
            )?
        };
        let constants = SkyConstants {
            camera,
            ambient: a8_buffer.clone(),
            luminance: (lum_info, lum_owner),
            frame_row_728,
            block_words,
        };
        let mut dispatches = Vec::new();
        for pass in sky_passes {
            let spec = SKY_SPECS.iter().find(|s| s.pass == pass).context("sky spec")?;
            dispatches.push(unsafe {
                sky_dispatch(
                    device,
                    &memory,
                    spec,
                    sky_programs.code[pass - 10],
                    list_inline.descriptor(),
                    &constants,
                    SkyImages {
                        texture: (tex.view, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                        uav: (uav.view, vk::ImageLayout::GENERAL),
                        keep: Vec::new(),
                    },
                )?
            });
        }
        for d in &dispatches {
            eprintln!(
                "   sky pass {}: {} bindings, {} inserted barriers, {} wave gathers",
                d.pipe().pass,
                d.pipe().bindings().len(),
                d.pipe().inserted_barriers,
                d.pipe().wave_gathers
            );
        }
        let weak_sky: Vec<_> = dispatches.iter().map(Arc::downgrade).collect();
        let weak_clear = Arc::downgrade(&clear);

        // ---- one recording: uploads, the arm, readback ----
        let frame = frames.begin(0)?.context("whole-arm frame")?;
        let cb = frame.command_buffer();
        let dep2 = |images: &[vk::ImageMemoryBarrier2<'_>]| unsafe {
            device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(images))
        };
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        let subres = |layers| vk::ImageSubresourceLayers {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: layers,
        };
        unsafe {
            dep2(&[
                image_barrier(tex.image, 1, (L::UNDEFINED, L::TRANSFER_DST_OPTIMAL), (S::TOP_OF_PIPE, A::NONE), (S::COPY, A::TRANSFER_WRITE)),
                image_barrier(uav.image, ul, (L::UNDEFINED, L::TRANSFER_DST_OPTIMAL), (S::TOP_OF_PIPE, A::NONE), (S::COPY, A::TRANSFER_WRITE)),
            ]);
            device.cmd_copy_buffer_to_image(
                cb,
                tex_stage.handle(),
                tex.image,
                L::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(subres(1))
                    .image_extent(vk::Extent3D { width: tw, height: th, depth: 1 })],
            );
            device.cmd_copy_buffer_to_image(
                cb,
                uav_stage.handle(),
                uav.image,
                L::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(subres(ul))
                    .image_extent(vk::Extent3D { width: uw, height: uh, depth: 1 })],
            );
            dep2(&[
                image_barrier(tex.image, 1, (L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL), (S::COPY, A::TRANSFER_WRITE), (S::COMPUTE_SHADER, A::SHADER_SAMPLED_READ)),
                image_barrier(uav.image, ul, (L::TRANSFER_DST_OPTIMAL, L::GENERAL), (S::COPY, A::TRANSFER_WRITE), (S::COMPUTE_SHADER, A::SHADER_STORAGE_WRITE | A::SHADER_STORAGE_READ)),
            ]);
        }
        // A missing Sky owner refuses the whole arm before any command.
        {
            let arm_missing = ArmRecording {
                clear: Some(&clear),
                classify: Some(&classify),
                classified: [Some(dispatches[0].clone()), None],
                classify_groups: groups,
                list: &list,
                list_inline: &list_inline,
                args: &args,
                group_limits: props.limits.max_compute_work_group_count,
            };
            assert!(unsafe { record_arm(device, frames, frame.key(), &arm_missing) }.is_err());
        }
        let arm = ArmRecording {
            clear: Some(&clear),
            classify: Some(&classify),
            classified: [Some(dispatches[0].clone()), Some(dispatches[1].clone())],
            classify_groups: groups,
            list: &list,
            list_inline: &list_inline,
            args: &args,
            group_limits: props.limits.max_compute_work_group_count,
        };
        unsafe { record_arm(device, frames, frame.key(), &arm)? };
        drop(arm);
        drop((clear, classify, dispatches));
        assert!(weak_clear.upgrade().is_some(), "pipelines retained by the generation");
        unsafe {
            dep2(&[image_barrier(uav.image, ul, (L::GENERAL, L::TRANSFER_SRC_OPTIMAL), (S::ALL_COMMANDS, A::MEMORY_WRITE), (S::COPY, A::TRANSFER_READ))]);
            device.cmd_copy_image_to_buffer(
                cb,
                uav.image,
                L::TRANSFER_SRC_OPTIMAL,
                uav_stage.handle(),
                &[vk::BufferImageCopy::default()
                    .image_subresource(subres(ul))
                    .image_extent(vk::Extent3D { width: uw, height: uh, depth: 1 })],
            );
            device.cmd_pipeline_barrier2(
                cb,
                &vk::DependencyInfo::default().memory_barriers(&[barrier(S::COPY, A::TRANSFER_WRITE, S::HOST, A::HOST_READ)]),
            );
        }
        let submitted = unsafe { submit_on_lane(stand_in.as_mut_ptr(), 1, frames, frame.key())? };
        let stamp = u64::from_le_bytes(stand_in[(sv_core::sym!("AmbientComputeAddress0E3BED08") + 0x10000)..(sv_core::sym!("AmbientComputeAddress0E3BED10") + 0x10000)].try_into().unwrap());
        assert!(frames.wait_complete(submitted, 10_000_000_000)?);
        assert_eq!(
            sv_frame::startup_frame_completion::query_completion(stamp)?,
            Some(true),
            "ledger timeline signalled by the submission"
        );
        assert!(
            weak_clear.upgrade().is_none() && weak_sky.iter().all(|w| w.upgrade().is_none()),
            "pipelines and Sky resources released after the fence"
        );

        // ---- CPU references ----
        let classify_code = programs.code[1 + classifier];
        let decoded = decode_classify(classify_code, pass as usize)?;
        let mut cpu = CpuClassify {
            blocks: (camera.words(), a8, table.words()),
            args: [0xa5a5a5a5; 16],
            list: vec![u32::MAX; list_count as usize],
        };
        cpu.args[..3].copy_from_slice(&[0, 1, 1]);
        cpu.args[8..11].copy_from_slice(&[0, 1, 1]);
        for y in 0..side {
            for x in 0..side {
                decoded.execute(&mut cpu, [x / 8, y / 8], [x % 8, y % 8])?;
            }
        }
        let gpu_args = unsafe { std::slice::from_raw_parts(args_mapped, 16) };
        assert_eq!(gpu_args, &cpu.args, "indirect records");
        eprintln!("   indirect X = [{}, {}]", gpu_args[0], gpu_args[8]);

        let mut env_by_path: Option<(sk::Program, sk::Plan)> = None;
        let mut expected = sk::Uav {
            w: uw as usize,
            h: uh as usize,
            layers: ul as usize,
            texels: vec![SENTINEL; (uw * uh * ul) as usize],
        };
        for (index, &pass) in sky_passes.iter().enumerate() {
            let spec = SKY_SPECS.iter().find(|s| s.pass == pass).context("sky spec")?;
            let code = sky_programs.code[pass - 10];
            let prog = sk::decode(code)?;
            let plan = sk::plan(&prog)?;
            let mut env = sk::Env::default();
            for (i, region) in plan.regions.iter().enumerate() {
                let path = plan.path(i);
                let top = region.words.iter().next_back().copied().unwrap_or(0) as usize / 4 + 1;
                let mut v = vec![0u32; top];
                for &w in &region.words {
                    v[w as usize / 4] = match (path.as_str(), w) {
                        ("srt(s2:3)[+0x30]", 0xc0) => camera.words()[0],
                        ("srt(s2:3)[+0x30]", 0xc4) => camera.words()[1],
                        ("srt(s2:3)[+0x38]", w) => a8[w as usize / 4],
                        ("table(s0:1)[+0x60]", 8) => lum[0].to_bits(),
                        ("table(s0:1)[+0x60]", 0xc) => lum[1].to_bits(),
                        ("table(s0:1)[+0x80]", 0x728) => frame_row_728,
                        ("table(s0:1)[+0xb60]", 0xadc) => block_words[0],
                        ("table(s0:1)[+0xb60]", 0xae0) => block_words[1],
                        ("table(s0:1)[+0xb60]", 0xb10) => block_words[2],
                        other => bail!("unmodelled Sky word {other:?}"),
                    };
                }
                env.regions.push(v);
            }
            env.list = cpu.list.clone();
            env.tex = sk::Tex {
                w: tw as usize,
                h: th as usize,
                texels: texels.clone(),
            };
            env.uav = expected.clone();
            let count = cpu.args[index * 8];
            for tgid in 0..count {
                let cfg = sk::GroupCfg {
                    workgroup: spec.workgroup,
                    id_components: spec.id_components,
                    tgid_x: tgid,
                    port_barriers: None,
                };
                sk::interpret(&prog, &plan, &mut env, &cfg, spec.lds_dwords as usize)?;
            }
            expected = env.uav;
            env_by_path = Some((prog, plan));
        }
        drop(env_by_path);
        let gpu = unsafe { std::slice::from_raw_parts(uav_mapped.cast::<[u16; 4]>(), (uw * uh * ul) as usize) };
        let (mut written, mut bad) = (0usize, 0usize);
        for (i, (want, got)) in expected.texels.iter().zip(gpu).enumerate() {
            if *want == SENTINEL && *got == SENTINEL {
                continue;
            }
            written += 1;
            if *want == SENTINEL || *got == SENTINEL || !f16_close(*want, *got) {
                bad += 1;
                if bad <= 8 {
                    eprintln!(
                        "   texel {i}: cpu {:?} gpu {:?}",
                        want.map(sky::f16_to_f32),
                        got.map(sky::f16_to_f32)
                    );
                }
            }
        }
        eprintln!(
            "   whole arm: {written} written texels, {bad} outside tolerance (indirect X [{}, {}])",
            gpu_args[0], gpu_args[8]
        );
        assert!(written >= 7, "the arm wrote nothing");
        assert_eq!(bad, 0, "GPU output differs from the CPU references");

        drop((list, list_inline, args, tex, uav, tex_stage, uav_stage));
        bank.retire(alias)?;
        bank.retire(root)?;
        drop(cells);
        Ok(())
    }

    #[test]
    #[ignore = "requires RTX 5080 and the local dump"]
    fn rtx5080_whole_ambient_arm_matches_cpu_references() -> Result<()> {
        if sv_core::dump::open_shaders_rpf_for_test().is_none() {
            return Ok(());
        }
        let readiness = mounted_ambient_map_for_test().context("local shaders.rpf required")?;
        let programs = resolve(&readiness)?;
        let sky_programs = sky::resolve_sky(&readiness)?;
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let inst = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
            let physical = inst
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    inst.get_physical_device_properties(p)
                        .device_name_as_c_str()
                        .is_ok_and(|s| s.to_string_lossy().contains("RTX 5080"))
                })
                .context("RTX 5080 not present")?;
            let props = inst.get_physical_device_properties(physical);
            eprintln!("Device: {}", props.device_name_as_c_str()?.to_string_lossy());
            let family = inst
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = inst.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut f12)
                    .push_next(&mut f13),
                None,
            )?;
            let result = (|| -> Result<()> {
                sv_frame::startup_frame_completion::install_completion_timelines(&device)?;
                let queue = device.get_device_queue(family, 0);
                let mut frames = FrameCommands::new(&device, queue, family)?;
                // A stand-in title image with stock-initialized stamps; lane 1's
                // published stamp persists across both runs (the ledger is process-wide).
                let mut stand_in = vec![0u8; 0x0e3d_0000];
                sv_frame::startup_cmd_recorders::initialize_engine_stamps(stand_in.as_mut_ptr())?;
                for classifier in [0usize, 1] {
                    whole_arm(&device, &inst, physical, &mut frames, &mut stand_in, &programs, &sky_programs, classifier)?;
                }
                drop(frames);
                sv_frame::startup_cmd_recorders::release_engine_timelines()?;
                Ok(())
            })();
            device.device_wait_idle()?;
            device.destroy_device(None);
            inst.destroy_instance(None);
            result
        }
    }

    #[test]
    #[ignore = "requires RTX 5080 and the local dump"]
    fn rtx5080_ambient_arm_dispatch_readback_and_completion() -> Result<()> {
        if sv_core::dump::open_shaders_rpf_for_test().is_none() {
            return Ok(());
        }
        let readiness = mounted_ambient_map_for_test().context("local shaders.rpf required")?;
        let programs = resolve(&readiness)?;
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let inst = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let physical = inst
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    inst.get_physical_device_properties(p)
                        .device_name_as_c_str()
                        .is_ok_and(|s| s.to_string_lossy().contains("RTX 5080"))
                })
                .context("RTX 5080 not present")?;
            let props = inst.get_physical_device_properties(physical);
            eprintln!(
                "Device: {}",
                props.device_name_as_c_str()?.to_string_lossy()
            );
            let family = inst
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = inst.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut f12)
                    .push_next(&mut f13),
                None,
            )?;
            let result = (|| -> Result<()> {
                classify_readback(&device, physical, &inst, family, &programs)?;
                let memory = inst.get_physical_device_memory_properties(physical);
                let host =
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
                // Native list root/alias through the typed-grid owner (R32_UINT, 4 bytes).
                let mut bank = Bank::default();
                let mut cells = vec![0usize; 4];
                let image = cells.as_mut_ptr() as usize;
                let root_cell = Cell { image, elf: 8 };
                let alias_cell = Cell { image, elf: 16 };
                let geometry = Geometry {
                    count: 512,
                    stride: 4,
                    flags: 0x88,
                    kind: 1,
                    mode: 0,
                    selector: 0x2a,
                };
                let root = bank.create(root_cell, geometry, None, &inst, physical, &device)?;
                let (alias, _) = bank.alias(
                    root,
                    alias_cell,
                    Recipe {
                        first: 0,
                        count: u32::MAX,
                        selector: 0,
                    },
                    ViewKind::Raw,
                    &inst,
                    physical,
                )?;
                let list = bank.lookup(alias).context("list alias")?;
                let list_inline = bank.lookup(root).context("list root")?;
                let args_usage = vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::INDIRECT_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_DST;
                let mut args_buffer =
                    OwnedBuffer::allocate(&device, &memory, 64, args_usage, host)?;
                args_buffer.write_full(&[0xa5; 64])?; // Stale words the clear must replace.
                let args_mapped = args_buffer.map_coherent()?.cast::<u32>();
                let args_handle = args_buffer.handle();
                let args_owner: Arc<dyn Send + Sync> = Arc::new(args_buffer);
                let width = 16u32; // classify_groups 2 -> 16x16 threads -> 256 tiles
                let mut out = OwnedBuffer::allocate(
                    &device,
                    &memory,
                    u64::from(width * width * 4),
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    host,
                )?;
                out.zero()?;
                let out_mapped = out.map_coherent()?.cast::<u32>();
                let out_info = vk::DescriptorBufferInfo::default()
                    .buffer(out.handle())
                    .range(vk::WHOLE_SIZE);
                let args = ArgsRange {
                    buffer: args_handle,
                    buffer_size: 64,
                    usage: args_usage,
                    offset: 0,
                    size: 64,
                    owner: args_owner.clone(),
                };
                let clear = classify_clear_pipe(&device, &programs)?;
                clear.write(&[args.descriptor()])?;
                let classify = ComputePipe::new(&device, &fixture_classify(), 2)?;
                classify.write(&[args.descriptor(), list.descriptor()])?;
                let first = ComputePipe::new(&device, &fixture_consumer(width, 1), 2)?;
                first.write(&[list_inline.descriptor(), out_info])?;
                let second = ComputePipe::new(&device, &fixture_consumer(width, 0x100), 2)?;
                second.write(&[list_inline.descriptor(), out_info])?;
                let weak_clear = Arc::downgrade(&clear);

                sv_frame::startup_frame_completion::install_completion_timelines(&device)?;
                let queue = device.get_device_queue(family, 0);
                let mut frames = FrameCommands::new(&device, queue, family)?;
                let frame = frames.begin(0)?.context("fixture frame")?;
                let mut arm = ArmRecording {
                    clear: Some(&clear),
                    classify: None,
                    classified: [Some(first.clone()), Some(second.clone())],
                    classify_groups: 2,
                    list: &list,
                    list_inline: &list_inline,
                    args: &args,
                    group_limits: props.limits.max_compute_work_group_count,
                };
                assert!(record_arm(&device, &mut frames, frame.key(), &arm).is_err());
                arm.classify = Some(&classify);
                let bad = ArgsRange {
                    usage: vk::BufferUsageFlags::STORAGE_BUFFER,
                    ..args.clone()
                };
                assert!(
                    record_arm(
                        &device,
                        &mut frames,
                        frame.key(),
                        &ArmRecording {
                            args: &bad,
                            classified: arm.classified.clone(),
                            ..arm
                        }
                    )
                    .is_err()
                );
                record_arm(&device, &mut frames, frame.key(), &arm)?;
                drop((clear, classify, first, second));
                assert!(
                    weak_clear.upgrade().is_some(),
                    "pipelines retained by the generation"
                );

                // Lane 0 publication slot in a zeroed stand-in image.
                let mut fake = vec![0u8; 0x0e3d_0000];
                let submitted = submit_on_lane(fake.as_mut_ptr(), 0, &mut frames, frame.key())?;
                let stamp = u64::from_le_bytes(fake[(sv_core::sym!("AmbientComputeAddress0E3BED00") + 0x10000)..(sv_core::sym!("AmbientComputeAddress0E3BED08") + 0x10000)].try_into().unwrap());
                assert!(frames.wait_complete(submitted, 10_000_000_000)?);
                let done = sv_frame::startup_frame_completion::query_completion(stamp)?;
                assert_eq!(
                    done,
                    Some(true),
                    "ledger timeline signalled by the submission"
                );
                assert!(
                    weak_clear.upgrade().is_none(),
                    "pipelines released after the fence"
                );

                let words = std::slice::from_raw_parts(args_mapped, 16);
                assert_eq!(
                    &words[0..3],
                    &[256, 1, 1],
                    "classify count over title-cleared record"
                );
                assert_eq!(
                    &words[8..11],
                    &[0, 1, 1],
                    "second record exactly as ClassifyClear wrote it"
                );
                let tiles = std::slice::from_raw_parts(out_mapped, (width * width) as usize);
                assert!(
                    tiles.iter().all(|&t| t == 1),
                    "every tile classified once, none at +0x20"
                );
                eprintln!(
                    "ambient arm: args {:?}, {} tiles, stamp {stamp:#x}",
                    &words[..12],
                    tiles.len()
                );
                drop((list, list_inline, args, out, args_owner));
                bank.retire(alias)?;
                bank.retire(root)?;
                drop(frames);
                sv_frame::startup_cmd_recorders::release_engine_timelines()?;
                drop(cells);
                Ok(())
            })();
            device.device_wait_idle()?;
            device.destroy_device(None);
            inst.destroy_instance(None);
            result
        }
    }
}
