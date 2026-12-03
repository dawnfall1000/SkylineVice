//! CPU publication for the retail mode-one FXDB job at ELF 0x0654D2A0.

use super::{ARCHIVE_STARTUP, read_full_effect_member, title_path};
use crate::startup_effect_db::{EffectCatalog, MountedMember, decode_mode_one, name_hash};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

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

const MODE_ONE_READY: usize = 0x0E40_2031;
const PENDING_STOCK_SHADER_COPIES: usize = 0x0E3E_0358;
const EXTENDED_STAGES: usize = 0x0E7D_2180;


/// Build-once map keyed by effect name. Errors are not cached, so a refused
/// effect keeps refusing through the original builder.
#[derive(Default)]
struct ReadinessCache(Mutex<BTreeMap<String, Arc<EffectReadiness>>>);

impl ReadinessCache {
    fn get_or_build(
        &self,
        name: &str,
        build: impl FnOnce() -> Result<Arc<EffectReadiness>>,
    ) -> Result<Arc<EffectReadiness>> {
        let mut cache = self.0.lock().ok();
        if let Some(hit) = cache.as_ref().and_then(|cache| cache.get(name)) {
            return Ok(Arc::clone(hit));
        }
        let built = build()?;
        if let Some(cache) = cache.as_mut() {
            cache.insert(name.to_owned(), Arc::clone(&built));
        }
        Ok(built)
    }
}

pub(crate) struct FullEffectCatalog {
    initial: Arc<EffectReadiness>,
    catalog: Arc<EffectCatalog>,
    semantics: EffectSemantics,
    extended: bool,
    /// Per-effect readiness, built once per name. The catalog is immutable
    /// after publication so a repeat request returns the identical Arc.
    readiness_cache: ReadinessCache,
    pub(super) row180_binning: super::startup_row180_binning::Declarations,
    pub(super) row180_rope: super::startup_row180_rope::Declarations,
    pub(super) row180_effects: super::startup_row180_effects::Declarations,
    pub(super) deferred_gbuffer_fill: super::startup_deferred_gbuffer_fill::DeclarationSlot,
    pub(super) row180_late_effects: super::startup_row180_late_effects::Declarations,
    pub(super) row180_vehicle_effects: super::startup_row180_vehicle_effects::Declarations,
    pub(super) row180_hair_graph: super::startup_row180_hair_graph::Declarations,
    pub(super) row180_hair_recipes: super::startup_row180_hair_recipes::Banks,
    pub(super) bvh_skinning: super::startup_bvh_skinning::Declarations,
    pub(super) row180_bvh_callbacks: super::startup_row180_bvh_callbacks::Registration,
}

impl FullEffectCatalog {
    fn prepare(
        initial: Arc<EffectReadiness>,
        catalog: Arc<EffectCatalog>,
        semantics: EffectSemantics,
        extended: bool,
    ) -> Result<Self> {
        let init = initial.catalog();
        let effect_hashes: BTreeSet<_> = init
            .effects
            .iter()
            .map(|effect| name_hash(&init.bytes()[effect.name.clone()]))
            .collect();
        for effect in &catalog.effects {
            let key = name_hash(&catalog.bytes()[effect.name.clone()]);
            ensure!(
                !effect_hashes.contains(&key),
                "duplicate full FXDB effect key {key:08x}"
            );
        }
        // The stock shared-record table keeps its existing owner on a key
        // hit. The admitted pair has byte-identical duplicates.
        for (key, span) in &catalog.side_records {
            if let Some(old) = init.side_records.get(key) {
                ensure!(
                    catalog.bytes()[span.clone()] == init.bytes()[old.clone()],
                    "conflicting full FXDB shared record {key:08x}"
                );
            }
        }
        let semantics = semantics.extend_full_catalog(&catalog)?;
        Ok(Self {
            initial,
            catalog,
            semantics,
            extended,
            readiness_cache: Default::default(),
            row180_binning: Default::default(),
            row180_rope: Default::default(),
            row180_effects: Default::default(),
            deferred_gbuffer_fill: Default::default(),
            row180_late_effects: Default::default(),
            row180_vehicle_effects: Default::default(),
            row180_hair_graph: Default::default(),
            row180_hair_recipes: Default::default(),
            bvh_skinning: Default::default(),
            row180_bvh_callbacks: Default::default(),
        })
    }

    pub(crate) fn full_catalog(&self) -> Arc<EffectCatalog> {
        Arc::clone(&self.catalog)
    }

    pub(crate) fn semantics(&self) -> &EffectSemantics {
        &self.semantics
    }

    pub(crate) fn contains_effect(&self, name: &str) -> bool {
        self.initial.effect(name).is_some() || self.catalog.effect(name).is_some()
    }

    pub(crate) fn effect_catalogs(&self) -> [&EffectCatalog; 2] {
        [self.initial.catalog(), &self.catalog]
    }

    /// Full effect CPU publication retains all raw inputs. Validate the
    /// interface through the existing decoder before admitting a consumer.
    pub(crate) fn prepare_effect(&self, name: &str) -> Result<Arc<EffectReadiness>> {
        if self.initial.effect(name).is_some() {
            return Ok(Arc::clone(&self.initial));
        }
        self.readiness_cache.get_or_build(name, || {
            Ok(Arc::new(EffectReadiness::build_for_effect(
                Arc::clone(&self.catalog),
                self.extended,
                name,
            )?))
        })
    }
}

pub(crate) fn full_effects() -> Result<Arc<FullEffectCatalog>> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    let archive = archive.as_ref().context("missing native archive bank")?;
    archive
        .full_effects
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
            archive.effects.as_ref().map(|init| Arc::clone(&init.readiness)),
            archive.full_effects.as_ref().cloned(),
        )
    };
    select_readiness(initial.as_ref(), full.as_deref(), name)
}

fn select_readiness(
    initial: Option<&Arc<EffectReadiness>>,
    full: Option<&FullEffectCatalog>,
    name: &str,
) -> Result<Arc<EffectReadiness>> {
    if let Some(full) = full {
        return full.prepare_effect(name);
    }
    let initial = initial.context("missing init FXDB seed owner")?;
    ensure!(
        initial.effect(name).is_some(),
        "effect {name} needs the mounted full FXDB owner, which is not published yet"
    );
    Ok(Arc::clone(initial))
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
            expected_vtable.checked_sub(0x0A3E_CA50) == Some(image.addr()),
            "unexpected full FXDB image"
        );
        let cold = || unsafe {
            (*image.add(MODE_ONE_READY).cast::<AtomicU8>()).load(Ordering::Acquire) == 0
                && (*image.add(PENDING_STOCK_SHADER_COPIES).cast::<AtomicU32>())
                    .load(Ordering::Acquire)
                    == 0
        };
        ensure!(
            cold(),
            "full FXDB already ready or stock shader copies pending"
        );
        let tid = std::thread::current().id();
        let extended = unsafe { image.add(EXTENDED_STAGES).read() } & 1 != 0;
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
                archive.full_effects.is_none(),
                "full FXDB already published"
            );
            let init = archive
                .effects
                .as_ref()
                .context("missing init FXDB seed owner")?;
            (Arc::clone(&init.readiness), init.semantics.clone())
        };
        let basename_string = unsafe { title_path(basename, 0x40) }?;
        let expected = format!("platform:/shaders/v2/fxdb/{basename_string}.fxdb");
        let opened_string = unsafe { title_path(opened, 0x100) }?;
        eprintln!("SkylineVice FXDB timing read_start tid={tid:?} bytes={length:#x}");
        let read_started = Instant::now();
        let read =
            unsafe { read_full_effect_member(stream, opened, basename, length, expected_vtable) };
        eprintln!(
            "SkylineVice FXDB timing read_end tid={tid:?} bytes={:#x} elapsed_us={} ok={}",
            read.as_ref().map_or(0, Vec::len),
            read_started.elapsed().as_micros(),
            read.is_ok(),
        );
        let bytes = read?;
        let catalog = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: &expected,
                opened_path: &opened_string,
                logical_len: usize::try_from(length)?,
                extended_stages: extended,
            },
            bytes,
        )?);
        ensure!(
            catalog.bytes()[catalog.parsed_len..] == [1, 0, 0, 0, 0],
            "unverified full FXDB trailing bytes"
        );
        eprintln!("SkylineVice FXDB timing prepare_start tid={tid:?}");
        let prepare_started = Instant::now();
        let owner = FullEffectCatalog::prepare(initial, catalog, semantics, extended);
        eprintln!(
            "SkylineVice FXDB timing prepare_end tid={tid:?} elapsed_us={} ok={}",
            prepare_started.elapsed().as_micros(),
            owner.is_ok(),
        );
        let owner = owner?;
        let wait_started = Instant::now();
        let _wait;
        let archive = ARCHIVE_STARTUP.lock();
        _wait = ArchiveLockWait {
            phase: "publish",
            elapsed: wait_started.elapsed(),
        };
        let mut archive = archive.ok().context("archive owner lock poisoned")?;
        let archive = archive.as_mut().context("missing native archive bank")?;
        let init = archive
            .effects
            .as_ref()
            .context("missing init FXDB seed owner")?;
        ensure!(
            cold()
                && archive.full_effects.is_none()
                && Arc::ptr_eq(&init.readiness, &owner.initial),
            "full FXDB publication lost its init owner or late readiness gate"
        );
        eprintln!(
            "SkylineVice published {} mounted full FXDB effects, family counts {:?}, merged semantic counters {:?}, extended={extended}",
            owner.catalog.effects.len(),
            owner.catalog.stages.each_ref().map(Vec::len),
            owner.semantics.counters(),
        );
        let owner = Arc::new(owner);
        archive.full_effects = Some(Arc::clone(&owner));
        if let Ok(readiness) = owner.prepare_effect("ambient_map") {
            let _ = crate::startup_ambient_compute::prepare(readiness);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Stop r10-1a: the worker publishes the unlit `im` owner before the full
    /// FXDB is mounted; the init readiness must serve it, nothing else.
    #[test]
    fn init_readiness_serves_im_before_full_mount() -> Result<()> {
        use crate::startup_effect_db::decode_mode_zero;
        let file = std::env::var("SKYLINEVICE_UI_FIXTURE_FXDB")
            .unwrap_or_else(|_| "D:/SkylineVice/target/ps5-fxdb-mounted-input.bin".into());
        let Ok(bytes) = std::fs::read(file) else { return Ok(()) };
        let member = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: member,
                opened_path: member,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let init = Arc::new(EffectReadiness::build_for_effect(catalog, false, "im")?);
        let got = select_readiness(Some(&init), None, "im")?;
        assert!(Arc::ptr_eq(&got, &init));
        assert!(select_readiness(Some(&init), None, "ambient_map").is_err());
        assert!(select_readiness(None, None, "im").is_err());
        Ok(())
    }
    use std::io::{Read, Seek, SeekFrom};

    fn mounted() -> Option<Arc<EffectCatalog>> {
        let path = std::env::var("SKYLINEVICE_SHADERS_RPF")
            .unwrap_or("G:/GTAVIPS5/shaders.rpf".into());
        let mut file = std::fs::File::open(path).ok()?;
        file.seek(SeekFrom::Start(0x40000)).ok()?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes).ok()?;
        let p = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        decode_mode_one(
            crate::startup_effect_db::MountedMember {
                expected_path: p,
                opened_path: p,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .ok()
        .map(Arc::new)
    }

    #[test]
    fn cached_readiness_is_the_single_uncached_result() {
        let Some(catalog) = mounted() else {
            eprintln!("local shaders.rpf not present; skipped");
            return;
        };
        let cache = ReadinessCache::default();
        let mut builds = 0;
        let mut get = |name: &str| {
            cache.get_or_build(name, || {
                builds += 1;
                Ok(Arc::new(EffectReadiness::build_for_effect(
                    Arc::clone(&catalog),
                    false,
                    name,
                )?))
            })
        };
        for name in ["ambient_map", "postfx_aces", "decoration"] {
            let first = get(name).unwrap();
            let again = get(name).unwrap();
            assert!(Arc::ptr_eq(&first, &again));
            let fresh = EffectReadiness::build_for_effect(Arc::clone(&catalog), false, name)
                .unwrap();
            assert_eq!(first.effects().len(), fresh.effects().len());
            for (x, y) in first.effects().iter().zip(fresh.effects()) {
                assert_eq!((x.ordinal, &x.name), (y.ordinal, &y.name));
                assert_eq!(x.local_stages, y.local_stages);
                assert_eq!(x.techniques.len(), y.techniques.len());
                assert_eq!(x.passes.len(), y.passes.len());
            }
            for (family, stages) in catalog.stages.iter().enumerate() {
                for ordinal in 0..stages.len() {
                    let id = crate::startup_effect_readiness::StageId {
                        family: family as u8,
                        ordinal: ordinal as u32,
                    };
                    let key = |r: &EffectReadiness| {
                        r.stage(id).map(|stage| (stage.id, stage.name.clone(), stage.key, stage.wrapper.clone(), stage.program.is_some()))
                    };
                    assert_eq!(key(&first), key(&fresh));
                }
            }
        }
        assert!(get("no_such_effect").is_err());
        assert!(get("no_such_effect").is_err());
        assert_eq!(builds, 3 + 2);
    }
}
