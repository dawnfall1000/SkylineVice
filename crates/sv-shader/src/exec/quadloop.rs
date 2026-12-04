//! r51-t3: quad-lockstep loops. Wave64 pixel code that samples with implicit derivatives inside a loop whose trip
//! count differs per lane (TurbulentDisplace, BlurFilters, Scaleform filters: a per-pixel radius or threshold).
//!
//! Title semantics (RDNA2, one Wave64): the loop runs until every lane of the wave has left; a lane that left
//! (or whose arm is off) has its EXEC bit clear, so its VGPRs keep the value of its last active write while the
//! wave keeps iterating. The texture unit forms the implicit derivative from the quad's address VGPRs whatever
//! the neighbour's EXEC (the fact the r49-p1 linear-derivative decision rests on), so an active lane's LOD in
//! iteration k uses the current coordinates of active neighbours and the frozen coordinates of finished ones.
//!
//! Native form (`exec::plan` proves, `ctx` lowers):
//! * the per-lane loop keeps the one-lane-wave model of r44-k3 for every invocation's own state, but the four
//!   invocations of a quad iterate together: a per-invocation flag `inl` (in loop) starts as the enclosing arm
//!   predicate, a break clears it where it is taken, the back edge keeps it where the title iterates again, and
//!   the SPIR-V loop leaves only when `OpGroupNonUniformQuadAnyKHR(inl)` is false;
//! * `inl` is ANDed into the arm predicate of every instruction of the body, so a finished invocation is frozen:
//!   every register, mask, SCC, spill and memory write selects its old value (`select(lane_active, new, old)`),
//!   which is its one-lane-model state, and its VGPRs are exactly the title's inactive-lane VGPRs;
//! * the implicit-derivative op runs unconditionally in every invocation (`mem::spirv::img_sample`), in
//!   quad-uniform control flow, so with `QuadDerivativesKHR` its derivative is the difference of the quad's
//!   coordinate operands, as on the console. The op's scalar operands (T#, S#, M0) must not be written in the
//!   loop (`scalars_invariant`): a frozen invocation evaluates it with its own (old) scalars.
//!
//! Host contract (`QUAD_CONTROL_CONTRACT`): the device must enable `VK_KHR_shader_quad_control`
//! (`shaderQuadControl`, which requires `VK_KHR_shader_maximal_reconvergence`); the module declares
//! `QuadDerivativesKHR`, `RequireFullQuadsKHR` (helper invocations are spawned for whole quads, as the title's WQM
//! quads) and `MaximallyReconvergesKHR`. Off unless `Options::quad_control_loops`.
use crate::builder::{Builder, op, put};
use crate::decode::Inst;
use crate::regs::Access;

pub const QUAD_CONTROL_CONTRACT: &str = "quad-control-loops: implicit derivatives inside per-invocation loops run as \
quad-lockstep loops; the device must enable VK_KHR_shader_quad_control (shaderQuadControl) and \
VK_KHR_shader_maximal_reconvergence (shaderMaximalReconvergence)";

/// SPIR-V enumerants (SPV_KHR_quad_control, SPV_KHR_maximal_reconvergence; Khronos SPIR-V registry).
const CAP_QUAD_CONTROL_KHR: u32 = 5087;
const EM_QUAD_DERIVATIVES_KHR: u32 = 5088;
const EM_REQUIRE_FULL_QUADS_KHR: u32 = 5089;
const EM_MAXIMALLY_RECONVERGES_KHR: u32 = 6023;
const OP_GROUP_NON_UNIFORM_QUAD_ANY_KHR: u16 = 5111;

/// `(header, back edge)` when the loop `[h ..= b]` is non-linear (per-invocation trip counts or guarded by a
/// per-lane arm) and its body holds an implicit-derivative op: Wave64 only (Wave32 has its own quad proof).
pub(crate) fn candidate(ins: &[Inst], h: usize, b: usize, non_linear: bool, wave32: bool, derivative: fn(&Inst) -> bool) -> Option<(usize, usize)> {
    (non_linear && !wave32 && ins[h..=b].iter().any(derivative)).then_some((h, b))
}

/// No instruction of `[h ..= b]` writes a scalar the op reads (EXEC excluded: the op's own EXEC is the lane
/// predicate, not an operand of the derivative group).
pub(crate) fn scalars_invariant(acc: &[Option<Access>], h: usize, b: usize, sread: u128) -> bool {
    let operands = sread & !(3u128 << 126);
    acc[h..=b].iter().all(|a| a.is_some_and(|a| a.swrite & operands == 0))
}

/// Capability and extensions of the quad-lockstep form.
pub(crate) fn require(b: &mut Builder) {
    b.capability(CAP_QUAD_CONTROL_KHR);
    b.extension("SPV_KHR_quad_control");
    b.extension("SPV_KHR_maximal_reconvergence");
}

/// bool id: some invocation of this invocation's quad has `pred` (`OpGroupNonUniformQuadAnyKHR`).
pub(crate) fn quad_any(b: &mut Builder, pred: u32) -> u32 {
    require(b);
    let t = b.t_bool;
    b.emit(OP_GROUP_NON_UNIFORM_QUAD_ANY_KHR, t, &[pred])
}

/// Entry-point execution modes of a module that emitted a quad-lockstep loop (fragment stage).
pub(crate) fn execution_modes(b: &mut Builder, main_fn: u32) {
    require(b);
    for m in [EM_QUAD_DERIVATIVES_KHR, EM_REQUIRE_FULL_QUADS_KHR, EM_MAXIMALLY_RECONVERGES_KHR] {
        put(&mut b.exec_modes, op::EXEC_MODE, &[main_fn, m]);
    }
}
