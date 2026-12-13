//! Single-layer 2D water maps, ELF 03162BCC and 03162E1A..031630C9.
//! The im FastMipMaps selector (107, 8CBEA8C4) orders CS16..31 by
//! component count, then number of output levels.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const COMPONENTS: u32 = 0x09E8_D0F4;

#[derive(Debug)]
pub(super) struct Dispatch {
    pub(super) base: u32,
    pub(super) levels: u32,
    pub(super) variation: u32,
    pub(super) groups: [u32; 3],
    pub(super) sampled: usize,
    pub(super) outputs: Vec<usize>,
    pub(super) constants: [f32; 4],
}

fn span(address: usize, bytes: usize) -> Result<usize> {
    ensure!(
        address >= 0x10000 && address.checked_add(bytes).is_some(),
        "invalid water mip range {address:#x}+{bytes:#x}"
    );
    Ok(address)
}

fn record(m: &dyn TitleMemory, table: usize, index: u32) -> Result<usize> {
    // The smaller u16 extent bounds every mip index to 0..=15.
    let offset = index as usize * 8;
    span(table, offset + 8)?;
    span(m.u64_at(table + offset)? as usize, 8)
        .with_context(|| format!("water mip {index} record in table {table:#x}"))
}

pub(super) fn plan(m: &dyn TitleMemory, view: usize) -> Result<Vec<Dispatch>> {
    span(view, 0x50)?;
    let texture = span(m.u64_at(view + 8)? as usize, 0x43)?;
    let width = u32::from(m.u16_at(texture + 0x38)?);
    let height = u32::from(m.u16_at(texture + 0x3A)?);
    let layers = m.u16_at(texture + 0x3C)?;
    let kind = m.u8_at(texture + 0x3E)?;
    let format = m.u8_at(texture + 0x3F)? as i8;
    let mips = u32::from(m.u8_at(texture + 0x42)?);
    ensure!(
        kind == 1 && layers == 1,
        "unsupported water mip kind {kind}, layers {layers}"
    );
    ensure!(
        width > 0 && height > 0 && mips > 0,
        "invalid water mip shape {width}x{height}, levels {mips}"
    );
    ensure!(format > 0, "invalid water mip format {format}");
    let max = width.min(height).ilog2();
    let total = (mips - 1).min(max);
    if total == 0 {
        return Ok(Vec::new());
    }

    let offset = 4 * (format as usize - 1);
    let table = span(m.global(COMPONENTS), offset + 4)?;
    let components = m.u32_at(table + offset)?;
    ensure!(
        (1..=4).contains(&components),
        "water mip format {format} has {components} components"
    );
    let sampled = m.u64_at(view + 0x38)? as usize;
    let outputs = m.u64_at(view + 0x48)? as usize;
    let mut dispatches = Vec::new();
    let mut base = 0;
    while base < total {
        let mut levels = (total - base).min(4);
        // Stock leaves room for the last four levels using the physical
        // extent limit, even when the requested chain stops earlier.
        let threshold = max.wrapping_sub(3);
        if base + levels != total && base + levels >= threshold {
            levels = threshold.wrapping_sub(1 + base);
        }
        ensure!(
            (1..=4).contains(&levels) && levels <= total - base,
            "invalid water mip dispatch base={base} levels={levels} total={total}"
        );
        let w = width >> base;
        let h = height >> base;
        let groups = [w >> 4, h >> 4, 1];
        ensure!(
            groups[0] != 0 && groups[1] != 0,
            "empty water mip dispatch at {base}: {w}x{h}"
        );
        dispatches.push(Dispatch {
            base,
            levels,
            variation: (components - 1) * 4 + levels - 1,
            groups,
            sampled: record(m, sampled, base)?,
            outputs: (1..=levels)
                .map(|j| record(m, outputs, base + j))
                .collect::<Result<_>>()?,
            constants: [
                ((w >> 1) as f32).recip(),
                ((h >> 1) as f32).recip(),
                base as f32,
                0.0,
            ],
        });
        base += levels;
    }
    Ok(dispatches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const VIEW: usize = 0x10000;
    const TEXTURE: usize = 0x20000;

    fn fixture(width: u16, height: u16, mips: u8) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(VIEW + 8, TEXTURE as u64)?;
        m.put_u64(VIEW + 0x38, 0x30000)?;
        m.put_u64(VIEW + 0x48, 0x40000)?;
        m.write(TEXTURE + 0x38, &width.to_le_bytes())?;
        m.write(TEXTURE + 0x3A, &height.to_le_bytes())?;
        m.write(TEXTURE + 0x3C, &[1, 0, 1, 3])?;
        m.put_u8(TEXTURE + 0x42, mips)?;
        m.put_u32(m.g(COMPONENTS) + 8, 3)?;
        for i in 0..16 {
            m.put_u64(0x30000 + 8 * i, 0x50000 + i as u64 * 32)?;
            m.put_u64(0x40000 + 8 * i, 0x60000 + i as u64 * 32)?;
        }
        Ok(m)
    }

    #[test]
    fn dispatches_use_source_mip_and_consecutive_destinations() -> Result<()> {
        let m = fixture(256, 256, 9)?;
        let jobs = plan(&m, VIEW)?;
        assert_eq!(jobs.len(), 2);
        for (i, job) in jobs.iter().enumerate() {
            assert_eq!((job.base, job.levels, job.variation), (4 * i as u32, 4, 11));
            assert_eq!(job.sampled, 0x50000 + 128 * i);
            assert_eq!(
                job.outputs,
                [0x60020, 0x60040, 0x60060, 0x60080].map(|p| p + 128 * i)
            );
        }
        assert_eq!(jobs[0].groups, [16, 16, 1]);
        assert_eq!(jobs[1].groups, [1, 1, 1]);
        assert_eq!(jobs[1].constants, [0.125, 0.125, 4.0, 0.0]);
        Ok(())
    }

    #[test]
    fn reserves_final_four_levels_and_clamps_to_smaller_axis() -> Result<()> {
        for (w, levels) in [(512, 10), (1025, 15)] {
            let m = fixture(w, 512, levels)?;
            let jobs = plan(&m, VIEW)?;
            let shape: Vec<_> = jobs
                .iter()
                .map(|d| (d.base, d.levels, d.variation))
                .collect();
            assert_eq!(shape, [(0, 4, 11), (4, 1, 8), (5, 4, 11)]);
            assert_eq!(jobs[1].outputs, [0x600A0]);
            assert_eq!(jobs[2].sampled, 0x500A0);
            assert_eq!(
                jobs[0].constants,
                [1.0 / f32::from(w >> 1), 1.0 / 256.0, 0.0, 0.0]
            );
        }
        Ok(())
    }

    #[test]
    fn no_work_needs_no_views_and_invalid_inputs_are_refused() -> Result<()> {
        for (width, mips) in [(1, 8), (512, 1)] {
            let mut m = fixture(width, 256, mips)?;
            m.put_u64(VIEW + 0x38, 0)?;
            m.put_u64(VIEW + 0x48, 0)?;
            assert!(plan(&m, VIEW)?.is_empty());
        }
        for (offset, value) in [(0x3C, 2), (0x3E, 2), (0x3F, 0), (0x3F, 0xFF), (0x42, 0)] {
            let mut m = fixture(256, 256, 9)?;
            m.put_u8(TEXTURE + offset, value)?;
            assert!(plan(&m, VIEW).is_err());
        }
        for width in [0, 15] {
            assert!(plan(&fixture(width, 256, 4)?, VIEW).is_err());
        }
        for components in [0, 5] {
            let mut m = fixture(256, 256, 9)?;
            m.put_u32(m.g(COMPONENTS) + 8, components)?;
            assert!(plan(&m, VIEW).is_err());
        }
        for address in [VIEW + 8, VIEW + 0x38, VIEW + 0x48, 0x30020, 0x40040] {
            let mut m = fixture(256, 256, 9)?;
            m.put_u64(address, 0)?;
            assert!(plan(&m, VIEW).is_err());
        }
        assert!(plan(&FakeMemory::default(), usize::MAX).is_err());
        Ok(())
    }
}
