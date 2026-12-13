//! Public input/output types of the transformer. See `target/r31-shader-api.md`.
use crate::decode::Enc;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Vertex,
    Pixel,
    Compute,
    /// Legacy ES/GS geometry stage.
    Geometry,
    /// NGG primitive shader (vertex + primitive export).
    Primitive,
    Hull,
    Domain,
    /// Native MeshEXT stage lowered from a retail fast-launch NGG program (`ngg::lower_mesh_stage`).
    /// Only produced as `Lowered::stage`; never an input stage (the lowering runs it as `Compute`).
    Mesh,
}

impl Stage {
    pub fn is_graphics(self) -> bool {
        self != Stage::Compute
    }
    /// SPIR-V ExecutionModel.
    pub fn execution_model(self) -> u32 {
        match self {
            Stage::Vertex | Stage::Primitive => 0,
            Stage::Hull => 1,
            Stage::Domain => 2,
            Stage::Geometry => 3,
            Stage::Pixel => 4,
            Stage::Compute => 5,
            Stage::Mesh => 5365,
        }
    }
}

/// Identity of a mounted FXDB stage (`sv_effects::startup_effect_readiness::StageId`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct StageKey {
    pub family: u8,
    pub ordinal: u32,
}

impl fmt::Display for StageKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.family, self.ordinal)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ComputeIn {
    pub workgroup: [u32; 3],
    pub lds_dwords: u32,
    pub workgroup_id: [bool; 3],
    pub workitem_id_components: u8,
    pub scratch_dwords_per_thread: u32,
}

/// One stage program plus the FXDB metadata that describes its user data and interface.
#[derive(Clone, Debug)]
pub struct StageInput<'a> {
    pub key: StageKey,
    pub stage: Stage,
    /// Program bytes (instructions, then the linker trailer; the decoder stops at the trailer).
    pub code: &'a [u8],
    /// Source wave size (Wave64 = false).
    pub wave32: bool,
    /// User-data dwords (= `Reflection::user_data_dwords.len()`).
    pub user_sgprs: u16,
    /// AGC resource-type index -> user dword (`Reflection::direct_user_dwords`).
    pub direct_user_dwords: [Option<u16>; 11],
    pub srt_dwords: u16,
    pub embedded_cb_dqw: u32,
    /// `SemanticWord.0` of the FXDB inputs/outputs.
    pub inputs: Vec<u32>,
    pub outputs: Vec<u32>,
    /// Pixel stage: (fragment input, linked vertex output) semantic words.
    pub interpolants: Vec<(u32, Option<u32>)>,
    /// Raw (register, value) pairs in source order (SPI_PS_INPUT_ENA/ADDR, RSRC*, ...).
    pub shader_registers: Vec<(u32, u32)>,
    pub compute: Option<ComputeIn>,
}

impl<'a> StageInput<'a> {
    /// Minimal input: no user data, no interface (tests and census tools fill the rest).
    pub fn new(key: StageKey, stage: Stage, code: &'a [u8]) -> Self {
        StageInput {
            key,
            stage,
            code,
            wave32: false,
            user_sgprs: 0,
            direct_user_dwords: [None; 11],
            srt_dwords: 0,
            embedded_cb_dqw: 0,
            inputs: vec![],
            outputs: vec![],
            interpolants: vec![],
            shader_registers: vec![],
            compute: None,
        }
    }
    pub fn register(&self, reg: u32) -> Option<u32> {
        self.shader_registers.iter().find(|r| r.0 == reg).map(|r| r.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WaveModel {
    /// Subgroup unless a handler requires the workgroup model.
    #[default]
    Auto,
    /// One title wave = one native subgroup; mask bits >= SubgroupSize are 0.
    Subgroup,
    /// Exact logical compute waves via workgroup memory; multi-wave control flow requires a converged schedule.
    Workgroup,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub wave: WaveModel,
    /// false = pc-switch state machine everywhere (debug / fallback comparison).
    pub structurize: bool,
    pub debug_name: Option<String>,
    /// Allow native fragment LOD queries only after the selected device/driver and engine view/sampler pair
    /// have been verified against the title. Vulkan permits implementation-dependent LOD calculations; using
    /// the same image and sampler is necessary but does not establish RDNA2-equivalent results.
    /// On by default (parent decision, r42): every menu-path IMAGE_GET_LOD site feeds
    /// the clamped LOD into an explicit `image_sample_l` on the same image and
    /// sampler, so the native query and sample come from one driver's LOD model and
    /// reproduce the shader's implicit-LOD intent. Set false to refuse instead.
    pub native_image_query_lod: bool,
    /// r49-p3: rewrite the proven `SampleId & 1` quad ballot of `_a` sampler dword 3 to its single-sample value
    /// (see `quadadj`). Off by default: the result is valid only for a single-sample rasterization and is
    /// reported through `Lowered::single_sample_contract`.
    pub single_sample_adjust_ballot: bool,
    /// Allow a proven fragment quad loop only when the caller can enable both Vulkan features:
    /// `shaderQuadControl` and `shaderMaximalReconvergence` (including their device-extension
    /// dependencies). Off by default; successful baseline variants do not use it.
    pub fragment_quad_control: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { wave: WaveModel::Auto, structurize: true, debug_name: None, native_image_query_lod: true, single_sample_adjust_ballot: false, fragment_quad_control: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageDim {
    D1,
    D2,
    D3,
    Cube,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Comp {
    Float,
    Uint,
    Sint,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DescKind {
    StorageBuffer,
    UniformBuffer,
    SampledImage { dim: ImageDim, arrayed: bool, ms: bool, comp: Comp },
    StorageImage { dim: ImageDim, arrayed: bool, comp: Comp },
    /// `Some` = sampler assembled from shader constants (static sampler words).
    Sampler { static_words: Option<[u32; 4]> },
    TexelBuffer { storage: bool, comp: Comp },
}

/// Engine identity of a console resource: root user SGPR, chain of pointer loads, final byte offset.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourcePath {
    pub user_sgpr: u16,
    /// Pointer loads from the root: (byte offset in the parent, the parent is a V# region).
    pub chain: Vec<(u32, bool)>,
    pub byte: u32,
    /// Selected by a runtime index (bindless array).
    pub dynamic: bool,
}

impl ResourcePath {
    pub fn user(user_sgpr: u16, byte: u32) -> Self {
        ResourcePath { user_sgpr, chain: vec![], byte, dynamic: false }
    }
    /// Same rendering as the SR plan: `USER[2][0x10]+0x20`, `{..}` through a V#, `[]` when runtime-indexed.
    pub fn key(&self) -> String {
        let mut s = format!("USER[{}]", self.user_sgpr);
        for (b, through_vsharp) in &self.chain {
            if *through_vsharp {
                s += &format!("{{{b:#x}}}");
            } else {
                s += &format!("[{b:#x}]");
            }
        }
        format!("{s}+{:#x}{}", self.byte, if self.dynamic { "[]" } else { "" })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descriptor {
    pub set: u32,
    pub binding: u32,
    pub kind: DescKind,
    pub source: ResourcePath,
    pub writable: bool,
    pub detail: BindingDetail,
}

/// Native-side contract for bindings that cannot be populated from one engine slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BindingDetail {
    #[default]
    Single,
    /// Static S# or fixed global sampler entry used by a Dref operation.
    /// The instruction enables comparison and the sampler selects its function.
    ComparisonSampler,
    /// Binding is a runtime array of storage-buffer views. The native owner populates
    /// element `i` with the engine view selected by console table byte offset
    /// `source.byte + i * entry_bytes`; no console descriptors are uploaded.
    /// Requires `runtimeDescriptorArray` and `shaderStorageBufferArrayNonUniformIndexing`.
    RuntimeBufferArray { entry_bytes: u32 },
    /// Plain read-only SSBO: a u32 live entry count followed by one native u32 stride (bytes)
    /// per live entry of `array_binding` in the same set.
    RuntimeBufferStrides { array_binding: u32 },
    /// A read-only native texel view per V# slot. Views implement the original X selector,
    /// format conversion, stride and element bounds; no console descriptor bytes are uploaded.
    /// Requires runtimeDescriptorArray and shaderUniformTexelBufferArrayNonUniformIndexing.
    RuntimeUniformTexelArray { entry_bytes: u32 },
    /// One u32 live-slot count. Slot 0 must have a valid view even when count is zero.
    RuntimeUniformTexelCount { array_binding: u32 },
    /// A sampled-image descriptor array backed by engine image views, ordered by T# slot.
    /// Requires runtimeDescriptorArray and shaderSampledImageArrayNonUniformIndexing.
    /// r388: `dim` is the view type of every element (`D2`: `VK_IMAGE_VIEW_TYPE_2D`; `Cube`: `VK_IMAGE_VIEW_TYPE_CUBE`,
    /// element `i` = the engine view of table slot `i` as a cube). A table sampled with two dimensions in one program
    /// has one binding (and one count binding) per dimension over the same table.
    RuntimeSampledImageArray { entry_bytes: u32, dim: ImageDim },
    /// A read-only SSBO containing one u32: the number of live views in `array_binding`.
    /// Element zero of the descriptor array must be valid even when this count is zero.
    RuntimeSampledImageCount { array_binding: u32 },
    /// A native 2D R16_UINT storage-image descriptor array backed by engine mip views.
    /// Requires runtimeDescriptorArray, shaderStorageImageArrayNonUniformIndexing,
    /// and shaderStorageImageExtendedFormats. Every element selects one mip.
    RuntimeR16UintImageArray { entry_bytes: u32 },
    /// A native 2D R32_UINT storage-image descriptor array for feedback writes.
    RuntimeR32UintImageArray { entry_bytes: u32 },
    /// A read-only u32 live-view count. Element zero must be valid even when it is zero.
    RuntimeStorageImageCount { array_binding: u32 },
    /// A sampler descriptor array (r38-e3). Element `i` is the engine sampler built from the 16-byte S# at console
    /// table byte offset `source.byte + i * entry_bytes` of the V# the path goes through (`USER[0]{0x0}`); no
    /// console descriptors are uploaded. Requires runtimeDescriptorArray and shaderSampledImageArrayNonUniformIndexing
    /// (the feature covers sampler arrays).
    RuntimeSamplerArray { entry_bytes: u32 },
    /// A read-only SSBO containing one u32: the number of live samplers in `array_binding`. Element zero of the
    /// sampler array must be valid even when this count is zero.
    RuntimeSamplerCount { array_binding: u32 },
    /// A storage-image binding that the shader updates with `image_atomic_*` (r38-e3): declared with the SPIR-V
    /// `R32ui` format, so the engine view must be a single-mip `VK_FORMAT_R32_UINT` storage view whose format
    /// features include `STORAGE_IMAGE_ATOMIC`. The usual typed-view numeric class check (`Uint`) applies.
    AtomicImageR32Uint,
    /// A storage texel buffer written by `buffer_store_format_*` with fewer than four channels (r43 j2): the shader
    /// writes whole elements (formatless `OpImageWrite` of four components), so the engine `VkBufferView` format must
    /// have at most `channels` components; the console typed store leaves any further channels untouched, which only
    /// a narrower native view reproduces. The usual numeric class check applies.
    TexelStoreChannels { channels: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushField {
    pub name: String,
    pub at: u32,
    pub dwords: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PushLayout {
    pub dwords: u32,
    pub fields: Vec<PushField>,
}

impl PushLayout {
    pub fn field(&self, name: &str) -> Option<&PushField> {
        self.fields.iter().find(|f| f.name == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VertexInput {
    pub location: u32,
    pub source: ResourcePath,
    pub byte_offset: u32,
    pub dfmt: u8,
    pub nfmt: u8,
    pub components: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoSlot {
    pub location: u32,
    pub semantic: u32,
    pub components: u8,
    /// SPIR-V builtin name when the slot is a builtin (e.g. "Position", "FragDepth").
    pub builtin: Option<&'static str>,
    pub flat: bool,
}

#[derive(Debug)]
pub struct Lowered {
    pub stage: Stage,
    pub key: StageKey,
    pub spirv: Vec<u32>,
    pub workgroup: Option<[u32; 3]>,
    /// Resolved model (never `Auto`).
    pub wave: WaveModel,
    pub required_subgroup_size: Option<u32>,
    pub descriptors: Vec<Descriptor>,
    pub push: PushLayout,
    pub vertex_inputs: Vec<VertexInput>,
    /// Formatted embedded fetches whose attribute formats come from the engine declaration.
    pub vertex_fetches: Vec<crate::fetch::Fetch>,
    pub inputs: Vec<IoSlot>,
    pub outputs: Vec<IoSlot>,
    /// Total emitted workgroup storage in dwords (title LDS plus wave exchange scratch).
    pub uses_lds_dwords: u32,
    /// FNV-1a64 of the decoded code bytes.
    pub fingerprint: u64,
    pub notes: Vec<String>,
    /// r49-p3: the variant is exact only when bound to a single-sample rasterization (`quadadj::SINGLE_SAMPLE_CONTRACT`).
    pub single_sample_contract: bool,
    /// Uses VK_KHR_shader_quad_control and VK_KHR_shader_maximal_reconvergence.
    pub requires_fragment_quad_control: bool,
}

impl Lowered {
    /// A module declaring ClipDistance requires enabled VkPhysicalDeviceFeatures::shaderClipDistance.
    /// This is a pipeline admission requirement, separate from successful CPU spirv-val validation.
    pub fn requires_clip_distance(&self) -> bool {
        self.has_capability(32)
    }

    /// Check the enabled device features before creating a pipeline from a quad-loop fragment variant.
    pub fn check_quad_control(&self, quad_control: bool, maximal_reconvergence: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.requires_fragment_quad_control || (quad_control && maximal_reconvergence),
            "{}: fragment quad loops require shaderQuadControl and shaderMaximalReconvergence (enabled: {quad_control}, {maximal_reconvergence})",
            self.key,
        );
        Ok(())
    }

    /// r63 mem: the module samples with implicit LOD in a compute stage (`DerivativeGroupLinearKHR`); the device
    /// must enable `VkPhysicalDeviceComputeShaderDerivativesFeaturesKHR::computeDerivativeGroupLinear`
    /// (VK_KHR_compute_shader_derivatives, or the identical NV feature).
    pub fn requires_compute_derivative_group_linear(&self) -> bool {
        self.has_capability(crate::builder::cap::COMPUTE_DERIVATIVE_GROUP_LINEAR_KHR)
    }

    pub fn requires_fragment_pixel_interlock(&self) -> bool {
        self.has_capability(crate::interlock::PIXEL_CAP)
    }

    pub fn requires_explicit_gather_lod(&self) -> bool {
        self.has_capability(crate::builder::cap::IMAGE_GATHER_BIAS_LOD_AMD)
    }

    fn has_capability(&self, capability: u32) -> bool {
        let mut at = 5;
        while at < self.spirv.len() {
            let (n, opc) = ((self.spirv[at] >> 16) as usize, self.spirv[at] & 0xffff);
            if n == 0 || opc != 17 {
                break; // OpCapability instructions lead the module
            }
            if self.spirv.get(at + 1) == Some(&capability) {
                return true;
            }
            at += n;
        }
        false
    }

    /// Check the enabled device feature before creating a compute pipeline from this module.
    pub fn check_compute_derivatives(&self, compute_derivative_group_linear: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.requires_compute_derivative_group_linear() || compute_derivative_group_linear,
            "{}: implicit-LOD compute sampling requires computeDerivativeGroupLinear (VK_KHR_compute_shader_derivatives)",
            self.key,
        );
        Ok(())
    }

    /// Host bind check for the r49-p3 contract: a variant lowered with `Options::single_sample_adjust_ballot` that
    /// erased an adjust ballot (`single_sample_contract`) may only be bound to a pipeline whose
    /// `rasterizationSamples` is 1 (SampleId == 0, so the erased `SampleId & 1` quad ballot is 0). Call it where the
    /// host builds the graphics pipeline from this module, with the pipeline's sample count.
    pub fn check_rasterization_samples(&self, samples: u32) -> anyhow::Result<()> {
        anyhow::ensure!(!self.requires_fragment_pixel_interlock() || samples == 1,
            "{}: ordered-pixel retail UAV path has only a single-sample contract", self.key);
        anyhow::ensure!(
            !self.single_sample_contract || samples == 1,
            "{}: {} (pipeline has {samples} rasterization samples)",
            self.key,
            crate::quadadj::SINGLE_SAMPLE_CONTRACT
        );
        Ok(())
    }
}

/// Typed refusal: an instruction (or construct) the transformer does not implement. Carried in the anyhow chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported {
    pub pc: u32,
    pub enc: Option<Enc>,
    pub mnemonic: &'static str,
    pub reason: String,
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unsupported {} ({:?}) at {:#x}: {}", self.mnemonic, self.enc, self.pc, self.reason)
    }
}

impl std::error::Error for Unsupported {}

/// FNV-1a64 (catalog identity; same function as sv-rt's).
pub fn fnv1a64(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3))
}
