//! Pass registry of the native frame graph (wave 2-B interface contract).
//!
//! Each pass module exports `pub fn native_passes() -> Vec<Arc<dyn NativePass>>`; the registry
//! is filled once at init from the geometry (B2), lighting (B3) and post (B4) modules and looked
//! up by `PassId`. Ids are the S5 pass-list ids: `MV-01..MV-17` (main view, S5 section 5) and
//! `PO-01..PO-28` (post chain, S5 section 6). An unknown id or a pass whose `range()` is outside
//! its group is a named registration error. Several passes may share one id (one S5 group can
//! hold geometry and lighting work, e.g. MV-08 / range 70); they run in registration order
//! (geometry, lighting, post) at the group's position in the pass list.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Result, bail, ensure};
use sv_frame::frame_graph::{NativePass, PassId, RangeId};

use super::passlist::MV_GROUPS;

/// Post-chain ids and the command ranges each covers (S5 section 6 table).
pub static PO_GROUPS: [(&str, &[u16]); 28] = [
    ("PO-01", &[137]),
    ("PO-02", &[137]),
    ("PO-03", &[137]),
    ("PO-04", &[137]),
    ("PO-05", &[137]),
    ("PO-06", &[137]),
    ("PO-07", &[137]),
    ("PO-08", &[137]),
    ("PO-09", &[139]),
    ("PO-10", &[143]),
    ("PO-11", &[145]),
    ("PO-12", &[145]),
    ("PO-13", &[145]),
    ("PO-14", &[147, 148]),
    ("PO-15", &[148]),
    ("PO-16", &[150, 152, 154, 156, 157]),
    ("PO-17", &[157]),
    ("PO-18", &[157, 158, 161, 163]),
    ("PO-19", &[163, 165]),
    ("PO-20", &[165]),
    ("PO-21", &[167, 169, 171]),
    ("PO-22", &[171]),
    ("PO-23", &[171]),
    ("PO-24", &[171]),
    ("PO-25", &[173, 174]),
    ("PO-26", &[174]),
    ("PO-27", &[174]),
    ("PO-28", &[174]),
];

/// Ranges a pass id may record into; `None` for an id outside S5.
pub fn id_ranges(id: PassId) -> Option<Vec<RangeId>> {
    if id.0.starts_with("MV-") {
        let ranges: Vec<RangeId> = MV_GROUPS.iter().filter(|(_, g)| *g == id).map(|(r, _)| *r).collect();
        return (!ranges.is_empty()).then_some(ranges);
    }
    PO_GROUPS.iter().find(|(name, _)| *name == id.0).map(|(_, ranges)| ranges.to_vec())
}

/// Which module registered a pass (log lines and ordering).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Source {
    Geometry,
    Lighting,
    Post,
    Test,
}

#[derive(Clone)]
pub struct Registered {
    pub source: Source,
    pub pass: Arc<dyn NativePass>,
}

#[derive(Default, Clone)]
pub struct PassRegistry {
    by_id: BTreeMap<PassId, Vec<Registered>>,
}

impl PassRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, source: Source, pass: Arc<dyn NativePass>) -> Result<()> {
        let id = pass.id();
        let Some(ranges) = id_ranges(id) else {
            bail!("native pass {:?} from {source:?}: id is not an S5 pass-list id (MV-01..MV-17, PO-01..PO-28)", id.0);
        };
        ensure!(
            ranges.contains(&pass.range()),
            "native pass {} from {source:?}: range {} is outside the group's ranges {ranges:?}",
            id.0,
            pass.range()
        );
        self.by_id.entry(id).or_default().push(Registered { source, pass });
        Ok(())
    }

    pub fn register_all(&mut self, source: Source, passes: Vec<Arc<dyn NativePass>>) -> Vec<anyhow::Error> {
        passes.into_iter().filter_map(|pass| self.register(source, pass).err()).collect()
    }

    /// Passes registered under `id`, in registration order.
    pub fn lookup(&self, id: PassId) -> &[Registered] {
        self.by_id.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = PassId> + '_ {
        self.by_id.keys().copied()
    }

    /// Main-view ids with a registered pass after `id` in S5 order (`MV-xx` sorts by group).
    pub fn has_main_view_after(&self, id: PassId) -> bool {
        self.by_id.keys().any(|key| key.0.starts_with("MV-") && key.0 > id.0)
    }

    /// The post chain in S5 order (`PO-01..PO-28`), for the post owner.
    pub fn post_passes(&self) -> Vec<Registered> {
        self.by_id
            .iter()
            .filter(|(id, _)| id.0.starts_with("PO-"))
            .flat_map(|(_, passes)| passes.iter().cloned())
            .collect()
    }
}

/// Fills the registry from the three pass modules (geometry, lighting, post). Registration
/// errors are returned for logging; the valid passes stay registered.
pub fn from_modules() -> (PassRegistry, Vec<anyhow::Error>) {
    let mut registry = PassRegistry::new();
    let mut errors = registry.register_all(Source::Geometry, crate::native_geometry::native_passes());
    errors.extend(registry.register_all(Source::Lighting, crate::native_lighting::native_passes()));
    errors.extend(registry.register_all(Source::Post, crate::native_post::native_passes()));
    (registry, errors)
}
