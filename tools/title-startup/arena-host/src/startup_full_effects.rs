//! CPU publication for the retail mode-one FXDB job at ELF 0x0654D2A0.

use super::{ARCHIVE_STARTUP, read_full_effect_member, title_path};
use crate::startup_effect_db::{EffectCatalog, MountedMember, decode_mode_one, name_hash};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

const MODE_ONE_READY: usize = 0x0E40_2031;
const PENDING_STOCK_SHADER_COPIES: usize = 0x0E3E_0358;
const EXTENDED_STAGES: usize = 0x0E7D_2180;

#[path = "startup_row180_smh_bridge.rs"]
mod startup_row180_smh_bridge;

pub(crate) struct FullEffectCatalog {
    initial: Arc<EffectReadiness>,
    catalog: Arc<EffectCatalog>,
    semantics: EffectSemantics,
    extended: bool,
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
        Ok(Arc::new(EffectReadiness::build_for_effect(
            Arc::clone(&self.catalog),
            self.extended,
            name,
        )?))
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
        let extended = unsafe { image.add(EXTENDED_STAGES).read() } & 1 != 0;
        let (initial, semantics) = {
            let archive = ARCHIVE_STARTUP
                .lock()
                .ok()
                .context("archive owner lock poisoned")?;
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
        let bytes =
            unsafe { read_full_effect_member(stream, opened, basename, length, expected_vtable) }?;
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
        let owner = FullEffectCatalog::prepare(initial, catalog, semantics, extended)?;
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .ok()
            .context("archive owner lock poisoned")?;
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
        archive.full_effects = Some(Arc::new(owner));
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
