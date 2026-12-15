//! Current-frame, row-vector camera transforms for the RSF handoff.

use super::{po16::cell::CAMERA_ROWS, rsf_camera::CameraInputs};
use crate::{native_geometry::title_mem::TitleMemory, native_mainview::camera::invert};
use anyhow::{Context, Result, ensure};

type Matrix = [[f32; 4]; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Transforms {
    pub world_to_view: Matrix,
    pub view_to_clip: Matrix,
    pub view_to_world: Matrix,
    pub clip_to_view: Matrix,
    pub vertical_fov_radians: f32,
    pub depth_inverted: bool,
}

// The two City27 banks have residuals below 0.0002. Accumulate in f64 so
// cancellation in the translated row does not add another f32 rounding step.
fn inverse_pair(a: &Matrix, b: &Matrix) -> bool {
    [(a, b), (b, a)].into_iter().all(|(left, right)| {
        left.iter().enumerate().all(|(i, row)| {
            (0..4).all(|j| {
                let product: f64 = (0..4)
                    .map(|k| f64::from(row[k]) * f64::from(right[k][j]))
                    .sum();
                let expected = if i == j { 1.0 } else { 0.0 };
                (product - expected).abs() < 0.001
            })
        })
    })
}

pub(super) fn capture(mem: &dyn TitleMemory, camera: &CameraInputs) -> Result<Transforms> {
    ensure!(
        matches!(camera.index, 0 | 1),
        "RSF invalid camera index {}",
        camera.index
    );
    ensure!(
        camera.jitter == [0.0; 2],
        "RSF unresolved camera jitter {:?}",
        camera.jitter
    );
    ensure!(
        camera.near > 0.0 && camera.near < camera.far && camera.far.is_finite(),
        "RSF invalid camera range {}..{}",
        camera.near,
        camera.far
    );

    // 01959C50 multiplies +40 by +80. 01969FF2 uses the +C0 basis.
    let mut bytes = [0u8; 0xc0];
    mem.read(
        mem.global(CAMERA_ROWS) + camera.index as usize * 0x730 + 0x40,
        &mut bytes,
    )?;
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
    let [world_to_view, p, view_to_world] = matrices;
    ensure!(
        inverse_pair(&world_to_view, &view_to_world),
        "RSF camera view and basis disagree"
    );
    ensure!(
        p[2][0] == 0.0 && p[2][1] == 0.0,
        "RSF unresolved projection offset"
    );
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
        assert!(!transforms.depth_inverted);
        assert!((transforms.vertical_fov_radians.to_degrees() - 27.0).abs() < 0.001);
        assert_eq!(transforms.view_to_world[3][0], 2016.0938);
        assert_eq!(transforms.world_to_view[3][2], -2536.2366);
        assert_eq!(transforms.clip_to_view[3][2], -1.0);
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
            assert!(capture(&mem, &camera).is_err());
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
