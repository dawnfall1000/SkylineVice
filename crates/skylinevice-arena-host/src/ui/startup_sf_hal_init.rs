//! Scaleform render HAL initialisation without a console render context.
//!
//! Root cause (r78, boots r78g..r78n): the PS5 HAL `InitHAL` (ELF `02F37A00`,
//! callers `040A7B0E` / `040A7CFF`) passes its first five steps and fails at
//! step six, `02F37B64 call 02C16B20` (mesh-cache initialise, `this` =
//! `HAL+0x9BA8`, RSI = `[HAL+0x9BA0]`, RDX = `HAL+0x11C8`). `02C16B29 test
//! rsi,rsi / je 02C16BCF` refuses the null console context, the teardown
//! `08CF6BF0` runs and `InitHAL` takes `02F37C77` (`or [rbx+5C],1`, shutdown
//! `08CF6570`). The HAL state word stays 0, so the ordered ring never runs.
//!
//! `[HAL+0x9BA0]` is the per-thread AGC command context (`InitHAL` copies
//! `HALInitParams+0x38`; `018E4AAD` re-publishes the thread cell
//! `[fs:0-0x28]` every frame, and `018E4B28` copies it into the mesh cache at
//! `+0xB0`). The native build keeps that console slot null on purpose.
//!
//! What the mesh cache does with the context (static map, r78):
//! * `02C16B20` only null-tests it and stores it at `+0xB0` (`+0xB8` = the
//!   vertex-format interner `HAL+0x11C8`).
//! * Page lock `0133C8B0` / packer `02FE2440` pass `+0xB0` to the page map
//!   `0133C980` with mode 0: mode 0 never reads it (CPU map through the
//!   shared mapper `0133D230` on the page's count/stride owner).
//! * Page unlock `02547D30` passes it to `02547DA0` with mode 0: only mode 1
//!   (DMA copy through `RendererCopyRegion`) reads it.
//! * Re-configuration `08CF8DA0` uses `+0xB0 != 0` as "initialised": with a
//!   context it rebuilds the CPU staging and pages, without one it only
//!   stores the parameters (both pre-init calls at `040A7ADF` / `040A7CCD`).
//!
//! The storage the step creates is real and is not produced here:
//! * CPU staging `02C16BF0` (title heap, stock).
//! * The generated quad stream `02C16C50 -> IndexBuffer_Create(144, 12, 0,
//!   span, 1, 0)`: its backing is the shared count/stride owner
//!   (`sv_prim::startup_prim_misc` seed lane, shape `GeneratedQuad`), a
//!   host-visible Vulkan vertex buffer keyed by the engine object.
//! * Vertex/index pages `02C169E0 -> 02C20730 / 02C20500` (3/4 and 1/4 of
//!   `[mesh+0x20]`, flags 1 / 2, no view): stock CPU backing; the Vulkan side
//!   of every published page range is `startup_ui_cache_mirror`.
//!
//! The native owner therefore replaces only the console-context precondition:
//! it binds the mesh cache to the native renderer (the device must exist),
//! leaves `+0xB0` null, and lets the original body decide success from the
//! real allocations. Every original failure path is kept.

#![allow(unexpected_cfgs)]

use std::sync::Mutex;

use anyhow::{Context, Result, bail, ensure};

/// Offsets inside the PS5 HAL (`ConstructRetailScaleformHal` 03F78D00).
pub(crate) const HAL_FLAGS: usize = 0x5C;
pub(crate) const HAL_CONTEXT: usize = 0x9BA0;
pub(crate) const HAL_MESH_CACHE: usize = 0x9BA8;
pub(crate) const HAL_FORMAT_INTERNER: usize = 0x11C8;
/// Offsets inside the mesh cache (`ConstructRetailScaleformHalMeshCache` 03F79210).
pub(crate) const MESH_CONTEXT: usize = 0xB0;
pub(crate) const MESH_FORMATS: usize = 0xB8;
pub(crate) const MESH_HEAP: usize = 0x10;
pub(crate) const MESH_PAGE_BYTES: usize = 0x20;

/// Bridge statuses (thunk protocol).
pub(crate) const NOT_ADMITTED: u32 = 0;
pub(crate) const NATIVE: u32 = 1;
pub(crate) const STOP: u32 = 2;
pub(crate) const ORIGINAL_FAILURE: u32 = 3;

/// Bridge operations.
pub(crate) const OP_ADMIT: u32 = 0;
pub(crate) const OP_PARAMS: u32 = 1;
pub(crate) const OP_FRONTIER: u32 = 2;

/// Title identities resolved for one image (live = image + ELF VA + 0x10000).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Identities {
    pub hal_vptr: usize,
    pub mesh_vptr: usize,
}

/// One mesh cache bound to the native renderer. Stock never clears the mesh
/// context once `02C16B20` stored it (teardown `08CF6BF0` leaves `+0xB0`), so
/// the binding lives until the HAL object itself is destroyed or re-admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Binding {
    pub image: usize,
    pub mesh: usize,
    pub hal: usize,
    pub admissions: u32,
}

#[derive(Default)]
pub(crate) struct Registry {
    bound: Vec<Binding>,
}

impl Registry {
    pub(crate) fn bind(&mut self, image: usize, mesh: usize, hal: usize) -> Binding {
        if let Some(entry) = self.bound.iter_mut().find(|b| b.image == image && b.mesh == mesh) {
            entry.hal = hal;
            entry.admissions += 1;
            return *entry;
        }
        let entry = Binding { image, mesh, hal, admissions: 1 };
        self.bound.push(entry);
        entry
    }

    pub(crate) fn find(&self, image: usize, mesh: usize) -> Option<Binding> {
        self.bound.iter().copied().find(|b| b.image == image && b.mesh == mesh)
    }

    pub(crate) fn len(&self) -> usize {
        self.bound.len()
    }
}

/// Guest word reader (tests use a fake memory).
pub(crate) trait Guest {
    fn word(&self, address: usize) -> Result<usize>;
}

/// The admission predicate at `02C16B29` with RSI == 0. Returns the HAL.
/// Refuses anything that is not the PS5 HAL's embedded mesh cache with a
/// null console context and the stock interner argument.
pub(crate) fn check_admission(
    guest: &impl Guest,
    ids: Identities,
    mesh: usize,
    formats: usize,
) -> Result<usize> {
    let hal = mesh.checked_sub(HAL_MESH_CACHE).context("mesh cache below the HAL")?;
    ensure!(hal != 0 && mesh % 8 == 0, "misaligned Scaleform mesh cache {mesh:#x}");
    ensure!(
        guest.word(hal)? == ids.hal_vptr,
        "HAL {hal:#x} is not the PS5 Scaleform HAL (vptr {:#x})",
        guest.word(hal)?
    );
    ensure!(
        guest.word(mesh)? == ids.mesh_vptr,
        "mesh cache {mesh:#x} vptr {:#x} is not RetailScaleformHalMeshCacheVtable",
        guest.word(mesh)?
    );
    ensure!(guest.word(hal + HAL_CONTEXT)? == 0, "HAL has a console context; stock owns this path");
    ensure!(guest.word(mesh + MESH_CONTEXT)? == 0, "mesh cache already holds a console context");
    ensure!(
        formats == hal + HAL_FORMAT_INTERNER,
        "mesh cache interner {formats:#x} is not HAL+0x11C8 ({:#x})",
        hal + HAL_FORMAT_INTERNER
    );
    ensure!(guest.word(mesh + MESH_HEAP)? != 0, "mesh cache has no CPU heap");
    Ok(hal)
}

/// `08CF8E0C` with `[mesh+0xB0] == 0`: 1 selects the stock rebuild branch
/// (`08CF8E16`) for a natively bound cache, 0 the stock store-only branch.
pub(crate) fn params_status(registry: &Registry, image: usize, mesh: usize, context: usize) -> Result<u32> {
    ensure!(context == 0, "params cut entered with a console context");
    Ok(match registry.find(image, mesh) {
        Some(_) => NATIVE,
        None => NOT_ADMITTED,
    })
}

pub(crate) fn frontier_label(elf: usize) -> &'static str {
    frontier_labels()
        .into_iter()
        .find(|(site, _)| *site == elf)
        .map_or("unlisted ordered-UI frontier", |(_, label)| label)
}

/// RING_FRONTIERS sites (attach_ps5_ui_context.py) and their focused reason.
pub(crate) fn frontier_labels() -> [(usize, &'static str); 10] {
    use sv_core::sym;
    [
        (sym!("UiContextRingFrontiersAnchor37"), "ordered ring retry prepare vcall"),
        (sym!("DispatchRetailUiPreparedPrimitiveDraw"), "nonempty prepared draw 00513FC3 -> 01A1FFA0 (no native draw owner yet)"),
        (sym!("UiContextRingFrontiersAnchor40"), "64-byte state stack push"),
        (sym!("UiContextRingFrontiersAnchor42"), "transform record replay"),
        (sym!("UiContextRingFrontiersAnchor44"), "arbitrary ring draw vcall"),
        (sym!("UiContextRingFrontiersAnchor45"), "full/grow ring drain"),
        (sym!("UiContextRingFrontiersAnchor47"), "arbitrary ring prepare vcall"),
        (sym!("UiContextRingFrontiersAnchor48"), "nonnull auxiliary ring callback +FD8"),
        (sym!("UiContextRingFrontiersAnchor49"), "nonnull auxiliary ring callback +FE0"),
        (sym!("UiContextRingFrontiersAnchor50"), "follow-up ring draw vcall"),
    ]
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

struct Raw;

impl Guest for Raw {
    fn word(&self, address: usize) -> Result<usize> {
        ensure!(address != 0 && address % 8 == 0, "bad guest word address {address:#x}");
        // SAFETY: only addresses derived from the live HAL passed by the
        // byte-checked thunk; all lie inside the HAL / mesh objects.
        Ok(unsafe { (address as *const usize).read() })
    }
}

fn identities(image: usize) -> Identities {
    const PE: usize = 0x10000;
    Identities {
        hal_vptr: image + sv_core::sym!("RetailFrameCleanupVtableA") + PE,
        mesh_vptr: image + sv_core::sym!("RetailScaleformHalMeshCacheVtable") + PE,
    }
}

#[cfg(not(sf_hal_init_fixture))]
fn native_renderer_live() -> Result<()> {
    crate::vk_device::with_startup_device(|_, _, _| Ok(()))
}

#[cfg(sf_hal_init_fixture)]
pub mod fixture {
    pub static DEVICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
}

#[cfg(sf_hal_init_fixture)]
fn native_renderer_live() -> Result<()> {
    ensure!(fixture::DEVICE.load(std::sync::atomic::Ordering::SeqCst), "missing renderer device");
    Ok(())
}

fn log(line: &str) {
    sv_core::startup_guard_log::log_now(line);
}

fn admit(image: usize, mesh: usize, formats: usize) -> Result<u32> {
    let hal = check_admission(&Raw, identities(image), mesh, formats)?;
    if let Err(error) = native_renderer_live() {
        // No native renderer: the cache cannot own GPU storage. Take the
        // original refusal (teardown 08CF6BF0, InitHAL failure 02F37C77).
        log(&format!(
            "SkylineVice sf-hal: mesh cache {mesh:#x} (HAL {hal:#x}) refused, {error:#}; original InitHAL failure path"
        ));
        return Ok(ORIGINAL_FAILURE);
    }
    let page_bytes = Raw.word(mesh + MESH_PAGE_BYTES)?;
    let binding = REGISTRY
        .lock()
        .ok()
        .context("sf-hal registry poisoned")?
        .get_or_insert_with(Registry::default)
        .bind(image, mesh, hal);
    log(&format!(
        "SkylineVice sf-hal: InitHAL step 6 (02C16B20) mesh cache {mesh:#x} HAL {hal:#x} bound to the native renderer \
         (console context null, page bytes {page_bytes:#x}, admission {}); stock body allocates staging/quad/pages",
        binding.admissions
    ));
    Ok(NATIVE)
}

fn params(image: usize, mesh: usize) -> Result<u32> {
    let context = Raw.word(mesh + MESH_CONTEXT)?;
    let guard = REGISTRY.lock().ok().context("sf-hal registry poisoned")?;
    let status = match guard.as_ref() {
        Some(registry) => params_status(registry, image, mesh, context)?,
        None => params_status(&Registry::default(), image, mesh, context)?,
    };
    if status == NATIVE {
        log(&format!("SkylineVice sf-hal: mesh cache {mesh:#x} re-configured on the native binding (08CF8E16 rebuild)"));
    }
    Ok(status)
}

/// Single export for the Scaleform HAL init cuts.
///
/// * op 0 (`02C16B29`, RSI == 0): RSI = mesh cache, RDX = interner. 1 rejoins
///   `02C16B39` (stock store of RDX at +0xB8 and the original body), 3 takes
///   the original failure `02C16BCF`, anything else is the focused stop.
/// * op 1 (`08CF8E0C`, `[r15+0xB0] == 0`): RSI = mesh cache. 1 = rebuild
///   branch, 0 = stock store-only branch.
/// * op 2 (ordered ring frontier): RSI = ELF site. Logs, returns 2 (stop).
///
/// # Safety
/// Only the byte-checked thunks call this, with live title pointers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sf_hal_init(image: usize, op: u32, object: usize, arg: usize) -> u32 {
    let result = std::panic::catch_unwind(|| -> Result<u32> {
        match op {
            OP_ADMIT => admit(image, object, arg),
            OP_PARAMS => params(image, object),
            OP_FRONTIER => {
                log(&format!(
                    "SkylineVice sf-hal: ordered UI frontier at ELF {object:08X}: {} (focused stop)",
                    frontier_label(object)
                ));
                Ok(STOP)
            }
            _ => bail!("unknown sf-hal operation {op}"),
        }
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            log(&format!("SkylineVice sf-hal operation {op} refused: {error:#}"));
            STOP
        }
        Err(_) => {
            log(&format!("SkylineVice sf-hal operation {op} panicked"));
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Mem(HashMap<usize, usize>);
    impl Guest for Mem {
        fn word(&self, address: usize) -> Result<usize> {
            Ok(*self.0.get(&address).unwrap_or(&0))
        }
    }

    const IDS: Identities = Identities { hal_vptr: 0x7000_A3E6_00E0, mesh_vptr: 0x7000_A3E5_5500 };
    const HAL: usize = 0x2_0000_0000;

    fn live() -> Mem {
        let mesh = HAL + HAL_MESH_CACHE;
        Mem(HashMap::from([
            (HAL, IDS.hal_vptr),
            (mesh, IDS.mesh_vptr),
            (mesh + MESH_HEAP, 0x3_0000_0000),
            (mesh + MESH_PAGE_BYTES, 0x20_0000),
        ]))
    }

    #[test]
    fn admits_only_the_embedded_mesh_cache_with_a_null_context() {
        let mesh = HAL + HAL_MESH_CACHE;
        let formats = HAL + HAL_FORMAT_INTERNER;
        assert_eq!(check_admission(&live(), IDS, mesh, formats).unwrap(), HAL);
        // Wrong interner argument (swapped RDX).
        assert!(check_admission(&live(), IDS, mesh, mesh).is_err());
        // A console context present: stock must own it.
        let mut m = live();
        m.0.insert(HAL + HAL_CONTEXT, 0x1234);
        assert!(check_admission(&m, IDS, mesh, formats).is_err());
        let mut m = live();
        m.0.insert(mesh + MESH_CONTEXT, 0x1234);
        assert!(check_admission(&m, IDS, mesh, formats).is_err());
        // Another HAL class or a foreign object at +9BA8.
        let mut m = live();
        m.0.insert(HAL, 0x7000_A3E6_6860);
        assert!(check_admission(&m, IDS, mesh, formats).is_err());
        let mut m = live();
        m.0.insert(mesh, 0x1);
        assert!(check_admission(&m, IDS, mesh, formats).is_err());
        // No heap: the stock staging allocation would fail anyway; refuse.
        let mut m = live();
        m.0.insert(mesh + MESH_HEAP, 0);
        assert!(check_admission(&m, IDS, mesh, formats).is_err());
        assert!(check_admission(&live(), IDS, HAL_MESH_CACHE - 8, formats).is_err());
    }

    #[test]
    fn params_rebuild_only_for_a_bound_cache() {
        let mut registry = Registry::default();
        let mesh = HAL + HAL_MESH_CACHE;
        assert_eq!(params_status(&registry, 1, mesh, 0).unwrap(), NOT_ADMITTED);
        let first = registry.bind(1, mesh, HAL);
        assert_eq!(first.admissions, 1);
        assert_eq!(params_status(&registry, 1, mesh, 0).unwrap(), NATIVE);
        assert_eq!(params_status(&registry, 2, mesh, 0).unwrap(), NOT_ADMITTED);
        assert!(params_status(&registry, 1, mesh, 5).is_err());
        assert_eq!(registry.bind(1, mesh, HAL).admissions, 2);
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn frontier_labels_name_every_ring_frontier() {
        assert_eq!(frontier_label(0x1234), "unlisted ordered-UI frontier");
        assert_eq!(frontier_label(0x0051_3FC3), frontier_labels()[1].1);
        let mut sites: Vec<_> = frontier_labels().iter().map(|(s, _)| *s).collect();
        sites.sort_unstable();
        sites.dedup();
        assert_eq!(sites.len(), 10);
    }
}
