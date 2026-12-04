//! Native buffer-table lowering for a V# selected by a scalar byte offset. The console descriptor load
//! becomes a snapshot of the slot index; only native views and native stride metadata reach Vulkan.
use crate::api::{BindingDetail, DescKind, ResourcePath};
use crate::builder::{Builder, deco, op, sc};
use crate::ctx::Ctx;
use crate::mem::model::{Smem, SmemKind};
use crate::sem::Be;

pub(crate) const ENTRY_BYTES: u32 = 16;
const ENTRY_SHIFT: u32 = ENTRY_BYTES.trailing_zeros();
const NON_UNIFORM: u32 = 5300;
const SHADER_NON_UNIFORM: u32 = 5301;
const RUNTIME_DESCRIPTOR_ARRAY: u32 = 5302;
const STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING: u32 = 5308;

pub(crate) fn table_path(path: &ResourcePath) -> bool {
    path.dynamic && path.user_sgpr == 0 && path.chain.as_slice() == [(0x20, true)]
        && path.byte == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IndexLoad {
    pub(crate) pc: u32,
    pub(crate) sgpr: u32,
}

impl IndexLoad {
    /// A single dwordx4 load is one complete V# element, never a partial or mixed-type entry.
    pub(crate) fn new(pc: u32, smem: &Smem, aligned: bool, path: &ResourcePath) -> Option<Self> {
        if !aligned || !table_path(path) || smem.kind != SmemKind::BufferLoad || smem.dwords != 4 || smem.imm != 0 {
            return None;
        }
        Some(Self { pc, sgpr: smem.soffset? })
    }

    pub(crate) fn snapshot(self, cx: &mut Ctx<'_>, var: u32) {
        let soff = cx.s(self.sgpr);
        let shift = cx.b.ku(ENTRY_SHIFT);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ComputeIn, Options, Stage, StageInput, StageKey};

    fn lower_with_shift(shift: u32) -> anyhow::Result<crate::Lowered> {
        // Synthetic: scalar slot from s2, root in s[0:1], V# in s[8:11]. Reuse s106 between
        // the descriptor load and MUBUF so lowering must not read the register at the use.
        let code = [
            0xf408_0200, 0xfa00_0020, // s_load_dwordx4 s[8:11], s[0:1], 0x20
            0x8f6a_8002 | (shift << 8), // s_lshl_b32 s106, s2, shift
            0xf428_0204, 0xd400_0000, // s_buffer_load_dwordx4 s[8:11], s[8:11], s106
            0xbeea_0381, // s_mov_b32 s106, 1
            0xe030_2000, 0x8002_0000, // buffer_load_dword v0, v0, s[8:11], 0 idxen
            0xbf81_0000, // s_endpgm
        ].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 0 }, Stage::Compute, &code);
        input.user_sgprs = 3;
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], ..Default::default() });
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
    fn refuses_unproven_alignment() {
        let err = lower_with_shift(3).unwrap_err();
        assert!(format!("{err:#}").contains("aligned same-block V# table load"));
    }
}
