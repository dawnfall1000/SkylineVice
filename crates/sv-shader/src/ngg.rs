//! NGG passthrough vertex stages (PS5 retail binary type `Gs`, FXDB family 0) as Vulkan vertex shaders.
//!
//! Evidence (r34-a1, byte checks over the 70 menu-path family-0 stages of `target/shader-cache/r31/in`):
//! * every stage's `VGT_SHADER_STAGES_EN` special pair is `(0x2d5, 0x0200_2000)`: PRIMGEN_EN (bit 13) and
//!   PRIMGEN_PASSTHRU_EN (bit 25), no LS/HS/ES/GS/VS enables, no GS fast launch, GS Wave64 (bit 22 clear).
//!   (Field positions: AMD gfx10 `VGT_SHADER_STAGES_EN`; AnyPS5 `libSceAgcDriver/Graphics/src/State.cpp`
//!   validates the same 0x02002020 mask.)
//! * every stage opens with the same 12 instructions ([`PROLOGUE`]): ES/GS thread counts from
//!   `merged_wave_info` (s3 bits 7:0 / 15:8), `m0 = gs << 12 | es`, `s_sendmsg 9` (MSG_GS_ALLOC_REQ), EXEC =
//!   the GS threads, `exp prim` of the hardware-supplied v0 (passthrough connectivity), EXEC = the ES threads.
//!   This is the hardware's own primitive assembly handed through unchanged: in Vulkan the input assembler
//!   produces the same primitives from the draw's topology and indices, so the vertex work after the prologue
//!   is an ordinary vertex shader with one invocation per ES thread (`EXEC := live lanes`).
//! * `SPI_SHADER_PGM_RSRC2_GS` (SH 0x8b): USER_SGPR equals the FXDB user-data dword count, SCRATCH_EN and
//!   OC_LDS_EN are clear, ES_VGPR_COMP_CNT = 3. The merged GS stage reserves s0..s7 for system values, so user
//!   dword k is SGPR 8 + k (the programs read only s8..s(8+n-1) as user data); the ES inputs follow the five GS
//!   VGPRs: v5 = VertexID, v8 = InstanceID (KytyPS5 seeds the same registers; reference only).
//!
//! Everything the prologue computes from values the native stage does not have (s0..s7, VCC, M0, the GS VGPRs
//! v0..v4 and the ES user VGPRs v6/v7) must be dead afterwards; [`prove`] checks that with the conservative
//! def/use model of [`crate::regs`] and refuses otherwise.
//!
//! Draw contract (reflected in `Lowered::notes` and `inputs`): v5 is `VertexIndex` and v8 is `InstanceIndex`
//! unmodified, so the native draw must reproduce the console's hardware index values: indices/`vertexOffset`
//! or `firstVertex` = the console VGT index offset (0 for auto-index draws), `firstInstance` = 0 (the console
//! instance ID VGPR starts at 0; an engine start instance is applied by the program from user data).
use crate::api::{IoSlot, Stage, StageInput};
use crate::builder::{builtin, sc};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program};
use crate::handlers::{HANDLERS, InstLower};
use crate::vs_inputs::access as register_access;
use anyhow::{Result, bail, ensure};

pub mod cascade;
mod entry_defs;
pub mod mesh_output;
pub mod mesh_lower;
pub use mesh_lower::{
    MESHLET_BASE_FIELD, MeshLowered, direct_material_selector, direct_selector_only, is_fast_launch, lower_mesh,
    lower_mesh_list_stage, lower_mesh_stage, lower_model_list_stage, lower_model_list_pair, mesh_list_selector, model_list_selector,
};
pub mod meshlet;
pub mod title_mesh;

pub struct Ngg;
pub static HANDLER: Ngg = Ngg;
const KEY: &str = "ngg";

/// SH register offsets (minus 0x2c00 >> 2, as stored in the FXDB shader-register table).
pub const PGM_LO_ES: u32 = 0xc8;
pub const RSRC1_GS: u32 = 0x8a;
pub const RSRC2_GS: u32 = 0x8b;
/// Context register offset of `VGT_SHADER_STAGES_EN` (FXDB special pair).
pub const VGT_SHADER_STAGES_EN: u32 = 0x2d5;
/// Context register offset of `PA_CL_VS_OUT_CNTL` (FXDB context table): POS1/POS2 export meaning.
pub const PA_CL_VS_OUT_CNTL: u32 = 0x207;
pub const USER_SGPR_BASE: u32 = 8;

/// `(w0, w1)` of the passthrough prologue after the optional leading `s_inst_prefetch`; `None` = single dword.
pub const PROLOGUE: [(u32, Option<u32>); 12] = [
    (0x93eb_ff03, Some(0x0008_0008)), // s_bfe_u32 vcc_hi, s3, 0x80008          GS threads
    (0x8700_ff03, Some(0x0000_00ff)), // s_and_b32 s0, s3, 0xff                  ES threads
    (0x8f6a_8c6b, None),              // s_lshl_b32 vcc_lo, vcc_hi, 12
    (0x887c_6a00, None),              // s_or_b32 m0, s0, vcc_lo
    (0xbf80_0000, None),              // s_nop 0
    (0xbf90_0009, None),              // s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)
    (0x81ea_6bc0, None),              // s_sub_i32 vcc_lo, 64, vcc_hi
    (0x90fe_6ac1, None),              // s_lshr_b64 exec, -1, vcc_lo
    (0xf800_0941, Some(0x0000_0000)), // exp prim v0, off, off, off done
    (0x81ea_00c0, None),              // s_sub_i32 vcc_lo, 64, s0
    (0xbf8c_ff0f, None),              // s_waitcnt expcnt(0)
    (0x90fe_6ac1, None),              // s_lshr_b64 exec, -1, vcc_lo
];

pub(crate) fn words_match(i: &Inst, w: (u32, Option<u32>)) -> bool {
    let n = usize::from(i.nw);
    i.w[0] == w.0 && match w.1 {
        Some(w1) => n == 2 && i.w[1] == w1,
        None => n == 1,
    }
}

/// Instruction index range `first..=last` of the passthrough prologue at the program start.
pub fn prologue(prog: &Program) -> Option<(usize, usize)> {
    let first = usize::from(prog.ins.first().is_some_and(|i| i.name == "s_inst_prefetch"));
    let ok = PROLOGUE.iter().enumerate().all(|(k, w)| prog.ins.get(first + k).is_some_and(|i| words_match(i, *w)));
    ok.then_some((first, first + PROLOGUE.len() - 1))
        .or_else(|| crate::ngg_forms::biased(prog).map(|p| (p.first, p.last)))
}

/// The stage is a merged-GS (NGG) vertex-facing program: its program address is in the ES/GS slot.
pub fn is_ngg(input: &StageInput<'_>) -> bool {
    matches!(input.stage, Stage::Vertex | Stage::Primitive)
        && input.register(PGM_LO_ES).is_some()
        && input.register(RSRC2_GS).is_some()
}

/// First SGPR of user dword 0.
pub fn user_sgpr_base(input: &StageInput<'_>) -> u32 {
    if is_ngg(input) || mesh_lower::is_mesh(input) { USER_SGPR_BASE } else { 0 }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub first: usize,
    pub last: usize,
    /// ES_VGPR_COMP_CNT == 3: v8 carries InstanceID.
    pub instance_id: bool,
    pub reads_vertex_id: bool,
    pub reads_instance_id: bool,
}

/// Registers the native stage does not have: dead after the prologue or the lowering is refused.
const DEAD_SGPRS: [u32; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 106, 107, 124];

/// Prove the passthrough model for `prog` (see the module docs). Pure; `Err` is the exact refusal reason.
pub fn prove(input: &StageInput<'_>, prog: &Program) -> Result<Facts> {
    ensure!(is_ngg(input), "not an NGG (merged GS) vertex-facing stage");
    let stages = input
        .register(VGT_SHADER_STAGES_EN)
        .ok_or_else(|| anyhow::anyhow!("missing VGT_SHADER_STAGES_EN special pair"))?;
    if stages == crate::ngg_forms::COMPACTING_CONFIG {
        let detail = match meshlet::classify(prog) {
            Ok(meshlet::MeshletFacts {
                topology: meshlet::Topology::TableTriangle { load_pc }, ..
            }) => format!("triangle table load at {load_pc:#x}; lowered as a native MeshEXT workgroup by ngg::lower_mesh"),
            Ok(meshlet::MeshletFacts {
                topology: meshlet::Topology::BaseAdjustedTriangle { load_pc }, ..
            }) => format!("base-adjusted triangle table load at {load_pc:#x}; lowered as a native MeshEXT workgroup by ngg::lower_mesh"),
            Ok(meshlet::MeshletFacts {
                topology: meshlet::Topology::Generated { second_barrier_pc }, ..
            }) => format!("generated connectivity after LDS barrier at {second_barrier_pc:#x}; lowered as a native MeshEXT workgroup by ngg::lower_mesh"),
            Err(e) => format!("unrecognized meshlet topology: {e}"),
        };
        let i = prog.ins.iter().find(|i| is_prim_export(i)).or_else(|| prog.ins.first())
            .ok_or_else(|| anyhow::anyhow!("empty NGG program"))?;
        return Err(crate::Unsupported {
            pc: i.pc,
            enc: Some(i.enc),
            mnemonic: i.name,
            reason: format!("VGT_SHADER_STAGES_EN {stages:#x}: non-passthrough NGG creates/compacts primitives via LDS; {detail}"),
        }.into());
    }
    ensure!(
        stages & 0x0258_20ff == 0x0200_2000,
        "VGT_SHADER_STAGES_EN {stages:#x} is not Wave64 PRIMGEN passthrough without tessellation/GS/fast launch"
    );
    ensure!(!input.wave32, "NGG passthrough prologue is the Wave64 form");
    let rsrc2 = input.register(RSRC2_GS).unwrap_or(0);
    let user = ((rsrc2 >> 1) & 0x1f) | (((rsrc2 >> 27) & 1) << 5);
    ensure!(
        user == u32::from(input.user_sgprs),
        "RSRC2_GS USER_SGPR {user} disagrees with {} FXDB user dwords",
        input.user_sgprs
    );
    ensure!(USER_SGPR_BASE + user <= 106, "user SGPRs overflow the SGPR file");
    ensure!(rsrc2 & 1 == 0, "scratch-enabled NGG stage (s5 scratch offset) is not modelled");
    ensure!(rsrc2 & (1 << 18) == 0, "OC_LDS_EN (tessellation) NGG stage");
    let es_cnt = (rsrc2 >> 16) & 3;
    let Some((first, last)) = prologue(prog) else {
        bail!("NGG stage without the verified passthrough prologue (culling/non-passthrough primitive export not lowered)")
    };
    let biased = crate::ngg_forms::biased(prog);
    if let Some(p) = biased {
        ensure!(es_cnt == 3, "biased NGG prologue requires a hardware InstanceID input");
        ensure!([p.vertex_src, p.instance_src].into_iter().all(|r| r < USER_SGPR_BASE + user),
            "biased NGG prologue reads an SGPR outside the declared user data");
    }
    let cfg = crate::cfg::build(prog)?;
    let blk = cfg
        .blocks
        .iter()
        .find(|b| b.first <= last && last <= b.last)
        .ok_or_else(|| anyhow::anyhow!("prologue is not reachable"))?;
    ensure!(blk.first <= first, "branch into the passthrough prologue");
    if biased.is_some() {
        ensure!(blk.first == 0 && blk.pred.is_empty(), "back edge into the biased NGG prologue");
    }
    let dead_s: u128 = DEAD_SGPRS.iter().fold(0, |m, r| m | 1u128 << r);
    let mut dead_v: u128 = [0u32, 1, 2, 3, 4, 6, 7].iter().fold(0, |m, r| m | 1u128 << r);
    if es_cnt < 3 {
        dead_v |= 1 << 8;
    }

    if conservative_dead(prog, &cfg, blk.first, blk.last, last, dead_s, dead_v).is_err() {
        // r43 j2: the straight-line proof only kills VGPRs written under a full EXEC. Decide the remaining reads
        // lane-exactly (if/else arms over VertexID in the deferred_tiled light proxies); loops keep the
        // conservative answer because the symbolic masks are memoised per instruction, not per iteration.
        let bi = cfg.blocks.iter().position(|b| b.first == blk.first).ok_or_else(|| anyhow::anyhow!("prologue block"))?;
        if !cfg.loops.is_empty() {
            // The same fixed point proves SGPR definitions made after a
            // split (e.g. GETPC and SDWA compares in water raster loops).
            // No lane predicate from one iteration is reused on another.
            entry_defs::prove(prog, &cfg, bi, last + 1, dead_s, dead_v)?;
        } else {
            let dv: Vec<u32> = (0..128u32).filter(|&r| dead_v >> r & 1 == 1).collect();
            if let Err(u) = crate::vs_inputs::prove_defined(prog, &cfg, bi, last + 1, dead_s, &dv)? {
                return Err(unavailable(&prog.ins[u.idx], u.reg));
            }
        }
    }
    let (mut reads_vid, mut reads_iid) = (biased.is_some(), biased.is_some());
    for b in &cfg.blocks {
        for idx in b.first.max(last + 1)..=b.last {
            if let Some(a) = register_access(&prog.ins[idx]) {
                reads_vid |= a.reads_v(5);
                reads_iid |= a.reads_v(8);
            }
        }
    }
    Ok(Facts { first, last, instance_id: es_cnt == 3, reads_vertex_id: reads_vid, reads_instance_id: reads_iid })
}

fn unavailable(i: &Inst, reg: String) -> anyhow::Error {
    crate::Unsupported {
        pc: i.pc,
        enc: Some(i.enc),
        mnemonic: i.name,
        reason: format!("NGG entry register {reg} has no proven definition or native vertex equivalent"),
    }.into()
}

/// The r34 straight-line proof: definitions in the prologue block kill (VGPRs only while EXEC is all lanes);
/// anything still pending must not be read anywhere else in the reachable program.
fn conservative_dead(prog: &Program, cfg: &crate::cfg::Cfg, blk_first: usize, blk_last: usize, last: usize, mut dead_s: u128, mut dead_v: u128) -> Result<()> {
    // straight-line part of the entry block: definitions kill (VGPR definitions only while EXEC is all lanes)
    let mut exec_full = true;
    for idx in last + 1..=blk_last {
        let i = &prog.ins[idx];
        let a = register_access(i).ok_or_else(|| anyhow::anyhow!("register model does not know {} at {:#x}", i.name, i.pc))?;
        if let Some(r) = (0..128).find(|&r| dead_s >> r & 1 == 1 && a.reads_s(r)) {
            return Err(unavailable(i, format!("s{r}")));
        }
        if let Some(r) = (0..128).find(|&r| dead_v >> r & 1 == 1 && a.reads_v(r)) {
            return Err(unavailable(i, format!("v{r}")));
        }
        dead_s &= !a.swrite;
        if exec_full {
            dead_v &= !a.vwrite[0];
        }
        if a.writes_s(126) || a.writes_s(127) {
            exec_full = false;
        }
    }
    // anything still pending must not be read anywhere else in the reachable program
    for b in &cfg.blocks {
        for idx in b.first..=b.last {
            if idx <= blk_last && idx >= blk_first {
                continue;
            }
            let i = &prog.ins[idx];
            let Some(a) = register_access(i) else {
                if dead_s != 0 || dead_v != 0 {
                    bail!("register model does not know {} at {:#x}", i.name, i.pc);
                }
                continue;
            };
            if let Some(r) = (0..128).find(|&r| dead_s >> r & 1 == 1 && a.reads_s(r)) {
                return Err(unavailable(i, format!("s{r}")));
            }
            if let Some(r) = (0..128).find(|&r| dead_v >> r & 1 == 1 && a.reads_v(r)) {
                return Err(unavailable(i, format!("v{r}")));
            }
        }
    }
    Ok(())
}

fn facts(cx: &Ctx<'_>) -> Option<Facts> {
    cx.scratch.get(KEY).and_then(|v| v.downcast_ref::<Facts>()).cloned()
}

fn is_prim_export(i: &Inst) -> bool {
    i.enc == Enc::EXP && (i.w[0] >> 4) & 63 == 20
}

/// The handler that would lower `i` if this one did not claim it.
fn next_claimant(i: &Inst) -> Option<&'static dyn InstLower> {
    HANDLERS.iter().copied().skip_while(|h| h.name() != KEY).skip(1).find(|h| h.claims(i))
}

impl InstLower for Ngg {
    fn name(&self) -> &'static str {
        KEY
    }

    fn claims(&self, i: &Inst) -> bool {
        (i.enc == Enc::SOPP && i.name == "s_sendmsg")
            || (i.enc == Enc::SOP1 && i.name == "s_getpc_b64")
            || is_prim_export(i)
            || PROLOGUE.iter().any(|w| words_match(i, *w))
            || crate::ngg_forms::claims(i)
    }

    fn prepare(&self, cx: &mut Ctx<'_>, prog: &Program) -> Result<()> {
        if let Some(plan) = crate::pcrel::plan(prog)? {
            cx.scratch.insert(crate::pcrel::KEY, Box::new(plan));
        }
        if mesh_lower::is_mesh(cx.input) {
            return mesh_lower::prepare(cx, prog);
        }
        if !is_ngg(cx.input) {
            return Ok(());
        }
        let f = prove(cx.input, prog)?;
        // user dword k is SGPR 8 + k (Ctx::init_entry placed it at k; s0..s7 are proven dead)
        for k in 0..u32::from(cx.input.user_sgprs) {
            let x = cx.push_dword(k);
            cx.set_s(USER_SGPR_BASE + k, x);
        }
        let t = cx.b.t_u32;
        let slot = |name| IoSlot { location: 0, semantic: 0, components: 1, builtin: Some(name), flat: false };
        let var = cx.builtin_var(builtin::VERTEX_INDEX, sc::INPUT, t);
        let x = cx.b.load(t, var);
        cx.set_v_unmasked(5, x);
        cx.inputs.push(slot("VertexIndex"));
        if f.instance_id {
            let var = cx.builtin_var(builtin::INSTANCE_INDEX, sc::INPUT, t);
            let x = cx.b.load(t, var);
            cx.set_v_unmasked(8, x);
            cx.inputs.push(slot("InstanceIndex"));
        }
        cx.note(format!(
            "NGG passthrough: v5 = VertexIndex{}; native draw must reproduce console hardware index values \
             (vertexOffset/firstVertex = console VGT index offset, firstInstance = 0); user dword k = s{}+k",
            if f.instance_id { ", v8 = InstanceIndex" } else { "" },
            USER_SGPR_BASE
        ));
        if crate::ngg_forms::biased(prog).is_some() {
            cx.note("NGG passthrough: preserve shader-authored base adjustments of v5 and v8 before the VS body");
        }
        cx.scratch.insert(KEY, Box::new(f));
        Ok(())
    }

    fn lower(&self, cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
        if i.enc == Enc::SOP1 && i.name == "s_getpc_b64" {
            return crate::pcrel::lower_getpc(cx, idx, i);
        }
        if mesh_lower::is_mesh(cx.input) {
            if i.enc == Enc::SOPP && i.name == "s_sendmsg" {
                return mesh_lower::sendmsg(cx, idx, i);
            }
            if is_prim_export(i) {
                return mesh_lower::prim_export(cx, idx, i);
            }
        }
        if let Some(f) = facts(cx).filter(|f| (f.first..=f.last).contains(&idx)) {
            if i.name == "v_sad_u32" {
                // The verified biased prefix performs only these two live VALU ops under all ES lanes.
                return next_claimant(i).ok_or_else(|| cx.unsupported(idx, "NGG index adjustment has no VALU handler"))?.lower(cx, idx, i);
            }
            // GS_ALLOC_REQ, the passthrough primitive export and the thread-count arithmetic have no native
            // counterpart: Vulkan primitive assembly allocates and connects. EXEC stays the live lanes (one
            // invocation per ES thread); the final s_lshr_b64 leaves SCC = (EXEC != 0) = 1.
            if idx == f.last {
                let one = cx.b.ku(1);
                cx.set_scc(one);
            }
            return Ok(());
        }
        if i.enc == Enc::SOPP && i.name == "s_sendmsg" {
            return Err(cx.unsupported(idx, format!("s_sendmsg {:#x} outside a verified NGG passthrough prologue", i.simm16())));
        }
        if is_prim_export(i) {
            return Err(cx.unsupported(idx, "primitive export outside a verified NGG passthrough prologue (culling/mesh export not lowered)"));
        }
        match next_claimant(i) {
            Some(h) => h.lower(cx, idx, i),
            None => Err(cx.unsupported(idx, "no handler claims it")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::StageKey;

    fn program(body: &[u32]) -> Vec<u8> {
        let mut w = vec![0xbfa0_0001u32];
        for (a, b) in PROLOGUE {
            w.push(a);
            w.extend(b);
        }
        w.extend_from_slice(body);
        w.push(0xbf81_0000);
        w.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn input(code: &[u8]) -> StageInput<'_> {
        let mut s = StageInput::new(StageKey { family: 0, ordinal: 303 }, Stage::Vertex, code);
        s.shader_registers = vec![(PGM_LO_ES, 0), (0xc9, 0), (RSRC1_GS, 0x622c_0042), (RSRC2_GS, 0x0003_0000), (VGT_SHADER_STAGES_EN, 0x0200_2000)];
        s
    }

    #[test]
    fn fullscreen_triangle_prologue_is_proven() {
        // 0-303 body: v2 = v5 << 1 ... position export
        let code = program(&[0x3404_0a81, 0x3606_0a82, 0x7e00_0280, 0x7e02_02f2, 0xf800_08cf, 0x0100_0203]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let f = prove(&input(&code), &prog).unwrap();
        assert_eq!((f.first, f.last), (1, 12));
        assert!(f.reads_vertex_id && !f.reads_instance_id);
    }

    #[test]
    fn reading_a_gs_vgpr_or_merged_wave_info_is_refused() {
        // v_mov_b32 v2, v1 (GS VGPR) after the prologue
        let code = program(&[0x7e04_0301]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let err = prove(&input(&code), &prog).unwrap_err();
        let refusal = err.downcast_ref::<crate::Unsupported>().expect("typed unavailable input");
        assert_eq!((refusal.pc, refusal.mnemonic), (prog.ins[13].pc, "v_mov_b32"));
        assert!(refusal.reason.contains("v1"));
        // s_and_b32 s0, s3, 0xff again after the prologue (merged_wave_info)
        let code = program(&[0x8700_ff03, 0x0000_00ff]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        assert!(prove(&input(&code), &prog).unwrap_err().to_string().contains("s3"));
    }

    #[test]
    fn passthrough_stage_lowers_to_a_vertex_shader() {
        let code = program(&[0x3404_0a81, 0x3606_0a82, 0x7e00_0280, 0x7e02_02f2, 0xf800_08cf, 0x0100_0203]);
        let l = crate::lower(&input(&code), &crate::Options::default()).unwrap();
        assert!(l.inputs.iter().any(|s| s.builtin == Some("VertexIndex")));
        assert!(l.inputs.iter().any(|s| s.builtin == Some("InstanceIndex")));
        assert!(l.outputs.iter().any(|s| s.builtin == Some("Position")));
        let rep = crate::harness::spvcheck::check_module(&l.spirv);
        assert!(rep.ok(), "{:?}", rep.errors);
        // the same program without NGG metadata still refuses its s_sendmsg
        let mut plain = input(&code);
        plain.shader_registers.clear();
        assert!(crate::lower(&plain, &crate::Options::default()).is_err());
    }

    #[test]
    fn non_passthrough_stage_is_refused() {
        let code = program(&[]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let mut i = input(&code);
        i.shader_registers.retain(|r| r.0 != VGT_SHADER_STAGES_EN);
        i.shader_registers.push((VGT_SHADER_STAGES_EN, 0x0000_2000));
        assert!(prove(&i, &prog).is_err());
    }
}
