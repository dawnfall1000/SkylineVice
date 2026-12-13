//! Ocean update selected by 061545E0 and both output arms of 00226870.
//! Resource pairs retain the semantic global VA and the exact engine record.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};

#[derive(Debug)]
pub(super) struct Ocean {
    pub(super) constants: [u8; 112],
    pub(super) dispatches: Vec<Dispatch>,
}

#[derive(Debug)]
pub(super) struct Dispatch {
    pub(super) variation: usize,
    pub(super) groups: [u32; 3],
    pub(super) sampled: Vec<(u32, usize)>,
    pub(super) storage: Vec<(u32, usize)>,
}

pub(super) fn select(
    m: &dyn TitleMemory,
    grid: usize,
    origin_word: u32,
    origin_byte: u8,
    primary: usize,
) -> Result<Ocean> {
    ensure!(
        grid != 0 && grid.checked_add(0x90).is_some(),
        "invalid ocean grid {grid:#x}"
    );
    let config = m.u64_at(grid)? as usize;
    ensure!(
        config != 0 && config.checked_add(0x50).is_some(),
        "invalid ocean config {config:#x}"
    );
    let float = |va| m.f32_at(m.global(va));
    let count = m.u32_at(config + 0xC)? as i32;
    let index = (m.u32_at(grid + 8)? as i32).min(count.wrapping_sub(1));
    let flags = m.u32_at(grid + 0xC)?;
    let width = m.u32_at(grid + 0x10)?;
    let height = m.u32_at(grid + 0x14)?;

    // 0615461D..061546C9 publishes 0x70 bytes to [0B17757E].
    // Leave the unused stack padding zero, including the optional vector
    // when the configuration supplies more than one entry.
    let mut constants = [0; 112];
    let mut time = (origin_word & 0x0FFF_FFFF) as f32;
    if count < 2 {
        time *= float(0x09C7_D544)?;
    }
    constants[..4].copy_from_slice(&time.to_le_bytes());
    constants[4..8].copy_from_slice(&index.to_le_bytes());
    let scale = float(0x0E79_961C)? * float(0x09C7_DDC8)?;
    constants[8..12].copy_from_slice(&scale.to_le_bytes());
    constants[12..16].copy_from_slice(&flags.to_le_bytes());
    m.read(config, &mut constants[0x10..0x60])?;
    if count <= 1 {
        // VSHUFPS 0xE1 reverses the low pair before VMULPS.
        let x = float(0x0B3B_DA68)? * float(0x09AA_B3D0)?;
        let y = float(0x0B3B_DA64)? * float(0x09AA_B3D4)?;
        constants[0x60..0x64].copy_from_slice(&x.to_le_bytes());
        constants[0x64..0x68].copy_from_slice(&y.to_le_bytes());
        constants[0x68..0x6C].copy_from_slice(&float(0x0B3B_DA6C)?.to_le_bytes());
    }

    let record = |offset: usize| -> Result<usize> { Ok(m.u64_at(grid + offset)? as usize) };
    let square = [width >> 4, width >> 4, 1];
    let mut dispatches = Vec::with_capacity(4);
    if origin_byte != 0 || flags != 0 {
        dispatches.push(Dispatch {
            variation: 0,
            groups: square,
            sampled: vec![(0x0B17_757C, m.global_ptr(0x0B17_75F0)?)],
            storage: vec![(0x0B17_7588, record(0x28)?)],
        });
    }
    dispatches.push(Dispatch {
        variation: 1,
        groups: [1, height, 1],
        sampled: vec![(0x0B17_757A, record(0x20)?)],
        storage: vec![(0x0B17_7580, record(0x48)?), (0x0B17_7582, record(0x68)?)],
    });
    dispatches.push(Dispatch {
        variation: 2,
        groups: [width, 1, 1],
        sampled: vec![(0x0B17_7572, record(0x38)?), (0x0B17_7574, record(0x58)?)],
        storage: vec![(0x0B17_7584, record(0x40)?), (0x0B17_7586, record(0x60)?)],
    });
    // 0249E759..768 passes a null primary. 00226B04 then selects CS729,
    // replacing the previous dispatch's 0B177586 binding for this pass.
    let (variation, storage) = if primary == 0 {
        (
            4,
            vec![(0x0B17_7586, record(0x78)?), (0x0B17_758A, record(0x88)?)],
        )
    } else {
        (3, vec![(0x0B17_758A, primary)])
    };
    dispatches.push(Dispatch {
        variation,
        groups: square,
        sampled: vec![(0x0B17_7576, record(0x30)?), (0x0B17_7578, record(0x50)?)],
        storage,
    });
    Ok(Ocean {
        constants,
        dispatches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const GRID: usize = 0x20000;
    const CONFIG: usize = 0x30000;

    fn setup(count: u32, flags: u32) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(GRID, CONFIG as u64)?;
        m.write(CONFIG, &[0xA5; 80])?;
        m.put_u32(CONFIG + 12, count)?;
        m.put_u32(GRID + 8, 8)?;
        m.put_u32(GRID + 12, flags)?;
        m.put_u32(GRID + 16, 65)?;
        m.put_u32(GRID + 20, 32)?;
        for offset in (0x20..0x70).step_by(8) {
            m.put_u64(GRID + offset, 0x10000 + offset as u64)?;
        }
        m.put_u64(m.g(0x0B17_75F0), 0x9999)?;
        m.put_f32(m.g(0x09C7_D544), 0.5)?;
        m.put_f32(m.g(0x0E79_961C), 3.0)?;
        m.put_f32(m.g(0x09C7_DDC8), 0.25)?;
        m.put_f32(m.g(0x0B3B_DA68), 2.0)?;
        m.put_f32(m.g(0x0B3B_DA64), 3.0)?;
        m.put_f32(m.g(0x0B3B_DA6C), 5.0)?;
        m.put_f32(m.g(0x09AA_B3D0), 7.0)?;
        m.put_f32(m.g(0x09AA_B3D4), 11.0)?;
        Ok(m)
    }

    #[test]
    fn single_config_scales_masked_time_and_swaps_vector_lanes() -> Result<()> {
        let m = setup(1, 0x80)?;
        let ocean = select(&m, GRID, 0xF000_0009, 0, 0xAAAA)?;
        let mut expected = [0; 112];
        expected[0..4].copy_from_slice(&4.5f32.to_le_bytes());
        expected[8..12].copy_from_slice(&0.75f32.to_le_bytes());
        expected[12] = 0x80;
        m.read(CONFIG, &mut expected[16..96])?;
        expected[96..100].copy_from_slice(&14f32.to_le_bytes());
        expected[100..104].copy_from_slice(&33f32.to_le_bytes());
        expected[104..108].copy_from_slice(&5f32.to_le_bytes());
        assert_eq!(ocean.constants, expected);
        assert_eq!(ocean.dispatches[0].variation, 0);
        Ok(())
    }

    #[test]
    fn ordered_dispatches_retain_both_axes_and_each_record() -> Result<()> {
        let m = setup(2, 0)?;
        let ocean = select(&m, GRID, 0xA000_0009, 1, 0xAAAA)?;
        assert_eq!(&ocean.constants[..4], &9f32.to_le_bytes());
        assert_eq!(&ocean.constants[4..8], &1i32.to_le_bytes());
        assert_eq!(&ocean.constants[96..], &[0; 16]);
        let d = ocean.dispatches;
        assert_eq!(
            d.iter()
                .map(|p| (p.variation, p.groups))
                .collect::<Vec<_>>(),
            [
                (0, [4, 4, 1]),
                (1, [1, 32, 1]),
                (2, [65, 1, 1]),
                (3, [4, 4, 1])
            ]
        );
        assert_eq!(d[0].sampled, [(0xB17757C, 0x9999)]);
        assert_eq!(d[0].storage, [(0xB177588, 0x10028)]);
        assert_eq!(d[1].sampled, [(0xB17757A, 0x10020)]);
        assert_eq!(d[1].storage, [(0xB177580, 0x10048), (0xB177582, 0x10068)]);
        assert_eq!(d[2].sampled, [(0xB177572, 0x10038), (0xB177574, 0x10058)]);
        assert_eq!(d[2].storage, [(0xB177584, 0x10040), (0xB177586, 0x10060)]);
        assert_eq!(d[3].sampled, [(0xB177576, 0x10030), (0xB177578, 0x10050)]);
        assert_eq!(d[3].storage, [(0xB17758A, 0xAAAA)]);
        Ok(())
    }

    #[test]
    fn no_refresh_skips_only_first_dispatch_and_index_is_signed() -> Result<()> {
        let mut m = setup(3, 0)?;
        m.put_u32(GRID + 8, (-2i32) as u32)?;
        let ocean = select(&m, GRID, 4, 0, 0xAAAA)?;
        assert_eq!(&ocean.constants[4..8], &(-2i32).to_le_bytes());
        assert_eq!(ocean.dispatches.len(), 3);
        assert_eq!(ocean.dispatches[0].variation, 1);
        Ok(())
    }

    #[test]
    fn null_primary_selects_grid_outputs_only_for_the_final_dispatch() -> Result<()> {
        let mut m = setup(2, 1)?;
        m.put_u64(GRID + 0x78, 0x10078)?;
        m.put_u64(GRID + 0x88, 0x10088)?;
        let primary = select(&m, GRID, 4, 0, 0xAAAA)?;
        let alternate = select(&m, GRID, 4, 0, 0)?;
        assert_eq!(alternate.constants, primary.constants);
        assert_eq!(alternate.dispatches.len(), 4);
        for i in 0..3 {
            let a = &alternate.dispatches[i];
            let p = &primary.dispatches[i];
            assert_eq!((a.variation, a.groups), (p.variation, p.groups));
            assert_eq!(a.sampled, p.sampled);
            assert_eq!(a.storage, p.storage);
        }
        let last = &alternate.dispatches[3];
        assert_eq!((last.variation, last.groups), (4, [4, 4, 1]));
        assert_eq!(last.sampled, primary.dispatches[3].sampled);
        assert_eq!(last.storage, [(0xB177586, 0x10078), (0xB17758A, 0x10088)]);
        assert!(select(&m, usize::MAX - 0x88, 4, 0, 0).is_err());
        Ok(())
    }
}
