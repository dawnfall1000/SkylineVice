//! Asset-independent, resolved entity-to-world affine transforms.
//!
//! Matches `sv_rt::startup_rt_build_seam`'s point application and
//! `startup_rt_scene::SceneInstance::rows`: three row-major rows, column-vector
//! multiplication, translation in column 3. This is a semantic native value,
//! NOT the title's packed per-material constant ABI (S4 MD-1).
//!
//! The producer must supply an already-resolved basis and world position. We do
//! not infer Euler angles, an up axis, terrain height, mesh pivots or units.
//! Local mesh zero maps to the supplied translation. Scale/shear is retained in
//! the basis. See `docs/engine/entity-transform-helper.md` for source contracts.

/// Errors are data: callers must not reuse a preceding entity's transform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformError {
    /// A source matrix/point contains NaN or infinity.
    NonFinite,
    /// The linear basis has zero determinant; a normal transform cannot exist.
    Singular,
    /// Arithmetic cannot be represented as finite f32 (or loses a nonzero lane to zero).
    Unrepresentable,
}
impl std::fmt::Display for TransformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NonFinite => "nonfinite entity transform input",
            Self::Singular => "singular entity transform",
            Self::Unrepresentable => "entity transform result not representable as f32",
        })
    }
}
impl std::error::Error for TransformError {}

/// Validated affine model plus inverse-transpose linear normal transform.
///
/// Private fields prevent bypassing validation. Negative determinants are valid;
/// consumers must use `mirrored()` when deciding face winding/tangent handedness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntityTransform {
    rows: [[f32; 4]; 3],
    normal: [[f32; 3]; 3],
    mirrored: bool,
}

fn narrow(value: f64) -> Result<f32, TransformError> {
    let out = value as f32;
    if !out.is_finite() || (value != 0.0 && out == 0.0) {
        Err(TransformError::Unrepresentable)
    } else {
        Ok(out)
    }
}

impl EntityTransform {
    /// Accept the established native affine row layout without transposition.
    /// Supports invertible scale, reflection and shear. No determinant epsilon:
    /// valid small scale is not a singularity. Wider intermediates avoid spurious
    /// f32 determinant overflow/underflow; an unrepresentable normal is an error.
    pub fn from_affine_rows(rows: [[f32; 4]; 3]) -> Result<Self, TransformError> {
        if !rows.iter().flatten().all(|v| v.is_finite()) {
            return Err(TransformError::NonFinite);
        }
        let [[a, b, c, _], [d, e, f, _], [g, h, i, _]] = rows.map(|r| r.map(f64::from));
        // Cofactor matrix, NOT the adjugate: inverse transpose = cofactor / det.
        let cof = [
            [e * i - f * h, f * g - d * i, d * h - e * g],
            [c * h - b * i, a * i - c * g, b * g - a * h],
            [b * f - c * e, c * d - a * f, a * e - b * d],
        ];
        let det = a * cof[0][0] + b * cof[0][1] + c * cof[0][2];
        if det == 0.0 {
            return Err(TransformError::Singular);
        }
        let mut normal = [[0.; 3]; 3];
        for r in 0..3 {
            for col in 0..3 {
                normal[r][col] = narrow(cof[r][col] / det)?;
            }
        }
        Ok(Self {
            rows,
            normal,
            mirrored: det < 0.0,
        })
    }

    /// Construct from the world-space images of local unit X/Y/Z (columns),
    /// including any scale, and a resolved absolute world position.
    /// No normalization or terrain adjustment; no mesh recentering.
    pub fn from_basis_and_position(
        basis_columns: [[f32; 3]; 3],
        position: [f32; 3],
    ) -> Result<Self, TransformError> {
        Self::from_affine_rows(std::array::from_fn(|r| {
            [
                basis_columns[0][r],
                basis_columns[1][r],
                basis_columns[2][r],
                position[r],
            ]
        }))
    }

    pub fn affine_rows(&self) -> [[f32; 4]; 3] {
        self.rows
    }

    /// Homogeneous row-major matrix. For column vectors p_world = model * p_local.
    /// This is not a shader upload promise: adapt only at a verified consumer ABI.
    pub fn model_rows(&self) -> [[f32; 4]; 4] {
        [self.rows[0], self.rows[1], self.rows[2], [0., 0., 0., 1.]]
    }

    /// Rows of inverse(transpose(linear model)). Apply to a local normal, then
    /// normalize in the lighting consumer. No translation or winding sign is
    /// folded into it. Tangents use the model's linear basis, NOT this matrix.
    pub fn normal_rows(&self) -> [[f32; 3]; 3] {
        self.normal
    }
    pub fn mirrored(&self) -> bool {
        self.mirrored
    }

    /// Apply to a point, rejecting invalid input and unrepresentable output.
    pub fn transform_point(&self, point: [f32; 3]) -> Result<[f32; 3], TransformError> {
        if !point.iter().all(|v| v.is_finite()) {
            return Err(TransformError::NonFinite);
        }
        let p = point.map(f64::from);
        let mut out = [0.; 3];
        for (r, row) in self.rows.iter().enumerate() {
            out[r] = narrow(
                f64::from(row[0]) * p[0]
                    + f64::from(row[1]) * p[1]
                    + f64::from(row[2]) * p[2]
                    + f64::from(row[3]),
            )?;
        }
        Ok(out)
    }

    /// Compose `self * local`: local is applied first (as in the RT build seam's
    /// `apply(slot, apply(geometry, p))`). Translation is composed, never snapped.
    /// Derived normal data is recomputed from the returned rounded model.
    pub fn compose(&self, local: &Self) -> Result<Self, TransformError> {
        let mut out = [[0.; 4]; 3];
        for (r, row) in out.iter_mut().enumerate() {
            for (c, value) in row.iter_mut().enumerate() {
                let mut v = if c == 3 {
                    f64::from(self.rows[r][3])
                } else {
                    0.0
                };
                for k in 0..3 {
                    v += f64::from(self.rows[r][k]) * f64::from(local.rows[k][c]);
                }
                *value = narrow(v)?;
            }
        }
        Self::from_affine_rows(out)
    }
}

#[cfg(test)]
#[path = "entity_transform_tests.rs"]
mod tests;
