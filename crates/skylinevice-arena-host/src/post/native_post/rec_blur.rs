//! Shared native BlurFilters recorder (contract AB3, brief AD2): the typed calls of
//! `PrepareBlurFiltersPyramidLevels 062B3070`, `RecordBlurFiltersPass 062A1300` (raw technique
//! 0..4), the pyramid wrapper `RecordBlurFiltersPyramid 062B3420`, the copies `062A0E40` /
//! `062A0F50`, and the per-row post sites that call them (PO-10/18/21..25/28 of `03837D00`).
//!
//! The native chain replaces the whole `03837D00` body, so the stock CPU stores that built every
//! 272 B parameter block never run: each site rebuilds its block natively ([`BlurParams`]; the
//! inline default block of PO-18/22 is transcribed from the original ELF, `03848F56..0384904F`).
//! Draw selection is a bit-exact port of the original raw dispatch (`062A21D7..36D3`, authority
//! `diagnosis/blur.md`): [`plan_raw`] returns the ordered draws (configuration, configuration
//! family, depth flag, source, destination) and the tuple publications `P = (D,E,F,A,B,C,0)`.
//! Programs are joined by technique hash and relative pass 0 against the live mounted
//! `BlurFilters` readiness ([`BLUR_CONFIGS`], from `diagnosis/data/blur-configs.tsv` and the
//! stage keys of `stage-contracts.tsv`), never by ordinal alone.
//!
//! What is not native yet is named, never stood in for: the GPU raster backend ([`BlurRaster`]:
//! draw-time join of the `062A0980` render-configuration table to the retained native matrix of
//! `startup_blur_recipes`), the tap-weight bank (owner +0x1D0/+0x1D8, bound at B211E8EB/E201C5A3),
//! the scheduler camera row read by the 160 B record (`062A1CF0..1DAF`), and the engine-cell to
//! `TargetRef` publications of the blur pairs/banks ([`BlurCell`], AB3 section 7). A site whose
//! inputs are missing returns one `MissingPublication`/`SelectedShaderUnavailable` error naming
//! every missing input together (AGENTS.md "collect independent failures").
#![allow(dead_code)]

use super::chain::{self, SiteRecorder};
use super::frame_contract::{PostFrame, PostTuple, TargetRef};
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, bail, ensure};
use std::sync::{Arc, OnceLock, RwLock};
use sv_frame::frame_graph::JobCtx;

// ------------------------------------------------------------------ stock addresses

/// `RecordBlurFiltersPass` (raw technique dispatch at 09D2EF8C, scalar setup table 09D2EF78).
pub(crate) const RECORD_BLUR_FILTERS_PASS: u32 = 0x062A_1300;
pub(crate) const RECORD_BLUR_FILTERS_COPY: u32 = 0x062A_0E40;
pub(crate) const RECORD_BLUR_FILTERS_HDR_COPY: u32 = 0x062A_0F50;
pub(crate) const DRAW_BLUR_FILTERS_QUAD: u32 = 0x062A_0980;
pub(crate) const PREPARE_BLUR_FILTERS_PYRAMID_LEVELS: u32 = 0x062B_3070;
pub(crate) const RECORD_BLUR_FILTERS_PYRAMID: u32 = 0x062B_3420;
pub(crate) const RECORD_BLUR_FILTERS_SEPARABLE_PASS: u32 = 0x062B_5900;
/// `RetailBlurFiltersOwner` (the `rdi` of every post call site, `[CD4E258]`).
pub(crate) const RETAIL_BLUR_FILTERS_OWNER_CELL: u32 = 0x0CD4_E258;

/// Literals of the original ELF read by the blur family (values checked by the unit tests).
mod lit {
    /// `09AC30D0`: `D0 +0x90` vector.
    pub const VEC90: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    /// `09C8EF00`: `D0 +0xE4` eight floats.
    pub const E4: [f32; 8] = [100.0, 3.8, 0.6, 0.5, 100.0, 2.4, 1.0, 1.0];
    /// `09C7A2DC`: 1.0 (D0 +0xC0 broadcast, strength clamp, `1/extent` numerator).
    pub const ONE: f32 = 1.0;
    /// `+0x104` immediate `0x3C23D70A` (0.01).
    pub const D0_104: u32 = 0x3C23_D70A;
    /// `09C921A0`: tap cap per kernel 1..8.
    pub const KERNEL_CAPS: [i32; 8] = [29, 29, 29, 29, 29, 0, 97, 97];
    /// `09DCA888`: tap cap per raw technique 1..4.
    pub const RAW_CAPS: [i32; 4] = [97, 97, 97, 0];
    /// `09C7DE58` / `09C7DED0`: mip-height strength scales (062A1402 / 062A142D).
    pub const MIP_SCALE: f32 = f32::from_bits(0x39F2_B9D6);
    pub const MIP_SCALE_FIRST: f32 = f32::from_bits(0x3A72_B9D6);
    /// `09C7B784`: 0.5 (062A146F / 062A148E strength halving).
    pub const HALF: f32 = 0.5;
    /// `09C7CE2C` 0.0625, `09C7B30C` 16.0, `09C7CBD0` 5.0: pyramid level scalar (062A29DF..2A0A).
    pub const LEVEL_KNEE: f32 = 0.0625;
    pub const LEVEL_LINEAR: f32 = 16.0;
    pub const LEVEL_LOG_BIAS: f32 = 5.0;
    /// `09C7E294`: degrees to radians (062A19F7 and 062A1DDF).
    pub const DEG_TO_RAD: f32 = f32::from_bits(0x3C8E_FA35);
    /// `09C7DBFC`: 1/300 (G25 fade, 03852FDF); `09C7BC48`: 0.15 (03852FF3).
    pub const FADE_RATE: f32 = f32::from_bits(0x3B5A_740E);
    pub const FADE_FLOOR: f32 = f32::from_bits(0x3E19_999A);
}

// ------------------------------------------------------------------ configurations

/// One BlurFilters technique row: configuration index (the `062A0980` table index) ->
/// constructor technique hash -> catalogue selector -> relative-0 pixel stage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BlurConfig {
    pub config: u8,
    pub technique_hash: u32,
    /// Catalogue technique selector of retail 1.0 (evidence only; the live join is by hash).
    pub selector: u8,
    pub technique: &'static str,
    /// Retail 1.0 pixel ordinal (evidence only).
    pub ps_ordinal: u16,
    pub ps_key: u64,
    /// `stage-contracts.tsv` lowering receipt (`false` = B-BLUR-WAVE Wave64 lowering failure).
    pub lowers: bool,
}

/// Vertex stage of every BlurFilters row (`VS_Passthrough_36bd806c_Wrapped`).
pub(crate) const BLUR_VS_ORDINAL: u32 = 3;
pub(crate) const BLUR_VS_KEY: u64 = 0xf15d_9b95_02a7_bc2a;

macro_rules! blur_cfg {
    ($c:literal, $h:literal, $s:literal, $t:literal, $o:literal, $k:literal, $l:literal) => {
        BlurConfig { config: $c, technique_hash: $h, selector: $s, technique: $t, ps_ordinal: $o, ps_key: $k, lowers: $l }
    };
}

/// Generated from `diagnosis/data/blur-configs.tsv` joined with the BlurFilters PS rows of
/// `stage-contracts.tsv` (key, lowering receipt). Config 4 does not exist.
#[rustfmt::skip]
pub(crate) static BLUR_CONFIGS: [BlurConfig; 49] = [
    blur_cfg!(1, 0xC5EFF7DB, 0, "Directional", 25, 0xf372089c1d21130c, true),
    blur_cfg!(2, 0x25F63B35, 5, "Radial", 30, 0xe1124f14ff663fd6, false),
    blur_cfg!(3, 0x9DD41FA1, 43, "Circular", 68, 0xc97b1f37241a14d0, true),
    blur_cfg!(5, 0x63A88A97, 7, "PassthroughCopy", 32, 0xd44182436305e9e9, true),
    blur_cfg!(6, 0x741A91B8, 8, "PassthroughCopyWithTonemapping", 33, 0x42911c70ea6cce45, true),
    blur_cfg!(7, 0x9AE23398, 1, "DirectionalWithVignette", 26, 0x55d30e461c231395, false),
    blur_cfg!(8, 0x12C2BF49, 2, "DirectionalWithMask", 27, 0x734c34ed9656097d, false),
    blur_cfg!(9, 0x11E04BCE, 3, "DirectionalAberrativePrePass", 28, 0xaeca163b23fde295, true),
    blur_cfg!(10, 0x66541DC4, 4, "RadialAberrativePrePass", 29, 0xa3468264b668d23f, true),
    blur_cfg!(11, 0xDA1BE5DA, 6, "RadialWithVignette", 31, 0xe2b5ad9b24b2edf6, false),
    blur_cfg!(12, 0x2CEAC903, 9, "GaussianAberrativePrePass", 34, 0x38ee0393257c598d, true),
    blur_cfg!(13, 0x1D7C2BFA, 11, "GaussianAberrativePrePassWithVignette", 36, 0xd0c6279f70121a76, true),
    blur_cfg!(14, 0x7CAC15F7, 10, "GaussianAberrativePrePassWithMask", 35, 0x6716f9c5026a7bc7, true),
    blur_cfg!(15, 0x82080DED, 12, "GaussianPyramidAnalysis", 37, 0x62241cbf767e349e, true),
    blur_cfg!(16, 0xF80D1875, 13, "GaussianPyramidAnalysisWithMaskPyramid", 38, 0x8d4e3f1641c46457, true),
    blur_cfg!(17, 0x81751F67, 14, "GaussianPyramidAnalysisWithEntityMaskPyramid", 39, 0x986ca14af47114d6, true),
    blur_cfg!(18, 0xEEB23C62, 15, "GaussianPyramidAnalysisWithTonemapping", 40, 0x6ee14a761aacef7d, true),
    blur_cfg!(19, 0x411B93C3, 16, "GaussianPyramidSynthesis", 41, 0xf59977fc32feb091, true),
    blur_cfg!(20, 0xC4D2221D, 17, "GaussianPyramidSynthesisWithVignette", 42, 0x9fc9306a2f02f1ce, true),
    blur_cfg!(21, 0x09081A34, 18, "GaussianPyramidSynthesisWithMask", 43, 0xcfe29f719a609330, true),
    blur_cfg!(22, 0x0C229EB4, 19, "GaussianPyramidSynthesisWithMaskPyramid", 44, 0x081e87d7e7ff6386, true),
    blur_cfg!(23, 0xD47468C4, 20, "GaussianPyramidSynthesisWithEntityMask", 45, 0x934f26e7a2020f36, true),
    blur_cfg!(24, 0x9DE3631C, 21, "GaussianPyramidSynthesisWithEntityMaskPyramid", 46, 0xa00e7892c689ef8a, true),
    blur_cfg!(25, 0x6BB28242, 22, "GaussianPyramidFastAnalysis", 47, 0x3b1fb491485d8070, true),
    blur_cfg!(26, 0x198DA8A0, 23, "GaussianPyramidFastSynthesis", 48, 0x87acc57f068e18df, true),
    blur_cfg!(27, 0xC5F9BE06, 24, "GaussianPyramidFastSynthesisWithVignette", 49, 0xd6c6e66cb1c4cbfc, true),
    blur_cfg!(28, 0xC2AA9187, 25, "GaussianPyramidFastSynthesisWithMask", 50, 0x58fa9ff8b42e5a29, true),
    blur_cfg!(29, 0xADCAEFC6, 26, "GaussianPyramidFastSynthesisWithEntityMask", 51, 0xcd46298ab1e2d1f4, true),
    blur_cfg!(30, 0xA921ABA6, 27, "GaussianSeparableHorizontal", 52, 0x4b5fc4b6d27b741c, true),
    blur_cfg!(31, 0x26B48B00, 28, "GaussianSeparableVertical", 53, 0x9d86c6fe989509db, true),
    blur_cfg!(32, 0x05D3D06F, 29, "GaussianSeparableHorizontalWithVignette", 54, 0x7c8de8b75e2e6d6c, true),
    blur_cfg!(33, 0x05681EA7, 30, "GaussianSeparableVerticalWithVignette", 55, 0x6987c55955c1de3c, true),
    blur_cfg!(34, 0xE87DC549, 31, "GaussianSeparableHorizontalWithMask", 56, 0xa60775e9f5fdc178, true),
    blur_cfg!(35, 0xB33BC983, 32, "GaussianSeparableVerticalWithMask", 57, 0x336db6b7697ac3da, true),
    blur_cfg!(36, 0x83DEDA3D, 35, "GaussianSeparableHorizontalWithEntityMask", 60, 0x9f4f023aa9ebfd51, true),
    blur_cfg!(37, 0xC5878221, 36, "GaussianSeparableVerticalWithEntityMask", 61, 0x7134f0e2e27e5fe8, true),
    blur_cfg!(38, 0x2D0A9208, 39, "GaussianSeparableHorizontalRGBA", 64, 0x7ccb99347e5995a9, true),
    blur_cfg!(39, 0x3FF9A45B, 40, "GaussianSeparableVerticalRGBA", 65, 0x79f6406babbb85c2, true),
    blur_cfg!(40, 0x3CA37E6A, 41, "GaussianDepthAwareHorizontal", 66, 0xc75680383ee983a3, true),
    blur_cfg!(41, 0xC34FA52D, 42, "GaussianDepthAwareVertical", 67, 0x3046672b7cb19b00, true),
    blur_cfg!(42, 0xF6EA5D64, 33, "GaussianSeparableDepthAwareHorizontalWithMask", 58, 0x07d5ecfd3d4073d5, true),
    blur_cfg!(43, 0xE7F64F14, 34, "GaussianSeparableDepthAwareVerticalWithMask", 59, 0x6053ab20f6d6dd57, true),
    blur_cfg!(44, 0x1140D744, 37, "GaussianSeparableDepthAwareHorizontalWithEntityMask", 62, 0x0413d5fc8490f1b3, true),
    blur_cfg!(45, 0xEAF077BF, 38, "GaussianSeparableDepthAwareVerticalWithEntityMask", 63, 0xad23c44fdde16fd7, true),
    blur_cfg!(46, 0x07ADD652, 44, "CircularWithMask", 68, 0xc97b1f37241a14d0, true),
    blur_cfg!(47, 0x0C4F446D, 45, "Sharpen", 69, 0xe4bf64e69afbca28, true),
    blur_cfg!(48, 0xCECAA54F, 46, "DownsampleCopy", 70, 0x8f06179501195789, true),
    blur_cfg!(49, 0x901EE1A7, 47, "UpsampleCopy", 71, 0x048d185024856a88, true),
    blur_cfg!(50, 0x17DAC44C, 48, "UpsampleCopyVignette", 72, 0x05fbf2fc1b366865, true),
];

/// The technique row of configuration `config`, or `None` for an index the table lacks (4, raw
/// byte arithmetic beyond 50): such a selection is refused by name, never remapped.
pub(crate) fn blur_config(config: u32) -> Option<&'static BlurConfig> {
    BLUR_CONFIGS.iter().find(|row| u32::from(row.config) == config)
}

/// The mounted program pair of one configuration, joined by technique hash (relative pass 0).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct JoinedProgram {
    pub config: u8,
    pub technique_ordinal: usize,
    pub pass_ordinal: usize,
    pub vertex: StageId,
    pub pixel: StageId,
}

/// Join `cfg` against the live mount. A Wave64 lowering failure (B-BLUR-WAVE) and any stage
/// key that differs from the evidence row are refused by name.
pub(crate) fn join_program(readiness: &EffectReadiness, cfg: &BlurConfig) -> Result<JoinedProgram> {
    ensure!(
        cfg.lowers,
        "SelectedShaderUnavailable: BlurFilters config {} {} (PS{} key {:016x}) fails Wave64 lowering (B-BLUR-WAVE)",
        cfg.config,
        cfg.technique,
        cfg.ps_ordinal,
        cfg.ps_key
    );
    let effect = readiness.effect("BlurFilters").context("SelectedShaderUnavailable: BlurFilters is not mounted")?;
    let bytes = readiness.catalog().bytes();
    let technique = effect
        .techniques
        .iter()
        .find(|row| bytes.get(row.name.clone()).is_some_and(|name| name_hash(name) == cfg.technique_hash))
        .with_context(|| {
            format!(
                "SelectedShaderUnavailable: mounted BlurFilters has no technique {:08X} ({}, config {})",
                cfg.technique_hash, cfg.technique, cfg.config
            )
        })?;
    let pass = effect
        .pass(technique.ordinal, 0)
        .with_context(|| format!("SelectedShaderUnavailable: BlurFilters {} has no relative pass 0", cfg.technique))?;
    let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else {
        bail!("SelectedShaderUnavailable: BlurFilters {} pass 0 is not a lowered VS/PS pair", cfg.technique);
    };
    let key = |id: StageId| readiness.stage(id).map(|stage| stage.key);
    ensure!(
        key(*vertex) == Some(BLUR_VS_KEY) && key(*pixel) == Some(cfg.ps_key),
        "SelectedShaderUnavailable: BlurFilters {} mounted stages {:?}/{:?} keys {:x?}/{:x?}, expected {:016x}/{:016x}",
        cfg.technique,
        vertex,
        pixel,
        key(*vertex),
        key(*pixel),
        BLUR_VS_KEY,
        cfg.ps_key
    );
    Ok(JoinedProgram {
        config: cfg.config,
        technique_ordinal: technique.ordinal,
        pass_ordinal: pass.ordinal,
        vertex: *vertex,
        pixel: *pixel,
    })
}

// ------------------------------------------------------------------ parameter block

/// The 272 B (0x110) parameter block read by `062A1300`, little endian. Offsets are the ones
/// `062A1347..1606` reads (AB3 section 3). Bytes a site never stores stay zero.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct BlurParams(pub [u8; 0x110]);

impl std::fmt::Debug for BlurParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BlurParams(kernel {}, strength {}, first {}, v {}, kind {})", self.kernel(), self.strength(), self.first(), self.v(), self.entity_kind())
    }
}

impl BlurParams {
    pub const LEN: usize = 0x110;

    pub fn zeroed() -> Self {
        Self([0; Self::LEN])
    }

    pub fn u8(&self, offset: usize) -> u8 {
        self.0[offset]
    }
    pub fn u16(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.0[offset], self.0[offset + 1]])
    }
    pub fn u32(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.0[offset..offset + 4].try_into().expect("4 bytes"))
    }
    pub fn u64(&self, offset: usize) -> u64 {
        u64::from_le_bytes(self.0[offset..offset + 8].try_into().expect("8 bytes"))
    }
    pub fn f32(&self, offset: usize) -> f32 {
        f32::from_bits(self.u32(offset))
    }
    pub fn set_u8(&mut self, offset: usize, value: u8) {
        self.0[offset] = value;
    }
    pub fn set_u16(&mut self, offset: usize, value: u16) {
        self.0[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    pub fn set_u32(&mut self, offset: usize, value: u32) {
        self.0[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    pub fn set_u64(&mut self, offset: usize, value: u64) {
        self.0[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    pub fn set_f32(&mut self, offset: usize, value: f32) {
        self.set_u32(offset, value.to_bits());
    }

    /// `+0x00` bit 0: strength scaled by the wrapper mip height (062A13D6).
    pub fn scale_by_mip(&self) -> bool {
        self.u8(0x00) & 1 != 0
    }
    /// `+0x02`: first pyramid level (zero-extended byte; bit 0 also selects strength rules).
    pub fn first(&self) -> u8 {
        self.u8(0x02)
    }
    pub fn strength(&self) -> f32 {
        self.f32(0x04)
    }
    pub fn set_strength(&mut self, strength: f32) {
        self.set_f32(0x04, strength);
    }
    /// `+0x10` low dword: kernel (raw 0).
    pub fn kernel(&self) -> u32 {
        self.u32(0x10)
    }
    /// `+0x14`: upper flags (bit 0 hasMaskPyramid request, bit 8 writeBack via BEXTR 0x0108).
    pub fn upper_flags(&self) -> u32 {
        self.u32(0x14)
    }
    pub fn write_back(&self) -> bool {
        (self.upper_flags() >> 8) & 1 != 0
    }
    /// `+0x40`: raw vignette/aspect byte (kept raw: `2+9*v`, `12|v`, `30+2*v` are raw arithmetic).
    pub fn v(&self) -> u8 {
        self.u8(0x40)
    }
    pub fn easing(&self) -> u32 {
        self.u32(0x7C)
    }
    /// `+0x80` bit 0: prepass.
    pub fn pre(&self) -> bool {
        self.u8(0x80) & 1 != 0
    }
    pub fn entity_kind(&self) -> u32 {
        self.u32(0xA4)
    }
    /// `+0xA8`: engine identity of the mask view (resolved by `062B3070`); 0 = none.
    pub fn mask(&self) -> u64 {
        self.u64(0xA8)
    }
    /// `+0xB0`: engine identity of the entity/depth view.
    pub fn entity(&self) -> u64 {
        self.u64(0xB0)
    }
    /// `+0xE2`: raw copy/tonemap selector (writeBack copy config `5+E2`, analysis config 18).
    pub fn e2(&self) -> u8 {
        self.u8(0xE2)
    }

    /// Inline default block `D0` of PO-18 (`03848F56..0384904F`) and PO-22, every store in
    /// original order; `kernel` is the `+0x10` immediate (1 at PO-18, 7 at PO-22).
    pub fn default_d0(kernel: u32) -> Self {
        let mut p = Self::zeroed();
        p.set_u16(0x00, 0); // 03848FA1
        p.set_u8(0x02, 0); // 03848FA7
        p.set_u32(0x84, 0); // 03848FAB
        p.0[0x10..0x30].fill(0); // 03848FB2 ymm0 zero
        p.0[0x21..0x41].fill(0); // 03848FB8
        p.0[0x50..0x70].fill(0); // 03848FBE
        p.0[0x61..0x81].fill(0); // 03848FC4
        for (lane, value) in lit::VEC90.iter().enumerate() {
            p.set_f32(0x90 + 4 * lane, *value); // 03848FE3 [09AC30D0]
        }
        p.set_u8(0xA0, 0); // 03848FEC
        p.0[0xA4..0xB4].fill(0); // 03848FF7
        p.set_u64(0xB1, 0); // 03849000
        p.set_f32(0xBC, 1.0); // 03849007 edx=3F800000
        for lane in 0..4 {
            p.set_f32(0xC0 + 4 * lane, lit::ONE); // 0384900E broadcast [09C7A2DC]
        }
        p.0[0xD0..0xE0].fill(0); // 0384901F
        p.set_u32(0xE0, 0); // 03849028
        p.set_u32(0x104, lit::D0_104); // 0384902F
        for (lane, value) in lit::E4.iter().enumerate() {
            p.set_f32(0xE4 + 4 * lane, *value); // 0384903A [09C8EF00]
        }
        p.set_f32(0x04, 1.0); // 03849043
        p.set_u32(0x10, kernel); // 03849047
        p
    }
}

// ------------------------------------------------------------------ 062B3070

/// The five extra arguments of `PrepareBlurFiltersPyramidLevels` (engine view identities).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PrepareArgs {
    pub a3: u64,
    pub a4: u64,
    pub a5: u64,
    pub a6: u64,
    pub a7: u64,
}

/// Native `062B3070`: copy each 0x110 layer, then resolve `+0xA8` by entity kind (jump table
/// 09D2EFB0: 1 -> null, 2 -> a3, 3 -> a4, 4 -> a5 and `+0xB0 = a6`, 5 -> a7, other -> null); a
/// nonzero kind whose resolved view is null gets strength 0. Kind 0 keeps its strength.
pub(crate) fn prepare_levels(src: &[BlurParams; 5], a: PrepareArgs) -> [BlurParams; 5] {
    let mut out = *src;
    for layer in &mut out {
        let kind = layer.entity_kind();
        let resolved = match kind {
            2 => a.a3,
            3 => a.a4,
            4 => {
                layer.set_u64(0xB0, a.a6);
                a.a5
            }
            5 => a.a7,
            _ => 0,
        };
        layer.set_u64(0xA8, resolved);
        if resolved == 0 && kind != 0 {
            layer.set_strength(0.0);
        }
    }
    out
}

// ------------------------------------------------------------------ scalar recipe

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum BlurRaw {
    General = 0,
    Directional = 1,
    Radial = 2,
    Circular = 3,
    Sharpen = 4,
}

impl BlurRaw {
    /// The recovered raw indices only; others are not admitted (blur.md).
    pub fn from_raw(raw: u32) -> Option<Self> {
        Some(match raw {
            0 => Self::General,
            1 => Self::Directional,
            2 => Self::Radial,
            3 => Self::Circular,
            4 => Self::Sharpen,
            _ => return None,
        })
    }
}

/// SSE `cvttss2si` to a 32-bit register: NaN and out-of-range give `0x80000000`.
pub(crate) fn cvttss2si(x: f32) -> i32 {
    if x.is_nan() || x >= 2_147_483_648.0 || x < -2_147_483_648.0 { i32::MIN } else { x as i32 }
}

/// SSE `minss a, b` (`a < b ? a : b`, so a NaN in either operand returns `b`).
fn minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// `r11b` of 062A13B4: raw 0 with kernel 0 or 6 (the pyramid kernels).
fn pyramid_kernel(raw: BlurRaw, p: &BlurParams) -> bool {
    raw == BlurRaw::General && matches!(p.kernel(), 0 | 6)
}

/// Strength adjustment `062A13D6..149E`. `wrapper_height` is the source wrapper height at its
/// mip (registry u16 `+0x3A >> mip`, then `max(.,1)`); it is read only when `+0x00` bit 0 is set.
pub(crate) fn adjusted_strength(raw: BlurRaw, p: &BlurParams, wrapper_height: Option<u32>) -> Result<f32> {
    let r11 = pyramid_kernel(raw, p);
    let first = p.first();
    let mut slot = p.strength();
    let al: bool;
    if p.scale_by_mip() {
        let height = wrapper_height.context("MissingPublication: blur wrapper height for the +0x00 mip strength scale")?;
        let scaled = height.max(1) as i32 as f32 * slot;
        slot = scaled * lit::MIP_SCALE;
        if first & 1 == 0 {
            al = false;
        } else {
            let not_23 = (raw as u32 & 6) != 2;
            if not_23 && !r11 {
                return Ok(slot); // 062A142B -> 149E
            }
            slot = scaled * lit::MIP_SCALE_FIRST;
            al = true;
        }
    } else {
        let al_any = raw != BlurRaw::General || r11 || (first & 1 == 0);
        if !al_any {
            return Ok(slot * lit::HALF); // 062A1486
        }
        al = first & 1 != 0;
    }
    let x = if al { slot * lit::HALF } else { slot };
    Ok(if raw == BlurRaw::Circular { x } else { slot })
}

/// `062A18AF..18F8`: `s < 0 ? 0 : minss(1.0, s)` (a NaN strength stays NaN).
pub(crate) fn clamp_unit(s: f32) -> f32 {
    if s < 0.0 { 0.0 } else { minss(lit::ONE, s) }
}

/// Tap cap `062A1875..18A4`: raw 1..4 from 09DCA888, else kernel 1..8 from 09C921A0, else 0.
pub(crate) fn tap_cap(raw: BlurRaw, kernel: u32) -> i32 {
    match raw as u32 {
        r @ 1..=4 => lit::RAW_CAPS[(r - 1) as usize],
        _ => match kernel.wrapping_sub(1) {
            k @ 0..=7 => lit::KERNEL_CAPS[k as usize],
            _ => 0,
        },
    }
}

/// Tap count `062A1904..1917`: `min(cvttss2si(x * cap) | 1, cap)` (signed compare).
pub(crate) fn tap_count(cap: i32, x: f32) -> i32 {
    let taps = cvttss2si(x * cap as f32) | 1;
    if taps >= cap { cap } else { taps }
}

/// Pyramid end level `062A29DF..2DCB`: scalar `x*16` when `0.0625 >= x` (ordered), else
/// `log2f(x)+5`; `end = cvttss2si(ceil(scalar))`. Returns `(scalar, end)`.
pub(crate) fn pyramid_end(x: f32) -> (f32, i32) {
    let scalar = if lit::LEVEL_KNEE >= x { x * lit::LEVEL_LINEAR } else { x.log2() + lit::LEVEL_LOG_BIAS };
    (scalar, cvttss2si(scalar.ceil()))
}

// ------------------------------------------------------------------ dispatch plan

/// Which tuple / bank field a planned draw samples.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurSource {
    /// Current tuple source: wrapper `G ?: A`, sampled `sample(G) ?: C ?: sample(A)`.
    Tuple,
    /// Default sampled view of the initial `G ?: A` (pyramid analysis level `first`; C ignored).
    InitialWrapper,
    /// Bank colour level `T[l]`.
    Level(u8),
}

/// Which field a planned draw writes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurDest {
    /// Tuple `D` (the next colour destination).
    D,
    /// Tuple `G ?: A` of the call's tuple (pyramid synthesis last level without writeBack).
    Wrapper,
    Level(u8),
}

/// One `DrawBlurFiltersQuad` call: `(config, configFamily, depthFlag)` select the stock
/// configuration-table leaf; source/destination name the fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PlannedDraw {
    pub config: u32,
    pub family: u8,
    pub depth_flag: bool,
    pub source: BlurSource,
    pub dest: BlurDest,
    /// Separable plain path (`062A2711`): the tap-weight sub-range at B211E8EB is rebound.
    pub taps: bool,
    /// The kernel-5 RGBA path selects the owner's alternative blend word (not restored).
    pub alternate_blend: bool,
    /// Pyramid level index this draw's 64 B analysis/synthesis record describes.
    pub level_record: Option<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurStep {
    Draw(PlannedDraw),
    /// Tuple publication `P(S) = (D,E,F,A,B,C,0)` after the preceding draw recorded.
    Publish,
}

/// Bank shape as stock tests it: the ten colour qwords (T, U) and the ten mask qwords nonnull.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct BankShape {
    pub colour_complete: bool,
    pub mask_complete: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct BlurPlan {
    pub steps: Vec<BlurStep>,
    /// Pyramid `(first, end)` when the general pyramid branch was admitted.
    pub pyramid: Option<(u8, i32)>,
}

impl BlurPlan {
    /// 03853104 uses an optional passthrough copy before the level loop.
    /// Its destination becomes the final synthesis target, but publication
    /// occurs only after the last draw. No level record belongs to that copy.
    fn local_pyramid_supported(&self) -> bool {
        self.draws().all(|draw| match (draw.config, draw.level_record) {
            (5, None) => draw.source == BlurSource::Tuple && draw.dest == BlurDest::D,
            (15 | 25, Some(_)) => draw.family == 2,
            (19 | 26, Some(_)) => draw.family == 0,
            _ => false,
        })
    }

    pub fn draws(&self) -> impl Iterator<Item = &PlannedDraw> {
        self.steps.iter().filter_map(|step| match step {
            BlurStep::Draw(draw) => Some(draw),
            BlurStep::Publish => None,
        })
    }
    pub fn publications(&self) -> usize {
        self.steps.iter().filter(|step| matches!(step, BlurStep::Publish)).count()
    }
    /// The config / P sequence (`Some(config)` per draw, `None` per P) for tests and logs.
    pub fn sequence(&self) -> Vec<Option<u32>> {
        self.steps
            .iter()
            .map(|step| match step {
                BlurStep::Draw(draw) => Some(draw.config),
                BlurStep::Publish => None,
            })
            .collect()
    }
}

fn draw(config: u32, family: u8, depth_flag: bool, source: BlurSource, dest: BlurDest) -> BlurStep {
    BlurStep::Draw(PlannedDraw { config, family, depth_flag, source, dest, taps: false, alternate_blend: false, level_record: None })
}

/// Native `062A1300` draw selection (`062A21D7..36D3`). `x` is the clamped adjusted strength
/// ([`clamp_unit`] of [`adjusted_strength`]); it only decides the pyramid end level.
pub(crate) fn plan_raw(raw: BlurRaw, p: &BlurParams, x: f32, bank: Option<BankShape>) -> BlurPlan {
    use BlurDest as D;
    use BlurSource as S;
    let v = u32::from(p.v());
    let mask = p.mask() != 0;
    let kind = p.entity_kind();
    let kernel = p.kernel();
    let mut plan = BlurPlan::default();
    let steps = &mut plan.steps;
    match raw {
        BlurRaw::Directional => {
            if p.pre() {
                steps.extend([draw(9, 2, true, S::Tuple, D::D), BlurStep::Publish]);
            }
            let config = if mask { 8 } else if v & 1 != 0 { 7 } else { 1 };
            steps.extend([draw(config, 2, true, S::Tuple, D::D), BlurStep::Publish]);
        }
        BlurRaw::Radial => {
            if p.pre() {
                steps.extend([draw(10, 2, true, S::Tuple, D::D), BlurStep::Publish]);
            }
            steps.extend([draw(2 + 9 * v, 2, true, S::Tuple, D::D), BlurStep::Publish]);
        }
        BlurRaw::Circular => steps.extend([draw(if mask { 46 } else { 3 }, 2, true, S::Tuple, D::D), BlurStep::Publish]),
        BlurRaw::Sharpen => steps.extend([draw(47, 2, true, S::Tuple, D::D), BlurStep::Publish]),
        BlurRaw::General => {
            if p.pre() {
                let config = if mask { 14 } else { 12 | v };
                steps.extend([draw(config, 2, true, S::Tuple, D::D), BlurStep::Publish]);
            }
            if kernel <= 8 && (0xBA >> kernel) & 1 != 0 {
                // Separable kernels 1,3,4,5,7 (062A25C0).
                let (h, vt, family, taps, alternate) = if mask {
                    let k4 = u32::from(kind == 4);
                    (0x22 + 2 * k4, 0x23 + 2 * k4, 2, false, false)
                } else if kernel != 5 || v & 1 != 0 {
                    (30 + 2 * v, 31 + 2 * v, 2, v & 1 == 0, false)
                } else {
                    (38, 39, 1, true, true)
                };
                let sep = |config| {
                    BlurStep::Draw(PlannedDraw {
                        config,
                        family,
                        depth_flag: true,
                        source: S::Tuple,
                        dest: D::D,
                        taps,
                        alternate_blend: alternate,
                        level_record: None,
                    })
                };
                match kernel {
                    3 => steps.push(sep(h)),
                    4 => steps.push(sep(vt)),
                    _ => steps.extend([sep(h), BlurStep::Publish, sep(vt), BlurStep::Publish]),
                }
            } else if kernel <= 8 && (0x104 >> kernel) & 1 != 0 {
                // Depth-aware kernels 2,8 (062A2610).
                let (h, vt) = match (mask, kind == 4) {
                    (false, _) => (40, 41),
                    (true, false) => (42, 43),
                    (true, true) => (44, 45),
                };
                steps.extend([draw(h, 1, false, S::Tuple, D::D), BlurStep::Publish, draw(vt, 2, false, S::Tuple, D::D), BlurStep::Publish]);
            } else if bank.is_some_and(|bank| bank.colour_complete) {
                plan_pyramid(p, x, bank.unwrap_or_default(), &mut plan);
            }
        }
    }
    plan
}

/// General pyramid branch `062A29DF..36D3` (admitted: ten nonnull colour qwords).
fn plan_pyramid(p: &BlurParams, x: f32, bank: BankShape, plan: &mut BlurPlan) {
    use BlurDest as D;
    use BlurSource as S;
    let (_, end) = pyramid_end(x);
    let first = p.first();
    let kernel = p.kernel();
    let kind = p.entity_kind();
    let mask = p.mask() != 0;
    let has_mask_pyramid = mask && p.upper_flags() & 1 != 0 && bank.mask_complete;
    let write_back = p.write_back();
    plan.pyramid = Some((first, end));
    let steps = &mut plan.steps;
    if write_back {
        steps.push(draw(5 + u32::from(p.e2()), 2, false, S::Tuple, D::D));
    }
    // Analysis l = first..end-1 (signed compare of the zero-extended byte and the i32 end).
    let base = if kernel == 0 { 25 } else { 15 };
    let analysis = if has_mask_pyramid && kind != 0 { if kind == 4 { 17 } else { 16 } } else { base };
    let mut level = i32::from(first);
    while level < end {
        let config = if level == i32::from(first) && p.e2() & 1 != 0 { 18 } else { analysis };
        let source = if level == i32::from(first) { S::InitialWrapper } else { S::Level((level - 1) as u8) };
        steps.push(BlurStep::Draw(PlannedDraw {
            config,
            family: 2,
            depth_flag: false,
            source,
            dest: D::Level(level as u8),
            taps: false,
            alternate_blend: false,
            level_record: Some(level as u8),
        }));
        level += 1;
    }
    // Synthesis k = end down to first+1 (062A33AD: same signed compare).
    let synthesis = match (mask, kernel == 0) {
        (false, true) => if p.v() & 1 != 0 { 27 } else { 26 },
        (false, false) => if p.v() & 1 != 0 { 20 } else { 19 },
        (true, true) => 28 + u32::from(kind == 4),
        (true, false) => (if kind == 4 { 23 } else { 21 }) + u32::from(has_mask_pyramid),
    };
    if i32::from(first) < end {
        let mut k = end;
        while k > i32::from(first) {
            let last = k == i32::from(first) + 1;
            let dest = if !last { D::Level((k - 2) as u8) } else if write_back { D::D } else { D::Wrapper };
            steps.push(BlurStep::Draw(PlannedDraw {
                config: synthesis,
                family: 0,
                depth_flag: last,
                source: S::Level((k - 1) as u8),
                dest,
                taps: false,
                alternate_blend: false,
                level_record: Some((k - 1) as u8),
            }));
            k -= 1;
        }
    }
    if write_back {
        steps.push(BlurStep::Publish);
    }
}

// ------------------------------------------------------------------ 160 B constant record

/// The scheduler camera row fields `062A1CF0..1DAF` reads (row stride 0x730, index `+0x58` when
/// TLS flags & 0x26 == 0 else `+0x5C`). A semantic snapshot, never the TLS console context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlurCamera {
    pub near: f32,
    pub far: f32,
    /// `+0x714 == 1`.
    pub perspective: bool,
    /// `+0x6F0` two floats (perspective branch).
    pub data_6f0: [f32; 2],
    /// `+0x550` vector (other branch, 062A2C9B).
    pub vector_550: [f32; 4],
}

impl BlurCamera {
    /// `062A1D48..1DA7` / `062A2C9B..2CC2`: the 16 B written at record `+0x60`.
    pub fn depth_transform(&self) -> [f32; 4] {
        if self.perspective {
            let scale = self.far / (self.far - self.near);
            [self.data_6f0[0], self.data_6f0[1], scale * -self.near, -scale]
        } else {
            let v = self.vector_550;
            [(v[1] - v[0]) * lit::HALF, (v[2] - v[3]) * lit::HALF, self.near, self.far - self.near]
        }
    }
}

/// Source wrapper facts the record reads: registry width/height at the wrapper mip (each
/// `max(.,1)`), the mip itself, and whether tuple C supplies an explicit sampled alias.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BlurSourceFacts {
    pub width: u32,
    pub height: u32,
    pub mip: u32,
    pub sampled_alias: bool,
}

impl BlurSourceFacts {
    pub fn of(wrapper: &TargetRef, sampled_alias: bool) -> Self {
        let f = wrapper.facts.fact();
        let mip = f.view_range.base_mip_level;
        Self {
            width: (f.extent.width >> mip.min(31)).max(1),
            height: (f.extent.height >> mip.min(31)).max(1),
            mip,
            sampled_alias,
        }
    }
}

/// General blur contributions to (additive, vignette maximum) at 062A1AC3..1CEC.
/// The weight uses the adjusted strength before tap-count clamping.
pub(crate) fn general_accumulation(p: &BlurParams, source: BlurSourceFacts) -> Result<(f32, f32)> {
    if p.first() & 1 == 0 {
        return Ok((0.0, 0.0));
    }
    let multiplier = match p.kernel() {
        1..=5 => 19.0, // 09C7E2FC
        7 | 8 => 65.0, // 09C9489C
        _ => 228.0,    // 09C94898
    };
    let weight = adjusted_strength(BlurRaw::General, p, Some(source.height))? * multiplier;
    Ok(if p.v() & 1 != 0 && !matches!(p.kernel(), 2 | 8) {
        (0.0, weight)
    } else {
        (weight, 0.0)
    })
}

/// The 160 B record published at owner+0x1B2 (`0C22B4DD`) by `062A1E52`, base `RBP-0x120`.
/// Every initialized store of `062A18B7..1E28` in order; bytes stock never stores (`+0x3C`,
/// `+0x98..0x9F`) stay zero instead of host stack padding. Transcribed for raw 0.
/// The separate accumulator contributions are returned by [`general_accumulation`].
pub(crate) fn constants_record(raw: BlurRaw, p: &BlurParams, source: BlurSourceFacts, camera: &BlurCamera) -> Result<[u8; 160]> {
    ensure!(
        raw == BlurRaw::General,
        "SelectedShaderUnavailable: BlurFilters 160 B record for raw {} first {} (062A19EF..1CF0 scalar branch) is not transcribed",
        raw as u8,
        p.first()
    );
    let s = adjusted_strength(raw, p, Some(source.height))?;
    let x = clamp_unit(s);
    let cap = tap_cap(raw, p.kernel());
    let mut taps = tap_count(cap, x);
    // 062A1A51: kernels 1,3,4,7 (bitset 0x9A, kernel <= 7) store taps/4 + 1 (signed, toward 0).
    let kernel = p.kernel();
    if kernel <= 7 && (0x9A >> kernel) & 1 != 0 {
        taps = taps / 4 + 1;
    }
    let mut r = [0u8; 160];
    let put = |r: &mut [u8; 160], offset: usize, bytes: &[u8]| r[offset..offset + bytes.len()].copy_from_slice(bytes);
    let f = |value: f32| value.to_le_bytes();
    // 062A1976: (1/w, 1/h) of the source wrapper level.
    put(&mut r, 0x00, &f(lit::ONE / source.width as f32));
    put(&mut r, 0x04, &f(lit::ONE / source.height as f32));
    put(&mut r, 0x08, &taps.to_le_bytes()); // 062A198C (+ 062A1A7C)
    put(&mut r, 0x0C, &f(cap as f32)); // 062A19E3
    put(&mut r, 0x10, &f(s)); // 062A1990 adjusted, unclamped
    put(&mut r, 0x14, &p.0[0xBC..0xC0]); // 062A1996
    // 062A19EF..1A38: sincosf(P+0x88 degrees): +0x18 cos, +0x1C -sin.
    let (sin, cos) = (p.f32(0x88) * lit::DEG_TO_RAD).sin_cos();
    put(&mut r, 0x18, &f(cos));
    put(&mut r, 0x1C, &f(-sin));
    put(&mut r, 0x20, &p.0[0x90..0x98]); // 062A1A3E
    put(&mut r, 0x28, &p.0[0x98..0x9C]); // 062A1A44 lane 2
    put(&mut r, 0x2C, &u32::from(p.u8(0xA0)).to_le_bytes()); // 062A1A4B
    put(&mut r, 0x30, &p.0[0x84..0x88]); // 062A19E9
    if p.first() & 1 != 0 && pyramid_kernel(raw, p) {
        put(&mut r, 0x30, &f(p.f32(0x84) * lit::HALF)); // 062A1A91..1AC3
    }
    // 062A191D..1931 zero stores: +0x34..0x3B, +0x40..0x4F, +0x50..0x57, +0x60..0x6F, +0x70..0x77.
    put(&mut r, 0x7C, &u32::from(p.u8(0xB8)).to_le_bytes()); // 062A19AC
    put(&mut r, 0x80, &f(f32::from(p.u8(0xE0) & 1))); // 062A19C8
    put(&mut r, 0x84, &f(f32::from(p.u8(0xE1) & 1))); // 062A19D5
    put(&mut r, 0x88, &p.0[0xC0..0xC8]); // 062A19B3 unpcklpd(C0, D0)
    put(&mut r, 0x90, &p.0[0xD0..0xD8]);
    // 062A1CF8: +0x70 = P.q(+0x30) for General.
    put(&mut r, 0x70, &p.0[0x30..0x38]);
    for (lane, value) in camera.depth_transform().iter().enumerate() {
        put(&mut r, 0x60 + 4 * lane, &f(*value)); // 062A1DA7
    }
    put(&mut r, 0x40, &p.0[0x50..0x58]); // 062A1DB7
    put(&mut r, 0x48, &p.0[0x60..0x68]); // 062A1DCF unpcklpd(P.q60, P.q74)
    put(&mut r, 0x50, &p.0[0x74..0x7C]);
    put(&mut r, 0x58, &f(p.f32(0x70) * lit::DEG_TO_RAD)); // 062A1DE7
    put(&mut r, 0x5C, &p.0[0x7C..0x80]); // 062A1DEF easing dword
    // 062A1E01..1E28: source mip lane, zero when tuple C supplies the sampled alias.
    put(&mut r, 0x78, &f(if source.sampled_alias { 0.0 } else { source.mip as f32 }));
    Ok(r)
}

// ------------------------------------------------------------------ G25 (PO-25 fade)

/// The PO-25 fade cells `BF0D454` (mode, title-written), `BF0D458` (start counter), `BF0D45C`
/// (previous mode) and `BF0D460` (fade) that `03852F84..0385301C` updates against the frame
/// counter `[E76F238]`. The native chain owns 458/45C/460 because stock no longer runs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BlurFade {
    pub start: u32,
    pub previous_mode: u32,
    pub fade: f32,
}

impl BlurFade {
    /// One stock update; returns the new `BF0D460` (row 171 draws only when it is `> 0`).
    pub fn update(&mut self, mode: u32, counter: u32) -> f32 {
        if self.previous_mode != mode {
            if self.previous_mode == 0 || mode == 0 {
                self.start = counter.max(1); // 03852FA2: cmp 1; adc 0
            }
            self.previous_mode = mode;
        }
        if self.start != 0 {
            let s = counter.wrapping_sub(self.start) as i32 as f32 * lit::FADE_RATE;
            let t = if s < lit::FADE_FLOOR { lit::FADE_FLOOR } else { minss(lit::ONE, s) };
            self.fade = if mode != 0 { t } else { lit::ONE - t };
        }
        self.fade
    }
}

// ------------------------------------------------------------------ targets

/// Engine cells the blur sites read (AB3 section 7). Resolution is through
/// `PostState::inherited_blur_bindings` keyed by the cell VA, filled by the cell's native owner;
/// a cell without a publication is a named `MissingPublication`, never a stand-in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurCell {
    /// `[B3CF8E8]` / `[B3CF8F0]`: PO-18 local-exposure luminance pair (native owner
    /// `startup_local_exposure_images` luminance[0]/[1], mapping [I]).
    LocalExposureA,
    LocalExposureD,
    /// `[BF0F228]` / `[BF0F2D8]`: PO-22 pair.
    Po22A,
    Po22D,
}

impl BlurCell {
    pub fn va(self) -> u32 {
        match self {
            Self::LocalExposureA => 0x0B3C_F8E8,
            Self::LocalExposureD => 0x0B3C_F8F0,
            Self::Po22A => 0x0BF0_F228,
            Self::Po22D => 0x0BF0_F2D8,
        }
    }
    pub fn resolve(self, frame: &PostFrame) -> Option<TargetRef> {
        frame.state.inherited_blur_bindings.get(&self.va()).cloned()
    }
}

// ------------------------------------------------------------------ GPU backend

/// Fixed state set before the draw (AB3 section 1; resolved from the mounted configuration).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurFixedState {
    /// `RecordBlurFiltersPass`: raster `StartupRasterPreset2StateId`, blend word owner+8,
    /// `ClearDisabledDepthStencilStateId`.
    Pass,
    /// Kernel-5 RGBA: the owner's alternative blend word (not restored by the separable path).
    PassAlternateBlend,
    /// `RecordBlurFiltersCopy`: keeps the caller's state.
    Copy,
    /// `RecordBlurFiltersHdrCopy`: `StartupBlendPreset2StateId`.
    HdrCopy,
}

/// One resolved native blur draw handed to the raster backend.
pub(crate) struct BlurDrawRequest<'a> {
    pub site: u32,
    pub config: &'static BlurConfig,
    pub program: JoinedProgram,
    pub family: u8,
    pub depth_flag: bool,
    pub depth_wrapper_absent: bool,
    pub fixed: BlurFixedState,
    pub source: &'a TargetRef,
    /// Explicit sampled alias (tuple C) when present.
    pub sampled_alias: Option<&'a TargetRef>,
    pub destination: &'a TargetRef,
    /// The 160 B record of this call (`062A1E52` publishes it once, before all its draws).
    pub constants: &'a [u8; 160],
    pub level: Option<&'a [u8; 64]>,
    pub taps: Option<super::frame_contract::BufferRef>,
}

/// Native GPU recording of `DrawBlurFiltersQuad`: one colour attachment (destination view range,
/// no depth), viewport/scissor = destination extent, `vkCmdDraw(3,1,0,0)`, LOAD unless the
/// resolved configuration proves a full overwrite, sampled-read / attachment barriers through
/// the shared tracker. No owner installs one yet (see module doc). The implementation goes on
/// AD1's shared raster core in `rec_postfx` (`prepare`/`PreparedPostfx` over
/// `sv_prim::native_raster`: program join, semantic binding, constant publication, scope and
/// receipts), generalized to a `BlurFilters` program and the 160 B record, not a second raster
/// path.
pub(crate) trait BlurRaster: Send + Sync {
    fn draw(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, request: &BlurDrawRequest<'_>) -> Result<()>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurOutcome {
    Drew { draws: u16, published: u16 },
    /// The stock predicate selects no draw.
    NoWork,
}

/// Only the read-only input check may raise this, before any draw or tuple publication.
#[derive(Debug)]
pub(super) struct BlurPreflightMissing {
    pub site: u32,
    pub raw: BlurRaw,
    pub cfg: CfgRoot,
    pub missing: String,
}

impl std::fmt::Display for BlurPreflightMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BlurFilters pass at {:08X} ({:?}, cfg {:?}) cannot record natively: {}", self.site, self.raw, self.cfg, self.missing)
    }
}

impl std::error::Error for BlurPreflightMissing {}

/// `RecordBlurFiltersPass` call: the stock argument registers as native values.
pub(crate) struct RawCall<'a> {
    pub site: u32,
    pub raw: BlurRaw,
    pub tuple: &'a mut PostTuple,
    pub bank: Option<BankShape>,
    pub params: &'a BlurParams,
    pub cfg: CfgRoot,
    pub camera: Option<BlurCamera>,
}

/// The render-configuration root cell passed as `a7` (logging only; the pipeline is chosen by
/// stage pair, destination format and fixed state).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CfgRoot {
    B3CF988,
    B3D14D8,
    B3D14E8,
    SightBank { hdr: bool },
    BED2140,
    BED2150,
}

pub(crate) struct BlurOps {
    raster: RwLock<Option<Arc<dyn BlurRaster>>>,
}

static OPS: OnceLock<BlurOps> = OnceLock::new();

pub(crate) fn blur_ops() -> &'static BlurOps {
    OPS.get_or_init(|| BlurOps { raster: RwLock::new(None) })
}

impl BlurOps {
    /// The native raster owner of `062A0980`, once it exists.
    pub fn install_raster(&self, raster: Arc<dyn BlurRaster>) -> Result<()> {
        let mut slot = self.raster.write().map_err(|_| anyhow::anyhow!("blur raster slot poisoned"))?;
        ensure!(slot.is_none(), "BlurFilters native raster owner already installed");
        *slot = Some(raster);
        Ok(())
    }

    pub(super) fn raster(&self) -> Option<Arc<dyn BlurRaster>> {
        self.raster.read().ok().and_then(|slot| slot.clone())
    }

    /// Native `062A1300`. Plans the stock draw sequence, preflights every input of every draw
    /// (programs, tuple fields, constants inputs, tap bank, raster owner) and refuses with all
    /// missing inputs named together before recording anything; then records in order and
    /// publishes `P` only after its draw recorded.
    pub fn raw_pass(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, call: RawCall<'_>) -> Result<BlurOutcome> {
        let wrapper = call.tuple.source().ok().cloned();
        let height = wrapper.as_ref().map(|w| BlurSourceFacts::of(w, false).height);
        let mut missing: Vec<String> = Vec::new();
        let s = match adjusted_strength(call.raw, call.params, height) {
            Ok(s) => s,
            Err(error) => {
                missing.push(format!("{error:#}"));
                call.params.strength()
            }
        };
        let plan = plan_raw(call.raw, call.params, clamp_unit(s), call.bank);
        if plan.steps.is_empty() {
            return Ok(BlurOutcome::NoWork);
        }
        let mut levels = std::collections::BTreeMap::new();
        if let Some((first, end)) = plan.pyramid {
            if call.site != 0x0385_3104 || !plan.local_pyramid_supported() {
                missing.push(format!(
                    "SelectedShaderUnavailable: BlurFilters pyramid at {:08X} needs additional inputs for {:?}",
                    call.site, plan.draws().map(|d| d.config).collect::<Vec<_>>()
                ));
            } else if let Ok(env) = crate::native_mainview::services::job_env() {
                for index in i32::from(first)..end {
                    match super::blur_level::acquire(env.image, frame, index) {
                        Ok(views) => { levels.insert(index as u8, views); }
                        Err(e) => missing.push(format!("blur T[{index}]: {e:#}")),
                    }
                }
            } else {
                missing.push("MissingPublication: blur pyramid job image".into());
            }
        }
        // Programs of every planned configuration, joined against the live mount.
        let readiness = match crate::startup_output::startup_blur_effect::blur_recipe_inputs() {
            Ok(inputs) => Some(inputs.readiness),
            Err(error) => {
                missing.push(format!("MissingPublication: BlurFilters registration ({error:#})"));
                None
            }
        };
        let mut programs = Vec::new();
        for planned in plan.draws() {
            match blur_config(planned.config) {
                None => missing.push(format!("SelectedShaderUnavailable: BlurFilters config {} has no technique row", planned.config)),
                Some(cfg) => match readiness.as_deref().map(|r| join_program(r, cfg)) {
                    Some(Ok(program)) => programs.push((cfg, program)),
                    Some(Err(error)) => missing.push(format!("{error:#}")),
                    None => {}
                },
            }
        }
        // Tuple fields along the sequence (presence model of the P swaps).
        let mut present = [&call.tuple.a, &call.tuple.b, &call.tuple.c, &call.tuple.d, &call.tuple.e, &call.tuple.f, &call.tuple.g]
            .map(Option::is_some);
        for step in &plan.steps {
            match step {
                BlurStep::Publish => {
                    present = [present[3], present[4], present[5], present[0], present[1], present[2], false];
                }
                BlurStep::Draw(planned) => {
                    if planned.source == BlurSource::Tuple && !(present[6] || present[0]) {
                        missing.push(format!("MissingPublication: blur tuple G/A source of config {} at {:08X}", planned.config, call.site));
                    }
                    if planned.dest == BlurDest::D && !present[3] {
                        missing.push(format!("MissingPublication: blur tuple D destination of config {} at {:08X}", planned.config, call.site));
                    }
                }
            }
        }
        if call.camera.is_none() {
            missing.push(
                "MissingPublication: scheduler camera row (+0x6D0/+0x6D4/+0x6F0/+0x550/+0x714) read by the 160 B record at 062A1CF0..1DAF"
                    .into(),
            );
        }
        // Configs 30/31 read B211E8EB only. Preserve the actual structured
        // allocation across the horizontal and vertical draw, even if the
        // startup receiver is retired while a command is in flight.
        let taps = if plan.draws().any(|d| d.taps) {
            let resolve = || -> Result<_> {
                ensure!(plan.draws().filter(|d| d.taps).all(|d| matches!(d.config, 30 | 31)),
                    "unmapped tap-index program");
                let image = crate::native_mainview::services::job_env()?.image;
                super::blur_taps::acquire(image, frame.frame.device_epoch)
            };
            resolve().map_err(|e| missing.push(format!(
                "MissingPublication: BlurFilters tap-weight bank B211E8EB: {e:#}"
            ))).ok()
        } else {
            None
        };
        let raster = self.raster();
        if raster.is_none() {
            missing.push(
                "MissingPublication: BlurFilters native raster owner (062A0980 configuration-table leaf -> retained \
                 startup_blur_recipes matrix join, attachment scope, barriers) is not installed"
                    .into(),
            );
        }
        let constants = match (&wrapper, &call.camera) {
            (Some(w), Some(camera)) => match constants_record(call.raw, call.params, BlurSourceFacts::of(w, call.tuple.c.is_some()), camera) {
                Ok(record) => Some(record),
                Err(error) => {
                    missing.push(format!("{error:#}"));
                    None
                }
            },
            _ => None,
        };
        if !missing.is_empty() {
            missing.dedup();
            bail!(BlurPreflightMissing { site: call.site, raw: call.raw, cfg: call.cfg, missing: missing.join("; ") });
        }
        let (Some(raster), Some(constants)) = (raster, constants) else { unreachable!("preflight named every missing input") };
        let mut drawn = 0u16;
        let mut published = 0u16;
        let mut program = programs.into_iter();
        for step in &plan.steps {
            match step {
                BlurStep::Publish => {
                    call.tuple.swap_triplets();
                    published += 1;
                }
                BlurStep::Draw(planned) => {
                    let (cfg, joined) = program.next().context("BlurFilters planned program count changed")?;
                    let level_views = |i: u8| levels.get(&i).with_context(|| format!("missing blur level {i}"));
                    let source = match planned.source {
                        BlurSource::Tuple | BlurSource::InitialWrapper => call.tuple.source()?,
                        BlurSource::Level(i) => level_views(i)?.sampled("blur level")?,
                    };
                    let destination = match planned.dest {
                        BlurDest::D => call.tuple.d.as_ref().context("MissingPublication: blur tuple D")?,
                        BlurDest::Wrapper => call.tuple.source()?,
                        BlurDest::Level(i) => level_views(i)?.attachment("blur level")?,
                    };
                    let alias = match planned.source {
                        BlurSource::Tuple if call.tuple.g.is_none() => call.tuple.c.as_ref(),
                        _ => None,
                    };
                    let level = if let Some(i) = planned.level_record {
                        let f = BlurSourceFacts::of(source, false);
                        let (scalar, end) = pyramid_end(clamp_unit(s));
                        ensure!(!source.same_range(destination), "blur level {i} would sample its destination");
                        Some(super::blur_level::record(
                            call.params, ash::vk::Extent2D { width: f.width, height: f.height },
                            i, end, scalar, planned.family == 2,
                        )?)
                    } else {
                        None
                    };
                    let request = BlurDrawRequest {
                        site: call.site,
                        config: cfg,
                        program: joined,
                        family: planned.family,
                        depth_flag: planned.depth_flag,
                        depth_wrapper_absent: matches!(call.site, 0x0385_3104 | 0x062B3912 | 0x062B3B67 | 0x062B3BFC | 0x062B3C95 | 0x062B3D27),
                        fixed: if planned.alternate_blend { BlurFixedState::PassAlternateBlend } else { BlurFixedState::Pass },
                        source,
                        sampled_alias: alias,
                        destination,
                        level: level.as_ref(),
                        constants: &constants,
                        taps: if planned.taps { taps.clone() } else { None },
                    };
                    raster.draw(ctx, frame, &request)?;
                    drawn += 1;
                }
            }
        }
        if call.site == 0x0385_3104 && super::rsf_evidence::enabled() {
            sv_core::startup_guard_log::observe_once("BlurFilters recorded", u64::from(call.site), || {
                format!(
                    "BlurFilters 03853104 recorded configs={:?} draws={drawn} publications={published} segment={:?}",
                    plan.draws().map(|d| d.config).collect::<Vec<_>>(), frame.frame.segment
                )
            });
        }
        Ok(BlurOutcome::Drew { draws: drawn, published })
    }

    /// The fixed per-row sequences of AB3 section 5.
    pub fn record_site(&self, site: BlurSite, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        match site {
            BlurSite::Po18Seq101 => {
                let Ok(env) = crate::native_mainview::services::job_env() else {
                    // Preserve the combined missing-input report without a live image.
                    return self.po18_seq101(ctx, frame).map(|()| true);
                };
                let outcome = if super::po16::range157(&super::po16::JobImage { image: env.image }, 101)? {
                    self.po18_seq101(ctx, frame).map(|()| true)
                } else {
                    Ok(false)
                };
                // Both arms join before 03849114, including when an optional
                // row 101 draw was omitted. Retain the exact source now.
                if let Err(error) = super::staging_seed::save_working(frame, env.image) {
                    sv_core::startup_guard_log::observe_once("PO-18 working colour", 0, || format!("{error:#}"));
                }
                outcome
            }
            // Stock draws nothing for a zero bank.
            BlurSite::Po28Seq212 | BlurSite::Po28Seq214 => {
                po28_zero_bank(site);
                Ok(false)
            }
            BlurSite::Po24Seq160 | BlurSite::Po24Seq161 | BlurSite::Po24Seq162 => bail!(
                "SelectedShaderUnavailable: PO-24 row {seq} ({}): the radial loop selects config 11 RadialWithVignette \
                 (PS31) and configs 2/7/8 fail Wave64 lowering (B-BLUR-WAVE); its copy/HdrCopy targets and the \
                 TelescopicSight separable draws (062B5900) belong to the sight owner (W8)",
                site.name()
            ),
            other => bail!("SelectedShaderUnavailable: blur site {} (row {seq}) is not wired natively yet", other.name()),
        }
    }

    /// PO-18 row 101 (`03849056`, `03849077`): two raw-0 kernel-1 calls on the local-exposure
    /// pair `(A=[B3CF8E8], 0,0, D=[B3CF8F0], 0,0,0)`, bank null, cfg `B3CF988`, accum null.
    /// Each: H config 30 -> D, P, V config 31 -> D, P (4 draws, net identity tuple).
    fn po18_seq101(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame) -> Result<()> {
        let mut errors = Vec::new();
        // Reacquire both allocation generations together. Never pair a
        // replacement destination with a previous frame's source.
        let pair = crate::native_mainview::services::job_env().and_then(|env| {
            let [a, d] = super::exposure_pair::acquire(frame, env.image)?;
            super::po17::require_draw(frame, &a, &d)?;
            let facts = a.facts.fact();
            let runs = sv_prim::startup_reader_chokes::tracked_runs(env.image, facts.image)?;
            ensure!(super::live_env::contents_of(&runs, &facts.view_range) == super::compute::Contents::Initialized,
                "PO-17 luminance source has no recorded contents");
            Ok((a, d))
        });
        let (a, d) = match pair {
            Ok((a, d)) => (Some(a), Some(d)),
            Err(e) => {
                errors.push(format!("LocalExposure pair: {e:#}"));
                (None, None)
            }
        };
        let mut tuple = PostTuple { a, d, ..PostTuple::default() };
        let params = BlurParams::default_d0(1);
        let camera = super::blur_camera::live().map_err(|error| errors.push(format!("camera: {error:#}"))).ok();
        for (site, missing) in [(BlurCell::LocalExposureA, tuple.a.is_none()), (BlurCell::LocalExposureD, tuple.d.is_none())] {
            if missing {
                errors.push(format!("MissingPublication: blur {:08X} ({site:?}) has no TargetRef publication", site.va()));
            }
        }
        for call_site in [0x0384_9056u32, 0x0384_9077] {
            let call = RawCall {
                site: call_site,
                raw: BlurRaw::General,
                tuple: &mut tuple,
                bank: None,
                params: &params,
                cfg: CfgRoot::B3CF988,
                camera,
            };
            match self.raw_pass(ctx, frame, call) {
                Ok(_) => {}
                Err(error) => {
                    errors.push(format!("{error:#}"));
                    break; // the second call consumes the first call's tuple
                }
            }
        }
        ensure!(errors.is_empty(), "PO-18 row 101 BlurFilters local-exposure blur: {}", errors.join(" | "));
        Ok(())
    }
}

/// PO-28 rows 212 (`03858C7F`) / 214 (`03859A27`): raw 0 on the scene tuple with an all-zero
/// 160 B bank and the stale stack block `RSP+0x14C0` (AB3 section 6.7: flags, strength and kernel
/// read zero on that path). Kernel 0 + no prepass + zero bank enters the general pyramid branch,
/// whose admission needs ten nonnull bank qwords: stock draws nothing, so native records nothing.
/// The bank/kernel/strength the native recorder used are logged once per site.
fn po28_zero_bank(site: BlurSite) {
    let params = BlurParams::zeroed();
    let plan = plan_raw(BlurRaw::General, &params, clamp_unit(params.strength()), Some(BankShape::default()));
    debug_assert!(plan.steps.is_empty());
    sv_core::startup_guard_log::observe_once("PO-28 zero-bank blur", site.va() as u64, || {
        format!(
            "{} ({:08X}): RecordBlurFiltersPass raw 0, bank 160 B zero, kernel {} strength {} pre {} -> {} draws (stock \
             general-pyramid admission needs ten nonnull bank qwords); native records nothing. Stock proof: the \
             observe probe skylinevice_observe_blur_filters_pass at 062A1300",
            site.name(),
            site.va(),
            params.kernel(),
            params.strength(),
            params.pre(),
            plan.steps.len()
        )
    });
}

/// Observe-mode probe for the entry of stock `062A1300` (AB3 section 6.7 / 10a): logs the raw
/// technique, bank pointer (and whether its 160 B are zero), kernel, strength, flags, prepass
/// and a hash of the 272 B block once per caller return address. Stock continues unchanged.
///
/// # Safety
/// `params` is the stock `r9` (272 readable bytes) and `bank` the stock `r8` (null or 160
/// readable bytes) at the entry of `062A1300`, on the title thread that is about to call it.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_observe_blur_filters_pass(caller: u64, raw: u32, bank: *const u8, params: *const u8) {
    if params.is_null() {
        return;
    }
    // SAFETY: the caller contract supplies 272 readable bytes at r9 and 160 at a nonnull r8.
    let block = unsafe { std::slice::from_raw_parts(params, BlurParams::LEN) };
    let bank_zero = (!bank.is_null()).then(|| unsafe { std::slice::from_raw_parts(bank, 160) }.iter().all(|&b| b == 0));
    let mut p = BlurParams::zeroed();
    p.0.copy_from_slice(block);
    let hash = block.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    sv_core::startup_guard_log::observe_once("RecordBlurFiltersPass entry", caller, || {
        format!(
            "RecordBlurFiltersPass 062A1300 from {caller:#x}: raw {raw}, bank {bank:p} (160 B zero: {bank_zero:?}), \
             kernel {} strength {} flags {:#06x} first {} v {} pre {} kind {} block fnv64 {hash:016x}",
            p.kernel(),
            p.strength(),
            p.u16(0),
            p.first(),
            p.v(),
            p.pre(),
            p.entity_kind()
        )
    });
}

// ------------------------------------------------------------------ sites

/// The fixed blur rows of `03837D00` (AB3 section 5).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlurSite {
    Po10Pyramid,
    Po18Seq101,
    Po21Pyramid,
    Po22Seq142,
    Po23Seq156,
    Po24Seq160,
    Po24Seq161,
    Po24Seq162,
    Po24Seq163,
    Po25Pyramid,
    Po28Seq212,
    Po28Seq214,
}

impl BlurSite {
    pub fn po(self) -> &'static str {
        match self {
            Self::Po10Pyramid => "PO-10",
            Self::Po18Seq101 => "PO-18",
            Self::Po21Pyramid => "PO-21",
            Self::Po22Seq142 => "PO-22",
            Self::Po23Seq156 => "PO-23",
            Self::Po24Seq160 | Self::Po24Seq161 | Self::Po24Seq162 | Self::Po24Seq163 => "PO-24",
            Self::Po25Pyramid => "PO-25",
            Self::Po28Seq212 | Self::Po28Seq214 => "PO-28",
        }
    }
    pub fn seqs(self) -> &'static [u16] {
        match self {
            Self::Po10Pyramid => &[54, 55, 56, 57],
            Self::Po18Seq101 => &[101],
            Self::Po21Pyramid => &[130, 131],
            Self::Po22Seq142 => &[142],
            Self::Po23Seq156 => &[156],
            Self::Po24Seq160 => &[160],
            Self::Po24Seq161 => &[161],
            Self::Po24Seq162 => &[162],
            Self::Po24Seq163 => &[163],
            Self::Po25Pyramid => &[169, 170, 171],
            Self::Po28Seq212 => &[212],
            Self::Po28Seq214 => &[214],
        }
    }
    /// First stock call VA of the site.
    pub fn va(self) -> u32 {
        match self {
            Self::Po10Pyramid => 0x0384_072A,
            Self::Po18Seq101 => 0x0384_9056,
            Self::Po21Pyramid => 0x0384_CFB6,
            Self::Po22Seq142 => 0x0384_EAB6,
            Self::Po23Seq156 => 0x0385_14DE,
            Self::Po24Seq160 => 0x0385_26CB,
            Self::Po24Seq161 => 0x0385_272A,
            Self::Po24Seq162 => 0x0385_27A0,
            Self::Po24Seq163 => 0x0385_2807,
            Self::Po25Pyramid => 0x0385_2F11,
            Self::Po28Seq212 => 0x0385_8C7F,
            Self::Po28Seq214 => 0x0385_9A27,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Po10Pyramid => "PO-10 rows 54-57 blur pyramid",
            Self::Po18Seq101 => "PO-18 row 101 local-exposure blur",
            Self::Po21Pyramid => "PO-21 rows 130-131 blur pyramid",
            Self::Po22Seq142 => "PO-22 row 142 blur",
            Self::Po23Seq156 => "PO-23 row 156 sight blur loop",
            Self::Po24Seq160 => "PO-24 row 160 DownsampleCopy",
            Self::Po24Seq161 => "PO-24 row 161 radial loop",
            Self::Po24Seq162 => "PO-24 row 162 HdrCopy",
            Self::Po24Seq163 => "PO-24 row 163 TelescopicSight separable",
            Self::Po25Pyramid => "PO-25 rows 169-171 blur",
            Self::Po28Seq212 => "PO-28 row 212 zero-bank blur",
            Self::Po28Seq214 => "PO-28 row 214 zero-bank blur",
        }
    }
}

/// `SiteRecorder` adapter of one blur site.
struct BlurSiteRecorder(BlurSite);

impl SiteRecorder for BlurSiteRecorder {
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        blur_ops().record_site(self.0, ctx, frame, seq)
    }
}

/// The sites this recorder owns as row sites: PO-18 row 101 (first wired) and the two PO-28
/// zero-bank rows. PO-24 rows refuse by name through `record_site` but are not registered here:
/// the sight owner (W8) owns the rest of PO-24 and calls them from its own recorder. PO-10/21/
/// 22/23/25 follow their owners (W2/W5/W8) in wave 2.
pub(crate) const REGISTERED_SITES: [BlurSite; 3] = [BlurSite::Po18Seq101, BlurSite::Po28Seq212, BlurSite::Po28Seq214];

pub(crate) fn register_blur_sites() -> Result<()> {
    for site in REGISTERED_SITES {
        chain::register_site(site.po(), site.seqs(), Arc::new(BlurSiteRecorder(site)))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;

    fn elf() -> Option<Vec<u8>> {
        std::fs::read("D:/SkylineVice/_decomp/ps5-retail/eboot.elf").ok()
    }

    /// Bytes at an original-ELF VA through the program headers.
    fn at(elf: &[u8], va: u64, len: usize) -> Vec<u8> {
        let rd = |o: usize, n: usize| u64::from_le_bytes(elf[o..o + 8].try_into().unwrap()) & if n == 8 { u64::MAX } else { (1 << (8 * n)) - 1 };
        let phoff = rd(0x20, 8) as usize;
        let phentsize = rd(0x36, 2) as usize;
        let phnum = rd(0x38, 2) as usize;
        for i in 0..phnum {
            let h = phoff + i * phentsize;
            let (offset, vaddr, filesz) = (rd(h + 8, 8), rd(h + 16, 8), rd(h + 32, 8));
            if filesz != 0 && vaddr <= va && va + len as u64 <= vaddr + filesz {
                let start = (offset + va - vaddr) as usize;
                return elf[start..start + len].to_vec();
            }
        }
        panic!("VA {va:#x} not file-backed");
    }

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    }

    #[test]
    fn literals_match_the_original_elf() {
        let Some(elf) = elf() else { return };
        assert_eq!(floats(&at(&elf, 0x09AC_30D0, 16)), lit::VEC90);
        assert_eq!(floats(&at(&elf, 0x09C8_EF00, 32)), lit::E4);
        assert_eq!(floats(&at(&elf, 0x09C7_A2DC, 4)), [lit::ONE]);
        let ints = |b: Vec<u8>| b.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>();
        assert_eq!(ints(at(&elf, 0x09C9_21A0, 32)), lit::KERNEL_CAPS);
        assert_eq!(ints(at(&elf, 0x09DC_A888, 16)), lit::RAW_CAPS);
        assert_eq!(floats(&at(&elf, 0x09C7_DE58, 4)), [lit::MIP_SCALE]);
        assert_eq!(floats(&at(&elf, 0x09C7_DED0, 4)), [lit::MIP_SCALE_FIRST]);
        assert_eq!(floats(&at(&elf, 0x09C7_B784, 4)), [lit::HALF]);
        assert_eq!(floats(&at(&elf, 0x09C7_CE2C, 4)), [lit::LEVEL_KNEE]);
        assert_eq!(floats(&at(&elf, 0x09C7_B30C, 4)), [lit::LEVEL_LINEAR]);
        assert_eq!(floats(&at(&elf, 0x09C7_CBD0, 4)), [lit::LEVEL_LOG_BIAS]);
        assert_eq!(floats(&at(&elf, 0x09C7_E294, 4)), [lit::DEG_TO_RAD]);
        assert_eq!(floats(&at(&elf, 0x09C7_DBFC, 4)), [lit::FADE_RATE]);
        assert_eq!(floats(&at(&elf, 0x09C7_BC48, 4)), [lit::FADE_FLOOR]);
    }

    #[test]
    fn d0_block_matches_the_po18_stores() {
        let p = BlurParams::default_d0(1);
        let mut expected = [0u8; 0x110];
        let mut put = |o: usize, b: &[u8]| expected[o..o + b.len()].copy_from_slice(b);
        put(0x04, &1.0f32.to_le_bytes());
        put(0x10, &1u32.to_le_bytes());
        for (i, v) in [1.0f32, 0.0, 0.0, 1.0].iter().enumerate() {
            put(0x90 + 4 * i, &v.to_le_bytes());
        }
        put(0xBC, &1.0f32.to_le_bytes());
        for i in 0..4 {
            put(0xC0 + 4 * i, &1.0f32.to_le_bytes());
        }
        for (i, v) in [100.0f32, 3.8, 0.6, 0.5, 100.0, 2.4, 1.0, 1.0].iter().enumerate() {
            put(0xE4 + 4 * i, &v.to_le_bytes());
        }
        put(0x104, &0x3C23_D70Au32.to_le_bytes());
        assert_eq!(p.0, expected);
        assert_eq!((p.kernel(), p.strength(), p.first(), p.v(), p.pre(), p.mask(), p.entity_kind()), (1, 1.0, 0, 0, false, 0, 0));
        assert_eq!(BlurParams::default_d0(7).kernel(), 7);
        // The PO-18 call site bytes in the ELF: `mov dword [r14+0x10], 1` and `+0x104` immediate.
        if let Some(elf) = elf() {
            assert_eq!(at(&elf, 0x0384_9047, 8), [0x41, 0xC7, 0x46, 0x10, 0x01, 0, 0, 0]);
            assert_eq!(at(&elf, 0x0384_902F, 11), [0x41, 0xC7, 0x86, 0x04, 0x01, 0, 0, 0x0A, 0xD7, 0x23, 0x3C]);
        }
    }

    #[test]
    fn prepare_levels_truth_table() {
        let args = PrepareArgs { a3: 0x30, a4: 0x40, a5: 0x50, a6: 0x60, a7: 0x70 };
        for kind in 0..=6u32 {
            for null in [false, true] {
                let mut layer = BlurParams::default_d0(1);
                layer.set_u32(0xA4, kind);
                layer.set_u64(0xA8, 0xdead);
                layer.set_u64(0xB0, 0xbeef);
                let a = if null { PrepareArgs::default() } else { args };
                let out = prepare_levels(&[layer; 5], a)[2];
                let resolved = match kind {
                    2 => a.a3,
                    3 => a.a4,
                    4 => a.a5,
                    5 => a.a7,
                    _ => 0,
                };
                assert_eq!(out.mask(), resolved, "kind {kind}");
                assert_eq!(out.entity(), if kind == 4 { a.a6 } else { 0xbeef }, "kind {kind}");
                let zeroed = kind != 0 && resolved == 0;
                assert_eq!(out.strength(), if zeroed { 0.0 } else { 1.0 }, "kind {kind} null {null}");
            }
        }
    }

    #[test]
    fn po18_and_po22_sequences() {
        let p = BlurParams::default_d0(1);
        let plan = plan_raw(BlurRaw::General, &p, 1.0, None);
        assert_eq!(plan.sequence(), [Some(30), None, Some(31), None]);
        assert!(plan.draws().all(|d| d.family == 2 && d.depth_flag && d.taps && d.dest == BlurDest::D));
        let p22 = BlurParams::default_d0(7);
        let plan = plan_raw(BlurRaw::General, &p22, 1.0, None);
        assert_eq!(plan.sequence(), [Some(30), None, Some(31), None]);
        // Two/three calls: net identity of the tuple (an even number of P).
        assert_eq!(2 * plan.publications() % 2, 0);
    }

    #[test]
    fn raw_dispatch_table() {
        let with = |f: &dyn Fn(&mut BlurParams)| {
            let mut p = BlurParams::zeroed();
            f(&mut p);
            p
        };
        let seq = |raw, p: &BlurParams| plan_raw(raw, p, 1.0, None).sequence();
        // Directional: pre 9 + final 8 (mask) / 7 (v&1) / 1.
        assert_eq!(seq(BlurRaw::Directional, &with(&|p| p.set_u8(0x80, 1))), [Some(9), None, Some(1), None]);
        assert_eq!(seq(BlurRaw::Directional, &with(&|p| p.set_u8(0x40, 1))), [Some(7), None]);
        assert_eq!(seq(BlurRaw::Directional, &with(&|p| p.set_u64(0xA8, 1))), [Some(8), None]);
        // Radial: 2 + 9v raw (v = 1 -> config 11, PO-24).
        assert_eq!(seq(BlurRaw::Radial, &with(&|p| p.set_u8(0x40, 1))), [Some(11), None]);
        assert_eq!(seq(BlurRaw::Radial, &with(&|p| p.set_u8(0x80, 1))), [Some(10), None, Some(2), None]);
        assert_eq!(seq(BlurRaw::Circular, &BlurParams::zeroed()), [Some(3), None]);
        assert_eq!(seq(BlurRaw::Circular, &with(&|p| p.set_u64(0xA8, 1))), [Some(46), None]);
        assert_eq!(seq(BlurRaw::Sharpen, &BlurParams::zeroed()), [Some(47), None]);
        // General prepass: 14 with mask, else 12|v.
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u8(0x80, 1); p.set_u32(0x10, 3) })), [Some(12), None, Some(30)]);
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u8(0x80, 1); p.set_u8(0x40, 1); p.set_u32(0x10, 4) })), [Some(13), None, Some(33)]);
        // Separable masks and entity kind 4.
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u32(0x10, 1); p.set_u64(0xA8, 1) })), [Some(34), None, Some(35), None]);
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u32(0x10, 7); p.set_u64(0xA8, 1); p.set_u32(0xA4, 4) })), [Some(36), None, Some(37), None]);
        // Kernel 5 RGBA (v&1 == 0) is family 1 with the alternative blend.
        let rgba = plan_raw(BlurRaw::General, &with(&|p| p.set_u32(0x10, 5)), 1.0, None);
        assert_eq!(rgba.sequence(), [Some(38), None, Some(39), None]);
        assert!(rgba.draws().all(|d| d.family == 1 && d.alternate_blend));
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u32(0x10, 5); p.set_u8(0x40, 1) })), [Some(32), None, Some(33), None]);
        // Depth-aware kernels 2/8: H family 1, V family 2, depth flag false.
        let depth = plan_raw(BlurRaw::General, &with(&|p| p.set_u32(0x10, 8)), 1.0, None);
        assert_eq!(depth.sequence(), [Some(40), None, Some(41), None]);
        assert_eq!(depth.draws().map(|d| (d.family, d.depth_flag)).collect::<Vec<_>>(), [(1, false), (2, false)]);
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u32(0x10, 2); p.set_u64(0xA8, 1) })), [Some(42), None, Some(43), None]);
        assert_eq!(seq(BlurRaw::General, &with(&|p| { p.set_u32(0x10, 2); p.set_u64(0xA8, 1); p.set_u32(0xA4, 4) })), [Some(44), None, Some(45), None]);
        // Kernels 0/6 without an admitted bank draw nothing (PO-10 bank null, PO-28 zero bank).
        for kernel in [0, 6, 9] {
            assert!(plan_raw(BlurRaw::General, &with(&|p| p.set_u32(0x10, kernel)), 1.0, None).steps.is_empty());
            assert!(plan_raw(BlurRaw::General, &with(&|p| p.set_u32(0x10, kernel)), 1.0, Some(BankShape::default())).steps.is_empty());
        }
        // A prepass P stays when the pyramid is not admitted.
        assert_eq!(seq(BlurRaw::General, &with(&|p| p.set_u8(0x80, 1))), [Some(12), None]);
    }

    #[test]
    fn city173_fade_copies_before_two_levels_and_publishes_last() {
        let bank = Some(BankShape { colour_complete: true, mask_complete: false });
        let mut p = BlurParams::zeroed();
        p.set_u32(0x10, 6);
        p.set_u32(0x14, 1 << 8);
        let plan = plan_raw(BlurRaw::General, &p, 0.125, bank);
        assert!(plan.local_pyramid_supported());
        assert_eq!(plan.sequence(), [Some(5), Some(15), Some(15), Some(19), Some(19), None]);
        use BlurDest as D;
        use BlurSource as S;
        let routes: Vec<_> = plan.draws().map(|d| (d.source, d.dest, d.level_record)).collect();
        assert_eq!(routes, [
            (S::Tuple, D::D, None),
            (S::InitialWrapper, D::Level(0), Some(0)),
            (S::Level(0), D::Level(1), Some(1)),
            (S::Level(1), D::Level(0), Some(1)),
            (S::Level(0), D::D, Some(0)),
        ]);
        p.set_u8(0xe2, 1);
        assert!(!plan_raw(BlurRaw::General, &p, 0.125, bank).local_pyramid_supported());
    }

    #[test]
    fn pyramid_levels_and_configs() {
        let bank = Some(BankShape { colour_complete: true, mask_complete: false });
        let mut p = BlurParams::zeroed();
        p.set_u32(0x10, 6);
        // x = 1 -> log2(1) + 5 = 5 levels: analysis 0..4 (15), synthesis 5..1 (19), last into G?:A.
        let plan = plan_raw(BlurRaw::General, &p, 1.0, bank);
        assert_eq!(plan.pyramid, Some((0, 5)));
        assert_eq!(plan.sequence(), [Some(15), Some(15), Some(15), Some(15), Some(15), Some(19), Some(19), Some(19), Some(19), Some(19)]);
        let last = plan.draws().last().unwrap();
        assert_eq!((last.dest, last.depth_flag, last.family, last.source), (BlurDest::Wrapper, true, 0, BlurSource::Level(0)));
        // Kernel 0 uses the fast rows; E2 bit0 selects 18 on the first analysis level only.
        p.set_u32(0x10, 0);
        p.set_u8(0xE2, 1);
        assert_eq!(plan_raw(BlurRaw::General, &p, 0.0625, bank).sequence(), [Some(18), Some(26)]);
        // writeBack: copy 5+E2 first, P after synthesis, last synthesis into D.
        p.set_u32(0x14, 1 << 8);
        let plan = plan_raw(BlurRaw::General, &p, 0.0625, bank);
        assert_eq!(plan.sequence(), [Some(6), Some(18), Some(26), None]);
        assert_eq!(plan.draws().last().unwrap().dest, BlurDest::D);
        // Zero-loop: first >= end draws only the writeBack copy and its P.
        p.set_u8(0x02, 2);
        assert_eq!(plan_raw(BlurRaw::General, &p, 0.0625, bank).sequence(), [Some(6), None]);
        assert_eq!(pyramid_end(0.03), (0.48, 1));
        assert_eq!(pyramid_end(0.5).1, 4);
        assert_eq!(pyramid_end(f32::NAN).1, i32::MIN);
    }

    #[test]
    fn strength_and_taps() {
        let p = BlurParams::default_d0(1);
        assert_eq!(adjusted_strength(BlurRaw::General, &p, None).unwrap(), 1.0);
        assert_eq!(tap_count(tap_cap(BlurRaw::General, 1), 1.0), 29);
        assert_eq!(tap_count(tap_cap(BlurRaw::General, 7), 0.5), 49);
        assert_eq!(tap_count(tap_cap(BlurRaw::General, 6), 1.0), 0);
        assert_eq!(tap_count(tap_cap(BlurRaw::Radial, 0), 0.1), 9);
        assert_eq!(clamp_unit(-1.0), 0.0);
        assert_eq!(clamp_unit(3.0), 1.0);
        assert!(clamp_unit(f32::NAN).is_nan());
        // Raw 0 kernel 1 first&1: halved (062A1486).
        let mut q = p;
        q.set_u8(0x02, 1);
        assert_eq!(adjusted_strength(BlurRaw::General, &q, None).unwrap(), 0.5);
        // Mip scale needs the wrapper height and refuses without it.
        q.set_u16(0x00, 1);
        assert!(adjusted_strength(BlurRaw::General, &q, None).is_err());
        q.set_u8(0x02, 0);
        assert_eq!(adjusted_strength(BlurRaw::General, &q, Some(1080)).unwrap(), 1080.0 * lit::MIP_SCALE);
    }

    #[test]
    fn constants_record_of_the_po18_block() {
        let p = BlurParams::default_d0(1);
        let camera = BlurCamera { near: 0.5, far: 100.0, perspective: true, data_6f0: [2.0, 3.0], vector_550: [0.0; 4] };
        let source = BlurSourceFacts { width: 240, height: 135, mip: 0, sampled_alias: false };
        let r = constants_record(BlurRaw::General, &p, source, &camera).unwrap();
        let f = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        let u = |o: usize| u32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        assert_eq!((f(0x00), f(0x04)), (1.0 / 240.0, 1.0 / 135.0));
        assert_eq!(u(0x08), 29 / 4 + 1, "kernel 1 stores taps/4 + 1");
        assert_eq!((f(0x0C), f(0x10), f(0x14)), (29.0, 1.0, 1.0));
        assert_eq!((f(0x18), f(0x1C)), (1.0, -0.0));
        assert_eq!((f(0x20), f(0x24), f(0x28), u(0x2C)), (1.0, 0.0, 0.0, 0));
        assert_eq!((f(0x60), f(0x64)), (2.0, 3.0));
        assert_eq!(f(0x6C), -(100.0 / 99.5));
        assert_eq!((f(0x88), f(0x8C), f(0x90), f(0x94)), (1.0, 1.0, 0.0, 0.0));
        assert!(r[0x34..0x60].iter().all(|&b| b == 0) && r[0x70..0x88].iter().all(|&b| b == 0) && r[0x98..].iter().all(|&b| b == 0));
        // The raw-1..4 scalar branches are not transcribed.
        assert!(constants_record(BlurRaw::Radial, &p, source, &camera).is_err());
    }

    #[test]
    fn general_odd_first_halves_only_the_pyramid_scalar() {
        let camera = BlurCamera { near: 0.5, far: 100.0, perspective: true, data_6f0: [2.0, 3.0], vector_550: [0.0; 4] };
        let source = BlurSourceFacts { width: 240, height: 135, mip: 0, sampled_alias: false };
        for kernel in [0, 6, 1, 7] {
            let mut p = BlurParams::default_d0(kernel);
            p.set_u8(0x02, 2);
            p.set_f32(0x84, 5.0);
            let mut even = constants_record(BlurRaw::General, &p, source, &camera).unwrap();
            assert_eq!(even[0x30..0x34], 5.0f32.to_le_bytes());
            p.set_u8(0x02, 3);
            let odd = constants_record(BlurRaw::General, &p, source, &camera).unwrap();
            if matches!(kernel, 0 | 6) {
                even[0x30..0x34].copy_from_slice(&2.5f32.to_le_bytes());
                assert_eq!(odd, even);
            } else {
                assert_eq!(odd[0x30..0x34], 5.0f32.to_le_bytes());
                assert_eq!(odd[0x10..0x14], 0.5f32.to_le_bytes());
            }
            assert!(constants_record(BlurRaw::Radial, &p, source, &camera).is_err());
        }
    }

    #[test]
    fn general_accumulation_routes_unclamped_adjusted_strength() {
        let source = BlurSourceFacts { width: 240, height: 135, mip: 0, sampled_alias: false };
        for (kernel, weight) in [
            (0, 912.0), (1, 38.0), (2, 38.0), (3, 38.0), (4, 38.0), (5, 38.0),
            (6, 912.0), (7, 130.0), (8, 130.0), (9, 456.0),
        ] {
            let mut p = BlurParams::default_d0(kernel);
            p.set_strength(4.0);
            p.set_u8(0x02, 2);
            assert_eq!(general_accumulation(&p, source).unwrap(), (0.0, 0.0));
            p.set_u8(0x02, 3);
            p.set_u8(0x40, 2);
            assert_eq!(general_accumulation(&p, source).unwrap(), (weight, 0.0));
            p.set_u8(0x40, 3);
            let expected = if matches!(kernel, 2 | 8) { (weight, 0.0) } else { (0.0, weight) };
            assert_eq!(general_accumulation(&p, source).unwrap(), expected);
        }
        let mut scaled = BlurParams::default_d0(1);
        scaled.set_u8(0x00, 1);
        scaled.set_u8(0x02, 1);
        assert_eq!(general_accumulation(&scaled, source).unwrap(), (135.0 * lit::MIP_SCALE * 19.0, 0.0));
    }

    #[test]
    fn g25_fade() {
        let mut fade = BlurFade::default();
        // Mode 0 -> 1 restarts at the counter; t clamps at 0.15 then rises to 1.
        assert_eq!(fade.update(1, 100), lit::FADE_FLOOR);
        assert_eq!(fade.start, 100);
        assert_eq!(fade.update(1, 400), 1.0);
        // Mode back to 0 restarts and fades out as 1 - t.
        assert_eq!(fade.update(0, 1000), 1.0 - lit::FADE_FLOOR);
        assert_eq!(fade.update(0, 1300), 0.0);
        // A never-started fade keeps its cell.
        let mut idle = BlurFade { fade: 0.25, ..BlurFade::default() };
        assert_eq!(idle.update(0, 5), 0.25);
    }

    #[test]
    fn config_table_is_complete_and_distinct() {
        let mut configs: Vec<u8> = BLUR_CONFIGS.iter().map(|c| c.config).collect();
        configs.dedup();
        assert_eq!(configs.len(), 49);
        assert!(blur_config(4).is_none() && blur_config(51).is_none());
        assert_eq!(blur_config(30).unwrap().ps_key, 0x4b5f_c4b6_d27b_741c);
        assert_eq!(blur_config(31).unwrap().ps_key, 0x9d86_c6fe_9895_09db);
        let blocked: Vec<u8> = BLUR_CONFIGS.iter().filter(|c| !c.lowers).map(|c| c.config).collect();
        assert_eq!(blocked, [2, 7, 8, 11]);
        let mut hashes: Vec<u32> = BLUR_CONFIGS.iter().map(|c| c.technique_hash).collect();
        hashes.sort_unstable();
        hashes.dedup();
        assert_eq!(hashes.len(), 49);
    }

    #[test]
    fn sites_name_their_rows() {
        for site in REGISTERED_SITES {
            let def = &super::super::table::PASSES[super::super::table::pass_index(site.po()).unwrap()];
            for seq in site.seqs() {
                assert!(def.spans.iter().any(|&(a, b)| (a..=b).contains(seq)), "{site:?} row {seq}");
            }
        }
        assert_eq!(BlurSite::Po18Seq101.seqs(), [101]);
        assert_eq!(BlurSite::Po28Seq214.va(), 0x0385_9A27);
    }
}
