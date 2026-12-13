//! Type 82, 03162324..031629CE. The 0x30-byte work records carry input
//! textures but retain both destination wrappers for the later dispatch.
use super::water_view_constants;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use std::f32::consts::TAU;

#[derive(Debug, PartialEq)]
pub(super) struct Record {
    pub(super) size: i32,
    pub(super) second: i32,
    pub(super) scale: f32,
    pub(super) source: usize,
    pub(super) extra: Option<usize>,
    pub(super) output: usize,
    pub(super) view: usize,
}

fn texture(m: &dyn TitleMemory, va: u32) -> Result<usize> {
    let wrapper = m.global_ptr(va)?;
    if va == 0x0DA9_7B18 && wrapper == 0 {
        return m.global_ptr(0x0E76_9EF0);
    }
    ensure!(wrapper != 0, "missing water compute wrapper at {va:#x}");
    let at = wrapper
        .checked_add(8)
        .context("water compute wrapper overflow")?;
    Ok(m.u64_at(at)? as usize)
}

pub(super) fn records(m: &dyn TitleMemory) -> Result<Vec<Record>> {
    let mut out = Vec::with_capacity(7);
    for (base, source, extra, output, view) in [
        (
            0x0DC8_B0D0,
            0x0BF6_8D90,
            Some(0x0DC8_B150),
            0x0BF6_8E18,
            0x0BF6_8E00,
        ),
        (
            0x0DC8_B160,
            0x0BF6_8D98,
            Some(0x0DC8_B1E0),
            0x0BF6_8E20,
            0x0BF6_8E08,
        ),
        (
            0x0DC8_B1F0,
            0x0BF6_8DA0,
            Some(0x0DC8_B270),
            0x0BF6_8E28,
            0x0BF6_8E10,
        ),
        (0x0DC8_B3A0, 0x0DC8_B538, None, 0x0BF6_8E60, 0x0BF6_8E48),
    ] {
        let (_, product) = water_view_constants::scale(m, base)?;
        out.push(Record {
            size: m.u32_at(m.global(base) + 0x10)? as i32,
            second: m.u32_at(m.global(base) + 0x14)? as i32,
            scale: TAU / product,
            source: texture(m, source)?,
            extra: extra.map(|va| texture(m, va)).transpose()?,
            output: m.global_ptr(output)?,
            view: m.global_ptr(view)?,
        });
    }

    let mask = m.u32_at(m.global(0x0DC8_B848))?;
    for (bit, base, source, output, view) in [
        (1u32, 0x0BF6_E088, 0x0BF6_E140, 0x0BF6_8E80, 0x0BF6_8E70),
        (2, 0x0BF6_E1B4, 0x0BF6_E240, 0x0BF6_8E88, 0x0BF6_8E78),
        // vpermilps 4Eh swaps the two qwords for the final pair.
        (4, 0x0DA9_7ADC, 0x0DA9_7B18, 0x0BF6_8EA0, 0x0BF6_8E98),
    ] {
        if mask & bit == 0 {
            continue;
        }
        let at = m.global(base);
        out.push(Record {
            size: m.u32_at(at)? as i32,
            second: m.u32_at(at + 4)? as i32,
            scale: m.f32_at(at + 8)?,
            source: texture(m, source)?,
            extra: None,
            output: m.global_ptr(output)?,
            view: m.global_ptr(view)?,
        });
    }
    Ok(out)
}

impl Record {
    // 03162A50..03162AAA. Compute the product before the second
    // reciprocal so the division rounds exactly as in the producer.
    pub(super) fn constants(&self) -> [u32; 4] {
        [
            self.size as u32,
            self.scale.recip().to_bits(),
            (self.scale * self.size as f32).recip().to_bits(),
            0,
        ]
    }

    pub(super) fn groups(&self) -> [u32; 3] {
        let n = (self.size.wrapping_add(7) / 8) as u32;
        [n, n, 1]
    }
}

// Read-only, failure-path inventory. Never use a consumer observation
// as an earlier job's selection or as evidence of completion.
pub(super) fn inspect(m: &dyn TitleMemory, image: usize) -> Result<Vec<String>> {
    use super::{water_mips, water_placement};
    use crate::sched::row252_placement::{TransientKey, ViewRole, find_placed_transient};
    use crate::startup_prim_texfamily::resolve_backing;
    let programs = crate::startup_row181_rest::water_programs(image);
    let describe = |backing: usize| {
        if let Some(b) = resolve_backing(image, backing) {
            format!("{backing:#x}/{}:{:?}", b.generation, b.image.format)
        } else {
            match find_placed_transient(image as *const u8, TransientKey::Guest { backing }) {
                Ok(Some(p)) => format!(
                    "{backing:#x}/placed {} {:?} {}..{}",
                    p.generation, p.handle, p.first_pass, p.last_pass
                ),
                other => format!("{backing:#x}/{other:?}"),
            }
        }
    };
    Ok(records(m)?.into_iter().map(|r| {
        let root = r.view.checked_add(8).context("water view address")
            .and_then(|at| m.u64_at(at)).map(|b| b as usize);
        let output = root.as_ref().map(|&backing| {
            let storage = water_placement::wet_output(m, image, backing, r.output, r.view)
                .map(|v| (v.generation, v.format));
            (describe(backing),storage)
        });
        let wet_pipeline = programs.as_ref().map_err(|e| e.to_string()).and_then(|bank|
            bank.wet(r.extra.is_some()).map(|p| p.is_compute()).map_err(|e| e.to_string()));
        let chain = water_mips::plan(m, r.view).map(|p| p.into_iter().map(|d| {
            let pipeline = programs.as_ref().map_err(|e| e.to_string()).and_then(|bank|
                bank.mip(d.variation).map(|p| p.is_compute()).map_err(|e| e.to_string()));
            let views = root.as_ref().map(|&backing| {
                let read = water_placement::acquire(image, backing, d.sampled, ViewRole::Sampled, d.base);
                let mut failed = Vec::new();
                if let Err(e) = &read { failed.push(format!("source: {e:#}")); }
                for (j, &out) in d.outputs.iter().enumerate() {
                    let level = d.base + 1 + j as u32;
                    match water_placement::acquire(image, backing, out, ViewRole::Storage, level) {
                        Err(e) => failed.push(format!("mip {level}: {e:#}")),
                        Ok(v) if read.as_ref().is_ok_and(|s| s.generation != v.generation || s.image != v.image) =>
                            failed.push(format!("mip {level} changed generation")),
                        Ok(_) => {}
                    }
                }
                failed
            });
            (d.variation, pipeline, views)
        }).collect::<Vec<_>>());
        format!("{}x{} pass={} pipeline={wet_pipeline:?} groups={:?} source={} extra={:?} output={:#x}/{output:?} mip variants={chain:?}",
            r.size, r.second, 5 + u8::from(r.extra.is_some()), r.groups(),
            describe(r.source), r.extra.map(describe), r.output)
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn wetupdate_grid_and_packed_constants_use_first_dimension() {
        let r = Record {
            size: 33,
            second: 109,
            scale: 0.125,
            source: 0,
            extra: None,
            output: 0,
            view: 0,
        };
        assert_eq!(r.groups(), [5, 5, 1]);
        assert_eq!(
            r.constants(),
            [33, 8f32.to_bits(), (8f32 / 33.0).to_bits(), 0]
        );
    }

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (i, va) in [0x0DC8_B0D0, 0x0DC8_B160, 0x0DC8_B1F0, 0x0DC8_B3A0]
            .into_iter()
            .enumerate()
        {
            let table = 0x10000 + 0x100 * i;
            let base = m.g(va);
            m.put_u64(base, table as u64)?;
            m.put_u32(base + 8, 2)?;
            m.put_u32(base + 0x10, 4 + i as u32)?;
            m.put_u32(base + 0x14, (-8 - i as i32) as u32)?;
            m.put_u32(table + 0xc, 2)?;
            m.put_f32(table + 4, 0.5 + i as f32)?;
        }
        for (i, va) in [0x0BF6_E088, 0x0BF6_E1B4, 0x0DA9_7ADC]
            .into_iter()
            .enumerate()
        {
            let base = m.g(va);
            m.put_u32(base, 8 + i as u32)?;
            m.put_u32(base + 4, (-12 - i as i32) as u32)?;
            m.put_f32(base + 8, -0.5 - i as f32)?;
        }
        for (i, va) in [
            0x0BF6_8D90,
            0x0BF6_8D98,
            0x0BF6_8DA0,
            0x0DC8_B538,
            0x0BF6_E140,
            0x0BF6_E240,
            0x0DA9_7B18,
            0x0DC8_B150,
            0x0DC8_B1E0,
            0x0DC8_B270,
        ]
        .into_iter()
        .enumerate()
        {
            let wrapper = 0x20000 + i * 0x100;
            m.put_u64(m.g(va), wrapper as u64)?;
            m.put_u64(wrapper + 8, 100 + i as u64)?;
        }
        for (i, va) in [
            0x0BF6_8E18,
            0x0BF6_8E20,
            0x0BF6_8E28,
            0x0BF6_8E60,
            0x0BF6_8E80,
            0x0BF6_8E88,
            0x0BF6_8EA0,
            0x0BF6_8E00,
            0x0BF6_8E08,
            0x0BF6_8E10,
            0x0BF6_8E48,
            0x0BF6_8E70,
            0x0BF6_8E78,
            0x0BF6_8E98,
        ]
        .into_iter()
        .enumerate()
        {
            m.put_u64(m.g(va), 200 + i as u64)?;
        }
        Ok(m)
    }

    #[test]
    fn all_masks_preserve_record_order_and_selected_scales() -> Result<()> {
        let mut m = fixture()?;
        for mask in 0u32..8 {
            m.put_u32(m.g(0x0DC8_B848), mask)?;
            let actual = records(&m)?;
            let mut expected = Vec::new();
            for i in 0usize..7 {
                if i >= 4 && mask & (1u32 << (i - 4)) == 0 {
                    continue;
                }
                let size = 4 + i as i32;
                expected.push(Record {
                    size,
                    second: -8 - i as i32,
                    scale: if i < 4 {
                        TAU / (size as f32 * (0.5 + i as f32))
                    } else {
                        3.5 - i as f32
                    },
                    source: 100 + i,
                    extra: (i < 3).then_some(107 + i),
                    output: 200 + i,
                    view: 207 + i,
                });
            }
            assert_eq!(actual, expected, "mask {mask}");
        }
        Ok(())
    }

    #[test]
    fn final_fallback_is_direct_and_only_for_an_absent_wrapper() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(0x0DC8_B848), 4)?;
        m.put_u64(m.g(0x0E76_9EF0), 0x30000)?;
        m.put_u64(0x20608, 0)?;
        assert_eq!(records(&m)?[4].source, 0);
        m.put_u64(m.g(0x0DA9_7B18), 0)?;
        assert_eq!(records(&m)?[4].source, 0x30000);
        m.put_u64(m.g(0x0BF6_E140), 0)?;
        assert_eq!(records(&m)?.len(), 5);
        m.put_u32(m.g(0x0DC8_B848), 1)?;
        assert!(records(&m).is_err());
        Ok(())
    }
}
