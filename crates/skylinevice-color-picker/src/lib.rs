//! Native Vulkan owner for the engine's `ColorPicker` effect: the two compute
//! passes `CS_Reduction` (16x16x1) and `CS_SetPickedColors` (64x1x1) that write
//! the shared GPU colour table. See `target/handoff-survey-stop-r19-1a.md`.
//!
//! The SPIR-V is generated here at runtime from instruction semantics decoded
//! from the local dump; the runtime verifies the mounted stage bytes by FNV-1a
//! 64 before admitting a lowering. No original shader payload is shipped.

pub mod owner;
pub mod reduction;
pub mod reference;
pub mod set_picked;
mod spv;

pub const TILE: usize = 16;
/// `u8(receiver+0x39A8)` is clamped to 35 by the engine (ELF `013182F5`).
pub const MAX_TILES: u32 = 35;
/// 36-byte request record, dwords (`s2 * 36` in the ISA).
pub const RECORD_DWORDS: usize = 9;
/// `ctx+0x39AC` request array: up to 512 entries of `{dest, packed}`.
pub const MAX_REQUESTS: u32 = 512;
/// Typed table root `0BED1A20`: 8964 dwords (created at ELF `02F32192`).
pub const TABLE_DWORDS: u32 = 8964;

pub const REDUCTION_WORKGROUP: [u32; 3] = [16, 16, 1];
pub const SET_PICKED_WORKGROUP: [u32; 3] = [64, 1, 1];

/// Mounted FXDB stage identities (sga_ps5.fxdb mode one).
pub const REDUCTION_STAGE: &str = "ColorPicker:CS_Reduction_fed21e2b_Wrapped";
pub const SET_PICKED_STAGE: &str = "ColorPicker:CS_SetPickedColors_eb6743fa_Wrapped";
/// FNV-1a 64 of the stage `code` range (2400 / 368 bytes).
pub const REDUCTION_CODE_FNV: u64 = 0x04e0_2f08_b63b_c888;
pub const SET_PICKED_CODE_FNV: u64 = 0x3e81_c863_f6e5_9830;

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Admit a lowering only for the exact decoded program.
pub fn verify_stage(name: &str, code: &[u8], workgroup: [u16; 3], lds_dwords: u32) -> anyhow::Result<Program> {
    let (program, fnv, wg, lds) = match name {
        REDUCTION_STAGE => (Program::Reduction, REDUCTION_CODE_FNV, REDUCTION_WORKGROUP, 1024),
        SET_PICKED_STAGE => (Program::SetPickedColors, SET_PICKED_CODE_FNV, SET_PICKED_WORKGROUP, 0),
        _ => anyhow::bail!("not a ColorPicker stage: {name}"),
    };
    anyhow::ensure!(
        fnv1a64(code) == fnv
            && workgroup.map(u32::from) == wg
            && lds_dwords == lds,
        "ColorPicker stage {name} changed (fnv {:016x}, workgroup {workgroup:?}, lds {lds_dwords})",
        fnv1a64(code)
    );
    Ok(program)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Reduction,
    SetPickedColors,
}
