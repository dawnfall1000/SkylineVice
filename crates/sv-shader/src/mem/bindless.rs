//! Native buffer-table lowering for a V# selected by a scalar byte offset. The console descriptor load
//! becomes a snapshot of the slot index; only native views and native stride metadata reach Vulkan.
use crate::api::{BindingDetail, DescKind, ResourcePath};
use crate::builder::{Builder, deco, op, sc};
use crate::ctx::Ctx;
use crate::mem::model::{Smem, SmemKind};
use crate::reflect::StorageImageFormat;
use crate::sem::Be;

pub(crate) const ENTRY_BYTES: u32 = 16;
pub(crate) const IMAGE_ENTRY_BYTES: u32 = 32;
pub(crate) const SAMPLER_ENTRY_BYTES: u32 = 16;
const NON_UNIFORM: u32 = 5300;
const SHADER_NON_UNIFORM: u32 = 5301;
const RUNTIME_DESCRIPTOR_ARRAY: u32 = 5302;
const STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING: u32 = 5308;
const SAMPLED_IMAGE_ARRAY_NON_UNIFORM_INDEXING: u32 = 5307;
const STORAGE_IMAGE_ARRAY_NON_UNIFORM_INDEXING: u32 = 5309;
const UNIFORM_TEXEL_BUFFER_ARRAY_NON_UNIFORM_INDEXING: u32 = 5311;

pub(crate) fn image_table_path(path: &ResourcePath) -> bool {
    path.dynamic && path.user_sgpr == 0 && path.chain.as_slice() == [(0x10, true)]
        && path.byte == 0
}

/// Runtime-indexed sampler table: 16-byte S# entries in the V# stored at `USER[0]` + 0.
pub(crate) fn sampler_table_path(path: &ResourcePath) -> bool {
    path.dynamic && path.user_sgpr == 0 && path.chain.as_slice() == [(0x0, true)]
        && path.byte == 0
}

pub(crate) fn table_path(path: &ResourcePath) -> bool {
    path.dynamic && path.user_sgpr == 0 && path.chain.as_slice() == [(0x20, true)]
        && path.byte == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IndexLoad {
    pub(crate) pc: u32,
    pub(crate) sgpr: u32,
    shift: u32,
}

impl IndexLoad {
    /// A single dwordx4 load is one complete V# element, never a partial or mixed-type entry.
    /// `class`: 0 = buffer table, 1 = sampled-image table, 2 = sampler table.
    pub(crate) fn new(pc: u32, smem: &Smem, alignment_bits: u8, path: &ResourcePath, class: u8) -> Option<Self> {
        let entry_bytes = match class {
            1 => IMAGE_ENTRY_BYTES,
            2 => SAMPLER_ENTRY_BYTES,
            _ => ENTRY_BYTES,
        };
        let shift = entry_bytes.trailing_zeros();
        let table_ok = match class {
            1 => image_table_path(path),
            2 => sampler_table_path(path),
            _ => table_path(path),
        };
        if u32::from(alignment_bits) < shift || !table_ok || smem.kind != SmemKind::BufferLoad
            || u32::from(smem.dwords) * 4 != entry_bytes || smem.imm != 0
        {
            return None;
        }
        Some(Self { pc, sgpr: smem.soffset?, shift })
    }

    pub(crate) fn snapshot(self, cx: &mut Ctx<'_>, var: u32) {
        let soff = cx.s(self.sgpr);
        let shift = cx.b.ku(self.shift);
        let slot = cx.b.shr(soff, shift);
        cx.b.store(var, slot);
    }
}

pub(crate) fn words(b: &mut Builder) -> u32 {
    let arr = b.runtime_array(b.t_u32, 4);
    let block = b.struct_ty(&[arr]);
    b.decorate(block, deco::BLOCK, &[]);
    b.member_decorate(block, 0, deco::OFFSET, &[0]);
    block
}

pub(super) struct Array {
    var: u32,
    block: u32,
    pub(super) binding: u32,
    path: ResourcePath,
}

pub(super) struct Table {
    var: u32,
    block: u32,
    pub(super) strides: u32,
}

impl Array {
    pub(super) fn declare(cx: &mut Ctx<'_>, path: ResourcePath, writable: bool) -> Self {
        // Conservative non-uniform indexing: a scalar offset on RDNA need not be Vulkan
        // dynamically uniform across subgroups of the same dispatch workgroup.
        cx.b.extension("SPV_EXT_descriptor_indexing");
        for capability in [SHADER_NON_UNIFORM, RUNTIME_DESCRIPTOR_ARRAY, STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING] {
            cx.b.capability(capability);
        }
        let block = words(&mut cx.b);
        let (binding, var) = cx.descriptor(DescKind::StorageBuffer, path.clone(), writable, |b| {
            // Descriptor arrays do not have a byte ArrayStride; only the SSBO's member does.
            let array = b.runtime_descriptor_array(block);
            b.global_var(sc::STORAGE_BUFFER, array)
        });
        cx.descriptors[binding as usize].detail = BindingDetail::RuntimeBufferArray { entry_bytes: ENTRY_BYTES };
        if !writable {
            cx.b.decorate(var, deco::NON_WRITABLE, &[]);
        }
        Self { var, block, binding, path }
    }

    pub(super) fn with_strides(self, cx: &mut Ctx<'_>) -> Table {
        let Self { var, block, binding, path } = self;
        // Different native binding role, not the contents of the console V#. Put it on the
        // same exact table path but mark the internal declaration key as metadata.
        let metadata = ResourcePath { byte: u32::MAX, ..path.clone() };
        let (stride_binding, strides) = cx.descriptor(DescKind::StorageBuffer, metadata, false, |b| {
            let block = words(b);
            b.global_var(sc::STORAGE_BUFFER, block)
        });
        cx.b.decorate(strides, deco::NON_WRITABLE, &[]);
        let d = &mut cx.descriptors[stride_binding as usize];
        d.source = path;
        d.detail = BindingDetail::RuntimeBufferStrides { array_binding: binding };
        Table { var, block, strides }
    }
}

impl Table {
    /// Use a valid dummy element for an out-of-range lookup, then expose a zero data length
    /// so the dummy is not actually loaded/stored. Native owner must always bind element 0,
    /// including when count is zero, and must publish exactly one stride word per live entry.
    pub(super) fn resolve(&self, cx: &mut Ctx<'_>, index_var: u32) -> Selected {
        let b = &mut cx.b;
        let t = b.t_u32;
        let slot = b.load(t, index_var);
        let metadata_words = b.emit(op::ARRAY_LENGTH, t, &[self.strides, 0]);
        let zero = b.ku(0);
        let one = b.ku(1);
        let count_ptr = b.ptr_to(sc::STORAGE_BUFFER, t, self.strides, &[zero, zero]);
        let published = b.load(t, count_ptr);
        let capacity = b.bin(op::I_SUB, metadata_words, one);
        let fits = b.ucmp(op::U_LESS_THAN, published, capacity);
        let count = b.emit(op::SELECT, t, &[fits, published, capacity]);
        let live = b.ucmp(op::U_LESS_THAN, slot, count);
        let safe = b.emit(op::SELECT, t, &[live, slot, zero]);
        let block = b.ptr_to(sc::STORAGE_BUFFER, self.block, self.var, &[safe]);
        b.decorate(block, NON_UNIFORM, &[]);
        let words = b.emit(op::ARRAY_LENGTH, t, &[block, 0]);
        let words = b.emit(op::SELECT, t, &[live, words, zero]);
        let stride_word = b.bin(op::I_ADD, safe, one);
        let stride_bound = b.emit(op::SELECT, t, &[live, metadata_words, zero]);
        Selected { block, words, stride_word, stride_bound }
    }
}

pub(super) struct Selected {
    pub(super) block: u32,
    pub(super) words: u32,
    pub(super) stride_word: u32,
    pub(super) stride_bound: u32,
}

/// The pointer operand of the memory instruction, not just its array index, is NonUniform.
pub(super) fn decorate_pointer(b: &mut Builder, ptr: u32, selected: bool) {
    if selected {
        b.decorate(ptr, NON_UNIFORM, &[]);
    }
}

pub(super) fn declare_images(
    cx: &mut Ctx<'_>,
    kind: DescKind,
    path: ResourcePath,
    ty: u32,
    writable: bool,
    storage_format: Option<StorageImageFormat>,
) -> anyhow::Result<(u32, u32)> {
    let (capability, detail) = match (&kind, storage_format) {
        (DescKind::TexelBuffer { storage: false, .. }, None) => (
            UNIFORM_TEXEL_BUFFER_ARRAY_NON_UNIFORM_INDEXING,
            BindingDetail::RuntimeUniformTexelArray { entry_bytes: ENTRY_BYTES },
        ),
        (DescKind::SampledImage { dim, .. }, None) => (
            SAMPLED_IMAGE_ARRAY_NON_UNIFORM_INDEXING,
            BindingDetail::RuntimeSampledImageArray { entry_bytes: IMAGE_ENTRY_BYTES, dim: *dim },
        ),
        (DescKind::StorageImage { .. }, Some(StorageImageFormat::R16Uint)) => (
            STORAGE_IMAGE_ARRAY_NON_UNIFORM_INDEXING,
            BindingDetail::RuntimeR16UintImageArray { entry_bytes: IMAGE_ENTRY_BYTES },
        ),
        (DescKind::StorageImage {
            dim: crate::api::ImageDim::D2, arrayed: false, comp: crate::api::Comp::Uint,
        }, Some(StorageImageFormat::R32Uint)) if writable => (
            STORAGE_IMAGE_ARRAY_NON_UNIFORM_INDEXING,
            BindingDetail::RuntimeR32UintImageArray { entry_bytes: IMAGE_ENTRY_BYTES },
        ),
        _ => anyhow::bail!("unsupported runtime image array {kind:?} with format {storage_format:?}"),
    };
    cx.b.extension("SPV_EXT_descriptor_indexing");
    for capability in [SHADER_NON_UNIFORM, RUNTIME_DESCRIPTOR_ARRAY, capability] {
        cx.b.capability(capability);
    }
    // R16ui and R32ui share a Uint storage kind. Include their concrete
    // formats in the declaration key before the descriptor is interned.
    Ok(cx.descriptor_with_detail(kind, path, writable, detail, |b| {
        let array = b.runtime_descriptor_array(ty);
        b.global_var(sc::UNIFORM_CONSTANT, array)
    }))
}

pub(super) fn declare_image_count(cx: &mut Ctx<'_>, array_binding: u32) -> u32 {
    let path = cx.descriptors[array_binding as usize].source.clone();
    // Key the count by its actual array binding. Float and Uint fetches,
    // arrayed samples and storage writes may all name the same T# path.
    let detail = match cx.descriptors[array_binding as usize].detail {
        BindingDetail::RuntimeUniformTexelArray { .. } => BindingDetail::RuntimeUniformTexelCount { array_binding },
        BindingDetail::RuntimeR16UintImageArray { .. } | BindingDetail::RuntimeR32UintImageArray { .. } =>
            BindingDetail::RuntimeStorageImageCount { array_binding },
        _ => BindingDetail::RuntimeSampledImageCount { array_binding },
    };
    let (_, var) = cx.descriptor_with_detail(DescKind::StorageBuffer, path, false, detail, |b| {
        let block = b.struct_ty(&[b.t_u32]);
        b.decorate(block, deco::BLOCK, &[]);
        b.member_decorate(block, 0, deco::OFFSET, &[0]);
        b.global_var(sc::STORAGE_BUFFER, block)
    });
    cx.b.decorate(var, deco::NON_WRITABLE, &[]);
    var
}

/// Sampler array: runtime array of `OpTypeSampler` (feature: shaderSampledImageArrayNonUniformIndexing).
pub(super) fn declare_samplers(cx: &mut Ctx<'_>, kind: DescKind, path: ResourcePath) -> (u32, u32) {
    cx.b.extension("SPV_EXT_descriptor_indexing");
    for capability in [SHADER_NON_UNIFORM, RUNTIME_DESCRIPTOR_ARRAY, SAMPLED_IMAGE_ARRAY_NON_UNIFORM_INDEXING] {
        cx.b.capability(capability);
    }
    let (binding, var) = cx.descriptor(kind, path, false, |b| {
        let st = b.sampler();
        let array = b.runtime_descriptor_array(st);
        b.global_var(sc::UNIFORM_CONSTANT, array)
    });
    cx.descriptors[binding as usize].detail = BindingDetail::RuntimeSamplerArray { entry_bytes: SAMPLER_ENTRY_BYTES };
    (binding, var)
}

pub(super) fn declare_sampler_count(cx: &mut Ctx<'_>, array_binding: u32) -> u32 {
    let path = cx.descriptors[array_binding as usize].source.clone();
    let metadata = ResourcePath { byte: u32::MAX, ..path.clone() };
    let (binding, var) = cx.descriptor(DescKind::StorageBuffer, metadata, false, |b| {
        let block = b.struct_ty(&[b.t_u32]);
        b.decorate(block, deco::BLOCK, &[]);
        b.member_decorate(block, 0, deco::OFFSET, &[0]);
        b.global_var(sc::STORAGE_BUFFER, block)
    });
    cx.b.decorate(var, deco::NON_WRITABLE, &[]);
    let d = &mut cx.descriptors[binding as usize];
    d.source = path;
    d.detail = BindingDetail::RuntimeSamplerCount { array_binding };
    var
}

/// The selected sampler of the array (element 0 when the index is not live; the caller's result for such a lane
/// is then undefined by the hardware as well: an S# index past the table reads outside the V#).
pub(super) fn select_sampler(b: &mut Builder, array: u32, count: u32, index_var: u32) -> u32 {
    let t = b.t_u32;
    let zero = b.ku(0);
    let slot = b.load(t, index_var);
    let count_ptr = b.ptr_to(sc::STORAGE_BUFFER, t, count, &[zero]);
    let count = b.load(t, count_ptr);
    let live = b.ucmp(op::U_LESS_THAN, slot, count);
    let safe = b.emit(op::SELECT, t, &[live, slot, zero]);
    let st = b.sampler();
    let ptr = b.ptr_to(sc::UNIFORM_CONSTANT, st, array, &[safe]);
    let sm = b.load(st, ptr);
    b.decorate(sm, NON_UNIFORM, &[]);
    sm
}

pub(super) fn select_image(b: &mut Builder, array: u32, ty: u32, count: u32, index_var: u32) -> (u32, u32) {
    let t = b.t_u32;
    let zero = b.ku(0);
    let slot = b.load(t, index_var);
    let count_ptr = b.ptr_to(sc::STORAGE_BUFFER, t, count, &[zero]);
    let count = b.load(t, count_ptr);
    let live = b.ucmp(op::U_LESS_THAN, slot, count);
    let safe = b.emit(op::SELECT, t, &[live, slot, zero]);
    let ptr = b.ptr_to(sc::UNIFORM_CONSTANT, ty, array, &[safe]);
    let image = b.load(ty, ptr);
    b.decorate(image, NON_UNIFORM, &[]);
    (image, live)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ComputeIn, Options, Stage, StageInput, StageKey};

    fn lower_with_shift(shift: u32) -> anyhow::Result<crate::Lowered> {
        lower_table_access(shift, [0xe030_2000, 0x8002_0000]) // buffer_load_dword v0, v0, s[8:11], 0 idxen
    }

    /// The table-selected V# consumed by one MUBUF/MTBUF instruction `access` (v0 index, s[8:11]).
    fn lower_table_access(shift: u32, access: [u32; 2]) -> anyhow::Result<crate::Lowered> {
        // Synthetic: scalar slot from s2, root in s[0:1], V# in s[8:11]. Reuse s106 between
        // the descriptor load and MUBUF so lowering must not read the register at the use.
        let code = [
            0xf408_0200, 0xfa00_0020, // s_load_dwordx4 s[8:11], s[0:1], 0x20
            0x8f6a_8002 | (shift << 8), // s_lshl_b32 s106, s2, shift
            0xf428_0204, 0xd400_0000, // s_buffer_load_dwordx4 s[8:11], s[8:11], s106
            0xbeea_0381, // s_mov_b32 s106, 1
            access[0], access[1],
            0xbf81_0000, // s_endpgm
        ].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 0 }, Stage::Compute, &code);
        input.user_sgprs = 3;
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 1, ..Default::default() });
        crate::lower(&input, &Options::default())
    }

    #[test]
    fn emits_native_indexed_buffer_and_stride_contract() {
        let lowered = lower_with_shift(4).unwrap();
        assert_eq!(lowered.descriptors.len(), 2);
        let array = &lowered.descriptors[0];
        let strides = &lowered.descriptors[1];
        assert_eq!(array.source.key(), "USER[0]{0x20}+0x0[]");
        assert_eq!(array.detail, BindingDetail::RuntimeBufferArray { entry_bytes: 16 });
        assert_eq!(strides.source, array.source);
        assert_eq!(strides.detail, BindingDetail::RuntimeBufferStrides { array_binding: array.binding });
        let mut stream = &lowered.spirv[5..];
        let mut nonuniform = 0;
        let mut array_caps = Vec::new();
        while let Some(&head) = stream.first() {
            let len = (head >> 16) as usize;
            match head as u16 {
                op::CAPABILITY => array_caps.push(stream[1]),
                op::DECORATE if stream[2] == NON_UNIFORM => nonuniform += 1,
                _ => {}
            }
            stream = &stream[len..];
        }
        assert!(array_caps.contains(&RUNTIME_DESCRIPTOR_ARRAY));
        assert!(array_caps.contains(&STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING));
        assert_eq!(nonuniform, 2, "selected block for length and data pointer for load");
        let check = crate::harness::spvcheck::check_module(&lowered.spirv);
        assert!(check.ok(), "{:?}", check.errors);
    }

    #[test]
    fn emits_native_indexed_sampled_image_and_count() {
        let code = image_table_code(&[
            0xf038_0b08, 0x0002_0100, // image_get_resinfo v[1:3], v0, s[8:15], dmask=0xb, dim=2D
            0xf004_0108, 0x0002_0400, // image_load_mip v4, v[0:2], s[8:15], dmask=1, dim=2D
        ]);
        let lowered = crate::lower(&image_table_input(&code), &Options::default()).unwrap();
        let [images, count] = lowered.descriptors.as_slice() else { panic!("expected image array and count") };
        assert_eq!(images.source.key(), "USER[0]{0x10}+0x0[]");
        assert_eq!(images.detail, BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: crate::api::ImageDim::D2 });
        assert_eq!(count.detail, BindingDetail::RuntimeSampledImageCount { array_binding: images.binding });
        assert_eq!(images.source, count.source);
    }

    fn image_table_code(accesses: &[u32]) -> Vec<u8> {
        [
            0xf408_0200u32, 0xfa00_0010, // load T# table V# from USER[0]+0x10
            0x8f6a_8502, 0xf42c_0204, 0xd400_0000, // load s[8:15] at s2 << 5
            0xbeea_0381, // reuse s106
        ].into_iter().chain(accesses.iter().copied()).chain([0xbf81_0000]).flat_map(u32::to_le_bytes).collect()
    }

    fn image_table_input(code: &[u8]) -> StageInput<'_> {
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 1 }, Stage::Compute, code);
        input.user_sgprs = 3;
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 3, ..Default::default() });
        input
    }

    #[test]
    fn typed_t32_views_have_distinct_arrays_and_paired_counts() -> anyhow::Result<()> {
        use crate::api::{Comp, ImageDim, WaveModel};
        use StorageImageFormat::{R16Uint, R32Uint};
        let code = image_table_code(&[0xf004_0108, 0x0002_0400]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let input = image_table_input(&code);
        let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
        let path = ResourcePath { user_sgpr: 0, chain: vec![(0x10, true)], byte: 0, dynamic: true };
        let mut vars = std::collections::BTreeSet::new();
        let dim = ImageDim::D2;
        for (arrayed, comp) in [(false, Comp::Float), (true, Comp::Float), (false, Comp::Uint)] {
            let kind = DescKind::SampledImage { dim, arrayed, ms: false, comp };
            let ct = if comp == Comp::Uint { cx.b.t_u32 } else { cx.b.t_f32 };
            let ty = cx.b.image(ct, 1, 0, arrayed, false, 1, 0);
            let (_, var) = declare_images(&mut cx, kind, path.clone(), ty, false, None)?;
            assert!(vars.insert(var));
        }
        let storage = DescKind::StorageImage { dim, arrayed: false, comp: Comp::Uint };
        for (format, value, detail) in [
            (R16Uint, 38, BindingDetail::RuntimeR16UintImageArray { entry_bytes: 32 }),
            (R32Uint, 33, BindingDetail::RuntimeR32UintImageArray { entry_bytes: 32 }),
        ] {
            assert_eq!(format.spirv_format(), value);
            let ty = cx.b.image(cx.b.t_u32, 1, 0, false, false, 2, value);
            let (slot, var) = declare_images(&mut cx, storage.clone(), path.clone(), ty, true, Some(format))?;
            assert!(vars.insert(var));
            assert_eq!(cx.descriptors[slot as usize].detail, detail);
        }
        assert_eq!(cx.descriptors.len(), 5);
        assert!(cx.b.has_capability(SAMPLED_IMAGE_ARRAY_NON_UNIFORM_INDEXING));
        assert!(cx.b.has_capability(STORAGE_IMAGE_ARRAY_NON_UNIFORM_INDEXING));
        assert!(cx.b.has_capability(RUNTIME_DESCRIPTOR_ARRAY));
        assert!(cx.b.has_capability(SHADER_NON_UNIFORM));
        for array_binding in 0..5 {
            let var = declare_image_count(&mut cx, array_binding);
            assert!(vars.insert(var));
            let count = cx.descriptors.last().unwrap();
            assert_eq!(count.source, path);
            assert_eq!(count.detail, if array_binding < 3 {
                BindingDetail::RuntimeSampledImageCount { array_binding }
            } else {
                BindingDetail::RuntimeStorageImageCount { array_binding }
            });
        }
        assert_eq!(cx.descriptors.len(), 10);
        Ok(())
    }

    #[test]
    fn feedback_array_requires_a_writable_proven_uint_2d_view() {
        use crate::api::{Comp, ImageDim, WaveModel};
        let code = image_table_code(&[0xf020_0108, 0x0002_0400]);
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let input = image_table_input(&code);
        let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
        let path = ResourcePath { user_sgpr: 0, chain: vec![(0x10, true)], byte: 0, dynamic: true };
        let proof = Some(StorageImageFormat::R32Uint);
        let ty = cx.b.image(cx.b.t_u32, 1, 0, false, false, 2, 33);
        for (dim, arrayed, comp, writable, format) in [
            (ImageDim::D2, false, Comp::Uint, true, None),
            (ImageDim::D2, false, Comp::Uint, false, proof),
            (ImageDim::D2, false, Comp::Float, true, proof),
            (ImageDim::D2, true, Comp::Uint, true, proof),
            (ImageDim::D1, false, Comp::Uint, true, proof),
        ] {
            let kind = DescKind::StorageImage { dim, arrayed, comp };
            assert!(declare_images(&mut cx, kind, path.clone(), ty, writable, format).is_err());
        }
        assert!(cx.descriptors.is_empty());
    }

    #[test]
    fn runtime_table_1d_width_and_fetch_keep_separate_counts_from_2d() {
        use crate::api::ImageDim;
        let code = image_table_code(&[
            0xf038_0100, 0x0002_0300, // width, dim=1D
            0xf000_0f00, 0x0002_0400, // image_load v[4:7], dim=1D
            0xf004_0108, 0x0002_0800, // image_load_mip v8, dim=2D
        ]);
        let lowered = crate::lower(&image_table_input(&code), &Options::default()).unwrap();
        assert_eq!(lowered.descriptors.len(), 4);
        for dim in [ImageDim::D1, ImageDim::D2] {
            let detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
            let images = lowered.descriptors.iter().find(|d| d.detail == detail).unwrap();
            assert_eq!(images.source.key(), "USER[0]{0x10}+0x0[]");
            let count = BindingDetail::RuntimeSampledImageCount { array_binding: images.binding };
            assert!(lowered.descriptors.iter().any(|d| d.detail == count && d.source == images.source));
        }
        let check = crate::harness::spvcheck::check_module(&lowered.spirv);
        assert!(check.ok(), "{:?}", check.errors);
    }

    #[test]
    fn runtime_table_2d_array_grad_and_2d_keep_distinct_views_and_counts() {
        use crate::api::{Comp, ImageDim};
        let code = image_table_code(&[
            0xf408_0400, 0xfa00_0040, // sampler s[16:19]
            0x7e06_0280, 0x7e08_0280, 0x7e0a_0280, 0x7e0c_0280, // initialize v3..6
            0xf088_0728, 0x0082_0b00, // image_sample_d: v0..3 gradients, v4..6 UV and layer
            0xf004_0108, 0x0002_0800, // image_load_mip through the same T# as ordinary 2D
        ]);
        let input = image_table_input(&code);
        let lowered = crate::lower(&input, &Options::default()).unwrap();
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let r = crate::reflect::reflect(&prog, &input, &Default::default()).unwrap();
        assert_eq!(lowered.descriptors, r.descriptors());
        assert_eq!(lowered.descriptors.len(), 5);
        for arrayed in [true, false] {
            let kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed, ms: false, comp: Comp::Float };
            let image = lowered.descriptors.iter().find(|d| d.kind == kind).unwrap();
            assert_eq!(image.source.key(), "USER[0]{0x10}+0x0[]");
            assert_eq!(image.detail, BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 });
            let count = BindingDetail::RuntimeSampledImageCount { array_binding: image.binding };
            assert!(lowered.descriptors.iter().any(|d| d.detail == count && d.source == image.source));
        }
        let check = crate::harness::spvcheck::check_module(&lowered.spirv);
        assert!(check.ok(), "{:?}", check.errors);
        let mut stream = &lowered.spirv[5..];
        let mut grad = false;
        let mut nonuniform = false;
        while let Some(&head) = stream.first() {
            match head as u16 {
                op::IMAGE_SAMPLE_EXPLICIT_LOD => grad |= stream[5] == 4,
                op::CAPABILITY => nonuniform |= stream[1] == SAMPLED_IMAGE_ARRAY_NON_UNIFORM_INDEXING,
                _ => {}
            }
            stream = &stream[(head >> 16) as usize..];
        }
        assert!(grad && nonuniform);
    }

    #[test]
    fn base_face_gradients_share_runtime_cube_bank_and_keep_unmarked_d2() {
        use crate::api::ImageDim;
        use crate::reflect::ReflectOptions;
        let code = image_table_code(&[
            0xf408_0400, 0xfa00_0040, // sampler s[16:19]
            0x7e00_0280, 0x7e02_0280, 0x7e04_0280, 0x7e06_0280, // gradients
            0x7e08_02f2, 0x7e0a_02f4, 0x7e0c_0280, // s=1, t=2, MinLod=0
            0xf088_0708, 0x0082_0b00, // PC 3c: D2 address, base cube face
            0xf08c_0708, 0x0082_0b00, // PC 44: same plus MinLod
            0xf088_0708, 0x0082_0b00, // PC 4c: ordinary D2
        ]);
        let mut input = StageInput::new(StageKey { family: 1, ordinal: 3265 }, Stage::Pixel, &code);
        input.user_sgprs = 3;
        input.shader_registers.extend([(0x1b3, 0), (0x1b4, 0)]);
        let mut opts = ReflectOptions::default();
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let baseline = crate::reflect::reflect(&prog, &input, &opts).unwrap();
        assert!(!baseline.bindings.iter().any(|b| matches!(b.kind,
            DescKind::SampledImage { dim: ImageDim::Cube, .. })));
        opts.base_cube_gradients.extend([0x3c, 0x44]);
        let r = crate::reflect::reflect(&prog, &input, &opts).unwrap();
        assert_eq!(r.site(0x3c).res, r.site(0x44).res);
        assert_ne!(r.site(0x3c).res, r.site(0x4c).res);
        let lowered = crate::lower_with_reflection(&input, &Options::default(), &opts).unwrap();
        assert_eq!(lowered.descriptors, r.descriptors());
        assert_eq!(lowered.descriptors.len(), 5);
        for dim in [ImageDim::Cube, ImageDim::D2] {
            assert!(lowered.descriptors.iter().any(|d|
                d.detail == BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim }));
        }
        let check = crate::harness::spvcheck::check_module(&lowered.spirv);
        assert!(check.ok(), "{:?}", check.errors);
        let mut masks = vec![];
        let mut stream = &lowered.spirv[5..];
        while let Some(&head) = stream.first() {
            if head as u16 == op::IMAGE_SAMPLE_EXPLICIT_LOD {
                masks.push(stream[5]);
            }
            stream = &stream[(head >> 16) as usize..];
        }
        assert_eq!(masks, [4, 0x84, 4]);
    }

    #[test]
    fn base_face_gradient_requires_every_pc_and_exact_pixel_contract() {
        use crate::reflect::{ReflectOptions, reflect};
        let mut opts = ReflectOptions::default();
        opts.base_cube_gradients.insert(0x20);
        let rejected = |access, operands, stage, offset: u8, opts: &ReflectOptions| {
            let mut code = image_table_code(&[0xf408_0400, 0xfa00_0040, access, operands]);
            code[4] = offset;
            let mut input = StageInput::new(StageKey { family: 1, ordinal: 3265 }, stage, &code);
            input.user_sgprs = 3;
            let prog = crate::decode::decode_program_general(&code).unwrap();
            assert!(reflect(&prog, &input, opts).is_err(), "accepted {access:#x} {operands:#x}");
        };
        for (access, operands) in [
            (0xf088_0728, 0x0082_0b00), // array
            (0xf088_0718, 0x0082_0b00), // already cube
            (0xf080_0708, 0x0082_0b00), // implicit derivatives
            (0xf088_1708, 0x0082_0b00), // unnormalized
            (0xf088_0708, 0x8082_0b00), // D16
            (0xf088_0708, 0x4082_0b00), // A16
        ] {
            rejected(access, operands, Stage::Pixel, 0x10, &opts);
        }
        rejected(0xf088_0708, 0x0082_0b00, Stage::Compute, 0x10, &opts);
        rejected(0xf088_0708, 0x0082_0b00, Stage::Pixel, 0x20, &opts);
        opts.comp_hints.insert("USER[0]{0x10}+0x0[]".into(), crate::api::Comp::Uint);
        rejected(0xf088_0708, 0x0082_0b00, Stage::Pixel, 0x10, &opts);
        opts.comp_hints.clear();
        opts.base_cube_gradients.insert(0x24); // operand word, not an instruction
        rejected(0xf088_0708, 0x0082_0b00, Stage::Pixel, 0x10, &opts);
    }

    #[test]
    fn runtime_table_2d_array_pixel_adjust_reuses_grad_view() {
        use crate::api::ImageDim;
        let reflect_pair = |sample| {
            let code = image_table_code(&[
                0xf408_0400, 0xfa00_0040, // sampler s[16:19]
                0xf088_0728, 0x0082_0b00, // image_sample_d
                sample, 0x0082_0800,
            ]);
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut input = StageInput::new(StageKey { family: 1, ordinal: 2007 }, Stage::Pixel, &code);
            input.user_sgprs = 3;
            crate::reflect::reflect(&prog, &input, &Default::default())
        };
        for mask in 1u32..=15 {
            let adjusted = 0xf080_0029 | (mask << 8);
            let r = reflect_pair(adjusted).unwrap_or_else(|e| panic!("dmask {mask:#x}: {e:?}"));
            let descriptors = r.descriptors();
            let [image, sampler, count] = descriptors.as_slice() else { panic!("expected shared array and count") };
            assert!(matches!(image.kind, DescKind::SampledImage { dim: ImageDim::D2, arrayed: true, .. }));
            assert!(matches!(sampler.kind, DescKind::Sampler { .. }));
            assert_eq!(count.detail, BindingDetail::RuntimeSampledImageCount { array_binding: image.binding });
            let lz = reflect_pair(0xf09c_0028 | (mask << 8)).unwrap_or_else(|e| panic!("LOD zero dmask {mask:#x}: {e:?}"));
            assert_eq!(lz.descriptors(), descriptors);
            assert!(reflect_pair(adjusted & !1).is_err(), "implicit without adjust, dmask {mask:#x}");
        }
        assert!(reflect_pair(0xf080_0029).is_err()); // empty mask
        assert!(reflect_pair(0xf09c_0028).is_err()); // LOD zero, empty mask
        assert!(reflect_pair(0xf0bc_0128).is_err()); // image_sample_c_lz
    }

    #[test]
    fn runtime_table_2d_array_requires_normalized_float_grad_in_compute() {
        use crate::reflect::{ReflectOptions, StorageImageFormat, reflect};
        let check = |access, operands, opts: &ReflectOptions| {
            let code = image_table_code(&[0xf408_0400, 0xfa00_0040, access, operands]);
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let e = reflect(&prog, &image_table_input(&code), opts).expect_err("unexpected array sample");
            assert!(format!("{e:?}").contains("unsupported T# access"), "{access:#x} {operands:#x}: {e:?}");
        };
        let mut opts = ReflectOptions::default();
        for (access, operands) in [
            (0xf088_1728, 0x0082_0b00), // unnormalized
            (0xf088_0728, 0x4082_0b00), // A16
            (0xf088_0728, 0x8082_0b00), // D16
            (0xf080_0728, 0x0082_0b00), // implicit LOD
            (0xf080_0729, 0x0082_0b00), // adjusted implicit LOD outside pixel
            (0xf09c_0728, 0x0082_0b00), // LOD zero outside pixel
            (0xf090_0728, 0x0082_0b00), // explicit LOD
            (0xf0bc_0128, 0x0082_0b00), // depth compare
        ] {
            check(access, operands, &opts);
        }
        let key = "USER[0]{0x10}+0x0[]";
        opts.comp_hints.insert(key.into(), crate::api::Comp::Uint);
        check(0xf088_0728, 0x0082_0b00, &opts);
        opts.comp_hints.clear();
        opts.storage_formats.insert(key.into(), StorageImageFormat::R16Uint);
        check(0xf088_0728, 0x0082_0b00, &opts);
    }

    #[test]
    fn runtime_table_1d_refuses_other_queries_mip_packed_and_storage() {
        use crate::reflect::{ReflectOptions, StorageImageFormat, reflect};
        // Packed access is rejected by the instruction decoder before reflection.
        let packed = image_table_code(&[0xf008_0100, 0x0002_0300]);
        let error = crate::lower(&image_table_input(&packed), &Options::default()).err().expect("packed 1D load");
        assert!(format!("{error:#}").contains("MIMG opcode 0x2"), "{error:#}");
        for (access, storage) in [
            (0xf038_0300, false), // width and height
            (0xf004_0100, false), // load_mip
            (0xf020_0100, false), // store
            (0xf000_0100, true), // storage view
        ] {
            let code = image_table_code(&[access, 0x0002_0300]);
            let prog = crate::decode::decode_program_general(&code).unwrap();
            let mut opts = ReflectOptions::default();
            if storage {
                opts.storage_formats.insert("USER[0]{0x10}+0x0[]".into(), StorageImageFormat::R16Uint);
            }
            let e = reflect(&prog, &image_table_input(&code), &opts).err().unwrap_or_else(|| panic!("accepted {access:#x} storage={storage}"));
            assert!(format!("{e:?}").contains("unsupported T# access"), "{access:#x}: {e:?}");
        }
    }

    /// r388 follow-up 10: the T# table sampled as a cube with explicit LOD (tl.bin 0x2f38 `image_sample_lz` dim 3) and
    /// read as 2D in the same program: one binding per dimension over the same table.
    #[test]
    fn runtime_table_sampled_as_cube_and_read_as_2d_has_one_binding_per_dim() {
        let code = [
            0xf408_0200u32, 0xfa00_0010, // s_load_dwordx4 s[8:11], s[0:1], 0x10
            0xf408_0400, 0xfa00_0040, // s_load_dwordx4 s[16:19], s[0:1], 0x40 (static S#)
            0x8f6a_8502, // s_lshl_b32 s106, s2, 5
            0xf42c_0204, 0xd400_0000, // s_buffer_load_dwordx8 s[8:15], s[8:11], s106
            0xbeea_0381, // s_mov_b32 s106, 1
            0xf09c_0118, 0x0082_0400, // image_sample_lz v4, v[0:2], s[8:15], s[16:19], dmask=1, dim=cube
            0xf004_0108, 0x0002_0500, // image_load_mip v5, v[0:2], s[8:15], dmask=1, dim=2D
            0xbf81_0000,
        ].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 1 }, Stage::Compute, &code);
        input.user_sgprs = 3;
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 3, ..Default::default() });
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let r = crate::reflect::reflect(&prog, &input, &Default::default()).unwrap_or_else(|e| panic!("{e:?}"));
        let table: Vec<_> = r.bindings.iter().filter(|b| b.origin.dynamic && matches!(b.kind, DescKind::SampledImage { .. })).collect();
        let dims: Vec<_> = table.iter().map(|b| match b.kind { DescKind::SampledImage { dim, .. } => dim, _ => unreachable!() }).collect();
        assert_eq!(table.len(), 2, "{:?}", r.bindings.iter().map(|b| &b.kind).collect::<Vec<_>>());
        assert!(dims.contains(&crate::api::ImageDim::Cube) && dims.contains(&crate::api::ImageDim::D2));
        assert!(table.iter().all(|b| b.origin.key() == "USER[0]{0x10}+0x0[]"));
    }

    /// r388 follow-up 10: a runtime-indexed cube sample with a depth compare stays refused by name.
    #[test]
    fn runtime_table_cube_compare_sample_is_refused() {
        let code = [
            0xf408_0200u32, 0xfa00_0010, 0xf408_0400, 0xfa00_0040, 0x8f6a_8502, 0xf42c_0204, 0xd400_0000, 0xbeea_0381,
            0xf0bc_0118, 0x0082_0400, // image_sample_c_lz (opcode 0x2f), dim=cube
            0xbf81_0000,
        ].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 1 }, Stage::Compute, &code);
        input.user_sgprs = 3;
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 3, ..Default::default() });
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let e = crate::reflect::reflect(&prog, &input, &Default::default()).err().expect("cube compare refused");
        assert!(format!("{e:?}").contains("unsupported T# access"), "{e:?}");
    }

    /// r63-desc: `tbuffer_*` keeps its format in the instruction, so a table-selected V# is the same raw
    /// word array (plus native stride) as for a dword access; `buffer_*_format_*` needs the runtime V#
    /// format and stays refused.
    #[test]
    fn tbuffer_through_runtime_table_is_a_raw_word_array() {
        // tbuffer_load_format_xy v[0:1], v0, s[8:11], 0 idxen format:22 (BUF_FMT_32_FLOAT)
        let lowered = lower_table_access(4, [0xe8b1_2000, 0x8002_0000]).unwrap();
        let [array, strides] = lowered.descriptors.as_slice() else { panic!("expected table and strides") };
        assert_eq!(array.source.key(), "USER[0]{0x20}+0x0[]");
        assert_eq!(array.detail, BindingDetail::RuntimeBufferArray { entry_bytes: 16 });
        assert_eq!(strides.detail, BindingDetail::RuntimeBufferStrides { array_binding: array.binding });
        let check = crate::harness::spvcheck::check_module(&lowered.spirv);
        assert!(check.ok(), "{:?}", check.errors);
        // buffer_load_format_x v0, v0, s[8:11], 0 idxen: the element format lives in the runtime V#
        let err = lower_table_access(4, [0xe000_2000, 0x8002_0000]).unwrap_err();
        assert!(format!("{err:#}").contains("neither a raw dword nor a non-D16 tbuffer"), "{err:#}");
    }

    #[test]
    fn refuses_unproven_alignment() {
        let err = lower_with_shift(3).unwrap_err();
        assert!(format!("{err:#}").contains("aligned dominating V# table load"), "{err:#}");
    }
}
