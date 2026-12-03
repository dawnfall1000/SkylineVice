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

/// The ordinary path (mode 0) uses the base table's default routing. This is
/// NOT the option-1 route override at recipe+0x1b, or a request to alias an
/// existing VkImage with a different VkFormat. Resolve format inheritance and
/// prove image/view compatibility in the caller. Mode 1 and 2 require a real
/// depth/stencil producer and plane; metadata modes 3..6 are not image views.
pub fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
    use vk::{ComponentSwizzle as S, Format as F};
    if view_mode != 0 {
        return match (view_mode, code) {
            (1, 0x14 | 0x28 | 0x37 | 0x76) => depth_format(code, false, false),
            (2, 0x14) => depth_format(code, true, false),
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

/// Use only on the proven depth-attachment producer role, never infer from a
/// scalar color-plane alias. A real depth view belongs to this same VkImage.
pub fn engine_depth_attachment_to_vk(code: u8) -> Option<EngineVkFormat> {
    depth_format(code, false, true)
}

fn depth_format(code: u8, stencil: bool, attachment: bool) -> Option<EngineVkFormat> {
    use vk::{Format as F, ImageAspectFlags as A};
    let (format, bytes) = match code {
        // Vulkan registry blockSize is five (D32 plus S8); padding and
        // actual tiling/allocation are implementation-defined.
        0x14 => (F::D32_SFLOAT_S8_UINT, 5),
        0x28 => (F::D32_SFLOAT, 4),
        0x37 | 0x76 => (F::D16_UNORM, 2),
        _ => return None,
    };
    let aspect = match (attachment, stencil, code) {
        (true, _, 0x14) => A::DEPTH | A::STENCIL,
        (false, true, 0x14) => A::STENCIL,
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
