//! Build immutable, local-space triangle inputs for the mode-zero model list.
//! Visibility and geometry overrides select instances separately.
#[path = "rt_instances.rs"]
mod instances;
pub(in super::super) use instances::Primary;

use super::super::rt_blas::{Part, prepare};
use super::{Batch, PrimaryGeometry};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use sv_rt::{startup_rt_baked::Prepared, startup_rt_scene::GeometryKey};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Element {
    geometry: usize,
    source_index: u16,
    material: usize,
    effect: u32,
    opaque: bool,
    reversed: bool,
    vertex_generation: u64,
    vertex_revision: u64,
    index_generation: u64,
    alias_generation: u64,
    index_revision: u64,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Layout {
    model: usize,
    table: usize,
    elements: Vec<Element>,
}

pub(in super::super) struct Models {
    // The prepared material field indexes the layout table. Hit remaps
    // index its elements in compacted geometry order.
    layouts: BTreeMap<Layout, usize>,
    builds: Vec<Prepared>,
    // First selected draw of each model occurrence -> build ordinal.
    bindings: Vec<(usize, usize)>,
    pub(in super::super) culled: usize,
    pub(in super::super) reversed_rows: usize,
    pub(in super::super) rejected: Vec<String>,
}

// 063FF675 and 063FF6BB bypass 064005F9 for rejected placements.
// Only skip an occurrence if its placement selection actually completed.
fn needs_model(kind: u8, candidates: Option<usize>) -> Result<bool> {
    if matches!(kind, 6 | 27) {
        return Ok(candidates.context("missing RT placement group")? != 0);
    }
    Ok(true)
}

// 064060F0 emits flag 4 immediately after its source descriptor.
// Mounted callback 5-113 exchanges the first and last corners of 5-112.
fn descriptors(rows: &[PrimaryGeometry]) -> impl Iterator<Item = (&PrimaryGeometry, bool)> {
    rows.iter()
        .flat_map(|row| std::iter::once((row, false)).chain(row.second.then_some((row, true))))
}

fn descriptor_count(rows: &[PrimaryGeometry]) -> Result<usize> {
    let count = descriptors(rows).count();
    ensure!(
        count <= 0x3ff,
        "RT model descriptor count exceeds engine limit"
    );
    Ok(count)
}

/// Geometry identity across frames: a layout whose entire ordered source signature (model, table,
/// every element with its vertex/index generations and content revisions) is unchanged is the
/// same immutable geometry, so it keeps its `GeometryKey` and the registry reuses its BLAS
/// (live2z/live3a: a fresh generation per frame rebuilt ~180-270 BLAS every frame, 0 reused, and
/// kept ~100 MB per frame alive until idle eviction). Bounded; cleared when it reaches the cap.
/// Keyed with the build's layout-table index too: it is the prepared geometry's material field,
/// which the registry checks on reuse (live3b: "geometry revision reused with different metadata").
static PERSISTENT: std::sync::Mutex<BTreeMap<(Layout, u32), u64>> = std::sync::Mutex::new(BTreeMap::new());
const PERSISTENT_CAP: usize = 1 << 15;

fn persistent_generation(layout: &Layout, index: u32) -> Result<u64> {
    let mut map = PERSISTENT.lock().ok().context("RT layout identity poisoned")?;
    let key = (layout.clone(), index);
    if let Some(&known) = map.get(&key) {
        return Ok(known);
    }
    if map.len() >= PERSISTENT_CAP {
        map.clear();
    }
    let fresh = generation()?;
    map.insert(key, fresh);
    Ok(fresh)
}

fn generation() -> Result<u64> {
    // These are newly allocated immutable snapshots. Only share when the
    // entire ordered source signature agrees within this publication.
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .ok()
        .context("RT geometry generation exhausted")
}

impl Models {
    pub(in super::super) fn geometry(&self) -> Vec<sv_rt::startup_rt_scene::Geometry<'_>> {
        self.builds.iter().map(Prepared::geometry).collect()
    }

    pub(in super::super) fn level_bindings(&self, batch: &Batch) -> usize {
        self.bindings
            .iter()
            .filter(|(draw, _)| batch.draws[*draw].level_child.is_some())
            .count()
    }

    pub(in super::super) fn counts(&self) -> (usize, usize, usize, usize) {
        (
            self.builds.len(),
            self.bindings.len(),
            self.builds
                .iter()
                .map(|p| p.geometry().triangles.len())
                .sum(),
            self.rejected.len(),
        )
    }

    fn append(&mut self, batch: &Batch, rows: &[PrimaryGeometry]) -> Result<()> {
        let first = &batch.draws[rows[0].draw];
        let count = descriptor_count(rows)?;
        ensure!(first.base.is_some(), "unresolved model transform or pose");
        let mut layout = Layout {
            model: first.model.model,
            table: first.set.materials,
            elements: Vec::with_capacity(count),
        };
        let mut parts = Vec::with_capacity(count);
        for (row, reversed) in descriptors(rows) {
            let draw = &batch.draws[row.draw];
            let entry = &draw.model;
            let bank = batch
                .banks
                .get(&entry.geometry)
                .context("missing RT raster bank")?;
            let &(effect, _) = batch
                .materials
                .get(&entry.material)
                .context("missing RT material")?;
            layout.elements.push(Element {
                geometry: entry.geometry,
                source_index: entry.index,
                material: entry.material,
                effect,
                opaque: row.opaque,
                reversed,
                vertex_generation: bank.vertices.generation,
                vertex_revision: bank.vertex_revision,
                index_generation: bank.indices.root_generation,
                alias_generation: bank.indices.alias_generation,
                index_revision: bank.indices.content_revision,
            });
            parts.push(Part {
                positions: &bank.positions,
                triangles: &bank.triangles,
                opaque: row.opaque,
                reversed,
            });
        }
        let index = if let Some(&index) = self.layouts.get(&layout) {
            index
        } else {
            let index = self.builds.len();
            let key = GeometryKey {
                object: layout.model as u64,
                generation: persistent_generation(&layout, u32::try_from(index)?)?,
            };
            // Each immutable allocation has a single content revision.
            let prepared = prepare(key, key.generation, u32::try_from(index)?, &parts)?;
            self.builds.push(prepared);
            self.layouts.insert(layout, index);
            self.reversed_rows += count - rows.len();
            index
        };
        self.bindings.push((rows[0].draw, index));
        Ok(())
    }
}

impl Batch {
    pub(in super::super) fn prepare_models(&self) -> Models {
        let mut models = Models {
            layouts: BTreeMap::new(),
            builds: Vec::new(),
            bindings: Vec::new(),
            culled: 0,
            reversed_rows: 0,
            rejected: Vec::new(),
        };
        let identity = |row: &PrimaryGeometry| {
            let draw = &self.draws[row.draw];
            (
                draw.instance.ordinal,
                draw.level_child,
                draw.set.set,
                draw.model.ordinal,
            )
        };
        for rows in self.primary.chunk_by(|a, b| identity(a) == identity(b)) {
            let first = &self.draws[rows[0].draw];
            let item = &first.instance;
            let candidates = self
                .placements
                .get(&item.ordinal)
                .map(|g| g.distance_layers.len());
            let result = match needs_model(item.kind, candidates) {
                Ok(false) => {
                    models.culled += 1;
                    continue;
                }
                Ok(true) => models.append(self, rows),
                Err(e) => Err(e.context(format!("queue ordinal {}", item.ordinal))),
            };
            if let Err(e) = result {
                models
                    .rejected
                    .push(format!("model {:#x}: {e:#}", first.model.model));
            }
        }
        models
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_descriptors_preserve_source_order_and_count_toward_limit() -> Result<()> {
        let row = |draw, second| PrimaryGeometry {
            draw,
            second,
            opaque: draw == 4,
        };
        let rows = [row(4, true), row(7, false), row(9, true)];
        assert_eq!(
            descriptors(&rows)
                .map(|(r, rev)| (r.draw, r.opaque, rev))
                .collect::<Vec<_>>(),
            [
                (4, true, false),
                (4, true, true),
                (7, false, false),
                (9, false, false),
                (9, false, true)
            ]
        );
        let mut limit: Vec<_> = (0..512).map(|i| row(i, i != 511)).collect();
        assert_eq!(descriptor_count(&limit)?, 0x3ff);
        limit[511].second = true;
        assert!(descriptor_count(&limit).is_err());
        Ok(())
    }

    #[test]
    fn placement_culling_distinguishes_empty_from_missing() -> Result<()> {
        for kind in [6, 27] {
            assert!(needs_model(kind, None).is_err());
            assert!(!needs_model(kind, Some(0))?);
            assert!(needs_model(kind, Some(1))?);
        }
        assert!(needs_model(26, None)?);
        assert!(needs_model(26, Some(0))?);
        Ok(())
    }
}
