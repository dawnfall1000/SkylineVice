use anyhow::{Result, bail, ensure};
use ash::vk;

#[derive(Clone, Copy, Debug)]
pub(crate) struct TxdSampledView {
    pub(crate) format: vk::Format,
    pub(crate) components: vk::ComponentMapping,
}

/// Default sampled view emitted by the mounted retail TxdStore loader.
///
/// Pass the catalogued engine format at texture +0x3f, flags at +0xe, and
/// default selector at +0x4c. The caller must establish the stock default
/// view path with no override. This maps the texel encoding and sampled
/// channels. The image owner validates the actual device and subresources.
pub(crate) fn resolve_txd_sampled_view(
    engine_format: u8,
    texture_flags: u16,
    selector: u16,
) -> Result<TxdSampledView> {
    ensure!(
        (texture_flags, selector) == (0x8, 2),
        "unsupported TxdStore sampled view flags {texture_flags:#x}, selector {selector:#x}"
    );
    use vk::ComponentSwizzle as C;
    use vk::Format as F;
    const RGBA: [C; 4] = [C::R, C::G, C::B, C::A];
    const RED: [C; 4] = [C::R, C::ZERO, C::ZERO, C::ONE];
    const RED_GREEN: [C; 4] = [C::R, C::G, C::ZERO, C::ONE];

    // At 0x0021981d the sampled arm calls the stock selector at 0x01342f90.
    // For these exact requests its hardware format and routing agree with
    // the base table at 0x09e8df00 + 8 * (engine_format - 2).
    let (format, [r, g, b, a]) = match engine_format {
        0x0a => (F::R16G16B16A16_SFLOAT, RGBA),      // 0x47 / 0xfac
        0x18 => (F::A2B10G10R10_UNORM_PACK32, RGBA), // 0x32 / 0xfac
        0x1c => (F::R8G8B8A8_UNORM, RGBA),           // 0x38 / 0xfac
        0x1d => (F::R8G8B8A8_SRGB, RGBA),            // 0x82 / 0xfac
        0x22 => (F::R16G16_SFLOAT, RED_GREEN),       // 0x1d / 0x22c
        0x29 => (F::R32_SFLOAT, RED),                // 0x16 / 0x204
        0x31 => (F::R8G8_UNORM, RED_GREEN),          // 0x0e / 0x22c
        0x36 => (F::R16_SFLOAT, RED),                // 0x0d / 0x204
        0x38 => (F::R16_UNORM, RED),                 // 0x07 / 0x204
        0x3d => (F::R8_UNORM, RED),                  // 0x01 / 0x204
        0x41 => (F::R8_UNORM, [C::ZERO, C::ZERO, C::ZERO, C::R]), // 0x01 / 0x800
        0x47 => (F::BC1_RGBA_UNORM_BLOCK, RGBA),     // 0xa9 / 0xfac
        0x48 => (F::BC1_RGBA_SRGB_BLOCK, RGBA),      // 0xaa / 0xfac
        0x4a => (F::BC2_UNORM_BLOCK, RGBA),          // 0xab / 0xfac
        0x4d => (F::BC3_UNORM_BLOCK, RGBA),          // 0xad / 0xfac
        0x4e => (F::BC3_SRGB_BLOCK, RGBA),           // 0xae / 0xfac
        0x50 => (F::BC4_UNORM_BLOCK, RED),           // 0xaf / 0x204
        0x53 => (F::BC5_UNORM_BLOCK, RED_GREEN),     // 0xb1 / 0x22c
        0x57 => (F::R8G8B8A8_UNORM, [C::B, C::G, C::R, C::A]), // 0x38 / 0xf2e
        0x5f => (F::BC6H_UFLOAT_BLOCK, [C::R, C::G, C::B, C::ONE]), // 0xb3 / 0x3ac
        0x62 => (F::BC7_UNORM_BLOCK, RGBA),          // 0xb5 / 0xfac
        0x63 => (F::BC7_SRGB_BLOCK, RGBA),           // 0xb6 / 0xfac
        _ => bail!("unsupported TxdStore sampled engine format {engine_format:#x}"),
    };
    Ok(TxdSampledView {
        format,
        components: vk::ComponentMapping { r, g, b, a },
    })
}
