//! Narrow reads from the archive-owned early IM publication.
use anyhow::{Context, Result};
use std::sync::{Arc, OnceLock};
use sv_effects::startup_effect_readiness::EffectReadiness;

pub(crate) type DiagnosticIm = (Arc<EffectReadiness>, (usize, usize));

pub(crate) struct ArchiveServices {
    pub(crate) registered_vertex: fn(u32, &[u32]) -> Result<usize>,
    pub(crate) diagnostic_im: fn() -> Result<DiagnosticIm>,
    pub(crate) fog_vertex: fn(&[u32]) -> Result<usize>,
    pub(crate) verify_early_im: fn(&Arc<EffectReadiness>, usize) -> Result<()>,
}

static SERVICES: OnceLock<ArchiveServices> = OnceLock::new();

pub(crate) fn register(services: ArchiveServices) {
    SERVICES.get_or_init(|| services);
}

pub(crate) fn registered_vertex(destination: u32, words: &[u32]) -> Result<usize> {
    let read = SERVICES
        .get()
        .context("missing archive owner")?
        .registered_vertex;
    read(destination, words)
}

pub(crate) fn diagnostic_im() -> Result<DiagnosticIm> {
    let read = SERVICES
        .get()
        .context("missing archive owner")?
        .diagnostic_im;
    read()
}

pub(crate) fn fog_vertex(words: &[u32]) -> Result<usize> {
    let read = SERVICES
        .get()
        .context("missing im vertex owner")?
        .fog_vertex;
    read(words)
}

pub(crate) fn verify_early_im(readiness: &Arc<EffectReadiness>, ordinal: usize) -> Result<()> {
    let read = SERVICES
        .get()
        .context("missing archive owner")?
        .verify_early_im;
    read(readiness, ordinal)
}

