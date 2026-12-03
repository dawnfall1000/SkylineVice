//! Renderer-owned CPU state keys for the main-thread map initializer.
use crate::renderer_memory::with_startup_map_states;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_map_effects::{MapEffect, map_effect};
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

const MAP_READY: usize = 0x0af1_9d30;
const STENCIL_MASKS: usize = 0x0af1_9b78;
const LEGACY_EFFECTS: [usize; 3] = [0x0af1_9b58, 0x0af1_9b60, 0x0af1_9b68];

/// Exact engine color key. Slot zero contains the shared equation unless
/// independent targets are enabled. Lower against the attachment contract at draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MapColorKey([u8; 68]);

/// Exact engine depth/stencil key, including both faces and the producer's masks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MapDepthStencilKey([u8; 24]);

impl MapColorKey {
    pub(crate) const fn from_engine_bytes(bytes: [u8; 68]) -> Self {
        Self(bytes)
    }

    /// State before the draw's attachment/channel and shader-export masks.
    pub(crate) fn attachment(&self, slot: usize) -> Option<vk::PipelineColorBlendAttachmentState> {
        if slot >= 8 {
            return None;
        }
        let target = if self.0[1] == 0 { 0 } else { slot };
        let row: &[u8; 8] = self.0[4 + target * 8..][..8].try_into().ok()?;
        let mut state = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(row[7])));
        if row[0] != 0 {
            state = state
                .blend_enable(true)
                .src_color_blend_factor(blend_factor(row[1])?)
                .dst_color_blend_factor(blend_factor(row[2])?)
                .color_blend_op(blend_op(row[3])?)
                .src_alpha_blend_factor(blend_factor(row[4])?)
                .dst_alpha_blend_factor(blend_factor(row[5])?)
                .alpha_blend_op(blend_op(row[6])?);
        }
        Some(state)
    }
}

fn blend_factor(code: u8) -> Option<vk::BlendFactor> {
    // The four retail factor tables agree for codes in the admitted map keys.
    use vk::BlendFactor as F;
    Some(match code {
        1 => F::ZERO,
        2 => F::ONE,
        3 => F::SRC_COLOR,
        4 => F::ONE_MINUS_SRC_COLOR,
        5 => F::SRC_ALPHA,
        6 => F::ONE_MINUS_SRC_ALPHA,
        7 => F::DST_ALPHA,
        8 => F::ONE_MINUS_DST_ALPHA,
        _ => return None,
    })
}

fn blend_op(code: u8) -> Option<vk::BlendOp> {
    Some(match code {
        1 => vk::BlendOp::ADD,
        2 => vk::BlendOp::SUBTRACT,
        3 => vk::BlendOp::REVERSE_SUBTRACT,
        4 => vk::BlendOp::MIN,
        5 => vk::BlendOp::MAX,
        _ => return None,
    })
}

impl MapDepthStencilKey {
    pub(crate) const fn from_engine_bytes(bytes: [u8; 24]) -> Self {
        Self(bytes)
    }

    /// All six map presets use the same stencil state on both faces. The
    /// draw supplies the actual test reference separately from the recipe.
    pub(crate) fn state(
        &self,
        reference: u8,
    ) -> Option<vk::PipelineDepthStencilStateCreateInfo<'static>> {
        let key = self.0;
        let pass = match key[8] {
            1 => vk::StencilOp::KEEP,
            3 => vk::StencilOp::REPLACE,
            _ => return None,
        };
        let stencil = vk::StencilOpState::default()
            .fail_op(vk::StencilOp::KEEP)
            .pass_op(pass)
            .depth_fail_op(vk::StencilOp::KEEP)
            .compare_op(vk::CompareOp::from_raw(i32::from(key[9]) - 1))
            .compare_mask(u32::from(key[4]))
            .write_mask(u32::from(key[5]))
            .reference(u32::from(reference));
        Some(
            vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(key[0] != 0)
                .depth_write_enable(key[1] != 0)
                .depth_compare_op(vk::CompareOp::from_raw(i32::from(key[2]) - 1))
                .stencil_test_enable(key[3] != 0)
                .front(stencil)
                .back(stencil),
        )
    }
}

pub(crate) struct MapStates {
    image: usize,
    catalog: Arc<EffectReadiness>,
    colors: Vec<MapColorKey>,
    depth_stencils: Vec<MapDepthStencilKey>,
    color_slots: [usize; COLOR_KEYS.len()],
    depth_slots: [usize; DEPTH_KEYS.len()],
}

impl MapStates {
    fn new(image: usize, catalog: Arc<EffectReadiness>) -> Result<Self> {
        ensure!(
            COLOR_KEYS
                .iter()
                .all(|(_, key)| (0..8).all(|slot| key.attachment(slot).is_some()))
                && DEPTH_KEYS.iter().all(|(_, key)| key.state(0).is_some()),
            "map state contains an unsupported field"
        );
        let mut colors = Vec::new();
        let mut depth_stencils = Vec::new();
        colors
            .try_reserve_exact(COLOR_KEYS.len())
            .context("allocate map color keys")?;
        depth_stencils
            .try_reserve_exact(DEPTH_KEYS.len())
            .context("allocate map depth/stencil keys")?;
        let color_slots = COLOR_KEYS.map(|(_, key)| intern(&mut colors, key));
        let depth_slots = DEPTH_KEYS.map(|(_, key)| intern(&mut depth_stencils, key));
        Ok(Self {
            image,
            catalog,
            colors,
            depth_stencils,
            color_slots,
            depth_slots,
        })
    }

    pub(crate) fn color(&self, elf_global: u32) -> Option<&MapColorKey> {
        let publication = COLOR_KEYS
            .iter()
            .position(|&(site, _)| site == elf_global)?;
        self.colors.get(self.color_slots[publication])
    }

    pub(crate) fn depth_stencil(&self, elf_global: u32) -> Option<&MapDepthStencilKey> {
        let publication = DEPTH_KEYS
            .iter()
            .position(|&(site, _)| site == elf_global)?;
        self.depth_stencils.get(self.depth_slots[publication])
    }
}

fn intern<K: Eq>(keys: &mut Vec<K>, key: K) -> usize {
    if let Some(slot) = keys.iter().position(|existing| *existing == key) {
        return slot;
    }
    let slot = keys.len();
    keys.push(key);
    slot
}

/// A consumer keeps the renderer's CPU owner alive independently of publication.
pub(crate) fn map_states() -> Result<Arc<MapStates>> {
    with_startup_map_states(|slot| slot.as_ref().cloned().context("missing map state owner"))
}

/// 0 replays the legacy block, 1 rejoins at ELF 0363CEDD, 2 rejects use.
/// The title still executes its conditional object releases and archive query.
///
/// # Safety
/// The checked ELF 0363CB88 bridge must supply its live, writable mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_states(image: *mut u8) -> u32 {
    effect_bridge_result("startup map states", || {
        ensure!(!image.is_null(), "missing guarded map image");
        ensure!(
            unsafe { image.add(MAP_READY).read() } == 0,
            "map startup already complete"
        );
        if LEGACY_EFFECTS
            .into_iter()
            .any(|rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() != 0 })
        {
            return Ok(0);
        }
        let catalog = map_effect(MapEffect::UiMap)?;
        with_startup_map_states(|slot| {
            ensure!(
                COLOR_KEYS
                    .iter()
                    .map(|(global, _)| *global)
                    .chain(DEPTH_KEYS.iter().map(|(global, _)| *global))
                    .all(|global| unsafe {
                        let rva = global as usize + 0x10000;
                        image.add(rva).cast::<u16>().read_unaligned() == 0
                    }),
                "map fixed-state slots already contain legacy identities"
            );
            if let Some(owner) = slot {
                ensure!(
                    owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &catalog),
                    "map state generation changed"
                );
            } else {
                *slot = Some(Arc::new(MapStates::new(image.addr(), catalog)?));
            }
            // ELF 0363CD8C publishes these masks independently of the interner.
            unsafe {
                image
                    .add(STENCIL_MASKS)
                    .cast::<u16>()
                    .write_unaligned(0x8040)
            };
            Ok(1)
        })
    })
    .unwrap_or(2)
}

// Targets 1..7 use the stock disabled equation; targets 1's write mask varies.
const fn color_key(header: [u8; 4], first: [u8; 8], second_mask: u8) -> MapColorKey {
    let disabled = [0, 2, 1, 1, 2, 1, 1, 15];
    let mut key = [0; 68];
    let mut i = 0;
    while i < 68 {
        key[i] = if i < 4 {
            header[i]
        } else if i < 12 {
            first[i - 4]
        } else {
            disabled[(i - 4) % 8]
        };
        i += 1;
    }
    key[19] = second_mask;
    MapColorKey(key)
}

const COLOR_KEYS: [(u32, MapColorKey); 7] = [
    (
        0x0af0_9bc6,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01, 0x08],
            0x0f,
        ),
    ),
    (
        0x0af0_9bc4,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x02, 0x02, 0x04, 0x02, 0x02, 0x04, 0x08],
            0x0f,
        ),
    ),
    (
        0x0af0_9bc2,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x05, 0x06, 0x01, 0x05, 0x06, 0x01, 0x07],
            0x0f,
        ),
    ),
    (
        0x0af0_9bc8,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x07, 0x08, 0x01, 0x07, 0x08, 0x01, 0x07],
            0x0f,
        ),
    ),
    (
        0x0af0_9bca,
        color_key(
            [0x00, 0x01, 0x00, 0x00],
            [0x01, 0x05, 0x06, 0x01, 0x02, 0x02, 0x05, 0x0f],
            0x0f,
        ),
    ),
    (
        0x0af0_9bcc,
        color_key(
            [0x00, 0x01, 0x00, 0x00],
            [0x01, 0x05, 0x06, 0x01, 0x02, 0x02, 0x01, 0x0f],
            0x0f,
        ),
    ),
    (
        0x0af0_9bce,
        color_key(
            [0x00, 0x01, 0x00, 0x00],
            [0x00, 0x05, 0x06, 0x01, 0x02, 0x02, 0x01, 0x00],
            0x00,
        ),
    ),
];

const DEPTH_KEYS: [(u32, MapDepthStencilKey); 6] = [
    (
        0x0af0_9bd0,
        MapDepthStencilKey([
            0x01, 0x01, 0x07, 0x01, 0x40, 0x40, 0x01, 0x01, 0x03, 0x08, 0x01, 0x01, 0x03, 0x08,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        0x0af0_9bd2,
        MapDepthStencilKey([
            0x01, 0x01, 0x08, 0x00, 0x40, 0x40, 0x01, 0x01, 0x03, 0x08, 0x01, 0x01, 0x03, 0x08,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        0x0af0_9bd4,
        MapDepthStencilKey([
            0x00, 0x00, 0x01, 0x01, 0xff, 0xff, 0x01, 0x01, 0x03, 0x06, 0x01, 0x01, 0x03, 0x06,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        0x0af0_9bd6,
        MapDepthStencilKey([
            0x00, 0x00, 0x01, 0x01, 0xff, 0xff, 0x01, 0x01, 0x01, 0x03, 0x01, 0x01, 0x01, 0x03,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        0x0af0_9bda,
        MapDepthStencilKey([
            0x00, 0x00, 0x01, 0x00, 0xff, 0xff, 0x01, 0x01, 0x01, 0x03, 0x01, 0x01, 0x01, 0x03,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        0x0af0_9bd8,
        MapDepthStencilKey([
            0x00, 0x00, 0x01, 0x01, 0x80, 0x00, 0x01, 0x01, 0x01, 0x04, 0x01, 0x01, 0x01, 0x04,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
];
