//! Current-frame, row-vector camera transforms for the RSF handoff.

use super::{
    po16::cell::CAMERA_ROWS,
    rsf_camera::{CameraInputs, taa_sizes},
};
use crate::{native_geometry::title_mem::TitleMemory, native_mainview::camera::invert};
use anyhow::{Context, Result, ensure};

type Matrix = [[f32; 4]; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Transforms {
    pub world_to_view: Matrix,
    /// Camera projection before removing the mode-6 offset.
    pub jittered_view_to_clip: Matrix,
    /// Engine projection offset in row +708. Provider conventions remain separate.
    pub normalized_jitter: [f32; 2],
    pub view_to_clip: Matrix,
    pub view_to_world: Matrix,
    pub clip_to_view: Matrix,
    pub vertical_fov_radians: f32,
    pub depth_inverted: bool,
}

// The two City27 banks have residuals below 0.0002. Accumulate in f64 so
// cancellation in the translated row does not add another f32 rounding step.
fn residual(left: &Matrix, right: &Matrix, i: usize, j: usize) -> f64 {
    let value: f64 = (0..4)
        .map(|k| f64::from(left[i][k]) * f64::from(right[k][j]))
        .sum();
    (value - if i == j { 1. } else { 0. }).abs()
}

fn inverse_pair(a: &Matrix, b: &Matrix) -> bool {
    [(a, b), (b, a)]
        .into_iter()
        .all(|(left, right)| (0..4).all(|i| (0..4).all(|j| residual(left, right, i, j) < 0.001)))
}

// City89, epoch 1221. The engine stores the transposed camera basis.
// For a world position p = b[3].xyz the small
// linear residual E = (a*b).xyz - I contributes -p*E to the translation.
// Bound only that contribution, independently for each world axis.
fn camera_inverse_pair(a: &Matrix, b: &Matrix) -> bool {
    if inverse_pair(a, b) {
        return true;
    }
    let affine = |m: &Matrix| m.each_ref().map(|row| row[3]) == [0., 0., 0., 1.];
    if !affine(a)
        || !affine(b)
        || !(0..3).all(|i| (0..3).all(|j| a[i][j] == b[j][i]))
        || !a.iter().chain(b).flatten().all(|v| v.is_finite())
    {
        return false;
    }

    (0..3).all(|j| {
        let mut drift = 0.;
        for k in 0..3 {
            let error = residual(a, b, k, j);
            if error >= 0.001 || residual(b, a, k, j) >= 0.001 {
                return false;
            }
            drift += f64::from(b[3][k]).abs() * error;
        }
        residual(b, a, 3, j) < 0.001 && residual(a, b, 3, j) < 0.001 + drift
    })
}

fn projection_jitter(
    mem: &dyn TitleMemory,
    camera: &CameraInputs,
    owner: usize,
    row: usize,
) -> Result<[f32; 2]> {
    let [x, y] = camera.jitter;
    if [x, y] == [0.; 2] {
        return Ok([0.; 2]);
    }

    // 062EAD17 doubles X and flips doubled Y. 019724E3 selects the camera
    // slot from this packed array, separately from the raw +190 array.
    let pair = |at| -> Result<_> { Ok([mem.f32_at(at)?, mem.f32_at(at + 4)?]) };
    let derived = pair(owner + 0x0c + 8 * camera.index as usize)?;
    ensure!(
        derived.iter().all(|v| v.is_finite()) && derived == [2. * x, -2. * y],
        "RSF TAA2 jitter {derived:?} disagrees with raw {:?}",
        camera.jitter
    );

    // 01963F88..01963FB7 uses the rounded render dimensions, independently
    // of the reconstruction size. Compare before narrowing to an integer.
    let [w, h, _, _] = taa_sizes(mem, owner)?;
    let extent = pair(row + 0x720)?;
    let rounded = extent.map(|v| (v + 0.5).trunc());
    ensure!(
        extent.iter().all(|v| v.is_finite() && *v > 0.)
            && rounded.map(f64::from) == [f64::from(w), f64::from(h)],
        "RSF camera extent {extent:?} disagrees with TAA2 render {w}x{h}"
    );
    let normalized = pair(row + 0x708)?;
    ensure!(
        normalized == [derived[0] / rounded[0], derived[1] / rounded[1]],
        "RSF normalized camera jitter {normalized:?} disagrees with {derived:?} over {rounded:?}"
    );
    // 0196406A..0196407C adds a separate base shift before writing +A0.
    let shift = pair(row + 0x6f8)?;
    ensure!(
        shift == [0.; 2],
        "RSF unsupported camera lens shift {shift:?}"
    );
    Ok(normalized)
}

/// The caller has validated the mode-6 TAA2 receiver and selected camera.
pub(super) fn capture_with_owner(
    mem: &dyn TitleMemory,
    camera: &CameraInputs,
    owner: usize,
) -> Result<Transforms> {
    ensure!(
        matches!(camera.index, 0 | 1),
        "RSF invalid camera index {}",
        camera.index
    );
    ensure!(
        camera.near > 0.0 && camera.near < camera.far && camera.far.is_finite(),
        "RSF invalid camera range {}..{}",
        camera.near,
        camera.far
    );

    // 01959C50 multiplies +40 by +80. 01969FF2 uses the +C0 basis.
    let mut bytes = [0u8; 0xc0];
    let row = mem.global(CAMERA_ROWS) + camera.index as usize * 0x730;
    mem.read(row + 0x40, &mut bytes)?;
    let mut matrices = [[[0.0; 4]; 4]; 3];
    for (value, chunk) in matrices
        .iter_mut()
        .flatten()
        .flatten()
        .zip(bytes.chunks_exact(4))
    {
        *value = f32::from_le_bytes(chunk.try_into().unwrap());
        ensure!(value.is_finite(), "RSF nonfinite camera transform");
    }
    let [world_to_view, jittered_view_to_clip, view_to_world] = matrices;
    ensure!(
        camera_inverse_pair(&world_to_view, &view_to_world),
        "RSF camera view and basis disagree index={} bank={} +40={world_to_view:?} +C0={view_to_world:?}",
        camera.index,
        camera.bank
    );
    let normalized_jitter = projection_jitter(mem, camera, owner, row)?;
    let mut p = jittered_view_to_clip;
    ensure!(
        [p[2][0], p[2][1]] == normalized_jitter,
        "RSF unresolved projection offset {:?}, expected {normalized_jitter:?}",
        &p[2][..2]
    );
    p[2][0] = 0.;
    p[2][1] = 0.;
    ensure!(
        p[0][0] > 0.0
            && p[1][1] > 0.0
            && p[0] == [p[0][0], 0.0, 0.0, 0.0]
            && p[1] == [0.0, p[1][1], 0.0, 0.0]
            && p[2][3] == -1.0
            && p[3] == [0.0, 0.0, p[3][2], 0.0],
        "RSF unsupported camera perspective"
    );

    // Visible points lie on -Z, so clip.w equals positive view distance.
    let depth = |distance: f32| p[3][2] / distance - p[2][2];
    let near = depth(camera.near);
    let far = depth(camera.far);
    let depth_inverted = near > far;
    let (low, high) = if depth_inverted {
        (far, near)
    } else {
        (near, far)
    };
    ensure!(
        low.abs() < 1e-5 && (high - 1.0).abs() < 1e-5,
        "RSF camera depth endpoints disagree near={near} far={far}"
    );
    let clip_to_view = invert(&p).context("RSF singular projection")?;
    ensure!(
        inverse_pair(&p, &clip_to_view),
        "RSF invalid projection inverse"
    );
    Ok(Transforms {
        world_to_view,
        jittered_view_to_clip,
        normalized_jitter,
        view_to_clip: p,
        view_to_world,
        clip_to_view,
        // +6D8 is 27 degrees in City27. The scaled lens lane is a different quantity.
        vertical_fov_radians: 2.0 * p[1][1].recip().atan(),
        depth_inverted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OWNER: usize = 0x20_0000;

    fn capture(mem: &dyn TitleMemory, camera: &CameraInputs) -> Result<Transforms> {
        capture_with_owner(mem, camera, OWNER)
    }

    fn city27() -> (FakeMemory, CameraInputs) {
        let mut mem = FakeMemory::default();
        let camera = CameraInputs {
            near: 0.15,
            far: 10000.0,
            lens: 0.8364,
            jitter: [0.0; 2],
            index: 1,
            bank: 0,
            reset_byte: 0,
            nested_byte: 0,
            scale: 1.0,
        };
        let matrices: [Matrix; 3] = [
            [
                [-0.6215586, -0.1487001, 0.769125, 0.0],
                [0.7832908, -0.1317312, 0.60753804, 0.0],
                [0.01097678, 0.9800689, 0.19835405, 0.0],
                [-10.049542, 481.8918, -2536.2366, 1.0],
            ],
            [
                [2.342981, 0.0, 0.0, 0.0],
                [0.0, 4.1653, 0.0, 0.0],
                [0.0, 0.0, -1.000015, -1.0],
                [0.0, 0.0, -0.15000226, 0.0],
            ],
            [
                [-0.6215586, 0.7832908, 0.01097678, 0.0],
                [-0.1487001, -0.1317312, 0.9800689, 0.0],
                [0.769125, 0.60753804, 0.19835405, 0.0],
                [2016.0938, 1612.2119, 30.895935, 1.0],
            ],
        ];
        let base = mem.g(CAMERA_ROWS) + 0x730 + 0x40;
        for (i, value) in matrices.iter().flatten().flatten().enumerate() {
            mem.write(base + 4 * i, &value.to_le_bytes()).unwrap();
        }
        (mem, camera)
    }

    #[test]
    fn captured_camera_uses_selected_row_and_projection_fov() {
        let (mem, camera) = city27();
        let transforms = capture(&mem, &camera).unwrap();
        assert_eq!(transforms.normalized_jitter, [0.; 2]);
        assert_eq!(transforms.jittered_view_to_clip, transforms.view_to_clip);
        assert!(!transforms.depth_inverted);
        assert!((transforms.vertical_fov_radians.to_degrees() - 27.0).abs() < 0.001);
        assert_eq!(transforms.view_to_world[3][0], 2016.0938);
        assert_eq!(transforms.world_to_view[3][2], -2536.2366);
        assert_eq!(transforms.clip_to_view[3][2], -1.0);
    }

    #[test]
    fn city89_camera_retains_the_measured_basis_and_translation() -> Result<()> {
        // PO13 epoch 1221, bank 1, index 1. Only the view and basis were
        // logged, so keep the independent projection from the City27 fixture.
        let a: Matrix = [
            [0.6246343, 0.065721184, 0.7781467, 0.0],
            [0.7809171, -0.052568857, -0.62241834, 0.0],
            [2.380489e-7, 0.9964523, -0.08415913, 0.0],
            [-2499.9795, -79.33221, -698.69257, 1.0],
        ];
        let b: Matrix = [
            [0.6246343, 0.7809171, 2.380489e-7, 0.0],
            [0.065721184, -0.052568857, 0.9964523, 0.0],
            [0.7781467, -0.62241834, -0.08415913, 0.0],
            [2110.4731, 1513.228, 20.24993, 1.0],
        ];
        assert!(!inverse_pair(&a, &b));
        let (mut mem, mut camera) = city27();
        camera.bank = 1;
        let row = mem.g(CAMERA_ROWS) + 0x730;
        for (offset, matrix) in [(0x40, a), (0xc0, b)] {
            for (i, &v) in matrix.iter().flatten().enumerate() {
                mem.put_f32(row + offset + i * 4, v)?;
            }
        }
        let captured = capture(&mem, &camera)?;
        assert_eq!(captured.world_to_view, a);
        assert_eq!(captured.view_to_world, b);

        for (i, j, change) in [
            (3, 0, 0.01),
            (3, 1, 0.01),
            (3, 2, 0.01),
            (0, 3, f32::EPSILON),
            (0, 2, 1e-12),
            (3, 1, f32::INFINITY),
        ] {
            let mut changed = b;
            changed[i][j] += change;
            assert!(!camera_inverse_pair(&a, &changed), "basis [{i}][{j}]");
        }
        Ok(())
    }

    const OFFSET: [f32; 2] = [0.5 / 2560., -0.75 / 1440.];

    fn jittered() -> Result<(FakeMemory, CameraInputs, usize)> {
        let (mut mem, mut camera) = city27();
        camera.jitter = [0.25, 0.375];
        let row = mem.g(CAMERA_ROWS) + 0x730;
        for (i, size) in [2560, 1440, 3840, 2160].into_iter().enumerate() {
            mem.put_u32(OWNER + 0x44 + i * 4, size)?;
        }
        // Camera index 1, independent of post bank 0.
        mem.put_f32(OWNER + 0x14, 0.5)?;
        mem.put_f32(OWNER + 0x18, -0.75)?;
        mem.put_f32(row + 0x720, 2559.5)?;
        mem.put_f32(row + 0x724, 1440.25)?;
        for (i, value) in OFFSET.into_iter().enumerate() {
            mem.put_f32(row + 0x708 + i * 4, value)?;
            mem.put_f32(row + 0xa0 + i * 4, value)?;
        }
        Ok((mem, camera, row))
    }

    #[test]
    fn removes_only_the_matched_projection_offset_and_inverts_the_result() -> Result<()> {
        let (base, original) = city27();
        let reference = capture(&base, &original)?;
        let (mem, camera, _) = jittered()?;
        let t = capture(&mem, &camera)?;
        assert_eq!(t.normalized_jitter, OFFSET);
        let mut shifted = reference.view_to_clip;
        shifted[2][..2].copy_from_slice(&OFFSET);
        assert_eq!(t.jittered_view_to_clip, shifted);
        assert_eq!(t.view_to_clip, reference.view_to_clip);
        assert_eq!(t.clip_to_view, reference.clip_to_view);
        assert_eq!(t.vertical_fov_radians, reference.vertical_fov_radians);
        Ok(())
    }

    #[test]
    fn rejects_disagreement_at_each_jitter_publication() -> Result<()> {
        let (mut mem, camera, row) = jittered()?;
        for (addr, bad, reason) in [
            (OWNER + 0x14, 0., "TAA2 jitter"),
            (OWNER + 0x18, 0.75, "TAA2 jitter"),
            (row + 0x720, 2560.5, "camera extent"),
            (row + 0x724, 0., "camera extent"),
            (row + 0x724, f32::INFINITY, "camera extent"),
            (
                row + 0x708,
                f32::from_bits(OFFSET[0].to_bits() + 1),
                "normalized camera jitter",
            ),
            (row + 0x70c, 0., "normalized camera jitter"),
            (row + 0x6f8, 0.01, "lens shift"),
            (row + 0x6fc, -0.01, "lens shift"),
            (row + 0xa0, 0., "projection offset"),
            (
                row + 0xa4,
                f32::from_bits(OFFSET[1].to_bits() + 1),
                "projection offset",
            ),
        ] {
            let original = mem.f32_at(addr)?;
            mem.put_f32(addr, bad)?;
            let error = capture(&mem, &camera).unwrap_err();
            assert!(error.to_string().contains(reason), "{addr:#x} {error:#}");
            mem.put_f32(addr, original)?;
        }
        // Even a coherent projection and normalized pair cannot authorize
        // a stale owner whose render extent has changed.
        mem.put_u32(OWNER + 0x44, 3840)?;
        assert!(
            capture(&mem, &camera)
                .unwrap_err()
                .to_string()
                .contains("camera extent")
        );
        Ok(())
    }

    #[test]
    fn inverted_depth_projects_near_to_one() {
        let (mut mem, camera) = city27();
        let p = mem.g(CAMERA_ROWS) + 0x730 + 0x80;
        let a = camera.near / (camera.far - camera.near);
        mem.write(p + 0x28, &a.to_le_bytes()).unwrap();
        mem.write(p + 0x38, &(camera.far * a).to_le_bytes())
            .unwrap();
        assert!(capture(&mem, &camera).unwrap().depth_inverted);
    }

    #[test]
    fn rejects_mismatched_basis_nonfinite_values_and_wrong_range() {
        let (mut mem, mut camera) = city27();
        camera.near = 1.0;
        assert!(capture(&mem, &camera).is_err());
        camera.near = 0.15;
        let addr = mem.g(CAMERA_ROWS) + 0x730 + 0xc0;
        for bad in [0.0, f32::NAN] {
            mem.write(addr, &bad.to_le_bytes()).unwrap();
            let reason = capture(&mem, &camera).unwrap_err().to_string();
            if bad.is_finite() {
                assert!(
                    reason.contains("index=1 bank=0 +40=") && reason.contains("+C0="),
                    "{reason}"
                );
            } else {
                assert!(reason.contains("nonfinite"), "{reason}");
            }
        }
    }

    #[test]
    fn rejects_raw_jitter_and_shifted_projection_independently() {
        let (mut mem, mut camera) = city27();
        camera.jitter[0] = 0.25;
        assert!(capture(&mem, &camera).is_err());
        camera.jitter[0] = 0.0;
        let addr = mem.g(CAMERA_ROWS) + 0x730 + 0x80 + 0x20;
        mem.write(addr, &0.0001f32.to_le_bytes()).unwrap();
        assert!(capture(&mem, &camera).is_err());
    }
}
