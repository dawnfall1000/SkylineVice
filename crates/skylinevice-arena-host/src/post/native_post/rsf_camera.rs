//! Engine camera lanes for the regular mode-6 reconstruction request.
//! Keep the outer reset byte separate from the history decision in 062EAE60.

use super::po16::cell::{BANK_INDEX, CAMERA_INDEX, CAMERA_ROWS};
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CameraInputs {
    pub near: f32,
    pub far: f32,
    pub lens: f32,
    pub jitter: [f32; 2],
    pub index: i32,
    pub reset_byte: u8,
    pub nested_byte: u8,
    pub bank: i32,
    pub scale: f32,
}

/// Render and reconstruction dimensions (width, height) from the validated
/// TAA2 owner. The later display request can have a different extent.
pub(super) fn taa_sizes(mem: &dyn TitleMemory, owner: usize) -> Result<[u32; 4]> {
    let sizes = [
        mem.u32_at(owner + 0x44)?,
        mem.u32_at(owner + 0x48)?,
        mem.u32_at(owner + 0x4C)?,
        mem.u32_at(owner + 0x50)?,
    ];
    ensure!(
        !sizes.contains(&0),
        "MissingPublication: TAA2 render/reconstruction dimensions {sizes:?}"
    );
    Ok(sizes)
}

/// The caller identifies the live TAA2 owner and the normal +68 slot.
/// These are raw title inputs. Projection and motion conventions still need
/// to be reconciled with the provider before evaluating a frame.
pub(super) fn capture(
    mem: &dyn TitleMemory,
    tls_base: Option<usize>,
    owner: usize,
) -> Result<CameraInputs> {
    let flags_at = tls_base
        .and_then(|base| base.checked_sub(tls::THREAD_FLAGS))
        .context("MissingPublication: RSF camera has no guest TLS for 03842062")?;
    // At 03837ED4 the post bank is saved independently of the camera slot.
    let bank = mem.u32_at(mem.global(BANK_INDEX))? as i32;
    ensure!(
        mem.u64_at(mem.global(0x0A3E_9C98))? == 0,
        "MissingPublication: RSF camera callback at 0384204B has no native result"
    );
    // 03842059..038420C3 and 062EAF88..062EAFD3 select the same scheduler
    // field. Its +5C slot aliases E6B6FEC, already captured above.
    let index = if mem.u32_at(flags_at)? & 0x26 != 0 {
        bank
    } else {
        mem.u32_at(mem.global(CAMERA_INDEX) + 0x58)? as i32
    };
    ensure!(
        matches!(index, 0 | 1),
        "MissingPublication: RSF camera slot {index} outside the TAA2 jitter ring"
    );
    let row = mem.global(CAMERA_ROWS) + index as usize * 0x730;
    let jitter = owner + 0x190 + index as usize * 16;
    let bank_byte = |va| {
        let address = mem.global(va).checked_add_signed(bank as isize)
            .context("RSF camera bank address overflow")?;
        mem.u8_at(address)
    };
    Ok(CameraInputs {
        // 038421A3..038421EC, input +40 and +48.
        near: mem.f32_at(row + 0x6D0)?,
        far: mem.f32_at(row + 0x6D4)?,
        lens: mem.f32_at(row + 0x6D8)? * mem.f32_at(mem.global(0x09C7_E294))?,
        jitter: [mem.f32_at(jitter)?, mem.f32_at(jitter + 4)?],
        index,
        // 03842171..0384219C preserves all bits except the low reset bit.
        reset_byte: bank_byte(0x0BF0_E5F2)? ^ 1,
        nested_byte: bank_byte(0x0BF0_E5F0)?,
        bank,
        scale: mem.f32_at(mem.global(0x0E79_118C))? * mem.f32_at(mem.global(0x09C7_A08C))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10_0000;
    const OWNER: usize = 0x20_0000;

    #[test]
    fn taa_sizes_preserve_both_extents_and_reject_empty_dimensions() -> Result<()> {
        let mut mem = FakeMemory::default();
        for sizes in [[2560, 1440, 2560, 1440], [2560, 1440, 3840, 2160]] {
            for (i, value) in sizes.into_iter().enumerate() {
                mem.put_u32(OWNER + 0x44 + i * 4, value)?;
            }
            assert_eq!(taa_sizes(&mem, OWNER)?, sizes);
            for (i, value) in sizes.into_iter().enumerate() {
                let at = OWNER + 0x44 + i * 4;
                mem.put_u32(at, 0)?;
                assert!(taa_sizes(&mem, OWNER).is_err());
                mem.put_u32(at, value)?;
            }
        }
        Ok(())
    }

    #[test]
    fn scheduler_slot_drives_both_camera_and_raw_jitter() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(0x0E6B_6FE8), 0)?;
        mem.put_u32(mem.g(0x0E6B_6FEC), 1)?;
        mem.put_u8(mem.g(0x0BF0_E5F3), 0xAD)?;
        mem.put_u8(mem.g(0x0BF0_E5F1), 0x82)?;
        mem.put_f32(mem.g(0x09C7_E294), 0.125)?;
        mem.put_f32(mem.g(0x0E79_118C), 1.25)?;
        mem.put_f32(mem.g(0x09C7_A08C), 0.25)?;
        for slot in 0..2 {
            let row = mem.g(0x0DCC_8350) + slot * 0x730;
            let delta = slot as f32;
            mem.put_f32(row + 0x6D0, 0.25 + delta)?;
            mem.put_f32(row + 0x6D4, 512.0 + delta)?;
            mem.put_f32(row + 0x6D8, 24.0 + delta)?;
            mem.put_f32(OWNER + 0x190 + slot * 16, -0.5 + delta)?;
            mem.put_f32(OWNER + 0x194 + slot * 16, 0.125 - delta)?;
        }
        for (flags, index) in [(0, 0), (0x19, 0), (2, 1), (4, 1), (0x20, 1), (0x26, 1)] {
            mem.put_u32(TLS - 0xF0, flags)?;
            let delta = index as f32;
            assert_eq!(
                capture(&mem, Some(TLS), OWNER)?,
                CameraInputs {
                    near: 0.25 + delta,
                    far: 512.0 + delta,
                    lens: 3.0 + delta * 0.125,
                    jitter: [-0.5 + delta, 0.125 - delta],
                    index,
                    reset_byte: 0xAC,
                    nested_byte: 0x82,
                    bank: 1,
                    scale: 0.3125,
                }
            );
        }
        Ok(())
    }

    #[test]
    fn signed_bank_and_raw_float_bits_are_preserved() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(0x0E6B_6FEC), u32::MAX)?;
        mem.put_u8(mem.g(0x0BF0_E5F1), 0xC0)?;
        mem.put_u8(mem.g(0x0BF0_E5EF), 0x7F)?;
        mem.put_f32(mem.g(0x0DCC_8350) + 0x6D4, f32::INFINITY)?;
        mem.put_f32(OWNER + 0x190, -0.0)?;
        let inputs = capture(&mem, Some(TLS), OWNER)?;
        assert_eq!((inputs.bank, inputs.reset_byte, inputs.nested_byte), (-1, 0xC1, 0x7F));
        assert_eq!(inputs.far, f32::INFINITY);
        assert_eq!(inputs.jitter[0].to_bits(), (-0.0f32).to_bits());
        Ok(())
    }

    #[test]
    fn unresolved_tls_hook_or_ring_never_returns_a_camera() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(capture(&mem, None, OWNER).unwrap_err().to_string().contains("guest TLS"));
        for index in [u32::MAX, 2] {
            mem.put_u32(mem.g(0x0E6B_6FE8), index)?;
            assert!(capture(&mem, Some(TLS), OWNER).unwrap_err().to_string().contains("jitter ring"));
        }
        mem.put_u64(mem.g(0x0A3E_9C98), 1 << 32)?;
        assert!(capture(&mem, Some(TLS), OWNER).unwrap_err().to_string().contains("0384204B"));
        Ok(())
    }
}
