//! Water view constants at 0651215D..06512575. The two stores have
//! different stack selectors and each publishes the same dirty bit.
use crate::native_geometry::{
    md5::{CELLS, DIRTY_MASKS},
    title_mem::{LaneSlot, TitleMemory},
};
use anyhow::{Context, Result, ensure};
use std::f32::consts::TAU;
use sv_prim::bind_tables::BindTables;

const BASES: [u32; 2] = [0x0DC8_B0D0, 0x0DC8_B3A0];
const ROWS: u32 = 0x0C03_66E0;
const STRIDE: usize = 0x44;

pub(super) fn scale(m: &dyn TitleMemory, va: u32) -> Result<(f32, f32)> {
    let base = m.global(va);
    let table = m.global_ptr(va)?;
    let last = (m.u32_at(table + 0xc)? as i32).wrapping_sub(1);
    let index = (m.u32_at(base + 8)? as i32).min(last);
    ensure!(
        (0..=2).contains(&index),
        "water view INT 41 at table {va:#x} index {index}"
    );
    let n = m.u32_at(base + 0x10)? as i32 as f32;
    Ok((n, n * m.f32_at(table + 4 * index as usize)?))
}

fn store(
    m: &mut dyn TitleMemory,
    t: &mut BindTables,
    at: LaneSlot,
    offset: usize,
    words: &[u32],
) -> Result<()> {
    let odd = at.stack & 1 != 0;
    let start = if at.stack == 1 || (offset == 0x30 && odd) {
        at.slot()
    } else {
        0
    };
    let end = if odd { start + 1 } else { CELLS };
    let base = m.global(ROWS) + offset;
    for row in start..end {
        for (i, &word) in words.iter().enumerate() {
            m.put_u32(base + row * STRIDE + 4 * i, word)?;
        }
    }
    let masks = m.global(DIRTY_MASKS);
    for bank in 0..3 {
        let rows = if at.stack == 1 {
            at.slot()..at.slot() + 1
        } else {
            0..CELLS
        };
        for row in rows {
            m.or_u32(masks + (bank * CELLS + row) * 4, 0x1000)?;
        }
    }
    t.mark_frame_dirty();
    Ok(())
}

pub(super) fn publish(m: &mut dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    let at = LaneSlot::read(m, tls)?;
    let (n0, scaled0) = scale(m, BASES[0])?;
    let (n1, scaled1) = scale(m, BASES[1])?;
    let x = n0 * TAU / scaled0;
    let y = scaled1 / (n1 * TAU);
    // Keep the original f32 operation order and copy shuffled lanes bitwise.
    let head = [
        0,
        y.to_bits(),
        0,
        0,
        m.u32_at(m.global(0x0BF5_F360))?,
        m.u32_at(m.global(0x0BF5_F320))?,
        m.u32_at(m.global(0x0BF5_F388))?,
        0,
        0,
        x.to_bits(),
        0,
        m.u32_at(m.global(0x0BF5_F31C))?,
    ];
    store(m, t, at, 0, &head)?;

    let time = m.u32_at(m.global(0x0E79_9610))? as f32 * 0.001;
    let tail = [
        (time * m.f32_at(m.global(0x0BF6_D580))?).to_bits(),
        m.u32_at(m.global(0x0BF6_D590))?,
        (1.0 / m.f32_at(m.global(0x0BF6_D5A0))?).to_bits(),
        m.u32_at(m.global(0x0BF6_D5B0))?,
        m.u32_at(m.global(0x0BF6_D5C0))?,
    ];
    store(m, t, at, 0x30, &tail)
}

// 06512599..0651270F and 062D79C0. This override sources the camera
// from the active stack. The caller's scratch rectangle isn't an input
// to the empty tile path.
pub(super) fn begin_scene(
    m: &mut dyn TitleMemory,
    tls: usize,
    emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<usize> {
    let wait = m.u8_at(m.global(0x0BF5_F4E2))? == 1;
    let ticket = m.global_ptr(0x0BF6_8968)?;
    let color = m.global_ptr(0x0BF6_9278)?;
    let receiver = m.global_ptr(0x0BF6_8970)?;
    let table = m.global_ptr(0x0BF6_3EE0)?;
    let target = if table != 0 {
        m.u64_at(table.checked_add(0x50).context("water scene slot")?)? as usize
    } else {
        0
    };
    let count = if receiver != 0 && target == m.global(0x062D_79C0) {
        Some(receiver.checked_add(0x30e8).context("water tile queue")?)
    } else {
        None
    };
    let tiles = count.map(|at| m.u32_at(at)).transpose()?;
    let inputs = || {
        format!(
            "wait={wait} ticket={ticket:#x} receiver={receiver:#x} target={target:#x} tiles={tiles:?} color={color:#x}"
        )
    };
    if wait {
        let env = super::services::job_env()?;
        // 011F3230 installs the 00220730 visitor, not the general
        // 0023F890 dispatcher. In particular code 1 must stay code 1.
        let declarations = super::water_wait_inputs::declare(m, |key, range, raw| {
            super::services::with_job_recording(&mut |rec| {
                // SAFETY: the visitor checked the title resource registration.
                unsafe {
                    sv_prim::startup_resource_access::declare_visitor_engine(
                        env.image,
                        rec,
                        key as usize,
                        range,
                        (raw & 31) as u16,
                        ((raw >> 5) & 1) as u8,
                    )?;
                }
                Ok(())
            })
        });
        let receipt = super::water_wet_record::consume(m, env.image, ticket);
        if declarations.is_err() || receipt.is_err() {
            let wet = super::water_batch::inspect(m, env.image);
            anyhow::bail!(
                "water scene needs 065125D1 epoch wait, {} declarations={declarations:?} receipt={receipt:?} current inputs={wet:?}",
                inputs()
            );
        }
    }
    let count = count.with_context(|| format!("unowned water scene 0651270F, {}", inputs()))?;
    ensure!(
        tiles == Some(0),
        "water scene needs 062D7C86 tile passes, {}",
        inputs()
    );
    m.put_u32(count, 0)?;
    super::water_row_grid::declare(m, tls, emit)?;
    Ok(receiver)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    const TLS: usize = 0x10000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (va, table, n, count, factor) in [
            (BASES[0], 0x20000, -3i32, 2, 4.0),
            (BASES[1], 0x30000, 5, 3, 7.0),
        ] {
            m.put_u64(m.g(va), table as u64)?;
            m.put_u32(m.g(va) + 8, 8)?;
            m.put_u32(m.g(va) + 0x10, n as u32)?;
            m.put_u32(table + 0xc, count)?;
            m.put_f32(table + (count as usize - 1) * 4, factor)?;
        }
        for (va, bits) in [
            (0x0BF5_F360, 11),
            (0x0BF5_F320, 22),
            (0x0BF5_F388, 33),
            (0x0BF5_F31C, 44),
            (0x0E79_9610, 0x8000_0000),
            (0x0BF6_D580, 2f32.to_bits()),
            (0x0BF6_D590, 55),
            (0x0BF6_D5A0, 4f32.to_bits()),
            (0x0BF6_D5B0, 66),
            (0x0BF6_D5C0, 0xdead_beef),
        ] {
            m.put_u32(m.g(va), bits)?;
        }
        Ok(m)
    }

    #[test]
    fn split_row_selectors_preserve_neighbor_words_and_dirty_bits() -> Result<()> {
        let words = [
            0,
            (35.0 / (5.0 * TAU)).to_bits(),
            0,
            0,
            11,
            22,
            33,
            0,
            0,
            (-3.0 * TAU / -12.0).to_bits(),
            0,
            44,
            (2147483648.0f32 * 0.001 * 2.0).to_bits(),
            55,
            0.25f32.to_bits(),
            66,
            0xdead_beef,
        ];
        for stack in 0..=3 {
            let mut m = fixture()?;
            let mut t = BindTables::new(true);
            m.put_u8(TLS - tls::STACK, stack)?;
            m.put_u8(TLS - tls::LANE, 1)?;
            let base = m.g(ROWS);
            m.write(base, &[0xaa; STRIDE * CELLS])?;
            let masks = m.g(DIRTY_MASKS);
            for i in 0..15 {
                m.put_u32(masks + i * 4, 0x8000_0040)?;
            }
            publish(&mut m, TLS, &mut t)?;
            for row in 0..CELLS {
                for (i, &word) in words.iter().enumerate() {
                    let written = match stack {
                        1 => row == 2,
                        3 => row == if i < 12 { 0 } else { 4 },
                        _ => true,
                    };
                    assert_eq!(
                        m.u32_at(base + row * STRIDE + i * 4)?,
                        if written { word } else { 0xaaaa_aaaa }
                    );
                }
            }
            for i in 0..15 {
                let bit = if stack == 1 && i % CELLS != 2 {
                    0
                } else {
                    0x1000
                };
                assert_eq!(m.u32_at(masks + i * 4)?, 0x8000_0040 | bit);
            }
            assert!(t.gfx.frame_dirty_worker && t.compute.unwrap().frame_dirty_worker);
        }
        Ok(())
    }

    #[test]
    fn signed_index_traps_but_zero_divisors_follow_float_arithmetic() -> Result<()> {
        let mut m = fixture()?;
        assert_eq!(scale(&m, BASES[0])?, (-3.0, -12.0));
        m.put_u32(m.g(BASES[0]) + 8, u32::MAX)?;
        assert!(scale(&m, BASES[0]).is_err());
        m.put_u32(m.g(BASES[0]) + 8, 3)?;
        m.put_u32(0x2000c, 4)?;
        assert!(scale(&m, BASES[0]).is_err());
        m.put_u32(0x2000c, 2)?;
        m.put_u32(m.g(BASES[0]) + 0x10, 0)?;
        m.put_u32(m.g(0x0BF6_D5A0), 0)?;
        publish(&mut m, TLS, &mut BindTables::new(false))?;
        assert!(m.f32_at(m.g(ROWS) + 0x24)?.is_nan());
        assert_eq!(m.f32_at(m.g(ROWS) + 0x38)?, f32::INFINITY);
        Ok(())
    }
}
