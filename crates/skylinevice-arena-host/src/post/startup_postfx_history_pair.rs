//! One-texel postfx history images, their retained aliases and title retirement.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_stream_bridge::stream_upload::{
    EagerTexture, EagerTextureDesc, EagerTextureKind, EagerTextureMip
};
use sv_stream_bridge::startup_eager_texture_host::realize_eager_texture_with_usage;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static ROOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailRow179FirstPostFxHistoryRoot") + 0x10000);
static ALIASES: std::sync::LazyLock<[usize; 2]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("PostfxHistoryPairAlias0") + 0x10000), (sv_core::sym!("PostfxHistoryPairAlias1") + 0x10000)]);
static VIEW_FLAGS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostfxHistoryPairViewFlags") + 0x10000);
const FORMAT: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
const EXTENT: vk::Extent3D = vk::Extent3D {
    width: 1,
    height: 1,
    depth: 1,
};

struct History {
    image: usize,
    roots: [Option<Arc<EagerTexture>>; 2],
    aliases: Option<[Arc<EagerTexture>; 2]>,
}

static HISTORY: Mutex<Option<History>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_postfx_history_native: AtomicU8 = AtomicU8::new(0);

unsafe fn qword(image: *const u8, offset: usize) -> usize {
    unsafe { image.add(offset).cast::<usize>().read_unaligned() }
}

fn allocate(seed: &[u8]) -> Result<EagerTexture> {
    realize_eager_texture_with_usage(
        EagerTextureDesc {
            format: FORMAT,
            components: vk::ComponentMapping::default(),
            kind: EagerTextureKind::D2,
            extent: EXTENT,
            array_layers: 1,
            mip_levels: 1,
        },
        &[EagerTextureMip {
            extent: EXTENT,
            bytes: seed,
        }],
        vk::ImageUsageFlags::COLOR_ATTACHMENT,
    )
}

fn allocation_failed(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// 0 replays the original producer, 1 reaches the real caller successor,
/// 2 diagnoses an unsupported path, and 3 takes the stock allocation diagnostic.
/// The opcode-checked gateway supplies the original 16-byte source from RDI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_postfx_history_pair(
    image: *const u8,
    source: *const u8,
) -> u32 {
    effect_bridge_result("startup postfx history pair", || {
        ensure!(!image.is_null() && !source.is_null(), "missing history constructor inputs");
        let mut state = HISTORY.lock().map_err(|_| anyhow::anyhow!("history owner lock poisoned"))?;
        let guest = unsafe { [qword(image, (*ROOTS)), qword(image, (*ROOTS) + 8)] };
        if guest.into_iter().any(|root| root != 0) {
            if state.is_some() {
                sv_core::startup_guard_log::observe_once("postfx history stock roots beside native", guest[0] as u64, || {
                    format!("postfx history roots {guest:#x?} published while native history exists; original producer runs")
                });
            }
            return Ok(0);
        }
        if state.is_some() {
            // Recorded uses retain their own Arcs; the reconstruction replaces the pair.
            sv_core::startup_guard_log::observe_once("postfx history reconstructed", 0, || {
                "postfx history pair constructed again before retirement; native pair replaced".into()
            });
        }
        let seed = unsafe { std::slice::from_raw_parts(source, 16) };
        let owner = state.insert(History {
            image: image.addr(),
            roots: Default::default(),
            aliases: None,
        });
        skylinevice_startup_postfx_history_native.store(1, Ordering::Release);
        for (index, root) in owner.roots.iter_mut().enumerate() {
            match allocate(seed) {
                Ok(texture) => *root = Some(Arc::new(texture)),
                Err(error) if allocation_failed(&error) => {
                    eprintln!("SkylineVice postfx history slot {index} allocation returned null: {error:#}");
                    return Ok(3);
                }
                Err(error) => return Err(error).with_context(|| format!("realize postfx history slot {index}")),
            }
        }
        eprintln!("SkylineVice uploaded two independent 1x1 RGBA32F postfx history images");
        Ok(1)
    }).unwrap_or(2)
}

/// Native roots model the exact stock policy-two backing whose +10 bit 0x10
/// makes 03868B60 retain it without allocating a companion.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bind_startup_postfx_history_views(image: *mut u8) -> u32 {
    effect_bridge_result("bind startup postfx history", || {
        ensure!(!image.is_null(), "missing title image");
        let mut state = HISTORY
            .lock()
            .map_err(|_| anyhow::anyhow!("history owner lock poisoned"))?;
        let Some(owner) = state.as_mut() else {
            return Ok(0);
        };
        if !unsafe { ALIASES.iter().all(|&at| qword(image, at) == 0 && qword(image, at + 8) == 0) } {
            sv_core::startup_guard_log::observe_once("postfx history legacy aliases", 0, || {
                "legacy postfx history aliases already bound; native views retained".into()
            });
        }
        let [Some(a), Some(b)] = &owner.roots else {
            anyhow::bail!("postfx history bind requires both stock roots");
        };
        owner.aliases = Some([Arc::clone(a), Arc::clone(b)]);
        unsafe {
            image.add(*VIEW_FLAGS).write(0);
            image.add((*VIEW_FLAGS) + 1).write(0);
        }
        eprintln!(
            "SkylineVice retained two postfx history views from their existing image backings"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// Retained read/attachment bindings, indexed by the real title rotation.
/// The recorder keeps both through submission and transitions the write image
/// from its current layout before the actual color pass.
pub(crate) fn postfx_history_views(image: usize) -> Option<[Arc<EagerTexture>; 2]> {
    HISTORY
        .lock()
        .ok()?
        .as_ref()
        .filter(|owner| owner.image == image)?
        .aliases
        .clone()
}

/// Run only before the original release of the corresponding guest records.
/// Return 0 replays original release, and 2 diagnoses a mismatched native owner.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_postfx_history(
    _image: *const u8,
    site: usize,
) -> u32 {
    effect_bridge_result("retire postfx history", || {
        let mut state = HISTORY
            .lock()
            .map_err(|_| anyhow::anyhow!("history owner lock poisoned"))?;
        let Some(owner) = state.as_mut() else {
            return Ok(0);
        };
        match site {
            site if site == sv_core::sym!("RetireRetailRow179HistoryViewReferences") => owner.aliases = None,
            site if site == sv_core::sym!("Row179PostfxHistoryRow179PostfxHistoryAnchor5") => owner.roots = Default::default(),
            _ => anyhow::bail!("unknown postfx history retirement site {site:#x}"),
        }
        if owner.roots.iter().all(Option::is_none) && owner.aliases.is_none() {
            *state = None;
            skylinevice_startup_postfx_history_native.store(0, Ordering::Release);
        }
        Ok(0)
    })
    .unwrap_or(2)
}
