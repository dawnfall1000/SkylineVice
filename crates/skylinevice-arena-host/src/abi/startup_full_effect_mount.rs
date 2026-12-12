//! Archive/arena composition of the full-FXDB publication (ELF 0x0654D2A0).
//! Adapts the title archive reader to `effects::MemberSource`, owns the
//! `ARCHIVE_STARTUP` lookups and the post-publication ambient-compute hook.
//! The CPU catalog itself lives in `startup_full_effects`.
use crate::startup_row181_terrain_compute as terrain_compute;
use super::{
    startup_effect_producers_slots::Slots,
    startup_full_effects as catalog,
};
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_title_memory::title_path;
use crate::startup_effect_host::MemberSource;
use crate::startup_full_effect_io::MountedEffectReader;
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[path = "../sched/startup_weathering_pipeline.rs"]
pub(crate) mod startup_weathering_pipeline;

pub(crate) type FullEffectCatalog = catalog::FullEffectCatalog<Slots>;

// Declare before the lock guard so diagnostics run after it has been released.
struct ArchiveLockWait {
    phase: &'static str,
    elapsed: Duration,
}

impl Drop for ArchiveLockWait {
    fn drop(&mut self) {
        if self.elapsed > Duration::from_secs(1) {
            eprintln!(
                "SkylineVice FXDB timing archive_lock phase={} tid={:?} wait_us={}",
                self.phase,
                std::thread::current().id(),
                self.elapsed.as_micros(),
            );
        }
    }
}

static MODE_ONE_READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000
    });
static PENDING_STOCK_SHADER_COPIES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RendererCompletionEventCounter") + 0x10000
    });
static EXTENDED_STAGES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RetailFxdbExtendedStageGate") + 0x10000
    });

/// The arena adapts the borrowed stream handle to the CPU catalog API.
struct StreamMember(MountedEffectReader);

impl MemberSource for StreamMember {
    fn read_member(&self, logical_len: i32) -> Result<Vec<u8>> {
        self.0.read(logical_len)
    }
}

impl crate::startup_post_services::PostSlots for Slots {
    fn deferred_gbuffer_fill(&self) -> &crate::startup_output::startup_deferred_gbuffer_fill::DeclarationSlot {
        &self.deferred_gbuffer_fill
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Post's view of the same published catalog (unsized slot bag).
pub(crate) fn post_full_effects() -> Result<Arc<crate::startup_post_services::FullEffectCatalog>> {
    Ok(full_effects()?)
}

/// `None` when the archive bank or catalog is unpublished; only a poisoned lock errs.
pub(crate) fn post_mounted_full_effects()
-> Result<Option<Arc<crate::startup_post_services::FullEffectCatalog>>> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    Ok(archive
        .as_ref()
        .and_then(|archive| archive.composition.full_effects.clone())
        .map(|full| full as Arc<crate::startup_post_services::FullEffectCatalog>))
}

pub(crate) fn full_effects() -> Result<Arc<FullEffectCatalog>> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    let archive = archive.as_ref().context("missing native archive bank")?;
    archive
        .composition.full_effects
        .as_ref()
        .cloned()
        .context("missing mounted full FXDB owner")
}

/// Effect readiness for a CPU owner that can run before the mode-one full FXDB
/// is mounted. The startup worker publishes the row-180 unlit `im` state while
/// the full catalog is still loading on another thread; `im` lives in the
/// init FXDB, whose readiness is the same `Arc` the full catalog later reuses
/// (`prepare_effect` and `prepare` both pin it). Names the init FXDB does not
/// carry still require the full owner and keep failing until it is mounted.
pub(crate) fn effect_readiness(name: &str) -> Result<Arc<EffectReadiness>> {
    let (initial, full) = {
        let archive = ARCHIVE_STARTUP
            .lock()
            .ok()
            .context("archive owner lock poisoned")?;
        let archive = archive.as_ref().context("missing native archive bank")?;
        (
            archive.composition.effects.as_ref().map(|init| Arc::clone(&init.readiness)),
            archive.composition.full_effects.as_ref().cloned(),
        )
    };
    catalog::select_readiness(initial.as_ref(), full.as_deref(), name)
}

/// Canonical effect name for an effect-registry key (`catalog::select_by_hash`).
/// Before the full FXDB mounts, a key the init FXDB carries (`im`) is named from
/// the init owner; `retain_effect` then builds its object from the same init
/// readiness (`effect_readiness`) and init semantics (`semantic_source`). Other
/// keys err until the full owner is published, so the registry caches no verdict.
pub(crate) fn registry_effect_name(hash: u32) -> Result<Option<String>> {
    let (initial, full) = {
        let archive = ARCHIVE_STARTUP
            .lock()
            .ok()
            .context("archive owner lock poisoned")?;
        let archive = archive.as_ref().context("missing native archive bank")?;
        (
            archive.composition.effects.as_ref().map(|init| Arc::clone(&init.readiness)),
            archive.composition.full_effects.as_ref().cloned(),
        )
    };
    catalog::effect_name_by_hash(initial.as_deref(), full.as_deref(), hash)
}

// 0851EE30..0851EE48 publishes each explicit key, including repeats. The
// title interner owns LOD policy and calls the native packer at 0394D3F0.
fn replay_samplers<'a>(
    keys: impl Iterator<Item = &'a [u8; 36]>,
    mut lock: impl FnMut(),
    mut intern: impl FnMut(&[u8; 36]) -> u32,
    mut unlock: impl FnMut(),
) -> (usize, std::collections::BTreeSet<u32>) {
    let mut ids = std::collections::BTreeSet::new();
    let mut count = 0;
    for key in keys {
        lock();
        let id = intern(key);
        unlock();
        ids.insert(id);
        count += 1;
    }
    (count, ids)
}

/// # Safety
/// The pinned mode-one loader holds the mapped retail image and runs on
/// the title thread with the renderer state registry initialized.
unsafe fn publish_samplers(image: *const u8, owner: &FullEffectCatalog) -> Result<()> {
    type Lock = unsafe extern "sysv64" fn(*mut u8);
    type Intern = unsafe extern "sysv64" fn(*const u8) -> u32;
    let helper = |va: usize, prologue: &[u8; 8]| -> Result<*const u8> {
        let at = unsafe { image.add(va + 0x10000) };
        ensure!(
            unsafe { at.cast::<[u8; 8]>().read_unaligned() } == *prologue,
            "unexpected sampler helper bytes at ELF {va:#010x}"
        );
        Ok(at)
    };
    let entry = b"\x55\x48\x89\xe5\x41\x57\x41\x56";
    let lock = helper(sv_core::sym!("PedSamplerStockReplayCall"), entry)?;
    let unlock = helper(
        sv_core::sym!("FrameEndDeferredMutationUnlock"),
        b"\x48\x8b\x07\x4c\x8b\x47\x08\xff",
    )?;
    let intern = helper(sv_core::sym!("InternTextStateDescription"), entry)?;
    // SAFETY: verified retail SysV entry points and the same state lock
    // passed by the effect deserializer. Each key spans all 36 raw bytes.
    let mutex = unsafe { image.add(sv_core::sym!("RendererDefaultStateInternLock") + 0x10000).cast_mut() };
    let lock: Lock = unsafe { std::mem::transmute(lock) };
    let unlock: Lock = unsafe { std::mem::transmute(unlock) };
    let intern: Intern = unsafe { std::mem::transmute(intern) };
    let (count, ids) = replay_samplers(
        owner.catalog.sampler_keys(),
        || unsafe { lock(mutex) },
        |key| unsafe { intern(key.as_ptr()) },
        || unsafe { unlock(mutex) },
    );
    eprintln!(
        "SkylineVice FXDB explicit samplers rows={count} unique={} ids={ids:?}",
        ids.len()
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn full_fxdb_sampler_replay_locks_each_row_including_repeats() {
    use std::cell::RefCell;
    let events = RefCell::new(Vec::new());
    let keys = [[67; 36], [64; 36], [67; 36]];
    let (count, ids) = replay_samplers(
        keys.iter(),
        || events.borrow_mut().push(0),
        |key| {
            events.borrow_mut().push(key[35]);
            u32::from(key[0])
        },
        || events.borrow_mut().push(1),
    );
    assert_eq!(events.into_inner(), [0, 67, 1, 0, 64, 1, 0, 67, 1]);
    assert_eq!(count, 3);
    assert_eq!(ids.into_iter().collect::<Vec<_>>(), [64, 67]);
}

/// # Safety
/// Called only at the pinned mode-one read cut. All guest spans and the
/// mounted stream must satisfy the original loader's checked ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_load_full_effect_member(
    image: *const u8,
    stream: *const usize,
    opened: *const u8,
    basename: *const u8,
    length: i32,
    expected_vtable: usize,
) -> bool {
    let result = std::panic::catch_unwind(|| -> Result<()> {
        ensure!(
            expected_vtable.checked_sub(sv_core::sym!("ArenaAttachGlobal231") + 0x10000)
                == Some(image.addr()),
            "unexpected full FXDB image"
        );
        let cold = || unsafe {
            (*image.add(*MODE_ONE_READY).cast::<AtomicU8>()).load(Ordering::Acquire) == 0
                && (*image.add(*PENDING_STOCK_SHADER_COPIES).cast::<AtomicU32>())
                    .load(Ordering::Acquire)
                    == 0
        };
        ensure!(
            cold(),
            "full FXDB already ready or stock shader copies pending"
        );
        let tid = std::thread::current().id();
        let extended = unsafe { image.add(*EXTENDED_STAGES).read() } & 1 != 0;
        let (initial, semantics) = {
            let wait_started = Instant::now();
            let _wait;
            let archive = ARCHIVE_STARTUP.lock();
            _wait = ArchiveLockWait {
                phase: "seed",
                elapsed: wait_started.elapsed(),
            };
            let archive = archive.ok().context("archive owner lock poisoned")?;
            let archive = archive.as_ref().context("missing native archive bank")?;
            ensure!(
                archive.composition.full_effects.is_none(),
                "full FXDB already published"
            );
            let init = archive
                .composition.effects
                .as_ref()
                .context("missing init FXDB seed owner")?;
            (Arc::clone(&init.readiness), init.semantics.clone())
        };
        let basename_string = unsafe { title_path(basename, 0x40) }?;
        let expected = format!("platform:/shaders/v2/fxdb/{basename_string}.fxdb");
        let opened_string = unsafe { title_path(opened, 0x100) }?;
        let source = StreamMember(unsafe {
            MountedEffectReader::new(stream, opened, basename, expected_vtable)
        });
        let catalog = catalog::read_and_decode(&source, &expected, &opened_string, length, extended)?;
        crate::startup_output::startup_row180_passtables::world_profile_publication::admit_member(
            image.addr(),
            &catalog,
        );
        eprintln!("SkylineVice FXDB timing prepare_start tid={tid:?}");
        let prepare_started = Instant::now();
        let owner = FullEffectCatalog::prepare(initial, catalog, semantics, extended);
        eprintln!(
            "SkylineVice FXDB timing prepare_end tid={tid:?} elapsed_us={} ok={}",
            prepare_started.elapsed().as_micros(),
            owner.is_ok(),
        );
        let owner = Arc::new(owner?);
        unsafe { publish_samplers(image, &owner) }?;
        // Prebuild this independently optional producer without holding the
        // archive lock. A refusal remains a localized native terrain miss,
        // not an unrelated full-catalog loader failure.
        if let Err(error) = terrain_compute::prebuild(&owner) {
            eprintln!("SkylineVice terrain pipeline prebuild refused: {error:#}");
        }
        if let Err(error) = owner.prepare_effect("ambient_map").and_then(|readiness| {
            crate::startup_ambient_compute::prepare(image.addr(), &readiness)
        }) {
            eprintln!("SkylineVice ambient pipeline prebuild refused: {error:#}");
        }
        let mut weathering_shaders = match owner.prepare_effect("weathering") {
            Ok(readiness) => Some(startup_weathering_pipeline::prepare(&readiness)),
            Err(error) => {
                eprintln!("SkylineVice Weathering FXDB readiness refused: {error:#}");
                None
            }
        };
        let wait_started = Instant::now();
        let _wait;
        let archive_guard = ARCHIVE_STARTUP.lock();
        _wait = ArchiveLockWait {
            phase: "publish",
            elapsed: wait_started.elapsed(),
        };
        let mut archive_guard = archive_guard.ok().context("archive owner lock poisoned")?;
        let archive = archive_guard.as_mut().context("missing native archive bank")?;
        let init = archive
            .composition.effects
            .as_ref()
            .context("missing init FXDB seed owner")?;
        ensure!(
            cold()
                && archive.composition.full_effects.is_none()
                && Arc::ptr_eq(&init.readiness, &owner.initial),
            "full FXDB publication lost its init owner or late readiness gate"
        );
        eprintln!(
            "SkylineVice published {} mounted full FXDB effects, family counts {:?}, merged semantic counters {:?}, extended={extended}",
            owner.catalog.effects.len(),
            owner.catalog.stages.each_ref().map(Vec::len),
            owner.semantics.counters(),
        );
        let publish_weathering = weathering_shaders.is_some().then(|| {
            startup_weathering_pipeline::publish(image.addr(), &mut weathering_shaders)
        });
        archive.composition.full_effects = Some(Arc::clone(&owner));
        drop(archive_guard);
        if let Some(Err(error)) = publish_weathering {
            eprintln!("SkylineVice Weathering shaders publication refused: {error:#}");
        }
        Ok(())
    });
    match result {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice full FXDB publication refused: {error:#}");
            false
        }
        Err(_) => false,
    }
}

