//! Offscreen GPU oracle for the production conversion seam and Registry.
//! Authored planar geometry: sampled PSR_BVHL reference encoding only, NOT a
//! claim to have decoded title hierarchy nodes or a representative gameplay scene.
use super::{Rig, instance};
use crate::startup_rt_baked::{self as baked, PrimitiveMap, tests as data};
use crate::startup_rt_build_seam::{Input, Row, Winding};
use crate::startup_rt_bvh8::Hit;
use crate::startup_rt_debug_trace::{Camera, HEIGHT, WIDTH};
use crate::startup_rt_scene::Mutability;
use anyhow::{Result, ensure};

// Analytic plane oracle is independent of the converter's output triangles.
// Local quad spans x=[-.5,.5],z=[-.5,.5]; local scale x=1.5 and y+1;
// slot adds y+1; instance adds x+.4,y+1. Therefore world plane y=3.
fn oracle(camera: &Camera, hits: &[Hit], baked: bool) -> Result<(usize, usize)> {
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
            }
        }
    }
    ensure!(
        checked_hit > 80 && checked_miss > 1000,
        "oracle insufficient coverage: {checked_hit} hits, {checked_miss} misses"
    );
    Ok((checked_hit, checked_miss))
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
        let placement = || instance(data::KEY, [0.4, 1., 0.], 23);
        let out = rig.run(&[converted.geometry()], &[placement()], true, false)?;
        ensure!(
            out.stats.blas_built == 1 && out.deferred.geometries.is_empty(),
            "converted BLAS was not built"
        );
        let hits = rig.trace.read_hits()?;
        let checked = oracle(&rig.camera, &hits, true)?;
        println!(
            "baked oracle: checked {} hits, {} misses, opacity/local-primitive partitions; source-ID remap table not read back; authored PSR reference fixture",
            checked.0, checked.1
        );

        // Same geometry, reverse independently recovered winding. Facing must
        // change without changing coverage, t, source IDs or opacity segments.
        rasters[0].winding = Winding::SwapFirstAndLast;
        let mut input = data::row(&rasters, &packed);
        input.revision += 1;
        let flipped = baked::prepare_bvh4(&input, &maps)?;
        rig.run(&[flipped.geometry()], &[placement()], true, false)?;
        let reverse = rig.trace.read_hits()?;
        oracle(&rig.camera, &reverse, true)?;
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
        rig.camera = Camera::look_at([1., -10., 0.3], [0.4, 3., 0.], 0.3, 100.)?;
        rig.run(&[flipped.geometry()], &[placement()], true, false)?;
        oracle(&rig.camera, &rig.trace.read_hits()?, true)?;
        rig.camera = saved_camera;

        // Unknown/opaque pack semantics are not decoded by calling reconstruction.
        // Supply all decoded raster triangles explicitly; IDs are raster ordinals.
        rasters[0].primitive_count = 2;
        rasters[0].winding = Winding::AsStored;
        rasters[0].opaque = false;
        let input = Row {
            key: data::KEY,
            revision: 5,
            material: 11,
            raster: &rasters,
            input: Input::Reconstructed {
                mutability: Mutability::Static,
                slot_transform: data::SLOT,
            },
        };
        let reconstructed = baked::reconstruct(&input)?;
        rig.run(&[reconstructed.geometry()], &[placement()], true, false)?;
        oracle(&rig.camera, &rig.trace.read_hits()?, false)?;
        rig.registry.evict(data::KEY);
        ensure!(
            rig.registry.geometry_count() == 0,
            "converted geometry remained registered after evict"
        );
        let out = rig.run(&[], &[], true, false)?;
        ensure!(
            out.hits.is_some_and(|s| s.hits == 0 && s.other == 0),
            "released geometry remained in trace"
        );
        println!(
            "baked/reconstruction fixture: transform, opacity/local-primitive partition, winding, masks, camera and registry eviction assertions completed (source-ID table readback pending)"
        );
        Ok(())
    }
}
