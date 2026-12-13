//! Row 22 temporal resources. 00928D20 calls 00935220 before reissuing
//! two previous-frame bindings and publishing the remaining scene inputs.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const BASE: u32 = 0x0B3F_2000;
const IDS: u32 = BASE + 0xC00;
const PARITY: u32 = 0x0B3F_0700;
const BANK: u32 = 0x0B3F_06EC;
const ACTIVE: u32 = BASE + 0xF53;
const HISTORY: u32 = BASE + 0xF50;

#[derive(Clone, Copy)]
enum Source {
    Raw(u32, i64),
    Texture(u32, i64),
    Wrapper(u32, i64),
    OptionalWrapper(i64),
    SceneBank(u32),
    Nullable(u32),
    DefaultView,
}

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing temporal input at +{offset:#x}");
    let at = base.checked_add(offset).context("temporal field overflow")?;
    at.checked_add(7).context("temporal pointer overflow")?;
    Ok(m.u64_at(at)? as usize)
}

impl Source {
    fn record(self, m: &dyn TitleMemory) -> Result<usize> {
        let entry = |base, index: i64| {
            let at = m.global(BASE + base).checked_add_signed(isize::try_from(index * 8)?)
                .context("temporal bank overflow")?;
            field(m, at, 0)
        };
        let texture = match self {
            Self::Raw(base, i) => return entry(base, i),
            Self::Texture(base, i) => entry(base, i)?,
            Self::Wrapper(base, i) => field(m, entry(base, i)?, 8)?,
            Self::OptionalWrapper(i) => {
                return if entry(0x4E0, 0)? != 0 {
                    Self::Wrapper(0x4E0, i).record(m)
                } else {
                    Self::DefaultView.record(m)
                };
            }
            Self::SceneBank(base) => {
                return if entry(base, 0)? != 0 {
                    Self::Wrapper(base, i64::from(m.u32_at(m.global(BANK))?)).record(m)
                } else {
                    Self::Nullable(0x0E3D_1C48).record(m)
                };
            }
            Self::Nullable(global) => {
                let ptr = m.global_ptr(global)?;
                if ptr == 0 { return Ok(0); }
                ptr
            }
            Self::DefaultView => m.global_ptr(0x0E76_9EF0)?,
        };
        field(m, texture, 0x28)
    }
}

fn bind(m: &dyn TitleMemory, t: &mut BindTables, suffix: u32, source: Source) -> Result<()> {
    let id = m.u16_at(m.global(IDS + suffix))?;
    if id != 0 {
        // The C1 and C2 semantics share ctx+39C0.
        let class = if suffix == 0xEA { SlotClass::C12 } else { SlotClass::C0 };
        let record = source.record(m).with_context(|| format!("temporal semantic {:08X}", IDS + suffix))?;
        t.bind(Route::GraphicsOnly, class, id, Bound::record(record))?;
    }
    Ok(())
}

pub(super) fn current_storage(m:&dyn TitleMemory)->Result<usize>{
    let p=m.u32_at(m.global(PARITY))?;
    ensure!(p < 2,"temporal storage bank {p}");
    Source::Raw(0x600,i64::from(p)).record(m)
}

pub(super) fn publish(m: &mut dyn TitleMemory, t: &mut BindTables) -> Result<()> {
    use Source::*;
    let p = i64::from(m.u32_at(m.global(PARITY))?);
    let q = 1 - p;
    let active = m.u8_at(m.global(ACTIVE))?;
    let history = m.u8_at(m.global(HISTORY))? == 1;
    let on = active == 1;
    let odd = active & 1 != 0;
    let fallback = Nullable(BASE + 0xA40);
    let previous = if on { Wrapper(0x830, q) } else { DefaultView };
    // Keep the two 00928D2F reissues in order. The second 9A tests bit
    // zero, unlike the first 9A which compares the entire byte with one.
    for (suffix, source) in [
        (0x48, Texture(0x460, p)),
        (0x7A, if on { Texture(0x500, p) } else { fallback }),
        (0x76, if on { OptionalWrapper(p) } else { DefaultView }),
        (0x7E, if active != 0 { Raw(0x560, p) } else { DefaultView }),
        (0x80, if odd { Raw(0x5A0, 2 * p) } else { DefaultView }),
        (0x82, if odd { Raw(0x5A0, 2 * p + 1) } else { DefaultView }),
        (0x8A, if odd { Wrapper(0x4A0, p) } else { DefaultView }),
        (0x8C, DefaultView),
        (0x92, Texture(0x480, p)),
        (0x96, if on { Texture(0x890, p) } else { fallback }),
        (0x9C, Wrapper(0x850, p)),
        (0xA6, Texture(0x9F0, 0)),
        (0xA2, if on { Wrapper(0x830, p) } else { DefaultView }),
        (0x54, Texture(0x790, p)),
        (0x4A, Texture(0x460, q)),
        (0x7C, if on && history { Texture(0x500, q) } else { fallback }),
        (0x78, if on && history { OptionalWrapper(q) } else { DefaultView }),
        (0x84, if on && history { Raw(0x560, q) } else { DefaultView }),
        (0x86, if odd { Raw(0x5A0, 2 * q) } else { DefaultView }),
        (0x88, if odd { Raw(0x5A0, 2 * q + 1) } else { DefaultView }),
        (0x8E, if odd && history { Wrapper(0x4A0, q) } else { DefaultView }),
        (0x90, DefaultView),
        (0x94, Texture(0x480, q)),
        (0x9A, if on && history { Texture(0x890, q) } else { fallback }),
        (0x9E, Wrapper(0x850, q)),
        (0xA4, previous),
        (0x56, Texture(0x790, q)),
        (0xEA, Raw(0x600, p)),
        (0xA4, previous),
        (0x9A, if odd && history { Texture(0x890, q) } else { fallback }),
        (0xB0, if on { SceneBank(0xA50) } else { Nullable(0x0E3D_1C48) }),
        (0xB2, if on { SceneBank(0xA90) } else { Nullable(0x0E3D_1C48) }),
    ] {
        bind(m, t, suffix, source)?;
    }
    let frame = m.u32_at(m.global(0x0E76_AC84))?;
    m.put_u32(m.global(0x0C16_1A28), frame)?;
    bind(m, t, 0xB8, Nullable(0x0C16_1A20))?;
    bind(m, t, 0xBA, Texture(0xD60, 0))?;
    bind(m, t, 0x158, Nullable(BASE + 0xD50))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn ids(m: &mut FakeMemory, list: &[u32]) -> Result<()> {
        for (i, &suffix) in list.iter().enumerate() {
            m.write(m.g(IDS + suffix), &(4 * (i as u16 + 1)).to_le_bytes())?;
        }
        Ok(())
    }

    fn check(t: &BindTables, class: SlotClass, slot: usize, expected: usize) {
        let value = match t.gfx.get(class, slot) {
            Some(Bound::Record(p)) => p.get(),
            Some(Bound::Null) => 0,
            other => panic!("unexpected temporal record {other:?}"),
        };
        assert_eq!(value, expected, "slot {slot}");
        assert!(matches!(t.compute.as_ref().unwrap().get(class, slot), Some(Bound::Null)));
    }

    #[test]
    fn parity_raw_pairs_and_class_one_keep_their_own_slots() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        ids(&mut m, &[0x48, 0x4A, 0x80, 0x82, 0x86, 0x88, 0xEA])?;
        m.put_u8(m.g(ACTIVE), 1)?;
        for i in 0..2 {
            let texture = 0x20000 + i * 0x100;
            m.put_u64(m.g(BASE + 0x460) + 8 * i, texture as u64)?;
            m.put_u64(texture + 0x28, 0x30000 + i as u64)?;
            m.put_u64(m.g(BASE + 0x600) + 8 * i, 0x40000 + i as u64)?;
        }
        for i in 0..4 {
            m.put_u64(m.g(BASE + 0x5A0) + 8 * i, 0x50000 + i as u64)?;
        }
        for p in [0, 1usize] {
            m.put_u32(m.g(PARITY), p as u32)?;
            publish(&mut m, &mut t)?;
            for (i, bank) in [p, 1 - p].into_iter().enumerate() {
                check(&t, SlotClass::C0, 1 + i, 0x30000 + bank);
                check(&t, SlotClass::C0, 3 + 2 * i, 0x50000 + 2 * bank);
                check(&t, SlotClass::C0, 4 + 2 * i, 0x50001 + 2 * bank);
            }
            check(&t, SlotClass::C12, 7, 0x40000 + p);
            check(&t, SlotClass::C0, 7, 0);
        }
        Ok(())
    }

    #[test]
    fn nonzero_low_bit_and_exact_one_differ_on_history_reissue() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        ids(&mut m, &[0x7E, 0x84, 0x9A, 0x76])?;
        m.put_u64(m.g(0x0E76_9EF0), 0x20000)?;
        m.put_u64(0x20028, 0x21)?;
        m.put_u64(m.g(BASE + 0x560), 0x31)?;
        m.put_u64(m.g(BASE + 0x568), 0x32)?;
        m.put_u64(m.g(BASE + 0x898), 0x40000)?;
        m.put_u64(0x40028, 0x41)?;
        for (a, h, expected) in [
            (0, 1, [0x21, 0x21, 0]),
            (1, 1, [0x31, 0x32, 0x41]),
            (2, 1, [0x31, 0x21, 0]),
            (3, 1, [0x31, 0x21, 0x41]),
            (3, 2, [0x31, 0x21, 0]),
        ] {
            m.put_u8(m.g(ACTIVE), a)?;
            m.put_u8(m.g(HISTORY), h)?;
            publish(&mut m, &mut t)?;
            for (i, value) in expected.into_iter().enumerate() {
                check(&t, SlotClass::C0, i + 1, value);
            }
            check(&t, SlotClass::C0, 4, 0x21);
        }
        Ok(())
    }

    #[test]
    fn optional_banks_use_distinct_base_checks_and_frame_copy_precedes_tail() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        ids(&mut m, &[0xB0, 0xB2, 0xBA, 0x158])?;
        m.put_u8(m.g(ACTIVE), 1)?;
        m.put_u32(m.g(BANK), 2)?;
        m.put_u64(m.g(BASE + 0xA50), 0x20000)?;
        m.put_u64(m.g(BASE + 0xA60), 0x30000)?;
        m.put_u64(0x30008, 0x40000)?;
        m.put_u64(0x40028, 0x41)?;
        m.put_u64(m.g(0x0E3D_1C48), 0x50000)?;
        m.put_u64(0x50028, 0x51)?;
        m.put_u32(m.g(0x0E76_AC84), 0x1234_5678)?;
        assert!(publish(&mut m, &mut t).is_err());
        assert_eq!(m.u32_at(m.g(0x0C16_1A28))?, 0x1234_5678);
        m.put_u64(m.g(BASE + 0xD60), 0x40000)?;
        m.put_u64(m.g(BASE + 0xD50), 0x50000)?;
        publish(&mut m, &mut t)?;
        for (i, value) in [0x41, 0x51, 0x41, 0x51].into_iter().enumerate() {
            check(&t, SlotClass::C0, i + 1, value);
        }
        Ok(())
    }
}
