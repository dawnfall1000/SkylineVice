//! Primary model list in 063F6350 and the geometry/material join passed
//! through 06411A80 to 064060F0. Material and budget selection follow this step.
use super::rt_parts::DrawSet;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) model: usize,
    pub(crate) ordinal: u16,
    pub(crate) bone: u8,
    /// Geometry ordinal within this model, independent of the material index.
    pub(crate) index: u16,
    pub(crate) material: usize,
    pub(crate) geometry: usize,
}

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT model base at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("RT model offset overflow")?;
    address
        .checked_add(width - 1)
        .context("RT model read overflow")?;
    Ok(address)
}

fn pointer(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = field(base, offset, 8)?;
    let value = mem.u64_at(address)? as usize;
    ensure!(value != 0, "null RT model pointer at {address:#x}");
    Ok(value)
}

pub(crate) fn candidates(
    mem: &dyn TitleMemory,
    scene: usize,
    set: &DrawSet,
) -> Result<Vec<Candidate>> {
    let mut out = Vec::new();
    if set.count == 0 {
        return Ok(out);
    }
    let mask = (mem.u32_at(field(scene, 0xf0, 4)?)? >> 8) as u8;
    let models = pointer(mem, set.set, 0)?;
    for ordinal in 0..set.count {
        let model = pointer(mem, models, 8 * usize::from(ordinal))?;
        if mem.u8_at(field(model, 0x34, 1)?)? & mask == 0 {
            continue;
        }
        let count = mem.u16_at(field(model, 0x36, 2)?)?;
        if count == 0 {
            continue;
        }
        let bone = mem.u8_at(field(model, 0x33, 1)?)?;
        let geometries = pointer(mem, model, 8)?;
        let mapping = pointer(mem, model, 0x20)?;
        let material_count = mem.u16_at(field(set.materials, 24, 2)?)?;
        let materials = pointer(mem, set.materials, 16)?;
        for index in 0..count {
            let i = usize::from(index);
            let slot = mem.u16_at(field(mapping, 2 * i, 2)?)?;
            ensure!(
                slot < material_count,
                "RT model {model:#x} geometry {index} material {slot} outside {material_count} entries"
            );
            out.push(Candidate {
                model,
                ordinal,
                bone,
                index,
                material: pointer(mem, materials, 8 * usize::from(slot))?,
                geometry: pointer(mem, geometries, 8 * i)?,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x10000;
    const MODEL: usize = 0x20000;
    const SET: DrawSet = DrawSet {
        drawable: 0x30000,
        materials: 0x40000,
        set: 0x50000,
        level: 2,
        count: 1,
    };

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(SCENE + 0xf0, 0xffff_80ff)?;
        m.put_u64(SET.set, 0x51000)?;
        m.put_u64(0x51000, MODEL as u64)?;
        m.put_u8(MODEL + 0x34, 0x80)?;
        Ok(m)
    }

    #[test]
    fn masked_and_empty_models_do_not_touch_materials() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(MODEL + 0x34, 1)?;
        assert!(candidates(&m, SCENE, &SET)?.is_empty());
        m.put_u8(MODEL + 0x34, 0x80)?;
        m.write(MODEL + 0x36, &0u16.to_le_bytes())?;
        assert!(candidates(&m, SCENE, &SET)?.is_empty());
        Ok(())
    }

    #[test]
    fn geometry_order_survives_material_remapping_and_repeated_models() -> Result<()> {
        let mut m = fixture()?;
        let set = DrawSet { count: 2, ..SET };
        m.put_u64(0x51008, MODEL as u64)?;
        m.put_u8(MODEL + 0x33, 0xfe)?;
        m.write(MODEL + 0x36, &2u16.to_le_bytes())?;
        m.put_u64(MODEL + 8, 0x60000)?;
        m.put_u64(0x60000, 0x61000)?;
        m.put_u64(0x60008, 0x62000)?;
        m.put_u64(MODEL + 0x20, 0x70000)?;
        m.write(0x70000, &[1, 0, 0, 0])?;
        m.put_u64(SET.materials + 16, 0x80000)?;
        m.write(SET.materials + 24, &2u16.to_le_bytes())?;
        m.put_u64(0x80000, 0x81000)?;
        m.put_u64(0x80008, 0x82000)?;
        let a = Candidate {
            model: MODEL,
            ordinal: 0,
            bone: 0xfe,
            index: 0,
            material: 0x82000,
            geometry: 0x61000,
        };
        let b = Candidate {
            index: 1,
            material: 0x81000,
            geometry: 0x62000,
            ..a
        };
        assert_eq!(
            candidates(&m, SCENE, &set)?,
            [
                a,
                b,
                Candidate { ordinal: 1, ..a },
                Candidate { ordinal: 1, ..b }
            ]
        );
        m.write(0x70002, &2u16.to_le_bytes())?;
        assert!(
            candidates(&m, SCENE, &set)
                .unwrap_err()
                .to_string()
                .contains("outside")
        );
        m.write(0x70002, &0u16.to_le_bytes())?;
        m.put_u64(0x60008, 0)?;
        assert!(candidates(&m, SCENE, &set).is_err());
        Ok(())
    }

    #[test]
    fn empty_set_needs_no_memory_and_wrapping_read_fails() -> Result<()> {
        let m = FakeMemory::default();
        let empty = DrawSet { count: 0, ..SET };
        assert!(candidates(&m, 0, &empty)?.is_empty());
        assert!(field(usize::MAX - 2, 0, 8).is_err());
        assert!(field(usize::MAX - 2, 8, 1).is_err());
        Ok(())
    }
}
