//! Engine-owned state and typed buffer view for the mounted footage effect.

use sv_vkcore::vk_device::with_startup_device;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use sv_vkcore::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

// ELF 0x09E1CA00 and the override lookups at 0x029A18DC..0x029A1D3A.
const TECHNIQUES: [u32; 29] = [
    0x4f485502, 0xcf17aa95, 0x3dd2b17f, 0x9110bac4, 0x822a00e5, 0xf6fd4802, 0x10035e33, 0x85e826de,
    0x207a08bb, 0x86ebedae, 0x3ce04d4f, 0x25e5d71e, 0x383bea5e, 0xcfac6ffb, 0xf6348948, 0xadb1512c,
    0xa5c5c674, 0xaf7be288, 0xe7d905b0, 0x1101a695, 0x8c07fc68, 0x4e302ebb, 0xb1d0fd24, 0xe49649f1,
    0x19ce1201, 0xe953fd29, 0xb4157932, 0xf4d391c1, 0x4531c81a,
];
const SEMANTICS: [(u8, u32); 12] = [
    (3, 0x9321d753),
    (0, 0x26a488cb),
    (0, 0xc4e24509),
    (0, 0x364e0248),
    (0, 0x9301fb89),
    (0, 0x40eae527),
    (0, 0x36954568),
    (0, 0x5efe5c38),
    (0, 0xc185fc5f),
    (0, 0xa61a98fc),
    (0, 0x0e3738bb),
    (0, 0x6ac62e04),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct DepthRecipe {
    pub(crate) test: bool,
    pub(crate) write: bool,
    pub(crate) compare: vk::CompareOp,
}

#[derive(Debug)]
struct SamplerRecipe {
    address: vk::SamplerAddressMode,
    border: vk::BorderColor,
    filter: vk::Filter,
    mipmap: vk::SamplerMipmapMode,
    max_lod: f32,
    authored_limit: f32,
}

// The startup producer interns recipes; the pass binding determines whether
// compare sampling is enabled. Both depth recipes have stencil/bounds off.
const DEPTH: [DepthRecipe; 2] = [
    DepthRecipe {
        test: false,
        write: true,
        compare: vk::CompareOp::LESS,
    },
    DepthRecipe {
        test: true,
        write: false,
        compare: vk::CompareOp::GREATER_OR_EQUAL,
    },
];
const DEFAULT_SAMPLER: SamplerRecipe = SamplerRecipe {
    address: vk::SamplerAddressMode::REPEAT,
    border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
    filter: vk::Filter::LINEAR,
    mipmap: vk::SamplerMipmapMode::LINEAR,
    max_lod: 4095.0 / 256.0,
    authored_limit: 12.0,
};
const SAMPLERS: [SamplerRecipe; 5] = [
    DEFAULT_SAMPLER,
    SamplerRecipe {
        address: vk::SamplerAddressMode::MIRRORED_REPEAT,
        ..DEFAULT_SAMPLER
    },
    SamplerRecipe {
        address: vk::SamplerAddressMode::CLAMP_TO_EDGE,
        ..DEFAULT_SAMPLER
    },
    SamplerRecipe {
        address: vk::SamplerAddressMode::CLAMP_TO_BORDER,
        border: vk::BorderColor::FLOAT_OPAQUE_BLACK,
        ..DEFAULT_SAMPLER
    },
    SamplerRecipe {
        address: vk::SamplerAddressMode::CLAMP_TO_BORDER,
        border: vk::BorderColor::FLOAT_OPAQUE_WHITE,
        ..DEFAULT_SAMPLER
    },
];

struct FootageZeroBuffer {
    device: Device,
    view: vk::BufferView,
    _backing: OwnedBuffer,
}

impl Drop for FootageZeroBuffer {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

pub(crate) struct FootageOwner {
    pub generation: u64,
    effect_ordinal: usize,
    selectors: [Option<u8>; 31],
    semantics: [Option<SemanticId>; 12],
    depth: [DepthRecipe; 2],
    samplers: [SamplerRecipe; 5],
    zero_buffer: FootageZeroBuffer,
}

impl FootageOwner {
    pub(crate) fn sweep_selectors(&self) -> &[Option<u8>; 31] {
        &self.selectors
    }

    pub(crate) fn sweep_depth(&self) -> [DepthRecipe; 2] {
        self.depth
    }

    pub(crate) fn zero_buffer_view(&self) -> vk::BufferView {
        self.zero_buffer.view
    }

    pub fn prepare(
        generation: u64,
        readiness: &EffectReadiness,
        effect: &EffectReadinessEntry,
        registry: &EffectSemantics,
    ) -> Result<Self> {
        ensure!(
            effect.techniques.len() <= usize::from(u8::MAX),
            "footage selectors overflow"
        );
        let bytes = readiness.catalog().bytes();
        let hashes: Vec<_> = effect
            .techniques
            .iter()
            .map(|technique| name_hash(&bytes[technique.name.clone()]))
            .collect();
        let mut selectors = [None; 31];
        for (selector, hash) in selectors.iter_mut().zip(TECHNIQUES) {
            *selector = hashes
                .iter()
                .position(|&value| value == hash)
                .map(|i| i as u8);
        }
        selectors[29] = selectors[27];
        selectors[30] = selectors[28];
        let semantics = SEMANTICS.map(|(class, hash)| registry.lookup(class, hash));

        // The title passes four records with a four-byte stride and a 16-byte
        // zero source. The second call makes a full-range typed view (format 0x2A).
        let zero_buffer = with_startup_device(|instance, physical, device| unsafe {
            let memory = instance.get_physical_device_memory_properties(physical);
            let texel_usage = vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
            let mut backing = OwnedBuffer::allocate(
                device,
                &memory,
                16,
                texel_usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            backing.zero()?;
            let view = device
                .create_buffer_view(
                    &vk::BufferViewCreateInfo::default()
                        .buffer(backing.handle())
                        .format(vk::Format::R32_UINT)
                        .range(16),
                    None,
                )
                .context("create footage R32_UINT buffer view")?;
            Ok(FootageZeroBuffer {
                device: device.clone(),
                view,
                _backing: backing,
            })
        })?;

        Ok(Self {
            generation,
            effect_ordinal: effect.ordinal,
            selectors,
            semantics,
            depth: DEPTH,
            samplers: SAMPLERS,
            zero_buffer,
        })
    }

    pub fn report(&self) {
        eprintln!(
            "SkylineVice bound regular renderer postfx_footage effect {} generation {}: selectors {:02x?}, semantic IDs {:04x?}, {} depth and {} sampler recipes, 16-byte R32_UINT buffer view {:?}",
            self.effect_ordinal,
            self.generation,
            self.selectors.map(|selector| selector.unwrap_or(0xff)),
            self.semantics.map(|id| id.map_or(0, SemanticId::value)),
            self.depth.len(),
            self.samplers.len(),
            self.zero_buffer.view,
        );
    }
}
