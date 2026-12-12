//! CS624 geometry inputs. Resolve and retain the actual mapped ranges only.
//! A slice lease protects the arena allocation, not GPU access or slot reuse.
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use crate::startup_mode2_geometry::mode2_geometry;
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

const EXTRA: u32 = 0x0E63_9E18;
const EXTRA_BYTES: u32 = 0x0E63_9E20;
const ROW_OWNER: u32 = 0x0BF8_F478 + 8 + 20 * 8;
const ROW_KEY: u32 = 0xBDD1_2C78;

#[derive(Debug)]
struct Span {
    owner: usize,
    address: usize,
    bytes: u64,
    stride: u32,
}

// 00924A16..2C uses the byte capacity published by the mode-two layout.
fn extra(mem: &dyn TitleMemory) -> Result<Span> {
    let address = mem.global_ptr(EXTRA)?;
    let bytes = mem.u32_at(mem.global(EXTRA_BYTES))?;
    ensure!(
        address != 0 && bytes != 0 && bytes % 48 == 0,
        "invalid mode-two extra address={address:#x} bytes={bytes}"
    );
    Ok(Span {
        owner: mem.global(EXTRA),
        address,
        bytes: bytes.into(),
        stride: 48,
    })
}

// 0092493F..4B selects ordinal 20 of 09E1F270. 0653BD90 publishes its
// owner with a record count, unlike the byte capacity of the extra span.
fn row(mem: &dyn TitleMemory) -> Result<Span> {
    let owner = mem.global_ptr(ROW_OWNER)?;
    ensure!(
        owner != 0 && owner.checked_add(0x2b).is_some(),
        "invalid row 20 owner={owner:#x}"
    );
    let address = mem.u64_at(owner + 8)? as usize;
    let stride = mem.u32_at(owner + 0x20)?;
    let count = mem.u32_at(owner + 0x24)?;
    let key = mem.u32_at(owner + 0x28)?;
    ensure!(
        address != 0 && stride == 76 && (1..=0x1ffff).contains(&count) && key == ROW_KEY,
        "invalid row 20 owner={owner:#x} address={address:#x} stride={stride} count={count} key={key:08X}"
    );
    Ok(Span {
        owner,
        address,
        bytes: u64::from(stride) * u64::from(count),
        stride,
    })
}

pub(super) fn capture(image: usize, rec: &mut Recording<'_>) -> String {
    let mem = ImageMemory::live();
    let arena = mode2_geometry(image);
    let mut retain = |read: fn(&dyn TitleMemory) -> Result<Span>| -> Result<String> {
        let mem = mem.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        ensure!(
            mem.global(0).checked_sub(PE_BIAS) == Some(image),
            "mode-two title image mismatch"
        );
        let span = read(mem)?;
        let details = format!(
            "owner={:#x} address={:#x} bytes={} stride={}",
            span.owner, span.address, span.bytes, span.stride
        );
        let arena = arena
            .as_ref()
            .with_context(|| format!("{details} missing mode-two arena"))?;
        let details = format!("{details} mode2 generation={}", arena.generation());
        let slice = arena
            .resolve(span.address, span.bytes)
            .with_context(|| details.clone())?;
        (rec.retain)(Arc::new(slice)).with_context(|| format!("{details} frame retention"))?;
        Ok(format!("{details} retained"))
    };
    let describe = |result: Result<String>| result.unwrap_or_else(|e| format!("unavailable {e:#}"));
    format!(
        "b3 E9DA8713 [{}] b4 9EA6D244 [{}]",
        describe(retain(extra)),
        describe(retain(row))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn extra_capacity_is_bytes_and_independent_of_row_owner() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(EXTRA), 0x20000)?;
        mem.put_u32(mem.g(EXTRA_BYTES), 0xea600)?;
        let span = extra(&mem)?;
        assert_eq!(
            (span.address, span.bytes, span.stride),
            (0x20000, 0xea600, 48)
        );
        assert!(row(&mem).is_err());
        for length in [0, 47, 49] {
            mem.put_u32(mem.g(EXTRA_BYTES), length)?;
            assert!(extra(&mem).is_err());
        }
        Ok(())
    }

    #[test]
    fn row_twenty_uses_the_declared_key_stride_and_bounded_count() -> Result<()> {
        let mut mem = FakeMemory::default();
        let owner = 0x30000;
        mem.put_u64(mem.g(0x0BF8_F520), owner as u64)?;
        mem.put_u64(owner + 8, 0x40000)?;
        mem.put_u32(owner + 0x20, 76)?;
        mem.put_u32(owner + 0x24, 0x1ffff)?;
        mem.put_u32(owner + 0x28, ROW_KEY)?;
        let span = row(&mem)?;
        assert_eq!(
            (span.owner, span.address, span.bytes),
            (owner, 0x40000, 76 * 0x1ffff)
        );
        assert!(extra(&mem).is_err());
        for (offset, bad, good) in [
            (0x20, 48, 76),
            (0x24, 0, 1),
            (0x24, 0x20000, 1),
            (0x28, 0, ROW_KEY),
        ] {
            mem.put_u32(owner + offset, bad)?;
            assert!(row(&mem).is_err());
            mem.put_u32(owner + offset, good)?;
            assert!(row(&mem).is_ok());
        }
        mem.put_u64(mem.g(ROW_OWNER), u64::MAX)?;
        assert!(row(&mem).is_err());
        Ok(())
    }
}
