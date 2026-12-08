//! PS5 retail engine selectors, not AGC/Vulkan enum ordinals.
//! ELF 09E8DF00 + 8*(code-2) selects the format and default lane route;
//! 09E8DC40 + 4*(code-1) is the stride in bits, not always an image format.
//! See 01BCC554, 01342F90, 08516E77 and 08F25BF0..C3F.

use ash::vk;

#[derive(Clone, Copy, Debug)]
pub struct EngineVkFormat {
    pub format: vk::Format,
    /// Type for a single-layer 2D recipe. For inherited/override dimensions,
    /// use `engine_view_type_to_vk` with the actual backing and view shape.
    pub view_type: vk::ImageViewType,
    pub aspect: vk::ImageAspectFlags,
    pub swizzle: vk::ComponentMapping,
    /// Vulkan block bytes, not backing allocation stride or console plane pitch.
    pub bytes_per_block: u32,
    pub block_extent: vk::Extent3D,
    pub required_features: vk::FormatFeatureFlags,
}

/// Native format for an engine `0x76` (D16 + S8) depth root. Mode 2 views its stencil
/// plane (`08516D21 -> 00256670`), so the image must carry a stencil aspect:
/// `D16_UNORM_S8_UINT` when the device supports it as a sampled depth/stencil
/// attachment, otherwise the wider `D32_SFLOAT_S8_UINT` stand-in (D16 quantisation is
/// then the writer's concern, like the other wide stand-ins). `None` if neither works.
pub fn stencil_depth_format_0x76(
    features: impl Fn(vk::Format) -> vk::FormatFeatureFlags,
) -> Option<vk::Format> {
    let need = vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE;
    [vk::Format::D16_UNORM_S8_UINT, vk::Format::D32_SFLOAT_S8_UINT]
        .into_iter()
        .find(|&f| features(f).contains(need))
}

/// The ordinary path (mode 0) uses the base table's default routing. For an
/// active option-1 override at recipe+0x1b, call `alternate_recipe_format_to_vk`
/// with the second engine format (backing+0x4b) instead. Resolve format
/// inheritance and prove image/view compatibility in the caller. Mode 1 and 2
/// require a real depth/stencil producer and plane; modes 3..6 are not image views.
pub fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
    use vk::{ComponentSwizzle as S, Format as F};
    if view_mode != 0 {
        return match (view_mode, code) {
            (1, 0x14 | 0x28 | 0x37 | 0x76) => depth_format(code, false, false),
            (2, 0x14 | 0x76) => depth_format(code, true, false),
            _ => None,
        };
    }
    let (format, bytes, block) = match code {
        0x02 => (F::R32G32B32A32_SFLOAT, 16, 1),
        0x03 => (F::R32G32B32A32_UINT, 16, 1),
        0x04 => (F::R32G32B32A32_SINT, 16, 1),
        0x06 => (F::R32G32B32_SFLOAT, 12, 1),
        0x07 => (F::R32G32B32_UINT, 12, 1),
        0x08 => (F::R32G32B32_SINT, 12, 1),
        0x0a => (F::R16G16B16A16_SFLOAT, 8, 1),
        0x0b => (F::R16G16B16A16_UNORM, 8, 1),
        0x0c => (F::R16G16B16A16_UINT, 8, 1),
        0x0d => (F::R16G16B16A16_SNORM, 8, 1),
        0x0e => (F::R16G16B16A16_SINT, 8, 1),
        0x10 => (F::R32G32_SFLOAT, 8, 1),
        0x11 => (F::R32G32_UINT, 8, 1),
        0x12 => (F::R32G32_SINT, 8, 1),
        0x14 | 0x28 | 0x29 => (F::R32_SFLOAT, 4, 1),
        0x15 | 0x18 => (F::A2B10G10R10_UNORM_PACK32, 4, 1),
        0x16 => (F::A2B10G10R10_SNORM_PACK32, 4, 1),
        0x19 => (F::A2B10G10R10_UINT_PACK32, 4, 1),
        0x1a => (F::B10G11R11_UFLOAT_PACK32, 4, 1),
        0x1c | 0x57 => (F::R8G8B8A8_UNORM, 4, 1),
        0x1d | 0x5b => (F::R8G8B8A8_SRGB, 4, 1),
        0x1e => (F::R8G8B8A8_UINT, 4, 1),
        0x1f => (F::R8G8B8A8_SNORM, 4, 1),
        0x20 => (F::R8G8B8A8_SINT, 4, 1),
        0x22 => (F::R16G16_SFLOAT, 4, 1),
        0x23 => (F::R16G16_UNORM, 4, 1),
        0x24 => (F::R16G16_UINT, 4, 1),
        0x25 => (F::R16G16_SNORM, 4, 1),
        0x26 => (F::R16G16_SINT, 4, 1),
        0x2a => (F::R32_UINT, 4, 1),
        0x2b => (F::R32_SINT, 4, 1),
        0x31 => (F::R8G8_UNORM, 2, 1),
        0x32 => (F::R8G8_UINT, 2, 1),
        0x33 => (F::R8G8_SNORM, 2, 1),
        0x34 => (F::R8G8_SINT, 2, 1),
        0x36 => (F::R16_SFLOAT, 2, 1),
        0x37 | 0x38 | 0x76 => (F::R16_UNORM, 2, 1),
        0x39 => (F::R16_UINT, 2, 1),
        0x3a => (F::R16_SNORM, 2, 1),
        0x3b => (F::R16_SINT, 2, 1),
        0x3d | 0x41 => (F::R8_UNORM, 1, 1),
        0x3e => (F::R8_UINT, 1, 1),
        0x3f => (F::R8_SNORM, 1, 1),
        0x40 => (F::R8_SINT, 1, 1),
        0x43 => (F::E5B9G9R9_UFLOAT_PACK32, 4, 1),
        0x47 => (F::BC1_RGBA_UNORM_BLOCK, 8, 4),
        0x48 => (F::BC1_RGBA_SRGB_BLOCK, 8, 4),
        0x4a => (F::BC2_UNORM_BLOCK, 16, 4),
        0x4b => (F::BC2_SRGB_BLOCK, 16, 4),
        0x4d => (F::BC3_UNORM_BLOCK, 16, 4),
        0x4e => (F::BC3_SRGB_BLOCK, 16, 4),
        0x50 => (F::BC4_UNORM_BLOCK, 8, 4),
        0x51 => (F::BC4_SNORM_BLOCK, 8, 4),
        0x53 => (F::BC5_UNORM_BLOCK, 16, 4),
        0x54 => (F::BC5_SNORM_BLOCK, 16, 4),
        0x55 => (F::R5G6B5_UNORM_PACK16, 2, 1),
        0x56 => (F::A1R5G5B5_UNORM_PACK16, 2, 1),
        0x5f => (F::BC6H_UFLOAT_BLOCK, 16, 4),
        0x60 => (F::BC6H_SFLOAT_BLOCK, 16, 4),
        0x62 => (F::BC7_UNORM_BLOCK, 16, 4),
        0x63 => (F::BC7_SRGB_BLOCK, 16, 4),
        // Retail ELF: 09E8E288 -> AGC 0x88 (decimal 136), route 0xF2E;
        // 09EC55E0 -> layout 19, numeric type 0 (UNORM); 09EC581E
        // describes one 1×1×1 texel with four 4-bit channels. 09E8DE08
        // confirms 16 bits/texel; sampled switch 01343145 emits the same pair.
        // This is the bit-exact sampled representation, not an attachment
        // fallback (RTX 5080 does not expose COLOR_ATTACHMENT for it).
        0x73 => (F::B4G4R4A4_UNORM_PACK16, 2, 1),
        0x7f => (F::R4G4_UNORM_PACK8, 1, 1),
        _ => return None,
    };
    // Missing channels already read as (0,0,0,1) under Vulkan identity.
    // Packed formats compose the table routing with Vulkan's named bitfields;
    // e.g. 0x55/56's 32E/F2E undo the native packed BGR/RGB ordering.
    let components = match code {
        0x15 | 0x57 | 0x5b => [S::B, S::G, S::R, S::A],
        0x41 => [S::ZERO, S::ZERO, S::ZERO, S::R],
        // AGC 0x88 lanes start at bits [0,4,8,12] (Vk [A,R,G,B]).
        // Title route 0xF2E selects AGC [2,1,0,3].
        0x73 => [S::G, S::R, S::A, S::B],
        0x7f => [S::G, S::G, S::G, S::R],
        _ => [S::IDENTITY; 4],
    };
    let [r, g, b, a] = components;
    Some(EngineVkFormat {
        format,
        aspect: vk::ImageAspectFlags::COLOR,
        view_type: vk::ImageViewType::TYPE_2D,
        swizzle: vk::ComponentMapping { r, g, b, a },
        bytes_per_block: bytes,
        block_extent: vk::Extent3D {
            width: block,
            height: block,
            depth: 1,
        },
        required_features: vk::FormatFeatureFlags::SAMPLED_IMAGE,
    })
}

/// Ordinary recipe route (`08516D84` → `00219817` → `01342F90`).
/// The 0x3D case at 0134319C substitutes 0x204 for selector 2, otherwise
/// forwards the entire selector as the route. Admit only the proven R001
/// route, including an explicit request for the same route.
pub fn sampled_recipe_format_to_vk(code: u8, selector: u32) -> Option<EngineVkFormat> {
    if code == 0x3d && !matches!(selector, 2 | 0x204) {
        return None;
    }
    engine_format_to_vk(code, 0)
}

/// Option 1 (`08516E77` -> `01342F90`): select a second format using the
/// same recipe dword. Only 0x3D uses that dword as a raw component route.
/// The image encoder masks it to twelve bits (`08F257BE`).
pub fn alternate_recipe_format_to_vk(code: u8, selector: u32) -> Option<EngineVkFormat> {
    use vk::ComponentSwizzle as S;
    if code != 0x3d || matches!(selector, 2 | 0x204) {
        return sampled_recipe_format_to_vk(code, selector);
    }
    let lane = |shift: u32| match (selector >> shift) & 7 {
        0 | 5 | 6 => Some(S::ZERO), // R8 has no G or B
        1 | 7 => Some(S::ONE),    // R8 has implicit A=1
        4 => Some(S::R),
        _ => None,              // reserved selectors 2 and 3
    };
    let mut mapped = engine_format_to_vk(code, 0)?;
    mapped.swizzle = vk::ComponentMapping { r: lane(0)?, g: lane(3)?, b: lane(6)?, a: lane(9)? };
    Some(mapped)
}

/// Class compatibility for formats in this engine table (no multiplanar or
/// alpha-only formats). Single-texel color formats are in the Vulkan texel
/// bit-width classes. Block-compressed classes are per BC family, not size.
pub fn recipe_view_formats_compatible(root: EngineVkFormat, view: EngineVkFormat) -> bool {
    use vk::Format as F;
    if root.aspect != vk::ImageAspectFlags::COLOR || view.aspect != root.aspect {
        return false;
    }
    if root.format == view.format {
        return true;
    }
    if root.block_extent.width == 1 && view.block_extent.width == 1 {
        return root.bytes_per_block == view.bytes_per_block;
    }
    matches!((root.format, view.format),
        (F::BC1_RGBA_UNORM_BLOCK | F::BC1_RGBA_SRGB_BLOCK, F::BC1_RGBA_UNORM_BLOCK | F::BC1_RGBA_SRGB_BLOCK)
        | (F::BC2_UNORM_BLOCK | F::BC2_SRGB_BLOCK, F::BC2_UNORM_BLOCK | F::BC2_SRGB_BLOCK)
        | (F::BC3_UNORM_BLOCK | F::BC3_SRGB_BLOCK, F::BC3_UNORM_BLOCK | F::BC3_SRGB_BLOCK)
        | (F::BC4_UNORM_BLOCK | F::BC4_SNORM_BLOCK, F::BC4_UNORM_BLOCK | F::BC4_SNORM_BLOCK)
        | (F::BC5_UNORM_BLOCK | F::BC5_SNORM_BLOCK, F::BC5_UNORM_BLOCK | F::BC5_SNORM_BLOCK)
        | (F::BC6H_UFLOAT_BLOCK | F::BC6H_SFLOAT_BLOCK, F::BC6H_UFLOAT_BLOCK | F::BC6H_SFLOAT_BLOCK)
        | (F::BC7_UNORM_BLOCK | F::BC7_SRGB_BLOCK, F::BC7_UNORM_BLOCK | F::BC7_SRGB_BLOCK))
}

#[cfg(test)]
#[test]
fn row252_option_one_uses_the_second_engine_format_and_its_own_route() {
    use vk::{ComponentSwizzle as S, Format as F};
    let root = engine_format_to_vk(0x2a, 0).unwrap();
    let rgb9e5 = sampled_recipe_format_to_vk(0x43, 2).unwrap();
    assert_eq!(rgb9e5.format, F::E5B9G9R9_UFLOAT_PACK32);
    // Nonzero rows of the verified 01342F90 jump table at selector 2.
    let stock = [
        0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x18, 0x19, 0x1a, 0x1c, 0x1d,
        0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2a,
        0x2b, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b,
        0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x47, 0x48, 0x4a, 0x4b, 0x4d,
        0x4e, 0x50, 0x51, 0x53, 0x54, 0x55, 0x56, 0x57, 0x5b, 0x5f, 0x60,
        0x62, 0x63, 0x73, 0x76, 0x7f,
    ];
    for code in u8::MIN..=u8::MAX {
        assert_eq!(alternate_recipe_format_to_vk(code, 2).is_some(), stock.contains(&code), "{code:#x}");
    }
    assert!(recipe_view_formats_compatible(root, rgb9e5));
    assert!(!recipe_view_formats_compatible(engine_format_to_vk(0x3d, 0).unwrap(), rgb9e5));
    assert!(recipe_view_formats_compatible(engine_format_to_vk(0x47, 0).unwrap(), engine_format_to_vk(0x48, 0).unwrap()));
    assert!(!recipe_view_formats_compatible(engine_format_to_vk(0x4a, 0).unwrap(), engine_format_to_vk(0x4d, 0).unwrap()));
    assert_eq!(sampled_recipe_format_to_vk(0x5b, 2).unwrap().swizzle.r, S::B);
    assert!(sampled_recipe_format_to_vk(0x3d, 3).is_none());
    assert!(alternate_recipe_format_to_vk(0x3d, 3).is_none());
    let alpha = alternate_recipe_format_to_vk(0x3d, 0x10800).unwrap().swizzle;
    assert_eq!([alpha.r, alpha.g, alpha.b, alpha.a], [S::ZERO, S::ZERO, S::ZERO, S::R]);
}

/// Render-produced 0x57 uses logical RGBA over native BGRA channel order.
/// Unlike the sampled-only backing row, this route incorporates the red/blue
/// exchange in the image format so attachment views can use identity.
/// Compare the retail 0x38/F2E row and the native postfx 0x57 targets.
pub fn engine_bgra_attachment_to_vk(code: u8) -> Option<EngineVkFormat> {
    if code != 0x57 {
        return None;
    }
    let mut mapped = engine_format_to_vk(code, 0)?;
    mapped.format = vk::Format::B8G8R8A8_UNORM;
    mapped.swizzle = vk::ComponentMapping::default();
    Some(mapped)
}

/// Use only on the proven depth-attachment producer role, never infer from a
/// scalar color-plane alias. A real depth view belongs to this same VkImage.
pub fn engine_depth_attachment_to_vk(code: u8) -> Option<EngineVkFormat> {
    depth_format(code, false, true)
}

/// Widen the depth plane only when the device cannot allocate native D16+S8.
/// The stencil plane remains 8-bit UINT, and existing borrowed images are
/// never reinterpreted as a combined image by this routine.
pub fn widen_d16_stencil(mut mapped: EngineVkFormat) -> Option<EngineVkFormat> {
    if mapped.format != vk::Format::D16_UNORM_S8_UINT {
        return None;
    }
    mapped.format = vk::Format::D32_SFLOAT_S8_UINT;
    mapped.bytes_per_block = 5;
    Some(mapped)
}

fn depth_format(code: u8, stencil: bool, attachment: bool) -> Option<EngineVkFormat> {
    use vk::{Format as F, ImageAspectFlags as A};
    let (format, bytes) = match code {
        // Vulkan registry blockSize is five (D32 plus S8); padding and
        // actual tiling/allocation are implementation-defined.
        0x14 => (F::D32_SFLOAT_S8_UINT, 5),
        0x28 => (F::D32_SFLOAT, 4),
        0x37 => (F::D16_UNORM, 2),
        // 002566E4/F1 chooses depth type 1, 0025673C..4D
        // enables the S8 plane; 08F25BFB samples that plane as UINT.
        0x76 => (F::D16_UNORM_S8_UINT, 3),
        _ => return None,
    };
    let aspect = match (attachment, stencil, code) {
        (true, _, 0x14 | 0x76) => A::DEPTH | A::STENCIL,
        (false, true, 0x14 | 0x76) => A::STENCIL,
        (false, true, _) => return None,
        _ => A::DEPTH,
    };
    Some(EngineVkFormat {
        format,
        aspect,
        view_type: vk::ImageViewType::TYPE_2D,
        swizzle: vk::ComponentMapping::default(),
        bytes_per_block: bytes,
        block_extent: vk::Extent3D {
            width: 1,
            height: 1,
            depth: 1,
        },
        required_features: if attachment {
            vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT
        } else {
            vk::FormatFeatureFlags::SAMPLED_IMAGE
        },
    })
}

/// View dimension is a different byte (recipe+0x19), independent of mode.
/// `backing_layers` is the backing's layer/face count (1 for 3D), not the
/// count selected by the view: slicing one layer does not change the type of
/// an inherited array view. Owners validate selected bounds/face alignment,
/// image flags and sample count before using these non-MSAA types.
pub fn engine_view_type_to_vk(
    dimension: u8,
    backing_dimension: u8,
    backing_layers: u32,
) -> Option<vk::ImageViewType> {
    use vk::ImageViewType as V;
    if backing_layers == 0 {
        return None;
    }
    match (dimension, backing_dimension, backing_layers) {
        (0, 0, 1) | (2, 0, _) => Some(V::TYPE_1D),
        (0 | 3, 0, _) => Some(V::TYPE_1D_ARRAY),
        (0, 1, 1) | (4, 1 | 2, _) => Some(V::TYPE_2D),
        (6, 1 | 2, _) | (0, 1, _) => Some(V::TYPE_2D_ARRAY),
        (0 | 8, 2, 6) => Some(V::CUBE),
        (0 | 8, 2, n) if n % 6 == 0 => Some(V::CUBE_ARRAY),
        (0, 3, 1) => Some(V::TYPE_3D),
        // 5/7 patch MSAA types, and 9/0x0b have drain bookkeeping
        // but no proven equivalent in the normal descriptor publish path.
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Per-usage fallbacks (r20-b). Evidence: RTX 5080 probe
// (`tests/vk_formats_usage_probe.rs`, driver 621.40) and the GPU round trips in
// `tests/vk_formats_fallback.rs`.
// ---------------------------------------------------------------------------

/// How faithfully a fallback reproduces the engine format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackFidelity {
    /// Every engine texel value maps to exactly one fallback texel value and back.
    BitExact,
    /// Wider storage; the engine's narrower grid is imposed by quantising every
    /// WRITE with `quantise_bits` (`quantise_unorm`). Values already on the grid
    /// are represented exactly (4-bit: `k/15 == (17k)/255`). Hardware blending
    /// against the narrow destination is not reproduced.
    QuantisedOnWrite,
    /// Representable range/precision differs; documented, not proven equal.
    Approximate,
}

/// A native image format used instead of the engine's row for a usage set.
#[derive(Clone, Copy, Debug)]
pub struct UsageFallback {
    pub format: vk::Format,
    /// Component mapping of the SAMPLED view of the fallback image. Attachment
    /// and storage views are identity: the writer uses the fallback's lane order.
    pub sampled_swizzle: vk::ComponentMapping,
    pub bytes_per_block: u32,
    /// Per-channel bit width the engine format keeps (0 = full width). Writers
    /// apply `quantise_unorm(bits, v)` to the shader output / clear value.
    pub quantise_bits: [u8; 4],
    pub fidelity: FallbackFidelity,
    /// Use the fallback for these usages EVEN IF the device supports the engine
    /// format (a native view would write Vulkan lane order, not the title route).
    pub forced_for: vk::ImageUsageFlags,
    pub evidence: &'static str,
}

const ID: vk::ComponentMapping = vk::ComponentMapping {
    r: vk::ComponentSwizzle::IDENTITY,
    g: vk::ComponentSwizzle::IDENTITY,
    b: vk::ComponentSwizzle::IDENTITY,
    a: vk::ComponentSwizzle::IDENTITY,
};

/// Fallback rows, first match wins. Verified on the RTX 5080 by the usage probe
/// (every row's format passes the usages it replaces) and the fixture suite.
pub fn usage_fallbacks(code: u8) -> &'static [UsageFallback] {
    use vk::Format as F;
    const NONE: vk::ImageUsageFlags = vk::ImageUsageFlags::empty();
    const CA_ST: vk::ImageUsageFlags =
        vk::ImageUsageFlags::from_raw(vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw() | vk::ImageUsageFlags::STORAGE.as_raw());
    static R73: [UsageFallback; 1] = [UsageFallback {
        format: F::R8G8B8A8_UNORM,
        sampled_swizzle: ID, // title route F2E already yields logical RGBA == R8G8B8A8 lanes
        bytes_per_block: 4,
        quantise_bits: [4, 4, 4, 4],
        fidelity: FallbackFidelity::QuantisedOnWrite,
        forced_for: CA_ST,
        evidence: "B4G4R4A4/R4G4B4A4/A4R4G4B4/A4B4G4R4 (all four, 4444 feature bits on) and 5551 variants lack COLOR_ATTACHMENT+STORAGE on RTX 5080 (opt 0x1d401); only A1R5G5B5 renders (1 alpha bit, rejected). Title writes logical RGBA via route F2E; a 4444 attachment would write Vulkan lane order. 255/15=17 so every 4-bit level is exact in UNORM8.",
    }];
    static R7F: [UsageFallback; 1] = [UsageFallback {
        format: F::R8G8_UNORM,
        sampled_swizzle: vk::ComponentMapping {
            r: vk::ComponentSwizzle::G,
            g: vk::ComponentSwizzle::G,
            b: vk::ComponentSwizzle::G,
            a: vk::ComponentSwizzle::R,
        },
        bytes_per_block: 2,
        quantise_bits: [4, 4, 0, 0],
        fidelity: FallbackFidelity::QuantisedOnWrite,
        forced_for: CA_ST,
        evidence: "R4G4_UNORM_PACK8 lacks COLOR_ATTACHMENT+STORAGE on RTX 5080; writer lane order not yet proven for a census caller (no 0x7F const in row252-formats-reachable.tsv), so not admitted by any owner.",
    }];
    static R16: [UsageFallback; 1] = [UsageFallback {
        format: F::R16G16B16A16_SNORM,
        sampled_swizzle: ID,
        bytes_per_block: 8,
        quantise_bits: [10, 10, 10, 2],
        fidelity: FallbackFidelity::QuantisedOnWrite,
        forced_for: NONE,
        evidence: "A2B10G10R10_SNORM_PACK32 has no features at all on RTX 5080 (usage probe); no census caller const-selects 0x16 (hole in row252 reachable).",
    }];
    static R06: [UsageFallback; 1] = [UsageFallback {
        format: F::R32G32B32A32_SFLOAT,
        sampled_swizzle: ID,
        bytes_per_block: 16,
        quantise_bits: [0; 4],
        fidelity: FallbackFidelity::BitExact,
        forced_for: NONE,
        evidence: "R32G32B32_SFLOAT has no features on RTX 5080; 4-lane sibling passes sampled/color/storage. Texel pitch is 16, not 12: raw uploads must be repacked. Alpha reads 1 under identity only if written 1.",
    }];
    static R07: [UsageFallback; 1] = [UsageFallback { format: F::R32G32B32A32_UINT, ..R06[0] }];
    static R08: [UsageFallback; 1] = [UsageFallback { format: F::R32G32B32A32_SINT, ..R06[0] }];
    static R43: [UsageFallback; 1] = [UsageFallback {
        format: F::R16G16B16A16_SFLOAT,
        sampled_swizzle: ID,
        bytes_per_block: 8,
        quantise_bits: [0; 4],
        fidelity: FallbackFidelity::Approximate,
        forced_for: NONE,
        evidence: "E5B9G9R9_UFLOAT lacks COLOR_ATTACHMENT/STORAGE on RTX 5080; fp16 holds 10 mantissa bits (>9) but narrower exponent range than RGB9E5; no census caller const-selects 0x43.",
    }];
    match code {
        0x73 => &R73,
        0x7f => &R7F,
        0x16 => &R16,
        0x06 => &R06,
        0x07 => &R07,
        0x08 => &R08,
        0x43 => &R43,
        _ => &[],
    }
}

/// Storage-view sibling of the SAME image (mutable-format, same size class) for
/// formats whose own row lacks STORAGE_IMAGE on the RTX 5080 but that the owner
/// keeps as the image format for sampling/attachment. Shader writes raw bits.
pub fn storage_sibling(code: u8) -> Option<(vk::Format, &'static str)> {
    use vk::Format as F;
    Some(match code {
        0x1d | 0x5b => (F::R8G8B8A8_UNORM, "sRGB storage via UNORM view; 32-bit compat class; probe: 1D storage=0"),
        0x55 | 0x56 => (F::R16_UINT, "raw 16-bit store; compat class 16-bit; probe: 55/56 storage=0, R16_UINT storage=1"),
        _ => return None,
    })
}

/// Round to the nearest representable level of an `bits`-wide UNORM channel.
/// `bits == 0` means full width (identity).
pub fn quantise_unorm(bits: u8, v: f32) -> f32 {
    if bits == 0 {
        return v;
    }
    let max = ((1u32 << bits) - 1) as f32;
    ((v.clamp(0.0, 1.0) * max) + 0.5).floor() / max
}

/// UNORM8 storage word of a value on a `bits`-wide grid (exact for bits 1,2,4,8).
pub fn unorm8_of_level(bits: u8, level: u32) -> u8 {
    let max = (1u32 << bits) - 1;
    ((level * 255 + max / 2) / max) as u8
}

#[derive(Clone, Copy, Debug)]
pub struct EngineUsageFormat {
    pub format: vk::Format,
    pub sampled_swizzle: vk::ComponentMapping,
    pub bytes_per_block: u32,
    pub quantise_bits: [u8; 4],
    /// `None` when the engine's own row is used.
    pub fallback: Option<UsageFallback>,
    pub base: EngineVkFormat,
}

/// One decision point for "which native format for this engine format and this
/// whole image usage set". `features` returns optimal-tiling features of a
/// format on the device. A forced or needed fallback must itself pass the usage;
/// there is no silent substitution beyond these rows.
pub fn engine_format_for_usage(
    code: u8,
    usage: vk::ImageUsageFlags,
    features: impl Fn(vk::Format) -> vk::FormatFeatureFlags,
) -> Result<EngineUsageFormat, EngineFormatError> {
    let base = engine_format_to_vk(code, 0).ok_or(EngineFormatError::IncompatibleAspectUsage)?;
    let native = base.check_optimal_features(features(base.format), usage, vk::FormatFeatureFlags::empty());
    let rows = usage_fallbacks(code);
    let forced = rows.iter().any(|r| usage.intersects(r.forced_for));
    if native.is_ok() && !forced {
        return Ok(EngineUsageFormat {
            format: base.format,
            sampled_swizzle: base.swizzle,
            bytes_per_block: base.bytes_per_block,
            quantise_bits: [0; 4],
            fallback: None,
            base,
        });
    }
    let mut last = native.err().unwrap_or(EngineFormatError::NonIdentityComponents);
    for row in rows {
        let substitute = EngineVkFormat {
            format: row.format,
            swizzle: ID,
            bytes_per_block: row.bytes_per_block,
            ..base
        };
        match substitute.check_optimal_features(features(row.format), usage, vk::FormatFeatureFlags::empty()) {
            Ok(()) => {
                return Ok(EngineUsageFormat {
                    format: row.format,
                    sampled_swizzle: row.sampled_swizzle,
                    bytes_per_block: row.bytes_per_block,
                    quantise_bits: row.quantise_bits,
                    fallback: Some(*row),
                    base,
                })
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineFormatError {
    MissingOptimalFeatures(vk::FormatFeatureFlags),
    IncompatibleAspectUsage,
    NonIdentityComponents,
}

impl std::fmt::Display for EngineFormatError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingOptimalFeatures(missing) => {
                write!(out, "missing optimal-tiling format features {missing:?}")
            }
            Self::IncompatibleAspectUsage => {
                out.write_str("image view aspect is incompatible with its usage")
            }
            Self::NonIdentityComponents => {
                out.write_str("storage and attachment views require identity component mapping")
            }
        }
    }
}

impl std::error::Error for EngineFormatError {}

impl EngineVkFormat {
    /// `usage` is the usage of this VIEW, not every use of its backing image.
    /// Use VkImageViewUsageCreateInfo for a sampled-only view of a multi-use
    /// image where appropriate. Set blit/filter/atomic feature bits explicitly
    /// in `extra` iff the operation needs them. No fallback is supplied here.
    pub fn check_optimal_features(
        self,
        available: vk::FormatFeatureFlags,
        usage: vk::ImageUsageFlags,
        extra: vk::FormatFeatureFlags,
    ) -> Result<(), EngineFormatError> {
        use vk::{FormatFeatureFlags as F, ImageAspectFlags as A, ImageUsageFlags as U};
        let is_color = self.aspect == A::COLOR;
        let combined_depth_stencil = self.aspect.contains(A::DEPTH | A::STENCIL);
        if (is_color && usage.intersects(U::DEPTH_STENCIL_ATTACHMENT))
            || (!is_color && usage.intersects(U::STORAGE | U::COLOR_ATTACHMENT))
            || (combined_depth_stencil && usage.intersects(U::SAMPLED | U::INPUT_ATTACHMENT))
        {
            return Err(EngineFormatError::IncompatibleAspectUsage);
        }
        let mut required = self.required_features | extra;
        for (u, f) in [
            (U::SAMPLED, F::SAMPLED_IMAGE),
            (U::STORAGE, F::STORAGE_IMAGE),
            (U::COLOR_ATTACHMENT, F::COLOR_ATTACHMENT),
            (U::DEPTH_STENCIL_ATTACHMENT, F::DEPTH_STENCIL_ATTACHMENT),
            (U::TRANSFER_SRC, F::TRANSFER_SRC),
            (U::TRANSFER_DST, F::TRANSFER_DST),
            (
                U::INPUT_ATTACHMENT,
                if self.aspect == vk::ImageAspectFlags::COLOR {
                    F::COLOR_ATTACHMENT
                } else {
                    F::DEPTH_STENCIL_ATTACHMENT
                },
            ),
        ] {
            if usage.intersects(u) {
                required |= f;
            }
        }
        let missing = required & !available;
        if !missing.is_empty() {
            return Err(EngineFormatError::MissingOptimalFeatures(missing));
        }
        if usage.intersects(
            U::STORAGE | U::INPUT_ATTACHMENT | U::COLOR_ATTACHMENT | U::DEPTH_STENCIL_ATTACHMENT,
        ) && [
            self.swizzle.r,
            self.swizzle.g,
            self.swizzle.b,
            self.swizzle.a,
        ] != [vk::ComponentSwizzle::IDENTITY; 4]
        {
            return Err(EngineFormatError::NonIdentityComponents);
        }
        Ok(())
    }
}

#[cfg(test)]
mod stencil_0x76_tests {
    use super::*;
    #[test]
    fn prefers_d16s8_then_d32s8_then_none() {
        let all = vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE;
        let none = vk::FormatFeatureFlags::empty();
        assert_eq!(stencil_depth_format_0x76(|_| all), Some(vk::Format::D16_UNORM_S8_UINT));
        assert_eq!(
            stencil_depth_format_0x76(|f| if f == vk::Format::D32_SFLOAT_S8_UINT { all } else { none }),
            Some(vk::Format::D32_SFLOAT_S8_UINT)
        );
        assert_eq!(stencil_depth_format_0x76(|_| none), None);
    }
}


/// Aspects of a depth attachment format: both planes for a combined depth/stencil
/// format (its barriers name both planes without separateDepthStencilLayouts, and a
/// rendering scope attaches the one view as depth and stencil), depth otherwise.
pub fn depth_aspects(format: vk::Format) -> vk::ImageAspectFlags {
    match format {
        vk::Format::D32_SFLOAT_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D16_UNORM_S8_UINT => {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        }
        vk::Format::S8_UINT => vk::ImageAspectFlags::STENCIL,
        _ => vk::ImageAspectFlags::DEPTH,
    }
}
