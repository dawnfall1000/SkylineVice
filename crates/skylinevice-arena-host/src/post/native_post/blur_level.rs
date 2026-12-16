//! Blur level constants at 062A3170..062A324A and 062A357C..062A360A.
use super::rec_blur::BlurParams;
use anyhow::{Result, ensure};
use ash::vk::Extent2D;

pub(super) fn record(
    params: &BlurParams,
    extent: Extent2D,
    level: u8,
    end: i32,
    scalar: f32,
    analysis: bool,
) -> Result<[u8; 64]> {
    ensure!(
        extent.width != 0 && extent.height != 0,
        "empty blur source {extent:?}"
    );
    let step = if analysis { 2.0f32 } else { 1.0 };
    let mut bytes = [0; 64];
    bytes[..4].copy_from_slice(&(step / extent.width as f32).to_le_bytes());
    bytes[4..8].copy_from_slice(&(step / extent.height as f32).to_le_bytes());
    bytes[8..12].copy_from_slice(&u32::from(level).to_le_bytes());
    bytes[12..16].copy_from_slice(&5u32.to_le_bytes());
    bytes[16..20].copy_from_slice(&end.to_le_bytes());
    bytes[20..24].copy_from_slice(&scalar.to_le_bytes());
    // Synthesis retains the analysis tail verbatim, including float payload bits.
    bytes[24..48].copy_from_slice(&params.0[0xe4..0xfc]);
    bytes[48..52].copy_from_slice(&u32::from(params.0[0xe3]).to_le_bytes());
    bytes[52..].copy_from_slice(&params.0[0xfc..0x108]);
    Ok(bytes)
}

/// 03853074 supplies T[0..5] to the range-173 fade operation. The second
/// bank U participates in the stock admission check but is not sampled here.
pub(super) fn acquire(
    image: usize,
    frame: &super::frame_contract::PostFrame,
    index: i32,
) -> Result<super::live_env::AttestedTarget> {
    use super::live_env::{TargetOwner, attest_target};
    ensure!((0..5).contains(&index), "invalid blur bank index {index}");
    let cell = super::po25::cell::BANK_T + 8 * index as u32;
    let owner = TargetOwner::Keyed {
        cell,
        name: "fade pyramid T",
        creator: "second colour bank AD00AD",
    };
    // SAFETY: this is the mapped job image and a cell from the title bank.
    let views = unsafe { attest_target(image, frame.frame.device_epoch, owner, frame) }?;
    let attachment = views.attachment("fade pyramid")?;
    let sampled = views.sampled("fade pyramid")?;
    // SAFETY: the factory attested this backing and the draw runs in range 173.
    let transient = unsafe {
        crate::startup_output::startup_transient_transition::acquire_transient_texture(
            image as *const u8,
            attachment.backing_identity,
            173,
        )
    }?;
    ensure!(
        transient.image == attachment.facts.fact().image
            && transient.image == sampled.facts.fact().image,
        "fade pyramid backing changed at {cell:08X}"
    );
    Ok(views)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_passes_preserve_the_analysis_tail() -> Result<()> {
        let mut params = BlurParams([0xcc; 0x110]);
        params.0[0xe3] = 0xfe;
        let tail = [0x7fa1_2345u32, 2, 3, 4, 5, 6, 7, 8, 0xffc5_4321];
        params.0[0xe4..0x108].copy_from_slice(tail.map(u32::to_le_bytes).as_flattened());
        let extent = Extent2D {
            width: 8,
            height: 16,
        };
        for (analysis, dx, dy) in [
            (true, 0x3e80_0000u32, 0x3e00_0000u32),
            (false, 0x3e00_0000, 0x3d80_0000),
        ] {
            let expected = [
                dx,
                dy,
                0xff,
                5,
                0xffff_fffd,
                0x8000_0000,
                0x7fa1_2345,
                2,
                3,
                4,
                5,
                6,
                0xfe,
                7,
                8,
                0xffc5_4321,
            ];
            let bytes = record(&params, extent, 255, -3, -0.0, analysis)?;
            assert_eq!(
                bytes.as_slice(),
                expected.map(u32::to_le_bytes).as_flattened()
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_either_empty_source_dimension() {
        for (width, height) in [(0, 1), (1, 0), (0, 0)] {
            let extent = Extent2D { width, height };
            assert!(record(&BlurParams::zeroed(), extent, 0, 0, 1.0, true).is_err());
        }
    }
}
