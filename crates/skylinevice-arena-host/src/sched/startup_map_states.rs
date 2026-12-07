//! Renderer-owned CPU state keys for the main-thread map initializer.
use std::sync::LazyLock;
use crate::sched::renderer_banks::with_startup_map_states;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_map_effects::{MapEffect, map_effect};
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
pub(crate) use crate::startup_vk_map_state_keys::{MapColorKey, MapDepthStencilKey};
use std::sync::Arc;

fn map_ready() -> usize {
    sv_core::sym!("RetailModeTwoMapReadyByte") + 0x10000
}
fn stencil_masks() -> usize {
    sv_core::sym!("MapStatesStencilMasks") + 0x10000
}
static LEGACY_EFFECTS: LazyLock<[usize; 3]> = LazyLock::new(|| [sv_core::sym!("RetailUiMapEffect") + 0x10000, sv_core::sym!("RetailMinimapEffect") + 0x10000, sv_core::sym!("RetailMinimapInteriorEffect") + 0x10000]);

pub(crate) struct MapStates {
    image: usize,
    catalog: Arc<EffectReadiness>,
    colors: Vec<MapColorKey>,
    depth_stencils: Vec<MapDepthStencilKey>,
    color_slots: [usize; 7],
    depth_slots: [usize; 6],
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
            unsafe { image.add(map_ready()).read() } == 0,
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
                    .add(stencil_masks())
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
    MapColorKey::from_engine_bytes(key)
}

static COLOR_KEYS: LazyLock<[(u32, MapColorKey); 7]> = LazyLock::new(|| [
    (
        sv_core::sym!("MapStatesCell0AF09BC6") as u32,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01, 0x08],
            0x0f,
        ),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BC4") as u32,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x02, 0x02, 0x04, 0x02, 0x02, 0x04, 0x08],
            0x0f,
        ),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BC2") as u32,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x05, 0x06, 0x01, 0x05, 0x06, 0x01, 0x07],
            0x0f,
        ),
    ),
    (
        sv_core::sym!("RetailImRectangleColorRecipeId") as u32,
        color_key(
            [0x00, 0x00, 0x00, 0x00],
            [0x01, 0x07, 0x08, 0x01, 0x07, 0x08, 0x01, 0x07],
            0x0f,
        ),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BCA") as u32,
        color_key(
            [0x00, 0x01, 0x00, 0x00],
            [0x01, 0x05, 0x06, 0x01, 0x02, 0x02, 0x05, 0x0f],
            0x0f,
        ),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BCC") as u32,
        color_key(
            [0x00, 0x01, 0x00, 0x00],
            [0x01, 0x05, 0x06, 0x01, 0x02, 0x02, 0x01, 0x0f],
            0x0f,
        ),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BCE") as u32,
        color_key(
            [0x00, 0x01, 0x00, 0x00],
            [0x00, 0x05, 0x06, 0x01, 0x02, 0x02, 0x01, 0x00],
            0x00,
        ),
    ),
]);

static DEPTH_KEYS: LazyLock<[(u32, MapDepthStencilKey); 6]> = LazyLock::new(|| [
    (
        sv_core::sym!("MapStatesCell0AF09BD0") as u32,
        MapDepthStencilKey::from_engine_bytes([
            0x01, 0x01, 0x07, 0x01, 0x40, 0x40, 0x01, 0x01, 0x03, 0x08, 0x01, 0x01, 0x03, 0x08,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BD2") as u32,
        MapDepthStencilKey::from_engine_bytes([
            0x01, 0x01, 0x08, 0x00, 0x40, 0x40, 0x01, 0x01, 0x03, 0x08, 0x01, 0x01, 0x03, 0x08,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BD4") as u32,
        MapDepthStencilKey::from_engine_bytes([
            0x00, 0x00, 0x01, 0x01, 0xff, 0xff, 0x01, 0x01, 0x03, 0x06, 0x01, 0x01, 0x03, 0x06,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BD6") as u32,
        MapDepthStencilKey::from_engine_bytes([
            0x00, 0x00, 0x01, 0x01, 0xff, 0xff, 0x01, 0x01, 0x01, 0x03, 0x01, 0x01, 0x01, 0x03,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BDA") as u32,
        MapDepthStencilKey::from_engine_bytes([
            0x00, 0x00, 0x01, 0x00, 0xff, 0xff, 0x01, 0x01, 0x01, 0x03, 0x01, 0x01, 0x01, 0x03,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
    (
        sv_core::sym!("MapStatesCell0AF09BD8") as u32,
        MapDepthStencilKey::from_engine_bytes([
            0x00, 0x00, 0x01, 0x01, 0x80, 0x00, 0x01, 0x01, 0x01, 0x04, 0x01, 0x01, 0x01, 0x04,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01,
        ]),
    ),
]);
