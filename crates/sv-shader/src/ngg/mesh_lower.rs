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
    if let Some(sel) = indirect_selection(&prog) {
        let at = sel.branch_pc as usize;
        let w = u32::from_le_bytes(code[at..at + 4].try_into()?);
        // s_cbranch_scc0 (SOPP 4) -> s_branch (SOPP 2): the list-lookup arm is the fall-through and becomes dead.
        code[at..at + 4].copy_from_slice(&((w & !0x007f_0000) | (2 << 16)).to_le_bytes());
        required_zero_user_bits.push((sel.user_dword, sel.mask));
    }
    let mut m = input.clone();
    m.code = &code;
    m.stage = Stage::Compute;
    m.compute = Some(ComputeIn {
        workgroup: [LANES, 1, 1],
        lds_dwords: 16,
        workgroup_id: [false; 3],
        workitem_id_components: 1,
        scratch_dwords_per_thread: 0,
    });
    let o = Options { wave: WaveModel::Workgroup, ..opts.clone() };
    let lowered = crate::driver::lower(&m, &o).with_context(|| format!("mesh lowering of {}", input.key))?;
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
    ensure!(is_fast_launch(input), "{} is not a fast-launch NGG stage (VGT_SHADER_STAGES_EN 0x82030)", input.key);
    let mut m = lower_mesh(input, opts)?;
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
    if let Err(u) = crate::vs_inputs::prove_defined(prog, &cfg, 0, 0, dead_sgprs(user), &[])? {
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
            let slot = crate::io::param_slot(cx.input, e.target - 32).map_err(|x| cx.unsupported(idx, x.to_string()))?;
            let var = param_var(cx, &slot);
            store_vec(cx, &e, var, false)?;
            if let Some(m) = crate::varying_link::mirror(cx, slot.semantic) {
                ensure!(e.mask & m.channels == m.channels, "PARAM{} export omits a P0 mirror channel", e.target - 32);
                let mirror = IoSlot { location: m.location, flat: true, ..slot };
                let var = param_var(cx, &mirror);
                store_vec(cx, &e, var, false)?;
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

/// `s_and_b32 t, s(8+k), MASK ; s_cmp_lg_u32 0, t ; s_cbranch_scc0 -> direct` where the fall-through arm loads the
/// list entry with a typed buffer load and ends in an unconditional jump to the join shared with the direct arm.
/// Native selection draws one workgroup per selected meshlet (`meshlet_base + WorkgroupID.x`), so the direct arm
/// (flag clear) is the only arm the lowering keeps. Returns `None` when the program has no such switch.
pub fn indirect_selection(prog: &Program) -> Option<IndirectSelection> {
    for (k, i) in prog.ins.iter().enumerate() {
        // form A: s_and_b32 t, s(8+k), BIT ; s_cmp_lg_u32 0, t ; form B: s_bitcmp1_b32 s(8+k), bit
        let (src, mask, dst) = if i.name == "s_and_b32" && i.nw == 2 && i.w[1].count_ones() == 1 {
            (i.w[0] & 0xff, i.w[1], Some((i.w[0] >> 16) & 0x7f))
        } else if i.name == "s_bitcmp1_b32" && i.nw == 1 && (128..160).contains(&((i.w[0] >> 8) & 0xff)) {
            (i.w[0] & 0xff, 1u32 << (((i.w[0] >> 8) & 0xff) - 128), None)
        } else {
            continue;
        };
        if !(super::USER_SGPR_BASE..106).contains(&src) {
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
        let Some(br) = (if dst.is_some() {
            window.iter().position(is_cmp).and_then(|c| window.get(c + 1))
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
            return Some(IndirectSelection { user_dword: src - super::USER_SGPR_BASE, mask, branch_pc: br.pc });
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
