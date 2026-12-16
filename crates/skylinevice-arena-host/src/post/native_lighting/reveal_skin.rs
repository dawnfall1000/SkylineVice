//! B2D1C3BC reads the skin root's sampled alias, distinct from its writer.
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{self, NativeBinding},
    startup_reader_draws::BufferSlice,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

const COUNT: u32 = 2047;
const STRIDE: u32 = 32;
const BYTES: u64 = (COUNT * STRIDE) as u64;

fn validate(m: &dyn TitleMemory, root: usize, record: usize) -> Result<()> {
    ensure!(root != 0 && record != 0, "missing skin root={root:#x} record={record:#x}");
    root.checked_add(0x2f).context("skin root overflow")?;
    record.checked_add(15).context("skin sampled record overflow")?;
    let count = m.u32_at(root + 8)?;
    let stride = m.u16_at(root + 12)? & 0xfff;
    let sampled = m.u64_at(root + 0x28)? as usize;
    let backlink = m.u64_at(record + 8)? as usize;
    ensure!(
        count == COUNT && stride == STRIDE as u16 && sampled == record && backlink == root,
        "skin root={root:#x} count={count} stride={stride} expected {COUNT}x{STRIDE} sampled={sampled:#x} record={record:#x} backlink={backlink:#x}"
    );
    Ok(())
}

fn slice(binding: NativeBinding) -> Result<BufferSlice> {
    let NativeBinding::Buffer {
        owner, buffer, offset, range, shader_offset, element_stride, lease, ..
    } = binding else {
        bail!("image in sampled skin buffer slot")
    };
    ensure!(
        buffer != vk::Buffer::null() && shader_offset == 0 && range == BYTES
            && offset.checked_add(range).is_some() && element_stride.is_none_or(|s| s == STRIDE),
        "skin {owner} {buffer:?} {offset}+{range} bias={shader_offset} stride={element_stride:?} expected {BYTES} bytes"
    );
    Ok(BufferSlice { buffer, offset, range, lease })
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    root: usize,
    record: usize,
) -> Result<BufferSlice> {
    validate(m, root, record)?;
    let binding = startup_reader_chokes::resolve_binding(image, record)?
        .with_context(|| format!("unresolved sampled skin record {record:#x} root={root:#x}"))?;
    slice(binding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_geometry::title_mem::FakeMemory, startup_reader_chokes::Lease};
    use ash::vk::Handle;
    use std::sync::Arc;

    #[test]
    fn sampled_skin_requires_linked_root_and_exact_shape() -> Result<()> {
        let mut m = FakeMemory::default();
        let root = 0x10000;
        let record = root + 0x40;
        m.put_u64(root + 0x28, record as u64)?;
        m.put_u64(record + 8, root as u64)?;
        for (count, stride) in [(2048, 32), (2047, 16), (2047, 0x1020)] {
            m.put_u32(root + 8, count)?;
            m.put_u32(root + 12, stride)?;
            assert_eq!(validate(&m, root, record).is_ok(), stride == 0x1020);
        }
        m.put_u64(record + 8, 0x20000)?;
        assert!(validate(&m, root, record).is_err());
        Ok(())
    }

    #[test]
    fn preserves_skin_suballocation_and_lease() -> Result<()> {
        let lease: Lease = Arc::new(());
        let binding = |offset, range, shader_offset| NativeBinding::Buffer {
            owner: "skin",
            buffer: vk::Buffer::from_raw(1),
            offset,
            range,
            shader_offset,
            element_stride: Some(32),
            format: None,
            lease: lease.clone(),
        };
        let s = slice(binding(4096, 65504, 0))?;
        assert_eq!((s.offset, s.range), (4096, 65504));
        assert!(Arc::ptr_eq(&lease, &s.lease));
        assert!(slice(binding(4096, 65504, 4)).is_err());
        assert!(slice(binding(4096, 65536, 0)).is_err());
        assert!(slice(binding(u64::MAX, 65504, 0)).is_err());
        Ok(())
    }
}
