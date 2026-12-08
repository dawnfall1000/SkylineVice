//! Archive-side access to the engine default textures (r209).
//!
//! The title creates its 21 defaults itself (`01BC4120` -> `01BC7E10`, shared texture-family
//! owner) and stores the records in their engine cells. A native consumer resolves a default by
//! kind through the cell and the registry ([`sv_prim::startup_default_cells`]); no archive-owned
//! catalog, upload or guest publication exists.
pub(crate) use sv_prim::startup_default_cells::{DefaultImage, DefaultKind, resolve_default};

/// Which default a consumer names.
#[derive(Clone, Copy)]
pub(crate) enum SampledDefaultSource {
    /// The engine cell (ELF VA) of one of the 21 defaults.
    Backing(u32),
}

/// Resolve a default's native sampled image from its engine cell. `None` when the cell is empty
/// or its record is not owned by the registry (stock ran for its arguments).
pub fn acquire_sampled_default(image: usize, source: SampledDefaultSource) -> Option<DefaultImage> {
    let kind = match source {
        SampledDefaultSource::Backing(cell) => DefaultKind::from_cell(cell as usize)?,
    };
    resolve_default(image, kind)
}
