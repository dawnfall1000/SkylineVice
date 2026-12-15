//! Job 82 viewport projection (08210465..082105AF, 082118FC..08211B74).
//! CS1127..1129 load only P+C0h..CFh. The secondary view below reproduces
//! that origin, not the unused matrix updates of ActivateRetailCameraConstants.
use super::camera;
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, bail, ensure};

const INITIAL: u32 = 0x0CDC_6B40;
const SCENE: u32 = 0x0BE8_5980;
const PARITY: u32 = 0x0BED_0A50;
const DIRECTION: u32 = 0x0D51_BA60;
const SCALE: u32 = 0x09C7_E4AC;

fn secondary(m: &dyn TitleMemory, tls: usize) -> Result<bool> {
    let flags = tls.checked_sub(tls::THREAD_FLAGS).context("particle TLS")?;
    Ok(m.u8_at(flags)? & 6 != 0)
}

fn source(m: &dyn TitleMemory, tls: usize, viewport: u8) -> Result<usize> {
    match viewport {
        // 061FB299..2B5 copies [DCCA190]+10h into this persistent camera
        // when available. 082104D3 always activates the copy.
        0 => Ok(m.global(INITIAL)),
        1 => {
            let bank = (m.u32_at(m.global(PARITY))? ^ u32::from(secondary(m, tls)?)) as i32;
            m.global(SCENE)
                .checked_add_signed(bank as isize * 0x3360 + 0x30F0)
                .context("particle viewport scene bank")
        }
        2 if secondary(m, tls)? => {
            let base = m.global_ptr(0x0BED_1C68)?;
            ensure!(base != 0, "missing particle secondary scene");
            let lane = m.u8_at(tls.checked_sub(tls::LANE).context("particle camera lane")?)?;
            base.checked_add(0x7A0 + usize::from(lane) * 0x730)
                .context("particle secondary camera")
        }
        2 => {
            let base = m.global_ptr(0x0BED_1C70)?;
            ensure!(base != 0, "missing particle main scene camera");
            Ok(base)
        }
        _ => bail!("unknown particle viewport {viewport}"),
    }
}

// 0196A1E9..0196A25A. Keep the host reciprocal estimate and one fused
// refinement, since truncating a rounded quotient can change the sector.
fn packed_origin(xyz: [f32; 3]) -> [u8; 16] {
    use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ss, _mm_set_ss};
    // SAFETY: SSE is baseline on x86-64. All operands are registers.
    let r = unsafe { _mm_cvtss_f32(_mm_rcp_ss(_mm_set_ss(32.0))) };
    let reciprocal = (-32.0f32).mul_add(r, 1.0).mul_add(r, r);
    let mut origin = [0; 16];
    for (i, &x) in xyz[..2].iter().enumerate() {
        let q = (x * reciprocal).trunc();
        let local = (-32.0f32).mul_add(q, x);
        // VCVTTPS2DQ yields INT_MIN on invalid input before VPACKSSDW.
        let sector = if (-2147483648.0..2147483648.0).contains(&q) {
            q as i32
        } else {
            i32::MIN
        };
        let packed = sector.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        origin[4 * i..4 * i + 4].copy_from_slice(&local.to_le_bytes());
        origin[12 + 2 * i..14 + 2 * i].copy_from_slice(&packed.to_le_bytes());
    }
    origin[8..12].copy_from_slice(&xyz[2].to_le_bytes());
    origin
}

pub(super) fn projection(
    m: &dyn TitleMemory,
    _phase: usize,
    tls: usize,
    viewport: u8,
) -> Result<[u8; camera::P_BYTES]> {
    let at = source(m, tls, viewport)?;
    at.checked_add(camera::SNAPSHOT_BYTES)
        .context("particle camera end")?;
    let mut bytes = [0; camera::SNAPSHOT_BYTES];
    m.read(at, &mut bytes)?;
    if bytes[camera::MODE] != 1 {
        // 0136119D..11F3 selects 0853DB00 with C+40h and a zero-sector
        // origin. VMULPS gives negative zero for X/Y and VINSERTPS clears Z.
        bytes.copy_within(0x40..0x200, camera::SPAN_OFFSET);
        bytes[camera::ORIGIN..camera::ORIGIN + 16].fill(0);
        for i in [0, 4] {
            bytes[camera::ORIGIN + i..camera::ORIGIN + i + 4]
                .copy_from_slice(&(-0.0f32).to_le_bytes());
        }
    } else if viewport == 1 {
        // The title copies the bank camera into CDC7290 and rewrites its
        // translation. Compute the consumed lane locally without touching TLS.
        let scale = m.f32_at(m.global(SCALE))?;
        let mut xyz = [0.0; 3];
        for (i, x) in xyz.iter_mut().enumerate() {
            let direction = m.f32_at(m.global(DIRECTION) + i * 4)?;
            let position = m.f32_at(m.global(INITIAL) + 0xF0 + i * 4)?;
            *x = direction.mul_add(scale, position);
        }
        bytes[camera::ORIGIN..camera::ORIGIN + 16].copy_from_slice(&packed_origin(xyz));
    }
    Ok(camera::transform_and_projection(&camera::CameraSnapshot::from_bytes(&bytes)?).1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x80000;

    fn camera_at(m: &mut FakeMemory, at: usize, x: f32) -> Result<()> {
        m.put_u8(at + camera::MODE, 1)?;
        m.put_f32(at + camera::ORIGIN, x)
    }

    fn eye(row: &[u8; camera::P_BYTES]) -> [f32; 4] {
        std::array::from_fn(|i| {
            f32::from_le_bytes(row[0xC0 + i * 4..0xC4 + i * 4].try_into().unwrap())
        })
    }

    #[test]
    fn job_camera_and_view_two_follow_distinct_owners() -> Result<()> {
        let mut m = FakeMemory::default();
        let initial = m.g(INITIAL);
        camera_at(&mut m, initial, 11.)?;
        m.put_u64(m.g(0x0BED_1C70), 0x10000)?;
        m.put_u64(m.g(0x0BED_1C68), 0x20000)?;
        camera_at(&mut m, 0x10000, 13.)?;
        camera_at(&mut m, 0x20000 + 0x7A0 + 2 * 0x730, 17.)?;
        assert_eq!(eye(&projection(&m, 0, TLS, 0)?)[0], -11.);
        assert_eq!(eye(&projection(&m, 0, TLS, 2)?)[0], -13.);
        m.put_u8(TLS - tls::THREAD_FLAGS, 4)?;
        m.put_u8(TLS - tls::LANE, 2)?;
        assert_eq!(eye(&projection(&m, 0, TLS, 2)?)[0], -17.);
        assert!(projection(&m, 0, TLS, 3).is_err());
        Ok(())
    }

    #[test]
    fn view_one_uses_signed_bank_and_replaces_copied_origin() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(TLS - tls::THREAD_FLAGS, 2)?;
        m.put_u32(m.g(PARITY), u32::MAX)?;
        let bank = m.g(SCENE) - 2 * 0x3360 + 0x30F0;
        camera_at(&mut m, bank, 99.)?;
        m.put_f32(m.g(SCALE), 20000.)?;
        m.put_f32(m.g(DIRECTION), 1.)?;
        m.put_f32(m.g(DIRECTION) + 4, -1.)?;
        m.put_f32(m.g(INITIAL) + 0xF0, 1.25)?;
        m.put_f32(m.g(INITIAL) + 0xF8, 7.)?;
        assert_eq!(
            eye(&projection(&m, 0, TLS, 1)?),
            [-20001.25, 20000., -7., 1.]
        );
        assert_eq!(m.f32_at(bank + camera::ORIGIN)?, 99.);
        Ok(())
    }

    #[test]
    fn nonordinary_camera_uses_zero_origin_and_sector_pack_saturates() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_f32(m.g(INITIAL) + camera::ORIGIN, 99.)?;
        assert_eq!(eye(&projection(&m, 0, TLS, 0)?), [0., 0., 0., 1.]);
        let row = packed_origin([2_000_000., -2_000_000., 1.]);
        assert_eq!(&row[12..14], &i16::MAX.to_le_bytes());
        assert_eq!(&row[14..], &i16::MIN.to_le_bytes());
        let row = packed_origin([-63.75, 63.75, 1.]);
        assert_eq!(&row[12..14], &(-1i16).to_le_bytes());
        assert_eq!(&row[14..], &1i16.to_le_bytes());
        Ok(())
    }
}
