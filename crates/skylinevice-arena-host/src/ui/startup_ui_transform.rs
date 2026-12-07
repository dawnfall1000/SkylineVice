//! Ordered Scaleform transform contract, separate from the legacy HAL context.
//! All inputs are CPU engine transform rows, not GPU packets or guest slots.

use anyhow::{Result, ensure};

use super::{OrderedUiTarget, ordered_ui_target};
use crate::startup_ui_material::UiTransformRows;

type Rows2 = [[f32; 4]; 2];
type Rows3 = [[f32; 4]; 3];
type Rows4 = [[f32; 4]; 4];

/// Inputs to the 08EF3E00 clip-row writer (ELF VA).
/// `device` already includes the viewport orientation/scale chosen by the HAL.
/// The root bounds published at 00512C2A are not any of these matrices.
#[derive(Clone, Copy)]
pub(crate) struct OrderedClipInputs {
    pub device: UiTransformRows,
    pub viewport: UiTransformRows,
    pub adjustment: UiTransformRows,
}

/// One resolved clip-row snapshot for the selected target and retained capture.
/// Neither this type nor its consumers create or fill HAL+258. Re-publish on
/// a new capture, target switch or intervening transform change. Consume the
/// snapshot once, in the same synchronous selection/record operation.
#[allow(dead_code, reason = "pending engine producer/capture hook")]
pub(crate) struct NativeOrderedUiTransform {
    image: usize,
    child_rbp: usize,
    target: OrderedUiTarget,
    clip: Rows2,
}

#[allow(dead_code, reason = "pending engine producer/capture hook")]
impl NativeOrderedUiTransform {
    pub(crate) fn resolve(
        image: usize,
        child_rbp: usize,
        inputs: OrderedClipInputs,
    ) -> Result<Self> {
        let target = ordered_ui_target(image, child_rbp)?;
        let [d, v, a] = [inputs.device.0, inputs.viewport.0, inputs.adjustment.0];
        ensure!(
            finite_affine2(d) && finite_affine2(v) && finite_affine2(a),
            "invalid ordered clip source"
        );
        // 08EF3E96..3F46. The writer differs from the draw consumer in the
        // order of translations and rounds the first linear product before FMA.
        let mut clip = [[0.0; 4]; 2];
        let t = v.map(|row| row[1].mul_add(a[1][3], row[0].mul_add(a[0][3], row[3])));
        for c in [0, 1] {
            let coeff = v.map(|row| row[1].mul_add(a[1][c], a[0][c] * row[0]));
            for i in 0..2 {
                clip[i][c] = if c == 0 {
                    d[i][0].mul_add(coeff[0], d[i][1] * coeff[1])
                } else {
                    d[i][1].mul_add(coeff[1], d[i][0] * coeff[0])
                };
            }
        }
        clip[0][3] = d[0][0].mul_add(t[0], d[0][1].mul_add(t[1], d[0][3]));
        clip[1][3] = d[1][1].mul_add(t[1], d[1][0].mul_add(t[0], d[1][3]));
        ensure!(finite_affine2(clip), "ordered clip matrix overflowed");
        Ok(Self {
            image,
            child_rbp,
            target,
            clip,
        })
    }

    /// 01A20641..01A206D2: ordinary HMatrix (type bit 0x10 clear) and
    /// the two selected instance rows at the original RBX+B0/C0.
    pub(crate) fn ordinary(
        self,
        image: usize,
        child_rbp: usize,
        hmatrix: UiTransformRows,
        instance: UiTransformRows,
    ) -> Result<UiTransformRows> {
        ensure!(
            self.image == image
                && self.child_rbp == child_rbp
                && self.target == ordered_ui_target(image, child_rbp)?,
            "ordered clip has a different target or capture"
        );
        ensure!(
            finite_affine2(hmatrix.0) && finite_affine2(instance.0),
            "invalid ordered 2D draw matrices"
        );
        let rows = compose2(compose2(self.clip, hmatrix.0), instance.0);
        ensure!(finite_affine2(rows), "ordered 2D draw transform overflowed");
        Ok(UiTransformRows(rows))
    }
}

fn finite_affine2(rows: Rows2) -> bool {
    rows.into_iter()
        .all(|r| [r[0], r[1], r[3]].into_iter().all(f32::is_finite))
}

fn compose2(outer: Rows2, inner: Rows2) -> Rows2 {
    outer.map(|[x, y, _, w]| {
        let lane = |c: usize, t| y.mul_add(inner[1][c], x.mul_add(inner[0][c], t));
        [lane(0, 0.0), lane(1, 0.0), 0.0, lane(3, w)]
    })
}

/// Alternate 01A220BF/D1 consumer, with projection already resolved by the
/// active native owner. The 08EF4180 dirty/projection provider and selector
/// 0x16's 16-float path are independent admission requirements. Do not feed
/// these rows into the ordinary 8-float draw.
#[allow(dead_code, reason = "pending alternate projection owner")]
pub(crate) fn ordered_projective_draw_rows(
    projection: Rows4,
    hmatrix: Rows3,
    instance: UiTransformRows,
) -> Result<Rows4> {
    ensure!(
        projection
            .iter()
            .chain(&hmatrix)
            .flatten()
            .all(|v| v.is_finite())
            && instance.0.iter().flatten().all(|v| v.is_finite()),
        "invalid ordered projective inputs"
    );
    let scratch = hmatrix.map(|[x, y, z, w]| {
        std::array::from_fn::<_, 4, _>(|i| {
            let t = [0.0, 0.0, z, w][i];
            y.mul_add(instance.0[1][i], x.mul_add(instance.0[0][i], t))
        })
    });
    let rows = projection.map(|[x, y, z, w]| {
        std::array::from_fn::<_, 4, _>(|i| {
            let t = if i == 3 { w } else { 0.0 };
            z.mul_add(
                scratch[2][i],
                y.mul_add(scratch[1][i], x.mul_add(scratch[0][i], t)),
            )
        })
    });
    ensure!(
        rows.iter().flatten().all(|v| v.is_finite()),
        "ordered projective draw transform overflowed"
    );
    Ok(rows)
}
