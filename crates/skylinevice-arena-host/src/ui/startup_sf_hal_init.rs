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
/// r101: the flush/ring cache-unlock vcalls (`[HAL+FD8]` / `[HAL+FE0]` vt+10).
pub(crate) const OP_UNLOCK: u32 = 3;
/// Item emit/prepare vcall whose target is not a complex-mesh method: logged
/// once per (site, target), then the thunk runs the stock call (no refusal arm).
pub(crate) const OP_VCALL_TARGET: u32 = 4;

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

/// The mapped shape at `02C16B29` with RSI == 0 (r125: a describer only;
/// `admit` logs a difference once and lets the stock body run). Returns the HAL.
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
pub(crate) fn frontier_labels() -> [(usize, &'static str); 20] {
    use sv_core::sym;
    [
        (sym!("UiContextRingFrontiersAnchor37"), "ordered ring retry prepare vcall"),
        (sym!("DispatchRetailUiPreparedPrimitiveDraw"), "nonempty prepared draw 00513FC3 -> 01A1FFA0 (no native draw owner yet)"),
        (sym!("UiContextRingFrontiersAnchor40"), "64-byte state stack push"),
        (sym!("UiContextRingFrontiersAnchor42"), "transform record replay"),
        (sym!("UiContextRingFrontiersAnchor44"), "ring item emit vcall"),
        (sym!("UiContextRingFrontiersAnchor45"), "full/grow ring drain"),
        (sym!("UiContextRingFrontiersAnchor47"), "ring item prepare vcall"),
        (sym!("UiContextRingFrontiersAnchor48"), "ring mesh cache unlock +FD8 refused"),
        (sym!("UiContextRingFrontiersAnchor49"), "ring glyph cache unlock +FE0 refused"),
        (sym!("UiContextRingFrontiersAnchor50"), "follow-up ring draw vcall"),
        (sym!("SfHalFlushRetryPrepare"), "batch flush 005126D0 retry prepare vcall (cache full, wait=1)"),
        (sym!("SfHalFlushItemEmitVcall"), "batch flush 005126D0 item emit vcall"),
        (sym!("SfHalFlushItemPrepareVcall"), "batch flush 005126D0 item prepare vcall"),
        (sym!("SfHalFlushFollowUpDrawVcall"), "batch flush 005126D0 follow-up draw vcall"),
        (sym!("SfHalFlushAuxCallbackFd8"), "batch flush 005126D0 nonnull auxiliary callback +FD8"),
        (sym!("SfHalFlushAuxCallbackFe0"), "batch flush 005126D0 nonnull auxiliary callback +FE0"),
        (sym!("SfHalFlushAuxCallbackFd8Tail"), "batch flush 005126D0 nonnull auxiliary callback +FD8 (post-prepare)"),
        (sym!("SfHalFlushAuxCallbackFe0Tail"), "batch flush 005126D0 nonnull auxiliary callback +FE0 (post-prepare)"),
        (sym!("SfHalComplexEmitFilterCall"), "complex-mesh emit item kind >= 0xC -> 02588A20 (console context)"),
        (sym!("SfHalComplexEmitFilterPopCall"), "complex-mesh emit exit [emit+18] -> 01A1DD50 (console context)"),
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
    // r125: the identities are described, not required (the stock body of
    // 02C16B20 decides success from its own allocations). Only an address we
    // cannot derive the HAL from takes the original failure path.
    let Some(hal) = mesh.checked_sub(HAL_MESH_CACHE).filter(|&hal| hal != 0 && mesh % 8 == 0) else {
        log(&format!("SkylineVice sf-hal: mesh cache {mesh:#x} has no HAL below it; original InitHAL failure path"));
        return Ok(ORIGINAL_FAILURE);
    };
    if let Err(error) = check_admission(&Raw, identities(image), mesh, formats) {
        sv_core::startup_guard_log::observe_once("sf-hal InitHAL mesh cache shape", mesh as u64, || {
            format!("mesh cache {mesh:#x} (interner {formats:#x}): {error:#}; bound natively, stock body runs")
        });
    }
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
/// * op 3 (cache unlock, r101): RSI = ELF site, RDX = HAL. 1 runs the stock
///   unlock vcall, 2 = named refusal (logged) and UD2.
/// * op 4 (item vcall, r333): RDX = ELF site, RCX = guest call target. Logs
///   once per (site, target); the thunk always runs the stock call.
///
/// # Safety
/// Only the byte-checked thunks call this, with live title pointers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sf_hal_init(image: usize, op: u32, object: usize, arg: usize) -> u32 {
    let result = std::panic::catch_unwind(|| -> Result<u32> {
        match op {
            OP_ADMIT => admit(image, object, arg),
            OP_PARAMS => params(image, object),
            OP_UNLOCK => unlock(image, object, arg),
            OP_FRONTIER => Ok(frontier(object)),
            OP_VCALL_TARGET => Ok(vcall_target(image, object, arg)),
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


// ---------------------------------------------------------------- r101 cache unlock admission
//
// `[HAL+FD0]` is the renderer's cache set (ctor `03F79EC1`): `[HAL+FD8]` mesh
// cache (BeginFrame `01A1E9FC` stores `HAL+9BA8`), `[HAL+FE0]` glyph cache,
// u32 `[HAL+FE8]` locked mask (bit 0 mesh, bit 1 glyph). The flush `005126D0`
// (`005129E1`/`00512AD3` mesh, `00512A01`/`00512AF3` glyph) and the ring
// (`00514121` mesh, `00514141` glyph) call the locked cache's vt+10.
// * mesh `02547D30` walks the locked buffers `[cache+1F8]` (next `+58`) and
//   calls each buffer's vt+20 `02547DA0` with EDX = 0: CPU range bookkeeping
//   only; `[cache+B0]` (console context, null here) is not dereferenced.
// * glyph `036E4BF0` unmaps the slot textures (vt+18, served by ui_texture)
//   and may flush the software atlas `08EE25F0` (served by ui_texture).
// Anything but these exact objects is a named refusal.

pub(crate) const HAL_MESH_UNLOCK_SLOT: usize = 0xFD8;
pub(crate) const HAL_GLYPH_UNLOCK_SLOT: usize = 0xFE0;
pub(crate) const HAL_GLYPH_CACHE: usize = 0xC120;
const MESH_LOCKED_BUFFERS: usize = 0x1F8;
const BUFFER_NEXT: usize = 0x58;
const MAX_LOCKED_BUFFERS: usize = 64;

/// Live identities (image + ELF VA + 0x10000) for the unlock admission.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnlockIds {
    pub mesh_vptr: usize,
    pub mesh_unlock: usize,
    pub buffer_unlock: usize,
    pub glyph_vptr: usize,
    pub glyph_unlock: usize,
}

fn unlock_ids(image: usize) -> UnlockIds {
    const PE: usize = 0x10000;
    UnlockIds {
        mesh_vptr: image + PE + sv_core::sym!("ScaleformMeshCache_Vtable"),
        mesh_unlock: image + PE + sv_core::sym!("UnlockRetailScaleformMeshCacheBuffers"),
        buffer_unlock: image + PE + sv_core::sym!("UnlockRetailScaleformMeshBuffer"),
        glyph_vptr: image + PE + sv_core::sym!("ScaleformGlyphCache_Vtable"),
        glyph_unlock: image + PE + sv_core::sym!("UnlockRetailScaleformGlyphCacheBuffers"),
    }
}

/// Which cache a site unlocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnlockKind {
    Mesh,
    Glyph,
}

pub(crate) fn unlock_kind(site: usize) -> Option<UnlockKind> {
    use sv_core::sym;
    let mesh = [sym!("SfHalFlushAuxCallbackFd8"), sym!("SfHalFlushAuxCallbackFd8Tail"), sym!("UiContextRingFrontiersAnchor48")];
    let glyph = [sym!("SfHalFlushAuxCallbackFe0"), sym!("SfHalFlushAuxCallbackFe0Tail"), sym!("UiContextRingFrontiersAnchor49")];
    if mesh.contains(&site) {
        Some(UnlockKind::Mesh)
    } else if glyph.contains(&site) {
        Some(UnlockKind::Glyph)
    } else {
        None
    }
}

/// The admission predicate. `Err` carries the refusal text (pointer, vptr,
/// slot target, first offending buffer).
pub(crate) fn check_unlock(guest: &impl Guest, ids: UnlockIds, kind: UnlockKind, hal: usize) -> Result<()> {
    let (slot, offset, vptr_want, target_want) = match kind {
        UnlockKind::Mesh => (HAL_MESH_UNLOCK_SLOT, HAL_MESH_CACHE, ids.mesh_vptr, ids.mesh_unlock),
        UnlockKind::Glyph => (HAL_GLYPH_UNLOCK_SLOT, HAL_GLYPH_CACHE, ids.glyph_vptr, ids.glyph_unlock),
    };
    let cache = guest.word(hal + slot)?;
    let vptr = if cache != 0 && cache % 8 == 0 { guest.word(cache)? } else { 0 };
    let target = if vptr != 0 && vptr % 8 == 0 { guest.word(vptr + 0x10)? } else { 0 };
    let what = format!("pointer {cache:#x} (want HAL+{offset:#x} = {:#x}), vptr {vptr:#x} (want {vptr_want:#x}), slot +10 {target:#x} (want {target_want:#x})", hal + offset);
    ensure!(cache == hal + offset && vptr == vptr_want && target == target_want, "{what}");
    if kind == UnlockKind::Mesh {
        let mut buffer = guest.word(cache + MESH_LOCKED_BUFFERS)?;
        let mut seen = 0;
        while buffer != 0 {
            ensure!(seen < MAX_LOCKED_BUFFERS, "{what}; more than {MAX_LOCKED_BUFFERS} locked buffers");
            ensure!(buffer % 8 == 0, "{what}; locked buffer {buffer:#x} misaligned");
            let bvt = guest.word(buffer)?;
            let unmap = if bvt != 0 && bvt % 8 == 0 { guest.word(bvt + 0x20)? } else { 0 };
            ensure!(
                unmap == ids.buffer_unlock,
                "{what}; locked buffer #{seen} {buffer:#x} vptr {bvt:#x} slot +20 {unmap:#x} (want {:#x})",
                ids.buffer_unlock
            );
            buffer = guest.word(buffer + BUFFER_NEXT)?;
            seen += 1;
        }
    }
    Ok(())
}


/// r125 (AGENTS.md "Let the game's code run"): the unlock vcalls are stock CPU
/// code; the mapped identities are only described (once per site and shape).
fn unlock(image: usize, site: usize, hal: usize) -> Result<u32> {
    let kind = unlock_kind(site);
    let described = match kind {
        Some(kind) => check_unlock(&Raw, unlock_ids(image), kind, hal).err().map(|e| format!("{kind:?}: {e:#}")),
        None => Some("not a mapped cache unlock site".to_owned()),
    };
    let key = (site as u64) << 1 | u64::from(described.is_some());
    sv_core::startup_guard_log::observe_once("sf-hal cache unlock", key, || match &described {
        Some(text) => format!("ELF {site:08X} HAL {hal:#x}: {text}; runs stock"),
        None => format!("ELF {site:08X} HAL {hal:#x}: {kind:?} cache unlock, mapped identity; runs stock"),
    });
    Ok(NATIVE)
}

/// KEEP-b frontier sites: their stock continuation dereferences the absent
/// console context `[HAL+9BA0]` (02588A20: `[rcx+1221C]` at 02588A95 and
/// `[rcx+12510]` at 02588AD5; 01A1DD50: `[rdx+1221E]` at 01A1DE12).
pub(crate) fn frontier_stops(site: usize) -> bool {
    use sv_core::sym;
    [sym!("SfHalComplexEmitFilterCall"), sym!("SfHalComplexEmitFilterPopCall")].contains(&site)
}

/// Op 4: an item vcall frontier (flush/ring emit or prepare) reached a target
/// other than the complex-mesh methods; the thunk replays the stock call
/// whatever this returns. `target` is the guest absolute call target.
fn vcall_target(image: usize, site: usize, target: usize) -> u32 {
    let elf = target.wrapping_sub(image + 0x10000);
    sv_core::startup_guard_log::observe_once("sf-hal item vcall target", (site as u64) << 32 ^ elf as u64, || {
        format!(
            "ELF {site:08X}: {} -> target ELF {elf:08X}, not a complex-mesh method (no native cut); runs stock",
            frontier_label(site)
        )
    });
    NATIVE
}

/// Op 2: every other ordered-UI frontier is stock CPU code that runs on (r125).
fn frontier(site: usize) -> u32 {
    if frontier_stops(site) {
        log(&format!(
            "SkylineVice sf-hal: ordered UI frontier at ELF {site:08X}: {} (stock continuation dereferences the absent console context; focused stop)",
            frontier_label(site)
        ));
        return STOP;
    }
    sv_core::startup_guard_log::observe_once("sf-hal ordered UI frontier", site as u64, || {
        format!("ELF {site:08X}: {}; runs stock", frontier_label(site))
    });
    NATIVE
}

// ---------------------------------------------------------------- r78 BeginFrame admission
//
// `0524F7B0` (render callback `0113C928`, stock probe ui_frame_fn) takes its
// "HAL initialised" arm when `[AF8D9F8]+0x5C` bit 0 is set (base InitHAL
// `02F38221`). That arm (`0524F80F..0524F8B3`, then rejoins `0524F90B`):
//   1. `022969B0` drains the two deferred-release queues `[AF8D9B8]`/`[AF8D9C0]`
//      (each pending item: `[[obj]+0x10](obj, ...)` then release `00504A80`);
//   2. HAL::BeginFrame `01A1E700` on `[AF8D9F0]` and `[AF8D9F8]` (returns
//      `0524F833`/`0524F83F`): notify list `HAL+0x148` (event 4), vslot +118
//      getter, `bt [HAL+5C],0xD`, `or [HAL+5C],2` at `01A1E7A7`, the UI mesh
//      cache's deferred-destroy list `[HAL+240]` (CPU-only drain, r112),
//      glyph cache creation `038B4550` through the
//      texture manager `[HAL+248]` (first frame; textures through
//      `01A1ABD4 -> 01A1B2F9`, texfamily lane), mesh-owner registration at
//      `[HAL+FD0]+9BC0` (mesh vslot +40 byte getter), `[HAL+FF0]` frame cursor,
//      mesh vslot +20 (`000012D0`), vslot +D0 -> `HAL+9DD0` vslot +18
//      (`0050A620`, CPU frame-pending release ring);
//   3. the movie capture loop over `[AF8DA08]` (`[AF8DA04]` entries) into
//      `SubmitRetailUiMovieCaptureToRenderer 018E4A50` -> `00512B40` from a
//      parent the ordered UI owners do not admit.
// Every console-touching step of 2 is already owned (texture creation: texfamily;
// texture uploads in the texture manager's event-4 handler `01A1A710 ->
// 01A1A740 -> 01A1B580`: ui_texture map/unmap). The admission below proves the
// live objects are exactly the mapped classes and refuses, naming the object,
// anything else: unknown notify handlers, deferred-destroy entries outside the mapped classes,
// pending deferred-release items and movie captures (no native owner yet).

/// Title identities of the BeginFrame arm (live = image + ELF VA + 0x10000).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameIds {
    pub hal_vptr: usize,
    pub mesh_vptr: usize,
    pub pending_vptr: usize,
    pub manager_vptr: usize,
    pub forwarder: usize,
    pub init_only: usize,
    pub reset_only: usize,
    pub manager_begin: usize,
    pub slot118: usize,
    pub slot_d0: usize,
    pub null_ret: usize,
    pub owner_flag: usize,
    pub pending_begin: usize,
    /// r112: the mesh-cache deferred-destroy list `[HAL+240]` and its members.
    pub kill_list_vptr: usize,
    pub kill_frame_vptr: usize,
    pub batch_vptr: usize,
    pub batch_secondary: usize,
    pub batch_destroy: usize,
    pub batch_delete: usize,
}

/// Live globals the arm reads.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameRoots {
    pub hals: [usize; 2],
    pub queues: [usize; 2],
    pub captures: u32,
}

const HAL_NOTIFY_HEAD: usize = 0x148;
const HAL_NOTIFY_FIRST: usize = 0x158;
/// r112: the UI mesh cache's deferred-destroy list (not a render-target list).
const HAL_MESH_KILL_LIST: usize = 0x240;
const KILL_ENTRY_LIMIT: usize = 256;
const KILL_NODE_LIMIT: usize = 4096;
const HAL_MANAGER: usize = 0x248;
const HAL_MESH_OWNER: usize = 0xFD0;
const HAL_FRAME_CURSOR: usize = 0xFF0;
const HAL_PENDING: usize = 0x9DD0;
const NOTIFY_LIMIT: usize = 64;

fn dword(guest: &impl Guest, address: usize) -> Result<u32> {
    // Dword fields sit at +4 within a machine word (queue cursors at +0x14);
    // boot r80a refused `bad guest word address 0x1001422594` here.
    ensure!(address % 4 == 0, "bad guest dword address {address:#x}");
    let word = guest.word(address & !7)?;
    Ok((word >> ((address & 4) * 8)) as u32)
}

/// One HAL root of `01A1E700`.
pub(crate) fn check_begin_frame_hal(guest: &impl Guest, ids: FrameIds, hal: usize) -> Result<()> {
    ensure!(hal % 8 == 0 && hal >= 0x10000, "Scaleform HAL root {hal:#x} is not an object");
    let vptr = guest.word(hal)?;
    ensure!(vptr == ids.hal_vptr, "HAL root {hal:#x} has vptr {vptr:#x}, not the PS5 HAL A3E60E0");
    ensure!(
        guest.word(vptr + 0x118)? == ids.slot118 && guest.word(vptr + 0xD0)? == ids.slot_d0,
        "HAL {hal:#x} vslots +118/+D0 are not the mapped getters"
    );
    ensure!(guest.word(hal + HAL_CONTEXT)? == 0, "HAL {hal:#x} has a console context; BeginFrame is stock-console only");
    let mesh = guest.word(hal + HAL_MESH_CACHE)?;
    ensure!(
        mesh == ids.mesh_vptr && guest.word(mesh + 0x20)? == ids.null_ret && guest.word(mesh + 0x40)? == ids.owner_flag,
        "HAL {hal:#x} mesh cache class {mesh:#x} is not the mapped A3E5500"
    );
    let pending = guest.word(hal + HAL_PENDING)?;
    ensure!(
        pending == ids.pending_vptr && guest.word(pending + 0x18)? == ids.pending_begin,
        // Observed in stock and in our build (probe at 0524F80F, both HALs): class
        // 0A3E56C0, whose +0x18 is 0050A610 = `inc qword [rdi+0xA0]; jmp 0050A620`
        // (frame counter, then the mapped CPU release ring). 0A3E5720 is its base.
        "HAL {hal:#x} frame-pending object +9DD0 has class {pending:#x}, not A3E56C0"
    );
    let owner = guest.word(hal + HAL_MESH_OWNER)?;
    ensure!(
        owner != 0 && guest.word(owner)? == ids.hal_vptr && guest.word(owner + HAL_MESH_CACHE)? == ids.mesh_vptr,
        "HAL {hal:#x} mesh owner [+FD0] {owner:#x} is not a PS5 HAL"
    );
    ensure!(guest.word(hal + HAL_FRAME_CURSOR)? != 0, "HAL {hal:#x} has no frame cursor [+FF0]");
    ensure!(guest.word(hal + HAL_MANAGER)? != 0, "HAL {hal:#x} has no texture manager [+248]");
    check_mesh_kill_list(guest, ids, hal)?;
    let head = hal + HAL_NOTIFY_HEAD;
    let mut node = guest.word(hal + HAL_NOTIFY_FIRST)?;
    for _ in 0..NOTIFY_LIMIT {
        if node == head {
            return Ok(());
        }
        ensure!(node != 0, "HAL {hal:#x} notify list is broken");
        let node_vptr = guest.word(node)?;
        let handler = guest.word(node_vptr + 0x10)?;
        if handler == ids.forwarder {
            // 01A1E783: event 4 goes to (node-0x18) vslot +0x70.
            let owner = node - 0x18;
            let class = guest.word(owner)?;
            let target = guest.word(class + 0x70)?;
            ensure!(
                class == ids.manager_vptr && target == ids.manager_begin,
                "HAL {hal:#x} notify node {node:#x}: owner {owner:#x} class {class:#x} BeginFrame {target:#x} is not the mapped texture manager"
            );
        } else if handler != ids.init_only && handler != ids.reset_only {
            bail!("HAL {hal:#x} notify node {node:#x} (vptr {node_vptr:#x}) handler {handler:#x} has no mapped BeginFrame event");
        }
        node = guest.word(node + 0x10)?;
    }
    bail!("HAL {hal:#x} notify list longer than {NOTIFY_LIMIT}")
}

/// r112: `[HAL+240]` is the UI mesh cache's deferred-destroy list. Its drain in
/// BeginFrame (`01A1E7AB..01A1E7D5`, `01A1E8BE..01A1E9B2`) is CPU-only: per
/// entry E (class `0A3E9108`, sub-list head E+0x28) and node (obj = [node+18]):
/// `[[obj+50]]+18` (the null virtual for the mapped classes), then
/// `00504A80(obj)` (refcount release; destructor `0297A0E0` -> `0297A100`, which
/// frees the CPU ranges through `0297A200`/`0297A400` and the objects) and
/// `0050ACC0` frees the node; then `00504A80([E+18])` (the list K itself, also
/// held by the HAL: a decrement) and E is freed. No console context, AGC or
/// command buffer. Admitted by identity; anything else is a named refusal.
pub(crate) fn check_mesh_kill_list(guest: &impl Guest, ids: FrameIds, hal: usize) -> Result<()> {
    let kill = guest.word(hal + HAL_MESH_KILL_LIST)?;
    ensure!(kill != 0, "HAL {hal:#x} has no mesh-cache deferred-destroy list [+240]");
    let kill_vt = guest.word(kill)?;
    ensure!(
        kill_vt == ids.kill_list_vptr,
        "HAL {hal:#x} mesh-cache deferred-destroy list {kill:#x} has class {kill_vt:#x}, not 0A2DE210"
    );
    let sentinel = kill + 0x38;
    let mut entry = guest.word(kill + 0x48)?;
    for _ in 0..KILL_ENTRY_LIMIT {
        if entry == sentinel {
            return Ok(());
        }
        let refuse = |node: usize, failed: String| -> anyhow::Error {
            // Detailed shape of the refused entry (format of the r112a diagnostic).
            let w = |a: usize| guest.word(a).unwrap_or(0);
            let e18 = w(entry + 0x18);
            let node = if node != 0 { node } else { w(entry + 0x30) };
            let obj = if node != entry + 0x28 && node != 0 { w(node + 0x18) } else { 0 };
            let d50 = if obj != 0 { w(obj + 0x50) } else { 0 };
            let vt = |o: usize| if o != 0 && o % 8 == 0 { w(o) } else { 0 };
            let slot = |o: usize, off: usize| if vt(o) != 0 { w(vt(o) + off) } else { 0 };
            anyhow::anyhow!(
                "HAL {hal:#x} mesh-cache deferred-destroy list {kill:#x}: {failed} \
                 [entry {entry:#x} vt {:#x} next {:#x} +18 {e18:#x} (vt {:#x}) +20 {:#x} sublist head {:#x} node {node:#x} (next {:#x}) obj {obj:#x} (vt {:#x}, words {:#x} {:#x} {:#x} {:#x}) obj+50 {d50:#x} (vt {:#x} slot+18 {:#x} slot+8 {:#x}) obj+58 {:#x} (vt {:#x})]",
                vt(entry), w(entry + 8), vt(e18), w(entry + 0x20), entry + 0x28, w(node + 8), vt(obj),
                w(obj + 8), w(obj + 0x10), w(obj + 0x18), w(obj + 0x20), vt(d50), slot(d50, 0x18), slot(d50, 8),
                if obj != 0 { w(obj + 0x58) } else { 0 }, vt(if obj != 0 { w(obj + 0x58) } else { 0 })
            )
        };
        if entry == 0 || entry % 8 != 0 {
            return Err(refuse(0, format!("broken entry link {entry:#x}")));
        }
        let evt = guest.word(entry)?;
        if evt != ids.kill_frame_vptr || guest.word(evt + 0x18)? != ids.null_ret {
            return Err(refuse(0, format!("entry class {evt:#x} is not 0A3E9108 with slot +18 = 000012D0")));
        }
        if guest.word(entry + 0x18)? != kill {
            return Err(refuse(0, "entry +18 is not the list itself".into()));
        }
        let head = entry + 0x28;
        let mut node = guest.word(entry + 0x30)?;
        let mut done = false;
        for _ in 0..KILL_NODE_LIMIT {
            if node == head {
                done = true;
                break;
            }
            if node == 0 || node % 8 != 0 {
                return Err(refuse(node, format!("broken node link {node:#x}")));
            }
            let obj = guest.word(node + 0x18)?;
            if obj == 0 || obj % 8 != 0 {
                return Err(refuse(node, format!("node object {obj:#x} is null or misaligned")));
            }
            let ovt = guest.word(obj)?;
            if ovt != ids.batch_vptr
                || guest.word(ovt)? != ids.batch_destroy
                || guest.word(ovt + 8)? != ids.batch_delete
                || guest.word(obj + 0x10)? != ids.batch_secondary
            {
                return Err(refuse(node, format!("object {obj:#x} class {ovt:#x} is not the mesh-cache batch 0A3E7730 (0297A100/0297A0E0, secondary 0A3E5E40)")));
            }
            let target = guest.word(obj + 0x50)?;
            if target != 0 {
                let tvt = if target % 8 == 0 { guest.word(target)? } else { 0 };
                if tvt == 0 || guest.word(tvt + 0x18)? != ids.null_ret {
                    return Err(refuse(node, format!("object +50 target {target:#x} (vt {tvt:#x}) slot +18 is not the null virtual 000012D0")));
                }
            }
            let held = guest.word(obj + 0x58)?;
            if held != 0 {
                let hvt = if held % 8 == 0 { guest.word(held)? } else { 0 };
                let count = if hvt != 0 { dword(guest, held + 8)? } else { 0 };
                if hvt == 0 || count == 0 {
                    return Err(refuse(node, format!("object +58 {held:#x} (vt {hvt:#x}, refcount {count}) is not a readable refcounted object")));
                }
            }
            node = guest.word(node + 8)?;
        }
        if !done {
            return Err(refuse(0, format!("entry sub-list longer than {KILL_NODE_LIMIT}")));
        }
        entry = guest.word(entry + 8)?;
    }
    bail!("HAL {hal:#x} mesh-cache deferred-destroy list {kill:#x} longer than {KILL_ENTRY_LIMIT} entries")
}

/// The whole arm (`0524F80F..0524F8B3`).
pub(crate) fn check_begin_frame(guest: &impl Guest, ids: FrameIds, roots: FrameRoots) -> Result<()> {
    ensure!(roots.hals[1] != 0, "HAL-initialised arm without its cleanup root");
    for (index, queue) in roots.queues.into_iter().enumerate() {
        ensure!(queue != 0, "deferred-release queue {index} is null (0524F80F would fault)");
        let read = dword(guest, queue + 0x14)?;
        let write = dword(guest, queue + 0x18)?;
        if read != write {
            let size = dword(guest, queue + 0x10)?;
            let slot = (read & size.wrapping_sub(1)) as usize;
            let item = guest.word(guest.word(queue + 0x28)? + 8 * slot)?;
            let object = if item != 0 { guest.word(item)? } else { 0 };
            let handler = if object != 0 { guest.word(guest.word(object)? + 0x10)? } else { 0 };
            bail!(
                "deferred-release queue {index} has pending items ({read}..{write}); first object {object:#x} handler {handler:#x} has no mapped owner"
            );
        }
    }
    // 0524F827: stock calls BeginFrame on [AF8D9F0] without a null test.
    ensure!(roots.hals[0] != 0, "primary HAL root AF8D9F0 is null (01A1E71F would fault)");
    for hal in roots.hals {
        check_begin_frame_hal(guest, ids, hal)?;
    }
    ensure!(
        roots.captures == 0,
        "{} movie captures queued at AF8DA08: 018E4A50 from 0524FC5x has no admitted ordered parent",
        roots.captures
    );
    Ok(())
}

fn frame_ids(image: usize) -> FrameIds {
    const PE: usize = 0x10000;
    let at = |elf: usize| image + elf + PE;
    FrameIds {
        hal_vptr: at(sv_core::sym!("RetailFrameCleanupVtableA")),
        mesh_vptr: at(sv_core::sym!("RetailScaleformHalMeshCacheVtable")),
        pending_vptr: at(sv_core::sym!("SfHalFramePendingVtable")),
        manager_vptr: at(sv_core::sym!("SfHalTextureManagerVtable")),
        forwarder: at(sv_core::sym!("SfHalNotifyForwarder")),
        init_only: at(sv_core::sym!("SfHalNotifyInitOnly")),
        reset_only: at(sv_core::sym!("SfHalNotifyResetOnly")),
        manager_begin: at(sv_core::sym!("SfHalTextureManagerBeginFrame")),
        slot118: at(sv_core::sym!("UiContextAdmitNoWorkDrawSite124")),
        slot_d0: at(sv_core::sym!("UiContextAdmitNoWorkDrawSite125")),
        null_ret: at(sv_core::sym!("SfHalNullVirtualRet")),
        owner_flag: at(sv_core::sym!("SfHalMeshCacheOwnerFlag")),
        pending_begin: at(sv_core::sym!("SfHalFramePendingBeginFrame")),
        kill_list_vptr: at(sv_core::sym!("ScaleformMeshCacheKillList_Vtable")),
        kill_frame_vptr: at(sv_core::sym!("ScaleformMeshCacheKillFrame_Vtable")),
        batch_vptr: at(sv_core::sym!("ScaleformMeshCacheBatch_Vtable")),
        batch_secondary: at(sv_core::sym!("ScaleformMeshCacheBatch_SecondaryVtable")),
        batch_destroy: at(sv_core::sym!("DestroyRetailUiMeshCacheBatch")),
        batch_delete: at(sv_core::sym!("DeleteRetailUiMeshCacheBatch")),
    }
}

/// Scheduler validator term for `[AF8D9F8]+0x5C & 1` (startup_output.rs).
/// Refusals are logged synchronously before the caller traps.
pub(crate) fn begin_frame_admission(image: usize) -> Result<()> {
    const PE: usize = 0x10000;
    let word = |elf: usize| unsafe { ((image + elf + PE) as *const usize).read_unaligned() };
    let roots = FrameRoots {
        hals: [word(sv_core::sym!("RetailFrameSchedulerPrimaryHal")), word(sv_core::sym!("RetailFrameSchedulerCleanupRoot"))],
        queues: [word(sv_core::sym!("RetailFrameSchedulerCommandQueueA")), word(sv_core::sym!("RetailFrameSchedulerCommandQueueB"))],
        captures: word(sv_core::sym!("RetailFrameSchedulerMovieCaptureCount")) as u32,
    };
    // r125 (AGENTS.md "Let the game's code run"): BeginFrame 01A1E700 and the
    // deferred-release drain are stock CPU code on this arm. The mapped shape
    // (HAL classes, notify handlers, mesh-cache deferred-destroy list, pending
    // queue items, movie captures) is described once per distinct difference;
    // the arm always runs stock.
    if let Err(error) = check_begin_frame(&Raw, frame_ids(image), roots) {
        let text = format!("{error:#}");
        let key = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
        sv_core::startup_guard_log::observe_once("sf-hal BeginFrame arm 0524F80F shape", key, || {
            format!("{text}; runs stock")
        });
    }
    Ok(())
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

    /// r125: only the two complex-emit side paths (their stock continuation
    /// dereferences [HAL+9BA0]) still stop; every other frontier continues.
    #[test]
    fn only_console_context_frontiers_stop() {
        assert!(frontier_stops(0x01a1_ff3c) && frontier_stops(0x01a1_ff60));
        for (site, _) in frontier_labels() {
            assert_eq!(frontier_stops(site), [0x01a1_ff3c, 0x01a1_ff60].contains(&site), "{site:#x}");
        }
        assert_eq!(frontier(0x0051_29e1), NATIVE);
        assert_eq!(frontier(0x01a1_ff3c), STOP);
    }

    #[test]
    fn frontier_labels_name_every_ring_frontier() {
        assert_eq!(frontier_label(0x1234), "unlisted ordered-UI frontier");
        assert_eq!(frontier_label(0x0051_3FC3), frontier_labels()[1].1);
        let mut sites: Vec<_> = frontier_labels().iter().map(|(s, _)| *s).collect();
        sites.sort_unstable();
        sites.dedup();
        assert_eq!(sites.len(), 20);
        // ELF literals (r99 map): flush retry / emit vcall / emit filter call.
        assert_eq!(frontier_labels()[10].0, 0x0051_27ae);
        assert_eq!(frontier_labels()[11].0, 0x0051_29aa);
        assert_eq!(frontier_labels()[18].0, 0x01a1_ff3c);
    }

    const FIDS: FrameIds = FrameIds {
        hal_vptr: 0x7000_A3E6_00E0,
        mesh_vptr: 0x7000_A3E5_5500,
        pending_vptr: 0x7000_A3E5_5720,
        manager_vptr: 0x7000_A3E5_59A8,
        forwarder: 0x7000_02F3_8040,
        init_only: 0x7000_02F3_8330,
        reset_only: 0x7000_02F3_8300,
        manager_begin: 0x7000_01A1_A710,
        slot118: 0x7000_01A1_E6E0,
        slot_d0: 0x7000_01A1_E6F0,
        null_ret: 0x7000_0000_12D0,
        owner_flag: 0x7000_01A1_D7E0,
        pending_begin: 0x7000_0050_A620,
        kill_list_vptr: 0x7000_0A2D_E210,
        kill_frame_vptr: 0x7000_0A3E_9108,
        batch_vptr: 0x7000_0A3E_7730,
        batch_secondary: 0x7000_0A3E_5E40,
        batch_destroy: 0x7000_0297_A100,
        batch_delete: 0x7000_0297_A0E0,
    };
    const HAL2: usize = 0x2_1000_0000;
    const Q0: usize = 0x5_0000_0000;
    const Q1: usize = 0x5_0000_1000;

    /// Two HALs as InitHAL leaves them natively (stock-probed stock layout):
    /// the texture manager's notify node (+18, forwarder class) and a
    /// mesh-cache init-only node on the list, empty kill lists and queues.
    fn frame_world() -> Mem {
        let mut m = HashMap::new();
        let class = |m: &mut HashMap<usize, usize>| {
            m.insert(FIDS.hal_vptr + 0x118, FIDS.slot118);
            m.insert(FIDS.hal_vptr + 0xD0, FIDS.slot_d0);
            m.insert(FIDS.mesh_vptr + 0x20, FIDS.null_ret);
            m.insert(FIDS.mesh_vptr + 0x40, FIDS.owner_flag);
            m.insert(FIDS.pending_vptr + 0x18, FIDS.pending_begin);
            m.insert(FIDS.manager_vptr + 0x70, FIDS.manager_begin);
            m.insert(0x7000_A3E5_58B8 + 0x10, FIDS.forwarder);
            m.insert(0x7000_A3E5_5858 + 0x10, FIDS.init_only);
            m.insert(FIDS.kill_frame_vptr + 0x18, FIDS.null_ret);
            m.insert(FIDS.batch_vptr, FIDS.batch_destroy);
            m.insert(FIDS.batch_vptr + 8, FIDS.batch_delete);
        };
        class(&mut m);
        for (n, hal) in [HAL, HAL2].into_iter().enumerate() {
            let manager = 0x3_0000_0000 + n * 0x10_0000;
            let kill = 0x4_0000_0000 + n * 0x1000;
            let other = 0x3_8000_0000 + n * 0x1000;
            m.insert(hal, FIDS.hal_vptr);
            m.insert(hal + HAL_MESH_CACHE, FIDS.mesh_vptr);
            m.insert(hal + HAL_PENDING, FIDS.pending_vptr);
            m.insert(hal + HAL_MESH_OWNER, hal);
            m.insert(hal + HAL_FRAME_CURSOR, hal + 0x5000);
            m.insert(hal + HAL_MANAGER, manager);
            m.insert(hal + HAL_MESH_KILL_LIST, kill);
            m.insert(kill, FIDS.kill_list_vptr);
            m.insert(kill + 0x48, kill + 0x38);
            m.insert(manager, FIDS.manager_vptr);
            m.insert(manager + 0x18, 0x7000_A3E5_58B8);
            m.insert(other, 0x7000_A3E5_5858);
            // notify list: head -> manager node -> other -> head
            m.insert(hal + HAL_NOTIFY_FIRST, manager + 0x18);
            m.insert(manager + 0x18 + 0x10, other);
            m.insert(other + 0x10, hal + HAL_NOTIFY_HEAD);
        }
        for q in [Q0, Q1] {
            m.insert(q + 0x10, 64);
            m.insert(q + 0x10, 7usize << 32); // read cursor: dword at +0x14
            m.insert(q + 0x18, 7);
        }
        Mem(m)
    }

    fn roots() -> FrameRoots {
        FrameRoots { hals: [HAL, HAL2], queues: [Q0, Q1], captures: 0 }
    }

    #[test]
    fn begin_frame_arm_admits_the_mapped_native_hals() {
        check_begin_frame(&frame_world(), FIDS, roots()).unwrap();
    }

    #[test]
    fn begin_frame_arm_refuses_each_unmapped_piece_by_name() {
        let refuse = |m: Mem, r: FrameRoots, needle: &str| {
            let e = format!("{:#}", check_begin_frame(&m, FIDS, r).unwrap_err());
            assert!(e.contains(needle), "{e}");
        };
        let mut m = frame_world();
        m.0.insert(HAL2 + HAL_CONTEXT, 0x1004d7d200);
        refuse(m, roots(), "console context");
        let mut m = frame_world();
        m.0.insert(0x3_8000_1000, 0x7000_DEAD_0000);
        m.0.insert(0x7000_DEAD_0010, 0x7000_0BAD_F00D);
        refuse(m, roots(), "handler 0x70000badf00d");
        let mut m = frame_world();
        m.0.insert(0x3_0000_0000, 0x7000_1111_0000);
        refuse(m, roots(), "not the mapped texture manager");
        let mut m = frame_world();
        m.0.insert(0x4_0000_0000 + 0x48, 0x9_0000_0000);
        refuse(m, roots(), "deferred-destroy list");
        let mut m = frame_world();
        m.0.insert(Q1 + 0x18, 8);
        m.0.insert(Q1 + 0x28, 0x6_0000_0000);
        m.0.insert(0x6_0000_0000 + 8 * 7, 0x6_1000_0000);
        m.0.insert(0x6_1000_0000, 0x6_2000_0000);
        m.0.insert(0x6_2000_0000, 0x7000_AAAA_0000);
        m.0.insert(0x7000_AAAA_0010, 0x7000_BBBB_0000);
        refuse(m, roots(), "queue 1 has pending items (7..8)");
        refuse(frame_world(), FrameRoots { captures: 2, ..roots() }, "2 movie captures");
        refuse(frame_world(), FrameRoots { hals: [0, HAL2], ..roots() }, "AF8D9F0 is null");
        let mut m = frame_world();
        m.0.insert(HAL + HAL_PENDING, 0x7000_0000_0001);
        refuse(m, roots(), "+9DD0");
    }


    // r101: ELF literals for the unlock admission (live shapes from r101/r102).
    const UIDS: UnlockIds = UnlockIds {
        mesh_vptr: 0x7000_0A3F_5500,
        mesh_unlock: 0x7000_0255_7D30,
        buffer_unlock: 0x7000_0255_7DA0,
        glyph_vptr: 0x7000_0A3F_5698,
        glyph_unlock: 0x7000_036F_4BF0,
    };

    fn unlock_live() -> Mem {
        let mesh = HAL + 0x9BA8;
        let glyph = HAL + 0xC120;
        let (b0, b1) = (0x5_0000_0500usize, 0x5_0000_0450usize);
        let (bvt0, bvt1) = (0x7000_0A3E_AA88usize, 0x7000_0A3E_A9E8usize);
        Mem(HashMap::from([
            (HAL + 0xFD8, mesh),
            (mesh, UIDS.mesh_vptr),
            (UIDS.mesh_vptr + 0x10, UIDS.mesh_unlock),
            (mesh + 0x1F8, b0),
            (b0, bvt0),
            (bvt0 + 0x20, UIDS.buffer_unlock),
            (b0 + 0x58, b1),
            (b1, bvt1),
            (bvt1 + 0x20, UIDS.buffer_unlock),
            (HAL + 0xFE0, glyph),
            (glyph, UIDS.glyph_vptr),
            (UIDS.glyph_vptr + 0x10, UIDS.glyph_unlock),
        ]))
    }

    #[test]
    fn unlock_sites_are_the_six_elf_sites() {
        assert_eq!(unlock_kind(0x0051_29e1), Some(UnlockKind::Mesh));
        assert_eq!(unlock_kind(0x0051_2ad3), Some(UnlockKind::Mesh));
        assert_eq!(unlock_kind(0x0051_4121), Some(UnlockKind::Mesh));
        assert_eq!(unlock_kind(0x0051_2a01), Some(UnlockKind::Glyph));
        assert_eq!(unlock_kind(0x0051_2af3), Some(UnlockKind::Glyph));
        assert_eq!(unlock_kind(0x0051_4141), Some(UnlockKind::Glyph));
        assert_eq!(unlock_kind(0x0051_29aa), None);
        let image = 0x9_0000_0000usize;
        let ids = unlock_ids(image);
        assert_eq!(ids.mesh_vptr, image + 0x10000 + 0x0A3E_5500);
        assert_eq!(ids.mesh_unlock, image + 0x10000 + 0x0254_7D30);
        assert_eq!(ids.buffer_unlock, image + 0x10000 + 0x0254_7DA0);
        assert_eq!(ids.glyph_vptr, image + 0x10000 + 0x0A3E_5698);
        assert_eq!(ids.glyph_unlock, image + 0x10000 + 0x036E_4BF0);
    }

    #[test]
    fn unlock_admits_the_live_caches_and_refuses_foreign_shapes() {
        let mem = unlock_live();
        check_unlock(&mem, UIDS, UnlockKind::Mesh, HAL).unwrap();
        check_unlock(&mem, UIDS, UnlockKind::Glyph, HAL).unwrap();
        // An empty locked list is admitted too.
        let mut m = unlock_live();
        m.0.insert(HAL + 0x9BA8 + 0x1F8, 0);
        check_unlock(&m, UIDS, UnlockKind::Mesh, HAL).unwrap();
        let refuse = |edit: &dyn Fn(&mut Mem), kind, want: &str| {
            let mut m = unlock_live();
            edit(&mut m);
            let err = check_unlock(&m, UIDS, kind, HAL).unwrap_err().to_string();
            assert!(err.contains(want), "{err}");
        };
        // foreign pointer
        refuse(&|m| { m.0.insert(HAL + 0xFD8, HAL + 0x9000); }, UnlockKind::Mesh, "pointer 0x200009000");
        refuse(&|m| { m.0.insert(HAL + 0xFE0, HAL + 0x9BA8); }, UnlockKind::Glyph, "pointer 0x200009ba8");
        // foreign vptr
        refuse(&|m| { m.0.insert(HAL + 0x9BA8, UIDS.glyph_vptr); }, UnlockKind::Mesh, "vptr 0x70000a3f5698");
        refuse(&|m| { m.0.insert(HAL + 0xC120, UIDS.mesh_vptr); }, UnlockKind::Glyph, "vptr 0x70000a3f5500");
        // wrong slot
        refuse(&|m| { m.0.insert(UIDS.mesh_vptr + 0x10, 0x1234); }, UnlockKind::Mesh, "slot +10 0x1234");
        refuse(&|m| { m.0.insert(UIDS.glyph_vptr + 0x10, 0x1234); }, UnlockKind::Glyph, "slot +10 0x1234");
        // a buffer with a foreign +0x20 (the second one)
        refuse(&|m| { m.0.insert(0x7000_0A3E_A9E8 + 0x20, 0x26_A900); }, UnlockKind::Mesh, "locked buffer #1 0x500000450");
        // an unbounded list
        refuse(&|m| { m.0.insert(0x5_0000_0450 + 0x58, 0x5_0000_0500); }, UnlockKind::Mesh, "more than 64");
    }

    // r112: the mesh-cache deferred-destroy list of the second HAL (live kill
    // list K = 0x4_0000_1000). Entries: entry[i] with nodes; objects are batches
    // whose +50 is the entry (class 0A3E9108, slot +18 = null virtual), refcount 1.
    const K2: usize = 0x4_0000_1000;
    fn kill_world(shape: &[usize]) -> Mem {
        let mut m = frame_world();
        let mut prev = K2 + 0x48; // [K+48] = first entry
        for (e, &nodes) in shape.iter().enumerate() {
            let entry = 0x7_0000_0000 + e * 0x10_0000;
            m.0.insert(prev, entry);
            m.0.insert(entry, FIDS.kill_frame_vptr);
            m.0.insert(entry + 0x18, K2);
            let mut link = entry + 0x30;
            for n in 0..nodes {
                let node = entry + 0x1000 + n * 0x100;
                let obj = entry + 0x8_0000 + n * 0x100;
                m.0.insert(link, node);
                m.0.insert(node + 0x18, obj);
                m.0.insert(obj, FIDS.batch_vptr);
                m.0.insert(obj + 8, 0x11_0000_0001);
                m.0.insert(obj + 0x10, FIDS.batch_secondary);
                m.0.insert(obj + 0x50, entry);
                link = node + 8;
            }
            m.0.insert(link, entry + 0x28);
            prev = entry + 8;
        }
        m.0.insert(prev, K2 + 0x38);
        m
    }

    #[test]
    fn mesh_kill_list_admits_the_stock_drain_shapes() {
        // empty, the live r112a shape (one entry, one node), and 2 entries x several nodes
        for shape in [&[][..], &[1], &[3, 5]] {
            check_begin_frame(&kill_world(shape), FIDS, roots()).unwrap_or_else(|e| panic!("{shape:?}: {e:#}"));
        }
        // obj+58: zero or a readable refcounted object.
        let mut m = kill_world(&[1]);
        let obj = 0x7_0000_0000 + 0x8_0000;
        m.0.insert(obj + 0x58, 0x7_5000_0000);
        m.0.insert(0x7_5000_0000, 0x7000_0BBB_0000);
        m.0.insert(0x7_5000_0008, 2);
        check_begin_frame(&m, FIDS, roots()).unwrap();
    }

    #[test]
    fn mesh_kill_list_refuses_unmapped_members_by_name() {
        let entry = 0x7_0000_0000usize;
        let obj = entry + 0x8_0000;
        let refuse = |edit: &dyn Fn(&mut Mem), needle: &str| {
            let mut m = kill_world(&[1]);
            edit(&mut m);
            let e = format!("{:#}", check_begin_frame(&m, FIDS, roots()).unwrap_err());
            // The list-class and length refusals have no entry to describe; every
            // member refusal carries the "[entry ..." detail block.
            let whole_list = needle.contains("longer") || needle.contains("0A2DE210");
            assert!(e.contains(needle) && (whole_list || e.contains("[entry")), "{needle}: {e}");
        };
        refuse(&|m| { m.0.insert(K2, 0x7000_0A2D_0000); }, "not 0A2DE210");
        refuse(&|m| { m.0.insert(entry, 0x7000_0A3E_0000); }, "entry class 0x70000a3e0000");
        refuse(&|m| { m.0.insert(entry + 0x18, 0x4_0000_0000); }, "entry +18 is not the list itself");
        refuse(&|m| { m.0.insert(obj, 0x7000_0A3E_0001 & !7); }, "is not the mesh-cache batch");
        refuse(&|m| { m.0.insert(obj + 0x10, 0x7000_0A3E_0000); }, "is not the mesh-cache batch");
        refuse(&|m| {
            m.0.insert(obj + 0x50, 0x7_6000_0000);
            m.0.insert(0x7_6000_0000, 0x7000_0CCC_0000);
            m.0.insert(0x7000_0CCC_0018, 0x7000_0DDD_0000);
        }, "slot +18 is not the null virtual");
        refuse(&|m| { m.0.insert(obj + 0x58, 0x7_5000_0000); }, "not a readable refcounted object");
        // unbounded: the node loops to itself, and the entry list loops to itself.
        refuse(&|m| { m.0.insert(entry + 0x1000 + 8, entry + 0x1000); }, "longer than 4096");
        refuse(&|m| { m.0.insert(entry + 8, entry); }, "longer than 256");
    }
}
