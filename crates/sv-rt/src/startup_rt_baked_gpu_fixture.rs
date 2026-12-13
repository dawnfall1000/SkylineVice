//! Offscreen GPU oracle for the production conversion seam and Registry.
//! Authored planar geometry: sampled PSR_BVHL reference encoding only, NOT a
//! claim to have decoded title hierarchy nodes or a representative gameplay scene.
use super::{Rig, instance};
use crate::startup_rt_baked::{self as baked, PrimitiveMap, tests as data};
use crate::startup_rt_build_seam::{Input, Row, Winding};
use crate::startup_rt_bvh8::Hit;
use crate::startup_rt_debug_trace::{Camera, HEIGHT, WIDTH};
use crate::startup_rt_source_remap::SourceHit;
use crate::startup_rt_scene::{Geometry, GeometryKey, Mutability, SceneInstance};
use anyhow::{Context, Result, ensure};

/// Instance-row material (the BLAS rows carry 11, so a wrong table shows).
const MATERIAL: u32 = 19;

// Analytic plane oracle is independent of the converter's output triangles.
// Local quad spans x=[-.5,.5],z=[-.5,.5]; local scale x=1.5 and y+1;
// slot adds y+1; instance adds x+.4,y+1. Therefore world plane y=3.
fn oracle(
    camera: &Camera,
    hits: &[Hit],
    sources: &[SourceHit],
    baked: bool,
) -> Result<(usize, usize)> {
    ensure!(
        hits.len() == sources.len(),
        "source hit count {} != raw hit count {}",
        sources.len(),
        hits.len()
    );
    // Every slot, not only the sampled pixels: the remap is a pure function of the raw hit,
    // so a surface slot is remapped (never unresolved) and anything else is not a surface.
    for (slot, (hit, source)) in hits.iter().zip(sources).enumerate() {
        let surface = matches!(hit.status, Hit::FRONT_FACE | Hit::BACK_FACE);
        ensure!(
            source.status == hit.status
                && source.validity
                    == if surface {
                        SourceHit::REMAPPED
                    } else {
                        SourceHit::NOT_SURFACE
                    },
            "slot {slot}: source validity {} for raw {hit:?} / {source:?}",
            source.validity
        );
    }
    let (mut checked_hit, mut checked_miss) = (0, 0);
    for y in (0..HEIGHT).step_by(3) {
        for x in (0..WIDTH).step_by(3) {
            let nx = (x as f32 + 0.5) / WIDTH as f32 * 2. - 1.;
            let ny = (y as f32 + 0.5) / HEIGHT as f32 * 2. - 1.;
            let direction: [f32; 3] = std::array::from_fn(|i| {
                camera.forward[i] + camera.right[i] * nx - camera.up[i] * ny
            });
            let length = direction.iter().map(|d| d * d).sum::<f32>().sqrt();
            let direction = direction.map(|d| d / length);
            let t = (3. - camera.origin[1]) / direction[1];
            let wx = camera.origin[0] + direction[0] * t - 0.4;
            let wz = camera.origin[2] + direction[2] * t;
            let u = wx / 1.5 + 0.5;
            let v = wz + 0.5;
            // Avoid floating-point ambiguity on quad boundaries and diagonal.
            if [u, 1. - u, v, 1. - v, u - v]
                .iter()
                .any(|e| e.abs() < 0.003)
            {
                continue;
            }
            let hit = &hits[(y * WIDTH + x) as usize];
            if u > 0. && u < 1. && v > 0. && v < 1. && t >= camera.tmin && t <= camera.tmax {
                checked_hit += 1;
                ensure!(
                    matches!(hit.status, Hit::FRONT_FACE | Hit::BACK_FACE),
                    "expected surface at ({x},{y}), got {hit:?}"
                );
                ensure!(
                    (hit.t - t).abs() < 0.002,
                    "wrong intersection t at ({x},{y}): {} != {t}",
                    hit.t
                );
                ensure!(
                    hit.ids[0] == 0 && hit.ids[1] == 23,
                    "instance identity at ({x},{y}): {:?}",
                    hit.ids
                );
                // Source identity after the GPU remap consumer (instance row: custom 23,
                // material 19; geometry/segment tables via TraceScene). Baked: the
                // nonopaque segment holds source p2, the opaque one source p0 (p1 is the
                // degenerate triangle); both source geometry 0 (provenance). The
                // material is the INSTANCE row's (19), not the BLAS's (11).
                // Reconstructed: identity remap, source p0 / p1, nonopaque raster.
                let source = &sources[(y * WIDTH + x) as usize];
                let expected_source = match (baked, v < u) {
                    (true, true) => [23, MATERIAL, 0, 2, 0],
                    (true, false) => [23, MATERIAL, 0, 0, 1],
                    (false, true) => [23, MATERIAL, 0, 0, 0],
                    (false, false) => [23, MATERIAL, 0, 1, 0],
                };
                ensure!(
                    [
                        source.custom,
                        source.material,
                        source.source_geometry,
                        source.source_primitive,
                        source.opaque
                    ] == expected_source,
                    "wrong source id at ({x},{y}): {source:?} expected \
                     [custom, material, geometry, primitive, opaque] {expected_source:?}"
                );
                // The native registry partitions baked triangles by opacity:
                // source p2 (IB0) -> nonopaque segment0; p0 (IB1) -> opaque segment1.
                let expected = if baked {
                    if v < u { [0, 0] } else { [1, 0] }
                } else {
                    [0, if v < u { 0 } else { 1 }]
                };
                ensure!(
                    hit.ids[2..4] == expected,
                    "wrong primitive segment at ({x},{y}): {:?} expected {expected:?}",
                    hit.ids
                );
            } else {
                checked_miss += 1;
                ensure!(
                    hit.status == Hit::MISS,
                    "expected miss at ({x},{y}), got {hit:?}"
                );
                let source = &sources[(y * WIDTH + x) as usize];
                ensure!(
                    source.validity == SourceHit::NOT_SURFACE
                        && source.source_primitive == SourceHit::NONE,
                    "miss at ({x},{y}) carries a source id: {source:?}"
                );
            }
        }
    }
    ensure!(
        checked_hit > 80 && checked_miss > 1000,
        "oracle insufficient coverage: {checked_hit} hits, {checked_miss} misses"
    );
    Ok((checked_hit, checked_miss))
}

/// The 416-byte two-geometry blob of `explicit_geometry_permutation_preserves_baked_source_ordinals`.
fn multi_packed() -> Vec<u8> {
    let mut packed = vec![0u8; 416];
    packed[..8].copy_from_slice(b"PSR_BVHL");
    let mut put = |at: usize, value: u32| packed[at..at + 4].copy_from_slice(&value.to_le_bytes());
    for (at, value) in [
        (0x10, 416),
        (0x18, 0x22022068),
        (0x28, 416),
        (0x58, 6),
        (0x60, 52),
        (0x68, 2),
        (0x6c, 2),
        (0x7c, 4),
        (0x8c, 48),
        (256, 0),
        (260, 1),
        (264, 2),
        (320, 4),
        (324, 1),
        (328, 2),
        (384, 0),
        (388, 1),
        (392, 2),
        (396, 0),
        (400, 6),
        (404, 1),
        (408, 2),
        (412, 0),
    ] {
        put(at, value);
    }
    packed
}

/// Per source geometry, the number of checked surface hits; every sampled pixel's source ids
/// come from the converted triangle that contains the hit point (instance offset 0.4, 1, 0).
fn multi_oracle(
    camera: &Camera,
    hits: &[Hit],
    sources: &[SourceHit],
    geometry: &Geometry<'_>,
) -> Result<[usize; 2]> {
    let provenance = geometry.baked.context("converted geometry carries no provenance")?;
    let mut per_geometry = [0usize; 2];
    let mut misses = 0;
    for (slot, (hit, source)) in hits.iter().zip(sources).enumerate() {
        let surface = matches!(hit.status, Hit::FRONT_FACE | Hit::BACK_FACE);
        ensure!(
            source.status == hit.status
                && source.validity == if surface { SourceHit::REMAPPED } else { SourceHit::NOT_SURFACE },
            "slot {slot}: source validity {} for raw {hit:?}",
            source.validity
        );
    }
    for y in (0..HEIGHT).step_by(3) {
        for x in (0..WIDTH).step_by(3) {
            let nx = (x as f32 + 0.5) / WIDTH as f32 * 2. - 1.;
            let ny = (y as f32 + 0.5) / HEIGHT as f32 * 2. - 1.;
            let direction: [f32; 3] = std::array::from_fn(|i| {
                camera.forward[i] + camera.right[i] * nx - camera.up[i] * ny
            });
            let length = direction.iter().map(|d| d * d).sum::<f32>().sqrt();
            let direction = direction.map(|d| d / length);
            let t = (3. - camera.origin[1]) / direction[1];
            let point = [
                camera.origin[0] + direction[0] * t - 0.4,
                camera.origin[2] + direction[2] * t,
            ];
            let mut inside = None;
            let mut ambiguous = false;
            for (tri, corners) in geometry.triangles.iter().enumerate() {
                if corners[0] == corners[1] || corners[1] == corners[2] || corners[0] == corners[2] {
                    continue;
                }
                let p = corners.map(|c| geometry.positions[c as usize]);
                let edge = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (point[1] - a[2]) - (b[2] - a[2]) * (point[0] - a[0]);
                let area = edge(p[0], p[1]) + edge(p[1], p[2]) + edge(p[2], p[0]);
                let weights = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])].map(|w| w / area);
                if weights.iter().all(|w| *w > 0.01) {
                    inside = Some(tri);
                } else if weights.iter().all(|w| *w > -0.01) {
                    ambiguous = true;
                }
            }
            let hit = &hits[(y * WIDTH + x) as usize];
            let source = &sources[(y * WIDTH + x) as usize];
            match (inside, ambiguous) {
                (_, true) => {}
                (Some(tri), false) if t >= camera.tmin && t <= camera.tmax => {
                    ensure!(
                        matches!(hit.status, Hit::FRONT_FACE | Hit::BACK_FACE) && (hit.t - t).abs() < 0.002,
                        "multi: expected surface at ({x},{y}) t {t}, got {hit:?}"
                    );
                    let expected = [
                        23,
                        MATERIAL,
                        provenance.source_geometries[tri],
                        provenance.source_primitives[tri],
                        u32::from(provenance.opaque[tri]),
                    ];
                    ensure!(
                        [source.custom, source.material, source.source_geometry, source.source_primitive, source.opaque]
                            == expected,
                        "multi: wrong source id at ({x},{y}): {source:?} expected {expected:?}"
                    );
                    per_geometry[(provenance.source_geometries[tri] as usize).min(1)] += 1;
                }
                (None, false) => {
                    misses += 1;
                    ensure!(hit.status == Hit::MISS, "multi: expected miss at ({x},{y}), got {hit:?}");
                    ensure!(source.validity == SourceHit::NOT_SURFACE, "multi: miss with source id {source:?}");
                }
                _ => {}
            }
        }
    }
    ensure!(misses > 500, "multi oracle saw {misses} misses");
    Ok(per_geometry)
}

/// The fixture's device, upload, AS, barriers, kernel and leases are the existing
/// production owners. `Rig::run` waits for the capture fence before readback.
pub(super) unsafe fn run(rig: &mut Rig) -> Result<()> {
    unsafe {
        let packed = data::packed_quad();
        let (vertices, indices) = data::quad_bytes();
        let mut rasters = [data::raster(&vertices, &indices)];
        let maps = [PrimitiveMap {
            raster_geometry: 0,
            index_triples: &data::MAP,
        }];
        let converted = baked::prepare_bvh4(&data::row(&rasters, &packed), &maps)?;
        let placement = || {
            let mut placed: SceneInstance = instance(data::KEY, [0.4, 1., 0.], 23);
            placed.material = MATERIAL;
            placed
        };
        let out = rig.run(&[converted.geometry()], &[placement()], true, false)?;
        ensure!(
            out.stats.blas_built == 1 && out.deferred.geometries.is_empty(),
            "converted BLAS was not built"
        );
        let hits = rig.trace.read_hits()?;
        let sources = rig.trace.read_source_hits()?;
        let checked = oracle(&rig.camera, &hits, &sources, true)?;
        println!(
            "baked oracle: checked {} hits, {} misses, per-pixel source geometry/primitive/opacity/custom/material from the GPU remap; authored PSR reference fixture",
            checked.0, checked.1
        );

        // Budget pressure must retain the OLD BLAS's complete source/opacity table, even
        // when a new revision changes primitive count, material and mapping. The blocker
        // holds distinct reconstructed metadata (two nonopaque identity-mapped primitives,
        // material 31), so a table pointer that lands on it is visible in the source ids.
        let blocker_key = GeometryKey {
            object: data::KEY.object + 1,
            ..data::KEY
        };
        let mut blocker_raster = rasters;
        blocker_raster[0].primitive_count = 2;
        blocker_raster[0].opaque = false;
        let blocker = baked::reconstruct(&Row {
            key: blocker_key, revision: 3, material: 31, raster: &blocker_raster,
            input: Input::Reconstructed { mutability: Mutability::Static, slot_transform: data::SLOT },
        })?;
        let mut changed_raster = rasters;
        changed_raster[0].primitive_count = 2;
        let changed = baked::reconstruct(&Row {
            key: data::KEY, revision: 4, material: 77, raster: &changed_raster,
            input: Input::Reconstructed { mutability: Mutability::Static, slot_transform: data::SLOT },
        })?;
        rig.require_all = false;
        rig.registry.set_work_budget(1, 64 << 20)?;
        let deferred = rig.run(&[blocker.geometry(), changed.geometry()], &[placement()], true, false)?;
        ensure!(deferred.deferred.geometries == [data::KEY], "changed BLAS was not deferred");
        ensure!(
            deferred.stats.blas_built == 1,
            "the blocker BLAS was not the one build of the frame"
        );
        oracle(&rig.camera, &rig.trace.read_hits()?, &rig.trace.read_source_hits()?, true)?;
        rig.registry.evict(blocker_key);
        rig.require_all = rig.split;
        rig.registry.set_work_budget(14, 64 << 20)?;

        // Same geometry, reverse independently recovered winding. Facing must
        // change without changing coverage, t, source IDs or opacity segments.
        rasters[0].winding = Winding::SwapFirstAndLast;
        let mut input = data::row(&rasters, &packed);
        input.revision = 5;
        let flipped = baked::prepare_bvh4(&input, &maps)?;
        rig.run(&[flipped.geometry()], &[placement()], true, false)?;
        let reverse = rig.trace.read_hits()?;
        let reverse_sources = rig.trace.read_source_hits()?;
        oracle(&rig.camera, &reverse, &reverse_sources, true)?;
        ensure!(
            sources.iter().zip(&reverse_sources).all(|(a, b)| SourceHit {
                status: 0,
                ..*a
            } == SourceHit {
                status: 0,
                ..*b
            }),
            "winding changed the source ids (they must not)"
        );
        let mut faces = 0;
        for (old, new) in hits.iter().zip(&reverse) {
            if matches!(old.status, Hit::FRONT_FACE | Hit::BACK_FACE) {
                ensure!(
                    old.status != new.status
                        && matches!(new.status, Hit::FRONT_FACE | Hit::BACK_FACE),
                    "winding did not reverse facing"
                );
                faces += 1;
            }
        }
        ensure!(faces > 500, "too few facing comparisons");

        // Mask and camera changes use the same BLAS with a new TLAS/view.
        let mut hidden = placement();
        hidden.mask = 1;
        let saved_camera = rig.camera;
        rig.camera.mask = 2;
        let out = rig.run(&[flipped.geometry()], &[hidden], true, false)?;
        ensure!(
            out.hits.is_some_and(|s| s.hits == 0 && s.other == 0),
            "instance mask failed"
        );
        ensure!(
            rig.trace
                .read_source_hits()?
                .iter()
                .all(|s| s.validity == SourceHit::NOT_SURFACE && s.source_primitive == SourceHit::NONE),
            "masked-out instance produced a source id"
        );
        rig.camera = Camera::look_at([1., -10., 0.3], [0.4, 3., 0.], 0.3, 100.)?;
        rig.run(&[flipped.geometry()], &[placement()], true, false)?;
        let (hits, sources) = (rig.trace.read_hits()?, rig.trace.read_source_hits()?);
        oracle(&rig.camera, &hits, &sources, true)?;
        rig.camera = saved_camera;

        // Unknown/opaque pack semantics are not decoded by calling reconstruction.
        // Supply all decoded raster triangles explicitly; IDs are raster ordinals.
        rasters[0].primitive_count = 2;
        rasters[0].winding = Winding::AsStored;
        rasters[0].opaque = false;
        let input = Row {
            key: data::KEY,
            revision: 6,
            material: 11,
            raster: &rasters,
            input: Input::Reconstructed {
                mutability: Mutability::Static,
                slot_transform: data::SLOT,
            },
        };
        let reconstructed = baked::reconstruct(&input)?;
        rig.run(&[reconstructed.geometry()], &[placement()], true, false)?;
        let (hits, sources) = (rig.trace.read_hits()?, rig.trace.read_source_hits()?);
        oracle(&rig.camera, &hits, &sources, false)?;

        // The same triangles as plain `Geometry { baked: None }`: the identity branch
        // (remap base u32::MAX, source geometry 0, source primitive = PrimitiveId, the
        // segment's own opacity) must give the same source ids as the reconstructed table.
        let plain = {
            let g = reconstructed.geometry();
            Geometry {
                key: g.key,
                revision: 7,
                positions: g.positions,
                triangles: g.triangles,
                mutability: g.mutability,
                opaque: false,
                material: g.material,
                baked: None,
            }
        };
        rig.run(&[plain], &[placement()], true, false)?;
        let (plain_hits, plain_sources) = (rig.trace.read_hits()?, rig.trace.read_source_hits()?);
        oracle(&rig.camera, &plain_hits, &plain_sources, false)?;
        ensure!(
            sources.iter().zip(&plain_sources).all(|(a, b)| SourceHit { status: 0, ..*a }
                == SourceHit { status: 0, ..*b }),
            "plain geometry source ids differ from the reconstructed table"
        );

        // Two source geometries (authored multi-geometry PSR fixture, the shape of the
        // preserved-ordinal conversion test): the GPU remap must return nonzero source
        // geometries. Expected ids come from the converted triangles' provenance and a CPU
        // point-in-triangle test, independent of the BLAS tables.
        let multi = multi_packed();
        let mut multi_rasters = [data::raster(&vertices, &indices), data::raster(&vertices, &indices)];
        multi_rasters[1].transform[0][3] = 3.;
        let multi_maps = [
            PrimitiveMap { raster_geometry: 1, index_triples: &data::MAP },
            PrimitiveMap { raster_geometry: 0, index_triples: &data::MAP },
        ];
        let mut multi_row = data::row(&multi_rasters, &multi);
        multi_row.revision = 8;
        let multi_geometry = baked::prepare_bvh4(&multi_row, &multi_maps)?;
        rig.run(&[multi_geometry.geometry()], &[placement()], true, false)?;
        let (hits, sources) = (rig.trace.read_hits()?, rig.trace.read_source_hits()?);
        let by_geometry = multi_oracle(&rig.camera, &hits, &sources, &multi_geometry.geometry())?;
        ensure!(
            by_geometry[0] > 20 && by_geometry[1] > 20,
            "multi-geometry hits per source geometry {by_geometry:?}"
        );
        println!("multi-geometry oracle: hits per source geometry {by_geometry:?}");
        // Withdraw during a recorded rebuild. Commit must not resurrect its cache entry;
        // the accepted recording still traces safely through its independent frame lease.
        multi_row.revision = 9;
        let withdrawn = baked::prepare_bvh4(&multi_row, &multi_maps)?;
        rig.withdraw_before_commit = Some(data::KEY);
        rig.run(&[withdrawn.geometry()], &[placement()], true, false)?;
        multi_oracle(&rig.camera, &rig.trace.read_hits()?, &rig.trace.read_source_hits()?, &withdrawn.geometry())?;
        ensure!(
            rig.registry.geometry_count() == 0,
            "converted geometry remained registered after evict"
        );
        let out = rig.run(&[], &[], true, false)?;
        ensure!(
            out.hits.is_some_and(|s| s.hits == 0 && s.other == 0),
            "released geometry remained in trace"
        );
        ensure!(
            rig.trace
                .read_source_hits()?
                .iter()
                .all(|s| s.validity == SourceHit::NOT_SURFACE),
            "released geometry produced a source id"
        );
        println!(
            "baked/reconstruction fixture: transform, opacity/local-primitive partition, winding, masks, camera and registry eviction and GPU source-ID remap assertions completed"
        );
        Ok(())
    }
}
