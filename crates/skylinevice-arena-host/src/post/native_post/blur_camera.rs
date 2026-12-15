//! Scheduler camera inputs to the blur constant record at 062A1CF0..062A1DAF.

use super::po16::cell::{CAMERA_INDEX, CAMERA_ROWS};
use super::rec_blur::BlurCamera;
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};
use anyhow::{Context, Result, ensure};

const CAMERA_HOOK: u32 = 0x0A3E_9C98;

pub(super) fn live() -> Result<BlurCamera> {
    capture(&ImageMemory::live()?, guest_tls())
}

fn capture(mem: &dyn TitleMemory, tls_base: Option<usize>) -> Result<BlurCamera> {
    let flags_at = tls_base
        .and_then(|base| base.checked_sub(tls::THREAD_FLAGS))
        .context("MissingPublication: blur camera has no guest TLS for 062A1D17")?;
    // At 062A36EE a callback can change the flags before the scheduler read.
    ensure!(
        mem.u64_at(mem.global(CAMERA_HOOK))? == 0,
        "MissingPublication: blur camera callback [0A3E9C98] at 062A36EE has no native result"
    );
    let flags = mem.u32_at(flags_at)?;
    let slot = if flags & 0x26 != 0 { 0x5C } else { 0x58 };
    let index = mem.u32_at(mem.global(CAMERA_INDEX) + slot)? as i32;
    let row = mem
        .global(CAMERA_ROWS)
        .checked_add_signed(index as isize * 0x730)
        .context("blur camera row address overflow")?;
    let mut camera = BlurCamera {
        near: mem.f32_at(row + 0x6D0)?,
        far: mem.f32_at(row + 0x6D4)?,
        perspective: mem.u8_at(row + 0x714)? == 1,
        data_6f0: [0.0; 2],
        vector_550: [0.0; 4],
    };
    if camera.perspective {
        camera.data_6f0 = [mem.f32_at(row + 0x6F0)?, mem.f32_at(row + 0x6F4)?];
    } else {
        // 062A2C9B loads the alternate vector instead of the perspective pair.
        for (i, value) in camera.vector_550.iter_mut().enumerate() {
            *value = mem.f32_at(row + 0x550 + i * 4)?;
        }
    }
    Ok(camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10_0000;

    // Leave the unselected slot and camera lanes unmapped to catch speculative reads.
    #[derive(Default)]
    struct Strict(FakeMemory);

    impl TitleMemory for Strict {
        fn global(&self, va: u32) -> usize {
            self.0.global(va)
        }
        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            assert!((address..address + out.len()).all(|p| self.0.bytes.contains_key(&p)), "unexpected read at {address:#x}");
            self.0.read(address, out)
        }
        fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
            self.0.write(address, bytes)
        }
    }

    #[test]
    fn perspective_reads_only_the_signed_primary_row() -> Result<()> {
        let mut mem = Strict::default();
        mem.put_u64(mem.global(0x0A3E_9C98), 0)?;
        mem.put_u32(TLS - 0xF0, 0x19)?;
        mem.put_u32(mem.global(0x0E6B_6FE8), (-1i32) as u32)?;
        let row = mem.global(0x0DCC_8350) - 0x730;
        mem.put_f32(row + 0x6D0, 0.25)?;
        mem.put_f32(row + 0x6D4, 128.0)?;
        mem.put_u8(row + 0x714, 1)?;
        mem.put_f32(row + 0x6F0, -2.0)?;
        mem.put_f32(row + 0x6F4, 3.0)?;
        assert_eq!(
            capture(&mem, Some(TLS))?,
            BlurCamera { near: 0.25, far: 128.0, perspective: true, data_6f0: [-2.0, 3.0], vector_550: [0.0; 4] }
        );
        Ok(())
    }

    #[test]
    fn secondary_flags_select_the_other_slot_and_non_one_uses_the_vector() -> Result<()> {
        let mut mem = Strict::default();
        mem.put_u64(mem.global(0x0A3E_9C98), 0)?;
        mem.put_u32(mem.global(0x0E6B_6FEC), 2)?;
        let row = mem.global(0x0DCC_8350) + 2 * 0x730;
        mem.put_f32(row + 0x6D0, -3.0)?;
        mem.put_f32(row + 0x6D4, 7.0)?;
        mem.put_u8(row + 0x714, 2)?;
        for (i, v) in [1.0, 5.0, 8.0, 2.0].into_iter().enumerate() {
            mem.put_f32(row + 0x550 + i * 4, v)?;
        }
        for flags in [2, 4, 0x20, 0x26] {
            mem.put_u32(TLS - 0xF0, flags)?;
            let camera = capture(&mem, Some(TLS))?;
            assert!(!camera.perspective);
            assert_eq!(camera.data_6f0, [0.0; 2]);
            assert_eq!(camera.depth_transform(), [2.0, 3.0, -3.0, 10.0]);
        }
        Ok(())
    }

    #[test]
    fn missing_tls_and_active_hook_prevent_scheduler_reads() -> Result<()> {
        let mut mem = Strict::default();
        assert!(capture(&mem, None).unwrap_err().to_string().contains("guest TLS"));
        mem.put_u64(mem.global(0x0A3E_9C98), 1 << 32)?;
        assert!(capture(&mem, Some(TLS)).unwrap_err().to_string().contains("062A36EE"));
        Ok(())
    }
}
