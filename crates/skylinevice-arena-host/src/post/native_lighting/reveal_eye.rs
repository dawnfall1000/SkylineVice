//! Range 71, CS137..154 sampled eye-cap words (72161051).
use crate::{
    native_geometry::{eye_cap, title_mem::TitleMemory},
    startup_prim_keyedtarget as keyed,
    startup_reader_chokes::{self, NativeBinding},
    startup_reader_draws::BufferSlice,
    startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::FrameGeneration;

const SEMANTIC: u32 = 0x0B9A_AA82;
const ROOT: u32 = 0x0BF6_DFA0;

fn sampled(m: &dyn TitleMemory, slot: u16) -> Result<(usize, usize, u64)> {
    let id = m.u16_at(m.global(SEMANTIC))?;
    ensure!(id != 0 && id >> 2 == slot, "eye-cap 72161051 id={id:#x} expected slot {slot}");
    let root = m.global_ptr(ROOT)?;
    ensure!(root != 0, "missing eye-cap root BF6DFA0");
    root.checked_add(0x2f).context("eye-cap root overflow")?;
    let count = m.u32_at(root + 8)?;
    let stride = m.u16_at(root + 12)? & 0xfff;
    ensure!(count != 0 && stride == 4, "eye-cap shape {count}x{stride}");
    let bytes = count.checked_mul(4).context("eye-cap byte count overflow")?;
    let record = m.u64_at(root + 0x28)? as usize;
    ensure!(record != 0, "missing eye-cap sampled record");
    record.checked_add(15).context("eye-cap sampled record overflow")?;
    ensure!(
        m.u64_at(record + 8)? as usize == root,
        "eye-cap sampled record {record:#x} does not name {root:#x}"
    );
    Ok((root, record, u64::from(bytes)))
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    key: FrameGeneration,
    slot: u16,
) -> Result<(BufferSlice, vk::BufferView)> {
    let (root, record, bytes) = sampled(m, slot)?;
    let placed = keyed::acquire_transient_buffer(image, root, 71)?;
    ensure!(
        (placed.first_pass, placed.last_pass) == (42, 119)
            && placed.size == bytes
            && placed.stride == 4
            && placed.engine_format == 0x2a
            && placed.buffer != vk::Buffer::null()
            && placed.usage().contains(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER),
        "eye-cap {root:#x} interval {}..={} size={} expected={bytes} stride={} format={:#x}",
        placed.first_pass, placed.last_pass, placed.size, placed.stride, placed.engine_format
    );
    let owner = placed.lease();
    eye_cap::require(image, key, root, placed.buffer, &owner)?;
    let mut binding = startup_reader_chokes::resolve_binding(image, record)?
        .context("unresolved eye-cap sampled record")?;
    let NativeBinding::Buffer {
        buffer, offset, range, shader_offset, element_stride, format, ..
    } = &mut binding else {
        bail!("image in eye-cap buffer slot")
    };
    ensure!(
        *buffer == placed.buffer && *offset == 0 && *range == bytes && *shader_offset == 0
            && element_stride.is_none_or(|s| s == 4)
            && format.is_none_or(|f| f == vk::Format::R32_UINT),
        "eye-cap sampled window {buffer:?} {offset}+{range} bias={shader_offset} stride={element_stride:?} format={format:?} differs from cleared buffer"
    );
    *format = Some(vk::Format::R32_UINT);
    startup_texel_views::mark_texel_capable(placed.buffer, Arc::downgrade(&owner));
    let view = startup_texel_views::provide(&binding, vk::DescriptorType::UNIFORM_TEXEL_BUFFER)?;
    let slice = BufferSlice {
        buffer: placed.buffer,
        offset: 0,
        range: bytes,
        lease: Arc::new((view.lease, owner)),
    };
    Ok((slice, view.view))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(SEMANTIC), &((7u16 << 2) | 3).to_le_bytes())?;
        m.put_u64(m.g(ROOT), 0x10000)?;
        m.put_u32(0x10008, 1)?;
        m.put_u32(0x1000c, 0x1004)?;
        m.put_u64(0x10028, 0x20000)?;
        m.put_u64(0x20008, 0x10000)?;
        Ok(m)
    }

    #[test]
    fn sampled_record_requires_semantic_and_backlink() -> Result<()> {
        let mut m = fixture()?;
        assert_eq!(sampled(&m, 7)?, (0x10000, 0x20000, 4));
        assert!(sampled(&m, 8).is_err());
        m.put_u64(0x20008, 0x11000)?;
        assert!(sampled(&m, 7).is_err());
        m.put_u64(0x20008, 0x10000)?;
        for record in [0, u64::MAX - 8] {
            m.put_u64(0x10028, record)?;
            assert!(sampled(&m, 7).is_err());
        }
        m.put_u64(0x10028, 0x20000)?;
        m.write(m.g(SEMANTIC), &0u16.to_le_bytes())?;
        assert!(sampled(&m, 0).is_err());
        Ok(())
    }

    #[test]
    fn sampled_size_matches_keyed_dword_product() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(0x10008, u32::MAX / 4)?;
        assert_eq!(sampled(&m, 7)?.2, 0xffff_fffc);
        for count in [0, u32::MAX / 4 + 1] {
            m.put_u32(0x10008, count)?;
            assert!(sampled(&m, 7).is_err());
        }
        m.put_u32(0x10008, 1)?;
        m.put_u32(0x1000c, 8)?;
        assert!(sampled(&m, 7).is_err());
        Ok(())
    }
}
