//! CPU publication for the retail mode-one FXDB job at ELF 0x0654D2A0.
//!
//! Effects-owned: the catalog never names an archive, queue or renderer. The
//! archive reader is injected as [`MemberSource`]; producer-owned declaration
//! storage rides in the type parameter `S` (see `startup_effect_producers_slots`).

use crate::startup_effect_db::{EffectCatalog, MountedMember, decode_mode_one, name_hash};
use crate::startup_effect_host::MemberSource;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::sync::{Arc, Mutex};
use std::time::Instant;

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

pub struct FullEffectCatalog<S: ?Sized> {
    pub initial: Arc<EffectReadiness>,
    pub catalog: Arc<EffectCatalog>,
    pub semantics: EffectSemantics,
    extended: bool,
    /// Per-effect readiness, built once per name. The catalog is immutable
    /// after publication so a repeat request returns the identical Arc.
    readiness_cache: ReadinessCache,
    /// Producer-owned declaration storage. Reachable through `Deref`.
    slots: S,
}

impl<S: ?Sized> Deref for FullEffectCatalog<S> {
    type Target = S;
    fn deref(&self) -> &S {
        &self.slots
    }
}

impl<S: ?Sized> AsRef<EffectSemantics> for FullEffectCatalog<S> {
    fn as_ref(&self) -> &EffectSemantics {
        &self.semantics
    }
}

impl<S: Default> FullEffectCatalog<S> {
    pub fn prepare(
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
            slots: S::default(),
        })
    }

}

// Everything below is independent of the producer slot bag, so owners may view
// the published catalog through an unsized `dyn` slot trait (struct-tail unsizing).
impl<S: ?Sized> FullEffectCatalog<S> {
    pub fn full_catalog(&self) -> Arc<EffectCatalog> {
        Arc::clone(&self.catalog)
    }

    pub fn semantics(&self) -> &EffectSemantics {
        &self.semantics
    }

    pub fn contains_effect(&self, name: &str) -> bool {
        self.initial.effect(name).is_some() || self.catalog.effect(name).is_some()
    }

    pub fn effect_catalogs(&self) -> [&EffectCatalog; 2] {
        [self.initial.catalog(), &self.catalog]
    }

    /// Full effect CPU publication retains all raw inputs. Validate the
    /// interface through the existing decoder before admitting a consumer.
    pub fn prepare_effect(&self, name: &str) -> Result<Arc<EffectReadiness>> {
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

/// Read the mounted full FXDB member through `source` and decode it (mode one).
pub fn read_and_decode(
    source: &dyn MemberSource,
    expected_path: &str,
    opened_path: &str,
    length: i32,
    extended: bool,
) -> Result<Arc<EffectCatalog>> {
    let tid = std::thread::current().id();
    eprintln!("SkylineVice FXDB timing read_start tid={tid:?} bytes={length:#x}");
    let read_started = Instant::now();
    let read = source.read_member(length);
    eprintln!(
        "SkylineVice FXDB timing read_end tid={tid:?} bytes={:#x} elapsed_us={} ok={}",
        read.as_ref().map_or(0, Vec::len),
        read_started.elapsed().as_micros(),
        read.is_ok(),
    );
    let bytes = read?;
    let catalog = Arc::new(decode_mode_one(
        MountedMember {
            expected_path,
            opened_path,
            logical_len: usize::try_from(length)?,
            extended_stages: extended,
        },
        bytes,
    )?);
    ensure!(
        catalog.bytes()[catalog.parsed_len..] == [1, 0, 0, 0, 0],
        "unverified full FXDB trailing bytes"
    );
    Ok(catalog)
}

pub fn select_readiness<S: ?Sized>(
    initial: Option<&Arc<EffectReadiness>>,
    full: Option<&FullEffectCatalog<S>>,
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
        let got = select_readiness::<()>(Some(&init), None, "im")?;
        assert!(Arc::ptr_eq(&got, &init));
        assert!(select_readiness::<()>(Some(&init), None, "ambient_map").is_err());
        assert!(select_readiness::<()>(None, None, "im").is_err());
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
