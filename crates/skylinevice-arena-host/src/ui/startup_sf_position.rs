//! Position constants for a selected single-mesh Scaleform draw. The inputs
//! come from the engine's CPU matrix context, not the root rectangle or the
//! distinct renderer command context.

use anyhow::{Result, ensure};

pub(super) type Rows2 = [[f32; 4]; 2];
type Rows3 = [[f32; 4]; 3];
type Rows4 = [[f32; 4]; 4];

#[derive(Default)]
pub(super) enum Position {
    #[default]
    Unresolved,
    AffinePending(Rows2),
    Affine(Rows2),
    Projective,
}

impl Position {
    /// 01A20641..D2 consumes the last reaching CPU clip publication, then
    /// applies the HMatrix and instance selected at 01A205DF..20634.
    pub(super) fn select_affine(
        &mut self,
        clip: Rows2,
        hmatrix: Rows2,
        instance: Rows2,
    ) -> Result<()> {
        let selected = std::mem::take(self);
        ensure!(
            matches!(selected, Self::Unresolved),
            "duplicate Scaleform position selection"
        );
        let rows = compose2(compose2(clip, hmatrix), instance);
        ensure!(
            rows.iter().flatten().all(|v| v.is_finite()),
            "nonfinite Scaleform affine position"
        );
        *self = Self::AffinePending(rows);
        Ok(())
    }

    /// The stock arithmetic runs on the original registers. Require its
    /// publication before a native draw consumes this one-use value.
    pub(super) fn confirm_affine(&mut self, produced: Rows2) -> Result<()> {
        let Self::AffinePending(rows) = std::mem::take(self) else {
            anyhow::bail!("Scaleform affine publication without matching selection");
        };
        ensure!(
            same_rows(rows, produced),
            "live Scaleform affine rows disagree with selected inputs"
        );
        *self = Self::Affine(rows);
        Ok(())
    }

    /// The original dirty/callback and three-row HMatrix path has already
    /// run. Keep the 16-float publication on its exact original path; it is
    /// never valid to use the first two rows with an eight-float provider.
    pub(super) fn select_projective(&mut self) -> Result<()> {
        let selected = std::mem::replace(self, Self::Projective);
        ensure!(
            matches!(selected, Self::Unresolved),
            "projective Scaleform draw also selected an affine position"
        );
        Ok(())
    }

    pub(super) fn confirm_projective(
        &self,
        projection: Rows4,
        scratch: Rows3,
        produced: Rows4,
    ) -> Result<()> {
        let rows = projection.map(|[x, y, z, w]| {
            std::array::from_fn(|i| {
                let t = if i == 3 { w } else { 0.0 };
                z.mul_add(
                    scratch[2][i],
                    y.mul_add(scratch[1][i], x.mul_add(scratch[0][i], t)),
                )
            })
        });
        ensure!(
            same_rows(rows, produced),
            "live Scaleform projective rows disagree with the four-row publication"
        );
        Ok(())
    }

    pub(super) fn affine(&self) -> Option<Rows2> {
        match self {
            Self::Affine(rows) => Some(*rows),
            Self::Projective | Self::Unresolved | Self::AffinePending(_) => None,
        }
    }
}

fn compose2(outer: Rows2, inner: Rows2) -> Rows2 {
    outer.map(|[x, y, _, w]| {
        let lane = |c: usize, t| y.mul_add(inner[1][c], x.mul_add(inner[0][c], t));
        [lane(0, 0.0), lane(1, 0.0), 0.0, lane(3, w)]
    })
}

fn same_rows<const N: usize>(a: [[f32; 4]; N], b: [[f32; 4]; N]) -> bool {
    a.map(|row| row.map(f32::to_bits)) == b.map(|row| row.map(f32::to_bits))
}
