//! Job 82 lane camera and inherited CS280 slots before hardware table packing.
use super::{camera, water_row_resources, water_row_temporal};
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

// 011E1A03..1D selects the lane camera for BindRenderPhaseDefaultState.
// 07487391 is the projection block, not the separate A286 frame row.
pub(super) fn projection(
    m: &dyn TitleMemory,
    phase: usize,
    tls: usize,
) -> Result<[u8; camera::P_BYTES]> {
    Ok(camera_blocks(m, phase, tls)?.1)
}

pub(super) fn camera_blocks(
    m: &dyn TitleMemory,
    phase: usize,
    tls: usize,
) -> Result<([u8; camera::T_BYTES], [u8; camera::P_BYTES])> {
    let at = camera_address(m, phase, tls)?;
    let mut bytes = [0; camera::SNAPSHOT_BYTES];
    m.read(at, &mut bytes)?;
    ensure!(bytes[0x716] == 1, "job 82 camera mode {}", bytes[0x716]);
    Ok(camera::transform_and_projection(
        &camera::CameraSnapshot::from_bytes(&bytes)?,
    ))
}

pub(super) fn camera_address(m: &dyn TitleMemory, phase: usize, tls: usize) -> Result<usize> {
    ensure!(phase != 0, "missing job 82 camera phase");
    let lane = m.u8_at(tls.checked_sub(tls::LANE).context("missing camera lane")?)?;
    let at = phase
        .checked_add(0x7c0 + 0x730 * usize::from(lane))
        .context("job 82 camera overflow")?;
    at.checked_add(camera::SNAPSHOT_BYTES)
        .context("job 82 camera end")?;
    Ok(at)
}

pub(super) fn inherited(m: &dyn TitleMemory, hash: u32) -> Result<Option<usize>> {
    // Standard RDP class zero ids at 0654DBEB, DC24, DC70, DCA9.
    // 02349A02..38 binds the pair and indexed frame wrappers.
    Ok(Some(match hash {
        0xfe00_aecb => water_row_resources::indexed(m, 0)?,
        0x819f_baec => water_row_resources::indexed(m, 3)?,
        0x4ce9_4b63 => water_row_resources::depth(m)?,
        0xaab0_ccb1 => m.global_ptr(0x0D6F_ABF8)?,
        // Class one 02998910 -> 00935E06..2E.
        0x8338_771c => water_row_temporal::current_storage(m)?,
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn depth_reads_worker_camera_and_current_bank() -> Result<()> {
        let mut m = FakeMemory::default();
        let phase = 0x20000;
        let base = 0x50000;
        m.put_u8(base - tls::LANE, 1)?;
        let mut bytes = [0; camera::SNAPSHOT_BYTES];
        bytes[0x716] = 1;
        bytes[0x280..0x284].copy_from_slice(&2.5f32.to_le_bytes());
        m.write(phase + 0x7c0 + 0x730, &bytes)?;
        assert_eq!(&projection(&m, phase, base)?[..4], &2.5f32.to_le_bytes());
        m.put_u32(m.g(0x0B3F_0700), 1)?;
        m.put_u64(m.g(0x0B3F_2608), 0x98760)?;
        assert_eq!(inherited(&m, 0x8338_771c)?, Some(0x98760));
        assert_eq!(inherited(&m, 0xdeadbeef)?, None);
        Ok(())
    }
}
