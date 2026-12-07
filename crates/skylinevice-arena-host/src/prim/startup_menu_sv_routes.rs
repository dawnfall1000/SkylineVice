//! r56-a6: exact stage identity for menu-path host pipelines, and the
//! disposition of every exactly selected menu pass
//! (`target/census/r52-menu-pass-contracts-v7.tsv`, 33 passes).
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence only; no title edge in
//! this file has been observed.
//!
//! **Identity.** A mounted stage is a global `(family, ordinal)`: the same
//! pixel stage `1-87` is linked by `scaleform_shaders_base/SF_TexTG` (VS 42)
//! and `scaleform_shaders_base1/SF_BatchTexTG` (VS 92). sv-shader lowers a
//! pixel stage per pass (`sv_shader::fxdb::pass_stage_input` takes the pass's
//! interpolant links), so neither a stage ordinal nor a render-state key alone
//! names a pipeline's modules. [`PassIdentity`] is the full tuple: effect,
//! technique ordinal, variation, every stage with its header/code fingerprint,
//! and the interpolant links. [`StageBoundPipelines`] and [`StageModules`]
//! refuse a request whose identity is not the one their modules were lowered
//! for; `binder::SvRoute` keys its cache through the former (integration
//! patch `target/r56-a6-sv-binder-identity.patch`, owner n6).
//!
//! **Dispositions.** [`MENU_PASSES`] lists every selected pass with its
//! expected stage tuple and either the binder route that serves it or a typed
//! [`MenuRefusal`]. [`check_selection`] compares the table against the mounted
//! FXDB at registration (CPU only), so a changed dump cannot silently route a
//! pass under the wrong modules.

#![allow(dead_code)]

use anyhow::{Context, Result, bail};
use ash::vk;
use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::sync::Arc;

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};

// ------------------------------------------------------------------ identity

/// One stage of a pass as the mounted FXDB publishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct StageIdentity {
    /// Raw `vk::ShaderStageFlags` of the single stage.
    pub flags: u32,
    pub family: u8,
    pub ordinal: u32,
    /// FNV-1a of the mounted stage header and code bytes.
    pub header: u64,
    pub code: u64,
}

impl StageIdentity {
    pub(crate) fn stage(&self) -> vk::ShaderStageFlags {
        vk::ShaderStageFlags::from_raw(self.flags)
    }
}

impl fmt::Display for StageIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}-{} [{:016x}/{:016x}]", self.stage(), self.family, self.ordinal, self.header, self.code)
    }
}

/// The exact pass a pipeline's modules were lowered for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PassIdentity {
    pub effect: String,
    /// FXDB technique ordinal (the `+C68` selection `bound_pass_is` matches).
    pub technique: usize,
    pub variation: usize,
    pub stages: Vec<StageIdentity>,
    /// FNV-1a over the pass's `(fragment_input, vertex_output)` interpolant links;
    /// 0 for a compute pass.
    pub links: u64,
}

impl fmt::Display for PassIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}.{} [", self.effect, self.technique, self.variation)?;
        for (i, s) in self.stages.iter().enumerate() {
            write!(f, "{}{s}", if i == 0 { "" } else { ", " })?;
        }
        write!(f, "] links {:016x}", self.links)
    }
}

fn fnv(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn stage_identity(readiness: &EffectReadiness, flags: vk::ShaderStageFlags, id: StageId) -> Result<StageIdentity> {
    let bytes = readiness.catalog().bytes();
    let program = readiness
        .stage(id)
        .and_then(|stage| stage.program.as_ref())
        .with_context(|| format!("stage {}-{} has no decoded program", id.family, id.ordinal))?;
    let slice = |range: std::ops::Range<usize>| bytes.get(range).context("stage program outside the catalog").map(|b| b.iter().copied());
    Ok(StageIdentity {
        flags: flags.as_raw(),
        family: id.family,
        ordinal: id.ordinal,
        header: fnv(slice(program.header.clone())?),
        code: fnv(slice(program.code.clone())?),
    })
}

impl PassIdentity {
    /// Identity of `(effect, technique, variation)` in the mounted FXDB.
    pub(crate) fn mounted(readiness: &EffectReadiness, effect: &str, technique: &str, variation: usize) -> Result<Self> {
        let entry = readiness.effect(effect).with_context(|| format!("effect {effect} is not mounted"))?;
        let tech = readiness.technique(entry, technique).with_context(|| format!("technique {effect}/{technique} is not mounted"))?;
        Self::of_ordinal(readiness, effect, tech.ordinal, variation)
    }

    /// Identity of `(effect, technique ordinal, variation)`: the selection a
    /// provider proved with `bound_pass_is(effect object, ordinal, variation, pass)`.
    pub(crate) fn of_ordinal(readiness: &EffectReadiness, effect: &str, technique: usize, variation: usize) -> Result<Self> {
        let entry = readiness.effect(effect).with_context(|| format!("effect {effect} is not mounted"))?;
        let pass = entry.pass(technique, variation).with_context(|| format!("pass {effect}#{technique}.{variation} is not mounted"))?;
        Self::of_stages(readiness, effect, technique, variation, &pass.stages)
    }

    /// The unique pass of `effect` that links `stage`. A stage linked by more
    /// than one pass (e.g. pixel 1-87) does not name a pass and is refused.
    pub(crate) fn linking(readiness: &EffectReadiness, effect: &str, stage: StageId) -> Result<Self> {
        let entry = readiness.effect(effect).with_context(|| format!("effect {effect} is not mounted"))?;
        let mut found = Vec::new();
        for technique in &entry.techniques {
            for variation in 0..technique.passes.len() {
                let Some(pass) = entry.pass(technique.ordinal, variation) else { continue };
                let links = match &pass.stages {
                    PassStages::Graphics { vertex, fragment, .. } => *vertex == stage || *fragment == Some(stage),
                    PassStages::Compute(id) => *id == stage,
                    PassStages::Unlowered(_) => false,
                };
                if links {
                    found.push((technique.ordinal, variation));
                }
            }
        }
        match found.as_slice() {
            [(technique, variation)] => Self::of_ordinal(readiness, effect, *technique, *variation),
            [] => bail!("no {effect} pass links stage {}-{}", stage.family, stage.ordinal),
            many => bail!("stage {}-{} is linked by {} passes of {effect} {many:?}; name the pass", stage.family, stage.ordinal, many.len()),
        }
    }

    /// The mounted pass this identity names, re-checked against the identity.
    pub(crate) fn pass<'a>(&self, readiness: &'a EffectReadiness) -> Result<&'a crate::startup_effect_readiness::PassReadiness> {
        let entry = readiness.effect(&self.effect).with_context(|| format!("effect {} is not mounted", self.effect))?;
        let pass = entry.pass(self.technique, self.variation).with_context(|| format!("{self} is not mounted"))?;
        admit(self, &Self::of_stages(readiness, &self.effect, self.technique, self.variation, &pass.stages)?)?;
        Ok(pass)
    }

    /// Identity of an already selected pass record (e.g. a native pass the caller located).
    pub(crate) fn of_stages(readiness: &EffectReadiness, effect: &str, technique: usize, variation: usize, stages: &PassStages) -> Result<Self> {
        let (ids, links) = match stages {
            PassStages::Graphics { vertex, fragment, interpolants } => {
                let mut ids = vec![(vk::ShaderStageFlags::VERTEX, *vertex)];
                ids.extend(fragment.map(|f| (vk::ShaderStageFlags::FRAGMENT, f)));
                let words = interpolants.iter().flat_map(|link| {
                    let out = link.vertex_output.map_or(u64::MAX, |w| u64::from(w.0));
                    (u64::from(link.fragment_input.0) | (out << 32)).to_le_bytes()
                });
                (ids, fnv(words))
            }
            PassStages::Compute(id) => (vec![(vk::ShaderStageFlags::COMPUTE, *id)], 0),
            PassStages::Unlowered(reason) => bail!("{effect}#{technique}.{variation} is not lowered natively: {reason}"),
        };
        Ok(Self {
            effect: effect.to_owned(),
            technique,
            variation,
            stages: ids.into_iter().map(|(flags, id)| stage_identity(readiness, flags, id)).collect::<Result<_>>()?,
            links,
        })
    }

    /// `(family, ordinal)` of every stage in pipeline order.
    pub(crate) fn stage_keys(&self) -> Vec<(u8, u32)> {
        self.stages.iter().map(|s| (s.family, s.ordinal)).collect()
    }

    /// Check that lowered modules, named `(stage flags, family, ordinal)` in
    /// pipeline order, are exactly this identity's stages.
    pub(crate) fn check_lowered(&self, lowered: impl IntoIterator<Item = (vk::ShaderStageFlags, u8, u32)>) -> Result<()> {
        let lowered: Vec<_> = lowered.into_iter().collect();
        let expected: Vec<_> = self.stages.iter().map(|s| (s.stage(), s.family, s.ordinal)).collect();
        anyhow::ensure!(lowered == expected, "lowered stages {lowered:?} are not the stages {expected:?} of {self}");
        Ok(())
    }
}

/// Lowered modules for one pass identity, in pipeline stage order.
pub(crate) struct StageModules {
    identity: PassIdentity,
    modules: Vec<(StageIdentity, Arc<[u32]>)>,
}

impl StageModules {
    /// `modules` must be the lowered stages of `identity`, in its stage order,
    /// each named by `(stage flags, family, ordinal)`.
    pub(crate) fn new(identity: PassIdentity, modules: Vec<((vk::ShaderStageFlags, u8, u32), Arc<[u32]>)>) -> Result<Self> {
        anyhow::ensure!(modules.len() == identity.stages.len(), "{} lowered modules for {identity}", modules.len());
        let mut out = Vec::with_capacity(modules.len());
        for (stage, ((flags, family, ordinal), words)) in identity.stages.iter().zip(modules) {
            anyhow::ensure!(
                (stage.stage(), stage.family, stage.ordinal) == (flags, family, ordinal),
                "module {flags:?} {family}-{ordinal} is not stage {stage} of {identity}"
            );
            out.push((*stage, words));
        }
        Ok(Self { identity, modules: out })
    }

    pub(crate) fn identity(&self) -> &PassIdentity {
        &self.identity
    }

    /// The modules for `requested`, in its stage order.
    pub(crate) fn resolve(&self, requested: &PassIdentity) -> Result<Vec<(vk::ShaderStageFlags, &[u32])>> {
        admit(&self.identity, requested)?;
        Ok(self.modules.iter().map(|(stage, words)| (stage.stage(), &words[..])).collect())
    }
}

/// Pipeline cache bound to the one pass identity its modules were lowered for.
pub(crate) struct StageBoundPipelines<K, V> {
    identity: PassIdentity,
    entries: HashMap<K, V>,
}

impl<K: Hash + Eq, V> StageBoundPipelines<K, V> {
    pub(crate) fn new(identity: PassIdentity) -> Self {
        Self { identity, entries: HashMap::new() }
    }

    pub(crate) fn identity(&self) -> &PassIdentity {
        &self.identity
    }

    /// The cached pipeline for `key`, only if `requested` is this cache's pass.
    pub(crate) fn get(&self, requested: &PassIdentity, key: &K) -> Result<Option<&V>> {
        admit(&self.identity, requested)?;
        Ok(self.entries.get(key))
    }

    /// Cache `value` for `key`; refuses a pipeline built for another pass.
    pub(crate) fn insert(&mut self, requested: &PassIdentity, key: K, value: V) -> Result<&V> {
        admit(&self.identity, requested)?;
        Ok(self.entries.entry(key).or_insert(value))
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Device retirement: drop every cached pipeline. Returns whether any existed.
    pub(crate) fn retire(&mut self) -> bool {
        let had = !self.entries.is_empty();
        self.entries.clear();
        had
    }
}

/// Whether a request for `requested` may use modules lowered for `lowered`.
pub(crate) fn admit(lowered: &PassIdentity, requested: &PassIdentity) -> Result<()> {
    if lowered == requested {
        return Ok(());
    }
    let stage = lowered
        .stages
        .iter()
        .zip(&requested.stages)
        .find(|(a, b)| a != b)
        .map(|(a, b)| format!("stage {a} != requested {b}"))
        .unwrap_or_else(|| {
            if lowered.stages.len() != requested.stages.len() {
                format!("{} stages != requested {}", lowered.stages.len(), requested.stages.len())
            } else if lowered.links != requested.links {
                "interpolant links differ".into()
            } else {
                "pass selection differs".into()
            }
        });
    bail!("modules lowered for {lowered} cannot serve {requested}: {stage}")
}

// --------------------------------------------------------------- dispositions

/// Why a selected menu pass has no sv-shader/binder pipeline on this tip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuRefusal {
    /// Pixel stage samples through `USER[0]{0x0}[]`: a `RuntimeSamplerArray` of
    /// the global descriptor bank (`pass[+0x54]` <- `[0x0E3BF130]`). Static
    /// chain: the 0x30-byte bank is allocated at `0x0851A346` and published at
    /// `0x0851A35A`; its first V# is built by `0x0135FE50` from
    /// `SamplerDescriptorCpuTable` `[0x0E3BECD0]` (0x800 bytes allocated at
    /// `0x0851A3A0`, published `0x0851A3BB`; V# words from `0x09AC1500`:
    /// 0x80 records, stride 0x10) at `0x0851A4DB..0x0851A53A`. Element `i` is
    /// therefore engine sampler slot `i`, whose engine description is the
    /// state registry's `sampler_for_slot`. No binder owner writes that array
    /// (plus its count SSBO) yet.
    GlobalSamplerArray,
    /// The stage reads a scalar user dword that is no descriptor root and no
    /// vertex table: the `pass[+0x56]` path at `0x0009B5AA` (n6
    /// `decode_graphics_preload`). The dword is listed.
    ValueDword(u16),
    /// The lowered module declares `SampledImageArrayNonUniformIndexing`;
    /// `sv-vkcore::vk_device` does not enable `shaderSampledImageArrayNonUniformIndexing`.
    SampledImageArrayNonUniformIndexing,
    /// Selected by another package's producer; its owner routes it.
    OwnedBy(&'static str),
}

impl fmt::Display for MenuRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MenuRefusal::GlobalSamplerArray => f.write_str("global descriptor-bank sampler array USER[0]{0x0}[] (SamplerDescriptorCpuTable, 0x80 slots) has no binder owner"),
            MenuRefusal::ValueDword(d) => write!(f, "scalar user dword {d} (pass[+0x56] path 0009B5AA) has no decoded producer"),
            MenuRefusal::SampledImageArrayNonUniformIndexing => f.write_str("device does not enable shaderSampledImageArrayNonUniformIndexing"),
            MenuRefusal::OwnedBy(owner) => write!(f, "owned by {owner}"),
        }
    }
}

/// How a selected menu pass reaches Vulkan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuRoute {
    /// sv-shader lowered stages through `binder::SvRoute` at this provider.
    Binder(&'static str),
    /// No sv-shader pipeline; every listed condition must be removed first.
    Refused(&'static [MenuRefusal]),
}

pub(crate) struct MenuPass {
    pub effect: &'static str,
    pub technique: &'static str,
    pub variation: usize,
    /// `(family, ordinal)` in pipeline order (family 0 VS, 1 PS, 5 CS).
    pub stages: &'static [(u8, u32)],
    pub route: MenuRoute,
}

const SF_TEXTURED: &[MenuRefusal] = &[
    MenuRefusal::GlobalSamplerArray,
    MenuRefusal::ValueDword(4),
    MenuRefusal::SampledImageArrayNonUniformIndexing,
];
const DEFERRED: &[MenuRefusal] = &[MenuRefusal::OwnedBy("r56-a5 deferred tiled job 0369E590 -> 062F6D30 (post/startup_deferred_tiled*.rs)")];
const FIRE: &[MenuRefusal] = &[MenuRefusal::OwnedBy("s8 firevolumes stencil (prim/startup_fire_volumes_stencil.rs); VS-only depth pass")];
const SCATTER: &[MenuRefusal] = &[MenuRefusal::OwnedBy("scattering_transmittance_system 06424A26 bind / 06424C25 draw; binder rows open in census/r54-gates-p5.tsv")];
const TERRAIN: &[MenuRefusal] = &[MenuRefusal::OwnedBy("terrain raster/feedback owners (g5, p8): value dwords and buffer_stride push fields")];
const INDIRECTION: &[MenuRefusal] = &[MenuRefusal::OwnedBy("terrain indirection (sched/startup_row181_terrain_indirection.rs): typed-reflection owners")];

macro_rules! pass {
    ($effect:literal, $technique:literal, $variation:literal, [$(($f:literal, $o:literal)),+], $route:expr) => {
        MenuPass { effect: $effect, technique: $technique, variation: $variation, stages: &[$(($f, $o)),+], route: $route }
    };
}

/// Every exactly selected menu pass (r52-v7 contracts) and its host pipeline.
pub(crate) const MENU_PASSES: &[MenuPass] = &[
    // ---- routed through sv-shader + binder (r55-n6; opt-in SKYLINEVICE_SV_MENU_PASSES,
    //      SF_Solid also SKYLINEVICE_SV_SF_SOLID). Hand pipelines remain the default until witnessed.
    pass!("scaleform_shaders_base_text", "SF_Solid", 0, [(0, 188), (1, 187)], MenuRoute::Binder("ui/startup_menu_providers.rs Kind::SfSolid")),
    pass!("scaleform_shaders_base", "SF_VertexEAlpha", 0, [(0, 54), (1, 119)], MenuRoute::Binder("ui/startup_menu_providers.rs Kind::SfVertex")),
    pass!("scaleform_shaders_base2", "SF_BatchVertexCxformEAlpha", 0, [(0, 106), (1, 127)], MenuRoute::Binder("ui/startup_menu_providers.rs Kind::SfBatch")),
    pass!("im", "default_pos_cpv", 0, [(0, 7), (1, 14)], MenuRoute::Binder("ui/startup_menu_providers.rs Kind::Im")),
    pass!("im", "CS_BLIT_COLOUR", 0, [(0, 4), (1, 33)], MenuRoute::Binder("ui/startup_menu_im_rects.rs ImRect::Mode15 (regular blit)")),
    pass!("im", "default_pos_cpv_tex", 0, [(0, 3), (1, 74)], MenuRoute::Binder("ui/startup_menu_im_rects.rs ImRect::Composition (post/startup_composition.rs)")),
    // UI video layer frame-texture quad (081A8A40 via 051D9200; recipes 9/13 select pass 1).
    pass!("bink_script_utils", "bink_script_im", 1, [(0, 3), (1, 84)], MenuRoute::Binder("ui/startup_bink_ui_frame.rs BinkScriptQuadRoute")),
    // ---- Scaleform textured fills: the global sampler bank, value dword 4 and the device feature.
    // The generic binder stays refused for SF_TexTG. Its draw-uniform owner (opt-in, one published
    // sampler slot per draw, admitted by this exact identity) is ui/startup_menu_providers.rs TexturedSvRoute.
    pass!("scaleform_shaders_base", "SF_TexTG", 0, [(0, 42), (1, 87)], MenuRoute::Refused(SF_TEXTURED)),
    pass!("scaleform_shaders_base", "SF_TexTGCxformEAlphaDither", 0, [(0, 48), (1, 103)], MenuRoute::Refused(SF_TEXTURED)),
    pass!("scaleform_shaders_base1", "SF_BatchTexTG", 0, [(0, 92), (1, 87)], MenuRoute::Refused(SF_TEXTURED)),
    // ---- selected by other packages' producers.
    pass!("deferred_tiled", "TiledPixelTechnique", 1, [(0, 154), (1, 344)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "TiledPixelTechnique", 3, [(0, 156), (1, 344)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "TiledPixelTechnique", 5, [(0, 158), (1, 344)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "TiledPixelTechnique", 7, [(0, 160), (1, 344)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "TiledPixelTechnique", 8, [(0, 161), (1, 345)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 2, [(5, 277)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 3, [(5, 278)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 4, [(5, 279)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 6, [(5, 281)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 7, [(5, 282)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 8, [(5, 283)], MenuRoute::Refused(DEFERRED)),
    pass!("deferred_tiled", "ComputeClassificationTechnique", 10, [(5, 285)], MenuRoute::Refused(DEFERRED)),
    pass!("firevolumes", "draw_stencil", 0, [(0, 281)], MenuRoute::Refused(FIRE)),
    pass!("firevolumes", "draw_stencil_checkfalse", 0, [(0, 282)], MenuRoute::Refused(FIRE)),
    pass!("firevolumes", "draw_stencil_checktrue", 0, [(0, 283)], MenuRoute::Refused(FIRE)),
    pass!("scattering_transmittance_system", "ScatteringTransmittanceSystemTechnique", 64, [(0, 2595), (1, 2903)], MenuRoute::Refused(SCATTER)),
    pass!("terrain_virtual_texture", "draw", 0, [(0, 6341), (1, 6100)], MenuRoute::Refused(TERRAIN)),
    pass!("terrain_virtual_texture", "page_update", 1, [(5, 2688)], MenuRoute::Refused(TERRAIN)),
    pass!("terrain_virtual_texture", "page_update", 2, [(5, 2689)], MenuRoute::Refused(TERRAIN)),
    pass!("terrain_virtual_texture", "page_update", 3, [(5, 2690)], MenuRoute::Refused(TERRAIN)),
    pass!("terrain_indirection_texture", "indirection_update", 0, [(5, 2691)], MenuRoute::Refused(INDIRECTION)),
    pass!("terrain_indirection_texture", "indirection_update", 1, [(5, 2692)], MenuRoute::Refused(INDIRECTION)),
    pass!("terrain_indirection_texture", "indirection_update", 2, [(5, 2693)], MenuRoute::Refused(INDIRECTION)),
    pass!("terrain_indirection_texture", "indirection_update", 3, [(5, 2694)], MenuRoute::Refused(INDIRECTION)),
];

/// The disposition of `(effect, technique, variation)`, if it is a selected menu pass.
pub(crate) fn menu_pass(effect: &str, technique: &str, variation: usize) -> Option<&'static MenuPass> {
    MENU_PASSES.iter().find(|p| p.effect == effect && p.technique.eq_ignore_ascii_case(technique) && p.variation == variation)
}

/// The route for `(effect, technique, variation)`; refusals are returned as an
/// error naming every condition, so a caller cannot build a pipeline for them.
pub(crate) fn require_binder_route(effect: &str, technique: &str, variation: usize) -> Result<&'static str> {
    let pass = menu_pass(effect, technique, variation).with_context(|| format!("{effect}/{technique}#{variation} is not a selected menu pass"))?;
    match pass.route {
        MenuRoute::Binder(owner) => Ok(owner),
        MenuRoute::Refused(why) => {
            let text: Vec<String> = why.iter().map(ToString::to_string).collect();
            bail!("{effect}/{technique}#{variation} has no sv-shader pipeline: {}", text.join("; "))
        }
    }
}

/// One row of the registration-time comparison against the mounted FXDB.
#[derive(Debug)]
pub(crate) struct SelectionCheck {
    pub pass: &'static MenuPass,
    pub mounted: Result<PassIdentity, String>,
}

impl SelectionCheck {
    /// Whether the mounted pass links exactly the table's stages.
    pub(crate) fn exact(&self) -> bool {
        self.mounted.as_ref().is_ok_and(|id| id.stage_keys() == self.pass.stages)
    }
}

/// Compare every [`MENU_PASSES`] row with the mounted FXDB (CPU only).
pub(crate) fn check_selection(readiness: &EffectReadiness) -> Vec<SelectionCheck> {
    MENU_PASSES
        .iter()
        .map(|pass| SelectionCheck {
            pass,
            mounted: PassIdentity::mounted(readiness, pass.effect, pass.technique, pass.variation).map_err(|e| format!("{e:#}")),
        })
        .collect()
}

impl fmt::Debug for MenuPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}#{} {:?} {:?}", self.effect, self.technique, self.variation, self.stages, self.route)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(flags: vk::ShaderStageFlags, family: u8, ordinal: u32, code: u64) -> StageIdentity {
        StageIdentity { flags: flags.as_raw(), family, ordinal, header: 0x1000 + u64::from(ordinal), code }
    }

    /// SF_TexTG (VS 42) and SF_BatchTexTG (VS 92) link the same mounted pixel stage 1-87.
    fn tex_tg() -> PassIdentity {
        PassIdentity {
            effect: "scaleform_shaders_base".into(),
            technique: 0,
            variation: 0,
            stages: vec![stage(vk::ShaderStageFlags::VERTEX, 0, 42, 0xa), stage(vk::ShaderStageFlags::FRAGMENT, 1, 87, 0xb)],
            links: 0x42,
        }
    }

    fn batch_tex_tg() -> PassIdentity {
        PassIdentity {
            effect: "scaleform_shaders_base1".into(),
            technique: 0,
            variation: 0,
            stages: vec![stage(vk::ShaderStageFlags::VERTEX, 0, 92, 0xc), stage(vk::ShaderStageFlags::FRAGMENT, 1, 87, 0xb)],
            links: 0x92,
        }
    }

    #[test]
    fn menu_pipeline_rejects_mismatched_stage_identity() {
        let lowered = tex_tg();
        let vs: Arc<[u32]> = Arc::from(vec![0x0723_0203, 42]);
        let ps: Arc<[u32]> = Arc::from(vec![0x0723_0203, 87]);
        let modules = StageModules::new(
            lowered.clone(),
            vec![((vk::ShaderStageFlags::VERTEX, 0, 42), vs.clone()), ((vk::ShaderStageFlags::FRAGMENT, 1, 87), ps.clone())],
        )
        .expect("modules in stage order");
        let mut cache: StageBoundPipelines<u32, &'static str> = StageBoundPipelines::new(lowered.clone());
        cache.insert(&lowered, 7, "SF_TexTG pipeline").expect("own pass caches");

        // Same render-state key, same pixel stage 1-87, different pass: no reuse, no modules.
        let other = batch_tex_tg();
        assert!(cache.get(&other, &7).is_err(), "a pass with another vertex stage must not reuse the cached pipeline");
        assert!(cache.insert(&other, 8, "foreign").is_err(), "a pipeline built for another pass must not be cached here");
        assert!(modules.resolve(&other).is_err(), "modules of 0-42/1-87 must not serve 0-92/1-87");

        // A pixel stage whose bytes changed under the same ordinal (another dump) is a different stage.
        let mut changed = lowered.clone();
        changed.stages[1].code ^= 1;
        assert!(cache.get(&changed, &7).is_err(), "changed stage code must not reuse the cached pipeline");
        // Same stages, different interpolant links: the pixel module was lowered for other inputs.
        let mut relinked = lowered.clone();
        relinked.links ^= 1;
        assert!(modules.resolve(&relinked).is_err(), "other interpolant links must not resolve the lowered pixel module");

        // The exact tuple resolves its cached pipeline and its own modules in stage order.
        assert_eq!(cache.get(&lowered, &7).expect("own pass"), Some(&"SF_TexTG pipeline"));
        assert_eq!(cache.len(), 1);
        let resolved = modules.resolve(&lowered).expect("own pass resolves");
        assert_eq!(resolved.len(), 2);
        assert_eq!((resolved[0].0, resolved[0].1), (vk::ShaderStageFlags::VERTEX, &vs[..]));
        assert_eq!((resolved[1].0, resolved[1].1), (vk::ShaderStageFlags::FRAGMENT, &ps[..]));

        // Modules handed over out of stage order are refused at construction.
        assert!(StageModules::new(lowered, vec![((vk::ShaderStageFlags::FRAGMENT, 1, 87), ps), ((vk::ShaderStageFlags::VERTEX, 0, 42), vs)]).is_err());
    }
}
