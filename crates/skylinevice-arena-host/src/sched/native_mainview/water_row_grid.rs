//! 00926442 calls 025E9DE0(false). The graphics wrappers at 025EA148..AABC
//! publish in this order, including when two semantics share a slot.
use super::water_inputs;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const IDS: u32 = 0x0B3D_3900;
const DEFAULT: u32 = 0x0E76_9EF0;

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    if base == 0 {
        return Ok(0);
    }
    let address = base
        .checked_add(offset)
        .context("water grid field overflow")?;
    address
        .checked_add(7)
        .context("water grid pointer overflow")?;
    Ok(m.u64_at(address)? as usize)
}

fn scene_wrapper(m: &dyn TitleMemory, tls: usize) -> Result<usize> {
    let scene = field(m, water_inputs::scene_member(m, tls, 0)?, 0x38)?;
    if scene == 0
        || m.u8_at(
            scene
                .checked_add(0x24d910)
                .context("water grid scene overflow")?,
        )? != 0
    {
        return Ok(0);
    }
    field(m, scene, 0x2207f8)
}

/// 062D923A calls 025E9DE0(true). Keep the declarations in producer
/// order, including repeated uses of the same view or default texture.
pub(super) fn declare(
    m: &dyn TitleMemory,
    tls: usize,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<usize> {
    let mut count = 0;
    let mut record = |resource: usize, view: Option<usize>, access| -> Result<()> {
        if resource == 0 {
            return Ok(());
        }
        let id = m.u16_at(resource.checked_add(0x12).context("water grid resource id")?)?;
        if id.wrapping_sub(1) >= m.u16_at(m.global(0x0E7B_BC50))? {
            return Ok(());
        }
        let range = if let Some(view) = view {
            let lo = m.u32_at(view.checked_add(0x12).context("water grid view range")?)?;
            let hi = m.u16_at(view.checked_add(0x16).context("water grid view range")?)?;
            u64::from(lo) | (u64::from(hi) << 32)
        } else {
            0xffff_ffff_ffff
        };
        emit(resource as u64, range, access)?;
        count += 1;
        Ok(())
    };
    // 025E9E28..025EA148. The two middle declarations refer directly to
    // the textures while the other eight use the resource and range of a view.
    for cell in [
        0x0BF6_8D90, 0x0BF6_8D98, 0x0BF6_8DA0, 0x0DC8_B140, 0x0DC8_B1D0,
        0x0BF6_E240, 0x0BF6_E140, 0x0DC8_B150, 0x0DC8_B1E0, 0x0DC8_B270,
    ] {
        let texture = field(m, m.global_ptr(cell)?, 8)?;
        if matches!(cell, 0x0BF6_E240 | 0x0BF6_E140) {
            record(texture, None, 0x81)?;
        } else {
            let view = field(m, texture, 0x28)?;
            if view != 0 {
                record(field(m, view, 8)?, Some(view), 0x81)?;
            }
        }
    }

    // 025EAACC..025EACAF. Only 0BF68EF8 uses an explicit selector.
    for cell in [0x0DA9_7B18, 0x0BF6_8EF8, 0x0DC9_09F0, 0x0DC9_0A00] {
        let texture = if cell == 0x0BF6_8EF8 {
            if m.u8_at(m.global(0x0BF6_8F82))? != 0 {
                field(m, m.global_ptr(cell)?, 8)?
            } else {
                m.global_ptr(DEFAULT)?
            }
        } else {
            let wrapper = m.global_ptr(cell)?;
            if wrapper == 0 { m.global_ptr(DEFAULT)? } else { field(m, wrapper, 8)? }
        };
        record(texture, None, 0x81)?;
    }
    record(water_inputs::rotating_shell(m, tls, 0x0B3D_39D0)?, None, 0x87)?;
    Ok(count)
}

pub(super) fn publish(m: &dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    enum Source {
        Wrapped(u32),
        Optional(u32),
        Scene,
        Default,
    }
    use Source::*;
    let mut bind = |suffix: u32, source: Source| -> Result<()> {
        let id = m.u16_at(m.global(IDS + suffix))?;
        if id == 0 {
            return Ok(());
        }
        let wrapper = match source {
            Wrapped(va) | Optional(va) => m.global_ptr(va)?,
            Scene => scene_wrapper(m, tls)?,
            Default => 0,
        };
        // Optional selects the default for an absent wrapper, not for a
        // present wrapper whose texture has been cleared.
        let texture = if wrapper == 0 && !matches!(source, Wrapped(_)) {
            m.global_ptr(DEFAULT)?
        } else {
            field(m, wrapper, 8)?
        };
        let record = field(m, texture, 0x28)?;
        t.bind(
            Route::GraphicsOnly,
            SlotClass::C0,
            id,
            Bound::record(record),
        )?;
        Ok(())
    };
    bind(0x6c, Wrapped(0x0BF6_8D90))?;
    bind(0x6e, Wrapped(0x0BF6_8D98))?;
    bind(0x70, Wrapped(0x0BF6_8DA0))?;
    bind(0x7c, Wrapped(0x0DC8_B140))?;
    bind(0x7e, Wrapped(0x0DC8_B1D0))?;

    let active = m.u8_at(m.global(0x0BF5_F4DC))? & m.u8_at(m.global(0x0BF5_F4DE))? != 0;
    let mask = if active {
        m.u32_at(m.global(0x0DC8_B848))?
    } else {
        0
    };
    bind(
        0x74,
        if active {
            Wrapped(0x0BF6_E240)
        } else {
            Default
        },
    )?;
    bind(
        0x76,
        if active {
            Wrapped(0x0BF6_E140)
        } else {
            Default
        },
    )?;
    bind(0x78, Scene)?;
    bind(
        0x7a,
        if mask & 4 != 0 {
            Optional(0x0DA9_7B18)
        } else {
            Default
        },
    )?;
    bind(
        0x8a,
        if mask & 4 != 0 {
            Wrapped(0x0BF6_8E98)
        } else {
            Default
        },
    )?;
    let enabled = m.u8_at(m.global(0x0BF6_8F82))? != 0;
    bind(
        0xc0,
        if enabled {
            Wrapped(0x0BF6_8EF8)
        } else {
            Default
        },
    )?;
    bind(0x72, Wrapped(0x0DC8_B538))?;
    bind(0x8c, Wrapped(0x0BF6_8E48))?;
    bind(0x80, Wrapped(0x0BF6_8E00))?;
    bind(0x82, Wrapped(0x0BF6_8E08))?;
    bind(0x84, Wrapped(0x0BF6_8E10))?;
    bind(
        0x86,
        if mask & 2 != 0 {
            Wrapped(0x0BF6_8E78)
        } else {
            Default
        },
    )?;
    bind(
        0x88,
        if mask & 1 != 0 {
            Wrapped(0x0BF6_8E70)
        } else {
            Default
        },
    )?;
    bind(0x92, Wrapped(0x0DC8_B150))?;
    bind(0x94, Wrapped(0x0DC8_B1E0))?;
    bind(0x96, Wrapped(0x0DC8_B270))?;
    bind(0x8e, Optional(0x0DC9_09F0))?;
    bind(0x90, Optional(0x0DC9_0A00))?;

    let id = m.u16_at(m.global(IDS + 0xc4))?;
    if id != 0 {
        let record = water_inputs::rotating_shell(m, tls, 0x0B3D_39D0)?;
        t.bind(
            Route::GraphicsOnly,
            SlotClass::C3,
            id,
            Bound::record(record),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;

    fn semantic(m: &mut FakeMemory, suffix: u32, slot: u16) -> Result<()> {
        m.write(m.g(IDS + suffix), &(slot << 2).to_le_bytes())
    }

    fn wrapped(m: &mut FakeMemory, at: usize, record: usize) -> Result<()> {
        let ptr = 0x30000 + record * 0x100;
        m.put_u64(at, ptr as u64)?;
        m.put_u64(ptr + 8, (ptr + 0x40) as u64)?;
        m.put_u64(ptr + 0x68, record as u64)
    }

    #[test]
    fn grid_declarations_preserve_view_ranges_whole_textures_and_repetitions() -> Result<()> {
        let mut m = FakeMemory::default();
        let whole = 0xffff_ffff_ffff;
        m.write(m.g(0x0E7B_BC50), &2u16.to_le_bytes())?;
        let mut expected = Vec::new();
        for (i, cell) in [
            0x0BF6_8D90, 0x0BF6_8D98, 0x0BF6_8DA0, 0x0DC8_B140, 0x0DC8_B1D0,
            0x0BF6_E240, 0x0BF6_E140, 0x0DC8_B150, 0x0DC8_B1E0, 0x0DC8_B270,
        ].into_iter().enumerate() {
            let wrapper = 0x20000 + i * 0x100;
            let texture = wrapper + 0x20;
            let view = wrapper + 0x60;
            m.put_u64(m.g(cell), wrapper as u64)?;
            m.put_u64(wrapper + 8, texture as u64)?;
            if i == 5 || i == 6 {
                m.write(texture + 0x12, &2u16.to_le_bytes())?;
                expected.push((texture as u64, whole, 0x81));
            } else {
                let range = 0xabcd_1234_0000 + i as u64;
                m.put_u64(texture + 0x28, view as u64)?;
                m.put_u64(view + 8, 0x40000)?;
                m.put_u64(view + 0x12, range | (0xffff << 48))?;
                expected.push((0x40000, range, 0x81));
            }
        }
        m.write(0x40012, &1u16.to_le_bytes())?;
        m.put_u64(m.g(DEFAULT), 0x40000)?;
        m.put_u64(m.g(0x0B3D_39D0), 0x50000)?;
        m.put_u64(0x50008, 0x40000)?;
        m.put_u32(m.g(0x0E7C_53BC), 1)?;
        expected.extend([(0x40000, whole, 0x81); 4]);
        expected.push((0x40000, whole, 0x87));
        let mut actual = Vec::new();
        let count = declare(&m, TLS, |resource, range, access| {
            actual.push((resource, range, access));
            Ok(())
        })?;
        assert_eq!(count, 15);
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn grid_declaration_checks_registration_and_explicit_selector_before_emitting() -> Result<()> {
        let mut m = FakeMemory::default();
        m.write(m.g(0x0E7B_BC50), &2u16.to_le_bytes())?;
        m.put_u64(m.g(DEFAULT), 0x60000)?;
        m.write(0x60012, &1u16.to_le_bytes())?;
        for (i, cell) in [0x0DA9_7B18, 0x0BF6_8EF8, 0x0DC9_09F0, 0x0DC9_0A00].into_iter().enumerate() {
            let wrapper = 0x30000 + 0x100 * i;
            let texture = wrapper + 0x40;
            m.put_u64(m.g(cell), wrapper as u64)?;
            m.put_u64(wrapper + 8, texture as u64)?;
            m.write(texture + 0x12, &[0u16, 2, 3, 1][i].to_le_bytes())?;
        }
        let mut seen = Vec::new();
        assert_eq!(declare(&m, TLS, |resource, _, _| {
            seen.push(resource);
            Ok(())
        })?, 2);
        assert_eq!(seen, [0x60000, 0x30340]);
        m.put_u8(m.g(0x0BF6_8F82), 2)?;
        let mut stopped = Vec::new();
        let err = declare(&m, TLS, |resource, _, _| {
            stopped.push(resource);
            anyhow::bail!("declaration denied")
        }).unwrap_err();
        assert_eq!(stopped, [0x30140]);
        assert_eq!(err.to_string(), "declaration denied");
        Ok(())
    }

    #[test]
    fn grid_uses_intersecting_flags_and_independent_masks() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        m.put_u64(m.g(DEFAULT), 0x20000)?;
        m.put_u64(0x20028, 99)?;
        for (i, (suffix, va)) in [
            (0x74, 0x0BF6_E240),
            (0x76, 0x0BF6_E140),
            (0x7a, 0x0DA9_7B18),
            (0x8a, 0x0BF6_8E98),
            (0x86, 0x0BF6_8E78),
            (0x88, 0x0BF6_8E70),
            (0xc0, 0x0BF6_8EF8),
        ]
        .into_iter()
        .enumerate()
        {
            semantic(&mut m, suffix, i as u16 + 1)?;
            let at = m.g(va);
            wrapped(&mut m, at, i + 1)?;
        }
        m.put_u8(m.g(0x0BF5_F4DC), 2)?;
        m.put_u8(m.g(0x0BF6_8F82), 1)?;
        for (flags, mask, expected) in [
            (1, 7, [99, 99, 99, 99, 99, 99, 7]),
            (3, 4, [1, 2, 3, 4, 99, 99, 7]),
            (2, 2, [1, 2, 99, 99, 5, 99, 7]),
            (2, 1, [1, 2, 99, 99, 99, 6, 7]),
        ] {
            m.put_u8(m.g(0x0BF5_F4DE), flags)?;
            m.put_u32(m.g(0x0DC8_B848), mask)?;
            publish(&m, TLS, &mut t)?;
            for (i, word) in expected.into_iter().enumerate() {
                assert_eq!(t.gfx.get(SlotClass::C0, i + 1).unwrap().word(), word);
                assert_eq!(
                    t.compute
                        .as_ref()
                        .unwrap()
                        .get(SlotClass::C0, i + 1)
                        .unwrap()
                        .word(),
                    0
                );
            }
        }
        Ok(())
    }

    #[test]
    fn scene_defaults_optional_alias_order_and_rotating_record() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        for (suffix, slot) in [(0x78, 1), (0x96, 2), (0x8e, 2), (0x90, 3), (0xc4, 4)] {
            semantic(&mut m, suffix, slot)?;
        }
        m.put_u64(m.g(DEFAULT), 0x20000)?;
        m.put_u64(0x20028, 99)?;
        m.put_u64(m.g(0x0B3D_31E0), 0x21000)?;
        m.put_u64(0x21038, 0x100000)?;
        wrapped(&mut m, 0x100000 + 0x2207f8, 11)?;
        let at = m.g(0x0DC8_B270);
        wrapped(&mut m, at, 22)?;
        m.put_u64(m.g(0x0DC9_0A00), 0x23000)?;
        m.put_u64(m.g(0x0B3D_39D0), 0x24000)?;
        m.put_u32(m.g(0x0E7C_53BC), 1)?;
        m.put_u64(0x24008, 44)?;
        // An unbound semantic must not chase an unusable wrapper.
        m.put_u64(m.g(0x0BF6_8D90), u64::MAX)?;
        for (disabled, word) in [(0, 11), (1, 99)] {
            m.put_u8(0x100000 + 0x24d910, disabled)?;
            publish(&m, TLS, &mut t)?;
            assert_eq!(t.gfx.get(SlotClass::C0, 1).unwrap().word(), word);
            assert_eq!(t.gfx.get(SlotClass::C0, 2).unwrap().word(), 99);
            assert_eq!(t.gfx.get(SlotClass::C0, 3).unwrap().word(), 0);
            assert_eq!(t.gfx.get(SlotClass::C3, 4).unwrap().word(), 44);
            assert_eq!(
                t.compute
                    .as_ref()
                    .unwrap()
                    .get(SlotClass::C3, 4)
                    .unwrap()
                    .word(),
                0
            );
        }
        Ok(())
    }
}
