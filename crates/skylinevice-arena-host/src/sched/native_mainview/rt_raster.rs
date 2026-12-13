//! Geometry inputs to 064060F0. Resolve the engine objects while the
//! original geometry and material association is available.
use super::{rt_mesh, rt_model, rt_parts::DrawSet};
use crate::native_geometry::{mesh_draw, title_mem::TitleMemory};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use sv_prim::{startup_prim_misc::InitializedView, startup_prim_rawview::RootBacking};

pub(crate) struct RasterBank {
    pub(crate) vertices: RootBacking,
    pub(crate) indices: InitializedView,
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) serialized_order: bool,
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) vertex_revision: u64,
    pub(crate) stride: u16,
    pub(crate) position_format: u8,
    pub(crate) position_stride: u8,
}

fn field(base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing raster owner at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("RT raster field overflow")?;
    address.checked_add(7).context("RT raster end overflow")?;
    Ok(address)
}

fn decode_positions(
    page: &[u8],
    format: u8,
    stride: u8,
    declared_count: u32,
) -> Result<Vec<[f32; 3]>> {
    let word = |at: usize| -> Result<u32> {
        Ok(u32::from_le_bytes(
            page.get(at..at + 4)
                .context("truncated position declaration")?
                .try_into()?,
        ))
    };
    let header = word(0)?;
    let start = ((header >> 8) * 2) as usize;
    let positions = match (format, stride) {
        (16, 8) => sv_rt::startup_rt_baked::decode_quant24_page(page)
            .with_context(|| format!("quantized header {header:#x}"))?,
        (6, 12) => {
            ensure!(
                start >= 0x60 && start % 4 == 0,
                "float position header {header:#x}"
            );
            let end = start
                .checked_add(
                    12usize
                        .checked_mul(declared_count as usize)
                        .context("position count overflow")?,
                )
                .context("position extent overflow")?;
            for i in (4..0x60).step_by(4) {
                let next = ((word(i)? >> 8) * 2) as usize;
                ensure!(
                    next <= start || next >= end,
                    "float position stream overlaps next field"
                );
            }
            let bytes = page
                .get(start..end)
                .context("float position data truncated")?;
            bytes
                .chunks_exact(12)
                .map(|p| {
                    let v = std::array::from_fn(|i| {
                        f32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap())
                    });
                    ensure!(v.iter().all(|n| n.is_finite()), "nonfinite float position");
                    Ok(v)
                })
                .collect::<Result<Vec<[f32; 3]>>>()?
        }
        _ => anyhow::bail!("unsupported position {format}/{stride}"),
    };
    ensure!(
        declared_count != 0 && positions.len() == declared_count as usize,
        "position count mismatch (page {} declaration {declared_count})",
        positions.len()
    );
    Ok(positions)
}

fn acquire(m: &dyn TitleMemory, image: usize, geometry: usize) -> Result<RasterBank> {
    let vb = m.u64_at(field(geometry, 8)?)? as usize;
    let vertex_count = m.u32_at(field(vb, 8)?)?;
    let stride = m.u16_at(field(vb, 12)?)? & 0xfff;
    let vertices = sv_prim::startup_prim_rawview::resolve_root(image, vb)?
        .context("unpublished raster vertex root")?;
    let bytes = u64::from(vertex_count) * u64::from(stride);
    ensure!(
        bytes != 0 && bytes <= vertices.size && vertices.base.checked_add(bytes).is_some(),
        "RT vertex extent {bytes} exceeds backing {}",
        vertices.size
    );
    let declaration = m.u64_at(field(vb, 64)?)? as usize;
    let position_format = m.u8_at(field(declaration, 260)?)?;
    let position_stride = m.u8_at(field(declaration, 208)?)?;
    let declared_count = m.u32_at(field(declaration, 312)?)? >> 10;

    let wrapper = m.u64_at(field(geometry, 0x40)?)? as usize;
    ensure!(wrapper != 0, "ordinary index buffer");
    let root = m.u64_at(field(wrapper, 0)?)? as usize;
    let aux = mesh_draw::meshlet_buffer_object(m, geometry)?;
    let indices = sv_prim::startup_rawview_pool::with_owner(image, |owner| {
        owner.lease_initialized_view(root, aux)
    })?
    .context("missing meshlet placement pool")?;
    // The raster meshlet bank is a read-only shader input. Its upload was
    // initialized by the placement owner. Holding the allocation Arc prevents
    // in-place host refresh and mapped rotating roots are excluded above.
    let bytes = unsafe {
        indices
            .buffer
            .copy_upload(indices.plan.byte_offset, indices.plan.byte_len)?
    };
    let span = u64::from(vertex_count) * u64::from(stride);
    let source = match sv_prim::startup_rawview_pool::with_owner(image, |owner| {
        owner.initialized_root(vb, span)
    })?
    .flatten()
    {
        Some(view) => view,
        None => sv_prim::startup_prim_misc::initialized_upload(image, vb, span)?
            .context("vertex upload unavailable")?,
    };
    ensure!(
        source.buffer.handle() == vertices.buffer && vertices.base == 0,
        "vertex upload generation changed"
    );
    // Same immutable host placement as the raster vertex fetch. Never read a
    // deformed device output or treat a four-byte bank word as one vertex.
    let page = unsafe { source.buffer.copy_upload(0, span)? };
    let positions = decode_positions(&page, position_format, position_stride, declared_count)?;
    let triangles = rt_mesh::expand(&bytes, u32::try_from(positions.len())?)?;
    // The RT path preserves serialized primitive order. Verify the same
    // triangles against the live raster bank, including duplicate corners.
    let mode = u32::from_le_bytes(bytes[..4].try_into().unwrap()) & 0xfffe_0000;
    let serialized = if mode & 0xc000_0000 == 0xc000_0000 {
        rt_mesh::serialized_live(&bytes, u32::try_from(positions.len())?, &triangles)
    } else {
        sv_rt::startup_rt_baked::decode_meshlet_page(&bytes, positions.len())
            .map_err(anyhow::Error::from)
    }
    .with_context(|| format!("RT mesh mode {mode:#x}"))?;
    let serialized_order = serialized == triangles;
    if !serialized_order {
        let mut raster = triangles;
        let mut ordered = serialized.clone();
        raster.sort_unstable();
        ordered.sort_unstable();
        ensure!(raster == ordered, "serialized and raster triangles differ");
    }
    Ok(RasterBank {
        vertices,
        indices,
        triangles: serialized,
        serialized_order,
        positions,
        vertex_revision: source.content_revision,
        stride,
        position_format,
        position_stride,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InstanceSource {
    kind: u8,
    // ELF targets, never invoked from the host.
    bounds: usize,
    transform: usize,
    primary_pose: usize,
    fallback_pose: usize,
}

impl InstanceSource {
    fn read(m: &dyn TitleMemory, item: &super::rt_queue::Item) -> Result<Self> {
        let vt = m.u64_at(field(item.object, 0)?)? as usize;
        let method = |offset| -> Result<usize> {
            let ptr = m.u64_at(field(vt, offset)?)? as usize;
            ptr.checked_sub(m.global(0))
                .context("RT method outside title")
        };
        Ok(Self {
            kind: item.kind,
            bounds: method(168)?,
            transform: method(184)?,
            primary_pose: method(256)?,
            fallback_pose: method(264)?,
        })
    }
}

#[path = "rt_model_build.rs"]
mod build;
pub(super) use build::{Models, Primary};

struct PrimaryGeometry {
    draw: usize,
    opaque: bool,
    second: bool,
}

struct Draw {
    base: Option<[[f32; 4]; 3]>,
    level_child: Option<(u32, u32)>,
    instance: super::rt_queue::Item,
    set: DrawSet,
    model: rt_model::Candidate,
}

#[derive(Default)]
pub(super) struct Batch {
    banks: BTreeMap<usize, RasterBank>,
    failed: BTreeSet<usize>,
    draws: Vec<Draw>,
    primary: Vec<PrimaryGeometry>,
    // Queue ordinal preserves repeated objects without duplicating placements
    // for every geometry in each model.
    placements: BTreeMap<u32, super::rt_placements::Group>,
    sources: BTreeMap<InstanceSource, usize>,
    materials: BTreeMap<usize, (u32, u32)>,
    errors: BTreeMap<String, usize>,
}

impl Batch {
    pub(super) fn collect(
        &mut self,
        m: &super::rt_frame::Checked,
        image: usize,
        scene: usize,
        item: &super::rt_queue::Item,
        set: &DrawSet,
    ) -> Result<()> {
        self.collect_source(m, image, scene, item, set, None)
    }

    pub(super) fn collect_source(
        &mut self,
        m: &super::rt_frame::Checked,
        image: usize,
        scene: usize,
        item: &super::rt_queue::Item,
        set: &DrawSet,
        child: Option<&super::rt_level::Candidate>,
    ) -> Result<()> {
        let masks = super::rt_mask::Masks::read(m, scene)?;
        let force_nonopaque = m.u8_at(field(item.object, 298)?)? & 0x20 != 0;
        let proxy = InstanceSource::read(m, item)
            .and_then(|source| {
                *self.sources.entry(source).or_default() += 1;
                ensure!(
                    source.transform == 0x028A9980,
                    "unsupported proxy transform"
                );
                let base = match child {
                    Some(c)
                        if c.selected == Some((0, 0))
                            && m.u8_at(field(c.child, 0x29c)?)? & 1 != 0 =>
                    {
                        super::rt_transform::level_override(m, c.child)?
                    }
                    _ => super::rt_transform::base_rows(m, item.object, item.kind)?,
                };
                Ok((source, base))
            })
            .map_err(|e| *self.errors.entry(format!("instance {e:#}")).or_default() += 1)
            .ok();
        if matches!(item.kind, 6 | 27) {
            match super::rt_placements::group(m, scene, item, set.level) {
                Ok(list) => {
                    self.placements.insert(item.ordinal, list);
                }
                Err(e) => *self.errors.entry(format!("placement {e:#}")).or_default() += 1,
            }
        }
        let mut pose_rows = BTreeMap::new();
        for entry in rt_model::candidates(m, scene, set)? {
            let base = *pose_rows.entry(entry.bone).or_insert_with(|| {
                let (source, base) = proxy?;
                // 0640AF06 passes the selected child matrix directly.
                if child.is_some() {
                    return Some(base);
                }
                super::rt_pose::model_rows(
                    m,
                    item.object,
                    item.kind,
                    source.primary_pose,
                    source.fallback_pose,
                    entry.bone,
                    base,
                )
                .map_err(|e| *self.errors.entry(format!("model pose {e:#}")).or_default() += 1)
                .ok()
            });
            let g = entry.geometry;
            if !self.failed.contains(&g) && !self.banks.contains_key(&g) {
                match acquire(m, image, g) {
                    Ok(bank) => {
                        self.banks.insert(g, bank);
                    }
                    Err(e) => {
                        self.failed.insert(g);
                        *self.errors.entry(format!("{e:#}")).or_default() += 1;
                    }
                }
            }
            if !self.materials.contains_key(&entry.material) {
                let read = || -> Result<(u32, u32)> {
                    let effect = m.u64_at(field(entry.material, 0)?)? as usize;
                    // The native publisher owns +C98. It never issues guest +D14
                    // indices, so read the same mounted table through its lease.
                    let (name, ready) =
                        crate::startup_output::startup_row180_passtables::owned_effect_readiness(
                            image, effect,
                        )
                        .context("unregistered RT effect")?;
                    let db = ready.catalog();
                    let e = db.effect(name).context("missing mounted RT effect")?;
                    let key = crate::startup_effect_db::name_hash(&db.bytes()[e.name.clone()]);
                    ensure!(
                        !e.family_indices[0].is_empty() || matches!(key, 0xeefa3297 | 0xc0cd1376),
                        "ineligible RT effect {name}"
                    );
                    let flags =
                        super::rt_material::geometry_flags(key, &db.bytes()[e.parameters.clone()])?;
                    Ok((key, flags))
                };
                match read() {
                    Ok(value) => {
                        self.materials.insert(entry.material, value);
                    }
                    Err(e) => *self.errors.entry(format!("material {e:#}")).or_default() += 1,
                }
            }
            // 06407155..71F2. Keep the primary set in model order. The
            // other modes also have overrides and must be built separately.
            if child.is_some() || masks.primary_enabled() {
                let word = m.u32_at(field(entry.material, 0x3c)?)?;
                if let Some(selected) = masks.select(word).filter(|s| s.mode == 0) {
                    if let Some((_, flags)) = self.materials.get(&entry.material) {
                        let second = flags & 0x800 != 0 && m.u64_at(field(g, 0x40)?)? != 0;
                        self.primary.push(PrimaryGeometry {
                            draw: self.draws.len(),
                            opaque: selected.primary_only && !force_nonopaque,
                            second,
                        });
                    }
                }
            }
            self.draws.push(Draw {
                base,
                level_child: child.map(|c| (c.group_ordinal, c.child_ordinal)),
                instance: *item,
                set: *set,
                model: entry,
            });
        }
        Ok(())
    }

    pub(super) fn describe(&self) -> String {
        let mut layouts = BTreeMap::new();
        let mut triangles = 0usize;
        let mut points = 0usize;
        for b in self.banks.values() {
            *layouts
                .entry((b.position_format, b.position_stride, b.stride))
                .or_insert(0usize) += 1;
            triangles += b.triangles.len();
            points += b.positions.len();
        }
        let mut classes = BTreeMap::new();
        for draw in &self.draws {
            if let Some((_, flags)) = self.materials.get(&draw.model.material) {
                *classes.entry(flags & 0xc1c).or_insert(0usize) += 1;
            }
        }
        let mut primary = BTreeMap::new();
        for row in &self.primary {
            let draw = &self.draws[row.draw];
            *primary
                .entry((draw.instance.kind, row.opaque, row.second))
                .or_insert(0usize) += 1;
        }
        let placements = self
            .placements
            .values()
            .map(|g| g.placements.len())
            .sum::<usize>();
        let placed_primary = self
            .primary
            .iter()
            .filter_map(|row| {
                let item = &self.draws[row.draw].instance;
                self.placements
                    .get(&item.ordinal)
                    .map(|g| g.placements.len())
            })
            .sum::<usize>();
        let tagged = self
            .placements
            .values()
            .filter(|g| g.routes.tagged())
            .count();
        let expanded = self
            .placements
            .values()
            .map(|g| g.routes.expanded.len())
            .sum::<usize>();
        let mut layer_counts = BTreeMap::new();
        let mut radial = BTreeMap::new();
        let mut masks = BTreeMap::new();
        for group in self.placements.values() {
            for selected in &group.distance_layers {
                *radial.entry(selected.layers).or_insert(0usize) += 1;
                *masks
                    .entry((selected.mask, selected.transition))
                    .or_insert(0usize) += 1;
            }
            *layer_counts.entry(group.layers).or_insert(0usize) += group.placements.len();
        }
        let reordered = self.banks.values().filter(|b| !b.serialized_order).count();
        let mut errors: Vec<_> = self.errors.iter().collect();
        errors.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        errors.truncate(4);
        format!(
            "candidates={} level_rows={} bases={} unique={} vertices={points} triangles={triangles} layouts={layouts:?} reordered={reordered} failed={} reasons={errors:?} placements={placements} tagged={tagged} expanded_pending={expanded} placed_primary={placed_primary} layers={layer_counts:x?} distance_size={radial:x?} masks={masks:x?} primary={primary:?} classes={classes:x?} methods={:x?}",
            self.draws.len(),
            self.draws
                .iter()
                .filter(|d| d.level_child.is_some())
                .count(),
            self.draws.iter().filter(|d| d.base.is_some()).count(),
            self.banks.len(),
            self.failed.len(),
            &self.sources
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quantized_pages_verify_the_real_position_count() -> Result<()> {
        let mut bytes = vec![0; 0x88];
        for (off, value) in [(0, 0x4042u32), (8, 0x4427), (0x6c, 1)] {
            bytes[off..off + 4].copy_from_slice(&value.to_le_bytes());
        }
        for i in 0..3 {
            bytes[0x70 + 4 * i..0x74 + 4 * i].copy_from_slice(&1f32.to_le_bytes());
        }
        bytes[0x80..].copy_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0]);
        assert_eq!(
            decode_positions(&bytes, 16, 8, 1)?,
            [[0xbc9a12 as f32, 0xf0de as f32, 0x785634 as f32]]
        );
        assert!(decode_positions(&bytes, 16, 8, 2).is_err());
        assert!(decode_positions(&bytes, 16, 4, 1).is_err());
        Ok(())
    }

    #[test]
    fn float_positions_are_bounded_by_the_next_stream() -> Result<()> {
        let mut bytes = vec![0; 0x78];
        bytes[..4].copy_from_slice(&0x3006u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&0x3627u32.to_le_bytes());
        for (i, n) in [1.0f32, -4.5, 6.0].into_iter().enumerate() {
            bytes[0x60 + 4 * i..0x64 + 4 * i].copy_from_slice(&n.to_le_bytes());
        }
        assert_eq!(decode_positions(&bytes, 6, 12, 1)?, [[1.0, -4.5, 6.0]]);
        assert!(decode_positions(&bytes, 6, 12, 2).is_err());
        bytes[0x60..0x64].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode_positions(&bytes, 6, 12, 1).is_err());
        Ok(())
    }
}
