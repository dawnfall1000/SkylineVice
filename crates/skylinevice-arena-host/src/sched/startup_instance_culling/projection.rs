//! Projection constants for 07487391, class F side 2 +50h (CS619 binding 3).

use crate::native_geometry::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};
use anyhow::{Context, Result, bail, ensure};

const BANK: u32 = 0x0BE8_5980;
const PARITY: u32 = 0x0BED_0A50;

pub(super) struct Projection {
    pub(super) bytes: [u8; 0x1e0],
    source: &'static str,
    camera: usize,
    mode: u8,
    parity: Option<i32>,
    flags: Option<u8>,
}

impl Projection {
    pub(super) fn summary(&self) -> String {
        let vector = |base: usize| -> [f32; 4] {
            std::array::from_fn(|i| {
                let offset = base + 4 * i;
                f32::from_le_bytes(self.bytes[offset..offset + 4].try_into().unwrap())
            })
        };
        format!(
            "source={} camera={:#x} mode={} parity={:?} flags={:?} origin={:?} matrix_first={:?} fnv1a64={:#018x} uploaded={}",
            self.source,
            self.camera,
            self.mode,
            self.parity,
            self.flags,
            vector(0xd0),
            vector(0),
            sv_shader::fnv1a64(&self.bytes),
            self.bytes.len()
        )
    }
}

fn bank_camera(base: usize, parity: i32, flags: u8) -> Result<usize> {
    let index = parity ^ i32::from(flags & 6 != 0);
    let offset = (index as isize)
        .checked_mul(0x3360)
        .context("projection bank index overflow")?;
    base.checked_add(0x3820)
        .and_then(|p| p.checked_add_signed(offset))
        .context("projection bank address overflow")
}

fn read(
    mem: &dyn TitleMemory,
    phase: u32,
    work: usize,
    tls_base: Option<usize>,
) -> Result<Projection> {
    // 024A0486, 024A0647..06A6, 024A0877..08D6. Only the embedded
    // camera selection depends on the worker's TLS and signed bank parity.
    let (source, camera, parity, flags) = match phase {
        18 | 86 => bail!("projection inherited from previous camera binding"),
        22..=28 | 48 | 85 => {
            let field = tls_base
                .and_then(|base| base.checked_sub(tls::THREAD_FLAGS))
                .context("missing projection thread flags")?;
            let flags = mem.u8_at(field)?;
            let parity = mem.u32_at(mem.global(PARITY))? as i32;
            (
                "bank",
                bank_camera(mem.global(BANK), parity, flags)?,
                Some(parity),
                Some(flags),
            )
        }
        _ => {
            ensure!(work != 0, "missing projection work");
            let field = work
                .checked_add(8)
                .context("projection work field overflow")?;
            ("work", mem.u64_at(field)? as usize, None, None)
        }
    };
    ensure!(camera != 0, "null projection camera");
    let mode = mem.u8_at(
        camera
            .checked_add(0x716)
            .context("projection camera overflow")?,
    )?;
    let mut block = [0u8; 0x1d0];
    if mode == 1 {
        // 024A0929..0952: alternate transforms include the real origin at C+400.
        mem.read(camera + 0x240, &mut block)?;
    } else {
        // 024A37AE..3801: insertps 34h leaves [-0, -0, +0, +0].
        mem.read(camera, &mut block[..0x1c0])?;
        block[0x1c0..0x1c4].copy_from_slice(&(-0.0f32).to_le_bytes());
        block[0x1c4..0x1c8].copy_from_slice(&(-0.0f32).to_le_bytes());
    }
    // 003ED389..3C8 selects the second camera block.
    let (_, bytes) = crate::startup_output::camera_constant_blocks(&block);
    Ok(Projection {
        bytes,
        source,
        camera,
        mode,
        parity,
        flags,
    })
}

pub(super) fn capture(phase: u32, work: usize) -> Result<Projection> {
    read(&ImageMemory::live()?, phase, work, guest_tls())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const WORK: usize = 0x10000;
    const CAMERA: usize = 0x20000;
    const TLS: usize = 0x30000;

    #[test]
    fn ordinary_camera_uses_selected_matrix_and_exact_origin_bits() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(read(&mem, 35, WORK, None).is_err());
        mem.put_u64(WORK + 8, CAMERA as u64)?;
        mem.put_f32(CAMERA + 0x40, 3.5)?;
        mem.write(CAMERA + 0x1c0, &[0xff; 16])?;
        mem.put_u8(CAMERA + 0x716, 2)?;
        let p = read(&mem, 35, WORK, None)?;
        assert_eq!(p.bytes.len(), 480);
        assert_eq!(&p.bytes[..4], &3.5f32.to_le_bytes());
        assert_eq!(
            &p.bytes[0xd0..0xe0],
            &[0, 0, 0, 128, 0, 0, 0, 128, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        mem.put_u8(CAMERA + 0x716, 1)?;
        mem.put_f32(CAMERA + 0x280, 7.25)?;
        let origin = [1u8; 16];
        mem.write(CAMERA + 0x400, &origin)?;
        let p = read(&mem, 35, WORK, None)?;
        assert_eq!(&p.bytes[..4], &7.25f32.to_le_bytes());
        assert_eq!(&p.bytes[0xd0..0xe0], &origin);
        Ok(())
    }

    #[test]
    fn signed_bank_selection_and_inherited_phases() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(WORK + 8, CAMERA as u64)?;
        mem.put_u32(mem.g(PARITY), (-1i32) as u32)?;
        let base = mem.g(BANK) + 0x3820;
        for phase in [22, 23, 24, 25, 26, 27, 28, 48, 85] {
            assert!(read(&mem, phase, WORK, None).is_err());
            for flags in [0, 2, 4, 0x20, 0x26] {
                mem.put_u8(TLS - tls::THREAD_FLAGS, flags)?;
                let p = read(&mem, phase, WORK, Some(TLS))?;
                let expected = if flags & 6 != 0 {
                    base - 2 * 0x3360
                } else {
                    base - 0x3360
                };
                assert_eq!(p.camera, expected);
            }
        }
        for phase in [18, 86] {
            assert!(read(&mem, phase, WORK, Some(TLS)).is_err());
        }
        for phase in [21, 29, 47, 49, 84, 87] {
            assert_eq!(read(&mem, phase, WORK, Some(TLS))?.camera, CAMERA);
        }
        assert!(bank_camera(0, -2, 0).is_err());
        assert!(bank_camera(usize::MAX, 0, 0).is_err());
        Ok(())
    }
}
