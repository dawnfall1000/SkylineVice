//! Pure selection of the T2 lighting work from the gate snapshot and the
//! title snapshot. Every arm cites the stock branch it reproduces; no arm
//! checks the shape of engine state beyond what stock itself branches on.

use sv_frame::frame_graph::EngineGlobals;

use super::title::LightingSnapshot;

/// `g_DeferredTiledRoot` 0B3EFA88: the mounted `deferred_tiled` effect.
pub const DEFERRED_TILED_EFFECT_CELL: u32 = 0x0B3E_FA88;
/// Technique selector byte read at 062F8E55 (`[0B3EFA91]`, technique 1).
pub const DEFERRED_TILED_TECHNIQUE_SELECTOR: u32 = 0x0B3E_FA91;
/// Legacy `deferred_lighting` effect cell read at 019850E6.
pub const DEFERRED_LIGHTING_EFFECT_CELL: u32 = 0x0B3E_F9D0;
/// `cascadeshadows_processing` / `_rendering` effect cells.
pub const CASCADE_PROCESSING_EFFECT_CELL: u32 = 0x0BE8_5B78;
pub const CASCADE_RENDERING_EFFECT_CELL: u32 = 0x0BE8_5DB0;
/// `im` effect of the range-81 records (`g_ImEffect_0BDAF828`).
pub const IM_EFFECT_CELL: u32 = 0x0BDA_F828;

/// Range-81 gate cells (pass-table cells, sampled in `EngineGlobals`).
/// `dword 0BDAF814`: visible im-record count (036B7B6C, the im block gate).
pub const CONTEXT_RECORD_COUNT: u32 = 0x0BDA_F814;
/// `dword 0BF0BFC0 == 1` disables the horizon prelude (036B7B3C).
pub const HORIZON_DISABLE: u32 = super::horizon_lights::DISABLE_CELL;
/// `dword 0B423420`: horizon light records (036B7B54).
pub const HORIZON_LIGHT_COUNT: u32 = super::horizon_lights::LIGHT_COUNT_CELL;
/// `dword 0B423424`: horizon visible-index capacity (036B7B5F).
pub const HORIZON_INDEX_CAPACITY: u32 = super::horizon_lights::INDEX_CAPACITY_CELL;

/// `deferred_tiled` technique 1 variations the tiled job selects. The pass
/// record of variation `v` is `technique pass base + 0x18 * v` (062F8E55:
/// variation 2 at +0x30; 062FB8A3: variation 7 at +0xA8).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum TiledVariation {
    /// CS 5-277 `CS_ResetTilesMask`.
    ResetTilesMask = 2,
    /// CS 5-278 screen-bounds reset.
    ResetScreenBounds = 3,
    /// CS 5-282 `CS_LaserLightShadowRaytracingFallback`.
    LaserFallback = 7,
}

impl TiledVariation {
    pub const fn pass_offset(self) -> u32 {
        0x18 * self as u32
    }
}

/// Laser light shadow producer of the tiled job (062F8B7C..8BBC, 062FB88A..B89D).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaserArm {
    /// `[job] == 0`: 062F8B83 jumps straight to the mask reset.
    NoLights,
    /// RT laser shadows (062F8BC2): T3, needs the RT scene owner.
    RtLaser,
    /// Non-RT fallback, variation 7 (062FB8A3).
    Fallback,
}

pub fn laser_arm(light_count: u32, s: &LightingSnapshot) -> LaserArm {
    if light_count == 0 {
        return LaserArm::NoLights;
    }
    let l = s.laser;
    if !l.present || !l.scene {
        return LaserArm::Fallback;
    }
    if l.rt_bits != 0 || l.secondary {
        LaserArm::RtLaser
    } else {
        LaserArm::Fallback
    }
}

/// `RunDeferredLightingFramePass` 019850A0 (MV-06).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LegacyLighting {
    /// `[[0D7000F0]+0x60] > 0`: the three composition draws and mip chains run.
    Run { intensity: f32 },
    /// The `jbe 01986D53` arm (also NaN, as `vucomiss` + `jbe`).
    Off { intensity: f32 },
    /// Null settings: stock would fault on `[r15+60h]`.
    NoSettings,
}

/// Settings/constants/binding work before byte+0x78 remains selected even
/// when the child body is off. Parent must preserve that source continuation.
pub fn legacy_prelude_selected(s: &LightingSnapshot) -> bool {
    s.legacy_intensity.is_some_and(|v| v > 0.0)
}

pub fn legacy_lighting(s: &LightingSnapshot) -> LegacyLighting {
    match s.legacy_intensity {
        None => LegacyLighting::NoSettings,
        // `jbe` is taken for <= and unordered.
        Some(intensity) if intensity > 0.0 && s.legacy_body_enable == 1 => LegacyLighting::Run { intensity },
        Some(intensity) => LegacyLighting::Off { intensity },
    }
}

/// `RenderCascadeShadowPrepass` 0644F760 (MV-07).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CascadePrepass {
    /// No cascade view object at `[0BED0AC8]` (stock dereferences it).
    NoView,
    /// Neither `+0x49F8` nor `+0x49F7 == 1`.
    Disabled,
    /// Targets selected; `cascades` per-cascade pass lists (0 when only the
    /// alternate enable is set or the count is 0).
    Enabled { cascades: u32 },
}

pub fn cascade_prepass(s: &LightingSnapshot) -> CascadePrepass {
    if s.cascade_view == 0 {
        return CascadePrepass::NoView;
    }
    if s.cascade_enable == 0 && s.cascade_enable_alt != 1 {
        return CascadePrepass::Disabled;
    }
    let cascades = if s.cascade_enable == 1 {
        s.cascade_counts[0].min(s.cascade_counts[1]).min(3)
    } else {
        0
    };
    CascadePrepass::Enabled { cascades }
}

/// `RunCascadeShadowTileClassification` 0644AFF0 at 036A518B (MV-08):
/// `[rsp+10h] && state.flags & 1`.
pub fn tile_classification(s: &LightingSnapshot) -> bool {
    s.aux_record_ready && s.scene_flags & 1 != 0
}

/// Range 82 shadow resolve, 0369E590 036ABBAD..036BA9B3 in stock order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShadowResolve {
    /// 036ABBAD `test byte [bank+0x61B0], 1; je 036ABC96`: cascade shadows off this frame;
    /// neither the composite nor the reveal runs (only 00227890's declarations precede it).
    Off,
    /// Owner null or `owner+0x108 != 1` (036ABBF0..036ABC03): 036ABC5A calls
    /// `RenderCascadeShadowComposite` 0644C9C0 (MV-09).
    Composite,
    /// Async classifier and bank flag bit 2 (036BA9AB): `DispatchShadowRevealTiles`
    /// 0643D350 at 036BABDB (MV-16).
    AsyncReveal,
    /// Async classifier, bit 2 clear: the inline directional finalizer 036BA9B9 + 06439800.
    AsyncOther,
}

pub fn shadow_resolve(s: &LightingSnapshot) -> ShadowResolve {
    // Both flag tests read the same bank `0BE85980 + 0x3360*(dword 0BED0A50 ^ 1)`.
    if s.scene_flags & 1 == 0 {
        ShadowResolve::Off
    } else if s.classifier_owner == 0 || s.classifier_async != 1 {
        ShadowResolve::Composite
    } else if s.scene_flags & 4 != 0 {
        ShadowResolve::AsyncReveal
    } else {
        ShadowResolve::AsyncOther
    }
}

/// Range-81 im block (036B7B6C..036B9071): `PrepareDeferredLightingContextWork`, the `im`
/// records and their `SubmitDeferredLightingFullscreenHelper` meshes. Independent of the horizon
/// prelude ([`horizon_prelude`]), which runs in front of it and rejoins at 036B7B6C.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextBlock {
    /// `dword 0BDAF814 == 0`: jump to 036B9071.
    Off,
    On { records: u32 },
}

/// The horizon prelude gate 036B7B3C..036B7B66 in stock order:
/// `BF0BFC0 != 1 && B423420 != 0 && B423424 != 0` -> 036BAC12.
pub fn horizon_prelude(g: &EngineGlobals) -> bool {
    let dword = |va| g.dword(va).unwrap_or(0);
    super::horizon_lights::prelude_selected(
        dword(HORIZON_DISABLE),
        dword(HORIZON_LIGHT_COUNT),
        dword(HORIZON_INDEX_CAPACITY),
    )
}

/// Range 81 records work when either arm is selected (the prelude never replaces the block).
pub fn context_block_gate(g: &EngineGlobals) -> bool {
    horizon_prelude(g) || g.dword(CONTEXT_RECORD_COUNT).map(|count| count != 0).unwrap_or(false)
}

pub fn context_block(g: &EngineGlobals) -> ContextBlock {
    match g.dword(CONTEXT_RECORD_COUNT).unwrap_or(0) {
        0 => ContextBlock::Off,
        records => ContextBlock::On { records },
    }
}

/// Everything the T2 passes select this frame (one log line per change).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightingPlan {
    pub legacy: LegacyLighting,
    pub prepass: CascadePrepass,
    pub classification: bool,
    pub resolve: ShadowResolve,
    /// Range-81 horizon prelude (036BAC12), independent of `context`.
    pub horizon_prelude: bool,
    pub context: ContextBlock,
    /// Laser arm assuming a nonzero light count (the count itself comes from
    /// the tiled CPU worklists, which are not native yet).
    pub laser_if_lit: LaserArm,
}

impl LightingPlan {
    pub fn select(g: &EngineGlobals, s: &LightingSnapshot) -> Self {
        Self {
            legacy: legacy_lighting(s),
            prepass: cascade_prepass(s),
            classification: tile_classification(s),
            resolve: shadow_resolve(s),
            horizon_prelude: horizon_prelude(g),
            context: context_block(g),
            laser_if_lit: laser_arm(1, s),
        }
    }
}
