//! Private F11 (BC56297B) projections for the material tile compute passes
//! and VS6348. The caller verifies the mounted shader before selecting its
//! projection. Neither payload can replace the shared constant record.
use super::tile_planes;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, bail, ensure};

const COMMON: u32 = 0x0B9A_AE60;
const REDUCED: u32 = 0x0B9A_ABB8;
const FULL: u32 = 0x0BF6_DFC0;
const THREE_VERTEX: u32 = 0x0B9A_AEA1;

fn extent_words(m: &dyn TitleMemory, record: usize) -> Result<[u8; 16]> {
    ensure!(
        record == m.global(COMMON),
        "material F11 expected B9AAE60, got {record:#x}"
    );
    // 036A537B..53FF writes the mip extents relative to rsp+160.
    // CS2706 at 0048..0054 loads the second pair to clamp source coordinates.
    let reduced = tile_planes::dispatch_for(m, REDUCED).map(|(_, _, size)| size);
    let full = tile_planes::dispatch_for(m, FULL).map(|(_, _, size)| size);
    let (reduced, full) = match (reduced, full) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => bail!("material F11 extents B9AABB8={a:?} BF6DFC0={b:?}"),
    };
    let mut payload = [0; 16];
    for (dst, value) in payload
        .chunks_exact_mut(4)
        .zip(reduced.into_iter().chain(full))
    {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    Ok(payload)
}

pub(super) fn project(m: &dyn TitleMemory, record: usize) -> Result<[u8; 0xe0]> {
    let mut payload = [0; 0xe0];
    payload[0x10..0x20].copy_from_slice(&extent_words(m, record)?);
    // 036A663A clears rsp+23C. CS2705 at 193C..1948 reads this word only.
    payload[0xdc..0xe0].copy_from_slice(&0u32.to_le_bytes());
    Ok(payload)
}

// 036A5302..5363. Keep the hardware estimate and both fused operations.
fn tile_scale(dimension: u32) -> f32 {
    use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ps, _mm_set1_ps};
    let n = dimension as f32;
    // SAFETY: SSE is part of the x86-64 baseline.
    let r = unsafe { _mm_cvtss_f32(_mm_rcp_ps(_mm_set1_ps(n))) };
    r.mul_add(n.mul_add(r, -1.0), -r) * -128.0
}

/// VS6348 USER2+1288 only. Supply the selected BF1A3A0 colour attachment's
/// extent. Its native primary is an opaque token, unlike the two tile views.
pub(super) fn project_vertex(
    m: &dyn TitleMemory,
    record: usize,
    scene: [u32; 2],
) -> Result<[u8; 0x40]> {
    ensure!(!scene.contains(&0), "VS6348 empty scene extent {scene:?}");
    let mut payload = [0; 0x40];
    payload[0x10..0x20].copy_from_slice(&extent_words(m, record)?);
    // 036A5382/538B. The multiplier also selects the CS2703 vertex count.
    let [x, y] = scene.map(tile_scale);
    payload[..4].copy_from_slice(&x.to_le_bytes());
    payload[4..8].copy_from_slice(&y.to_le_bytes());
    let vertices = if m.u8_at(m.global(THREE_VERTEX))? != 0 {
        3u32
    } else {
        6
    };
    payload[8..12].copy_from_slice(&vertices.to_le_bytes());
    payload[0x3c..].copy_from_slice(&3u32.to_le_bytes());
    Ok(payload)
}

impl super::tile_mask_receipt::Grid {
    pub(super) fn check_vertex(self, data: &[u8; 0x40]) -> Result<()> {
        let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let current = Self {
            multiplier: word(8),
            extent: [word(0x10), word(0x14)],
        };
        ensure!(
            current == self,
            "VS6348 grid {current:?} differs from CS2703 {self:?}"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn equal_vertex_counts_cannot_hide_a_grid_change() {
        use super::super::tile_mask_receipt::Grid;
        let mut data = [0; 0x40];
        data[8] = 6;
        data[0x10] = 4;
        data[0x14] = 2;
        let grid = Grid {
            multiplier: 6,
            extent: [4, 2],
        };
        grid.check_vertex(&data).unwrap();
        assert!(
            Grid {
                extent: [2, 4],
                ..grid
            }
            .check_vertex(&data)
            .is_err()
        );
        assert!(
            Grid {
                multiplier: 3,
                extent: [8, 2]
            }
            .check_vertex(&data)
            .is_err()
        );
    }

    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (cell, view, mip, size) in [
            (REDUCED, 0x10000, 1, (24 << 16) | 40),
            (FULL, 0x20000, 2, (360 << 16) | 640),
        ] {
            let backing = view + 0x100;
            m.put_u64(m.global(cell), view as u64)?;
            m.put_u64(view + 8, backing as u64)?;
            m.put_u8(view + 0x12, mip << 1)?;
            m.put_u32(backing + 0x38, size)?;
        }
        Ok(m)
    }

    #[test]
    fn projects_only_mip_extents_and_mode() -> Result<()> {
        let m = fixture()?;
        let payload = project(&m, m.global(COMMON))?;
        let mut expected = [0; 0xe0];
        expected[0x10] = 20;
        expected[0x14] = 12;
        expected[0x18] = 160;
        expected[0x1c] = 90;
        assert_eq!(payload, expected);
        assert_eq!(&payload[0xdc..], &[0; 4]);
        Ok(())
    }

    #[test]
    fn vertex_projection_keeps_scene_scale_and_mip_pairs_separate() -> Result<()> {
        let mut m = fixture()?;
        for (mode, multiplier) in [(0, 6), (1, 3), (0xff, 3)] {
            m.put_u8(m.global(THREE_VERTEX), mode)?;
            let bytes = project_vertex(&m, m.global(COMMON), [2560, 1440])?;
            let words: Vec<_> = bytes
                .chunks_exact(4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                .collect();
            for (bits, n) in [(words[0], 2560.), (words[1], 1440.)] {
                assert!((f32::from_bits(bits) * n - 128.).abs() <= 2. * f32::EPSILON * 128.);
            }
            assert_eq!(words[2], multiplier);
            assert_eq!(&words[4..8], &[20, 12, 160, 90]);
            assert_eq!(words[15], 3);
            let compute = project(&m, m.global(COMMON))?;
            assert_eq!(&compute[..16], &[0; 16]);
            assert_eq!(&compute[0x3c..0x40], &[0; 4]);
        }
        Ok(())
    }

    #[test]
    fn vertex_projection_requires_scene_and_current_common_record() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.global(THREE_VERTEX), 1)?;
        let record = m.global(COMMON);
        assert!(project_vertex(&m, record, [0, 1440]).is_err());
        assert!(project_vertex(&m, record, [2560, 0]).is_err());
        assert!(project_vertex(&m, record + 8, [2560, 1440]).is_err());
        Ok(())
    }

    #[test]
    fn rejects_stale_record_and_reports_both_missing_views() -> Result<()> {
        let mut m = fixture()?;
        assert!(project(&m, m.global(COMMON) + 8).is_err());
        m.put_u64(m.global(REDUCED), 0)?;
        m.put_u64(m.global(FULL), 0)?;
        let message = project(&m, m.global(COMMON)).unwrap_err().to_string();
        assert!(message.contains("B9AABB8=Err") && message.contains("BF6DFC0=Err"));
        Ok(())
    }
}
