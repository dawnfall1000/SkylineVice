//! 062F9E73..062F9EC6 derives the proxy viewport from the selected mip.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use ash::vk::Extent2D;

const VIEW: u32 = 0x0D6F_F300;

pub(super) fn extent(m: &dyn TitleMemory) -> Result<Extent2D> {
    let wrapper = m.global_ptr(VIEW)?;
    ensure!(wrapper != 0, "missing D6FF300 proxy view");
    let mut fields = [0; 11];
    wrapper
        .checked_add(0x13)
        .context("proxy view address overflow")?;
    m.read_gpu_input(wrapper + 8, &mut fields)?;
    let backing = usize::from_le_bytes(fields[..8].try_into()?);
    ensure!(backing != 0, "missing D6FF300 proxy backing");
    let mip = (fields[0x12 - 8] >> 1) & 15;
    let mut dims = [0; 4];
    backing
        .checked_add(0x3c)
        .context("proxy backing address overflow")?;
    m.read_gpu_input(backing + 0x38, &mut dims)?;
    let dimension = |bytes| u32::from(u16::from_le_bytes(bytes) >> mip).max(1);
    Ok(Extent2D {
        width: dimension([dims[0], dims[1]]),
        height: dimension([dims[2], dims[3]]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn proxy_extent_uses_only_mip_bits_and_clamps_each_axis() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(VIEW), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u32(0x30038, (3 << 16) | 1027)?;
        m.put_u8(0x20012, 0xe1 | (2 << 1))?;
        assert_eq!(
            extent(&m)?,
            Extent2D {
                width: 256,
                height: 1
            }
        );
        m.put_u8(0x20012, 0)?;
        assert_eq!(
            extent(&m)?,
            Extent2D {
                width: 1027,
                height: 3
            }
        );
        m.put_u8(0x20012, 0xff)?;
        assert_eq!(
            extent(&m)?,
            Extent2D {
                width: 1,
                height: 1
            }
        );
        Ok(())
    }

    #[test]
    fn proxy_extent_requires_live_view_and_backing() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(extent(&m).is_err());
        m.put_u64(m.g(VIEW), 0x20000)?;
        assert!(extent(&m).is_err());
        m.put_u64(0x20008, u64::MAX)?;
        assert!(extent(&m).is_err());
        Ok(())
    }
}
