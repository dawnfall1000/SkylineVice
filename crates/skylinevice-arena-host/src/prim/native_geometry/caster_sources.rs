//! 001A9550 selects a shared native view or two CPU streams before packing.
use super::TitleMemory;
use anyhow::{Context, Result, ensure};

const SEMANTICS: [u32; 2] = [0x0C08_BBA0, 0x0C08_BBA2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Layout {
    Array,
    Transient,
}

impl Layout {
    pub(super) fn stride(self) -> u32 {
        match self {
            // 06348130 inlined at 001A979F and 001A985D encodes 0x00400000.
            Self::Array => 64,
            // 06348480 inlined at 001A9E95..001A9EFF encodes 0x00100000.
            Self::Transient => 16,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Source {
    View(usize),
    Cpu { base: usize, count: u32 },
}

fn field<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "missing caster stream base for +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("caster stream field overflow")?;
    address.checked_add(N).context("caster stream field span")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

fn ptr(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(usize::from_le_bytes(field(m, base, offset)?))
}

pub(super) fn read(m: &dyn TitleMemory, source: usize) -> Result<[Option<(u16, Source)>; 2]> {
    read_layout(m, source, Layout::Array)
}

pub(super) fn read_layout(
    m: &dyn TitleMemory,
    source: usize,
    layout: Layout,
) -> Result<[Option<(u16, Source)>; 2]> {
    let mut slots = [None; 2];
    for (slot, va) in slots.iter_mut().zip(SEMANTICS) {
        let id = m.u16_at(m.global(va))?;
        if id != 0 {
            *slot = Some(id >> 2);
        }
    }
    if slots == [None; 2] {
        return Ok([None; 2]);
    }

    let record = ptr(m, source, 0)?;
    let shared = ptr(m, record, 0x68)?;
    if shared != 0 {
        // 001A95AD and 001A9647 use exactly the same view.
        let view = ptr(m, shared, 0x28)?;
        ensure!(view != 0, "missing caster view on {shared:#x}");
        return Ok(slots.map(|slot| slot.map(|id| (id, Source::View(view)))));
    }

    let count = u32::from_le_bytes(field(m, record, 8)?);
    let bytes = (count as usize)
        .checked_mul(layout.stride() as usize)
        .context("caster stream size")?;
    let mut out = [None; 2];
    let mut first = None;
    for (i, slot) in slots.into_iter().enumerate() {
        let Some(slot) = slot else { continue };
        let mut base = ptr(m, record, 0x78 + 8 * i)?;
        if i == 0 {
            first = Some(base);
        } else if base == 0 {
            // 001AA4F1 also applies when the first semantic is disabled.
            base = match first {
                Some(address) => address,
                None => ptr(m, record, 0x78)?,
            };
        }
        ensure!(
            count == 0 || base != 0,
            "missing caster stream slot {slot} count {count}"
        );
        base.checked_add(bytes)
            .with_context(|| format!("caster stream slot {slot} range overflow"))?;
        out[i] = Some((slot, Source::Cpu { base, count }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const SOURCE: usize = 0x20000;
    const RECORD: usize = 0x30000;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(SEMANTICS[0]), &3u16.to_le_bytes())?;
        m.write(m.g(SEMANTICS[1]), &0x105u16.to_le_bytes())?;
        m.put_u64(SOURCE, RECORD as u64)?;
        m.put_u32(RECORD + 8, 2)?;
        m.put_u64(RECORD + 0x78, 0x40000)?;
        Ok(m)
    }

    #[test]
    fn transient_checks_both_streams_with_sixteen_byte_records() -> Result<()> {
        let mut m = setup()?;
        assert_eq!(Layout::Array.stride(), 64);
        assert_eq!(Layout::Transient.stride(), 16);
        let base = usize::MAX - 32;
        m.put_u64(RECORD + 0x78, base as u64)?;
        let stream = Source::Cpu { base, count: 2 };
        assert_eq!(
            read_layout(&m, SOURCE, Layout::Transient)?,
            [Some((0, stream)), Some((0x41, stream))]
        );
        assert!(read(&m, SOURCE).is_err());
        m.put_u64(RECORD + 0x80, u64::MAX - 31)?;
        assert!(read_layout(&m, SOURCE, Layout::Transient).is_err());
        Ok(())
    }

    #[test]
    fn shared_view_wins_over_cpu_and_shifts_only_enabled_ids() -> Result<()> {
        let mut m = setup()?;
        m.put_u64(RECORD + 0x68, 0x50000)?;
        assert!(read(&m, SOURCE).is_err());
        m.put_u64(0x50028, 0x60000)?;
        let view = Source::View(0x60000);
        assert_eq!(read(&m, SOURCE)?, [Some((0, view)), Some((0x41, view))]);
        m.put_u32(m.g(SEMANTICS[0]), 0)?;
        assert_eq!(read(&m, 0)?, [None, None]);
        Ok(())
    }

    #[test]
    fn cpu_sources_keep_count_and_fall_back_only_on_null_second_pointer() -> Result<()> {
        let mut m = setup()?;
        let a = Source::Cpu {
            base: 0x40000,
            count: 2,
        };
        let b = Source::Cpu {
            base: 0x50000,
            count: 2,
        };
        assert_eq!(read(&m, SOURCE)?, [Some((0, a)), Some((0x41, a))]);
        m.write(m.g(SEMANTICS[0]), &[0, 0])?;
        assert_eq!(read(&m, SOURCE)?, [None, Some((0x41, a))]);
        m.put_u64(RECORD + 0x80, 0x50000)?;
        m.put_u64(RECORD + 0x78, 0)?;
        assert_eq!(read(&m, SOURCE)?, [None, Some((0x41, b))]);
        m.put_u64(RECORD + 0x80, u64::MAX - 127)?;
        assert!(read(&m, SOURCE).is_err());
        assert!(read(&m, usize::MAX).is_err());
        Ok(())
    }
}
