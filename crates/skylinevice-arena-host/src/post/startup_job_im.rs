//! Native mode-2 startup job owner for the mounted `im` registration.

use sv_effects::startup_default_tail::{ColorBlend, ColorRecipe};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness};
use crate::startup_job_im_resources::{JOB_IM_DESCRIPTION, JOB_IM_SOURCE_BYTES};
use anyhow::{Context, Result, ensure};
use std::fmt;
use std::sync::Arc;

const MOUNTED_PATH: &str = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum JobImGroup {
    Primary,
    Secondary,
}

/// Retail enters its child-allocation failure path for this group.
#[derive(Debug)]
pub(crate) struct JobImChildAllocation(pub JobImGroup);

impl fmt::Display for JobImChildAllocation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "mode-2 im {:?} child allocation failed", self.0)
    }
}

impl std::error::Error for JobImChildAllocation {}

pub(crate) struct JobIm<R> {
    readiness: Arc<EffectReadiness>,
    pub(crate) effect_ordinal: usize,
    pub(crate) color: ColorRecipe,
    pub(crate) primary: Arc<R>,
    pub(crate) secondary: Arc<R>,
}

impl<R> JobIm<R> {
    /// The startup job looks up the effect. Each translated consumer supplies its
    /// own technique name and variation from the mounted effect.
    #[allow(dead_code)] // The later map and draw cuts are still guarded.
    pub(crate) fn pass(&self, technique: &str, variation: usize) -> Option<&PassReadiness> {
        let effect = self.readiness.effects().get(self.effect_ordinal)?;
        let selector = self.readiness.technique(effect, technique)?.ordinal;
        effect.pass(selector, variation)
    }
}

/// Build both groups in retail order from the same CPU source. Snapshot the
/// mounted readiness and registered ordinal from one archive generation, then
/// release its lock before the constructor can wait on the renderer.
/// The caller publishes this owner only on success and keeps the device alive
/// through its last submission and resource retirement.
pub(crate) fn prepare_job_im<R>(
    readiness: Arc<EffectReadiness>,
    registered_im_ordinal: usize,
    mut create: impl FnMut([u8; 14], &[u8]) -> Result<Option<Arc<R>>>,
) -> Result<JobIm<R>> {
    ensure!(
        readiness.catalog().logical_path.as_ref() == MOUNTED_PATH,
        "unsupported mode-2 im FXDB member"
    );
    let im = readiness
        .effect("im")
        .context("missing mounted im effect")?;
    let effect_ordinal = im.ordinal;
    ensure!(
        effect_ordinal == registered_im_ordinal,
        "mode-2 im readiness and semantic registration disagree"
    );

    // The interner at 0x02D6024A discards its returned ID. Retain the recipe
    // itself so future translated consumers can use the native state cache.
    let color = ColorRecipe {
        target_blend: [ColorBlend::Disabled; 8],
        target_write_mask: [0, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf],
    };
    let mut source = Vec::new();
    source
        .try_reserve_exact(JOB_IM_SOURCE_BYTES)
        .context("allocate mode-2 im shared texture source")?;
    source.resize(JOB_IM_SOURCE_BYTES, 0);

    let mut construct = |group| -> Result<Arc<R>> {
        create(JOB_IM_DESCRIPTION, &source)
            .with_context(|| format!("initialize mode-2 im {group:?} texture group"))?
            .ok_or_else(|| JobImChildAllocation(group).into())
    };
    let primary = construct(JobImGroup::Primary)?;
    let secondary = construct(JobImGroup::Secondary)?;
    ensure!(
        !Arc::ptr_eq(&primary, &secondary),
        "mode-2 im texture groups require distinct owners"
    );
    Ok(JobIm {
        readiness,
        effect_ordinal,
        color,
        primary,
        secondary,
    })
}
