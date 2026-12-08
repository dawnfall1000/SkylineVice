//! Deferred lighting structured buffers of `02522950` (cells `0B5E8ED0`/`0B5E8ED8`, views
//! `0B5E8EE0`/`0B5E8EE8`).
//!
//! Cut rework phase 2: the two `025D58D0` roots (returns `025229AF`/`02522A15`, served by the
//! row-189 post-shell owner in `startup_prim_grid_row189`) and their `0135DB40` full-range views
//! run stock; the shared owners create the native buffers keyed by the engine records stock
//! publishes. The 25 binding readers are not fenced. No native state is kept here.

/// Kept only because the shared renderer composition still carries this field
/// (`abi/renderer_resources.rs`, outside this family). It never holds an entry.
pub(crate) type Banks = std::collections::BTreeMap<usize, ()>;
