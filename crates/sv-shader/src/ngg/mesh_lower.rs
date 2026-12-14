//! Native MeshEXT lowering of retail fast-launch NGG programs (VGT_SHADER_STAGES_EN 0x82030).
//!
//! The retail program is a merged ES/GS thread group: every thread group is one *meshlet* (workgroup ID =
//! engine selection), `ES threads` = meshlet vertices, `GS threads` = meshlet triangles. The title's own
//! program does the meshlet header fetch, vertex fetch/body, table-triangle repack and the POS/PARAM/prim
//! exports, so the lowering keeps all of that and replaces only the console halves:
//!
//! * thread group = one Vulkan mesh workgroup of [`LANES`] invocations, logically two Wave64 waves run through
//!   the exact workgroup-wave model (`wave64`), so wave ID (`s3[27:24]`), the LDS meshlet-ID distribution
//!   (`ds_write v5` / barrier / `ds_read`) and `v_mbcnt` thread indices keep their meaning;
//! * `v5` (the hardware group ID written to LDS) = push `meshlet_base` + `WorkgroupID.x`: the native selection
//!   stage (cull compute or CPU list) picks which meshlets are drawn;
//! * `s_sendmsg GS_ALLOC_REQ` (`m0 = prims << 12 | verts`) publishes the counts; `OpSetMeshOutputsEXT` is
//!   emitted once, in uniform control flow at the first export block, after a workgroup barrier;
//! * POS/PARAM exports write `gl_MeshVerticesEXT[thread]`/per-vertex outputs, the `prim` export writes
//!   `gl_PrimitiveTriangleIndicesEXT[thread]` (bits 8:0 / 18:10 / 28:20 of the exported dword).
//!
//! Evidence: `meshlet::classify` (barrier/LDS/alloc/export schedule), FXDB `RSRC2_GS`/`SPI_SHADER_PGM_RSRC*`
//! pairs and the SGPR/VGPR entry proof in [`prepare`]. Nothing here evaluates a title shader on a device.
use super::{VGT_SHADER_STAGES_EN, meshlet};
use crate::api::{ComputeIn, IoSlot, Lowered, Options, Stage, StageInput, WaveModel};
use crate::builder::{Builder, builtin, deco, op, put, sc};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program};
use crate::io::Export;
use anyhow::{Context, Result, bail, ensure};

#[path = "mesh_shift_proof.rs"]
mod mesh_shift_proof;

/// Invocations per mesh workgroup = two Wave64 waves = the largest merged thread group
/// (ES/GS counts are 7-bit fields plus one).
pub const LANES: u32 = 128;
pub const MAX_VERTICES: u32 = 128;
pub const MAX_PRIMITIVES: u32 = 128;
/// First SGPR of user dword 0 in the fast-launch form (same as the passthrough form: s0..s7 are system SGPRs).
pub const USER_BASE: u32 = 8;
const KEY: &str = "ngg_mesh";
const MESH_EXT: u32 = 5365;
const MESH_SHADING_EXT: u32 = 5283;
const OUTPUT_TRIANGLES_EXT: u32 = 5298;
const OUTPUT_PRIMITIVES_EXT: u32 = 5270;
const PRIMITIVE_TRIANGLE_INDICES_EXT: u32 = 5296;
const SET_MESH_OUTPUTS_EXT: u16 = 5295;
const CLIP_DISTANCE: u32 = 3;
const CLIP_DISTANCE_CAP: u32 = 32;

pub struct MeshLowered {
    /// User dwords (index, bit mask) the engine must leave zero: the program branches on them to read the meshlet ID
    /// from a GPU index list instead of the group ID (native selection replaces that list, see [`indirect_selection`]).
    pub required_zero_user_bits: Vec<(u32, u32)>,
    pub lowered: Lowered,
    pub max_vertices: u32,
    pub max_primitives: u32,
    pub workgroup: [u32; 3],
}

/// The derived compute-shaped input that runs through the generic lowering.
pub fn is_mesh(input: &StageInput<'_>) -> bool {
    input.stage == Stage::Compute
        && input.register(super::PGM_LO_ES).is_some()
        && input.register(super::RSRC2_GS).is_some()
        && input.register(VGT_SHADER_STAGES_EN) == Some(crate::ngg_forms::COMPACTING_CONFIG)
}

struct State {
    /// Block whose entry (before its operations) calls `OpSetMeshOutputsEXT`.
    export_block: usize,
    dims: u32,
    position: Option<u32>,
    primitives: Option<u32>,
    params: Vec<(u32, u32)>,
}

fn state<'a, 'b>(cx: &'a mut Ctx<'b>) -> &'a mut State {
    cx.scratch.get_mut(KEY).and_then(|v| v.downcast_mut::<State>()).expect("mesh state")
}

/// Lower a retail fast-launch NGG stage (as built by the FXDB adapter) to one MeshEXT module.
pub fn lower_mesh(input: &StageInput<'_>, opts: &Options) -> Result<MeshLowered> {
    lower_direct(input, opts, &Default::default(), &Default::default())
}

fn lower_direct(
    input: &StageInput<'_>,
    opts: &Options,
    reflection: &crate::reflect::ReflectOptions,
    mirrors: &crate::varying_link::Mirrors,
) -> Result<MeshLowered> {
    ensure!(
        super::is_ngg(input)
            && !input.wave32
            && input.register(VGT_SHADER_STAGES_EN) == Some(crate::ngg_forms::COMPACTING_CONFIG),
        "{} is not the verified fast-launch NGG configuration",
        input.key
    );
    let prog = crate::decode(input.code)?;
    let mut code = input.code.to_vec();
    let mut required_zero_user_bits = vec![];
    if let Some(sel) = direct_group_selector(&prog, input.user_sgprs, super::user_sgpr_base(input)) {
        let at = sel.branch_pc as usize;
        let w = u32::from_le_bytes(code[at..at + 4].try_into()?);
        // s_cbranch_scc0 (SOPP 4) -> s_branch (SOPP 2): the list-lookup arm is the fall-through and becomes dead.
        code[at..at + 4].copy_from_slice(&((w & !0x007f_0000) | (2 << 16)).to_le_bytes());
        required_zero_user_bits.push((sel.user_dword, sel.mask));
    }
    lower_linked_mesh_code(input, &code, opts, reflection, required_zero_user_bits, mirrors)
}

// SPI_SHADER_PGM_RSRC2_GS.LDS_SIZE is in 128-dword blocks, unlike
// the size of the wave transport's private exchange allocation. MS5142
// uses the array through byte 0x3603, including the group ID above
// the 96 records of 0x90 bytes. All three selection routes share it.
fn mesh_lds_dwords(rsrc2: u32) -> u32 {
    ((rsrc2 >> 19) & 0xff) * 128
}

fn lower_linked_mesh_code(
    input: &StageInput<'_>,
    code: &[u8],
    opts: &Options,
    reflection: &crate::reflect::ReflectOptions,
    required_zero_user_bits: Vec<(u32, u32)>,
    mirrors: &crate::varying_link::Mirrors,
) -> Result<MeshLowered> {
    let mut m = input.clone();
    m.code = code;
    m.stage = Stage::Compute;
    m.compute = Some(ComputeIn {
        workgroup: [LANES, 1, 1],
        lds_dwords: mesh_lds_dwords(input.register(super::RSRC2_GS).context("missing mesh RSRC2_GS")?),
        workgroup_id: [false; 3],
        workitem_id_components: 1,
        scratch_dwords_per_thread: 0,
    });
    let o = Options { wave: WaveModel::Workgroup, ..opts.clone() };
    let mut lowered = crate::driver::lower_linked(&m, &o, reflection, mirrors)
        .with_context(|| format!("mesh lowering of {}", input.key))?;
    // The GS_ALLOC_REQ dimensions live in a separate Workgroup uint.
    // Charge it to the device check alongside LDS and wave exchanges.
    lowered.uses_lds_dwords += 1;
    Ok(MeshLowered { required_zero_user_bits, lowered, max_vertices: MAX_VERTICES, max_primitives: MAX_PRIMITIVES, workgroup: [LANES, 1, 1] })
}

/// The verified retail fast-launch configuration (`VGT_SHADER_STAGES_EN == 0x82030`, Wave64 NGG stage) as the
/// FXDB adapter presents it. These stages are refused by the vertex path ([`super::prove`]) on purpose; their
/// native form is the mesh stage of [`lower_mesh_stage`].
pub fn is_fast_launch(input: &StageInput<'_>) -> bool {
    super::is_ngg(input) && !input.wave32 && input.register(VGT_SHADER_STAGES_EN) == Some(crate::ngg_forms::COMPACTING_CONFIG)
}

/// Pipeline-facing entry for fast-launch NGG stages: [`lower_mesh`] with the result labelled as what it is.
///
/// `lowered.stage` is [`Stage::Mesh`] (SPIR-V `MeshEXT`), `lowered.workgroup` is `[LANES, 1, 1]` (one meshlet =
/// one workgroup = two Wave64 waves), `lowered.push` carries the raw `user` dwords plus the one-dword
/// `meshlet_base` field ([`MESHLET_BASE_FIELD`]), and `lowered.descriptors`/`outputs` are the reflection the
/// binder joins. Draw contract: `vkCmdDrawMeshTasksEXT(M, 1, 1)`, workgroup `i` draws meshlet
/// `meshlet_base + i`; [`MeshLowered::required_zero_user_bits`] must be clear in the pushed user dwords.
pub fn lower_mesh_stage(input: &StageInput<'_>, opts: &Options) -> Result<MeshLowered> {
    MeshSelection::Direct.lower_stage(input, opts)
}

/// Preserve the retail GPU meshlet-list lookup and both selector bits. The caller
/// supplies the runtime element type of the list table discovered in the shader.
pub fn lower_mesh_list_stage(
    input: &StageInput<'_>,
    opts: &Options,
    reflection: &crate::reflect::ReflectOptions,
) -> Result<MeshLowered> {
    MeshSelection::Proxy(reflection).lower_stage(input, opts)
}

/// Keep both arms of the model's single-list switch. USER[10] selects a
/// runtime UINT view and a 16-element block within that view.
pub fn lower_model_list_stage(
    input: &StageInput<'_>,
    opts: &Options,
    reflection: &crate::reflect::ReflectOptions,
) -> Result<MeshLowered> {
    MeshSelection::Model(reflection).lower_stage(input, opts)
}

/// Keep list selection independent of varying linkage. Both the unpaired
/// and linked entry points use the same selector checks and specialization.
#[derive(Clone, Copy)]
pub enum MeshSelection<'a> {
    Direct,
    /// Preserve direct specialization when a producer supplies typed views.
    DirectWithReflection(&'a crate::reflect::ReflectOptions),
    Proxy(&'a crate::reflect::ReflectOptions),
    Model(&'a crate::reflect::ReflectOptions),
}

impl MeshSelection<'_> {
    pub fn lower_stage(self, input: &StageInput<'_>, opts: &Options) -> Result<MeshLowered> {
        self.lower(input, opts, &Default::default())
    }

    fn lower(
        self, input: &StageInput<'_>, opts: &Options, mirrors: &crate::varying_link::Mirrors,
    ) -> Result<MeshLowered> {
        let reflection = match self {
            Self::Direct | Self::DirectWithReflection(_) => {
                ensure!(is_fast_launch(input), "{} is not a fast-launch NGG stage (VGT_SHADER_STAGES_EN 0x82030)", input.key);
                let defaults;
                let reflection = if let Self::DirectWithReflection(r) = self {
                    r
                } else {
                    defaults = Default::default();
                    &defaults
                };
                return label_mesh_stage(input, lower_direct(input, opts, reflection, mirrors)?);
            }
            Self::Proxy(reflection) => {
                ensure!(is_fast_launch(input), "{} is not a fast-launch NGG stage (VGT_SHADER_STAGES_EN 0x82030)", input.key);
                let prog = crate::decode(input.code)?;
                list_selector(&prog, input.user_sgprs, reflection)
                    .with_context(|| format!("meshlet list of {}", input.key))?;
                reflection
            }
            Self::Model(reflection) => {
                model_list_selector(input)?.with_context(|| format!("missing model list selector for {}", input.key))?;
                ensure!(reflection.runtime_typed_vsharp.get(LIST_TABLE) == Some(&crate::api::Comp::Uint),
                    "model meshlet list requires UINT elements at {LIST_TABLE}");
                reflection
            }
        };
        label_mesh_stage(input, lower_linked_mesh_code(input, input.code, opts, reflection, vec![], mirrors)?)
    }
}

/// Select linked lowering from the live pair rather than a catalog ordinal.
pub fn needs_mesh_link(mesh: &StageInput<'_>, pixel: &StageInput<'_>) -> Result<bool> {
    Ok(!crate::varying_link::plan(mesh, pixel)?.is_empty())
}

pub use needs_mesh_link as needs_model_mirrors;

/// Mixed P0/smooth meshlets need the same additional export on both sides.
/// Do not change the mesh list selector or the fragment's single-sample contract.
pub fn lower_model_list_pair(
    mesh: &StageInput<'_>,
    pixel: &StageInput<'_>,
    opts: &Options,
    pixel_opts: &Options,
    reflection: &crate::reflect::ReflectOptions,
) -> Result<(MeshLowered, Lowered)> {
    lower_mesh_pair(mesh, pixel, opts, pixel_opts, MeshSelection::Model(reflection))
}

/// A P0 mirror or packed-half remap belongs to the exact mesh/pixel pair.
pub fn lower_mesh_pair(
    mesh: &StageInput<'_>,
    pixel: &StageInput<'_>,
    opts: &Options,
    pixel_opts: &Options,
    selection: MeshSelection<'_>,
) -> Result<(MeshLowered, Lowered)> {
    lower_mesh_pair_with_budget(mesh, pixel, opts, pixel_opts, selection, u32::MAX)
}

/// Budget counts non-builtin vec4 outputs, just as the device binder does.
/// Only retry with compact linkage if the actual stage exceeds that budget.
pub fn lower_mesh_pair_with_budget(
    mesh: &StageInput<'_>,
    pixel: &StageInput<'_>,
    opts: &Options,
    pixel_opts: &Options,
    selection: MeshSelection<'_>,
    max_params: u32,
) -> Result<(MeshLowered, Lowered)> {
    lower_mesh_pair_with_pixel_reflection(mesh, pixel, opts, pixel_opts, selection, max_params, &Default::default())
}

/// Keep the same linked varyings and parameter budget for typed material variants.
pub fn lower_mesh_pair_with_pixel_reflection(
    mesh: &StageInput<'_>,
    pixel: &StageInput<'_>,
    opts: &Options,
    pixel_opts: &Options,
    selection: MeshSelection<'_>,
    max_params: u32,
    pixel_reflection: &crate::reflect::ReflectOptions,
) -> Result<(MeshLowered, Lowered)> {
    let mut mirrors = crate::varying_link::plan(mesh, pixel)?;
    ensure!(!mirrors.is_empty(), "no paired mesh varyings");
    let mut ms = selection.lower(mesh, opts, &mirrors)?;
    let params = |m: &MeshLowered| m.lowered.outputs.iter().filter(|o| o.builtin.is_none()).count() as u32;
    if params(&ms) > max_params {
        crate::varying_link::compact_mesh(mesh, pixel, &mut mirrors, params(&ms) - max_params)?;
        ms = selection.lower(mesh, opts, &mirrors)?;
        ensure!(params(&ms) <= max_params, "packed mesh exceeds {max_params} output locations");
    }
    let ps = crate::driver::lower_linked(pixel, pixel_opts, pixel_reflection, &mirrors)?;
    for (&semantic, m) in &mirrors.flat {
        for slots in [&ms.lowered.outputs, &ps.inputs] {
            ensure!(slots.iter().any(|o| o.builtin.is_none() && o.flat && o.semantic == semantic && o.location == m.location),
                "missing paired mesh P0 varying {semantic} at {}", m.location);
            if let Some(p) = mirrors.packed.get(&semantic) {
                ensure!(slots.iter().any(|o| o.builtin.is_none() && !o.flat && o.location == p.location),
                    "missing smooth destination for packed varying {semantic} at {}", p.location);
            }
        }
    }
    Ok((ms, ps))
}

fn label_mesh_stage(input: &StageInput<'_>, mut m: MeshLowered) -> Result<MeshLowered> {
    ensure!(
        m.lowered.push.field(MESHLET_BASE_FIELD).is_some_and(|f| f.dwords == 1),
        "{}: mesh lowering has no one-dword {MESHLET_BASE_FIELD} push field",
        input.key
    );
    m.lowered.stage = Stage::Mesh;
    m.lowered.workgroup = Some(m.workgroup);
    Ok(m)
}

/// Push field holding the first meshlet ID of a draw (`v5 = meshlet_base + WorkgroupID.x`).
pub const MESHLET_BASE_FIELD: &str = "meshlet_base";

/// SGPR file bits that the hardware does not provide in this form (everything but s3 and the user dwords).
fn dead_sgprs(user: u32) -> u128 {
    // M0 is not an LDS limit on RDNA (`ds_*` only carry it in the register model); EXEC is set by the program.
    let keep = |r: u32| r == 3 || r == 124 || (USER_BASE..USER_BASE + user).contains(&r);
    (0..128u32).filter(|r| !keep(*r) && *r != 126 && *r != 127).fold(0u128, |m, r| m | 1u128 << r)
}

pub(super) fn prepare(cx: &mut Ctx<'_>, prog: &Program) -> Result<()> {
    let facts = meshlet::classify(prog)?;
    let cfg = crate::cfg::build(prog)?;
    let user = u32::from(cx.input.user_sgprs);
    ensure!(USER_BASE + user <= 106, "user SGPRs overflow the SGPR file");
    let rsrc2 = cx.input.register(super::RSRC2_GS).unwrap_or(0);
    let rsrc2_user = ((rsrc2 >> 1) & 0x1f) | (((rsrc2 >> 27) & 1) << 5);
    ensure!(rsrc2_user == user, "RSRC2_GS USER_SGPR {rsrc2_user} disagrees with {user} FXDB user dwords");
    ensure!(rsrc2 & 1 == 0, "scratch-enabled NGG stage (s5 scratch offset) is not modelled");
    ensure!(rsrc2 & (1 << 18) == 0, "OC_LDS_EN (tessellation) NGG stage");

    // s3 is read only as the wave ID in the thread group (bits 27:24); the native schedule defines it exactly.
    let first_s3_write = prog
        .ins
        .iter()
        .position(|i| super::register_access(i).is_some_and(|a| a.writes_s(3)))
        .unwrap_or(prog.ins.len());
    ensure!(
        cfg.loops.iter().all(|l| {
            let at = |idx: usize| cfg.blocks.iter().position(|b| b.first <= idx && idx <= b.last);
            at(first_s3_write.min(prog.ins.len() - 1)).is_none_or(|w| !(l.header..=*l.body.iter().next_back().unwrap_or(&l.header)).contains(&w) || l.header > w)
        }),
        "s3 is redefined inside a loop"
    );
    for b in &cfg.blocks {
        for idx in b.first..=b.last.min(first_s3_write) {
            let i = &prog.ins[idx];
            let Some(a) = super::register_access(i) else { continue };
            if a.reads_s(3) && idx < first_s3_write {
                let wave_id = i.nw == 2
                    && ((i.name == "s_bfe_u32" && i.w[1] == 0x4_0018) || (i.name == "s_and_b32" && i.w[1] == 0x0f00_0000));
                if !wave_id {
                    bail!("s3 (merged wave info) is read as more than the wave ID at {:#x} ({})", i.pc, i.name);
                }
            }
        }
    }
    // Hardware VGPRs of a merged ES/GS wave: GS inputs v0..v4, ES inputs v5.. (ES_VGPR_COMP_CNT <= 3: v5..v8).
    // v5 reaches the program only through the verified LDS distribution write, which the native stage feeds with
    // the meshlet ID; any other read of it before its first write would see a hardware vertex ID.
    let writer = prog.ins.iter().position(|i| i.pc == facts.distribution_write_pc).context("distribution write")?;
    let first_v5_write = prog
        .ins
        .iter()
        .position(|i| super::register_access(i).is_some_and(|a| a.vwrite[0] >> 5 & 1 == 1))
        .unwrap_or(prog.ins.len());
    for (idx, i) in prog.ins.iter().enumerate().take(first_v5_write + 1) {
        if idx != writer && super::register_access(i).is_some_and(|a| a.reads_v(5)) {
            return Err(crate::Unsupported {
                pc: i.pc,
                enc: Some(i.enc),
                mnemonic: i.name,
                reason: "NGG fast-launch hardware VGPR v5 is read outside the LDS distribution write".into(),
            }
            .into());
        }
    }
    // SGPRs: lane-exact definedness proof (scalar state is uniform per wave). VGPRs: the hardware GS/ES VGPRs are
    // not provided to the native stage; they are zero-initialised and the program must not read one before it
    // writes it in the straight-line entry prefix (up to the first branch). Later reads of a dead lane's partially
    // defined temporaries (EXEC-empty bypass arms) are not distinguishable from hardware reads by a static
    // definedness analysis, so the remaining VGPR claim is an inference recorded in `Lowered::notes`.
    if let Err(u) = crate::vs_inputs::prove_defined(prog, &cfg, 0, 0, dead_sgprs(user), &[])?
        && !mesh_shift_proof::prove(prog, &cfg, user)
    {
        let i = &prog.ins[u.idx];
        return Err(crate::Unsupported {
            pc: i.pc,
            enc: Some(i.enc),
            mnemonic: i.name,
            reason: format!("NGG fast-launch entry register {} has no proven definition or native equivalent", u.reg),
        }
        .into());
    }
    let mut hw_v = [0x1ffu128, 0];
    hw_v[0] &= !(1 << 5);
    for idx in cfg.blocks[0].first..=cfg.blocks[0].last {
        let i = &prog.ins[idx];
        let a = super::register_access(i).context("register model")?;
        if a.vread[0] & hw_v[0] != 0 && !(idx == writer && a.vread[0] & hw_v[0] & !1 == 0) {
            return Err(crate::Unsupported {
                pc: i.pc,
                enc: Some(i.enc),
                mnemonic: i.name,
                reason: format!("NGG fast-launch hardware VGPR v{} is read in the entry prefix", (a.vread[0] & hw_v[0]).trailing_zeros()),
            }
            .into());
        }
        hw_v[0] &= !a.vwrite[0];
    }

    // One alloc message, one first export block after it, outside every loop: SetMeshOutputs is emitted once there.
    let block_of = |pc: u32| cfg.blocks.iter().position(|b| prog.ins[b.first..=b.last].iter().any(|i| i.pc == pc));
    let sendmsg_block = block_of(facts.allocation_pc).context("unreachable GS_ALLOC_REQ")?;
    let export_block = cfg
        .blocks
        .iter()
        .position(|b| prog.ins[b.first..=b.last].iter().any(|i| i.enc == Enc::EXP))
        .context("no export")?;
    ensure!(sendmsg_block < export_block, "the first export block does not follow the GS_ALLOC_REQ block");
    ensure!(
        cfg.loops.iter().all(|l| !l.body.contains(&sendmsg_block) && !l.body.contains(&export_block)),
        "GS_ALLOC_REQ or the first export lies inside a loop"
    );

    // Entry state: user dword k = s(12 + k), s3 = wave ID << 24, v5 = native meshlet ID.
    for k in 0..user {
        let x = cx.push_dword(k);
        cx.set_s(USER_BASE + k, x);
    }
    let t = cx.b.t_u32;
    let lin = cx.builtin_var(builtin::LOCAL_INVOCATION_INDEX, sc::INPUT, t);
    let lin = cx.b.load(t, lin);
    let six = cx.b.ku(6);
    let wave = cx.b.bin(op::SHIFT_RIGHT_LOGICAL, lin, six);
    let k24 = cx.b.ku(24);
    let s3 = cx.b.bin(op::SHIFT_LEFT, wave, k24);
    cx.set_s(3, s3);
    let at = cx.push_field(MESHLET_BASE_FIELD, 1);
    let base = cx.push_dword(at);
    let v3 = cx.b.t_v3u;
    let wg = cx.builtin_var(builtin::WORKGROUP_ID, sc::INPUT, v3);
    let wg = cx.b.load(v3, wg);
    let x = cx.b.emit(op::COMPOSITE_EXTRACT, t, &[wg, 0]);
    let id = cx.b.bin(op::I_ADD, base, x);
    cx.set_v_unmasked(5, id);
    let zero = cx.b.ku(0);
    for r in [0, 1, 2, 3, 4, 6, 7, 8] {
        cx.set_v_unmasked(r, zero);
    }
    cx.note(
        "NGG fast-launch mesh: workgroup = 2 Wave64 waves; v5 = push meshlet_base + WorkgroupID.x; user dword k = s8+k; \
         counts from GS_ALLOC_REQ (m0) feed SetMeshOutputsEXT once at the first export block",
    );

    let dims = cx.b.global_var(sc::WORKGROUP, t);
    cx.scratch.insert(KEY, Box::new(State { export_block, dims, position: None, primitives: None, params: vec![] }));
    Ok(())
}

/// Block index where `SetMeshOutputsEXT` is emitted (uniformly, before the block's operations).
pub(crate) fn outputs_site(cx: &Ctx<'_>) -> Option<usize> {
    cx.scratch.get(KEY).and_then(|v| v.downcast_ref::<State>()).map(|s| s.export_block)
}

/// Uniform emission point: publish (wave 0 wrote `m0`), rendezvous, then declare the output counts.
pub(crate) fn emit_set_outputs(cx: &mut Ctx<'_>) {
    let dims = state(cx).dims;
    let t = cx.b.t_u32;
    cx.b.barrier();
    let m0 = cx.b.load(t, dims);
    let k = cx.b.ku(0xfff);
    let verts = cx.b.bin(op::BITWISE_AND, m0, k);
    let twelve = cx.b.ku(12);
    let sh = cx.b.bin(op::SHIFT_RIGHT_LOGICAL, m0, twelve);
    let prims = cx.b.bin(op::BITWISE_AND, sh, k);
    cx.b.emit_void(SET_MESH_OUTPUTS_EXT, &[verts, prims]);
}

/// `s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)`: publish `m0` for the uniform SetMeshOutputs site.
pub(super) fn sendmsg(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
    if i.simm16() != 9 {
        return Err(cx.unsupported(idx, format!("s_sendmsg {:#x} in a fast-launch NGG program", i.simm16())));
    }
    let m0 = cx.s(124);
    let dims = state(cx).dims;
    cx.b.store(dims, m0);
    Ok(())
}

fn lane_index(cx: &mut Ctx<'_>) -> u32 {
    let t = cx.b.t_u32;
    let v = cx.builtin_var(builtin::LOCAL_INVOCATION_INDEX, sc::INPUT, t);
    cx.b.load(t, v)
}

fn primitives_var(cx: &mut Ctx<'_>) -> u32 {
    if let Some(v) = state(cx).primitives {
        return v;
    }
    let u3 = cx.b.t_v3u;
    let arr = cx.b.array(u3, MAX_PRIMITIVES, None);
    let v = cx.b.global_var(sc::OUTPUT, arr);
    cx.b.decorate(v, deco::BUILTIN, &[PRIMITIVE_TRIANGLE_INDICES_EXT]);
    state(cx).primitives = Some(v);
    v
}

/// `exp prim`: the connectivity dword of the executing GS thread (one triangle per thread).
pub(super) fn prim_export(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
    if i.w[0] != 0xf800_0941 || i.nw != 2 || i.w[1] > 0xff {
        return Err(cx.unsupported(idx, "primitive export is not the one-dword connectivity form"));
    }
    let word = cx.v(i.w[1] & 0xff);
    let var = primitives_var(cx);
    let lane = lane_index(cx);
    let (t, u3) = (cx.b.t_u32, cx.b.t_v3u);
    let k = cx.b.ku(0x1ff);
    let (s1, s2) = (cx.b.ku(10), cx.b.ku(20));
    let a = cx.b.bin(op::BITWISE_AND, word, k);
    let b1 = cx.b.bin(op::SHIFT_RIGHT_LOGICAL, word, s1);
    let b = cx.b.bin(op::BITWISE_AND, b1, k);
    let c1 = cx.b.bin(op::SHIFT_RIGHT_LOGICAL, word, s2);
    let c = cx.b.bin(op::BITWISE_AND, c1, k);
    let tri = cx.b.emit(op::COMPOSITE_CONSTRUCT, u3, &[a, b, c]);
    let _ = t;
    cx.if_active(|cx| {
        let ptr = cx.b.ptr_to(sc::OUTPUT, u3, var, &[lane]);
        cx.b.store(ptr, tri);
        Ok(())
    })
}

/// `PA_CL_VS_OUT_CNTL` as a clip-distance layout: `Some(n)` when its POS1/POS2 meaning is exactly "clip distances"
/// (CLIP_DIST_ENA_0..7 in bits 0..7, CCDIST0/1_VEC_ENA in bits 22/23, no cull distances, point size, edge flag, layer,
/// viewport, kill, misc vector, side bus or VRS bits); `n` is the highest enabled distance plus one.
fn clip_layout(input: &StageInput<'_>) -> Option<u32> {
    let c = input.register(super::PA_CL_VS_OUT_CNTL)?;
    let enabled = c & 0xff;
    let vecs = (c >> 22) & 3;
    let allowed = 0xff | (3 << 22);
    // distance i travels in POS1 (i < 4) or POS2 (i >= 4): its vector must be enabled
    let covered = (0..8).all(|i| enabled >> i & 1 == 0 || vecs >> (i / 4) & 1 == 1);
    (c & !allowed == 0 && enabled != 0 && covered).then(|| 32 - enabled.leading_zeros())
}

fn position_var(cx: &mut Ctx<'_>) -> u32 {
    if let Some(v) = state(cx).position {
        return v;
    }
    let f4 = cx.b.t_v4f;
    let clip = clip_layout(cx.input);
    let per_vertex = match clip {
        Some(n) => {
            let f = cx.b.t_f32;
            let arr = cx.b.array(f, n, None);
            cx.b.capability(CLIP_DISTANCE_CAP);
            cx.b.struct_ty(&[f4, arr])
        }
        None => cx.b.struct_ty(&[f4]),
    };
    cx.b.decorate(per_vertex, deco::BLOCK, &[]);
    cx.b.member_decorate(per_vertex, 0, deco::BUILTIN, &[builtin::POSITION]);
    if clip.is_some() {
        cx.b.member_decorate(per_vertex, 1, deco::BUILTIN, &[CLIP_DISTANCE]);
        cx.outputs.push(IoSlot { location: 0, semantic: 0, components: clip.unwrap_or(0) as u8, builtin: Some("ClipDistance"), flat: false });
    }
    let arr = cx.b.array(per_vertex, MAX_VERTICES, None);
    let v = cx.b.global_var(sc::OUTPUT, arr);
    cx.outputs.push(IoSlot { location: 0, semantic: 0, components: 4, builtin: Some("Position"), flat: false });
    state(cx).position = Some(v);
    v
}

fn param_var(cx: &mut Ctx<'_>, slot: &IoSlot) -> u32 {
    let at = |cx: &mut Ctx<'_>| state(cx).params.iter().find(|p| p.0 == slot.location).map(|p| p.1);
    if let Some(v) = at(cx) {
        return v;
    }
    let f4 = cx.b.t_v4f;
    let arr = cx.b.array(f4, MAX_VERTICES, None);
    let v = cx.b.global_var(sc::OUTPUT, arr);
    cx.b.decorate(v, deco::LOCATION, &[slot.location]);
    if slot.flat {
        cx.b.decorate(v, deco::FLAT, &[]);
    }
    cx.outputs.push(slot.clone());
    state(cx).params.push((slot.location, v));
    v
}

fn store_vec(cx: &mut Ctx<'_>, e: &Export, var: u32, position: bool) -> Result<()> {
    let lane = lane_index(cx);
    let (f, f4) = (cx.b.t_f32, cx.b.t_v4f);
    let mut comps = [0u32; 4];
    for c in 0..4 {
        if e.mask & (1 << c) != 0 {
            let bits = cx.v(e.src[c]);
            comps[c] = cx.b.tf(bits);
        }
    }
    let zero = cx.b.ku(0);
    cx.if_active(|cx| {
        if position {
            let v = cx.b.emit(op::COMPOSITE_CONSTRUCT, f4, &comps);
            let ptr = cx.b.ptr_to(sc::OUTPUT, f4, var, &[lane, zero]);
            cx.b.store(ptr, v);
        } else {
            for c in (0..4).filter(|c| e.mask & (1 << c) != 0) {
                let k = cx.b.ku(c as u32);
                let ptr = cx.b.ptr_to(sc::OUTPUT, f, var, &[lane, k]);
                cx.b.store(ptr, comps[c]);
            }
        }
        Ok(())
    })
}

/// POS0 / PARAMn export of the executing ES thread (vertex slot = thread index).
pub(crate) fn export(cx: &mut Ctx<'_>, idx: usize, e: Export) -> Result<()> {
    if e.compressed || e.valid_mask {
        return Err(cx.unsupported(idx, "compressed/valid-mask mesh export"));
    }
    match e.target {
        12 if e.mask == 15 => {
            let var = position_var(cx);
            store_vec(cx, &e, var, true)
        }
        32..=63 if e.mask != 0 => {
            if let Some((lo, hi)) = crate::io::f16_param(cx, e.target - 32)
                .map_err(|x| cx.unsupported(idx, x.to_string()))?
            {
                ensure!(
                    crate::varying_link::mirror(cx, lo.semantic).is_none(),
                    "PARAM{} is_f16 semantic is also read flat (P0)", e.target - 32
                );
                let lo_var = param_var(cx, &lo);
                let hi_var = hi.as_ref().map(|s| param_var(cx, s));
                let lane = lane_index(cx);
                return crate::io::store_f16_param(cx, e, lo_var, hi_var, Some(lane));
            }
            let slot = crate::io::param_slot(cx.input, e.target - 32).map_err(|x| cx.unsupported(idx, x.to_string()))?;
            if let Some(p) = crate::varying_link::packed(cx, slot.semantic) {
                ensure!(e.mask & (1 << p.source_channel) != 0, "missing packed mesh export component");
                let var = param_var(cx, &crate::io::slot(p.location, 4, None));
                let mut moved = Export { mask: 1 << p.channel, ..e };
                moved.src[p.channel as usize] = e.src[p.source_channel as usize];
                store_vec(cx, &moved, var, false)?;
            } else {
                let var = param_var(cx, &slot);
                let mask = e.mask & !crate::varying_link::reserved_channels(cx, slot.location);
                store_vec(cx, &Export { mask, ..e }, var, false)?;
            }
            if let Some(m) = crate::varying_link::mirror(cx, slot.semantic) {
                ensure!(e.mask & m.channels == m.channels, "PARAM{} export omits a P0 mirror channel", e.target - 32);
                let mirror = IoSlot { location: m.location, flat: true, ..slot };
                let var = param_var(cx, &mirror);
                let mask = if m.location == slot.semantic { m.channels } else { e.mask };
                store_vec(cx, &Export { mask, ..e }, var, false)?;
            }
            Ok(())
        }
        13 | 14 if e.mask != 0 => {
            let Some(n) = clip_layout(cx.input) else {
                return Err(cx.unsupported(idx, "POS1/POS2 export whose PA_CL_VS_OUT_CNTL meaning is not pure clip distances"));
            };
            let c = cx.input.register(super::PA_CL_VS_OUT_CNTL).unwrap_or(0);
            let vec = (e.target - 13) * 4;
            if c >> (22 + (e.target - 13)) & 1 == 0 {
                return Err(cx.unsupported(idx, "POS1/POS2 export of a disabled clip-distance vector"));
            }
            let var = position_var(cx);
            let lane = lane_index(cx);
            let (f, t) = (cx.b.t_f32, cx.b.t_u32);
            let one = cx.b.kf(1.0);
            let k1 = cx.b.ku(1);
            let mut vals = vec![];
            for c_i in 0..4u32 {
                let d = vec + c_i;
                if d >= n {
                    break;
                }
                let enabled = c >> d & 1 == 1;
                let v = if enabled && e.mask >> c_i & 1 == 1 {
                    let bits = cx.v(e.src[c_i as usize]);
                    cx.b.tf(bits)
                } else {
                    // not enabled (no plane) or not exported: +1.0 never clips
                    one
                };
                vals.push((d, v));
            }
            let _ = t;
            cx.if_active(|cx| {
                for (d, v) in vals {
                    let kd = cx.b.ku(d);
                    let ptr = cx.b.ptr_to(sc::OUTPUT, f, var, &[lane, k1, kd]);
                    cx.b.store(ptr, v);
                }
                Ok(())
            })
        }
        _ => Err(cx.unsupported(idx, "unsupported position sideband/cull distance export of a mesh stage")),
    }
}

/// Execution modes, capability and the SPIR-V 1.4 module-scope interface for the finished mesh module.
pub(crate) fn assemble(mut b: Builder, main: u32, ty: u32) -> Vec<u32> {
    b.capability(MESH_SHADING_EXT);
    b.extension("SPV_EXT_mesh_shader");
    for mode in [vec![26, MAX_VERTICES], vec![OUTPUT_PRIMITIVES_EXT, MAX_PRIMITIVES], vec![OUTPUT_TRIANGLES_EXT]] {
        let mut args = vec![main];
        args.extend(mode);
        put(&mut b.exec_modes, op::EXEC_MODE, &args);
    }
    let generic = b.assemble(MESH_EXT, main, ty);
    // SPIR-V 1.4: every module-scope variable the entry point can reach is part of its interface.
    let mut vars = vec![];
    let mut i = 5;
    while i < generic.len() {
        let end = i + (generic[i] >> 16) as usize;
        if generic[i] as u16 == op::VARIABLE && generic[i + 3] != 7 {
            vars.push(generic[i + 2]);
        }
        i = end;
    }
    let mut out = generic[..5].to_vec();
    out[1] = 0x0001_0400;
    let mut i = 5;
    while i < generic.len() {
        let end = i + (generic[i] >> 16) as usize;
        let w = &generic[i..end];
        if w[0] as u16 == op::ENTRY_POINT {
            let name_words = crate::builder::str_words("main").len();
            let head = &w[1..3 + name_words];
            let mut ep = head.to_vec();
            ep.extend(&vars);
            put(&mut out, op::ENTRY_POINT, &ep);
        } else {
            out.extend_from_slice(w);
        }
        i = end;
    }
    out
}

/// A user-data bit that switches the meshlet ID source from the LDS group ID (direct) to a typed load from a GPU
/// index list (`buffer_load_format_x` through a runtime-indexed V# table): the engine's culled-meshlet list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndirectSelection {
    pub user_dword: u32,
    pub mask: u32,
    pub branch_pc: u32,
}

// Follow the value at the test, not the register's final value. FXDB 0-5136
// copies s[18:19] to s[44:45] before a forward conditional and tests s44.
// Every reaching definition must trace back to the same entry SGPR.
fn selector_origin(prog: &Program, test: usize, branch: u32, src: u32) -> Option<u32> {
    let cfg = crate::cfg::build(prog).ok()?;
    let start = cfg.blocks.iter().position(|b| b.first <= test && test <= b.last)?;
    if prog.ins[cfg.blocks[start].last].pc != branch {
        return None;
    }
    let mut work = vec![(start, test, src)];
    let mut seen = std::collections::BTreeSet::new();
    let mut origin = None;
    while let Some((id, end, mut reg)) = work.pop() {
        if !seen.insert((id, end, reg)) {
            continue;
        }
        let block = &cfg.blocks[id];
        for i in prog.ins[block.first..end].iter().rev() {
            let Some((first, count)) = crate::sr::plan::sgpr_writes(i, false) else { continue };
            if !(first..first + count).contains(&reg) {
                continue;
            }
            if !matches!(i.name, "s_mov_b32" | "s_mov_b64") {
                return None;
            }
            let source = i.w[0] & 0xff;
            if source + count > 106 {
                return None;
            }
            reg = source + (reg - first);
        }
        if id == 0 && origin.replace(reg).is_some_and(|prior| prior != reg) {
            return None;
        }
        for &pred in &block.pred {
            work.push((pred, cfg.blocks[pred].last + 1, reg));
        }
    }
    origin?.checked_sub(USER_BASE)
}

/// `s_and_b32 t, s(8+k), MASK ; s_cmp_lg_u32 0, t ; s_cbranch_scc0 -> direct` where the fall-through arm loads the
/// list entry with a typed buffer load and ends in an unconditional jump to the join shared with the direct arm.
/// Native selection draws one workgroup per selected meshlet (`meshlet_base + WorkgroupID.x`), so the direct arm
/// (flag clear) is the only arm the lowering keeps. Returns `None` when the program has no such switch.
pub fn indirect_selection(prog: &Program) -> Option<IndirectSelection> {
    direct_selector(prog, (106 - USER_BASE) as u16)
}

/// Prove that USER[10] is used only to select the list on the direct depth path.
/// In these audited programs the entry value of s18 feeds the mask at 0x4c.
/// Its reads at 0x88/0x90 are confined to the skipped list arm, and 0x2ec
/// overwrites it before any further direct-path use. A matching branch alone
/// cannot establish that the remaining bits are unused.
pub fn direct_selector_only(input: &StageInput<'_>) -> Result<Option<IndirectSelection>> {
    use sha2::{Digest, Sha256};
    const AUDITED: [&str; 4] = [
        "796e622db123eb0c92202245f20d20a7c05e0f724b8aed114961ece531c55155",
        "c0b2b9e69826f67e090c96f30cb5c7b28049b5c6bd79d7da1271fdb5d950cb94",
        "02237083e6adb52d6a8f046178a471e8930c7a22357f8452ed93e9b5974a0c39",
        "6ab711509e2dbe502a3ac3deb65ddc12717ca1e127d23e8966ff57d40c6cad42",
    ];
    if !is_fast_launch(input) || super::user_sgpr_base(input) != 8 || input.user_sgprs != 11 {
        return Ok(None);
    }
    let digest = format!("{:x}", Sha256::digest(input.code));
    if !AUDITED.contains(&digest.as_str()) {
        return Ok(None);
    }
    let prog = crate::decode(input.code)?;
    let expected = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 0x7c };
    Ok(direct_selector(&prog, input.user_sgprs).filter(|sel| *sel == expected))
}

/// Material variant of the direct depth path. At 0x14 the copy to s44:45
/// preserves both the list selector and the material offset. The branch at
/// 0x7c skips the list reads at 0x88/0x90, while s45 remains live for binding
/// 7 at 0x71c, 0x738, 0x7c0 and 0x7c8. USER[11] needs a separate producer.
pub fn direct_material_selector(input: &StageInput<'_>) -> Result<Option<IndirectSelection>> {
    use sha2::{Digest, Sha256};
    const AUDITED: &str = "818fb45511742872e1868e586aa00e7b727e49ca791e65a7c97571e134fc2da0";
    if !is_fast_launch(input) || super::user_sgpr_base(input) != 8 || input.user_sgprs != 12
        || input.code.len() != 5024 || format!("{:x}", Sha256::digest(input.code)) != AUDITED
    {
        return Ok(None);
    }
    let prog = crate::decode(input.code)?;
    let expected = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 0x7c };
    Ok(direct_selector(&prog, input.user_sgprs).filter(|sel| *sel == expected))
}

// A direct dispatch supplies the group ID. In the nested form only the
// outer branch bypasses both typed queue reads. Preserve the shift and
// instance calculations on either side of the join (e.g. VS1849 at 0x228).
// List-backed dispatches still use list_selector and the native UINT table.
fn direct_group_selector(prog: &Program, user: u16, base: u32) -> Option<IndirectSelection> {
    if let Some(sel) = nested_list_selection(prog) {
        return (base == USER_BASE && sel.user_dword < u32::from(user)).then_some(sel);
    }
    direct_selector(prog, user)
}

fn direct_selector(prog: &Program, user: u16) -> Option<IndirectSelection> {
    // A nested selector's inner branch chooses between two lists, never the group ID.
    if nested_list_selection(prog).is_some() {
        return None;
    }
    for (k, i) in prog.ins.iter().enumerate() {
        // form A: s_and_b32 t, s(8+k), BIT ; s_cmp_lg_u32 0, t ; form B: s_bitcmp1_b32 s(8+k), bit
        let (src, mask, dst) = if i.name == "s_and_b32" && i.nw == 2 && i.w[1].count_ones() == 1 {
            (i.w[0] & 0xff, i.w[1], Some((i.w[0] >> 16) & 0x7f))
        } else if i.name == "s_bitcmp1_b32" && i.nw == 1 && (128..160).contains(&((i.w[0] >> 8) & 0xff)) {
            (i.w[0] & 0xff, 1u32 << (((i.w[0] >> 8) & 0xff) - 128), None)
        } else {
            continue;
        };
        if src >= 106 {
            continue;
        }
        let Some(window) = prog.ins.get(k + 1..(k + 16).min(prog.ins.len())) else { continue };
        let is_cmp = |c: &Inst| {
            dst.is_some_and(|dst| {
                c.name == "s_cmp_lg_u32"
                    && ((c.w[0] & 0xff == dst && (c.w[0] >> 8) & 0xff == 128) || (c.w[0] & 0xff == 128 && (c.w[0] >> 8) & 0xff == dst))
            })
        };
        // the SCC-producing instruction must be the last SCC writer before the branch
        let Some(br) = (if let Some(temp) = dst {
            window.iter().position(is_cmp).and_then(|c| {
                let overwritten = window[..c].iter().any(|op| {
                    crate::sr::plan::sgpr_writes(op, false)
                        .is_some_and(|(first, count)| (first..first + count).contains(&temp))
                });
                if overwritten { None } else { window.get(c + 1) }
            })
        } else {
            window.iter().find(|x| x.name == "s_cbranch_scc0" || x.name == "s_cbranch_scc1")
        }) else {
            continue;
        };
        if br.name != "s_cbranch_scc0" {
            continue;
        }
        let target = br.branch_target();
        let Some(t) = prog.ins.iter().position(|x| x.pc == target) else { continue };
        let Some(before) = t.checked_sub(1).and_then(|b| prog.ins.get(b)) else { continue };
        let loads = prog.ins.get(k..t).is_some_and(|r| r.iter().any(|x| x.enc == Enc::MUBUF && x.name.starts_with("buffer_load_format")));
        if before.name == "s_branch" && before.branch_target() > target && loads {
            let user_dword = selector_origin(prog, k, br.pc, src)?;
            return (user_dword < u32::from(user)).then_some(IndirectSelection { user_dword, mask, branch_pc: br.pc });
        }
    }
    None
}

const LIST_TABLE: &str = "USER[0]{0x20}+0x0[]";

/// 00300380 publishes a different list word from the 001AE14C proxy path.
/// Check the consumer's addressing before exposing that contract to the host.
pub fn model_list_selector(input: &StageInput<'_>) -> Result<Option<IndirectSelection>> {
    if !is_fast_launch(input) || super::user_sgpr_base(input) != USER_BASE {
        return Ok(None);
    }
    Ok(model_list_selection(&crate::decode(input.code)?, input.user_sgprs))
}

// VS6303..6306. PC 7C branches to the direct arm. On fallthrough, PCs
// 80..CC read list[(word >> 10 & 0x1ffff) * 16 + group] & 0xffff.
// The table and group registers vary even within the same technique.
fn model_list_selection(prog: &Program, user: u16) -> Option<IndirectSelection> {
    let sel = direct_selector(prog, user)?;
    let ins = &prog.ins;
    let at = ins.binary_search_by_key(&sel.branch_pc, |i| i.pc).ok()?;
    let test = at.checked_sub(8)?;
    let [flag, lds, wait, header, first, ready, count, cmp, skip] = ins.get(test..=at)? else {
        return None;
    };
    // VS2887 and VS6257 copy USER[10] before reusing s18 for the group.
    // Prove the source at both the flag test and entry to the list arm.
    let selector = flag.w[0] & 0xff;
    if sel.user_dword != 10 || sel.mask != 1 << 28
        || selector >= 106
        || selector_origin(prog, test, sel.branch_pc, selector)? != 10
        || selector_origin(prog, at, sel.branch_pc, selector)? != 10
        || selector_origin(prog, at, sel.branch_pc, 8)? != 0
        || selector_origin(prog, at, sel.branch_pc, 9)? != 1
    {
        return None;
    }
    let group = (first.w[0] >> 17) & 0xff;
    let limit = count.sdst7();
    if flag.name != "s_and_b32" || flag.sdst7() != 107 || flag.w[0] & 0xffff != (0xff00 | selector) || flag.lit() != Some(sel.mask)
        || lds.name != "ds_read_b32" || lds.w[1] != 0 || wait.name != "s_waitcnt"
        || header.name != "s_buffer_load_dword" || (header.w[0] >> 6) & 0x7f != 106
        || first.name != "v_readfirstlane_b32" || first.w[0] & 0x1ff != 256
        || group >= 106 || group == limit || group == selector || ready.name != "s_waitcnt"
        || count.name != "s_and_b32" || count.w[0] & 0xffff != 0xff6a || count.lit() != Some(0x1ffff)
        || cmp.name != "s_cmp_lg_u32" || cmp.w[0] & 0xffff != 0x6b80
    {
        return None;
    }
    let [table, a, b, c, d, e, f, g, w1, load, w2, low, jump] = ins.get(at + 1..at + 14)? else {
        return None;
    };
    // VS847 schedules both index operations before their block counterparts.
    // VS733 also places the independent address add after the descriptor load.
    let (block, index, scale, mask, add, w0, view) = match (a.name, e.name) {
        ("s_bfe_u32", "v_add_nc_u32") => (a, b, c, d, e, f, g),
        ("s_lshl_b32", "v_add_nc_u32") => (b, a, d, c, e, f, g),
        ("s_lshl_b32", "s_waitcnt") => (b, a, d, c, g, e, f),
        _ => return None,
    };
    let [direct, nop, clamp, mov, join] = ins.get(at + 14..at + 19)? else { return None };
    let base = (table.w[0] >> 6) & 0x7f;
    let table_regs = base..base + 4;
    // VS6303 and VS2715/2716 commute the group and scaled block at PC A0.
    // Keep the full SDWA dword selectors, scalar sources and v0 destination.
    let address_add = |src0: u32, src1: u32| {
        add.w[0] == (0x4a00_00f9 | (src1 << 9)) && add.w[1] == (0x8686_0600 | src0)
    };
    let sop = |i: &Inst, name: &str, dst, args| i.name == name && i.sdst7() == dst && i.w[0] & 0xffff == args;
    if skip.branch_target() != direct.pc || jump.name != "s_branch" || jump.branch_target() != join.pc
        || table.name != "s_load_dwordx4" || table.w[0] & !(0x7f << 6) != 0xf408_0004
        || table.w[1] != 0xfa00_0020 || base % 4 != 0 || base + 4 > 106
        || table_regs.contains(&selector) || table_regs.contains(&group)
        // The descriptor index is the low ten bits, in units of 16 bytes.
        || !sop(block, "s_bfe_u32", 106, 0xff00 | selector) || block.lit() != Some(0x11_000a)
        || !sop(index, "s_lshl_b32", 107, 0x8400 | selector) || !sop(scale, "s_lshl_b32", 106, 0x846a)
        || !sop(mask, "s_and_b32", 107, 0xff6b) || mask.lit() != Some(0x3ff0)
        || add.name != "v_add_nc_u32" || !(address_add(group, 106) || address_add(106, group))
        || [w0, w1, w2].iter().any(|i| i.name != "s_waitcnt")
        || view.name != "s_buffer_load_dwordx4" || view.w[0] != (0xf428_0000 | (base << 6) | (base >> 1))
        || view.w[1] != 0xd600_0000
        || load.name != "buffer_load_format_x" || load.w[0] != 0xe000_2000 || load.w[1] != (0x8000_0000 | (base << 14))
        || low.name != "v_and_b32" || low.w[0] != 0x3600_00ff || low.lit() != Some(0xffff)
        || direct.name != "s_cmp_lt_u32" || direct.w[0] & 0xffff != (limit << 8 | group)
        || nop.name != "s_nop" || !sop(clamp, "s_cselect_b32", 106, 0x8000 | group)
        || mov.name != "v_mov_b32" || mov.w[0] & 0x01fe_01ff != 106
        || join.name != "v_readfirstlane_b32" || join.w[0] & 0x1ff != 256
    {
        return None;
    }
    Some(sel)
}

/// Recover the entry USER dword controlling a fast-launch program's two
/// list arms. This inspects the original code without changing either arm.
/// A caller must still supply the runtime table type when lowering.
pub fn mesh_list_selector(input: &StageInput<'_>) -> Result<Option<IndirectSelection>> {
    if !is_fast_launch(input) || super::user_sgpr_base(input) != USER_BASE {
        return Ok(None);
    }
    let prog = crate::decode(input.code)?;
    Ok(nested_list_selection(&prog).filter(|sel| sel.user_dword < u32::from(input.user_sgprs)))
}

fn list_selector(prog: &Program, user: u16, reflection: &crate::reflect::ReflectOptions) -> Result<IndirectSelection> {
    let sel = nested_list_selection(prog).context("missing nested meshlet-list selector")?;
    ensure!(sel.user_dword < u32::from(user), "meshlet-list selector outside user data");
    ensure!(reflection.runtime_typed_vsharp.contains_key(LIST_TABLE), "missing runtime type for {LIST_TABLE}");
    Ok(sel)
}

/// FXDB 0-2262, PCs 130..228. Bit 28 skips both typed loads. Bit 27
/// selects between them, with the second load falling through to the join.
/// The only instruction between the first compare and branch is an SCC-neutral move.
fn nested_list_selection(prog: &Program) -> Option<IndirectSelection> {
    let ins = &prog.ins;
    for (k, window) in ins.windows(6).enumerate() {
        let [outer, mov, skip, table, inner, alt] = window else { continue };
        let src = outer.w[0] & 0xff;
        let tests = |i: &Inst, bit: u32| {
            i.name == "s_bitcmp1_b32" && i.nw == 1 && i.w[0] & 0xffff == src | ((128 + bit) << 8)
        };
        // The table is always loaded from s[8:9] + 0x20. Only its
        // four-register destination varies with register allocation.
        const SDST: u32 = 0x7f << 6;
        let dst = (table.w[0] & SDST) >> 6;
        if src >= 106
            || !tests(outer, 28)
            || mov.name != "s_mov_b32"
            || mov.sdst7() == src
            || skip.name != "s_cbranch_scc0"
            || table.name != "s_load_dwordx4"
            || table.nw != 2
            || table.w[0] & !SDST != 0xf408_0004
            || table.w[1] != 0xfa00_0020
            || dst % 4 != 0 || dst + 4 > 106 || (dst..dst + 4).contains(&src)
            || !tests(inner, 27)
            || alt.name != "s_cbranch_scc0"
        {
            continue;
        }
        let target = |br: &Inst| ins.binary_search_by_key(&br.branch_target(), |i| i.pc);
        let (Ok(second), Ok(join)) = (target(alt), target(skip)) else { continue };
        if second < k + 8 || second >= join {
            continue;
        }
        let jump = &ins[second - 1];
        let first = &ins[second - 2];
        let last = &ins[join - 1];
        let load = |i: &Inst| i.enc == Enc::MUBUF && i.name == "buffer_load_format_x";
        if jump.name == "s_branch"
            && jump.branch_target() == skip.branch_target()
            && load(first)
            && load(last)
            && (first.w[1] ^ last.w[1]) & 0xff00 == 0
        {
            let user_dword = selector_origin(prog, k, skip.pc, src)?;
            return Some(IndirectSelection { user_dword, mask: 1 << 28, branch_pc: skip.pc });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::StageKey;

    fn input_with(cntl: u32) -> StageInput<'static> {
        let mut i = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        i.shader_registers = vec![(super::super::PA_CL_VS_OUT_CNTL, cntl)];
        i
    }

    #[test]
    fn clip_layout_accepts_only_pure_clip_distance_vectors() {
        assert_eq!(clip_layout(&input_with(0x40_000f)), Some(4));
        assert_eq!(clip_layout(&input_with(0x40_0001)), Some(1));
        assert_eq!(clip_layout(&input_with(0xc0_00ff)), Some(8));
        // distance 4 needs the POS2 vector; cull distance, point size and misc vector are not modelled
        assert_eq!(clip_layout(&input_with(0x40_001f)), None);
        assert_eq!(clip_layout(&input_with(0x40_010f)), None);
        assert_eq!(clip_layout(&input_with(0x41_000f)), None);
        assert_eq!(clip_layout(&input_with(0x20_000f)), None);
        assert_eq!(clip_layout(&input_with(0)), None);
    }

    #[test]
    fn sgpr_entry_state_is_s3_user_dwords_and_exec_only() {
        let dead = dead_sgprs(10);
        for r in [3u32, 8, 17, 124, 126, 127] {
            assert_eq!(dead >> r & 1, 0, "s{r}");
        }
        for r in [0u32, 1, 2, 4, 7, 18, 105, 106, 107] {
            assert_eq!(dead >> r & 1, 1, "s{r}");
        }
    }

    fn decode(words: &[u32]) -> Program {
        let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        crate::decode::decode_program_general(&code).unwrap()
    }

    #[test]
    fn mesh_pair_remaps_f16_export_only_with_a_linked_plan() -> Result<()> {
        let prog = decode(&[0xf800_0243, 0x0000_0c07, 0xbf81_0000]);
        let mut input = input_with(0);
        input.wave32 = true;
        input.outputs = vec![0x300404, 0x050c];
        let code = 0xbf81_0000u32.to_le_bytes();
        let mut ps = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        ps.inputs = vec![0x300004, 0];
        ps.interpolants = vec![(0x300004, Some(0x300404)), (0, None)];
        assert!(needs_mesh_link(&input, &ps)?);
        let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
        cx.init_entry()?;
        cx.scratch.insert(KEY, Box::new(State {
            export_block: 0, dims: 0, position: None, primitives: None, params: vec![],
        }));
        let e = crate::io::export(&prog.ins[0]);
        assert!(export(&mut cx, 0, e).is_err());
        cx.scratch.insert("flat_varying_mirrors", Box::new(crate::varying_link::plan(&input, &ps)?));
        export(&mut cx, 0, e)?;
        assert_eq!(state(&mut cx).params.iter().map(|p| p.0).collect::<Vec<_>>(), [4, 1]);
        Ok(())
    }

    #[test]
    fn mesh_low_only_f16_param_stores_just_param8_x() -> Result<()> {
        let prog = decode(&[0xf800_0281, 0x0000_0002, 0xbf81_0000]);
        let mut input = input_with(0);
        input.wave32 = true;
        input.outputs = vec![0, 0x100808];
        let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
        cx.init_entry()?;
        cx.scratch.insert(KEY, Box::new(State {
            export_block: 0, dims: 0, position: None, primitives: None, params: vec![],
        }));
        let start = cx.b.body.len();
        export(&mut cx, 0, crate::io::export(&prog.ins[0]))?;
        let params = state(&mut cx).params.clone();
        assert_eq!(params.iter().map(|p| p.0).collect::<Vec<_>>(), [8]);
        let x = cx.b.ku(0);
        let mut body = &cx.b.body[start..];
        let mut pointers = vec![];
        let mut stores = vec![];
        while !body.is_empty() {
            let (inst, rest) = body.split_at((body[0] >> 16) as usize);
            match inst[0] as u16 {
                op::ACCESS_CHAIN if inst[3] == params[0].1 => {
                    assert_eq!(inst[5], x);
                    pointers.push(inst[2]);
                }
                op::STORE => stores.push(inst[1]),
                _ => {}
            }
            body = rest;
        }
        assert_eq!(pointers.len(), 1);
        assert_eq!(stores, pointers);
        Ok(())
    }

    #[test]
    fn mesh_f16_param_writes_masked_pairs_to_the_same_vertex() -> Result<()> {
        let prog = decode(&[0xf800_0243, 0x0000_0c07, 0xbf81_0000]);
        let mut input = input_with(0);
        input.wave32 = true;
        input.outputs.push(0x300404);
        let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
        cx.init_entry()?;
        cx.scratch.insert(KEY, Box::new(State {
            export_block: 0, dims: 0, position: None, primitives: None, params: vec![],
        }));
        let e = crate::io::export(&prog.ins[0]);
        let start = cx.b.body.len();
        export(&mut cx, 0, e)?;
        let params = state(&mut cx).params.clone();
        assert_eq!(params.iter().map(|p| p.0).collect::<Vec<_>>(), [4, 12]);
        let (lo, hi) = (params[0].1, params[1].1);
        let (x, y) = (cx.b.ku(0), cx.b.ku(1));
        let mut body = &cx.b.body[start..];
        let mut guarded = false;
        let mut writes = vec![];
        let mut pointers = vec![];
        let mut stores = vec![];
        while !body.is_empty() {
            let (inst, rest) = body.split_at((body[0] >> 16) as usize);
            match inst[0] as u16 {
                op::BRANCH_CONDITIONAL => guarded = true,
                op::ACCESS_CHAIN if inst[3] == lo || inst[3] == hi => {
                    assert!(guarded);
                    pointers.push(inst[2]);
                    writes.push((inst[3], inst[4], inst[5]));
                }
                op::STORE => stores.push(inst[1]),
                _ => {}
            }
            body = rest;
        }
        let lane = writes[0].1;
        assert_eq!(writes, [(lo, lane, x), (hi, lane, x), (lo, lane, y), (hi, lane, y)]);
        assert_eq!(stores, pointers);
        let mirror = crate::varying_link::Mirror { location: 1, channels: 3 };
        cx.scratch.insert("flat_varying_mirrors", Box::new(crate::varying_link::Mirrors {
            flat: [(4, mirror)].into(),
            ..Default::default()
        }));
        assert!(export(&mut cx, 0, e).unwrap_err().to_string().contains("P0"));
        Ok(())
    }

    // Synthetic diamond with independently allocated SGPRs, no title stage or material.
    fn model_words(base: u32, group: u32) -> Vec<u32> {
        let count = 24;
        let wait = 0xbf8c_0000;
        let mut words = vec![
            0xbf80_0000, // place for a clobber
            0x876b_ff12, 1 << 28, // flag
            0xd8d8_0000, 0, wait, // LDS read
            0xf420_1a82, 0xfa00_0000, // header
            0x7e00_0500 | (group << 17), wait,
            0x8700_ff6a | (count << 16), 0x1ffff,
            0xbf07_6b80, 0xbf84_0000, // compare and skip
        ];
        let skip = words.len() - 1;
        words.extend([
            0xf408_0004 | (base << 6), 0xfa00_0020, // runtime table
            0x93ea_ff12, 17 << 16 | 10, // block
            0x8f6b_8412, 0x8f6a_846a, 0x876b_ff6b, 0x3ff << 4, // descriptor and block strides
            0x4a00_d4f9, 0x8686_0600 | group, wait,
            0xf428_0000 | (base << 6) | (base / 2), 0xd600_0000, wait,
            0xe000_2000, 0x8000_0000 | ((base / 4) << 16), wait,
            0x3600_00ff, 0xffff, 0xbf82_0004,
        ]);
        let span = words.len() - skip - 1;
        words[skip] |= span as u32;
        words.extend([
            0xbf0a_0000 | (count << 8) | group, 0xbf80_0000, 0x856a_8000 | group,
            0x7e00_026a, 0x7e20_0500, 0xbf81_0000,
        ]);
        words
    }

    #[test]
    fn model_list_preserves_single_arm_and_rejects_bad_runtime_type() -> Result<()> {
        for (base, group) in [(8, 14), (12, 19), (32, 27)] {
            let words = model_words(base, group);
            let prog = decode(&words);
            let sel = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 13 * 4 };
            assert_eq!(model_list_selection(&prog, 11), Some(sel));
            assert_eq!(model_list_selection(&prog, 10), None);
            assert_eq!(nested_list_selection(&prog), None);
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let mut input = StageInput::new(StageKey::default(), Stage::Vertex, &bytes);
            input.user_sgprs = 11;
            input.shader_registers = vec![
                (super::super::PGM_LO_ES, 0), (super::super::RSRC2_GS, 11 << 1),
                (VGT_SHADER_STAGES_EN, crate::ngg_forms::COMPACTING_CONFIG),
            ];
            assert_eq!(model_list_selector(&input)?, Some(sel));
            let mut reflection = crate::reflect::ReflectOptions::default();
            reflection.runtime_typed_vsharp.insert(LIST_TABLE.into(), crate::api::Comp::Float);
            let err = lower_model_list_stage(&input, &Options::default(), &reflection).err().unwrap();
            assert!(err.to_string().contains("UINT"));
            input.wave32 = true;
            assert_eq!(model_list_selector(&input)?, None);
        }
        Ok(())
    }

    #[test]
    fn mesh_shared_storage_uses_gs_blocks_without_neighbor_bits() {
        assert_eq!(mesh_lds_dwords(0x0009_0016), 128);
        assert_eq!(mesh_lds_dwords(0x00e1_0018), 3584);
        assert_eq!(mesh_lds_dwords(0x0804_0000), 0);
        assert_eq!(mesh_lds_dwords(0x07f8_0000), 255 * 128);
    }

    #[test]
    fn model_list_requires_paired_index_schedule_and_ordered_waits() {
        let mut words = model_words(12, 19);
        let expected = model_list_selection(&decode(&words), 11).unwrap();
        words[16..19].rotate_right(1); // index, block
        assert_eq!(model_list_selection(&decode(&words), 11), None);
        words[19..22].rotate_left(1); // mask, scale
        assert_eq!(model_list_selection(&decode(&words), 11), Some(expected));
        words[22..27].rotate_left(2); // wait, view, add
        assert_eq!(model_list_selection(&decode(&words), 11), Some(expected));
        let mut missing_wait = words.clone();
        missing_wait[22] = 0xbf80_0000;
        assert_eq!(model_list_selection(&decode(&missing_wait), 11), None);
        words[32] = 0xffff_0000;
        assert_eq!(model_list_selection(&decode(&words), 11), None);
    }

    #[test]
    fn model_list_tracks_copied_selector_across_group_reuse() {
        let copied = |base, group| {
            let mut words = model_words(base, group);
            words[0] = 0xbea2_0412; // s_mov_b64 s[34:35], s[18:19]
            words[1] = 0x876b_ff22;
            words[16] = 0x93ea_ff22;
            words[18] = 0x8f6b_8422;
            words[16..19].rotate_right(1);
            words[19..22].rotate_left(1);
            words[22..24].copy_from_slice(&[0x4a00_00f9 | (group << 9), 0x8686_066a]);
            words
        };
        let words = copied(12, 18);
        let expected = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 13 * 4 };
        assert_eq!(model_list_selection(&decode(&words), 11), Some(expected));
        for (index, word) in [
            (0, 0xbf80_0000), // absent copy
            (0, 0xbea2_0410), // copy of a different USER pair
            (1, 0x876b_ff12), // flag alone still reads s18
            (16, 0x8f6b_8412), // index reads group instead
            (17, 0x93ea_ff12), // block reads group instead
        ] {
            let mut invalid = words.clone();
            invalid[index] = word;
            assert_eq!(model_list_selection(&decode(&invalid), 11), None);
        }
        assert_eq!(model_list_selection(&decode(&copied(32, 18)), 11), None);
        assert_eq!(model_list_selection(&decode(&copied(12, 34)), 11), None);
    }

    #[test]
    fn model_list_requires_proven_s32_selector_with_late_add() {
        let mut words = model_words(12, 18);
        words[0] = 0xbea0_0412; // VS6257 s_mov_b64 s[32:33], s[18:19]
        words[1] = 0x876b_ff20;
        words[16] = 0x93ea_ff20;
        words[18] = 0x8f6b_8420;
        words[16..19].rotate_right(1);
        words[19..22].rotate_left(1);
        words[22..27].rotate_left(2); // wait, view, add
        let expected = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 13 * 4 };
        assert_eq!(model_list_selection(&decode(&words), 11), Some(expected));
        words[0] = 0xbf80_0000; // s32 has no reaching copy from USER[10]
        assert_eq!(model_list_selection(&decode(&words), 11), None);
    }

    #[test]
    fn model_list_accepts_commuted_address_add_only_with_matching_sources() {
        for (group, word) in [(14, 0x4a00_1cf9), (19, 0x4a00_26f9)] {
            let mut words = model_words(8, group);
            let expected = model_list_selection(&decode(&words), 11).unwrap();
            words[22..24].copy_from_slice(&[word, 0x8686_066a]);
            assert_eq!(model_list_selection(&decode(&words), 11), Some(expected));
            for (index, change) in [
                (22, 1 << 9),  // unrelated group SGPR
                (22, 1 << 17), // destination v1
                (23, 1),       // vcc_hi instead of the scaled block
                (23, 1 << 16), // altered SDWA source selector
            ] {
                let mut invalid = words.clone();
                invalid[index] ^= change;
                assert_eq!(model_list_selection(&decode(&invalid), 11), None);
            }
        }
    }

    #[test]
    fn model_list_checks_table_selector_and_address_arithmetic() {
        for (base, group) in [(16, 14), (12, 15), (10, 14)] {
            assert_eq!(model_list_selection(&decode(&model_words(base, group)), 11), None);
        }
        for (index, word) in [
            (0, 0xbe92_0380), // selector clobber
            (0, 0xbe88_0380), (0, 0xbe89_0380), // table address clobbers
            (2, 1 << 27), (15, 0xfa00_0030), (17, 16 << 16 | 10),
            (21, 0xff0), (23, 0x8686_060f), (26, 0xd400_0000),
            (29, 0x8003_0000), (32, 0x7fff), (33, 0xbf82_0003),
        ] {
            let mut words = model_words(8, 14);
            words[index] = word;
            assert_eq!(model_list_selection(&decode(&words), 11), None, "word {index} = {word:#x}");
        }
    }

    fn nested_list_words() -> Vec<u32> {
        // Preserve the retail branch displacements, replacing unrelated arithmetic with nops.
        let mut words = vec![0xbf80_0000; (0x228 - 0x130) / 4 + 1];
        words[..7].copy_from_slice(&[
            0xbf0d_9c12, 0xbe8c_0380, 0xbf84_003b, 0xf408_0104, 0xfa00_0020, 0xbf0d_9b12, 0xbf84_002a,
        ]);
        let a = (0x1e8 - 0x130) / 4;
        words[a..a + 3].copy_from_slice(&[0xe000_2000, 0x8001_1001, 0xbf82_000d]);
        let b = (0x220 - 0x130) / 4;
        words[b..b + 3].copy_from_slice(&[0xe000_2000, 0x8001_1001, 0xbf81_0000]);
        words
    }

    #[test]
    fn nested_list_requires_outer_user_bit_and_runtime_type() {
        let prog = decode(&nested_list_words());
        assert_eq!(indirect_selection(&prog), None);
        assert_eq!(direct_group_selector(&prog, 11, USER_BASE),
            Some(IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 8 }));
        assert_eq!(direct_group_selector(&prog, 10, USER_BASE), None);
        assert_eq!(direct_group_selector(&prog, 11, USER_BASE + 1), None);
        let mut reflection = crate::reflect::ReflectOptions::default();
        assert!(list_selector(&prog, 11, &reflection).is_err());
        reflection.runtime_typed_vsharp.insert(LIST_TABLE.into(), crate::api::Comp::Uint);
        assert!(list_selector(&prog, 10, &reflection).is_err());
        assert_eq!(
            list_selector(&prog, 11, &reflection).unwrap(),
            IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 8 }
        );
    }

    #[test]
    fn nested_list_allows_only_aligned_disjoint_table_relocations() {
        for word in [0xf408_0104, 0xf408_0304, 0xf408_0504, 0xf408_0604] {
            let mut words = nested_list_words();
            words[3] = word;
            let sel = nested_list_selection(&decode(&words)).unwrap();
            assert_eq!(sel, IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 8 });
        }
        // Unaligned s13, overlaps s18, crosses s105, different base pair.
        for word in [0xf408_0344, 0xf408_0404, 0xf408_1a04, 0xf408_0305] {
            let mut words = nested_list_words();
            words[3] = word;
            assert!(nested_list_selection(&decode(&words)).is_none(), "{word:x}");
        }
    }

    #[test]
    fn mesh_list_selector_traces_entry_user_dword_and_rejects_clobbers() -> Result<()> {
        let mut words = nested_list_words();
        words[0] = 0xbf0d_9c26; // both tests use s38
        words[5] = 0xbf0d_9b26;
        words[3] = 0xf408_0304;
        words.insert(0, 0xbea6_0312); // s_mov_b32 s38, s18
        let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut input = StageInput::new(StageKey::default(), Stage::Vertex, &code);
        input.shader_registers = vec![
            (super::super::PGM_LO_ES, 0), (super::super::RSRC2_GS, 11 << 1),
            (VGT_SHADER_STAGES_EN, crate::ngg_forms::COMPACTING_CONFIG),
        ];
        input.user_sgprs = 11;
        assert_eq!(mesh_list_selector(&input)?, Some(IndirectSelection {
            user_dword: 10, mask: 1 << 28, branch_pc: 12,
        }));
        input.user_sgprs = 10;
        assert_eq!(mesh_list_selector(&input)?, None);
        input.user_sgprs = 11;
        input.wave32 = true;
        assert_eq!(mesh_list_selector(&input)?, None);
        for mov in [0xbea6_0380, 0xbea6_0303] { // literal zero or system s3
            words[0] = mov;
            assert!(nested_list_selection(&decode(&words)).is_none());
        }
        Ok(())
    }

    #[test]
    fn nested_list_rejects_changed_tests_targets_or_loads() {
        for (pc, word) in [
            (0x130, 0xbf0d_9a12),
            (0x134, 0xbf0d_9b12),
            (0x134, 0xbe92_0380),
            (0x138, 0xbf84_0039),
            (0x140, 0xfa00_0030),
            (0x144, 0xbf0d_9b13),
            (0x148, 0xbf84_002b),
            (0x1e8, 0xe004_2000),
            (0x1f0, 0xbf82_000b),
            (0x220, 0xe004_2000),
            (0x224, 0x8001_1101),
        ] {
            let mut words = nested_list_words();
            words[(pc - 0x130) / 4] = word;
            assert!(nested_list_selection(&decode(&words)).is_none(), "pc {pc:x}");
        }
    }

    #[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
    #[test]
    #[ignore = "requires a local retail shaders.rpf via SKYLINEVICE_SHADERS_RPF"]
    fn mounted_direct_selector_only_requires_audited_isa_and_layout() -> Result<()> {
        use std::io::{Read, Seek, SeekFrom};
        use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
        let mut file = std::fs::File::open(std::env::var("SKYLINEVICE_SHADERS_RPF")?)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember { expected_path: path, opened_path: path, logical_len: bytes.len(), extended_stages: false },
            bytes,
        ).map_err(|e| anyhow::anyhow!("decode: {e:?}"))?;
        for ordinal in [165, 552, 1849, 2715, 2937, 3320, 3500, 3829, 4832, 5108, 5136, 6294, 6303] {
            let program = catalog.stages[0][ordinal as usize].program.as_ref().context("missing program")?;
            let mut input = crate::fxdb::extracted_stage_input(
                StageKey { family: 0, ordinal },
                &catalog.bytes()[program.header.clone()],
                &catalog.bytes()[program.code.clone()],
                None,
            )?;
            let expected = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 0x7c };
            if ordinal == 1849 {
                let outer = IndirectSelection { user_dword: 8, mask: 1 << 28, branch_pc: 0x138 };
                assert_eq!(mesh_list_selector(&input)?, Some(outer));
                assert_eq!(direct_selector_only(&input)?, None);
                let direct = MeshSelection::Direct.lower_stage(&input, &Options::default())?;
                assert_eq!(direct.required_zero_user_bits, [(8, 1 << 28)]);
                assert!(MeshSelection::Proxy(&Default::default()).lower_stage(&input, &Options::default()).is_err());
                continue;
            }
            if ordinal == 5136 {
                assert_eq!(direct_selector_only(&input)?, None);
                assert_eq!(direct_material_selector(&input)?, Some(expected));
                input.user_sgprs = 11;
                assert_eq!(direct_material_selector(&input)?, None);
                input.user_sgprs = 12;
                let mut changed = input.code.to_vec();
                changed[0x738] ^= 1;
                input.code = &changed;
                assert_eq!(direct_material_selector(&input)?, None);
                continue;
            }
            assert_eq!(direct_material_selector(&input)?, None);
            assert_eq!(direct_selector_only(&input)?, Some(expected));
            input.user_sgprs = 12;
            assert_eq!(direct_selector_only(&input)?, None);
            input.user_sgprs = 11;
            let mut changed = input.code.to_vec();
            changed[0x2ec] ^= 1;
            input.code = &changed;
            assert_eq!(direct_selector_only(&input)?, None);
        }
        Ok(())
    }

    fn selector_words(prefix: &[u32], src: u32) -> Vec<u32> {
        let mut words = prefix.to_vec();
        words.extend([
            0x8718_ff00 | src, 1 << 28, // s_and_b32 s24, src, bit 28
            0xbf07_1880, 0xbf84_0003, // s_cmp_lg_u32 0, s24; skip list if clear
            0xe000_2000, 0x8003_0101, 0xbf82_0001, 0xbf80_0000, 0xbf81_0000,
        ]);
        words
    }

    #[test]
    fn indirect_selection_tracks_copies_across_conditional_and_checks_user_range() {
        let mut prefix = [0xbf80_0000; 0x4c / 4];
        prefix[0x14 / 4] = 0xbeac_0412; // s_mov_b64 s[44:45], s[18:19]
        prefix[0x20 / 4] = 0xbf84_0005; // conditional skip to 0x38
        prefix[0x24 / 4] = 0xbe92_0380; // the original s18 can change after the copy
        let p = decode(&selector_words(&prefix, 44));
        let sel = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 0x58 };
        assert_eq!(indirect_selection(&p), Some(sel));
        assert_eq!(direct_selector(&p, 12), Some(sel));
        assert_eq!(direct_selector(&p, 10), None);
        assert_eq!(direct_selector(&decode(&selector_words(&[], 18)), 12).unwrap().user_dword, 10);
        assert_eq!(direct_selector(&decode(&selector_words(&[], 44)), 12), None);
    }

    #[test]
    fn indirect_selection_tracks_high_half_through_scalar_copy() {
        let p = decode(&selector_words(&[0xbeac_0412, 0xbe99_032d, 0xbead_0380], 25));
        assert_eq!(indirect_selection(&p).unwrap().user_dword, 11);
    }

    #[test]
    fn indirect_selection_rejects_clobbers_or_disagreeing_definitions() {
        for prefix in [
            [0xbeac_0412, 0xbf84_0001, 0xbeac_0380], // one arm writes a constant
            [0xbeac_0412, 0xbf84_0001, 0xbeac_0313], // one arm selects s19
            [0xbe92_0380, 0xbeac_0412, 0xbf80_0000], // s18 overwritten before copy
            [0xbeac_0412, 0x872c_802c, 0xbf80_0000], // arithmetic overwrites s44
        ] {
            assert_eq!(indirect_selection(&decode(&selector_words(&prefix, 44))), None);
        }
        let mut words = selector_words(&[], 18);
        words.insert(2, 0xbe98_0380); // clobber s24 between mask and compare
        assert_eq!(indirect_selection(&decode(&words)), None);
    }

    #[test]
    fn indirect_selection_requires_the_list_lookup_arm() {
        // s_bitcmp1_b32 s16, 28 ; s_cbranch_scc0 +2 ; buffer_load_format_x ; s_branch +1 ; s_nop ; s_endpgm
        let load = [0xe000_2000, 0x8003_0101];
        let mut w = vec![0xbf0d_9c10u32, 0xbf84_0003];
        w.extend(load);
        w.extend([0xbf82_0001, 0xbf80_0000, 0xbf81_0000]);
        let p = decode(&w);
        let sel = indirect_selection(&p).expect("form B");
        assert_eq!((sel.user_dword, sel.mask), (8, 1 << 28));
        // without the typed load the switch is not a meshlet-list lookup
        let p = decode(&[0xbf0d_9c10, 0xbf84_0001, 0xbf80_0000, 0xbf81_0000]);
        assert!(indirect_selection(&p).is_none());
    }
}
