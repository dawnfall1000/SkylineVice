//! Ordinary bit-19 shadow casters, 06345E5C -> 01F1E950.
use super::TitleMemory;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Selection {
    pub selector: u32,
    pub near: Option<Near>,
}

#[derive(Clone, Copy, Debug)]
struct Space {
    rows: [[f32; 4]; 4],
    camera: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Near {
    space: Space,
    array: usize,
    count: u32,
    lane: usize,
}

impl Space {
    fn capture(m: &dyn TitleMemory, obj: usize) -> Result<Self> {
        let mut rows = super::depth_transform::read_matrix(m, obj + 0x40)?;
        let packed = rows[3][3].to_bits();
        rows[3][0] = f32::from(packed as i16).mul_add(32., rows[3][0]);
        rows[3][1] = f32::from((packed >> 16) as i16).mul_add(32., rows[3][1]);
        let bank = m.u32_at(m.global(0xe6b6fec))? as i32;
        let at = m
            .global(0xdcc8350 + 0xf0)
            .checked_add_signed(bank as isize * 0x730)
            .context("spatial camera bank")?;
        let camera = [m.f32_at(at)?, m.f32_at(at + 4)?, m.f32_at(at + 8)?];
        Ok(Self { rows, camera })
    }

    // 01F1EA15..EB0D and 06347DB0 share this world-space AABB test.
    fn distance(&self, m: &dyn TitleMemory, at: usize) -> Result<(f32, [f32; 3], [f32; 3])> {
        let mut center = [0.; 3];
        let mut radius = [0.; 3];
        for i in 0..3 {
            let lo = m.f32_at(at + 4 * i)?;
            let hi = m.f32_at(at + 16 + 4 * i)?;
            center[i] = (lo + hi) * 0.5;
            radius[i] = (hi - lo) * 0.5;
        }
        let mut lo = [0.; 3];
        let mut hi = [0.; 3];
        let mut squared = 0.;
        for i in 0..3 {
            let mut c = self.rows[3][i];
            let mut r = 0.;
            for j in 0..3 {
                c = center[j].mul_add(self.rows[j][i], c);
                r = radius[j].mul_add(self.rows[j][i].abs(), r);
            }
            lo[i] = c - r;
            hi[i] = c + r;
            let delta = (-0.5_f32).mul_add(lo[i] + hi[i], self.camera[i]);
            let d = 0.5_f32.mul_add(lo[i] - hi[i], delta.abs()).max(0.);
            squared += d * d;
        }
        Ok((squared.sqrt(), lo, hi))
    }
}

impl Near {
    fn capture(m: &dyn TitleMemory, tls: usize, component: usize, space: Space) -> Result<Self> {
        let count = m.u32_at(component + 0x14)?;
        let array = m.u64_at(component + 0x18)? as usize;
        let lane = usize::from(m.u8_at(tls - 0x144)?) + usize::from(m.u8_at(tls - 0x3f8)?);
        Ok(Self {
            space,
            array,
            count,
            lane,
        })
    }

    fn effect_override(m: &dyn TitleMemory, material: usize) -> Result<bool> {
        if m.u8_at(m.global(0xbf13bd0))? != 1 {
            return Ok(false);
        }
        let effect = m.u64_at(material)? as usize;
        let params = m.u64_at(effect + 0xc98)? as usize;
        let count = m.u8_at(params + 0xb)?;
        if count == 0 {
            return Ok(false);
        }
        let entries = params + 8 + usize::from(m.u16_at(params + 0x16)?);
        for i in 0..usize::from(count) {
            if m.u32_at(entries + 8 * i)? & !3 == 0x4f4055a4 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// 06347DB0 returns (force mode zero, advance flagged geometry).
    pub(crate) fn geometry(
        &self,
        m: &dyn TitleMemory,
        material_index: u16,
        model: usize,
        index: u16,
        material: usize,
    ) -> Result<(bool, bool)> {
        let bounds = m.u64_at(model + 0x18)? as usize;
        if bounds == 0 {
            return Ok((false, false));
        }
        if Self::effect_override(m, material)? {
            return Ok((true, true));
        }
        ensure!(
            self.array != 0 && u32::from(material_index) < self.count,
            "near caster material={material_index} count={} array={:x}",
            self.count,
            self.array
        );
        let kind = m.u32_at(self.array + 4 * usize::from(material_index))? as i32;
        ensure!(kind >= 0, "negative near caster type {kind}");
        let threshold = if kind < 5 {
            m.f32_at(m.global(0xbf13a90 + 4 * kind as u32))?
        } else {
            m.f32_at(m.global(0x9c7c040))?
        };
        let offset = if m.u16_at(model + 0x36)? >= 2 {
            (usize::from(index) + 1) * 32
        } else {
            0
        };
        let (distance, lo, hi) = self.space.distance(m, bounds + offset)?;
        if distance >= threshold || kind == 6 {
            return Ok((true, true));
        }
        if kind == 2 {
            for i in 0..2 {
                if hi[i] < m.f32_at(m.global(0xb400c70) + 4 * i)?
                    || lo[i] > m.f32_at(m.global(0xb400c80) + 4 * i)?
                {
                    return Ok((true, true));
                }
            }
        }
        Ok((
            m.f32_at(m.global(0xc0321b0) + 4 + 128 * self.lane)? != 0.,
            false,
        ))
    }
}

/// Return the draw-local selector, or None for the engine's no-draw result.
/// The caller retains its original selector and callback in TLS.
pub(super) fn select(m: &dyn TitleMemory, tls: usize, obj: usize) -> Result<Option<Selection>> {
    let slot = m.u32_at(obj + 0x100)? & 0x3f_ffff;
    ensure!(slot != 0x3f_ffff, "invalid spatial caster slot");
    let occupied = m.global_ptr(0xe758078)?;
    ensure!(occupied != 0, "missing spatial occupancy for slot={slot:x}");
    let byte = occupied
        .checked_add((slot >> 3) as usize)
        .context("spatial occupancy")?;
    ensure!(
        m.u8_at(byte)? & (1 << (slot & 7)) != 0,
        "unoccupied spatial slot={slot:x}"
    );
    let array = m.global_ptr(0xe758058)?;
    let stride = m.u32_at(m.global(0xe758060))?;
    ensure!(
        array != 0 && stride != 0,
        "missing spatial array for slot={slot:x}"
    );
    // 06345EA0 multiplies in eax before indexing the pointer table.
    let offset = slot.wrapping_mul(stride) as usize;
    let owner = m.u64_at(array.checked_add(offset).context("spatial owner slot")?)? as usize;
    ensure!(owner != 0, "missing spatial owner slot={slot:x}");
    ensure!(tls >= 0x1323, "missing spatial caster TLS");
    let skip = m.u8_at(tls - 0x10d3)?;
    let tag = m.u32_at(m.global(0xc14fffc))?;
    if tag <= 61 {
        let node = m.u64_at(owner + 0x10)? as usize;
        if node != 0 && m.u32_at(owner + 0x18 + (tag >> 5) as usize * 4)? & (1 << (tag & 31)) != 0 {
            // 0572EA20 returns the tag global. Other virtual type IDs
            // still need the remaining 01F1EC7D list walk.
            let component = m.u64_at(node)? as usize;
            let vt = m.u64_at(component)? as usize;
            let method = (m.u64_at(vt + 0x10)? as usize).wrapping_sub(m.global(0));
            let flags = m.u16_at(component + 8)?;
            let spatial = m.u8_at(tls - 0x1323)?;
            ensure!(
                method == 0x0572ea20,
                "spatial caster pending slot={slot:x} owner={owner:x} tag={tag} node={node:x} component={component:x} method={method:x} flags={flags:x} tls1323={spatial} tls10d3={skip}"
            );
            if spatial == 1 {
                let mut threshold = 0_f32;
                for i in 0..5 {
                    if flags & (4 << i) != 0 {
                        threshold = threshold.max(m.f32_at(m.global(0xbf13a90 + 4 * i))?);
                    }
                }
                let space = Space::capture(m, obj)?;
                if space.distance(m, owner + 0x30)?.0 < threshold {
                    let selector = m.u32_at(tls - 0x12d0)?;
                    ensure!(
                        selector == 3 && skip == 0,
                        "near spatial caster selector={selector} tls10d3={skip}"
                    );
                    let near = Near::capture(m, tls, component, space)?;
                    return Ok(Some(Selection {
                        selector,
                        near: Some(near),
                    }));
                }
            }
        }
    }
    // Without a matching component 01F1E9BC sets the distance threshold
    // to zero. Both the disabled test and a nonnegative distance reach
    // 01F1ED45, which either skips at 01F1EFDC or selects 4 at 01F1ED91.
    Ok((skip != 1).then_some(Selection {
        selector: 4,
        near: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJ: usize = 0x10000;
    const TLS: usize = 0x70000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJ + 0x100, 0xffc0_000b)?;
        m.put_u64(m.g(0xe758078), 0x20000)?;
        m.put_u8(0x20001, 8)?;
        m.put_u64(m.g(0xe758058), 0x30000)?;
        m.put_u32(m.g(0xe758060), 24)?;
        m.put_u64(0x30000 + 11 * 24, 0x40000)?;
        m.put_u32(m.g(0xc14fffc), 61)?;
        m.put_u64(0x40010, 0x50000)?;
        m.put_u32(0x4001c, 1 << 28)?;
        Ok(m)
    }

    #[test]
    fn untagged_uses_local_selector_and_only_one_skips() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(TLS - 0x12d0, 3)?;
        for (byte, expected) in [(0, Some(4)), (1, None), (2, Some(4))] {
            m.put_u8(TLS - 0x10d3, byte)?;
            assert_eq!(select(&m, TLS, OBJ)?.map(|s| s.selector), expected);
            assert_eq!(m.u32_at(TLS - 0x12d0)?, 3);
        }
        Ok(())
    }

    #[test]
    fn tag_requires_both_a_valid_id_and_a_list() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(0x4001c, u32::MAX)?;
        m.put_u64(0x50000, 0x60000)?;
        m.put_u64(0x60000, 0x80000)?;
        m.put_u64(0x80010, m.g(0x1234) as u64)?;
        m.put_u32(0x60008, 0x41)?;
        let error = select(&m, TLS, OBJ).unwrap_err().to_string();
        assert!(error.contains("tag=61 node=50000 component=60000 method=1234 flags=41"));
        m.put_u32(m.g(0xc14fffc), 62)?;
        assert_eq!(select(&m, TLS, OBJ)?.unwrap().selector, 4);
        m.put_u32(m.g(0xc14fffc), 61)?;
        m.put_u64(0x40010, 0)?;
        assert_eq!(select(&m, TLS, OBJ)?.unwrap().selector, 4);
        Ok(())
    }

    #[test]
    fn near_geometry_uses_material_threshold_world_bounds_and_lane() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(0xc14fffc), 41)?;
        m.put_u32(0x4001c, 1 << 9)?;
        m.put_u64(0x50000, 0x60000)?;
        m.put_u64(0x60000, 0x80000)?;
        m.put_u64(0x80010, m.g(0x0572ea20) as u64)?;
        m.put_u32(0x60008, 0xb)?;
        m.put_u32(0x60014, 2)?;
        m.put_u64(0x60018, 0x90000)?;
        m.put_u32(0x90004, 1)?;
        m.put_f32(m.g(0xbf13a94), 4.)?;
        m.put_u8(TLS - 0x1323, 1)?;
        m.put_u8(TLS - 0x144, 1)?;
        m.put_u8(TLS - 0x3f8, 2)?;
        m.put_u32(TLS - 0x12d0, 3)?;
        m.put_u32(OBJ + 0x7c, 0xffff_0001)?;
        for i in 0..3 {
            m.put_f32(OBJ + 0x40 + i * 20, 1.)?;
        }
        let camera = m.g(0xdcc8350 + 0xf0);
        m.put_f32(camera, 36.)?;
        m.put_f32(camera + 4, -32.)?;
        assert_eq!(select(&m, TLS, OBJ)?.unwrap().selector, 4);
        m.put_f32(0x40040, 1.)?;
        let s = select(&m, TLS, OBJ)?.unwrap();
        assert_eq!(s.selector, 3);
        let near = s.near.unwrap();
        let check = |m: &FakeMemory| near.geometry(m, 1, 0xa0000, 1, 0xc0000);
        assert_eq!(check(&m)?, (false, false));
        m.put_u64(0xa0018, 0xb0000)?;
        m.write(0xa0036, &2u16.to_le_bytes())?;
        assert_eq!(check(&m)?, (true, true));
        m.put_f32(0xb0050, 1.)?;
        assert_eq!(check(&m)?, (false, false));
        m.put_f32(m.g(0xc0321b0) + 4 + 128 * 3, 1.)?;
        assert_eq!(check(&m)?, (true, false));
        m.put_u32(0x90004, 2)?;
        m.put_f32(m.g(0xbf13a98), 4.)?;
        assert_eq!(check(&m)?, (true, true));
        m.put_f32(m.g(0xb400c74), -33.)?;
        m.put_f32(m.g(0xb400c80), 34.)?;
        assert_eq!(check(&m)?, (true, false));
        m.put_u8(m.g(0xbf13bd0), 1)?;
        m.put_u64(0xc0000, 0xd0000)?;
        m.put_u64(0xd0c98, 0xe0000)?;
        m.put_u8(0xe000b, 1)?;
        m.write(0xe0016, &32u16.to_le_bytes())?;
        m.put_u32(0xe0028, 0x4f4055a7)?;
        assert_eq!(check(&m)?, (true, true));
        Ok(())
    }

    #[test]
    fn missing_owner_never_becomes_a_skip() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(TLS - 0x10d3, 1)?;
        m.put_u64(0x30000 + 11 * 24, 0)?;
        assert!(select(&m, TLS, OBJ).is_err());
        m.put_u8(0x20001, 0)?;
        assert!(
            select(&m, TLS, OBJ)
                .unwrap_err()
                .to_string()
                .contains("unoccupied")
        );
        m.put_u32(OBJ + 0x100, u32::MAX)?;
        assert!(
            select(&m, TLS, OBJ)
                .unwrap_err()
                .to_string()
                .contains("invalid")
        );
        Ok(())
    }
}
