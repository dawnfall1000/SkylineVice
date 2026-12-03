//! Plain-data worker defaults shared by the arena worker context and UI recorders.
//! Lifted unchanged from the arena `startup_worker_context`; no TLS or backing ownership.
use sv_vkcore::startup_fixed_state_presets::{BlendPreset, ColorMaskPreset, DepthOnlyState, RasterPreset};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CameraStep {
    First,
    Temporary,
    Refreshed,
    Restored,
}

pub struct StartupWorkerDefaults {
    pub blend: StartupWorkerBlend,
    pub blend_constants: [f32; 4],
    pub sample_mask: u64,
    pub raster: RasterPreset,
    pub depth: DepthOnlyState,
    pub stencil_reference: u8,
    pub dirty: u64,
}

#[derive(Debug)]
pub enum StartupWorkerBlend {
    Blend(BlendPreset),
    ColorMask(ColorMaskPreset),
}
