//! Connect the shared memory semantics to the general SPIR-V emitter.
use super::bindless::{self, Array, IndexLoad, Selected, Table};
use super::lower::{BinOp, Cmp, Emit, FOp, ImageReq, LdsRmw, Lowerer};
use super::model::{AddrComp, AtomicOp, Buffer, BufferData, BufferKind, DsAtomic, DsKind, ImageKind, MemEnc, MemInst, SampleMods, SpvDim};
use crate::api::{BindingDetail, Comp, DescKind, ImageDim as ApiDim, Stage};
use crate::builder::{Builder, cap, deco, op, sc};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program, src9};
use crate::handlers::InstLower;
use crate::reflect::{Reflection, reflect};
use crate::sem::{self, Be};
use anyhow::{Context, Result, anyhow, bail, ensure};
use std::collections::BTreeMap;
use std::rc::Rc;

#[path = "image_lod.rs"]
mod image_lod;
#[path = "cube.rs"]
mod cube;
#[path = "compute_lod.rs"]
mod compute_lod;
#[path = "resinfo.rs"]
mod resinfo;
#[path = "local_literal_r52.rs"]
mod local_literal;

pub struct Memory;
pub static HANDLER: Memory = Memory;

#[test]
fn static_sampler_words_split_by_compare_mode() {
    use crate::api::{ComputeIn, StageInput, StageKey, WaveModel};
    // Two distinct 2D textures share s[16:19]. A nonzero compare function
    // must not enable comparison for the ordinary sample, or vice versa.
    for word0 in [0u32, 0x3000] {
        let code: Vec<_> = [
            0xf40c_0200, 0xfa00_0000, // s_load_dwordx8 s[8:15], s[0:1], 0
            0xf40c_0600, 0xfa00_0020, // s_load_dwordx8 s[24:31], s[0:1], 0x20
            0xbe90_03ff, word0, // s_mov_b32 s16, literal
            0xbe91_0380, 0xbe92_0380, 0xbe93_0380, // s17..19 = 0
            0xf09c_0108, 0x0082_0400, // image_sample_lz, T# s8
            0xf0bc_0108, 0x0086_0500, // image_sample_c_lz, T# s24
            0xf09c_0108, 0x0082_0600, // second ordinary use
            0xbf81_0000,
        ].into_iter().flat_map(u32::to_le_bytes).collect();
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 1 }, Stage::Compute, &code);
        input.user_sgprs = 2;
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 3, ..Default::default() });
        let prog = crate::decode::decode_program_general(&code).unwrap();
        let reflected = reflect(&prog, &input, &Default::default()).unwrap();
        let regular = reflected.site(0x24).samp.unwrap();
        let dref = reflected.site(0x2c).samp.unwrap();
        assert_ne!(regular, dref);
        assert_eq!(reflected.site(0x34).samp, Some(regular));
        let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
        HANDLER.prepare(&mut cx, &prog).unwrap();
        assert_eq!(cx.descriptors, reflected.descriptors());
        assert_eq!(cx.descriptors[regular].kind, DescKind::Sampler { static_words: Some([word0, 0, 0, 0]) });
        assert_eq!(cx.descriptors[dref].kind, cx.descriptors[regular].kind);
        assert_eq!(cx.descriptors[regular].detail, BindingDetail::Single);
        assert_eq!(cx.descriptors[dref].detail, BindingDetail::ComparisonSampler);
    }
}

#[test]
fn fixed_global_sampler_splits_regular_and_dref_at_one_offset() {
    use crate::api::{ComputeIn, StageInput, StageKey, WaveModel};
    let code: Vec<_> = [
        0xf408_0100, 0xfa00_0000, // s_load_dwordx4 s[4:7], s[0:1], 0
        0xf40c_0201, 0xfa00_0000, // s_load_dwordx8 s[8:15], s[2:3], 0
        0xf40c_0601, 0xfa00_0020, // s_load_dwordx8 s[24:31], s[2:3], 0x20
        0xf428_0402, 0xfa00_0420, // s_buffer_load_dwordx4 s[16:19], s[4:7], 0x420
        0xf09c_0108, 0x0082_0400, // image_sample_lz, T# s8
        0xf0bc_0108, 0x0086_0500, // image_sample_c_lz, T# s24
        0xf09c_0108, 0x0082_0600, // second ordinary use
        0xbf81_0000,
    ].into_iter().flat_map(u32::to_le_bytes).collect();
    let mut input = StageInput::new(StageKey { family: 5, ordinal: 1 }, Stage::Compute, &code);
    input.user_sgprs = 4;
    input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 3, ..Default::default() });
    let prog = crate::decode::decode_program_general(&code).unwrap();
    let reflected = reflect(&prog, &input, &Default::default()).unwrap();
    let regular = reflected.site(0x20).samp.unwrap();
    let dref = reflected.site(0x28).samp.unwrap();
    assert_ne!(regular, dref);
    assert_eq!(reflected.site(0x30).samp, Some(regular));
    let mut cx = Ctx::new(Builder::new(), &input, &prog, WaveModel::Subgroup);
    HANDLER.prepare(&mut cx, &prog).unwrap();
    assert_eq!(cx.descriptors, reflected.descriptors());
    for (binding, detail) in [(regular, BindingDetail::Single), (dref, BindingDetail::ComparisonSampler)] {
        let desc = &cx.descriptors[binding];
        assert_eq!(desc.kind, DescKind::Sampler { static_words: None });
        assert_eq!(desc.source.key(), "USER[0]{0x0}+0x420");
        assert_eq!(desc.detail, detail);
    }
}

const KEY: &str = "memory";

struct State {
    reflection: Reflection,
    buffers: Vec<Option<u32>>,
    strides: Vec<Option<u32>>,
    tables: BTreeMap<usize, Table>,
    index_vars: BTreeMap<u32, (IndexLoad, u32)>,
    image_counts: BTreeMap<usize, u32>,
    /// Sampler-array binding -> its live-count SSBO variable.
    sampler_counts: BTreeMap<usize, u32>,
    images: Vec<Option<ImgVar>>,
    samplers: Vec<Option<u32>>,
    texels: Vec<Option<TexVar>>,
    addtid: AddTid,
}

/// How the DS instructions of a non-compute stage are lowered (`ds_{read,write}_addtid_b32` spill slots).
enum AddTid {
    /// Compute LDS, or no DS instruction: the generic LDS rules apply.
    Generic,
    /// Every DS instruction of the program is an addtid access with a constant M0: lane-private slots.
    Private,
    /// A non-compute stage that cannot be proven lane-private: the exact reason.
    Refused(String),
}

/// Lane-private proof for the `ds_*_addtid_b32` accesses of a non-compute stage (r38-e3).
///
/// A graphics stage has no workgroup LDS in Vulkan. The accesses are exact as per-invocation memory when
/// (1) every DS instruction of the program is `ds_{read,write}_addtid_b32` (no other form can observe another
/// lane's slot), (2) M0 is a compile-time constant at every one (reaching-definition dataflow in `reflect`), and
/// (3) all byte bases `(M0 & 0xffff) + offset` are dword aligned and congruent modulo 256 (64 lanes * 4 bytes), so
/// that distinct bases never overlap across lanes (lane `i` of base A equals lane `j` of base B only if
/// `A - B = 4 (j - i)`, which needs `|A - B| < 256` unless the bases are equal). The slot of a base is then
/// `base >> 8` and the lane's slot is private. Limit: the hardware drops accesses past the wave's LDS allocation
/// (not in the stage header here); the shader's own spill layout is assumed in range.
/// log2 of one lane-private addtid slot in bytes (wave lanes * 4).
pub(crate) fn addtid_slot_shift(wave32: bool) -> u32 {
    if wave32 { 7 } else { 8 }
}

fn plan_addtid(cx: &Ctx<'_>, prog: &Program, refl: &Reflection) -> (AddTid, u32) {
    let mut bases = vec![];
    for i in prog.ins.iter().filter(|i| i.enc == Enc::DS) {
        let Ok(MemInst::Ds(d)) = MemInst::decode(MemEnc::Ds, &i.w[..usize::from(i.nw)]) else {
            return (AddTid::Refused(format!("DS instruction at {:#x} does not decode", i.pc)), 0);
        };
        if d.gds || d.src2 || !matches!(d.kind, DsKind::AddTid { .. }) {
            return (AddTid::Refused(format!("stage has a general LDS access ({:?}) at {:#x}; only lane-private addtid slots are lowered outside compute", d.kind, i.pc)), 0);
        }
        let Some(Some(m0)) = refl.ds_m0.get(&i.pc) else {
            return (AddTid::Refused(format!("ds_*_addtid at {:#x}: M0 is not a proven constant", i.pc)), 0);
        };
        let base = (m0 & 0xffff) + ((d.offset1 << 8) | d.offset0);
        if base % 4 != 0 {
            return (AddTid::Refused(format!("ds_*_addtid at {:#x}: base {base:#x} is not dword aligned", i.pc)), 0);
        }
        bases.push(base);
    }
    // One slot spans the wave's lanes * 4 bytes: 256 for Wave64, 128 for Wave32 (tiled_lighting PS).
    let shift = addtid_slot_shift(cx.wave32);
    let span = 1u32 << shift;
    let Some(&first) = bases.first() else { return (AddTid::Generic, 0) };
    if bases.iter().any(|b| b % span != first % span) {
        return (AddTid::Refused(format!("ds_*_addtid bases are not congruent modulo {span}: lanes of different slots could alias")), 0);
    }
    let slots = bases.iter().map(|b| b >> shift).max().unwrap_or(0) + 1;
    if slots > 4096 {
        return (AddTid::Refused(format!("ds_*_addtid needs {slots} lane slots")), 0);
    }
    (AddTid::Private, slots)
}

/// A declared typed texel-buffer binding (set 0): `samplerBuffer` (read-only) or formatless `imageBuffer`.
/// Typed-view contract: the engine binds a `VkBufferView` whose format decides the channel layout and whose
/// numeric class is `comp`; the V# format/dst_sel words of the console are never read by the lowering.
#[derive(Clone, Copy)]
struct TexVar {
    var: u32,
    ty: u32,
    comp: Comp,
    storage: bool,
    /// r43 j2: widest `buffer_store_format_*` channel count through this binding (see
    /// [`BindingDetail::TexelStoreChannels`]); `None` = the shader never stores through it.
    store_channels: Option<u8>,
}

/// A declared image binding (set 0). The native view numeric class must match `comp`.
/// Storage views are formatless by default; an explicit engine format proof also
/// supplies the physical component mask used by masked-store preservation.
#[derive(Clone, Copy)]
struct ImgVar {
    var: u32,
    /// `OpTypeImage` id.
    ty: u32,
    comp: Comp,
    /// Dimension and arrayness of the *descriptor* (a cube storage binding is declared as a 2D array).
    dim: ApiDim,
    arrayed: bool,
    ms: bool,
    storage: bool,
    /// Declared `R32ui` for `image_atomic_*` ([`BindingDetail::AtomicImageR32Uint`]).
    atomic: bool,
    /// Physical native channels; unknown/formatless views conservatively retain RGBA.
    physical_mask: u8,
    cube_faces: bool,
}

fn spv_dim(d: ApiDim) -> u32 {
    match d {
        ApiDim::D1 => 0,
        ApiDim::D2 => 1,
        ApiDim::D3 => 2,
        ApiDim::Cube => 3,
    }
}

fn comp_ty(b: &Builder, c: Comp) -> u32 {
    match c {
        Comp::Float => b.t_f32,
        Comp::Uint => b.t_u32,
        Comp::Sint => b.t_i32,
    }
}

/// u32 bit pattern -> the binding's component class.
fn to_comp(b: &mut Builder, c: Comp, x: u32) -> u32 {
    match c {
        Comp::Float => b.tf(x),
        Comp::Uint => x,
        Comp::Sint => {
            let t = b.t_i32;
            b.bitcast(t, x)
        }
    }
}

/// Component of the binding's class -> u32 bit pattern.
fn from_comp(b: &mut Builder, c: Comp, x: u32) -> u32 {
    match c {
        Comp::Float => b.tu(x),
        Comp::Uint => x,
        Comp::Sint => {
            let t = b.t_u32;
            b.bitcast(t, x)
        }
    }
}

fn encoding(i: &Inst) -> Option<MemEnc> {
    Some(match i.enc {
        Enc::SMEM => MemEnc::Smem,
        Enc::MUBUF => MemEnc::Mubuf,
        Enc::MTBUF => MemEnc::Mtbuf,
        Enc::MIMG => MemEnc::Mimg,
        Enc::DS => MemEnc::Ds,
        Enc::FLAT => MemEnc::Flat,
        _ => return None,
    })
}

impl InstLower for Memory {
    fn name(&self) -> &'static str {
        KEY
    }

    fn claims(&self, i: &Inst) -> bool {
        encoding(i).is_some()
    }

    fn prepare(&self, cx: &mut Ctx<'_>, prog: &Program) -> Result<()> {
        if cx.reflection_options.mesh_tasks_export.is_none()
            && cx.reflection_options.base_cube_gradients.is_empty() && !prog.ins.iter().any(|i| self.claims(i)) {
            return Ok(());
        }
        let reflection = reflect(prog, cx.input, &cx.reflection_options)?;
        // r49 integration (p1 single-trip waterfall x p4 descriptor class): an implicit-LOD sample through an
        // invocation-varying T# index (the NonUniformResourceIndex waterfall `v_readfirstlane` / `s_buffer_load_dwordx8`
        // / `image_sample` / `s_andn2 exec` loop). Lowered as NonUniform indexing (`bindless::select_image`): an
        // invocation whose index is not a live entry (inactive in the title: another arm, a disabled EXEC bit or a
        // helper) selects the valid fallback element 0 and its predicated result is never written. Exact only where
        // the linear code samples in every quad invocation with the title's address VGPRs, so the native derivative is
        // the quad's, as on the console texture unit, and each invocation uses its own descriptor as the title lane
        // does in its own iteration: the site must lie in a proven single-trip waterfall body (the planner refuses
        // derivative samples there whose address VGPRs the body writes; `exec::plan::linear_derivatives`).
        let lane_cfg = crate::cfg::build(prog).ok();
        for (&pc, index_load) in reflection.image_indices.iter() {
            let Some(idx) = prog.index_of(pc) else { continue };
            let i = &prog.ins[idx];
            let Ok(MemInst::Image(img)) = MemInst::decode(MemEnc::Mimg, &i.w[..usize::from(i.nw)]) else { continue };
            let ImageKind::Sample(m) = img.kind else { continue };
            if m.lz || m.lod || m.deriv != super::model::Deriv::None {
                continue;
            }
            // A proved arm sample is emitted as ExplicitLod Grad below.
            // Its derivatives are captured before divergence, independently of
            // the selected descriptor. arm_grad::take fails on a missing capture.
            if cx.input.stage == Stage::Pixel && cx.exec_plan().is_some_and(|p| p.arm_grads.contains_key(&idx)) {
                continue;
            }
            // r53-g5: a T# index that is a scalar-only value (user SGPRs, constants, SALU/SMEM results) is the same in every lane,
            // so every lane of every quad samples one descriptor and the native derivative is exact without a waterfall.
            if let (Some(cfg), Some(load_idx)) = (lane_cfg.as_ref(), prog.index_of(index_load.pc)) {
                if crate::lane_uniform::sgpr_lane_uniform_at(prog, cfg, cx.input, load_idx, index_load.sgpr) {
                    continue;
                }
            }
            let once = cx.exec_plan().is_some_and(|p| p.waterfall_once.iter().any(|(&h, &b)| h <= idx && idx <= b));
            ensure!(
                cx.input.stage == Stage::Pixel && once,
                "{pc:#x}: implicit-LOD {} through a runtime-indexed T# outside a proven single-trip waterfall body (no exact quad-consistent derivative for a non-uniform descriptor)",
                i.name
            );
        }
        let compute_lds = cx.input.stage == Stage::Compute;
        let (addtid, slots) = if compute_lds { (AddTid::Generic, 0) } else { plan_addtid(cx, prog, &reflection) };
        if matches!(addtid, AddTid::Private) {
            cx.lds_make_private();
            cx.lds_reserve(slots);
        }
        let nb = reflection.bindings.len();
        let mut buffers = vec![None; nb];
        let mut strides = vec![None; nb];
        let mut images = vec![None; nb];
        let mut samplers = vec![None; nb];
        let mut texels: Vec<Option<TexVar>> = vec![None; nb];
        // Bindings updated by `image_atomic_*`: declared with an explicit R32ui format.
        let mut atomic_images = std::collections::BTreeSet::new();
        // OpImageWrite writes the whole native texel. The view may have no more
        // channels than the narrowest store, including the packed D16 forms.
        let mut texel_stores: BTreeMap<usize, u8> = BTreeMap::new();
        for i in prog.ins.iter().filter(|i| i.enc == Enc::MUBUF) {
            if let Ok(MemInst::Buffer(Buffer { kind: BufferKind::Store, data: BufferData::Format { comps, .. }, .. })) =
                MemInst::decode(MemEnc::Mubuf, &i.w[..usize::from(i.nw)])
            {
                if let Some(res) = reflection.site(i.pc).res {
                    texel_stores.entry(res).and_modify(|n| *n = (*n).min(comps)).or_insert(comps);
                }
            }
        }
        for i in prog.ins.iter().filter(|i| i.enc == Enc::MIMG) {
            if let Ok(MemInst::Image(img)) = MemInst::decode(MemEnc::Mimg, &i.w[..usize::from(i.nw)]) {
                if matches!(img.kind, ImageKind::Atomic(_)) {
                    atomic_images.extend(reflection.site(i.pc).res);
                }
            }
        }
        let mut arrays = BTreeMap::new();
        let mut image_counts = BTreeMap::new();
        let mut sampler_counts = BTreeMap::new();
        let mut index_vars = BTreeMap::new();
        for &load in reflection.buffer_indices.values().chain(reflection.image_indices.values()).chain(reflection.sampler_indices.values()) {
            index_vars.entry(load.pc).or_insert_with(|| {
                let var = cx.b.func_var(cx.b.t_u32, None);
                (load, var)
            });
        }
        // Reflection binding `n` must be descriptor binding `n`: bindings that are not declared here must not
        // precede declared ones.
        let mut declared: Vec<Option<u32>> = vec![None; nb];
        for (n, binding) in reflection.bindings.iter().enumerate() {
            let desc = binding.origin.to_path();
            if binding.kind == DescKind::StorageBuffer && bindless::table_path(&desc) {
                let array = Array::declare(cx, desc, binding.writable);
                declared[n] = Some(array.binding);
                arrays.insert(n, array);
                continue;
            }
            ensure!(
                !desc.dynamic
                    || (bindless::image_table_path(&desc) && matches!(binding.kind, DescKind::SampledImage { .. } | DescKind::StorageImage { .. }))
                    || (bindless::sampler_table_path(&desc) && matches!(binding.kind, DescKind::Sampler { .. }))
                    || (bindless::table_path(&desc) && matches!(binding.kind, DescKind::TexelBuffer { storage: false, .. })),
                "binding {n} has no native array declaration");
            match &binding.kind {
                DescKind::StorageBuffer => {
                    let (slot, var) = cx.descriptor(binding.kind.clone(), desc, binding.writable, |b| {
                        let arr = b.runtime_array(b.t_u32, 4);
                        let block = b.struct_ty(&[arr]);
                        b.decorate(block, deco::BLOCK, &[]);
                        b.member_decorate(block, 0, deco::OFFSET, &[0]);
                        b.global_var(sc::STORAGE_BUFFER, block)
                    });
                    if !binding.writable {
                        cx.b.decorate(var, deco::NON_WRITABLE, &[]);
                    }
                    buffers[n] = Some(var);
                    declared[n] = Some(slot);
                    if binding.needs_stride {
                        strides[n] = Some(cx.push_field(&format!("buffer_stride_{slot}"), 1));
                    }
                }
                DescKind::SampledImage { dim, arrayed, ms, comp } => {
                    let ct = comp_ty(&cx.b, *comp);
                    // glslang convention: Depth = 1 for images sampled with depth compare
                    let ty = cx.b.image(ct, spv_dim(*dim), u32::from(binding.compare), *arrayed, *ms, 1, 0);
                    if *dim == ApiDim::D1 {
                        cx.b.capability(cap::SAMPLED_1D);
                    }
                    cx.b.capability(cap::IMAGE_QUERY);
                    let (slot, var) = if desc.dynamic {
                        let (slot, var) = bindless::declare_images(cx, binding.kind.clone(), desc, ty, false, None)?;
                        image_counts.insert(n, slot);
                        (slot, var)
                    } else {
                        cx.descriptor(binding.kind.clone(), desc, false, |b| b.global_var(sc::UNIFORM_CONSTANT, ty))
                    };
                    images[n] = Some(ImgVar { var, ty, comp: *comp, dim: *dim, arrayed: *arrayed, ms: *ms, storage: false, atomic: false, physical_mask: 0xf,
                        cube_faces: cx.reflection_options.cube_face_arrays.contains(&binding.origin.key()) });
                    declared[n] = Some(slot);
                }
                DescKind::StorageImage { dim, arrayed, comp } => {
                    let ct = comp_ty(&cx.b, *comp);
                    // Storage access to a cube goes through a 2D-array view (face / slice = array layer).
                    let (sd, sa) = if *dim == ApiDim::Cube { (ApiDim::D2, true) } else { (*dim, *arrayed) };
                    let atomic = atomic_images.contains(&n);
                    let format = match binding.storage_format {
                        Some(format) => {
                            // Reflection checked component class, atomic and view-shape contracts.
                            if format.extended_formats() {
                                cx.b.capability(49); // StorageImageExtendedFormats
                            }
                            format.spirv_format()
                        }
                        None if atomic => 33, // R32ui (SPIR-V Image Format)
                        None => {
                            cx.b.capability(cap::STORAGE_IMAGE_READ_WITHOUT_FORMAT);
                            cx.b.capability(cap::STORAGE_IMAGE_WRITE_WITHOUT_FORMAT);
                            0
                        }
                    };
                    let physical_mask = binding.storage_format.map_or(0xf, |f| f.physical_component_mask());
                    let ty = cx.b.image(ct, spv_dim(sd), 0, sa, false, 2, format);
                    if sd == ApiDim::D1 {
                        cx.b.capability(cap::IMAGE_1D);
                    }
                    cx.b.capability(cap::IMAGE_QUERY);
                    let (slot, var) = if desc.dynamic {
                        // AtomicImageR32Uint is a single-view contract. Never infer a
                        // runtime array format from the fallback atomic declaration.
                        ensure!(!atomic, "runtime storage array cannot use the atomic single-view contract");
                        let (slot, var) = bindless::declare_images(
                            cx, binding.kind.clone(), desc, ty, binding.writable, binding.storage_format,
                        )?;
                        image_counts.insert(n, slot);
                        (slot, var)
                    } else {
                        cx.descriptor(binding.kind.clone(), desc, binding.writable, |b| b.global_var(sc::UNIFORM_CONSTANT, ty))
                    };
                    if atomic {
                        cx.descriptors[slot as usize].detail = BindingDetail::AtomicImageR32Uint;
                    }
                    if cx.b.has_capability(crate::interlock::PIXEL_CAP) {
                        // GLSL450 memory model: interlock ordering must also make UAV writes visible.
                        cx.b.decorate(var, 23, &[]); // Coherent
                    }
                    images[n] = Some(ImgVar { var, ty, comp: *comp, dim: *dim, arrayed: *arrayed, ms: false, storage: true, atomic, physical_mask, cube_faces: false });
                    declared[n] = Some(slot);
                }
                DescKind::Sampler { .. } => {
                    let (slot, var) = if desc.dynamic {
                        let (slot, var) = bindless::declare_samplers(cx, binding.kind.clone(), desc);
                        sampler_counts.insert(n, slot);
                        (slot, var)
                    } else {
                        let detail = if binding.is_comparison_sampler() {
                            BindingDetail::ComparisonSampler
                        } else {
                            BindingDetail::Single
                        };
                        cx.descriptor_with_detail(binding.kind.clone(), desc, false, detail, |b| {
                            let t = b.sampler();
                            b.global_var(sc::UNIFORM_CONSTANT, t)
                        })
                    };
                    samplers[n] = Some(var);
                    declared[n] = Some(slot);
                }
                DescKind::TexelBuffer { storage, comp } => {
                    // Buffer dim = 5. Sampled = 1 (uniform texel buffer, OpImageFetch) or 2 (storage texel buffer).
                    let ct = comp_ty(&cx.b, *comp);
                    let ty = cx.b.image(ct, 5, 0, false, false, if *storage { 2 } else { 1 }, 0);
                    cx.b.capability(cap::IMAGE_QUERY);
                    if *storage {
                        cx.b.capability(cap::IMAGE_BUFFER);
                        cx.b.capability(cap::STORAGE_IMAGE_READ_WITHOUT_FORMAT);
                        cx.b.capability(cap::STORAGE_IMAGE_WRITE_WITHOUT_FORMAT);
                    } else {
                        cx.b.capability(cap::SAMPLED_BUFFER);
                    }
                    let (slot, var) = if desc.dynamic {
                        let (slot, var) = bindless::declare_images(cx, binding.kind.clone(), desc, ty, false, None)?;
                        image_counts.insert(n, slot);
                        (slot, var)
                    } else {
                        cx.descriptor(binding.kind.clone(), desc, binding.writable, |b| b.global_var(sc::UNIFORM_CONSTANT, ty))
                    };
                    if *storage && !binding.writable {
                        cx.b.decorate(var, deco::NON_WRITABLE, &[]);
                    }
                    let store_channels = texel_stores.get(&n).copied();
                    if let Some(c) = store_channels.filter(|&c| c < 4) {
                        cx.descriptors[slot as usize].detail = BindingDetail::TexelStoreChannels { channels: c };
                    }
                    texels[n] = Some(TexVar { var, ty, comp: *comp, storage: *storage, store_channels });
                    declared[n] = Some(slot);
                    if binding.needs_stride {
                        strides[n] = Some(cx.push_field(&format!("buffer_stride_{slot}"), 1));
                    }
                }
                // Uniform buffers need a native view contract (not lowered; reflection only picks them under
                // `prefer_uniform`).
                DescKind::UniformBuffer => {}
            }
        }
        for (n, d) in declared.iter().enumerate() {
            if let Some(slot) = d {
                ensure!(
                    *slot == n as u32,
                    "descriptor binding {slot} would not match reflection binding {n} (an undeclared typed/uniform binding precedes it)"
                );
            }
        }
        let mut tables = BTreeMap::new();
        // Metadata follows all resource bindings, in reflection order for both array classes.
        for n in 0..nb {
            if let Some(array) = arrays.remove(&n) {
                tables.insert(n, array.with_strides(cx));
            }
            if let Some(slot_or_var) = image_counts.get_mut(&n) {
                *slot_or_var = bindless::declare_image_count(cx, *slot_or_var);
            }
            if let Some(slot_or_var) = sampler_counts.get_mut(&n) {
                *slot_or_var = bindless::declare_sampler_count(cx, *slot_or_var);
            }
        }
        cx.scratch.insert(
            KEY,
            Box::new(Rc::new(State {
                reflection,
                buffers,
                strides,
                tables,
                index_vars,
                image_counts,
                sampler_counts,
                images,
                samplers,
                texels,
                addtid,
            })),
        );
        Ok(())
    }

    fn lower(&self, cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
        // s_getpc_b64-relative constant-table load (r34-a1): no descriptor, a SPIR-V constant array
        if let Some(r) = crate::pcrel::try_lower_site(cx, idx, i) {
            return r;
        }
        let mut lower = || -> Result<()> {
            // The context's instruction index is set by the driver prior to calling a handler.
            let enc = encoding(i).context("not a memory instruction")?;
            let inst = MemInst::decode(enc, &i.w[..usize::from(i.nw)])?;
            let state = cx
                .scratch
                .get(KEY)
                .and_then(|v| v.downcast_ref::<Rc<State>>())
                .context("missing memory reflection")?
                .clone();
            if let MemInst::Ds(ds) = &inst {
                match &state.addtid {
                    AddTid::Private => {}
                    AddTid::Refused(why) => bail!("{why}"),
                    AddTid::Generic => {
                        ensure!(
                            cx.input.stage == Stage::Compute
                                && cx.input.compute.as_ref().is_some_and(|c| c.lds_dwords != 0),
                            "LDS requires a compute stage with a declared workgroup allocation"
                        );
                        match ds.kind {
                            DsKind::Atomic { op, .. } => {
                                ensure!(lds_atomic(op).is_some(), "LDS atomic {op:?} is not lowered")
                            }
                            DsKind::CmpSt { float: true, .. } => {
                                bail!("floating-point LDS compare/store is not lowered")
                            }
                            _ => {}
                        }
                    }
                }
            }
            if let Some(&(load, var)) = state.index_vars.get(&i.pc) {
                load.snapshot(cx, var);
            }
            let mut texel_index = None;
            let selected = if let Some(load) = state.reflection.buffer_indices.get(&i.pc) {
                let res = state.reflection.site(i.pc).res.context("missing reflected array binding")?;
                let index_var = state.index_vars[&load.pc].1;
                if let Some(table) = state.tables.get(&res) {
                    Some((res, table.resolve(cx, index_var)))
                } else if state.texels[res].is_some() && state.image_counts.contains_key(&res) {
                    texel_index = Some(index_var);
                    None
                } else {
                    bail!("missing native array declaration");
                }
            } else {
                None
            };
            let image_index = state.reflection.image_indices.get(&i.pc).map(|load| state.index_vars[&load.pc].1);
            let sampler_index = state.reflection.sampler_indices.get(&i.pc).map(|load| state.index_vars[&load.pc].1);
            let cube_face_proven = match &inst {
                // Reflection verified the exact D2 gradient opcode and T# bank.
                MemInst::Image(im) if im.dim == super::model::ImageDim::D2 =>
                    cx.reflection_options.base_cube_gradients.contains(&i.pc),
                MemInst::Image(im) if im.dim == super::model::ImageDim::Cube && im.is_sampling() => {
                    im.addr_layout().is_ok_and(|l| l.iter().position(|c| *c == AddrComp::Coord(2)).is_some_and(|k| {
                        cube::single_cube_face(cx.prog, idx, im.addr_vgpr(k))
                    }))
                }
                _ => false,
            };
            Lowerer {
                refl: &state.reflection,
            }
            .lower(&mut Emitter { cx, state: &state, selected, image_index, texel_index, sampler_index, cube_face_proven }, i.pc, &inst)
        };
        lower().map_err(|why| cx.unsupported(idx, format!("{why:#}")))
    }
}

struct Emitter<'a, 'b> {
    cx: &'a mut Ctx<'b>,
    state: &'a State,
    selected: Option<(usize, Selected)>,
    image_index: Option<u32>,
    texel_index: Option<u32>,
    sampler_index: Option<u32>,
    /// Explicit face selector proof, or a verified D2 base-face instruction PC.
    cube_face_proven: bool,
}

impl Emitter<'_, '_> {
    fn selected(&self, res: usize) -> Option<&Selected> {
        self.selected.as_ref().filter(|(binding, _)| *binding == res).map(|(_, selected)| selected)
    }

    fn buffer(&self, res: usize) -> Result<u32> {
        self.state
            .buffers
            .get(res)
            .copied()
            .flatten()
            .with_context(|| {
                format!("binding {res} needs an unsupported dynamic or typed resource: {:?}", self.state.reflection.bindings.get(res).map(|d| (&d.kind, d.origin.to_path())))
            })
    }

    fn ptr(b: &mut crate::builder::Builder, storage: u32, var: u32, word: u32) -> u32 {
        let ty = b.t_u32;
        if storage == sc::WORKGROUP || storage == sc::PRIVATE {
            b.ptr_to(storage, ty, var, &[word])
        } else {
            let zero = b.ku(0);
            b.ptr_to(storage, ty, var, &[zero, word])
        }
    }

    /// The access chain and load are both inside the guard (including for empty buffers).
    fn load(&mut self, storage: u32, var: u32, word: u32, bound: u32, selected: bool) -> u32 {
        let pred = self.cmp(Cmp::Ult, word, bound);
        let zero = self.cx.b.ku(0);
        let ty = self.cx.b.t_u32;
        let tmp = self.cx.b.func_var(ty, None);
        self.cx.b.store(tmp, zero);
        let _: Result<()> = self.cx.b.guarded(pred, |b| {
            let ptr = Self::ptr(b, storage, var, word);
            bindless::decorate_pointer(b, ptr, selected);
            let val = b.load(ty, ptr);
            b.store(tmp, val);
            Ok(())
        });
        self.cx.b.load(ty, tmp)
    }

    fn store(&mut self, storage: u32, var: u32, word: u32, val: u32, pred: u32, selected: bool) {
        let _: Result<()> = self.cx.b.guarded(pred, |b| {
            let ptr = Self::ptr(b, storage, var, word);
            bindless::decorate_pointer(b, ptr, selected);
            b.store(ptr, val);
            Ok(())
        });
    }

    fn atomic(
        &mut self,
        storage: u32,
        var: u32,
        opcode: u16,
        word: u32,
        val: u32,
        aux: Option<u32>,
        pred: u32,
    ) -> u32 {
        let b = &mut self.cx.b;
        let ty = b.t_u32;
        let scope = b.ku(if storage == sc::WORKGROUP { 2 } else { 1 });
        let relaxed = b.ku(0);
        let tmp = b.func_var(ty, None);
        b.store(tmp, relaxed);
        let _: Result<()> = b.guarded(pred, |b| {
            let ptr = Self::ptr(b, storage, var, word);
            let old = if let Some(cmp) = aux {
                b.emit(opcode, ty, &[ptr, scope, relaxed, relaxed, val, cmp])
            } else {
                b.emit(opcode, ty, &[ptr, scope, relaxed, val])
            };
            b.store(tmp, old);
            Ok(())
        });
        b.load(ty, tmp)
    }

    fn lds_class(&self) -> u32 {
        if self.cx.lds_is_private() { sc::PRIVATE } else { sc::WORKGROUP }
    }
    fn lds_bound(&mut self) -> u32 {
        self.cx.lds();
        self.cx.b.ku(self.cx.lds_dwords())
    }
}

fn buffer_atomic(op: AtomicOp) -> Option<u16> {
    Some(match op {
        AtomicOp::Swap => op::ATOMIC_EXCHANGE,
        AtomicOp::CmpSwap => op::ATOMIC_COMPARE_EXCHANGE,
        AtomicOp::Add => op::ATOMIC_I_ADD,
        AtomicOp::Sub => op::ATOMIC_I_SUB,
        AtomicOp::SMin => op::ATOMIC_S_MIN,
        AtomicOp::UMin => op::ATOMIC_U_MIN,
        AtomicOp::SMax => op::ATOMIC_S_MAX,
        AtomicOp::UMax => op::ATOMIC_U_MAX,
        AtomicOp::And => op::ATOMIC_AND,
        AtomicOp::Or => op::ATOMIC_OR,
        AtomicOp::Xor => op::ATOMIC_XOR,
        _ => return None,
    })
}

fn lds_atomic(op: DsAtomic) -> Option<u16> {
    buffer_atomic(match op {
        DsAtomic::WrXchg => AtomicOp::Swap,
        DsAtomic::Add => AtomicOp::Add,
        DsAtomic::Sub => AtomicOp::Sub,
        DsAtomic::IMin => AtomicOp::SMin,
        DsAtomic::UMin => AtomicOp::UMin,
        DsAtomic::IMax => AtomicOp::SMax,
        DsAtomic::UMax => AtomicOp::UMax,
        DsAtomic::And => AtomicOp::And,
        DsAtomic::Or => AtomicOp::Or,
        DsAtomic::Xor => AtomicOp::Xor,
        _ => return None,
    })
}

impl Emit for Emitter<'_, '_> {
    type V = u32;

    fn ku(&mut self, x: u32) -> u32 {
        self.cx.b.ku(x)
    }
    fn bin(&mut self, op: BinOp, a: u32, b: u32) -> u32 {
        let cx = &mut self.cx.b;
        let opcode = match op {
            BinOp::Add => op::I_ADD,
            BinOp::Sub => op::I_SUB,
            BinOp::Mul => op::I_MUL,
            BinOp::And => op::BITWISE_AND,
            BinOp::Or => op::BITWISE_OR,
            BinOp::Xor => op::BITWISE_XOR,
            BinOp::Shl => return cx.shl(a, b),
            BinOp::Shr => return cx.shr(a, b),
            BinOp::Sar => return cx.sar(a, b),
            BinOp::UMin => return cx.ext_glsl(38, cx.t_u32, &[a, b]),
            BinOp::SMin => return cx.ext_glsl(39, cx.t_u32, &[a, b]),
            BinOp::UMax => return cx.ext_glsl(41, cx.t_u32, &[a, b]),
            BinOp::SMax => return cx.ext_glsl(42, cx.t_u32, &[a, b]),
            BinOp::UDiv => op::U_DIV,
        };
        cx.bin(opcode, a, b)
    }
    fn cmp(&mut self, op: Cmp, a: u32, b: u32) -> u32 {
        let opcode = match op {
            Cmp::Ult => op::U_LESS_THAN,
            Cmp::Uge => op::U_GREATER_THAN_EQUAL,
            Cmp::Eq => op::I_EQUAL,
            Cmp::Ne => op::I_NOT_EQUAL,
        };
        self.cx.b.ucmp(opcode, a, b)
    }
    fn and_bool(&mut self, a: u32, b: u32) -> u32 {
        self.cx.b.emit(op::LOGICAL_AND, self.cx.b.t_bool, &[a, b])
    }
    fn sel(&mut self, c: u32, a: u32, b: u32) -> u32 {
        self.cx.b.emit(op::SELECT, self.cx.b.t_u32, &[c, a, b])
    }
    fn fop(&mut self, op: FOp, a: u32, b: Option<u32>) -> u32 {
        let cx = &mut self.cx.b;
        match op {
            FOp::UToF => cx.u2f(a),
            FOp::SToF => cx.i2f(a),
            FOp::FToU => cx.f2u(a),
            FOp::FToS => cx.f2i(a),
            FOp::Div => cx.fbin(op::F_DIV, a, b.expect("binary FOp")),
            FOp::Mul => cx.fmul(a, b.expect("binary FOp")),
            FOp::Min => cx.fmin(a, b.expect("binary FOp")),
            FOp::Max => cx.fmax(a, b.expect("binary FOp")),
            FOp::RoundEven => cx.glsl1(crate::builder::glsl::ROUND_EVEN, a),
            FOp::F16ToF32 => sem::f16_to_f32(cx, a),
            FOp::F32ToF16 => sem::f32_to_f16_rne(cx, a),
        }
    }
    fn lane_active(&mut self) -> u32 {
        self.cx.lane_active()
    }
    fn lane_id(&mut self) -> u32 {
        self.cx.lane_id()
    }
    fn vgpr(&mut self, r: u32) -> u32 {
        self.cx.v(r)
    }
    fn set_vgpr(&mut self, r: u32, v: u32) {
        self.cx.set_v(r, v);
    }
    fn sgpr_raw(&mut self, raw: u32) -> Result<u32> {
        Ok(self.cx.src(src9(raw, None)?))
    }
    fn set_sgpr(&mut self, r: u32, v: u32) {
        self.cx.set_s(r, v);
    }
    fn buf_words(&mut self, res: usize) -> Result<u32> {
        if let Some(selected) = self.selected(res) {
            return Ok(selected.words);
        }
        let var = self.buffer(res)?;
        Ok(self.cx.b.emit(op::ARRAY_LENGTH, self.cx.b.t_u32, &[var, 0]))
    }
    fn buf_load(&mut self, res: usize, word: u32) -> Result<u32> {
        if let Some(selected) = self.selected(res) {
            return Ok(self.load(sc::STORAGE_BUFFER, selected.block, word, selected.words, true));
        }
        let var = self.buffer(res)?;
        let bound = self.buf_words(res)?;
        Ok(self.load(sc::STORAGE_BUFFER, var, word, bound, false))
    }
    fn buf_store(&mut self, res: usize, word: u32, val: u32, pred: u32) -> Result<()> {
        if let Some(selected) = self.selected(res) {
            let (block, words) = (selected.block, selected.words);
            let in_bounds = self.cmp(Cmp::Ult, word, words);
            let pred = self.and_bool(pred, in_bounds);
            self.store(sc::STORAGE_BUFFER, block, word, val, pred, true);
        } else {
            self.store(sc::STORAGE_BUFFER, self.buffer(res)?, word, val, pred, false);
        }
        Ok(())
    }
    fn buf_atomic(
        &mut self,
        res: usize,
        op: AtomicOp,
        word: u32,
        val: u32,
        aux: Option<u32>,
        pred: u32,
    ) -> Result<u32> {
        let opcode =
            buffer_atomic(op).with_context(|| format!("buffer atomic {op:?} is not lowered"))?;
        Ok(self.atomic(
            sc::STORAGE_BUFFER,
            self.buffer(res)?,
            opcode,
            word,
            val,
            aux,
            pred,
        ))
    }
    fn buf_stride(&mut self, res: usize) -> Result<u32> {
        if let Some(selected) = self.selected(res) {
            let strides = self.state.tables[&res].strides;
            return Ok(self.load(sc::STORAGE_BUFFER, strides, selected.stride_word, selected.stride_bound, false));
        }
        let at = self
            .state
            .strides
            .get(res)
            .copied()
            .flatten()
            .context("missing native buffer stride")?;
        Ok(self.cx.push_dword(at))
    }
    fn texel(&mut self, res: usize, elem: u32, store: Option<[u32; 4]>, pred: u32) -> Result<[u32; 4]> {
        let tex = self
            .state
            .texels
            .get(res)
            .copied()
            .flatten()
            .with_context(|| format!("binding {res} is not a declared typed texel-buffer descriptor"))?;
        let (tu, comp, ty, var, storage) = (self.cx.b.t_u32, tex.comp, tex.ty, tex.var, tex.storage);
        if let Some(vals) = store {
            // r43 j2: a c-channel typed store writes the element's first c channels. A formatless OpImageWrite
            // writes all four components, so the descriptor carries `TexelStoreChannels { c }`: the engine view
            // has at most c channels, which makes the whole-element write equal to the console store. Elements at
            // or past the view's element count are dropped (hardware range check).
            ensure!(storage && tex.store_channels.is_some(), "typed texel-buffer store through non-storage binding {res}");
            let im = self.cx.b.load(ty, var);
            let size = self.cx.b.emit(op::IMAGE_QUERY_SIZE, tu, &[im]);
            let lt = self.cmp(Cmp::Ult, elem, size);
            let go = self.and_bool(pred, lt);
            let ct = comp_ty(&self.cx.b, comp);
            let vt = self.cx.b.vec(ct, 4);
            let _: Result<()> = self.cx.b.guarded(go, |b| {
                let im = b.load(ty, var);
                let cs: Vec<u32> = vals.iter().map(|&v| to_comp(b, comp, v)).collect();
                let texel = b.emit(op::COMPOSITE_CONSTRUCT, vt, &cs);
                b.emit_void(op::IMAGE_WRITE, &[im, elem, texel]);
                Ok(())
            });
            return Ok(vals);
        }
        let (im, pred) = if let Some(index) = self.texel_index {
            let count = self.state.image_counts[&res];
            let (im, live) = bindless::select_image(&mut self.cx.b, var, ty, count, index);
            (im, self.and_bool(pred, live))
        } else {
            (self.cx.b.load(ty, var), pred)
        };
        // Hardware rule: an element at or past the view's element count reads 0.
        let size = self.cx.b.emit(op::IMAGE_QUERY_SIZE, tu, &[im]);
        let lt = self.cmp(Cmp::Ult, elem, size);
        let go = self.and_bool(pred, lt);
        let zero = self.cx.b.ku(0);
        let tmps: Vec<u32> = (0..4)
            .map(|_| {
                let v = self.cx.b.func_var(tu, None);
                self.cx.b.store(v, zero);
                v
            })
            .collect();
        let ct = comp_ty(&self.cx.b, comp);
        let vt = self.cx.b.vec(ct, 4);
        let _: Result<()> = self.cx.b.guarded(go, |b| {
            let texel = if storage { b.emit(op::IMAGE_READ, vt, &[im, elem]) } else { b.emit(op::IMAGE_FETCH, vt, &[im, elem]) };
            for c in 0..4u32 {
                let x = b.emit(op::COMPOSITE_EXTRACT, ct, &[texel, c]);
                let u = from_comp(b, comp, x);
                b.store(tmps[c as usize], u);
            }
            Ok(())
        });
        let mut out = [zero; 4];
        for c in 0..4 {
            out[c] = self.cx.b.load(tu, tmps[c]);
        }
        Ok(out)
    }
    fn addtid_private(&mut self) -> bool {
        matches!(self.state.addtid, AddTid::Private)
    }
    fn addtid_slot_shift(&mut self) -> u32 {
        addtid_slot_shift(self.cx.wave32)
    }
    fn lds_words(&mut self) -> u32 {
        self.lds_bound()
    }
    fn lds_load(&mut self, word: u32) -> u32 {
        let var = self.cx.lds();
        let bound = self.lds_bound();
        self.load(self.lds_class(), var, word, bound, false)
    }
    fn lds_store(&mut self, word: u32, val: u32, pred: u32) {
        let var = self.cx.lds();
        self.store(self.lds_class(), var, word, val, pred, false);
    }
    fn lds_rmw(&mut self, op: LdsRmw, word: u32, val: u32, aux: Option<u32>, pred: u32) -> u32 {
        let opcode = match op {
            LdsRmw::CmpSt => op::ATOMIC_COMPARE_EXCHANGE,
            LdsRmw::Op(op) => lds_atomic(op).expect("LDS operation checked before emission"),
        };
        let var = self.cx.lds();
        self.atomic(sc::WORKGROUP, var, opcode, word, val, aux, pred)
    }
    fn image(&mut self, req: &ImageReq<u32>) -> Result<Vec<u32>> {
        let img = self
            .state
            .images
            .get(req.image)
            .copied()
            .flatten()
            .with_context(|| format!("image binding {} is not a declared image descriptor", req.image))?;
        ensure!(!img.ms && !req.inst.dim.is_msaa(), "multisampled image access is not lowered");
        let (d, a, _) = req.inst.dim.spv();
        let same = matches!(
            (d, img.dim),
            (SpvDim::D1, ApiDim::D1) | (SpvDim::D2, ApiDim::D2) | (SpvDim::D3, ApiDim::D3) | (SpvDim::Cube, ApiDim::Cube)
        );
        let cube_face_array = d == SpvDim::Cube && img.dim == ApiDim::D2 && img.arrayed && img.cube_faces;
        let base_cube = self.cube_face_proven && req.inst.dim == super::model::ImageDim::D2
            && img.dim == ApiDim::Cube && !img.arrayed && !img.cube_faces && self.image_index.is_some();
        ensure!(base_cube || cube_face_array || (same && a == img.arrayed),
            "instruction dimension {:?} does not match the reflected descriptor", req.inst.dim);
        match req.inst.kind {
            ImageKind::Load { mip, pck: None } => self.img_load(req, &img, mip),
            ImageKind::ResInfo => resinfo::lower(self, req, &img),
            ImageKind::Store { mip, pck: false } => self.img_store(req, &img, mip),
            ImageKind::Atomic(aop) => self.img_atomic(req, &img, aop),
            ImageKind::Sample(m) => self.img_sample(req, &img, m),
            ImageKind::Gather4(m) => self.img_gather(req, &img, m),
            ImageKind::GetLod => self.img_get_lod(req, &img),
            other => bail!("image operation {other:?} is not lowered"),
        }
    }
}

// ------------------------------------------------------------------------------------------------ images

impl Emitter<'_, '_> {
    fn addr_of(req: &ImageReq<u32>, c: AddrComp) -> Result<u32> {
        req.addr
            .iter()
            .find(|(k, _)| *k == c)
            .map(|(_, v)| *v)
            .with_context(|| format!("image address component {c:?} missing"))
    }

    fn construct(&mut self, scalar_ty: u32, comps: &[u32]) -> u32 {
        if comps.len() == 1 {
            return comps[0];
        }
        let vt = self.cx.b.vec(scalar_ty, comps.len() as u32);
        self.cx.b.emit(op::COMPOSITE_CONSTRUCT, vt, comps)
    }

    /// Integer texel coordinates `x, y, z/slice/face` of a load or store (cube: face = array layer).
    fn int_coords(&mut self, req: &ImageReq<u32>) -> Result<Vec<u32>> {
        (0..req.inst.dim.coords()).map(|k| Self::addr_of(req, AddrComp::Coord(k))).collect()
    }

    /// Selected result channels (`dmask` order) of a `vec4` texel, as u32 bit patterns.
    fn pick(&mut self, comp: Comp, texel: u32, dmask: u8) -> Vec<(usize, u32)> {
        let ct = comp_ty(&self.cx.b, comp);
        let mut out = vec![];
        for c in 0..4u32 {
            if dmask >> c & 1 == 1 {
                let x = self.cx.b.emit(op::COMPOSITE_EXTRACT, ct, &[texel, c]);
                let u = from_comp(&mut self.cx.b, comp, x);
                out.push((c as usize, u));
            }
        }
        out
    }

    /// `true` when every coordinate is below the matching extent. `size` comes from the image query.
    fn in_bounds(&mut self, coords: &[u32], size: u32) -> u32 {
        let t = self.cx.b.t_u32;
        let mut ok = self.cx.b.kbool(true);
        for (k, c) in coords.iter().enumerate() {
            let ext = if coords.len() == 1 { size } else { self.cx.b.emit(op::COMPOSITE_EXTRACT, t, &[size, k as u32]) };
            let lt = self.cmp(Cmp::Ult, *c, ext);
            ok = self.and_bool(ok, lt);
        }
        ok
    }

    fn uvec_ty(&mut self, n: usize) -> u32 {
        let t = self.cx.b.t_u32;
        if n == 1 { t } else { self.cx.b.vec(t, n as u32) }
    }

    /// Select a native view, never load T# data. The fallback view is valid for queries only;
    /// its dimensions and contents must not be observable for an out-of-range table index.
    fn image_operand(&mut self, req: &ImageReq<u32>, img: &ImgVar) -> Result<(u32, u32)> {
        if let Some(&count) = self.state.image_counts.get(&req.image) {
            let index = self.image_index.context("image-array site is missing its index snapshot")?;
            Ok(bindless::select_image(&mut self.cx.b, img.var, img.ty, count, index))
        } else {
            Ok((self.cx.b.load(img.ty, img.var), self.cx.b.kbool(true)))
        }
    }



    /// Typed texel fetch/read with the hardware's out-of-range rule: lanes outside the image (or the mip chain)
    /// read zero. `image_load` of a never-written descriptor is `OpImageFetch`; of a storage descriptor
    /// `OpImageRead`.
    fn img_load(&mut self, req: &ImageReq<u32>, img: &ImgVar, mip: bool) -> Result<Vec<u32>> {
        let dmask = req.inst.dmask;
        ensure!(dmask != 0, "image_load with an empty dmask");
        if img.storage {
            ensure!(!mip, "image_load_mip through a storage-image descriptor (a storage view has one mip level)");
        } else {
            ensure!(img.dim != ApiDim::Cube, "image_load on a cube descriptor needs a 2D-array storage view (OpImageFetch rejects Cube)");
        }
        let coords = self.int_coords(req)?;
        let n = coords.len();
        let tu = self.cx.b.t_u32;
        let uv = self.uvec_ty(n);
        let cvec = self.construct(tu, &coords);
        let (comp, storage) = (img.comp, img.storage);
        let (im, live) = self.image_operand(req, img)?;
        let mut inb = self.and_bool(req.pred, live);
        let mut lod = self.cx.b.ku(0);
        if storage {
            let size = self.cx.b.emit(op::IMAGE_QUERY_SIZE, uv, &[im]);
            let ok = self.in_bounds(&coords, size);
            inb = self.and_bool(inb, ok);
        } else {
            if mip {
                let want = Self::addr_of(req, AddrComp::Lod)?;
                let levels = self.cx.b.emit(op::IMAGE_QUERY_LEVELS, tu, &[im]);
                let lod_ok = self.cmp(Cmp::Ult, want, levels);
                let zero = self.cx.b.ku(0);
                lod = self.sel(lod_ok, want, zero);
                inb = self.and_bool(inb, lod_ok);
            }
            let size = self.cx.b.emit(op::IMAGE_QUERY_SIZE_LOD, uv, &[im, lod]);
            let ok = self.in_bounds(&coords, size);
            inb = self.and_bool(inb, ok);
        }

        let zero = self.cx.b.ku(0);
        let tmps: Vec<u32> = (0..4)
            .map(|_| {
                let v = self.cx.b.func_var(tu, None);
                self.cx.b.store(v, zero);
                v
            })
            .collect();
        let ct = comp_ty(&self.cx.b, comp);
        let vt = self.cx.b.vec(ct, 4);
        let chans: Vec<usize> = (0..4).filter(|c| dmask >> c & 1 == 1).collect();
        let _: Result<()> = self.cx.b.guarded(inb, |b| {
            let texel = if storage {
                b.emit(op::IMAGE_READ, vt, &[im, cvec])
            } else {
                b.emit(op::IMAGE_FETCH, vt, &[im, cvec, 2, lod])
            };
            for &c in &chans {
                let x = b.emit(op::COMPOSITE_EXTRACT, ct, &[texel, c as u32]);
                let u = from_comp(b, comp, x);
                b.store(tmps[c], u);
            }
            Ok(())
        });
        Ok(chans.iter().map(|&c| self.cx.b.load(tu, tmps[c])).collect())
    }

    /// `image_atomic_*` on an `R32ui` storage image: `OpImageTexelPointer` + `OpAtomic*`. Lanes outside the image
    /// drop the update (hardware rule for out-of-range image atomics); the old value is returned when `glc` is set.
    fn img_atomic(&mut self, req: &ImageReq<u32>, img: &ImgVar, aop: AtomicOp) -> Result<Vec<u32>> {
        ensure!(img.storage && img.atomic, "image_atomic through a descriptor that was not declared as an R32ui storage image");
        ensure!(img.comp == Comp::Uint, "image_atomic through a {:?} storage view (R32ui only)", img.comp);
        ensure!(req.inst.dmask & 3 != 3, "64-bit image atomic");
        ensure!(img.dim != ApiDim::Cube, "image_atomic on a cube descriptor");
        ensure!(aop != AtomicOp::CmpSwap, "image_atomic_cmpswap: the two-dword result contract is not lowered");
        let opcode = buffer_atomic(aop).with_context(|| format!("image atomic {aop:?} is not lowered"))?;
        ensure!(req.data.len() == 1, "image_atomic data operand count");
        let coords = self.int_coords(req)?;
        let n = coords.len();
        let tu = self.cx.b.t_u32;
        let uv = self.uvec_ty(n);
        let cvec = self.construct(tu, &coords);
        let (var, ity) = (img.var, img.ty);
        let im = self.cx.b.load(ity, var);
        let size = self.cx.b.emit(op::IMAGE_QUERY_SIZE, uv, &[im]);
        let ok = self.in_bounds(&coords, size);
        let go = self.and_bool(req.pred, ok);
        let val = req.data[0];
        let b = &mut self.cx.b;
        let zero = b.ku(0);
        let (scope, sample) = (b.ku(1), b.ku(0));
        let tmp = b.func_var(tu, None);
        b.store(tmp, zero);
        let _: Result<()> = b.guarded(go, |b| {
            let pty = b.ptr(sc::IMAGE, tu);
            let ptr = b.emit(op::IMAGE_TEXEL_POINTER, pty, &[var, cvec, sample]);
            let old = b.emit(opcode, tu, &[ptr, scope, zero, val]);
            b.store(tmp, old);
            Ok(())
        });
        if req.inst.cache.glc { Ok(vec![self.cx.b.load(tu, tmp)]) } else { Ok(vec![]) }
    }

    /// Typed texel write of the `dmask` channels. Read-modify-write is needed only for
    /// unwritten PHYSICAL channels; absent native channels are typed zero. Unknown
    /// formats conservatively preserve RGBA. Out-of-range/inactive lanes drop the store.
    fn img_store(&mut self, req: &ImageReq<u32>, img: &ImgVar, mip: bool) -> Result<Vec<u32>> {
        let dmask = req.inst.dmask;
        ensure!(dmask != 0, "image_store with an empty dmask");
        ensure!(img.storage, "image_store through a descriptor that reflection did not classify as a storage image");
        ensure!(!mip, "image_store_mip through a storage-image descriptor (a storage view has one mip level)");
        ensure!(req.data.len() == dmask.count_ones() as usize, "image_store data/dmask mismatch");
        let coords = self.int_coords(req)?;
        let n = coords.len();
        let tu = self.cx.b.t_u32;
        let uv = self.uvec_ty(n);
        let cvec = self.construct(tu, &coords);
        let comp = img.comp;
        let (im, live) = self.image_operand(req, img)?;
        let size = self.cx.b.emit(op::IMAGE_QUERY_SIZE, uv, &[im]);
        let ok = self.in_bounds(&coords, size);
        let active = self.and_bool(req.pred, live);
        let go = self.and_bool(active, ok);
        let ct = comp_ty(&self.cx.b, comp);
        let vt = self.cx.b.vec(ct, 4);
        let data = req.data.clone();
        let _: Result<()> = self.cx.b.guarded(go, |b| {
            // Preserve only real native channels not written by this instruction. Unknown
            // formats keep the historical RGBA path (and its byte-identical instruction order).
            let old = if img.physical_mask & !dmask == 0 { None } else { Some(b.emit(op::IMAGE_READ, vt, &[im, cvec])) };
            let mut next = 0;
            let mut comps = vec![];
            for c in 0..4u32 {
                let selected = dmask >> c & 1 == 1;
                if img.physical_mask >> c & 1 == 0 {
                    // Still consume selected absent components below: dmask data is packed
                    // in original XYZW order, never shifted down to the physical channels.
                    let zero = b.ku(0);
                    comps.push(to_comp(b, comp, zero));
                } else if selected {
                    comps.push(to_comp(b, comp, data[next]));
                } else {
                    comps.push(b.emit(op::COMPOSITE_EXTRACT, ct, &[old.expect("unwritten physical channel reads the texel"), c]));
                }
                next += usize::from(selected);
            }
            let texel = b.emit(op::COMPOSITE_CONSTRUCT, vt, &comps);
            b.emit_void(op::IMAGE_WRITE, &[im, cvec, texel]);
            Ok(())
        });
        Ok(vec![])
    }

    /// `OpSampledImage` of the image binding and its sampler binding.
    fn sampled(&mut self, req: &ImageReq<u32>, img: &ImgVar) -> Result<(u32, u32)> {
        let sidx = req.sampler.context("sampling instruction without a sampler binding")?;
        let svar = self
            .state
            .samplers
            .get(sidx)
            .copied()
            .flatten()
            .with_context(|| format!("sampler binding {sidx} is not a declared sampler descriptor"))?;
        let st = self.cx.b.sampler();
        let (im, live) = self.image_operand(req, img)?;
        let sm = if let Some(&count) = self.state.sampler_counts.get(&sidx) {
            let index = self.sampler_index.context("sampler-array site is missing its index snapshot")?;
            bindless::select_sampler(&mut self.cx.b, svar, count, index)
        } else {
            self.cx.b.load(st, svar)
        };
        let sit = self.cx.b.sampled_image(img.ty);
        let sampled = self.cx.b.emit(op::SAMPLED_IMAGE, sit, &[im, sm]);
        bindless::decorate_pointer(&mut self.cx.b, sampled,
            self.state.image_counts.contains_key(&req.image) || self.state.sampler_counts.contains_key(&sidx));
        Ok((sampled, live))
    }

    fn float_coords(&mut self, req: &ImageReq<u32>) -> Result<u32> {
        let n = req.inst.dim.coords();
        let comps: Vec<u32> = (0..n)
            .map(|k| Self::addr_of(req, AddrComp::Coord(k)).map(|v| self.cx.b.tf(v)))
            .collect::<Result<_>>()?;
        let tf = self.cx.b.t_f32;
        Ok(self.construct(tf, &comps))
    }

    // The Prospero coordinates are 1-based in each face plane (1.5 = center).
    // The truncated face coordinate uses eight tags per cube, six actual layers.
    // The bound array already starts at the engine's first face/mip; do not add a
    // guest base array or reinterpret face coordinates as a direction vector.
    fn cube_face_coords(&mut self, req: &ImageReq<u32>, img: &ImgVar) -> Result<u32> {
        let s = Self::addr_of(req, AddrComp::Coord(0))?;
        let t = Self::addr_of(req, AddrComp::Coord(1))?;
        let face = Self::addr_of(req, AddrComp::Coord(2))?;
        let b = &mut self.cx.b;
        let (u, f) = (b.t_u32, b.t_f32);
        let (zero, one, three, five, six, seven) = (b.ku(0), b.ku(1), b.ku(3), b.ku(5), b.ku(6), b.ku(7));
        let fone = b.ku(1.0f32.to_bits());
        let s = b.fsub(s, fone);
        let t = b.fsub(t, fone);
        let face = b.tf(face);
        let face_i = b.emit(op::CONVERT_F_TO_S, b.t_i32, &[face]);
        let tag = b.bitcast(u, face_i);
        let face = b.bin(op::BITWISE_AND, tag, seven);
        let low_face = b.ucmp(op::U_LESS_THAN, face, five);
        let face = b.emit(op::SELECT, u, &[low_face, face, five]);
        let cube = b.sar(tag, three);
        let sign_bit = b.ku(0x8000_0000);
        let sign = b.ucmp(op::U_GREATER_THAN_EQUAL, cube, sign_bit);
        let cube = b.emit(op::SELECT, u, &[sign, zero, cube]);
        let image = b.load(img.ty, img.var);
        let u3 = b.vec(u, 3);
        let size = b.emit(op::IMAGE_QUERY_SIZE_LOD, u3, &[image, zero]);
        let layers = b.emit(op::COMPOSITE_EXTRACT, u, &[size, 2]);
        let cube_count = b.bin(op::U_DIV, layers, six);
        let last = b.bin(op::I_SUB, cube_count, one);
        let upper = b.ucmp(op::U_LESS_THAN, cube, last);
        let cube = b.emit(op::SELECT, u, &[upper, cube, last]);
        let base = b.bin(op::I_MUL, cube, six);
        let layer = b.bin(op::I_ADD, base, face);
        let layer = b.emit(op::CONVERT_U_TO_F, f, &[layer]);
        let (s, t) = (b.tf(s), b.tf(t));
        Ok(self.construct(f, &[s, t, layer]))
    }

    fn img_sample(&mut self, req: &ImageReq<u32>, img: &ImgVar, m: SampleMods) -> Result<Vec<u32>> {
        use super::model::Deriv;
        ensure!(!img.storage, "image_sample through a storage-image descriptor");
        ensure!(
            img.dim != ApiDim::Cube || img.cube_faces || (!img.arrayed && self.cube_face_proven),
            "sampling a cube: the face dword is not proven to be a plain v_cubeid_f32 result or inline face 0..5"
        );
        let const_offset = if m.offset {
            ensure!(img.dim == ApiDim::D2 && !img.cube_faces && !req.inst.unorm,
                "packed sample offset requires a normalized 2D (possibly arrayed) view");
            // Offsets are first in the decoded MIMG address layout, including NSA.
            let packed = local_literal::vgpr_literal(self.cx.prog, self.cx.cur, req.inst.addr_vgpr(0));
            let xy = packed.and_then(local_literal::image_offset_2d)
                .context("packed sample offset needs an EXEC-local literal within Vulkan's guaranteed range")?;
            let b = &mut self.cx.b;
            let ty = b.vec(b.t_i32, 2);
            let [x, y] = xy.map(|v| b.konst(b.t_i32, v as u32));
            Some(b.ty_cached(&format!("image:const-offset:{x}:{y}"), |b, id| {
                crate::builder::put(&mut b.types, op::CONSTANT_COMPOSITE, &[ty, id, x, y]);
            }))
        } else {
            None
        };
        ensure!(!m.clamp || (m.deriv == Deriv::D && self.cx.input.stage == Stage::Pixel
            && !m.bias && !m.compare && !m.offset && !m.g16 && !req.inst.a16 && !req.inst.unorm),
            "unsupported image_sample LOD clamp (_cl)");
        ensure!(m.deriv != Deriv::Cd, "constant-derivative sampling (_cd)");
        let dmask = req.inst.dmask;
        ensure!(dmask != 0, "image_sample with an empty dmask");
        if m.compare {
            ensure!(dmask == 1, "image_sample_c result in channels other than x (dmask {dmask:#x})");
        }
        // r388 follow-up 4: implicit-LOD sample inside a per-lane arm, gradients captured at the arm entry
        let arm_grad = super::arm_grad::take(self.cx, self.cx.cur)?;
        let implicit = arm_grad.is_none() && !(m.lz || m.lod || m.deriv == Deriv::D);
        if implicit {
            ensure!(!req.inst.unorm, "unnormalised coordinates with an implicit LOD");
            match self.cx.input.stage {
                Stage::Pixel => {}
                // r63 mem: RDNA2 compute quads are lanes 4k..4k+3 = LocalInvocationIndex 4k..4k+3, the
                // DerivativeGroupLinearKHR groups (see `compute_lod`).
                Stage::Compute => self.compute_implicit_lod(req, img)?,
                _ => bail!("implicit-LOD sampling outside a pixel or compute stage (the console derives LOD from quad derivatives)"),
            }
        }
        if req.inst.unorm {
            ensure!(m.lz, "unnormalised coordinates need LOD zero (Vulkan unnormalizedCoordinates samplers)");
        }
        if self.cx.in_fragment_quad_loop() {
            // Parked lanes still execute this instruction. They must use the same fixed image/sampler
            // as an active neighbour; do not rely on descriptor-index speculation or cube transforms.
            ensure!(img.dim == ApiDim::D2 && !img.arrayed && !img.cube_faces && implicit && !m.bias && !m.compare
                && !self.state.image_counts.contains_key(&req.image)
                && req.sampler.is_some_and(|s| !self.state.sampler_counts.contains_key(&s)),
                "quad loop needs an implicit normalized 2D sample with fixed image and sampler bindings");
        }
        let (si, live) = self.sampled(req, img)?;
        let coord = if img.cube_faces {
            self.cube_face_coords(req, img)?
        } else if img.dim == ApiDim::Cube {
            self.cube_vector(req, img, cube::CubeVector::Direction)?
        } else {
            self.float_coords(req)?
        };
        let tf = self.cx.b.t_f32;
        let dref = if m.compare { Some(self.cx.b.tf(Self::addr_of(req, AddrComp::Compare)?)) } else { None };
        // image operands in ascending mask-bit order: Bias (1), Lod (2), Grad (4)
        let mut ops: Vec<u32> = vec![];
        let mut mask = 0u32;
        if m.bias {
            mask |= 1;
            ops.push(self.cx.b.tf(Self::addr_of(req, AddrComp::Bias)?));
        }
        if m.lz {
            mask |= 2;
            ops.push(self.cx.b.kf(0.0));
        } else if m.lod {
            mask |= 2;
            ops.push(self.cx.b.tf(Self::addr_of(req, AddrComp::Lod)?));
        } else if let Some((dx, dy)) = &arm_grad {
            mask |= 4;
            ops.push(self.construct(tf, dx));
            ops.push(self.construct(tf, dy));
        } else if m.deriv == Deriv::D && (img.dim == ApiDim::Cube || req.inst.dim == super::model::ImageDim::Cube) {
            ensure!(!img.cube_faces && !m.compare && !m.bias && !m.offset && !req.inst.unorm,
                "explicit cube gradients require a normalized color cube");
            mask |= 4;
            ops.push(self.cube_vector(req, img, cube::CubeVector::Dx)?);
            ops.push(self.cube_vector(req, img, cube::CubeVector::Dy)?);
        } else if m.deriv == Deriv::D {
            let g = req.inst.dim.grads().context("derivative layout of this dimension")?;
            let mut dx = vec![];
            let mut dy = vec![];
            for k in 0..g {
                dx.push(self.cx.b.tf(Self::addr_of(req, AddrComp::DerivDx(k))?));
                dy.push(self.cx.b.tf(Self::addr_of(req, AddrComp::DerivDy(k))?));
            }
            mask |= 4;
            ops.push(self.construct(tf, &dx));
            ops.push(self.construct(tf, &dy));
        }
        if let Some(off) = const_offset {
            mask |= 8; // ConstOffset
            ops.push(off);
        }
        if m.clamp {
            // IMAGE_SAMPLE_D_CL supplies a float minimum after the coordinates.
            // SPIR-V Image Operands are ordered by bit, Grad precedes MinLod.
            self.cx.b.capability(42);
            mask |= 0x80;
            ops.push(self.cx.b.tf(Self::addr_of(req, AddrComp::Clamp)?));
        }
        let ct = comp_ty(&self.cx.b, img.comp);
        let vt = self.cx.b.vec(ct, 4);
        let mut args = vec![si, coord];
        if let Some(d) = dref {
            args.push(d);
        }
        if mask != 0 {
            args.push(mask);
            args.extend(&ops);
        }
        let explicit = m.lz || m.lod || m.deriv == Deriv::D || arm_grad.is_some();
        let opc = match (dref.is_some(), explicit) {
            (false, false) => op::IMAGE_SAMPLE_IMPLICIT_LOD,
            (false, true) => op::IMAGE_SAMPLE_EXPLICIT_LOD,
            (true, false) => op::IMAGE_SAMPLE_DREF_IMPLICIT_LOD,
            (true, true) => op::IMAGE_SAMPLE_DREF_EXPLICIT_LOD,
        };
        if dref.is_some() {
            // depth compare returns a scalar float
            let r = self.cx.b.emit(opc, tf, &args);
            let bits = self.cx.b.tu(r);
            return Ok(vec![self.mask_image_sample(req, bits, live)]);
        }
        let texel = self.cx.b.emit(opc, vt, &args);
        Ok(self.pick(img.comp, texel, dmask).into_iter()
            .map(|(_, bits)| self.mask_image_sample(req, bits, live)).collect())
    }

    /// r63 mem: admit an implicit-LOD compute sample through `DerivativeGroupLinearKHR` (`compute_lod`).
    fn compute_implicit_lod(&mut self, req: &ImageReq<u32>, img: &ImgVar) -> Result<()> {
        let c = self.cx.input.compute.as_ref().context("compute stage without workgroup metadata")?;
        let total = c.workgroup.iter().product::<u32>();
        ensure!(total != 0 && total % 4 == 0,
            "implicit-LOD compute sampling: workgroup {:?} is not whole derivative groups of four", c.workgroup);
        ensure!(matches!(img.dim, ApiDim::D1 | ApiDim::D2 | ApiDim::D3) && !img.cube_faces && !req.inst.a16,
            "implicit-LOD compute sampling of a {:?} view (the console cube LOD has no proven native derivative)", img.dim);
        let layout = req.inst.addr_layout()?;
        let coords: Vec<u32> = layout.iter().enumerate()
            .filter(|(_, c)| matches!(c, AddrComp::Coord(_)))
            .map(|(k, _)| req.inst.addr_vgpr(k))
            .collect();
        if self.cx.projects_wave() {
            // Lane-local projection: EXEC is a per-invocation predicate and EXEC skips may be per-invocation
            // branches, so console-inactive quad members need not execute the native sample.
            compute_lod::inactive_quad_coords_undefined(self.cx.prog, self.cx.cur, &coords, 3)
                .map_err(|why| anyhow!("implicit-LOD compute sampling in the lane-local projection: {why}"))?;
        }
        // Otherwise every branch is lowered from a wave-uniform SGPR/mask condition and every VGPR write is
        // EXEC-masked: all four members of each derivative group execute this sample, each with the register
        // contents the console's texture unit reads (`compute_lod` module comment).
        self.cx.b.capability(cap::COMPUTE_DERIVATIVE_GROUP_LINEAR_KHR);
        self.cx.b.extension("SPV_KHR_compute_shader_derivatives");
        Ok(())
    }

    fn mask_image_sample(&mut self, req: &ImageReq<u32>, bits: u32, live: u32) -> u32 {
        if self.state.image_counts.contains_key(&req.image) {
            let zero = self.cx.b.ku(0);
            self.sel(live, bits, zero)
        } else {
            bits
        }
    }

    // The owner proves a nonnegative integral mip and normalized coordinates.
    // The sampler remains declared for the pass layout even though the four
    // fetches reproduce its transparent-black border without a sampler operand.
    fn gather_integral_red(&mut self, req: &ImageReq<u32>, img: &ImgVar, m: SampleMods) -> Result<Vec<u32>> {
        ensure!(self.cx.input.stage == Stage::Compute && img.comp == Comp::Float
            && !img.ms && !img.arrayed && !img.cube_faces && req.inst.dim.coords() == 2
            && req.inst.dmask == 1 && !req.inst.a16 && !req.inst.d16
            && !m.lz && !m.adjust && !m.g16,
            "integral gather requires a normalized 2D float red channel");
        let s = req.sampler.context("integral gather missing sampler")?;
        ensure!(matches!(self.state.reflection.bindings.get(s).map(|binding| &binding.kind),
            Some(DescKind::Sampler { static_words: Some([438, 16773120, 173015040, 0]) })),
            "integral gather requires the verified transparent-black border sampler");
        let (image, live) = self.image_operand(req, img)?;
        let active = self.and_bool(req.pred, live);
        let uv = [Self::addr_of(req, AddrComp::Coord(0))?, Self::addr_of(req, AddrComp::Coord(1))?];
        let packed = if m.offset { Self::addr_of(req, AddrComp::Offsets)? } else { self.cx.b.ku(0) };
        let requested = Self::addr_of(req, AddrComp::Lod)?;
        let b = &mut self.cx.b;
        let (tu, tf) = (b.t_u32, b.t_f32);
        let (v2, v4) = (b.vec(tu, 2), b.vec(tf, 4));
        let levels = b.emit(op::IMAGE_QUERY_LEVELS, tu, &[image]);
        let lod = gather_mip(b, requested, levels);
        let extent = b.emit(op::IMAGE_QUERY_SIZE_LOD, v2, &[image, lod]);
        let size = [0, 1].map(|axis| b.emit(op::COMPOSITE_EXTRACT, tu, &[extent, axis]));
        let taps = gather_footprint(b, uv, size, packed);
        let active = b.bool_u(active);
        let zero = b.ku(0);
        let mut result = Vec::with_capacity(4);
        for (xy, valid) in taps {
            let coords = b.emit(op::COMPOSITE_CONSTRUCT, v2, &xy);
            let texel = b.emit(op::IMAGE_FETCH, v4, &[image, coords, 2, lod]);
            let red = b.emit(op::COMPOSITE_EXTRACT, tf, &[texel, 0]);
            let bits = b.tu(red);
            let keep = b.and(valid, active);
            result.push(b.sel(keep, bits, zero));
        }
        Ok(result)
    }

    fn img_gather(&mut self, req: &ImageReq<u32>, img: &ImgVar, m: SampleMods) -> Result<Vec<u32>> {
        use super::model::Deriv;
        ensure!(!img.storage, "image_gather4 through a storage-image descriptor");
        ensure!(
            matches!((img.dim, img.arrayed), (ApiDim::D2, _)),
            "image_gather4 on a {:?} descriptor (Vulkan gathers 2D / 2D-array images; the console cube coordinate space is not mapped)",
            img.dim
        );
        ensure!(
            !m.clamp && !m.bias && m.deriv == Deriv::None && !(m.lod && m.compare),
            "unsupported gather clamp, bias, derivative or explicit-LOD comparison"
        );
        // Vulkan Sampling / Texel Gathering: OpImage*Gather uses the base mip of
        // the bound image view, independent of fragment derivatives. This is the
        // native analogue of RDNA2's _lz when the view begins at the T# base mip.
        if !(m.lz || m.lod) {
            ensure!(self.cx.input.stage == Stage::Pixel, "implicit-LOD image_gather4 outside a pixel stage");
        }
        ensure!(!req.inst.unorm, "image_gather4 with unnormalised coordinates");
        if m.lod && self.cx.reflection_options.integral_red_border_gather {
            return self.gather_integral_red(req, img, m);
        }
        let dmask = req.inst.dmask;
        let (si, live) = self.sampled(req, img)?;
        let coord = self.float_coords(req)?;
        let mut args = vec![si, coord];
        let dref = if m.compare { Some(self.cx.b.tf(Self::addr_of(req, AddrComp::Compare)?)) } else { None };
        match dref {
            Some(d) => args.push(d),
            None => {
                ensure!(dmask.count_ones() == 1, "image_gather4 selects exactly one channel with dmask (got {dmask:#x})");
                let comp = dmask.trailing_zeros();
                args.push(self.cx.b.ku(comp));
            }
        }
        let mut operands = 0;
        let mut extra = vec![];
        if m.lod {
            // Core OpImageGather cannot select a mip. Use the native explicit-LOD gather:
            // four unfiltered taps with the original sampler addressing and footprint order.
            self.cx.b.capability(cap::IMAGE_GATHER_BIAS_LOD_AMD);
            self.cx.b.extension("SPV_AMD_texture_gather_bias_lod");
            operands |= 2; // Lod
            extra.push(self.cx.b.tf(Self::addr_of(req, AddrComp::Lod)?));
        }
        if m.offset {
            // dword: x = bits 5:0, y = bits 13:8 (6-bit signed texel offsets)
            let w = Self::addr_of(req, AddrComp::Offsets)?;
            let b = &mut self.cx.b;
            let (k26, k18) = (b.ku(26), b.ku(18));
            let xs = b.shl(w, k26);
            let x = b.sar(xs, k26);
            let ys = b.shl(w, k18);
            let y = b.sar(ys, k26);
            let ti = b.t_i32;
            let (xi, yi) = (b.bitcast(ti, x), b.bitcast(ti, y));
            let v2 = b.vec(ti, 2);
            let off = b.emit(op::COMPOSITE_CONSTRUCT, v2, &[xi, yi]);
            b.capability(cap::IMAGE_GATHER_EXTENDED);
            operands |= 0x10; // Offset
            extra.push(off);
        }
        if operands != 0 {
            args.push(operands);
            args.extend(extra);
        }
        let ct = if dref.is_some() { self.cx.b.t_f32 } else { comp_ty(&self.cx.b, img.comp) };
        let vt = self.cx.b.vec(ct, 4);
        let texel = self.cx.b.emit(if dref.is_some() { op::IMAGE_DREF_GATHER } else { op::IMAGE_GATHER }, vt, &args);
        let comp = if dref.is_some() { Comp::Float } else { img.comp };
        Ok(self.pick(comp, texel, 0xf).into_iter()
            .map(|(_, bits)| self.mask_image_sample(req, bits, live)).collect())
    }
}

fn gather_mip<B: Be>(b: &mut B, requested: B::V, levels: B::V) -> B::V {
    let want = b.f2u(requested);
    let one = b.k(1);
    let last = b.sub(levels, one);
    let available = b.ult(want, levels);
    b.sel(available, want, last)
}

// Compute each axis twice. The signed six-bit fields occupy bits 5:0 and
// 13:8. Clamp the fetch itself, then mask border taps using the original
// coordinate. Unsigned comparison rejects negative two's-complement values.
fn gather_footprint<B: Be>(
    b: &mut B, uv: [B::V; 2], size: [B::V; 2], packed: B::V,
) -> [([B::V; 2], B::V); 4] {
    let zero = b.k(0);
    let one = b.k(1);
    let half = b.k(0.5f32.to_bits());
    let sign_shift = b.k(26);
    let axes = [0, 1].map(|i| {
        let shift = b.k(if i == 0 { 26 } else { 18 });
        let high = b.shl(packed, shift);
        let offset = b.sar(high, sign_shift);
        let scale = b.u2f(size[i]);
        let scaled = b.fmul(uv[i], scale);
        let centered = b.fsub(scaled, half);
        let floor = b.ffloor(centered);
        let texel = b.f2i(floor);
        let first = b.add(texel, offset);
        let last = b.sub(size[i], one);
        [first, b.add(first, one)].map(|pos| {
            let valid = b.ult(pos, size[i]);
            let negative = b.slt(pos, zero);
            let edge = b.sel(negative, zero, last);
            (b.sel(valid, pos, edge), valid)
        })
    });
    [(0, 1), (1, 1), (1, 0), (0, 0)].map(|(x, y)| {
        let (u, inside_x) = axes[0][x];
        let (v, inside_y) = axes[1][y];
        ([u, v], b.and(inside_x, inside_y))
    })
}

#[cfg(test)]
mod integral_gather_tests {
    use super::*;
    use crate::cpu::Cpu;

    #[test]
    fn gather_clamps_mip_and_preserves_signed_offset_order() {
        assert!(!crate::reflect::ReflectOptions::default().integral_red_border_gather);
        assert_eq!(gather_mip(&mut Cpu, 8.0f32.to_bits(), 3), 2);
        assert_eq!(gather_mip(&mut Cpu, 1.0f32.to_bits(), 3), 1);
        assert_eq!(gather_mip(&mut Cpu, 0.0f32.to_bits(), 1), 0);
        // floor((4,4)-0.5) + (-2,1) = (1,4). Ignore unused high bits.
        let taps = gather_footprint(&mut Cpu, [0.5f32.to_bits(); 2], [8, 8], 0xffff_c1fe);
        assert_eq!(taps, [([1, 5], 1), ([2, 5], 1), ([2, 4], 1), ([1, 4], 1)]);
    }

    #[test]
    fn gather_border_fetches_stay_in_bounds_and_mask_each_tap() {
        let lower = gather_footprint(&mut Cpu, [0; 2], [4, 2], 0);
        assert_eq!(lower, [([0, 0], 0), ([0, 0], 1), ([0, 0], 0), ([0, 0], 0)]);
        let upper = gather_footprint(&mut Cpu, [1.0f32.to_bits(); 2], [4, 2], 0);
        assert_eq!(upper, [([3, 1], 0), ([3, 1], 0), ([3, 1], 0), ([3, 1], 1)]);
        let outside = gather_footprint(&mut Cpu, [0.5f32.to_bits(); 2], [1, 1], 0x201f);
        assert_eq!(outside, [([0, 0], 0); 4]);
    }
}
