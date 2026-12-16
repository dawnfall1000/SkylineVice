//! AD1: shared native postfx raster primitives of the post chain `03837D00` and job 30.
//!
//! Three stock producers, each one 3-vertex raster draw into one colour target with no depth
//! (all addresses are original-ELF VAs; Hex-Rays `target/pseudoc/{01,06}`, bytes checked against
//! `_decomp/ps5-retail/eboot.elf`):
//!
//! 1. [`postfx_pass`]: `012DE6D0(a1 1392 B record, a2 96 B record, a3 destination, a4 input,
//!    a5 relative pass, a6 configuration record)` -> `012DE9B0` (fixed state: raster byte
//!    `[A91CCD4]`, colour word `[A91CCD6]`, depth word `[A91CCD8]`, blend constants 1.0, sample
//!    mask ~0, stencil reference 255) -> `012DE850` (`SelectRenderPhaseColorTargets(ctx,1,&a3,1)`
//!    when `a3 != 0`, no depth) -> `BuildMenuPostfxConstantsAndBindings 0197AF70` (96 B record at
//!    semantic `67716450`, the 1392 B record at `4EE7C63F`, both only when `[BF0E700] == 2`;
//!    `BindRenderConfigurationToContext(+C68, +C70, ctx, a6, selector [A91CCDA], variation a5)`)
//!    -> `ConsumeColdRetailImPositionRecipeAndAggregate 0197B3A0` (IM position recipe + the cold
//!    position stream, primitive 5, `RendererDrawAuto(ctx, 3, first 3)`). `012DE6D0` itself binds
//!    the input view `a4+0x28` at the postfx dictionary semantic `E2184FED` (only when
//!    `[BF0E700] == 2`) and `RetailDefaultBlackOpaque2dSlot` at `D5B8A0FD`, and stores
//!    `1.0 / (u16 a4+0x38, u16 a4+0x3A)` as `(x, y, 0, 0)` at `a2+0x40`. Effect `postfx`, technique
//!    `PostFx` (name hash `6E413D11`), pass = technique pass base + `a5` (the `r9d` variation of
//!    `0197A7F0`; `startup_config_bind.rs` row index `bextr(words[sel],15,9) + variation`).
//! 2. [`technique_fullscreen`]: `RecordPostFxTechniqueFullscreenDraw 0646CA00(a1, a2, a3, a4)`:
//!    colour state `StartupColorMaskAllStateId`, sample mask ~0, stencil reference 255 (raster and
//!    depth inherited from the caller), `a1+0x28` at `[BED1F18]` (`7E7EACCD`), `a2+0x28` at
//!    `[BED1F1A]` (`C26192EB`), the 32 B record `{a3[0..24], u64 0}` at `[BED1F08]` (`21248024`),
//!    destination `a4` (no depth), `Row180InternAltImBind([BED2168])`, effect `EntityMask`
//!    technique `PostFxMask` (`4337BFFE`, selector `[BED1F04]`) relative 0, primitive 4, no vertex
//!    recipe, `RendererDrawAuto(ctx, 3, 0)`.
//! 3. [`technique_rectangle`]: `RecordPostFxTechniqueRectangle 064A9C80(a1 destination, a2
//!    source)` and `RecordPostFxTechniqueRectangleB 06463960(a1 source, a2 destination, a3 colour
//!    state)`: effect `im` technique `blit_draw` (`AFFD2FC6`; selectors `[A91C11A]` / `[BED1F60]`)
//!    relative 0, source view at `[BF0BFA8]` / `[BED1F62]` (`212469A4`), 96 B record at
//!    `[BF0BFAA]` / `[BED1F64]` (`7E6FE9B6`), raster `StartupRasterPreset2StateId`, depth
//!    `ClearDisabledDepthStencilStateId`, colour `StartupColorMaskAllStateId` (A) or `a3` (B),
//!    `RetailImRectangleVertexRecipeOwner`, primitive 17 (rect list), three 24 B vertices.
//!
//! Every constant record is rebuilt here byte for byte from the stock stores (unit tests below);
//! bytes the stock code never stores (stack residue) are zero, never copied. Programs are joined
//! by effect name, technique name hash and relative pass against the live mount
//! ([`PostfxProgram::resolve`]), never by ordinal alone. Resources are bound by the semantic hash
//! the linked pass declares for each reflected descriptor; a reflected descriptor without a
//! supplied resource is a named refusal (all misses of a draw are reported together).
//! Recording goes through the shared `sv_prim::native_raster` service (as `temporal_blit.rs`),
//! appends an [`EventReceipt`] to the frame and reports a write of the selected output with
//! `PostFrame::note_output_write`.
#![allow(dead_code)] // Called by the wave-2 PO-20/26/27 and job-30 step-6 site recorders.

use super::compute::{
    Attested, BufferOrdered, ComputeDevice, Contents, ImageReadiness, ProgramIdentity, TemporalMount,
    view_comp,
};
use super::frame_contract::{
    AccessRange, AccessRole, ConstantPublication, EventReceipt, FrameKey, PostFrame, ResourceAccess,
    TargetRef,
};
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_native_pass_slots::{link_graphics_pass, semantic_class};
use crate::startup_sv_pixel_binding::{self as policy, binder};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::Arc;
use sv_frame::startup_regular_finish::{RegularPrimarySource, RegularPrimaryWrite};
use sv_prim::bind_tables::FrameRing;
use sv_prim::bind_tables::ring::RingSlice;
use sv_prim::native_raster::record::{self, ColorTarget, Load, Scope};
use sv_prim::native_raster::{
    self as raster, BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, DrawSpec, ImageUse,
    Lease, NativeBinding, NativeDraw, RasterPipeline,
};
use sv_prim::startup_reader_chokes::{ImageRole, Recording};
use sv_shader::{Comp, DescKind, ImageDim, ResourcePath};

// ---------------------------------------------------------------- stock literals (ELF)

/// `InitialAuxiliaryClearOne 09C7A2DC` (binary32 1.0).
const ONE: f32 = 1.0;
/// `xmmword_9AAAF20` low qword: `(-1.0, 1.0)` (`000080bf 0000803f`).
const ELF_9AAAF20: [f32; 2] = [-1.0, 1.0];
/// `xmmword_9ABD7E0` low qword: `(1.0, -1.0)` (`0000803f 000080bf`).
const ELF_9ABD7E0: [f32; 2] = [1.0, -1.0];
/// `xmmword_9AC0B70`: `(0, 0, -1, -1)`.
const ELF_9AC0B70: [f32; 4] = [0.0, 0.0, -1.0, -1.0];
/// `xmmword_9AABED0`: `(0, 1, 1, -1)`.
const ELF_9AABED0: [f32; 4] = [0.0, 1.0, 1.0, -1.0];
/// `xmmword_9AC16D0`: `(1, 1, 1, 0)` (the `064A9C80` record's `+0x20`).
const ELF_9AC16D0: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

/// `012DE9B0` broadcasts 1.0 into the context blend-constant register (`ctx+121C0`).
pub(crate) const POSTFX_BLEND_CONSTANTS: [f32; 4] = [ONE; 4];

/// Cells read by the primitives (original-ELF VAs; the PE image adds [`PE_SHIFT`]).
pub(crate) const PE_SHIFT: usize = 0x10000;
pub(crate) const CELL_POSTFX_RASTER_STATE: usize = 0x0A91_CCD4; // u8
pub(crate) const CELL_POSTFX_COLOR_STATE: usize = 0x0A91_CCD6; // u16
pub(crate) const CELL_POSTFX_DEPTH_STATE: usize = 0x0A91_CCD8; // u16
pub(crate) const CELL_POSTFX_SELECTOR: usize = 0x0A91_CCDA; // u8, `startup_row179_postfx` MAIN_SELECTOR
pub(crate) const CELL_POSTFX_PHASE: usize = 0x0BF0_E700; // u32, 2 = dictionaries published

/// Semantic hashes the primitives bind (FXDB `semantic-routes.tsv`, constructors `02992DC0`,
/// `029A0F70`, `012DE6D0`, `0197AF70`).
pub(crate) mod semantic {
    pub(crate) const POSTFX_INPUT: u32 = 0xE218_4FED;
    pub(crate) const POSTFX_BLACK: u32 = 0xD5B8_A0FD;
    pub(crate) const POSTFX_CONSTANTS: u32 = 0x6771_6450;
    pub(crate) const POSTFX_RECORD: u32 = 0x4EE7_C63F;
    pub(crate) const ENTITY_MASK_FIRST: u32 = 0x7E7E_ACCD;
    pub(crate) const ENTITY_MASK_SECOND: u32 = 0xC261_92EB;
    pub(crate) const ENTITY_MASK_CONSTANTS: u32 = 0x2124_8024;
    pub(crate) const IM_TEXTURE: u32 = 0x2124_69A4;
    pub(crate) const IM_CONSTANTS: u32 = 0x7E6F_E9B6;
    /// `BlurFilters` owner table (`03944BD0`, AB3 section 0): source `+0x1A6`, 160 B record `+0x1B2`.
    pub(crate) const BLUR_TAPS: u32 = 0xB211_E8EB;
    pub(crate) const BLUR_SOURCE: u32 = 0xCA91_60AC;
    pub(crate) const BLUR_CONSTANTS: u32 = 0x0C22_B4DD;
    pub(crate) const BLUR_LEVEL: u32 = 0x39C1_323B;
    pub(crate) const LUMINANCE_SOURCE: u32 = 0x3F59_FD49;
    pub(crate) const EXPOSURE: u32 = 0xDAAF_2AC8;
}

// ---------------------------------------------------------------- CPU records (bit-exact)

fn put_f32s(bytes: &mut [u8], at: usize, values: &[f32]) {
    for (i, v) in values.iter().enumerate() {
        bytes[at + 4 * i..at + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
}

/// The 96 B record `012DE6D0` + `0197AF70` leave in the caller's `a2`, from its prior bytes.
///
/// Stores, in stock order: `012DE6D0` `+0x40..0x50 = (1/w, 1/h, 0, 0)` (`vpmovzxwd`, `vcvtdq2ps`,
/// `vdivps 1.0`, `vmovq`); `0197AF70` `+0x00 = B - A`, `+0x08 = A`, `+0x10 = scale - offset`,
/// `+0x18 = offset` (`vsubps`, `vinsertf128`, `vunpcklpd`; A = `09AAAF20`, B = `09ABD7E0`),
/// `+0x20..0x30 = (1,1,1,1)`, `+0x58 = 1.0`. `offset`/`scale` are `012DE850`'s `a8`/`a9`
/// (`012DE6D0` passes null: `(0,0)` and `(1,1)`). `+0x30..0x40`, `+0x50..0x58` and `+0x5C..0x60`
/// keep the caller's bytes.
pub(crate) fn postfx_constants(
    caller: &[u8; 96],
    input_extent: [u16; 2],
    offset: Option<[f32; 2]>,
    scale: Option<[f32; 2]>,
) -> [u8; 96] {
    let mut out = *caller;
    let inverse = input_extent.map(|v| ONE / f32::from(v));
    put_f32s(&mut out, 0x40, &[inverse[0], inverse[1], 0.0, 0.0]);
    let offset = offset.unwrap_or([0.0, 0.0]);
    let scale = scale.unwrap_or([ONE, ONE]);
    let a = ELF_9AAAF20;
    let b = ELF_9ABD7E0;
    put_f32s(&mut out, 0x00, &[b[0] - a[0], b[1] - a[1]]);
    put_f32s(&mut out, 0x08, &a);
    put_f32s(&mut out, 0x10, &[scale[0] - offset[0], scale[1] - offset[1]]);
    put_f32s(&mut out, 0x18, &offset);
    put_f32s(&mut out, 0x20, &[ONE; 4]);
    put_f32s(&mut out, 0x58, &[ONE]);
    out
}

/// `0646CA00`: the 32 B record published at `[BED1F08]` = `{a3[0..16], a3[16..24], u64 0}`
/// (`vmovups [rbp-60h]`, `[rbp-50h] = [r14+10h]`, `[rbp-48h] = 0`).
pub(crate) fn fullscreen_constants(a3: &[u8; 24]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[..24].copy_from_slice(a3);
    out
}

/// Which stock rectangle recorder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RectangleVariant {
    /// `064A9C80(a1 destination, a2 source)`: colour state `StartupColorMaskAllStateId`.
    A,
    /// `06463960(a1 source, a2 destination, a3)`: colour state = the caller's `a3`.
    B { color_state: u16 },
}

/// The 96 B record of the rectangle recorders. `064A9C80`: `ymm 0` at `rbp-90h`/`rbp-60h`, then
/// `xmmword_9AC16D0` at `rbp-70h` (`+0x20`). `06463960`: `ymm 0` at `r15`/`r15+30h`, then
/// `(1,1,1,1)` at `r15+20h`. Bytes `+0x50..0x60` (`rbp-40h..-30h`) are never stored by either
/// (stack residue under the stack guard): zero here.
pub(crate) fn rectangle_constants(variant: RectangleVariant) -> [u8; 96] {
    let mut out = [0u8; 96];
    match variant {
        RectangleVariant::A => put_f32s(&mut out, 0x20, &ELF_9AC16D0),
        RectangleVariant::B { .. } => put_f32s(&mut out, 0x20, &[ONE; 4]),
    }
    out
}

/// The three 24 B rect-list vertices both rectangle recorders write (`float2 position`,
/// `u32 0`, `u32 0xFFFFFFFF`, `float2 uv`): TL `(-1,1)/(0,0)`, BL `(-1,-1)/(0,1)`,
/// BR `(1,-1)/(1,1)`.
pub(crate) fn rectangle_stock_vertices() -> [u8; 72] {
    let mut out = [0u8; 72];
    let q = |v: &[f32; 4], hi: bool| if hi { [v[2], v[3]] } else { [v[0], v[1]] };
    let rows: [([f32; 2], [f32; 2]); 3] = [
        (ELF_9AAAF20, q(&ELF_9AC0B70, false)),
        (q(&ELF_9AC0B70, true), q(&ELF_9AABED0, false)),
        (q(&ELF_9AABED0, true), [ONE, ONE]),
    ];
    for (i, (position, uv)) in rows.iter().enumerate() {
        let at = 24 * i;
        put_f32s(&mut out, at, position);
        out[at + 8..at + 16].copy_from_slice(&0xFFFF_FFFF_0000_0000u64.to_le_bytes());
        put_f32s(&mut out, at + 16, uv);
    }
    out
}

/// The rect list lowered to an ordinary 4-vertex strip `BL, BR, TL, TR` (the order
/// `startup_composition.rs` uses for the same TL/BL/BR primitive 0x11), with the corner the
/// hardware derives (`TR = TL + BR - BL` for position and uv; z and colour equal).
pub(crate) fn rectangle_strip_vertices() -> [u8; 96] {
    let stock = rectangle_stock_vertices();
    let vertex = |i: usize| -> [u8; 24] { stock[24 * i..24 * i + 24].try_into().expect("24 bytes") };
    let (tl, bl, br) = (vertex(0), vertex(1), vertex(2));
    let f = |v: &[u8; 24], at: usize| f32::from_le_bytes(v[at..at + 4].try_into().expect("four bytes"));
    let mut tr = tl;
    for at in [0, 4, 16, 20] {
        tr[at..at + 4].copy_from_slice(&(f(&tl, at) + f(&br, at) - f(&bl, at)).to_le_bytes());
    }
    let mut out = [0u8; 96];
    for (i, v) in [bl, br, tl, tr].iter().enumerate() {
        out[24 * i..24 * i + 24].copy_from_slice(v);
    }
    out
}

/// Authored rectangle declaration `RetailImRectangleVertexRecipeOwner`
/// (`[0x300, 0x60018E06, 0x70020807]`: position float3 @0, colour 8888 @12, uv float2 @16).
const RECTANGLE_ELEMENTS: [sv_shader::fetch::DeclarationElement; 3] = [
    sv_shader::fetch::DeclarationElement { semantic: 0, engine_format: 0x06, offset: 0, stream: 0 },
    sv_shader::fetch::DeclarationElement { semantic: 24, engine_format: 0x1c, offset: 12, stream: 0 },
    sv_shader::fetch::DeclarationElement { semantic: 28, engine_format: 0x10, offset: 16, stream: 0 },
];
const RECTANGLE_STRIDE: u32 = 24;
/// `IM_POSITION_RECIPE` `[0x800]`: position float2 @0 of the 8 B cold position stream.
const POSITION_ELEMENTS: [sv_shader::fetch::DeclarationElement; 1] =
    [sv_shader::fetch::DeclarationElement { semantic: 0, engine_format: 0x10, offset: 0, stream: 0 }];

// ---------------------------------------------------------------- programs

/// A program one of the primitives selects.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub(crate) enum PostfxProgram {
    /// `postfx` / `PostFx` (`6E413D11`), relative pass = `012DE6D0` `a5`.
    Postfx { relative: u8 },
    /// `EntityMask` / `PostFxMask` (`4337BFFE`), relative 0.
    EntityMaskPostFxMask,
    /// `im` / `blit_draw` (`AFFD2FC6`), relative 0.
    ImBlitDraw,
    /// `Mosaic` technique `4BC4D82B` (`InitMosaicEffect 02993590` selector `[BF0EFE8]`), relative =
    /// `RecordMosaicPass 062B0FD0` variation `a1+4 != 0` (`rec_postfx_ops`).
    Mosaic { variation: u8 },
    /// `TurbulentDisplace` technique by name hash (`SELECTORS` of `startup_turbulent_displace`,
    /// selector bytes `[CD28248 + i]`), relative 0 (`ResolveRetailTechniquePassAndRecipe(.., 0)`).
    TurbulentDisplace { technique: u32 },
    /// `FreezeFrame` technique `D8E03D79` (`InitFreezeFrameEffect 02522C60` selector `+0x121`),
    /// relative 0 (`062A8B60` variation 0).
    FreezeFrameOverlay,
    /// `BlurFilters` technique by constructor hash (`rec_blur::BLUR_CONFIGS`), relative 0
    /// (`DrawBlurFiltersQuad 062A0980`, AB3 section 1).
    BlurFilters { technique: u32 },
    /// `03848DE9` selects `ComputeBilateralGridBaseLogLuminance`, relative 0.
    LocalExposure,
}

impl PostfxProgram {
    pub(crate) fn effect(self) -> &'static str {
        match self {
            Self::Postfx { .. } => "postfx",
            Self::EntityMaskPostFxMask => "EntityMask",
            Self::ImBlitDraw => "im",
            Self::Mosaic { .. } => "Mosaic",
            Self::TurbulentDisplace { .. } => "TurbulentDisplace",
            Self::FreezeFrameOverlay => "FreezeFrame",
            Self::BlurFilters { .. } => "BlurFilters",
            Self::LocalExposure => "LocalExposure",
        }
    }
    pub(crate) fn technique_hash(self) -> u32 {
        match self {
            Self::Postfx { .. } => 0x6E41_3D11,
            Self::EntityMaskPostFxMask => 0x4337_BFFE,
            Self::ImBlitDraw => 0xAFFD_2FC6,
            Self::Mosaic { .. } => 0x4BC4_D82B,
            Self::TurbulentDisplace { technique } => technique,
            Self::FreezeFrameOverlay => 0xD8E0_3D79,
            Self::BlurFilters { technique } => technique,
            Self::LocalExposure => 0x9C7F_5BB2,
        }
    }
    pub(crate) fn relative(self) -> usize {
        match self {
            Self::Postfx { relative } => usize::from(relative),
            Self::Mosaic { variation } => usize::from(variation),
            Self::EntityMaskPostFxMask
            | Self::ImBlitDraw
            | Self::TurbulentDisplace { .. }
            | Self::FreezeFrameOverlay
            | Self::LocalExposure
            | Self::BlurFilters { .. } => 0,
        }
    }

    /// The mounted technique (by name hash, unique) and its relative pass.
    pub(crate) fn resolve(self, readiness: &EffectReadiness) -> Result<ResolvedProgram> {
        let name = self.effect();
        let effect = readiness
            .effect(name)
            .with_context(|| format!("SelectedShaderUnavailable: effect {name} is not mounted"))?;
        let bytes = readiness.catalog().bytes();
        let mut matches = effect
            .techniques
            .iter()
            .filter(|t| bytes.get(t.name.clone()).is_some_and(|n| name_hash(n) == self.technique_hash()));
        let technique = matches.next().with_context(|| {
            format!("SelectedShaderUnavailable: {name} has no technique with hash {:08X}", self.technique_hash())
        })?;
        ensure!(
            matches.next().is_none(),
            "SelectedShaderUnavailable: {name} technique hash {:08X} is ambiguous",
            self.technique_hash()
        );
        let pass = effect.pass(technique.ordinal, self.relative()).with_context(|| {
            format!(
                "SelectedShaderUnavailable: {name} technique {:08X} has no relative pass {} ({} passes)",
                self.technique_hash(),
                self.relative(),
                technique.passes.len()
            )
        })?;
        ensure!(
            pass.ordinal == technique.passes.start + self.relative(),
            "{name}: pass ordinal {} is not technique base {} + relative {}",
            pass.ordinal,
            technique.passes.start,
            self.relative()
        );
        let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else {
            bail!(
                "SelectedShaderUnavailable: {name} technique {:08X} relative {} is not a mounted VS/PS pass",
                self.technique_hash(),
                self.relative()
            );
        };
        Ok(ResolvedProgram {
            program: self,
            technique_ordinal: technique.ordinal,
            absolute_pass: pass.ordinal,
            vertex: *vertex,
            pixel: *pixel,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ResolvedProgram {
    pub program: PostfxProgram,
    pub technique_ordinal: usize,
    pub absolute_pass: usize,
    pub vertex: StageId,
    pub pixel: StageId,
}

impl ResolvedProgram {
    fn identity(&self) -> ProgramIdentity {
        ProgramIdentity {
            effect: self.program.effect(),
            technique_ordinal: self.technique_ordinal,
            technique_hash: self.program.technique_hash(),
            relative_pass: self.program.relative(),
            absolute_pass: self.absolute_pass,
            stage: self.pixel,
            workgroup: [0; 3],
        }
    }
}

// ---------------------------------------------------------------- inputs and state

/// A sampled image bound at the descriptor whose linked semantic is `hash`.
#[derive(Clone)]
pub(crate) struct SemanticImage {
    pub hash: u32,
    pub target: TargetRef,
}

/// A storage buffer bound at the descriptor whose linked semantic is `hash` (a texture-class
/// buffer slot such as `TurbulentDisplace`'s lookup table `A19D39F7`).
#[derive(Clone)]
pub(crate) struct SemanticBuffer {
    pub hash: u32,
    pub buffer: super::frame_contract::BufferRef,
}

/// The cold IM position stream (`StartupImPredecessorColdAggregate`, native owner
/// `post/startup_im_resources.rs` `ImPositionStream`). Immutable, host-written and complete before
/// any recording; `lease` retains its `ImStartupResources` owner.
#[derive(Clone)]
pub(crate) struct PositionStream {
    pub buffer: vk::Buffer,
    pub offset: vk::DeviceSize,
    pub size: vk::DeviceSize,
    pub count: u32,
    pub stride: u32,
    pub format: vk::Format,
    pub lease: Lease,
}

/// Fixed-function state ids the stock primitive selects (context `+1221C` raster byte,
/// `+1221E` depth word, `+12228` colour word).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StockStateIds {
    pub raster: u8,
    pub depth: u16,
    pub color: u16,
}

impl StockStateIds {
    /// `012DE9B0`: `[A91CCD4]`, `[A91CCD8]`, `[A91CCD6]`.
    /// # Safety
    /// `image` is the live mapped title image.
    pub(crate) unsafe fn postfx_pass(image: usize) -> Self {
        unsafe {
            Self {
                raster: read(image, CELL_POSTFX_RASTER_STATE),
                depth: read(image, CELL_POSTFX_DEPTH_STATE),
                color: read(image, CELL_POSTFX_COLOR_STATE),
            }
        }
    }
    /// `064A9C80` / `06463960`: `StartupRasterPreset2StateId`, `ClearDisabledDepthStencilStateId`,
    /// colour `StartupColorMaskAllStateId` (A) or the caller's `a3` (B).
    /// # Safety
    /// `image` is the live mapped title image.
    pub(crate) unsafe fn rectangle(image: usize, variant: RectangleVariant) -> Self {
        unsafe {
            Self {
                raster: read(image, sv_core::sym!("StartupRasterPreset2StateId")),
                depth: read(image, sv_core::sym!("ClearDisabledDepthStencilStateId")),
                color: match variant {
                    RectangleVariant::A => read(image, sv_core::sym!("StartupColorMaskAllStateId")),
                    RectangleVariant::B { color_state } => color_state,
                },
            }
        }
    }
    /// `0646CA00`: colour `StartupColorMaskAllStateId`; raster and depth are the caller's
    /// current context state (not set by the primitive).
    /// # Safety
    /// `image` is the live mapped title image.
    pub(crate) unsafe fn fullscreen(image: usize, inherited_raster: u8, inherited_depth: u16) -> Self {
        unsafe {
            Self {
                raster: inherited_raster,
                depth: inherited_depth,
                color: read(image, sv_core::sym!("StartupColorMaskAllStateId")),
            }
        }
    }
}

unsafe fn read<T: Copy>(image: usize, elf: usize) -> T {
    // SAFETY: caller contract (live mapped title image, fixed .data/.bss cell).
    unsafe { ((image + PE_SHIFT + elf) as *const T).read_unaligned() }
}

/// Effective fixed state of one draw, resolved from the stock ids through the live state
/// registry. A variation row of the bound render configuration (`+C70` row flags `+0x0A` bits
/// 0..2, restored after the draw at `0197B1xx`) that overrides raster/depth/colour must be
/// applied by the caller as `ids` before resolution.
#[derive(Clone, Copy)]
pub(crate) struct RasterStateFacts {
    pub ids: StockStateIds,
    pub blend: vk::PipelineColorBlendAttachmentState,
    pub blend_constants: [f32; 4],
    pub raster: raster::Raster,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
}

impl RasterStateFacts {
    /// Resolves `ids` with the same refusals as the MV-15 im owner (`im_records.rs`): FILL, no
    /// depth bias/clamp/conservative raster, no dual source or unmodelled colour head. The stock
    /// primitives select no depth target, so the depth state has nothing to test or write; it is
    /// resolved (an unknown id refuses) and otherwise unused. Viewport and scissor cover the whole
    /// destination (`SelectRenderPhaseColorTargets(.., viewport 1)`); the viewport is flipped
    /// (negative height) for the retail positive-up clip space, as `startup_composition.rs`.
    /// # Safety
    /// `image` is the live mapped title image and the ids are the effective ids of this draw.
    /// `blend_constants`: `Some` where the primitive sets them (`012DE9B0`: `(1,1,1,1)` at
    /// `ctx+121C0`, [`POSTFX_BLEND_CONSTANTS`]); `None` refuses a blend that reads them.
    pub(crate) unsafe fn resolve(
        image: usize,
        ids: StockStateIds,
        blend_constants: Option<[f32; 4]>,
        destination: &TargetRef,
    ) -> Result<Self> {
        use crate::startup_state_registry as state;
        // SAFETY: the caller's live title image; each lookup checks its interner.
        let (color, raster_state, depth) = unsafe {
            (
                state::color_state(image, ids.color.into())?,
                state::raster_state(image, ids.raster.into())?,
                state::depth_state(image, ids.depth.into())?,
            )
        };
        let color = color.with_context(|| format!("postfx: no colour state {}", ids.color))?;
        let raster_state = raster_state.with_context(|| format!("postfx: no raster state {}", ids.raster))?;
        depth.with_context(|| format!("postfx: no depth state {}", ids.depth))?;
        ensure!(
            raster_state.polygon_mode == vk::PolygonMode::FILL
                && !raster_state.bias_enabled()
                && !raster_state.depth_clamp
                && !raster_state.conservative
                && !raster_state.overestimate
                && raster_state.opaque_flags == 0,
            "postfx raster state {} needs state the native pipeline does not carry: {raster_state:?}",
            ids.raster
        );
        ensure!(
            color.opaque_head == 0 && !color.dual_source,
            "postfx colour state {}: unsupported flags {color:?}",
            ids.color
        );
        let blend = color.attachment(0);
        use vk::BlendFactor as F;
        let constant = |f: F| matches!(f, F::CONSTANT_COLOR | F::ONE_MINUS_CONSTANT_COLOR | F::CONSTANT_ALPHA | F::ONE_MINUS_CONSTANT_ALPHA);
        let reads_constants = blend.blend_enable != vk::FALSE
            && [blend.src_color_blend_factor, blend.dst_color_blend_factor, blend.src_alpha_blend_factor, blend.dst_alpha_blend_factor]
                .into_iter()
                .any(constant);
        ensure!(
            !reads_constants || blend_constants.is_some(),
            "postfx colour state {}: blend {blend:?} reads the context blend constants this primitive does not set",
            ids.color
        );
        let blend_constants = blend_constants.unwrap_or([0.0; 4]);
        let f = destination.facts.fact();
        let (w, h) = (f.extent.width, f.extent.height);
        Ok(Self {
            ids,
            blend,
            blend_constants,
            raster: raster::Raster { cull: raster_state.cull_mode, front_face: raster_state.front_face, depth_bias: None },
            viewport: vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 },
            scissor: vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent: vk::Extent2D { width: w, height: h } },
        })
    }

    /// The draw overwrites every texel of the destination: no blending, RGBA write mask and a
    /// full-extent scissor (the 3-vertex primitives cover the viewport).
    fn overwrites(&self, destination: &TargetRef) -> bool {
        let f = destination.facts.fact();
        self.blend.blend_enable == vk::FALSE
            && self.blend.color_write_mask == vk::ColorComponentFlags::RGBA
            && self.scissor.offset == vk::Offset2D { x: 0, y: 0 }
            && self.scissor.extent == vk::Extent2D { width: f.extent.width, height: f.extent.height }
    }
}

// ---------------------------------------------------------------- calls

/// `012DE6D0` with its arguments (the caller's records are copied in; `a2` comes back in
/// [`PreparedPostfx::caller_constants`]).
pub(crate) struct PostfxPassCall<'a> {
    /// Stock call VA (`02DA75E3`, `02DA766E`, `03853463`, `038563E1`, `0385681B`, `038568E4`, ...).
    pub site: u32,
    /// `a5`: relative pass of technique `PostFx`.
    pub relative: u8,
    /// `[BF0E700]`: the postfx dictionaries are published only at 2. Otherwise stock binds
    /// neither the input nor the records and draws with whatever the context held.
    pub phase: u32,
    /// `a1`: the 1392 B record (published at `4EE7C63F` when the pass reflects it).
    pub record: &'a [u8; 1392],
    /// `a2` before the call.
    pub constants: &'a [u8; 96],
    /// `a3`. A null `a3` keeps the context's current colour target: pass that target.
    pub destination: &'a TargetRef,
    /// `a4`: the input record; its view is bound at `E2184FED`, `1/extent` from `+0x38`.
    pub input: &'a TargetRef,
    /// `RetailDefaultBlackOpaque2dSlot`, bound at `D5B8A0FD`.
    pub black: &'a TargetRef,
    /// Semantics the selected pass reflects that `012DE6D0` does not bind (the caller's current
    /// bindings, e.g. `EA2C7FD4`, `931A7547`, `12A7C75B`).
    pub inherited: &'a [SemanticImage],
    pub position: &'a PositionStream,
}

/// `0646CA00` with its arguments.
pub(crate) struct TechniqueFullscreenCall<'a> {
    pub site: u32,
    /// `a1` (null binds a null view: a reflected null input refuses).
    pub first: Option<&'a TargetRef>,
    /// `a2`.
    pub second: Option<&'a TargetRef>,
    /// `a3`: the caller's 24 B record.
    pub record: &'a [u8; 24],
    /// `a4`.
    pub destination: &'a TargetRef,
    pub inherited: &'a [SemanticImage],
}

/// `064A9C80` / `06463960` with their arguments.
pub(crate) struct TechniqueRectangleCall<'a> {
    pub site: u32,
    pub variant: RectangleVariant,
    pub source: &'a TargetRef,
    pub destination: &'a TargetRef,
}

/// Shared prepare context: the live mount, device and per-frame services.
pub(crate) struct PrepareEnv<'a> {
    pub readiness: &'a Arc<EffectReadiness>,
    pub mount: &'a TemporalMount,
    pub frame: FrameKey,
    pub image_key: usize,
    pub device: &'a ComputeDevice,
    pub ring: &'a mut FrameRing,
    /// `0299ADE0(hash, class)` of the live title (`engine_semantic_id`).
    pub semantic: &'a mut dyn FnMut(u8, u32) -> u16,
    /// Producer-owned scalar user dwords the shared binder asks for (none expected here).
    pub scalar: &'a dyn Fn(vk::ShaderStageFlags, u16) -> Option<u32>,
}

/// `012DE6D0`: one postfx fullscreen draw.
/// # Safety
/// As [`PreparedPostfx`]: the env is the current live mount/device/frame, the state facts are
/// this draw's effective state.
pub(crate) unsafe fn postfx_pass(
    call: PostfxPassCall<'_>,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<PreparedPostfx> {
    ensure!(
        call.phase == 2,
        "MissingPublication: postfx dictionaries not published ([BF0E700] = {}); stock 012DE6D0 at {:08X} would draw \
         relative {} with the context's stale input and constants",
        call.phase,
        call.site,
        call.relative
    );
    let f = call.input.facts.fact();
    let extent = [u16::try_from(f.extent.width)?, u16::try_from(f.extent.height)?];
    let constants = postfx_constants(call.constants, extent, None, None);
    let mut images = vec![
        SemanticImage { hash: semantic::POSTFX_INPUT, target: call.input.clone() },
        SemanticImage { hash: semantic::POSTFX_BLACK, target: call.black.clone() },
    ];
    images.extend(call.inherited.iter().cloned());
    let records = vec![
        (semantic::POSTFX_CONSTANTS, constants.to_vec()),
        (semantic::POSTFX_RECORD, call.record.to_vec()),
    ];
    let vertex = Vertex::Position(call.position.clone());
    let request = Request {
        site: call.site,
        program: PostfxProgram::Postfx { relative: call.relative },
        images,
        buffers: Vec::new(),
        records,
        vertex,
        destination: call.destination.clone(),
        state,
    };
    let mut prepared = unsafe { prepare(request, env) }?;
    prepared.caller_constants = Some(constants);
    Ok(prepared)
}

/// `0646CA00`: one EntityMask `PostFxMask` fullscreen draw.
/// # Safety
/// As [`postfx_pass`].
pub(crate) unsafe fn technique_fullscreen(
    call: TechniqueFullscreenCall<'_>,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<PreparedPostfx> {
    let mut images: Vec<SemanticImage> = [
        (semantic::ENTITY_MASK_FIRST, call.first),
        (semantic::ENTITY_MASK_SECOND, call.second),
    ]
    .into_iter()
    .filter_map(|(hash, target)| target.map(|t| SemanticImage { hash, target: t.clone() }))
    .collect();
    images.extend(call.inherited.iter().cloned());
    let request = Request {
        site: call.site,
        program: PostfxProgram::EntityMaskPostFxMask,
        images,
        buffers: Vec::new(),
        records: vec![(semantic::ENTITY_MASK_CONSTANTS, fullscreen_constants(call.record).to_vec())],
        vertex: Vertex::None,
        destination: call.destination.clone(),
        state,
    };
    unsafe { prepare(request, env) }
}

/// `064A9C80` / `06463960`: one im `blit_draw` rectangle.
/// # Safety
/// As [`postfx_pass`].
pub(crate) unsafe fn technique_rectangle(
    call: TechniqueRectangleCall<'_>,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<PreparedPostfx> {
    let request = Request {
        site: call.site,
        program: PostfxProgram::ImBlitDraw,
        images: vec![SemanticImage { hash: semantic::IM_TEXTURE, target: call.source.clone() }],
        buffers: Vec::new(),
        records: vec![(semantic::IM_CONSTANTS, rectangle_constants(call.variant).to_vec())],
        vertex: Vertex::Rectangle,
        destination: call.destination.clone(),
        state,
    };
    unsafe { prepare(request, env) }
}

/// `DrawBlurFiltersQuad 062A0980` uses the source view at `CA9160AC` and draws three
/// vertices into `destination`. Configs 5/48 sample only the source. Configs 15/19/25/26
/// consume the level record in place of the ordinary 160-byte blur constants.
pub(crate) struct BlurDrawCall<'a> {
    pub site: u32,
    pub taps: Option<super::frame_contract::BufferRef>,
    /// Constructor technique hash of the configuration (`BlurConfig::technique_hash`).
    pub technique: u32,
    /// The sampled view (`sample(G) ?: C ?: sample(A)`).
    pub source: &'a TargetRef,
    pub constants: &'a [u8; 160],
    pub level: Option<&'a [u8; 64]>,
    pub destination: &'a TargetRef,
}

fn blur_request(call: BlurDrawCall<'_>, state: RasterStateFacts) -> Result<Request> {
    ensure!(
        call.taps.is_none() || matches!(call.technique, 0xA921_ABA6 | 0x26B4_8B00),
        "BlurFilters technique {:08X} cannot consume taps", call.technique
    );
    let pyramid = matches!(call.technique, 0x8208_0DED | 0x411B_93C3 | 0x6BB2_8242 | 0x198D_A8A0);
    ensure!(pyramid || call.level.is_none(), "BlurFilters technique {:08X} cannot consume a level record", call.technique);
    let records = if pyramid {
        // 062A324A/360A publish owner+1B4. PS47/48 read only this record and CA9160AC.
        let level = call.level.context("MissingPublication: BlurFilters pyramid level 39C1323B")?;
        vec![(semantic::BLUR_LEVEL, level.to_vec())]
    } else if matches!(call.technique, 0x63A8_8A97 | 0xCECA_A54F) {
        // PassthroughCopy (5, PS32) and DownsampleCopy (48, PS70) read only CA9160AC.
        Vec::new()
    } else {
        vec![(semantic::BLUR_CONSTANTS, call.constants.to_vec())]
    };
    Ok(Request {
        site: call.site,
        program: PostfxProgram::BlurFilters { technique: call.technique },
        images: vec![SemanticImage { hash: semantic::BLUR_SOURCE, target: call.source.clone() }],
        buffers: call.taps.into_iter().map(|buffer| SemanticBuffer { hash: semantic::BLUR_TAPS, buffer }).collect(),
        records,
        vertex: Vertex::None,
        destination: call.destination.clone(),
        state,
    })
}

/// `062A0980`: one BlurFilters draw on the shared raster core.
/// # Safety
/// As [`postfx_pass`].
pub(crate) unsafe fn blur_draw(call: BlurDrawCall<'_>, state: RasterStateFacts, env: PrepareEnv<'_>) -> Result<PreparedPostfx> {
    let request = blur_request(call, state)?;
    unsafe { prepare(request, env) }
}

/// `03848DE9` draws a fullscreen triangle with the mounted LocalExposure
/// VS523/PS608 pair. Exposure is a read-only buffer from the luminance owner.
/// # Safety
/// As [`postfx_pass`].
pub(super) unsafe fn luminance(
    source: &TargetRef,
    black: &TargetRef,
    exposure: super::frame_contract::BufferRef,
    destination: &TargetRef,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<PreparedPostfx> {
    let request = Request {
        site: 0x0384_8DE9,
        program: PostfxProgram::LocalExposure,
        images: vec![
            SemanticImage { hash: semantic::LUMINANCE_SOURCE, target: source.clone() },
            SemanticImage { hash: semantic::POSTFX_BLACK, target: black.clone() },
        ],
        buffers: vec![SemanticBuffer { hash: semantic::EXPOSURE, buffer: exposure }],
        records: Vec::new(),
        vertex: Vertex::None,
        destination: destination.clone(),
        state,
    };
    unsafe { prepare(request, env) }
}

// ---------------------------------------------------------------- shared raster core

pub(super) enum Vertex {
    /// No vertex input (`ctx+121D0 = 0`), `DrawAuto(3, 0)`.
    None,
    /// The cold IM position stream, `DrawAuto(3, first 3)`.
    Position(PositionStream),
    /// The rect list, uploaded as a 4-vertex strip.
    Rectangle,
}

pub(super) struct Request {
    pub site: u32,
    pub program: PostfxProgram,
    pub images: Vec<SemanticImage>,
    /// Storage buffers bound by semantic (read-only in the raster pass).
    pub buffers: Vec<SemanticBuffer>,
    /// `(semantic hash, bytes)` of every record the stock primitive publishes.
    pub records: Vec<(u32, Vec<u8>)>,
    pub vertex: Vertex,
    pub destination: TargetRef,
    pub state: RasterStateFacts,
}

/// One uploaded constant record (fixed stock sizes).
#[derive(Clone)]
enum Published {
    B16(ConstantPublication<16>),
    B32(ConstantPublication<32>),
    B80(ConstantPublication<80>),
    B96(ConstantPublication<96>),
    B160(ConstantPublication<160>),
    B1392(ConstantPublication<1392>),
}

impl Published {
    fn upload(bytes: &[u8], ring: &mut FrameRing) -> Result<Self> {
        Ok(match bytes.len() {
            16 => Self::B16(ConstantPublication::upload(bytes.try_into()?, ring)?),
            32 => Self::B32(ConstantPublication::upload(bytes.try_into()?, ring)?),
            80 => Self::B80(ConstantPublication::upload(bytes.try_into()?, ring)?),
            96 => Self::B96(ConstantPublication::upload(bytes.try_into()?, ring)?),
            160 => Self::B160(ConstantPublication::upload(bytes.try_into()?, ring)?),
            1392 => Self::B1392(ConstantPublication::upload(bytes.try_into()?, ring)?),
            n => bail!("postfx: no constant publication of {n} bytes"),
        })
    }
    fn slice(&self) -> &RingSlice {
        match self {
            Self::B16(p) => &p.slice,
            Self::B32(p) => &p.slice,
            Self::B80(p) => &p.slice,
            Self::B96(p) => &p.slice,
            Self::B160(p) => &p.slice,
            Self::B1392(p) => &p.slice,
        }
    }
    fn validate(&self) -> Result<()> {
        match self {
            Self::B16(p) => p.validate(),
            Self::B32(p) => p.validate(),
            Self::B80(p) => p.validate(),
            Self::B96(p) => p.validate(),
            Self::B160(p) => p.validate(),
            Self::B1392(p) => p.validate(),
        }
    }
}

struct SamplerOwner {
    device: ash::Device,
    handle: vk::Sampler,
    _device: Lease,
}
impl Drop for SamplerOwner {
    fn drop(&mut self) {
        // SAFETY: our handle; every recording lease that used it has retired, the device is held.
        unsafe { self.device.destroy_sampler(self.handle, None) };
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PostfxIdentity {
    pub mount: TemporalMount,
    pub program: ResolvedProgram,
    pub vertex_key: u64,
    pub pixel_key: u64,
    pub site: u32,
}

/// Owner dependency receipts for this exact command segment (as `temporal_blit::BlitReadiness`):
/// one per sampled image, one per constant record and the uploaded rectangle vertices, and the
/// destination's when it is loaded.
pub(crate) struct PostfxReadiness {
    pub frame: FrameKey,
    pub images: Vec<Attested<ImageReadiness>>,
    pub destination: Option<Attested<ImageReadiness>>,
    pub buffers: Vec<Attested<BufferOrdered>>,
}

pub(crate) struct PostfxReceipt {
    pub identity: PostfxIdentity,
    pub frame: FrameKey,
    pub site: u32,
    pub accesses: Vec<ResourceAccess>,
    /// The draw wrote `frame.state.selected_primary` (reported with `note_output_write`).
    pub wrote_selected_output: bool,
}

/// A prepared draw: linked, lowered and relocated stages, its pipeline, descriptors and the
/// uploaded records. Record it once with [`PreparedPostfx::record`].
pub(crate) struct PreparedPostfx {
    identity: PostfxIdentity,
    frame: FrameKey,
    readiness: Arc<EffectReadiness>,
    destination: TargetRef,
    draw: NativeDraw,
    scope: Scope,
    attachment: AttachmentDecision,
    color_format: vk::Format,
    accesses: Vec<ResourceAccess>,
    /// Buffers whose host write must be ordered before the draw (records, rectangle vertices):
    /// `(buffer, generation, offset, size, stage, access)`.
    ordered: Vec<(vk::Buffer, u64, u64, u64, vk::PipelineStageFlags2, vk::AccessFlags2)>,
    published: Vec<Published>,
    retained: Vec<Lease>,
    image_key: usize,
    device: vk::Device,
    /// `012DE6D0`'s `a2` after the call (title-visible caller record).
    caller_constants: Option<[u8; 96]>,
    _device_owner: Lease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Bind {
    Image(usize),
    Record(usize),
    Buffer(usize),
    Sampler([u32; 4]),
}

/// # Safety
/// `env` is the current live mount/readiness, `(frame, device)` and same-generation semantic
/// lookup; the device meets `RasterPipeline::create`'s contract; every `TargetRef` is an atomic
/// owner snapshot; `request.state` is this draw's effective state.
pub(super) unsafe fn prepare(request: Request, env: PrepareEnv<'_>) -> Result<PreparedPostfx> {
    let PrepareEnv { readiness, mount, frame, image_key, device, ring, semantic, scalar } = env;
    mount.validate(readiness)?;
    ensure!(image_key != 0, "MissingPublication: postfx image tracker key");
    ensure!(
        frame.device_epoch != 0 && device.epoch == frame.device_epoch,
        "GenerationChanged: postfx device/frame epoch"
    );
    let resolved = request.program.resolve(readiness)?;
    let name = request.program.effect();
    let effect = readiness.effect(name).context("mounted postfx effect")?;
    let pass = effect.passes.get(resolved.absolute_pass).context("mounted postfx pass")?;
    let link = link_graphics_pass(readiness, effect, name, pass.ordinal, semantic)?;
    if !link.misses.is_empty() {
        log_once(request.program, || format!("{name} pass {}: unregistered semantics {:08X?}", pass.ordinal, link.misses));
    }
    let lowered = binder::lower_pass(readiness, &pass.stages, device.enabled)?;
    let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
    // SAFETY: the live physical device of this instance (prepare contract).
    unsafe {
        device
            .instance
            .get_physical_device_properties2(device.physical, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup))
    };
    for stage in &lowered {
        policy::check_enabled_features(&stage.lowered, device.enabled)?;
        ensure!(
            stage.lowered.required_subgroup_size.is_none_or(|size| {
                size == subgroup.subgroup_size && subgroup.supported_stages.contains(stage.flags)
            }),
            "SelectedShaderUnavailable: {name} pass {} subgroup requirement",
            pass.ordinal
        );
    }

    // Vertex input.
    let vs = lowered
        .iter()
        .find(|s| s.flags == vk::ShaderStageFlags::VERTEX)
        .context("SelectedShaderUnavailable: postfx pass without a VS")?;
    let extension = &readiness.catalog().bytes()[readiness.stage(resolved.vertex).context("mounted postfx VS")?.extension.clone()];
    let (elements, stride): (&[sv_shader::fetch::DeclarationElement], u32) = match &request.vertex {
        Vertex::None => (&[], 0),
        Vertex::Position(stream) => (&POSITION_ELEMENTS, stream.stride),
        Vertex::Rectangle => (&RECTANGLE_ELEMENTS, RECTANGLE_STRIDE),
    };
    let attributes = if matches!(request.vertex, Vertex::None) {
        ensure!(
            vs.lowered.vertex_fetches.is_empty(),
            "SelectedShaderUnavailable: {name} pass {} VS fetches vertices but the stock draw binds no vertex recipe",
            pass.ordinal
        );
        Vec::new()
    } else {
        sv_shader::fetch::attributes(
            &sv_shader::fetch::resolve_slots(&vs.lowered.vertex_fetches, extension)?,
            elements,
            &[stride],
        )?
        .into_iter()
        .map(|a| -> Result<_> {
            Ok(vk::VertexInputAttributeDescription {
                location: a.location,
                binding: u32::from(a.binding),
                format: crate::vk_formats::engine_format_to_vk(a.engine_format, 0).context("postfx vertex format")?.format,
                offset: a.offset,
            })
        })
        .collect::<Result<Vec<_>>>()?
    };
    binder::check_vertex_inputs(&lowered, &attributes)?;

    let programs: Vec<_> = lowered.iter().map(binder::LoweredStage::program).collect();
    let plan = binder::plan(&binder::PassUserData::from_link_bytes(link.user)?, &link.keys(), &programs)?;
    let binds = bind_sources(&plan, &programs, &request, semantic)?;
    let modules = binder::relocated_modules(&plan, &programs)?;
    let words = |flags| {
        modules
            .iter()
            .find(|(stage, _)| *stage == flags)
            .map(|(_, words)| words.as_slice())
            .context("postfx relocated stage")
    };
    let push = plan
        .push(scalar)?
        .into_iter()
        .map(|(stages, offset, bytes)| raster::PushConstants { stages, offset, bytes })
        .collect();

    let (scope, attachment, mut accesses) = scope_for(&request, device)?;
    let mut ordered = Vec::new();
    let mut published: Vec<Option<Published>> = vec![None; request.records.len()];
    let mut samplers: BTreeMap<[u32; 4], Arc<SamplerOwner>> = BTreeMap::new();
    let mut retained: Vec<Lease> = vec![readiness.clone(), device.owner.clone(), request.destination.lease.clone()];
    let mut layouts = Vec::new();
    let mut descriptors = Vec::new();
    for (binding, bind, path) in &binds {
        layouts.push(raster::LayoutBinding { binding: binding.binding, ty: binding.ty, count: 1, stages: binding.stages });
        let shader_stage = stage2(binding.stages);
        let (resource, sampler) = match *bind {
            Bind::Image(i) => {
                let target = &request.images[i].target;
                sampled(target, &binding.kind, device, linear_samplers(&plan))?;
                accesses.push(image_access(target, shader_stage, AccessRole::SampledRead, Some(path.clone()), binding.slot, Some(binding.binding), true));
                retained.push(target.lease.clone());
                (DescriptorResource::Image { binding: target.descriptor_binding(), layout_use: ImageUse::Sampled }, vk::Sampler::null())
            }
            Bind::Record(i) => {
                if published[i].is_none() {
                    published[i] = Some(Published::upload(&request.records[i].1, ring)?);
                }
                let p = published[i].as_ref().expect("uploaded above");
                let s = p.slice();
                accesses.push(ResourceAccess {
                    range: AccessRange::Buffer { buffer: s.buffer, allocation_generation: s.generation, offset: s.offset, length: s.range },
                    stage: shader_stage,
                    original_path: Some(path.clone()),
                    slot: binding.slot,
                    descriptor_binding: Some(binding.binding),
                    role: if binding.ty == vk::DescriptorType::UNIFORM_BUFFER { AccessRole::UniformRead } else { AccessRole::StorageRead },
                    requires_initialized: true,
                });
                let access = if binding.ty == vk::DescriptorType::UNIFORM_BUFFER {
                    vk::AccessFlags2::UNIFORM_READ
                } else {
                    vk::AccessFlags2::SHADER_STORAGE_READ
                };
                ordered.push((s.buffer, s.generation, s.offset, s.range, shader_stage, access));
                retained.push(s.lease.clone());
                (DescriptorResource::Buffer(s.buffer_slice()), vk::Sampler::null())
            }
            Bind::Buffer(i) => {
                let b = &request.buffers[i].buffer;
                b.validate(device.epoch)?;
                let f = b.facts.fact();
                ensure!(
                    binding.ty == vk::DescriptorType::STORAGE_BUFFER && f.usage.contains(vk::BufferUsageFlags::STORAGE_BUFFER),
                    "postfx {:?}: buffer {:08X} bound at {:?} without STORAGE_BUFFER usage",
                    request.program,
                    request.buffers[i].hash,
                    binding.ty
                );
                accesses.push(ResourceAccess {
                    range: AccessRange::Buffer { buffer: f.buffer, allocation_generation: f.allocation_generation, offset: b.offset, length: b.length },
                    stage: shader_stage,
                    original_path: Some(path.clone()),
                    slot: binding.slot,
                    descriptor_binding: Some(binding.binding),
                    role: AccessRole::StorageRead,
                    requires_initialized: true,
                });
                ordered.push((f.buffer, f.allocation_generation, b.offset, b.length, shader_stage, vk::AccessFlags2::SHADER_STORAGE_READ));
                retained.push(b.lease.clone());
                (
                    DescriptorResource::Buffer(BufferSlice { buffer: f.buffer, offset: b.offset, range: b.length, lease: b.lease.clone() }),
                    vk::Sampler::null(),
                )
            }
            Bind::Sampler(words) => {
                let owner = match samplers.get(&words) {
                    Some(owner) => owner.clone(),
                    None => {
                        let owner = Arc::new(SamplerOwner {
                            device: device.device.clone(),
                            handle: binder::static_sampler(&device.device, words)?,
                            _device: device.owner.clone(),
                        });
                        samplers.insert(words, owner.clone());
                        owner
                    }
                };
                let handle = owner.handle;
                (DescriptorResource::Sampler(owner), handle)
            }
        };
        descriptors.push(DescriptorWrite { set: 0, binding: binding.binding, ty: binding.ty, sampler, resource });
    }
    let published: Vec<Published> = published.into_iter().flatten().collect();

    let (vertex_bindings, vertex_slices, call) = match &request.vertex {
        Vertex::None => (vec![], vec![], DrawCall::Auto { vertex_count: 3, first_vertex: 0, instances: 1 }),
        Vertex::Position(stream) => {
            ensure!(
                stream.buffer != vk::Buffer::null()
                    && stream.stride == 8
                    && stream.format == vk::Format::R32G32_SFLOAT
                    && stream.count >= 6
                    && stream.size >= u64::from(6 * stream.stride),
                "MissingPublication: cold im position stream (needs records 3..5 of R32G32 stride 8)"
            );
            retained.push(stream.lease.clone());
            (
                vec![vk::VertexInputBindingDescription { binding: 0, stride: stream.stride, input_rate: vk::VertexInputRate::VERTEX }],
                vec![(0, BufferSlice { buffer: stream.buffer, offset: stream.offset, range: stream.size, lease: stream.lease.clone() })],
                // 0197B3A0: RendererDrawAuto(ctx, 3, 3): records 3..5 = (0,0), (0,2), (2,0).
                DrawCall::Auto { vertex_count: 3, first_vertex: 3, instances: 1 },
            )
        }
        Vertex::Rectangle => {
            let slice = ring.write(&rectangle_strip_vertices(), 96)?;
            ordered.push((
                slice.buffer,
                slice.generation,
                slice.offset,
                slice.range,
                vk::PipelineStageFlags2::VERTEX_ATTRIBUTE_INPUT,
                vk::AccessFlags2::VERTEX_ATTRIBUTE_READ,
            ));
            retained.push(slice.lease.clone());
            (
                vec![vk::VertexInputBindingDescription { binding: 0, stride: RECTANGLE_STRIDE, input_rate: vk::VertexInputRate::VERTEX }],
                vec![(0, slice.buffer_slice())],
                DrawCall::Auto { vertex_count: 4, first_vertex: 0, instances: 1 },
            )
        }
    };
    let topology = if matches!(request.vertex, Vertex::Rectangle) {
        vk::PrimitiveTopology::TRIANGLE_STRIP
    } else {
        vk::PrimitiveTopology::TRIANGLE_LIST
    };
    let color_format = request.destination.facts.fact().view_format;
    let state = &request.state;
    // SAFETY: mounted, feature-checked, relocated stages; resolved state; prepare's device contract.
    let pipeline = unsafe {
        RasterPipeline::create(
            &device.device,
            &raster::PipelineDesc {
                vertex: raster::ShaderStage { spirv: words(vk::ShaderStageFlags::VERTEX)?, entry: c"main" },
                fragment: Some(raster::ShaderStage { spirv: words(vk::ShaderStageFlags::FRAGMENT)?, entry: c"main" }),
                vertex_bindings: &vertex_bindings,
                vertex_attributes: &attributes,
                topology,
                primitive_restart: false,
                color_formats: &[color_format],
                blend: &[state.blend],
                blend_constants: state.blend_constants,
                depth_stencil: None,
                raster: state.raster,
                set_layouts: &[&layouts],
                push_ranges: &plan.push_ranges(),
                caps: raster::DeviceCaps::new(&device.limits, &device.core_features),
            },
        )
    }?;
    let mut leases = retained.clone();
    leases.extend(samplers.values().map(|s| s.clone() as Lease));
    let draw = pipeline.prepare(DrawSpec {
        vertex: vertex_slices,
        index: None,
        descriptors,
        push,
        call,
        viewport: state.viewport,
        scissor: state.scissor,
        leases,
    })?;
    let stage_key = |id: StageId| readiness.stage(id).map_or(0, |s| s.key);
    Ok(PreparedPostfx {
        identity: PostfxIdentity {
            mount: mount.clone(),
            program: resolved,
            vertex_key: stage_key(resolved.vertex),
            pixel_key: stage_key(resolved.pixel),
            site: request.site,
        },
        frame,
        readiness: readiness.clone(),
        destination: request.destination.clone(),
        draw,
        scope,
        attachment,
        color_format,
        accesses,
        ordered,
        published,
        retained,
        image_key,
        device: device.device.handle(),
        caller_constants: None,
        _device_owner: device.owner.clone(),
    })
}

impl PreparedPostfx {
    pub(crate) fn identity(&self) -> &PostfxIdentity {
        &self.identity
    }
    /// Dependencies of this draw, before command emission.
    pub(crate) fn accesses(&self) -> &[ResourceAccess] {
        &self.accesses
    }
    /// Host-written ranges the owner must order before the draw:
    /// `(buffer, generation, offset, size, stage, access)`.
    pub(crate) fn ordered_buffers(&self) -> &[(vk::Buffer, u64, u64, u64, vk::PipelineStageFlags2, vk::AccessFlags2)] {
        &self.ordered
    }
    /// `012DE6D0`'s `a2` after the call (the caller keeps it as its record).
    pub(crate) fn caller_constants(&self) -> Option<&[u8; 96]> {
        self.caller_constants.as_ref()
    }

    /// Records the prepared draw into `rec` (outside any render scope) and commits its receipt
    /// to `frame`. A write of the selected output is reported with `note_output_write`.
    /// # Safety
    /// Same queue and exact `frame.segment` as prepare; the owner attests the dependencies in
    /// `proofs` (initialized sampled sources and loaded destination, ordered host writes) and
    /// that the tracker under the image key reflects them. On an error after command emission
    /// started, the segment cannot be treated as untouched.
    pub(crate) unsafe fn record(
        self: Arc<Self>,
        rec: &mut Recording<'_>,
        frame: &mut PostFrame,
        proofs: &PostfxReadiness,
    ) -> Result<PostfxReceipt> {
        frame.check_recording(rec)?;
        ensure!(
            self.frame == frame.frame
                && rec.key == Some(self.frame.segment.recording)
                && rec.device.handle() == self.device
                && !rec.dynamic_rendering,
            "GenerationChanged: postfx command segment/device or render scope already open"
        );
        self.destination.validate(self.frame.device_epoch)?;
        for p in &self.published {
            p.validate()?;
        }
        self.validate_proofs(proofs)?;
        (rec.retain)(self.clone())?;
        // SAFETY: exact selected bindings and attested owner dependencies; Scope owns the pass.
        unsafe { record::record(rec, self.image_key, &self.draw, &self.scope, &[self.color_format], None) }?;
        let selected = &frame.state.selected_primary;
        let wrote_selected_output = self.destination.backing_identity == selected.backing_identity
            && self.destination.same_range(selected);
        frame.state.committed_events.push(EventReceipt {
            segment: self.frame.segment,
            site: self.identity.site,
            program: Some(self.identity.program.identity()),
            selected_shader: None,
            raster_shader: None,
            accesses: self.accesses.clone(),
            retained: self.retained.clone(),
        });
        if wrote_selected_output {
            frame.note_output_write(RegularPrimaryWrite {
                frame: self.frame.segment.recording,
                destination: self.destination.facts.fact().image,
                source: RegularPrimarySource::Direct,
            })?;
        }
        Ok(PostfxReceipt {
            identity: self.identity.clone(),
            frame: self.frame,
            site: self.identity.site,
            accesses: self.accesses.clone(),
            wrote_selected_output,
        })
    }

    fn validate_proofs(&self, proofs: &PostfxReadiness) -> Result<()> {
        ensure!(proofs.frame == self.frame, "GenerationChanged: postfx dependency segment");
        let mut misses = Vec::new();
        for access in &self.accesses {
            let AccessRange::Image { image, allocation_generation, range } = &access.range else { continue };
            let (candidates, access_flags): (Vec<&ImageReadiness>, _) = match access.role {
                AccessRole::SampledRead => (
                    proofs.images.iter().map(Attested::fact).collect(),
                    vk::AccessFlags2::SHADER_SAMPLED_READ,
                ),
                // Required even when the draw overwrites every texel (then only the layout and
                // the ordering after earlier accesses matter, not the contents).
                AccessRole::AttachmentLoad => (
                    proofs.destination.iter().map(Attested::fact).collect(),
                    vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                ),
                _ => continue,
            };
            let ok = candidates.into_iter().any(|p| {
                p.frame == self.frame.segment.recording
                    && p.image == *image
                    && p.allocation_generation == *allocation_generation
                    && same_subresources(&p.range, range)
                    && (!access.requires_initialized || p.contents == Contents::Initialized)
                    && p.stage.contains(access.stage)
                    && p.access.contains(access_flags)
            });
            if !ok {
                misses.push(format!(
                    "{:?} {image:?} {:?} requires_initialized={}",
                    access.role, access.original_path, access.requires_initialized
                ));
            }
        }
        for &(buffer, generation, offset, size, stage, access) in &self.ordered {
            let ok = proofs.buffers.iter().map(Attested::fact).any(|p| {
                p.frame == self.frame.segment.recording
                    && p.buffer == buffer
                    && p.allocation_generation == generation
                    && p.offset <= offset
                    && p.offset.checked_add(p.size).is_some_and(|end| offset.checked_add(size).is_some_and(|e| e <= end))
                    && p.stage.contains(stage)
                    && p.access.contains(access)
            });
            if !ok {
                misses.push(format!("host write {buffer:?}+{offset:#x} before {stage:?}"));
            }
        }
        ensure!(
            misses.is_empty(),
            "UninitializedRead: postfx {:08X} {:?} owner dependencies missing: {} | {}",
            self.identity.site,
            self.identity.program.program,
            misses.join("; "),
            self.attachment.describe(self.scope.extent, self.draw.viewport, self.draw.scissor)
        );
        Ok(())
    }
}

fn same_subresources(a: &vk::ImageSubresourceRange, b: &vk::ImageSubresourceRange) -> bool {
    (a.aspect_mask, a.base_mip_level, a.level_count, a.base_array_layer, a.layer_count)
        == (b.aspect_mask, b.base_mip_level, b.level_count, b.base_array_layer, b.layer_count)
}

fn stage2(stages: vk::ShaderStageFlags) -> vk::PipelineStageFlags2 {
    let mut out = vk::PipelineStageFlags2::empty();
    if stages.contains(vk::ShaderStageFlags::VERTEX) {
        out |= vk::PipelineStageFlags2::VERTEX_SHADER;
    }
    if stages.contains(vk::ShaderStageFlags::FRAGMENT) {
        out |= vk::PipelineStageFlags2::FRAGMENT_SHADER;
    }
    out
}

/// Maps every reflected descriptor of the lowered stages to a supplied resource by the
/// semantic its linked slot carries, or to its static sampler. All unbound descriptors are
/// reported together.
fn bind_sources<'a>(
    plan: &'a binder::BindPlan,
    programs: &[binder::StageProgram<'_>],
    request: &Request,
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<Vec<(&'a binder::PlannedBinding, Bind, ResourcePath)>> {
    let mut output: Vec<(&'a binder::PlannedBinding, Bind, ResourcePath)> = Vec::new();
    let mut misses = Vec::new();
    let matches = |key: &sv_prim::startup_reader_draws::SlotKey, hash: u32, semantic: &mut dyn FnMut(u8, u32) -> u16| {
        let raw = semantic(semantic_class(key.table), hash);
        raw != 0 && key.slot == (raw >> 2) & 0x7ff
    };
    for p in programs {
        let stage = plan.stage(p.flags)?;
        for d in &p.lowered.descriptors {
            let binding = stage
                .remap
                .iter()
                .find_map(|&(old, new)| (old == d.binding).then_some(new))
                .and_then(|id| plan.bindings.iter().find(|b| b.binding == id))
                .context("postfx missing relocated descriptor")?;
            ensure!(!d.writable, "postfx {:?}: writable descriptor {:?} in a raster pass", request.program, d.source);
            let bind = match (&d.kind, binding.slot) {
                (DescKind::Sampler { static_words: Some(words) }, None) if binding.immutable == Some(*words) => {
                    Some(Bind::Sampler(*words))
                }
                (DescKind::SampledImage { .. }, Some(key)) => {
                    let found: Vec<usize> = (0..request.images.len())
                        .filter(|&i| matches(&key, request.images[i].hash, semantic))
                        .collect();
                    ensure!(found.len() <= 1, "postfx {:?}: two supplied images serve {:?}", request.program, d.source);
                    found.first().map(|&i| Bind::Image(i))
                }
                (DescKind::StorageBuffer | DescKind::UniformBuffer, Some(key)) => {
                    let mut found: Vec<Bind> = (0..request.records.len())
                        .filter(|&i| matches(&key, request.records[i].0, semantic))
                        .map(Bind::Record)
                        .collect();
                    found.extend(
                        (0..request.buffers.len())
                            .filter(|&i| matches(&key, request.buffers[i].hash, semantic))
                            .map(Bind::Buffer),
                    );
                    ensure!(found.len() <= 1, "postfx {:?}: two records/buffers serve {:?}", request.program, d.source);
                    found.first().copied()
                }
                _ => None,
            };
            let Some(bind) = bind else {
                misses.push(format!("{:?} {:?} slot {:?}", d.source, d.kind, binding.slot));
                continue;
            };
            if let Some((_, previous, _)) = output.iter().find(|(b, ..)| b.binding == binding.binding) {
                ensure!(*previous == bind, "postfx {:?}: binding {} serves two sources", request.program, binding.binding);
                continue;
            }
            output.push((binding, bind, d.source.clone()));
        }
    }
    ensure!(
        misses.is_empty(),
        "SelectedShaderUnavailable: postfx {:08X} {:?} reflected descriptors without a native resource: {}",
        request.site,
        request.program,
        misses.join("; ")
    );
    ensure!(
        output.len() == plan.bindings.len(),
        "SelectedShaderUnavailable: postfx {:?} incomplete descriptor contract ({} of {})",
        request.program,
        output.len(),
        plan.bindings.len()
    );
    Ok(output)
}

fn linear_samplers(plan: &binder::BindPlan) -> bool {
    plan.bindings.iter().filter_map(|b| b.immutable).any(|words| {
        let p = sv_shader::reflect::SamplerDesc::from_words(words).params(false, false);
        p.mag_filter == vk::Filter::LINEAR.as_raw()
            || p.min_filter == vk::Filter::LINEAR.as_raw()
            || p.mipmap_mode == vk::SamplerMipmapMode::LINEAR.as_raw()
    })
}

fn image_access(
    t: &TargetRef,
    stage: vk::PipelineStageFlags2,
    role: AccessRole,
    original_path: Option<ResourcePath>,
    slot: Option<sv_prim::startup_reader_draws::SlotKey>,
    descriptor_binding: Option<u32>,
    requires_initialized: bool,
) -> ResourceAccess {
    let f = t.facts.fact();
    ResourceAccess {
        range: AccessRange::Image { image: f.image, allocation_generation: f.allocation_generation, range: f.view_range },
        stage,
        original_path,
        slot,
        descriptor_binding,
        role,
        requires_initialized,
    }
}

fn format_features(device: &ComputeDevice, f: &super::compute::ImageFacts) -> Result<vk::FormatFeatureFlags> {
    // SAFETY: the live physical device of the prepare contract.
    let properties = unsafe { device.instance.get_physical_device_format_properties(device.physical, f.view_format) };
    match f.tiling {
        vk::ImageTiling::OPTIMAL => Ok(properties.optimal_tiling_features),
        vk::ImageTiling::LINEAR => Ok(properties.linear_tiling_features),
        _ => bail!("postfx unsupported image tiling"),
    }
}

/// The sampled view matches the reflected image kind, is sampled-capable and float-typed.
fn sampled(t: &TargetRef, kind: &DescKind, device: &ComputeDevice, linear: bool) -> Result<()> {
    t.validate(device.epoch)?;
    let f = t.facts.fact();
    let DescKind::SampledImage { dim, arrayed, ms, comp } = kind else {
        bail!("postfx image bound at a non-image descriptor {kind:?}");
    };
    let view_type = match (dim, arrayed) {
        (ImageDim::D1, false) => vk::ImageViewType::TYPE_1D,
        (ImageDim::D1, true) => vk::ImageViewType::TYPE_1D_ARRAY,
        (ImageDim::D2, false) => vk::ImageViewType::TYPE_2D,
        (ImageDim::D2, true) => vk::ImageViewType::TYPE_2D_ARRAY,
        (ImageDim::D3, _) => vk::ImageViewType::TYPE_3D,
        (ImageDim::Cube, false) => vk::ImageViewType::CUBE,
        (ImageDim::Cube, true) => vk::ImageViewType::CUBE_ARRAY,
    };
    ensure!(
        f.allocation_generation != 0
            && f.view_type == view_type
            && !*ms
            && f.samples == vk::SampleCountFlags::TYPE_1
            && f.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && f.view_usage.contains(vk::ImageUsageFlags::SAMPLED)
            && view_comp(f.view_format, f.view_range.aspect_mask) == Some(*comp)
            && *comp == Comp::Float,
        "postfx sampled view {:?} ({:?} {:?}) does not match the reflected {kind:?}",
        f.view,
        f.view_type,
        f.view_format
    );
    let mut required = vk::FormatFeatureFlags::SAMPLED_IMAGE;
    if linear {
        required |= vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR;
    }
    ensure!(format_features(device, f)?.contains(required), "postfx sampled view format lacks {required:?}");
    Ok(())
}

// Keep the actual LOAD decision with the prepared draw. Only format it on refusal.
struct AttachmentDecision {
    blend_enabled: bool,
    write_mask: vk::ColorComponentFlags,
    reads: bool,
}

impl AttachmentDecision {
    fn describe(&self, extent: vk::Extent2D, viewport: vk::Viewport, scissor: vk::Rect2D) -> String {
        format!(
            "destination={}x{} viewport={viewport:?} scissor={scissor:?} blend_enabled={} \
             write_mask={:#x} requires_read={} overwrites={}",
            extent.width, extent.height, self.blend_enabled, self.write_mask.as_raw(), self.reads, !self.reads
        )
    }
}

fn scope_for(request: &Request, device: &ComputeDevice) -> Result<(Scope, AttachmentDecision, Vec<ResourceAccess>)> {
    let dest = &request.destination;
    dest.validate(device.epoch)?;
    let f = dest.facts.fact();
    ensure!(
        request.images.iter().all(|i| i.target.facts.fact().image != f.image),
        "postfx attachment feedback: the destination image is also sampled"
    );
    let c = f.components;
    ensure!(
        f.image_type == vk::ImageType::TYPE_2D
            && f.view_type == vk::ImageViewType::TYPE_2D
            && f.samples == vk::SampleCountFlags::TYPE_1
            && f.view_range.aspect_mask == vk::ImageAspectFlags::COLOR
            && f.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            && f.view_usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            && f.mips == 1
            && f.layers == 1
            && [c.r, c.g, c.b, c.a].iter().all(|&x| x == vk::ComponentSwizzle::IDENTITY),
        "postfx destination must be a one-mip/layer 2D colour attachment with an identity view"
    );
    let state = &request.state;
    let mut required = vk::FormatFeatureFlags::COLOR_ATTACHMENT;
    if state.blend.blend_enable != vk::FALSE {
        required |= vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND;
    }
    ensure!(format_features(device, f)?.contains(required), "postfx destination lacks {required:?}");
    let mut binding = dest.descriptor_binding();
    if let NativeBinding::Image { role, .. } = &mut binding {
        *role = ImageRole::Color;
    }
    // Stock never clears here: the existing contents are loaded. When the draw provably
    // overwrites every texel the previous contents are not read (the load needs ordering only).
    let scope = Scope {
        colors: vec![Some(ColorTarget { binding, load: Load::Load })],
        depth: None,
        extent: vk::Extent2D { width: f.extent.width, height: f.extent.height },
    };
    scope.validate(&[f.view_format], None)?;
    let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
    let attachment = AttachmentDecision {
        blend_enabled: state.blend.blend_enable != vk::FALSE,
        write_mask: state.blend.color_write_mask,
        reads: !state.overwrites(dest),
    };
    let access = vec![
        image_access(dest, stage, AccessRole::AttachmentLoad, None, None, None, attachment.reads),
        image_access(dest, stage, AccessRole::AttachmentStore, None, None, None, false),
    ];
    Ok((scope, attachment, access))
}

fn log_once(program: PostfxProgram, line: impl FnOnce() -> String) {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<PostfxProgram>> = Mutex::new(Vec::new());
    if SEEN.lock().is_ok_and(|mut seen| {
        let new = !seen.contains(&program);
        if new {
            seen.push(program);
        }
        new
    }) {
        eprintln!("SkylineVice native postfx: {}", line());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_diagnostic_distinguishes_content_reads_from_ordering_only() {
        let extent = vk::Extent2D { width: 2560, height: 1440 };
        let viewport = vk::Viewport::default().width(2560.).height(1440.);
        let scissor = vk::Rect2D::default().extent(extent);
        for reads in [true, false] {
            let decision = AttachmentDecision {
                blend_enabled: reads,
                write_mask: vk::ColorComponentFlags::RGBA,
                reads,
            };
            let line = decision.describe(extent, viewport, scissor);
            assert!(line.contains(&format!("destination=2560x1440 viewport={viewport:?} scissor={scissor:?}")));
            assert!(line.contains(&format!("blend_enabled={reads} write_mask=0xf")));
            assert!(line.contains(&format!("requires_read={reads} overwrites={}", !reads)));
        }
    }

    #[test]
    fn blur_request_selects_only_the_records_and_taps_consumed_by_the_technique() -> Result<()> {
        use super::super::compute::{BufferFacts, ImageFacts};
        use super::super::frame_contract::{BufferRef, PublicationKey};
        use ash::vk::Handle;

        // CPU-only request snapshots. No fixture handle reaches a device.
        let publication = PublicationKey { device_epoch: 1, owner_instance: 2, generation: 3 };
        let target = |id: u64, usage| {
            let facts = ImageFacts {
                image: vk::Image::from_raw(id), view: vk::ImageView::from_raw(id + 10),
                image_type: vk::ImageType::TYPE_2D, view_type: vk::ImageViewType::TYPE_2D,
                view_format: vk::Format::R16G16B16A16_SFLOAT,
                extent: vk::Extent3D { width: 16, height: 16, depth: 1 },
                mips: 1, layers: 1, samples: vk::SampleCountFlags::TYPE_1,
                tiling: vk::ImageTiling::OPTIMAL, usage, view_usage: usage, components: Default::default(),
                view_range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
                allocation_generation: publication.generation,
            };
            TargetRef {
                engine_view_identity: id as usize + 10, backing_identity: id as usize,
                publication, facts: unsafe { facts.attest() }, lease: Arc::new(()),
            }
        };
        let source = target(1, vk::ImageUsageFlags::SAMPLED);
        let destination = target(2, vk::ImageUsageFlags::COLOR_ATTACHMENT);
        let taps = BufferRef {
            engine_root_identity: 3, publication, offset: 0, length: 64, stride: 8, lease: Arc::new(()),
            facts: unsafe { BufferFacts {
                buffer: vk::Buffer::from_raw(3), size: 64, usage: vk::BufferUsageFlags::STORAGE_BUFFER,
                allocation_generation: publication.generation,
            }.attest() },
        };
        let state = RasterStateFacts {
            ids: StockStateIds { raster: 1, depth: 2, color: 3 },
            raster: raster::Raster { cull: vk::CullModeFlags::NONE, front_face: vk::FrontFace::CLOCKWISE, depth_bias: None },
            blend: Default::default(), blend_constants: [0.; 4], viewport: Default::default(), scissor: Default::default(),
        };
        let constants = [0x5a; 160];
        let draw = |technique, taps, level| blur_request(BlurDrawCall {
            site: 0x062A_0980, technique, taps, level, source: &source, constants: &constants, destination: &destination,
        }, state);
        let level = [0x81; 64];
        for technique in [0x8208_0DED, 0x411B_93C3, 0x6BB2_8242, 0x198D_A8A0] {
            let step = draw(technique, None, Some(&level))?;
            assert_eq!(step.records, [(semantic::BLUR_LEVEL, level.to_vec())]);
            assert_eq!(step.images.len(), 1);
            assert_eq!(step.images[0].hash, semantic::BLUR_SOURCE);
            assert!(step.buffers.is_empty());
            assert!(draw(technique, None, None).is_err());
            assert!(draw(technique, Some(taps.clone()), Some(&level)).is_err());
        }
        for technique in [0x901E_E1A7, 0xA921_ABA6] {
            assert!(draw(technique, None, Some(&level)).is_err());
        }
        assert!(draw(0x901E_E1A7, Some(taps.clone()), None).is_err());
        let request = |technique, taps| draw(technique, taps, None);
        for technique in [0x63A8_8A97, 0xCECA_A54F] {
            let copy = request(technique, None)?;
            assert_eq!(copy.program.technique_hash(), technique);
            assert!(matches!(copy.vertex, Vertex::None));
            assert_eq!(copy.images.len(), 1);
            assert_eq!(copy.images[0].hash, semantic::BLUR_SOURCE);
            assert!(Arc::ptr_eq(&copy.images[0].target.lease, &source.lease));
            assert!(Arc::ptr_eq(&copy.destination.lease, &destination.lease));
            assert!(copy.records.is_empty() && copy.buffers.is_empty());
            assert!(request(technique, Some(taps.clone())).is_err());
            assert!(draw(technique, None, Some(&level)).is_err());
        }
        let up = request(0x901E_E1A7, None)?;
        assert_eq!(up.records, [(semantic::BLUR_CONSTANTS, constants.to_vec())]);
        assert!(up.buffers.is_empty());
        let raw = request(0xA921_ABA6, Some(taps.clone()))?; // GaussianSeparableHorizontal
        assert_eq!(raw.records, up.records);
        assert_eq!(raw.buffers.len(), 1);
        assert_eq!(raw.buffers[0].hash, semantic::BLUR_TAPS);
        assert!(Arc::ptr_eq(&raw.buffers[0].buffer.lease, &taps.lease));
        Ok(())
    }

    fn f32s(bytes: &[u8]) -> Vec<f32> {
        bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    }

    #[test]
    fn local_exposure_selects_base_log_luminance() {
        let program = PostfxProgram::LocalExposure;
        assert_eq!(program.effect(), "LocalExposure");
        assert_eq!(program.technique_hash(), name_hash(b"ComputeBilateralGridBaseLogLuminance"));
        assert_eq!(program.relative(), 0);
    }

    #[test]
    fn technique_hashes_are_the_stock_selector_hashes() {
        assert_eq!(name_hash(b"PostFx"), PostfxProgram::Postfx { relative: 25 }.technique_hash());
        assert_eq!(name_hash(b"PostFxMask"), PostfxProgram::EntityMaskPostFxMask.technique_hash());
        assert_eq!(name_hash(b"blit_draw"), PostfxProgram::ImBlitDraw.technique_hash());
        // 029A0F70 / 02992DC0 compare these as signed literals.
        assert_eq!(0x4337_BFFEu32 as i32, 1127727102);
        assert_eq!(0xAFFD_2FC6u32 as i32, -1342361658);
        assert_eq!(semantic::POSTFX_INPUT as i32, -501723155);
        assert_eq!(semantic::POSTFX_BLACK, 3585646845);
        assert_eq!((semantic::ENTITY_MASK_FIRST, semantic::ENTITY_MASK_SECOND), (2122230989, 3261174507));
        assert_eq!((semantic::ENTITY_MASK_CONSTANTS, semantic::IM_TEXTURE, semantic::IM_CONSTANTS), (556040228, 556034468, 2121263542));
        assert_eq!(PostfxProgram::Postfx { relative: 30 }.relative(), 30);
    }

    #[test]
    fn postfx_record_matches_the_stock_stores_and_keeps_caller_bytes() {
        let caller = [0xABu8; 96];
        let out = postfx_constants(&caller, [1920, 1080], None, None);
        assert_eq!(f32s(&out[0x00..0x08]), [2.0, -2.0]);
        assert_eq!(f32s(&out[0x08..0x10]), [-1.0, 1.0]);
        assert_eq!(f32s(&out[0x10..0x18]), [1.0, 1.0]);
        assert_eq!(f32s(&out[0x18..0x20]), [0.0, 0.0]);
        assert_eq!(f32s(&out[0x20..0x30]), [1.0; 4]);
        assert_eq!(&out[0x30..0x40], &caller[0x30..0x40]);
        assert_eq!(f32s(&out[0x40..0x50]), [1.0 / 1920.0, 1.0 / 1080.0, 0.0, 0.0]);
        assert_eq!(&out[0x50..0x58], &caller[0x50..0x58]);
        assert_eq!(f32s(&out[0x58..0x5C]), [1.0]);
        assert_eq!(&out[0x5C..0x60], &caller[0x5C..0x60]);
        // The cold position records 3..5 land on the full-screen triangle with uv = position.
        let (scale, origin) = ([2.0f32, -2.0], [-1.0f32, 1.0]);
        let clip: Vec<[f32; 2]> =
            [[0.0f32, 0.0], [0.0, 2.0], [2.0, 0.0]].iter().map(|p| [origin[0] + p[0] * scale[0], origin[1] + p[1] * scale[1]]).collect();
        assert_eq!(clip, [[-1.0, 1.0], [-1.0, -3.0], [3.0, 1.0]]);
        // 012DE850 a8/a9 (offset / scale) when a caller passes them.
        let out = postfx_constants(&[0; 96], [4, 2], Some([0.25, 0.5]), Some([0.75, 1.0]));
        assert_eq!(f32s(&out[0x10..0x20]), [0.5, 0.5, 0.25, 0.5]);
        assert_eq!(f32s(&out[0x40..0x48]), [0.25, 0.5]);
    }

    #[test]
    fn fullscreen_record_is_the_caller_record_and_a_zero_qword() {
        let a3: [u8; 24] = std::array::from_fn(|i| i as u8 + 1);
        let out = fullscreen_constants(&a3);
        assert_eq!(&out[..24], &a3);
        assert_eq!(&out[24..], &[0u8; 8]);
    }

    #[test]
    fn rectangle_records_and_vertices_match_the_stock_stores() {
        let a = rectangle_constants(RectangleVariant::A);
        let b = rectangle_constants(RectangleVariant::B { color_state: 7 });
        for r in [&a, &b] {
            assert_eq!(&r[..0x20], &[0u8; 0x20]);
            assert_eq!(&r[0x30..], &[0u8; 0x30]);
        }
        assert_eq!(f32s(&a[0x20..0x30]), [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(f32s(&b[0x20..0x30]), [1.0; 4]);
        let v = rectangle_stock_vertices();
        let row = |i: usize| {
            let r = &v[24 * i..24 * i + 24];
            (f32s(&r[0..8]), u32::from_le_bytes(r[8..12].try_into().unwrap()), u32::from_le_bytes(r[12..16].try_into().unwrap()), f32s(&r[16..24]))
        };
        assert_eq!(row(0), (vec![-1.0, 1.0], 0, u32::MAX, vec![0.0, 0.0]));
        assert_eq!(row(1), (vec![-1.0, -1.0], 0, u32::MAX, vec![0.0, 1.0]));
        assert_eq!(row(2), (vec![1.0, -1.0], 0, u32::MAX, vec![1.0, 1.0]));
        let strip = rectangle_strip_vertices();
        assert_eq!(&strip[..24], &v[24..48], "BL");
        assert_eq!(&strip[24..48], &v[48..72], "BR");
        assert_eq!(&strip[48..72], &v[..24], "TL");
        let tr = &strip[72..96];
        assert_eq!(f32s(&tr[0..8]), [1.0, 1.0]);
        assert_eq!(&tr[8..16], &v[8..16]);
        assert_eq!(f32s(&tr[16..24]), [1.0, 0.0]);
    }

    #[test]
    fn declarations_are_the_stock_recipe_words() {
        for (word, e) in [0x0000_0300u32, 0x6001_8E06, 0x7002_0807].iter().zip(RECTANGLE_ELEMENTS) {
            assert_eq!((word >> 26) as u8, e.semantic);
            assert_eq!(((word >> 7) & 0x3f) as u8, e.engine_format);
            assert_eq!((word >> 13) & 0x1fff, e.offset);
        }
        let word = crate::startup_im_resources::IM_POSITION_RECIPE.words()[0];
        assert_eq!(((word >> 7) & 0x3f) as u8, POSITION_ELEMENTS[0].engine_format);
        assert_eq!((word >> 26) as u8, POSITION_ELEMENTS[0].semantic);
        assert_eq!(crate::startup_im_resources::IM_POSITION_STRIDE, 8);
    }
}
