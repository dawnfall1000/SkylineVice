//! Build immutable, local-space triangle inputs for the mode-zero model list.
//! Visibility and geometry overrides select instances separately.
use super::super::rt_blas::{Part, prepare};
use super::{Batch, PrimaryGeometry};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use sv_rt::{startup_rt_baked::Prepared, startup_rt_scene::GeometryKey};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Element {
    geometry: usize,
    source_index: u16,
    material: usize,
    effect: u32,
    opaque: bool,
    vertex_generation: u64,
    vertex_revision: u64,
    index_generation: u64,
    alias_generation: u64,
    index_revision: u64,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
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
    pub(in super::super) rejected: Vec<String>,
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
        ensure!(
            rows.len() <= 0x3ff,
            "RT model descriptor count exceeds engine limit"
        );
        ensure!(first.base.is_some(), "unresolved model transform or pose");
        let mut layout = Layout {
            model: first.model.model,
            table: first.set.materials,
            elements: Vec::with_capacity(rows.len()),
        };
        let mut parts = Vec::with_capacity(rows.len());
        for row in rows {
            let draw = &batch.draws[row.draw];
            let entry = &draw.model;
            // Descriptor flag 4 on the second row has distinct semantics.
            // Never duplicate the first triangles or silently drop that row.
            ensure!(
                !row.second,
                "secondary meshlet geometry requires flag 4 conversion"
            );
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
            });
        }
        let index = if let Some(&index) = self.layouts.get(&layout) {
            index
        } else {
            let index = self.builds.len();
            let key = GeometryKey {
                object: layout.model as u64,
                generation: generation()?,
            };
            // Each immutable allocation has a single content revision.
            let prepared = prepare(key, key.generation, u32::try_from(index)?, &parts)?;
            self.builds.push(prepared);
            self.layouts.insert(layout, index);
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
            rejected: Vec::new(),
        };
        let identity = |row: &PrimaryGeometry| {
            let draw = &self.draws[row.draw];
            (draw.instance.ordinal, draw.set.set, draw.model.ordinal)
        };
        for rows in self.primary.chunk_by(|a, b| identity(a) == identity(b)) {
            if let Err(e) = models.append(self, rows) {
                models.rejected.push(format!(
                    "model {:#x}: {e:#}",
                    self.draws[rows[0].draw].model.model
                ));
            }
        }
        models
    }
}
