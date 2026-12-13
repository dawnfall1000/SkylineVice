//! CS2906 USER[4]+20 reads projection semantic 314B8C17 (+48 at PC EC8).
//! Scope the camera viewport to this dispatch, leaving the CPU row intact.
use crate::native_geometry::title_mem::{LaneSlot, TitleMemory, tls};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use sv_prim::bind_tables::ring::RingSlice;
use sv_prim::bind_tables::table::{TransientConst, TransientSlice};
use sv_prim::bind_tables::{BindTables, Bound, FrameRing, Route, SlotClass};

const BYTES: usize = 0x120;
const ROWS: u32 = 0x0C03_6140;
const SEMANTIC: u32 = 0x0C03_6A9E;

// 00136F38..6FA7/00137AEB. Ordered equality keeps the previous reciprocals
// only when both dimensions match. An unordered comparison refreshes all four.
fn viewport(row: &mut [u8; BYTES], width: f32, height: f32) {
    let w = (width + 0.5).trunc();
    let h = (height + 0.5).trunc();
    if w == f32::from_le_bytes(row[0x44..0x48].try_into().unwrap())
        && h == f32::from_le_bytes(row[0x48..0x4C].try_into().unwrap())
    {
        return;
    }
    for (out, value) in row[0x44..0x54]
        .chunks_exact_mut(4)
        .zip([w, h, w.recip(), h.recip()])
    {
        out.copy_from_slice(&value.to_le_bytes());
    }
}

fn snapshot(m: &dyn TitleMemory, tls_base: usize, camera: usize) -> Result<[u8; BYTES]> {
    ensure!(tls_base >= tls::STACK, "missing water projection TLS");
    let index = LaneSlot::read(m, tls_base)?.slot();
    ensure!(index < 5, "invalid water projection row {index}");
    ensure!(camera != 0, "missing water patch camera");
    camera
        .checked_add(0x727)
        .context("water viewport overflow")?;
    let mut row = [0; BYTES];
    m.read(m.global(ROWS) + index * BYTES, &mut row)?;
    viewport(
        &mut row,
        m.f32_at(camera + 0x720)?,
        m.f32_at(camera + 0x724)?,
    );
    Ok(row)
}

pub(super) fn publish(
    m: &dyn TitleMemory,
    camera: usize,
    t: &mut BindTables,
    ring: &mut FrameRing,
) -> Result<RingSlice> {
    let id = m.u16_at(m.global(SEMANTIC))?;
    ensure!(
        id != 0 && usize::from(id >> 2) < SlotClass::C0.slots(),
        "invalid water projection semantic 314B8C17 id {id:#x}"
    );
    let row = snapshot(m, super::services::job_env()?.tls, camera)?;
    let slice = ring.write(&row, BYTES as u64)?;
    let constant = Arc::new(TransientConst {
        slice: TransientSlice::Ring(slice.clone()),
        vec4: (BYTES >> 4) as u32,
        bytes: BYTES as u32,
        generation: slice.generation,
        view: None,
    });
    t.bind(
        Route::GraphicsOnly,
        SlotClass::C0,
        id,
        Bound::Transient(constant),
    )?;
    Ok(slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn words(row: &[u8; BYTES]) -> [f32; 4] {
        std::array::from_fn(|i| {
            let at = 0x44 + i * 4;
            f32::from_le_bytes(row[at..at + 4].try_into().unwrap())
        })
    }

    #[test]
    fn snapshot_changes_only_selected_viewport_and_preserves_cpu_storage() -> Result<()> {
        let mut m = FakeMemory::default();
        let tls_base = 0x10000;
        let camera = 0x20000;
        m.put_u8(tls_base - tls::LANE, 1)?;
        m.put_u8(tls_base - tls::STACK, 3)?;
        m.write(m.g(ROWS) + 4 * BYTES, &[0xA5; BYTES])?;
        m.put_f32(camera + 0x720, 1919.5)?;
        m.put_f32(camera + 0x724, 1080.49)?;
        let before = m.bytes.clone();
        let row = snapshot(&m, tls_base, camera)?;
        assert_eq!(words(&row), [1920., 1080., 1. / 1920., 1. / 1080.]);
        assert_eq!(row[..0x44], [0xA5; 0x44]);
        assert_eq!(row[0x54..], [0xA5; BYTES - 0x54]);
        assert_eq!(m.bytes, before);
        Ok(())
    }

    #[test]
    fn equal_dimensions_preserve_reciprocals_and_unordered_dimensions_refresh_them() {
        let mut row = [0; BYTES];
        viewport(&mut row, -2.75, 4.);
        assert_eq!(words(&row), [-2., 4., -0.5, 0.25]);
        row[0x4C..0x54].fill(0x77);
        let before = row;
        viewport(&mut row, -2.75, 4.1);
        assert_eq!(row, before);
        row[0x48..0x4C].copy_from_slice(&f32::NAN.to_le_bytes());
        viewport(&mut row, -2.75, 4.);
        assert_eq!(words(&row), [-2., 4., -0.5, 0.25]);
        viewport(&mut row, f32::NAN, 4.);
        let [w, h, inv_w, inv_h] = words(&row);
        assert!(w.is_nan() && inv_w.is_nan());
        assert_eq!([h, inv_h], [4., 0.25]);
    }
}
