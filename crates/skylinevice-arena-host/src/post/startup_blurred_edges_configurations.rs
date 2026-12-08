//! CPU keys from the BlurredEdges callback registered at ELF 0252276A.

use crate::startup_post_services::PostArchive;
use crate::startup_im_archive::IM_POST_PRESENT_TECHNIQUES;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_effects::startup_effect_db::name_hash;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use crate::startup_blurred_edges::{BlurredEdges, blurred_edges};
use sv_effects::startup_default_tail::{ColorBlend, ColorRecipe, RecipeRegistration};
use sv_effects::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

static RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("BlurredEdgesConfigurationsReceiver") + 0x10000);
static STOCK_IM: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailLateImRecipeEffect") + 0x10000);
static FORMAT_LANE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("BlurredEdgesConfigurationsFormatLane") + 0x10000);
static VERTEX_DESTINATION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailImRectangleVertexRecipeOwner"));
const FORMATS: [vk::Format; 2] = [
    vk::Format::A2B10G10R10_UNORM_PACK32,
    vk::Format::B10G11R11_UFLOAT_PACK32,
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Typed inputs for the guarded draw consumers.
pub(crate) struct GraphicsKey {
    pub(crate) selector: u8,
    pub(crate) pass: usize,
    pub(crate) stages: [StageId; 2],
    pub(crate) vertex_words: Option<&'static [u32]>,
    pub(super) color: StartupColorState,
    pub(crate) depth: DepthOnlyState,
    pub(crate) raster: RasterPreset,
    pub(crate) color_format: vk::Format,
    pub(crate) flags: u16,
}

pub(crate) struct BlurredEdgesConfigurations {
    effect_keys: [[GraphicsKey; 2]; 4],
    #[allow(dead_code)] // These two cache calls have no retained guest result.
    immediate_keys: [GraphicsKey; 2],
    immediate_readiness: Arc<EffectReadiness>,
    selected_lane: usize,
}

fn make_keys(
    readiness: &EffectReadiness,
    effect: &EffectReadinessEntry,
    selector: u8,
    vertex_words: Option<&'static [u32]>,
    flags: u16,
) -> Result<[GraphicsKey; 2]> {
    ensure!(selector != u8::MAX, "missing mandatory graphics selector");
    let selector_row = effect
        .techniques
        .get(usize::from(selector))
        .context("invalid graphics selector")?;
    let pass = effect
        .pass(usize::from(selector), 0)
        .context("missing base graphics pass")?;
    ensure!(
        pass.ordinal == ((selector_row.word >> 15) & 0x1ff) as usize
            && readiness.catalog().bytes()[pass.record.start + 10] & 15 == 0,
        "unexpected pass selection or fixed-state override"
    );
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = pass.stages
    else {
        anyhow::bail!("graphics pass has no complete stage pair");
    };
    Ok(FORMATS.map(|color_format| GraphicsKey {
        selector,
        pass: pass.ordinal,
        stages: [vertex, fragment],
        vertex_words,
        color: crate::startup_post_services::startup_color_state_from_recipe(ColorRecipe {
            target_blend: [ColorBlend::Disabled; 8],
            target_write_mask: [0xf; 8],
        }),
        depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
        raster: RETAIL_RASTER_DEFAULTS[1],
        color_format,
        flags,
    }))
}

impl BlurredEdgesConfigurations {
    fn prepare(
        owner: &BlurredEdges,
        archive: &PostArchive<'_>,
        selected_lane: usize,
    ) -> Result<Self> {
        let effect = owner
            .readiness
            .effect("BlurredEdges")
            .context("missing BlurredEdges")?;
        let [downsample, upsample, zoom, copy] = owner
            .selectors
            .map(|selector| make_keys(&owner.readiness, effect, selector, None, 0x0400));
        let effect_keys = [downsample?, upsample?, zoom?, copy?];

        let effects = archive.composition.effects.as_ref().context("missing initial FXDB")?;
        let im = archive
            .composition.im
            .as_ref()
            .context("missing native immediate effect")?;
        let post = im
            .post_present
            .as_ref()
            .context("missing post-present immediate selectors")?;
        let im_effect = effects
            .readiness
            .effect("im")
            .context("missing mounted immediate effect")?;
        let selector = post.techniques[1].context("missing immediate selector 1")?;
        let technique = im_effect
            .techniques
            .get(selector)
            .context("invalid immediate selector 1")?;
        let bytes = effects.readiness.catalog().bytes();
        ensure!(
            im.ordinal == im_effect.ordinal
                && name_hash(&bytes[technique.name.clone()]) == IM_POST_PRESENT_TECHNIQUES[1],
            "immediate selection changed for BlurredEdges warmup"
        );
        let tail = archive
            .composition.default_tail
            .as_ref()
            .context("missing default vertex declarations")?;
        let (_, slot) = tail
            .vertex_slots
            .iter()
            .find(|&&(destination, _)| destination == (*VERTEX_DESTINATION) as u32)
            .context("missing immediate vertex declaration slot")?;
        let vertex_words = im
            .recipes
            .get(*slot)
            .copied()
            .context("missing immediate vertex words")?;
        ensure!(
            tail.prepared.registrations().iter().any(|entry| matches!(
                entry,
                RecipeRegistration::Vertex { destination, key }
                    if *destination == (*VERTEX_DESTINATION) as u32 && key.words == vertex_words
            )),
            "immediate vertex declaration changed"
        );
        let immediate_keys = make_keys(
            &effects.readiness,
            im_effect,
            u8::try_from(selector)?,
            Some(vertex_words),
            0x1100,
        )?;
        Ok(Self {
            effect_keys,
            immediate_keys,
            immediate_readiness: Arc::clone(&effects.readiness),
            selected_lane,
        })
    }

    #[expect(dead_code, reason = "the first BlurredEdges binds remain guarded")]
    pub(crate) fn selected(&self, slot: usize) -> Option<&GraphicsKey> {
        self.effect_keys.get(slot)?.get(self.selected_lane)
    }
}

/// # Safety
/// The byte-checked hook at ELF 02529042 supplies the mapped image and RBX.
/// 0 replays the original loads, 1 rejoins the stock cookie at 025291C7 and
/// 2 diagnoses invalid native inputs. 02522580 still installs the callback.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_blurred_edges_configurations(
    image: *const u8,
    receiver: usize,
) -> u32 {
    effect_bridge_result("BlurredEdges configurations", || {
        ensure!(!image.is_null(), "missing BlurredEdges image");
        if image.addr().checked_add(*RECEIVER) != Some(receiver) {
            return Ok(0);
        }
        let read = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let owner = blurred_edges(image.addr())?;
        if read((*RECEIVER) + 8) != 0 {
            if owner.is_some() {
                sv_core::startup_guard_log::observe_once("BlurredEdges legacy configuration beside native", 0, || {
                    "BlurredEdges receiver already has a legacy effect; original loads run".into()
                });
            }
            return Ok(0);
        }
        let owner = owner.context("missing BlurredEdges declaration for the installed callback")?;
        let live_selectors = unsafe { image.add((*RECEIVER) + 0x10).cast::<[u8; 4]>().read_unaligned() };
        if read(*STOCK_IM) != 0
            || live_selectors != owner.selectors
            || !(0x18..0x38).step_by(8).all(|offset| read((*RECEIVER) + offset) == 0)
        {
            sv_core::startup_guard_log::observe_once("BlurredEdges configuration receiver state", u64::from(u32::from_le_bytes(live_selectors)), || {
                format!(
                    "BlurredEdges configurations: selectors {live_selectors:02x?} (native {:02x?}), im owner {:#x}, legacy slots {:#x?}; native keys retained",
                    owner.selectors,
                    read(*STOCK_IM),
                    (0x18..0x38).step_by(8).map(|offset| read((*RECEIVER) + offset)).collect::<Vec<_>>()
                )
            });
        }
        let lane = usize::from(unsafe { image.add(*FORMAT_LANE).read() } != 0);
        crate::startup_post_services::with_archive(|archive| {
        let archive = archive.context("missing archive owner")?;
        let mut published = owner.configurations.lock().ok().context("BlurredEdges configurations lock poisoned")?;
        let effects = archive.composition.effects.as_ref().context("missing initial FXDB during warm BlurredEdges callback")?;
        if published.as_ref().is_some_and(|previous| !Arc::ptr_eq(&previous.immediate_readiness, &effects.readiness)) {
            sv_core::startup_guard_log::observe_once("BlurredEdges immediate generation", 0, || {
                "immediate FXDB generation changed before BlurredEdges retirement; configurations rebuilt".into()
            });
            *published = None;
        }
        if let Some(previous) = published.as_mut() {
            previous.selected_lane = lane;
        } else {
            *published = Some(BlurredEdgesConfigurations::prepare(&owner, &archive, lane)?);
            eprintln!("SkylineVice retained eight BlurredEdges CPU keys and two im warmups, selected lane {lane}");
        }
        Ok(1)
        })
    })
    .unwrap_or(2)
}
