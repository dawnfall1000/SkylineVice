//! Terrain virtual-texture page pass (r57): the native pipeline of the exact selected pass
//! `terrain_virtual_texture` selector `[0C36C298]` variation 0 (VS 6341 / PS 6100), drawn at
//! `0354C8BE -> 011ED3A0 -> 00074A50`. Mounted as `startup_terrain_raster::pass`.
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence (Capstone on the retail ELF, r57); nothing here
//! has been observed live.
//!
//! # Producer of the two PS 6100 CPU blocks (`0091F1A0`, called at `0354C631` per page record)
//!
//! The terrain warmup (`0643D92E..0643D95D`) interns the parameter hashes of the pass table
//! (r55-n1 census, `terrain_virtual_texture` pass 0, side 2: `A0 5ca7cb60`, `A2 1d970b17`,
//! `A4 fc4cc2ef`, `F6 07487391`) through `0299ADE0` and stores the semantic handles:
//!
//! | cell | hash | engine meaning |
//! |---|---|---|
//! | `word_C36C29A` | `fc4cc2ef` | tile rows (`USER[4]+0x20`, PS binding 2, read with `idxen`) |
//! | `word_C36C29C` | `5ca7cb60` | page constants (`USER[4]+0x0`, PS binding 0) |
//!
//! `0091F1A0` binds both through `BindCpuStructuredBuffer` `00933580(ctx, handle, ptr, size, stride)`:
//!
//! | call | rows / constants | ptr | size | stride |
//! |---|---|---|---|---|
//! | `0091F28B`, `0091F305` | rows, null item | `[0C36F590]` (`[rip+0xba50317]`) | `0x80` | `0x80` |
//! | `0091F2CD`, `0091F3B3` | rows, item | `[item+0xD10]` | `[item+0xCDC] << 7` | `0x80` |
//! | `0091F338` | constants, null item | `[0C36F588]` | `0x174` | `0x174` |
//! | `0091F3E6` | constants, item | `[item+0xD08]` | `0x174` | `0x174` |
//!
//! `00933580` -> `00936560` (`r9d = 0`): `ctx+0x40+8*slot := ctx+0x1E840+32*slot` (`00936597`), the
//! V# at `[ctx+0x1E858+32*slot]` gets base `ptr`, stride `stride` (`009365C1..C4`, bits 16..29),
//! `num_records = size / stride` (`009365BE`) and dword 3 `0x5204` (structured range check), then
//! `00933580` clears the pending size `ctx+0x6200+2*slot` (`009335AD`). So the slots are **not**
//! pending CPU constants (`SlotView::Cpu` from `ctx+0x6200`), and the stride is an engine argument,
//! never a console word. The tile-row stride is `0x80` (one row per `0x80` bytes, `[item+0xCDC]`
//! rows) and PS 6100 reads up to `+0x7C` of a row (`0x0C8`, `0x9D4..0xF4C`).
//!
//! # What this owner does
//!
//! * [`skylinevice_terrain_cpu_bind`]: callsite cut at the six `00933580` calls above (installer
//!   `attach_ps5_terrain_cpu_binds.py`). It records `(ptr, size, stride)` by `(image, ctx, slot)` for
//!   the two terrain handles and returns stock: `00933580` still runs and writes its CPU record
//!   (the console V# words stay stock and unread here).
//! * [`resolve_slot`]: the reader-draw slot resolver. For the bound terrain pass, a slot word equal to
//!   the record `00936597` stores (`ctx+0x1E840+32*slot`) with a live publication is the engine CPU
//!   block `SlotView::Cpu { ptr, len: size }`.
//! * [`finish`]: the pipeline of the selected pass. Bindings 0 and 2 (constants, rows) are uploaded
//!   from the bank's rewritten copies (owner descriptors, their engine slots `Unused`), binding 1 is
//!   the dense sampled-image array and binding 6 its count, the PS push field `buffer_stride_<b>` is
//!   the published row stride, VS 6341 reads the expanded rectangle stream through the engine
//!   declaration, and the fixed state comes from the engine interner tables.
//!
//! # Variable array
//!
//! The device enables neither `descriptorBindingVariableDescriptorCount` nor `partiallyBound`, so the
//! layout's array size is the power-of-two bucket of the draw's live view count (one pipeline per
//! bucket). Every element is written: elements `>= count` repeat element 0, which sv-shader never
//! selects (`mem/bindless.rs::select_image`: an index `>= count` selects element 0). The count buffer
//! holds the exact live count.
//!
//! # Out-of-range rows (r59)
//!
//! A row index past `num_records` reads 0 on the console (structured range check), i.e. heap slot 0
//! of `[0E7911F8]`. The lowered row loads return 0 past the bound range, and the rows descriptor is
//! exactly the engine `size`, so the native read also yields 0. `bank::plan_out_of_range` therefore
//! puts stock heap slot 0 at dense position 0 (refusing the draw if slot 0 has no native view), so the
//! zero row names the same view on both sides.
//!
//! # Unread slots (r59)
//!
//! The shared reader-draw entry classifies every engine slot of the pass before any provider runs.
//! `startup_terrain_raster::unread_slots` proves, from the binder join of this exact route, which keys
//! neither VS 6341 nor PS 6100 reads (e.g. the VS side-0 table at user dword 2); only those are closed
//! (`SlotView::Null`, mapped `Unused`, never written). Every other stock/unresolved slot still refuses.
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, DescKind, Lowered};

use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, NativePipeline, PipelineRequest,
    SlotKey, SlotTarget, SlotView, Table,
};
use crate::startup_reader_pipelines::{authored_vertex_inputs, blend_state, depth_stencil_state, raster_cull, rectangles};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, LoweredStage, Source};

use super::bank::{self, TerrainClaims};

const PE_SHIFT: usize = 0x10000;

/// Semantic handle of the tile-row block (`fc4cc2ef`, stored at `0643D94A`).
pub(crate) static ROWS_HANDLE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainPassRowsHandleCell"));
/// Semantic handle of the page constants (`5ca7cb60`, stored at `0643D95D`).
pub(crate) static CONSTANTS_HANDLE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainPassConstantsHandleCell"));
/// `00936560`: the CPU record a structured bind stores in `ctx+0x40+8*slot` (`00936597`).
const CTX_STRUCTURED_RECORDS: usize = 0x1E840;
const STRUCTURED_RECORD_BYTES: usize = 32;
const CTX_PASS: usize = 0x121D8;
/// The six `00933580` calls of `0091F1A0` (installer checks the bytes).
pub(crate) static BIND_CALLS: std::sync::LazyLock<[u32; 6]> = std::sync::LazyLock::new(|| {
    [
        (sv_core::sym!("TerrainCpuBindsCallsSite2")) as u32,
        (sv_core::sym!("TerrainCpuBindsCallsSite3")) as u32,
        (sv_core::sym!("TerrainCpuBindsCallsSite4")) as u32,
        (sv_core::sym!("TerrainCpuBindsCallsSite5")) as u32,
        (sv_core::sym!("TerrainCpuBindsCallsSite6")) as u32,
        (sv_core::sym!("TerrainCpuBindsCallsSite7")) as u32,
    ]
});

// ---- renderer context (00129BB0 state flush; same fields as startup_water_draws)
const CTX_VERTEX_RECIPE: usize = 0x121D0;
const CTX_STATE_OVERRIDE: usize = 0x121E0;
const CTX_VIEWPORT: usize = 0x121E8;
const CTX_SCISSOR: usize = 0x12200;
const CTX_WRITE_MASK: usize = 0x12210;
const CTX_STENCIL_REF: usize = 0x12218;
const CTX_RASTER_ID: usize = 0x1221C;
const CTX_DEPTH_ID: usize = 0x1221E;
const CTX_COLOR_ID: usize = 0x12228;
const CTX_BLEND_CONSTANTS: usize = 0x121C0;
// ---- interner tables (startup_reader_pipelines)
static COLOR_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainPassColorTable0E389002"));
const COLOR_RECORD: usize = 0x44;
static DEPTH_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainPassDepthTable0E385E9A"));
const DEPTH_RECORD: usize = 0x18;
static RASTER_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainPassRasterTable0E384CFC"));
const RASTER_RECORD: usize = 0x10;
const POOL_IDS: usize = 0x200;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ------------------------------------------------------------------ producer publication

/// Which terrain block a `00933580` call bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Block {
    Rows,
    Constants,
}

/// Engine arguments of one `00933580(ctx, handle, ptr, size, stride)` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CpuBind {
    pub block: Block,
    pub handle: u16,
    pub ptr: usize,
    pub size: u32,
    pub stride: u32,
}

impl CpuBind {
    pub(crate) fn slot(&self) -> u16 {
        self.handle >> 2
    }

    /// `num_records` of the structured V# `00936560` writes (`size / stride`, `009365BE`).
    pub(crate) fn records(&self) -> u32 {
        self.size.checked_div(self.stride).unwrap_or(0)
    }
}

/// Classify one call by the engine handle cells; `None` = another parameter (not terrain).
pub(crate) fn classify_bind(rows_handle: u16, constants_handle: u16, handle: u16, ptr: usize, size: u32, stride: u32) -> Option<CpuBind> {
    let block = if handle != 0 && handle == rows_handle {
        Block::Rows
    } else if handle != 0 && handle == constants_handle {
        Block::Constants
    } else {
        return None;
    };
    Some(CpuBind { block, handle, ptr, size, stride })
}

/// Shape checks a bound block must pass before its bytes are used (engine arguments only).
pub(crate) fn check_bind(bind: &CpuBind) -> Result<()> {
    ensure!(bind.ptr != 0, "terrain {:?} block bound at a null CPU address", bind.block);
    ensure!(bind.stride != 0 && bind.size != 0 && bind.size % bind.stride == 0,
        "terrain {:?} block size {:#x} is not a whole number of {:#x}-byte records", bind.block, bind.size, bind.stride);
    match bind.block {
        Block::Rows => ensure!(bind.stride as usize >= bank::ROW_MIN_BYTES && bind.stride % 4 == 0,
            "terrain tile-row stride {:#x} does not cover the PS 6100 row loads (+0x0..+0x7C)", bind.stride),
        Block::Constants => ensure!(bind.size as usize >= bank::CONSTANT_MIN_BYTES,
            "terrain constant block of {:#x} bytes does not cover the PS 6100 index dwords (+0x154)", bind.size),
    }
    Ok(())
}

thread_local! {
    /// `0091F1A0` and the draw at `0354C8BE` run on the same renderer thread, in that order, per page
    /// record. A publication is superseded by the next bind of the same (image, ctx, slot).
    static BINDS: std::cell::RefCell<HashMap<(usize, usize, u16), CpuBind>> = Default::default();
}

/// Callsite cut at the six `00933580` calls of `0091F1A0`. Records the engine arguments and returns 0:
/// the thunk then replays `00933580` with the original registers. 2 = focused stop.
///
/// # Safety
/// `image` is the title image base and `ctx` the renderer context the stock call receives.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_cpu_bind(
    image: usize, ctx: usize, handle: u32, ptr: usize, size: u32, stride: u32,
) -> u32 {
    const STOCK: u32 = 0;
    const STOP: u32 = 2;
    if image == 0 || ctx == 0 {
        return STOP;
    }
    let handle = handle as u16; // 00933580 `movzx esi, si`
    let (rows, constants) = unsafe {
        (rd::<u16>(image + PE_SHIFT + (*ROWS_HANDLE_CELL)), rd::<u16>(image + PE_SHIFT + (*CONSTANTS_HANDLE_CELL)))
    };
    let Some(bind) = classify_bind(rows, constants, handle, ptr, size, stride) else {
        // 0091F1A0 binds only these two handles here; anything else is not the mapped producer.
        eprintln!("[terrain-pass] 00933580 call with handle {handle:#x} is neither rows {rows:#x} nor constants {constants:#x}");
        return STOP;
    };
    BINDS.with_borrow_mut(|binds| binds.insert((image, ctx, bind.slot()), bind));
    STOCK
}

fn published(image: usize, ctx: usize, slot: u16) -> Option<CpuBind> {
    BINDS.with_borrow(|binds| binds.get(&(image, ctx, slot)).copied())
}

/// On the 00920CA0 miss path, 0091F338 binds [0C36F588] through 0091F1A0.
/// Match the current worker's 00936597 record and the full default publication.
pub(crate) fn default_shadow_constants(
    image: usize, ctx: usize, handle: u16, word: usize, default_ptr: usize,
) -> Option<usize> {
    if ctx == 0 || handle == 0 || default_ptr == 0 {
        return None;
    }
    let slot = handle >> 2;
    let offset = STRUCTURED_RECORD_BYTES.checked_mul(usize::from(slot))?;
    if word != ctx.checked_add(CTX_STRUCTURED_RECORDS)?.checked_add(offset)? {
        return None;
    }
    let bind = published(image, ctx, slot)?;
    check_bind(&bind).ok()?;
    (bind.block == Block::Constants && bind.handle == handle && bind.ptr == default_ptr
        && bind.size == 0x174 && bind.stride == 0x174).then_some(bind.ptr)
}

/// Reader-draw slot resolver: the engine CPU block behind a terrain structured bind. Answers only for
/// the bound terrain pass and only for the exact record `00936597` stores for that slot.
pub(crate) fn resolve_slot(image: usize, ctx: usize, key: SlotKey, word: usize) -> Option<SlotView> {
    if key.table != Table::A || word != ctx + CTX_STRUCTURED_RECORDS + STRUCTURED_RECORD_BYTES * usize::from(key.slot) {
        return None;
    }
    let pass = unsafe { rd::<usize>(ctx + CTX_PASS) };
    if pass == 0 || !unsafe { super::is_terrain_pass(image, pass) } {
        return None;
    }
    let bind = published(image, ctx, key.slot)?;
    check_bind(&bind).ok()?;
    Some(SlotView::Cpu { ptr: bind.ptr, len: bind.size as usize })
}

// ------------------------------------------------------------------ fixed state

struct EngineIds {
    recipe: usize,
    color: u16,
    depth: u16,
    raster: u8,
}

/// `00129BB0..00129C2B`: the override record `ctx+121E0` (set by the config bind at `0354BD39`)
/// supplies the recipe and state ids when present, else the context fields.
unsafe fn engine_ids(ctx: usize) -> EngineIds {
    unsafe {
        let record = rd::<usize>(ctx + CTX_STATE_OVERRIDE);
        if record != 0 {
            EngineIds { recipe: rd(record + 0x10), color: rd(record + 0x18), depth: rd(record + 0x1A), raster: rd(record + 0x1C) }
        } else {
            EngineIds {
                recipe: rd(ctx + CTX_VERTEX_RECIPE),
                color: rd(ctx + CTX_COLOR_ID),
                depth: rd(ctx + CTX_DEPTH_ID),
                raster: rd(ctx + CTX_RASTER_ID),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StateKey {
    device: u64,
    colors: Vec<vk::Format>,
    depth: vk::Format,
    blend: Vec<([u8; 8], u8)>,
    depth_stencil: [u8; 24],
    stencil_reference: u32,
    blend_constants: [u32; 4],
    cull: vk::CullModeFlags,
    /// (location, binding, format, offset)
    attributes: Vec<(u32, u32, vk::Format, u32)>,
    stride: u32,
    /// Descriptor-array size of this pipeline layout (power-of-two bucket).
    array_len: u32,
    /// Planned bindings include immutable sampler words and comparison use.
    bindings: Vec<(u32, vk::DescriptorType, vk::ShaderStageFlags, Option<binder::ImmutableSampler>)>,
    push: Vec<(u32, u32, u32)>,
}

/// Power-of-two descriptor-array bucket of `live` views (at least 1).
pub(crate) fn array_bucket(live: usize) -> Result<u32> {
    let live = u32::try_from(live.max(1)).context("terrain bank overflow")?;
    live.checked_next_power_of_two().context("terrain bank overflow")
}

/// Array elements of one draw: the live views, then element 0 repeated up to the bucket.
pub(crate) fn padded<T: Clone>(views: &[T], bucket: u32) -> Result<Vec<T>> {
    let first = views.first().context("terrain bank has no live view (element 0 must be valid)")?;
    ensure!(views.len() <= bucket as usize, "terrain bank of {} views exceeds its bucket {bucket}", views.len());
    let mut out = views.to_vec();
    out.resize(bucket as usize, first.clone());
    Ok(out)
}

// ------------------------------------------------------------------ pipeline

struct TerrainPipeline {
    device: Device,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    samplers: Vec<vk::Sampler>,
}

impl Drop for TerrainPipeline {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device.destroy_descriptor_set_layout(self.set_layout, None);
            }
            for &s in &self.samplers {
                self.device.destroy_sampler(s, None);
            }
        }
    }
}

static PIPELINES: Mutex<Option<HashMap<StateKey, Arc<TerrainPipeline>>>> = Mutex::new(None);

/// Drop cached pipelines while the device is idle.
pub(crate) fn retire_device() -> bool {
    let mut guard = PIPELINES.lock().unwrap_or_else(|e| e.into_inner());
    guard.take().is_some_and(|p| !p.is_empty())
}

/// Enabled shader features and the sampled-image limits of the renderer device.
fn device_caps(device: &Device) -> Result<(crate::vk_device::EnabledShaderFeatures, vk::PhysicalDeviceLimits)> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("missing renderer for the terrain page pass")?;
    ensure!(pool.device.handle() == device.handle(), "terrain page pass has a different Vulkan owner");
    let limits = unsafe { pool.owner.instance.get_physical_device_properties(pool.physical).limits };
    Ok((pool.enabled_shader_features, limits))
}

struct Fixed<'a> {
    bindings: &'a [vk::VertexInputBindingDescription],
    attributes: &'a [vk::VertexInputAttributeDescription],
    cull: vk::CullModeFlags,
    blend: &'a [vk::PipelineColorBlendAttachmentState],
    blend_constants: [f32; 4],
    depth: &'a vk::PipelineDepthStencilStateCreateInfo<'a>,
    colors: &'a [vk::Format],
    depth_format: vk::Format,
    stencil_format: vk::Format,
}

/// # Safety
/// `device` is the recording's device; the pipeline is retired only after its last recording.
unsafe fn build(
    device: &Device,
    plan: &BindPlan,
    stages: &[LoweredStage],
    array_binding: u32,
    array_len: u32,
    fixed: &Fixed<'_>,
) -> Result<TerrainPipeline> {
    let (enabled, limits) = device_caps(device)?;
    for stage in stages {
        crate::startup_sv_pixel_binding::check_enabled_features(&stage.lowered, enabled)?;
    }
    ensure!(
        array_len <= limits.max_per_stage_descriptor_sampled_images && array_len <= limits.max_descriptor_set_sampled_images,
        "terrain descriptor array of {array_len} exceeds the device sampled-image limits"
    );
    binder::check_vertex_inputs(stages, fixed.attributes)?;
    let programs: Vec<binder::StageProgram<'_>> = stages.iter().map(LoweredStage::program).collect();
    let code = binder::relocated_modules(plan, &programs)?;
    let mut out = TerrainPipeline {
        device: device.clone(),
        set_layout: vk::DescriptorSetLayout::null(),
        layout: vk::PipelineLayout::null(),
        pipeline: vk::Pipeline::null(),
        samplers: vec![],
    };
    let mut immutable: Vec<(u32, usize)> = vec![];
    for b in &plan.bindings {
        if let Some(sampler) = b.immutable_sampler() {
            out.samplers.push(sampler.create(device, None)?);
            immutable.push((b.binding, out.samplers.len() - 1));
        }
    }
    let layout_bindings: Vec<vk::DescriptorSetLayoutBinding<'_>> = plan
        .bindings
        .iter()
        .map(|b| {
            let count = if b.binding == array_binding { array_len } else { 1 };
            let mut l = vk::DescriptorSetLayoutBinding::default().binding(b.binding).descriptor_type(b.ty).descriptor_count(count).stage_flags(b.stages);
            if let Some(&(_, i)) = immutable.iter().find(|(binding, _)| *binding == b.binding) {
                l = l.immutable_samplers(std::slice::from_ref(&out.samplers[i]));
            }
            l
        })
        .collect();
    let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&layout_bindings);
    let mut support = vk::DescriptorSetLayoutSupport::default();
    unsafe { device.get_descriptor_set_layout_support(&info, &mut support) };
    ensure!(support.supported == vk::TRUE, "device cannot lay out the terrain page set ({array_len} array views)");
    out.set_layout = unsafe { device.create_descriptor_set_layout(&info, None)? };
    let ranges = plan.push_ranges();
    out.layout = unsafe {
        device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(std::slice::from_ref(&out.set_layout)).push_constant_ranges(&ranges),
            None,
        )?
    };
    struct Modules<'d>(&'d Device, Vec<vk::ShaderModule>);
    impl Drop for Modules<'_> {
        fn drop(&mut self) {
            for &m in &self.1 {
                unsafe { self.0.destroy_shader_module(m, None) };
            }
        }
    }
    let mut modules = Modules(device, vec![]);
    for (_, words) in &code {
        modules.1.push(unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)? });
    }
    let infos: Vec<vk::PipelineShaderStageCreateInfo<'_>> = code
        .iter()
        .zip(&modules.1)
        .map(|((flags, _), &module)| vk::PipelineShaderStageCreateInfo::default().stage(*flags).module(module).name(c"main"))
        .collect();
    let vertex = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(fixed.bindings)
        .vertex_attribute_descriptions(fixed.attributes);
    // The rectangle list is expanded to an indexless triangle list (startup_terrain_raster::expand_rect_list).
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(fixed.cull)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let sample_mask = [u32::MAX];
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1).sample_mask(&sample_mask);
    let color_blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(fixed.blend).blend_constants(fixed.blend_constants);
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(fixed.colors)
        .depth_attachment_format(fixed.depth_format)
        .stencil_attachment_format(fixed.stencil_format);
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&infos)
        .vertex_input_state(&vertex)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .depth_stencil_state(fixed.depth)
        .color_blend_state(&color_blend)
        .dynamic_state(&dynamic)
        .layout(out.layout)
        .push_next(&mut rendering);
    let origins: Vec<crate::startup_sv_pixel_binding::ShaderOrigin> =
        stages.iter().map(|s| crate::startup_sv_pixel_binding::ShaderOrigin::SvShader(s.lowered.clone())).collect();
    unsafe { crate::startup_sv_pixel_binding::check_create_info(&origins, &info)? };
    out.pipeline = unsafe { device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), std::slice::from_ref(&info), None) }
        .map_err(|(_, e)| anyhow::anyhow!("terrain page pipeline: {e:?}"))?[0];
    Ok(out)
}

// ------------------------------------------------------------------ the draw

/// The PS 6100 descriptor of the tile rows (`USER[k]+0x20`, the bank-claimed block) and its push stride
/// field. sv-shader names the field `buffer_stride_<binding>` for an `idxen` buffer (`mem/spirv.rs`).
fn rows_stride_field(pixel: &Lowered, claims: &TerrainClaims, plan: &BindPlan) -> Result<(u32, String)> {
    let fs = vk::ShaderStageFlags::FRAGMENT;
    let planned_rows = plan
        .bindings
        .iter()
        .find(|b| b.slot == Some(claims.rows))
        .context("terrain rows slot has no planned binding")?
        .binding;
    let stage = plan.stage(fs)?;
    let (sv_binding, _) = *stage
        .remap
        .iter()
        .find(|(_, new)| *new == planned_rows)
        .context("terrain rows binding is not a PS 6100 binding")?;
    let d = pixel.descriptors.iter().find(|d| d.binding == sv_binding).context("PS 6100 rows descriptor missing")?;
    ensure!(
        d.kind == DescKind::StorageBuffer && d.detail == BindingDetail::Single && d.source.byte == bank::ROW_FIELD_BYTE,
        "PS 6100 binding {sv_binding} is not the tile-row V# buffer ({})",
        d.source.key()
    );
    let name = format!("buffer_stride_{sv_binding}");
    let field = pixel.push.field(&name).with_context(|| format!("PS 6100 has no push field {name} for its idxen row reads"))?;
    ensure!(field.dwords == 1, "PS 6100 {name} is {} dwords", field.dwords);
    Ok((field.at, name))
}

/// Complete the terrain page pipeline for the joined plan (`bind_request` + `bank::claim`). `constants`
/// and `rows` are the CPU bytes behind `claims.constants` / `claims.rows` (`resolve_slot`).
///
/// # Safety
/// `request` describes the live terrain draw and `device` is its recording's device.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn finish(
    request: &PipelineRequest<'_>,
    device: &Device,
    ready: &EffectReadiness,
    pass: &PassStages,
    stages: &[LoweredStage],
    mut plan: BindPlan,
    claims: &TerrainClaims,
    constants: &[u8],
    rows: &[u8],
) -> Result<NativePipeline> {
    let (image, ctx) = (request.image, request.ctx);
    let fs = vk::ShaderStageFlags::FRAGMENT;
    // ---- producer identity: the planned slots are the slots of the two engine handles
    let rows_bind = published(image, ctx, claims.rows.slot).context("terrain tile rows: no 0091F1A0 bind for this ctx/slot")?;
    let constants_bind = published(image, ctx, claims.constants.slot).context("terrain constants: no 0091F1A0 bind for this ctx/slot")?;
    ensure!(rows_bind.block == Block::Rows && constants_bind.block == Block::Constants,
        "terrain slots {:?}/{:?} are bound as {:?}/{:?}", claims.rows, claims.constants, rows_bind.block, constants_bind.block);
    check_bind(&rows_bind)?;
    check_bind(&constants_bind)?;
    ensure!(rows.len() == rows_bind.size as usize && constants.len() == constants_bind.size as usize,
        "terrain CPU slot bytes differ from the 00933580 publication");
    let stride = rows_bind.stride as usize;

    // ---- descriptor-table bank: dense views and rewritten copies of both blocks
    let dense = bank::plan_out_of_range(constants, rows, stride, |index| {
        sv_prim::startup_default_cells::resolve_heap_index(image, index)
    })
    .context("terrain descriptor-table bank (PS 6100 bindings 1/6)")?;
    let pixel = &stages.iter().find(|s| s.flags == fs).context("terrain route has no PS stage")?.lowered;
    let array = pixel
        .descriptors
        .iter()
        .find(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }))
        .context("PS 6100 has no runtime sampled-image array")?;
    let DescKind::SampledImage { arrayed, ms, .. } = array.kind else { bail!("PS 6100 array is {:?}", array.kind) };
    ensure!(!ms, "PS 6100 array is multisampled");
    let mut views = Vec::with_capacity(dense.views.len());
    for (target, stock) in dense.views.iter().zip(&dense.stock) {
        let binding = chokes::resolve_binding(image, target.record)?
            .with_context(|| format!("heap index {stock:#x}: record {:#x} has no native view", target.record))?;
        let NativeBinding::Image { usage, range, .. } = &binding else { bail!("heap index {stock:#x} resolves to a buffer") };
        ensure!(usage.contains(vk::ImageUsageFlags::SAMPLED), "heap index {stock:#x}: image without SAMPLED usage");
        ensure!(arrayed || range.layer_count == 1, "heap index {stock:#x}: {} layers for a non-arrayed sample", range.layer_count);
        views.push(binding);
    }
    let bucket = array_bucket(views.len())?;
    let elements = padded(&views, bucket)?;

    // ---- the rest of the plan must be engine-served
    let (stride_at, stride_name) = rows_stride_field(pixel, claims, &plan)?;
    // Served here: the bank's array/count claims (everything `bank::claim` left out of `unclaimed`)
    // and the PS row-stride push field.
    let stride_claim = format!("push field {stride_name} (");
    let served = |flags: &vk::ShaderStageFlags, what: &String| {
        (*flags == fs && what.starts_with(&stride_claim)) || !claims.unclaimed.iter().any(|(f, w)| f == flags && w == what)
    };
    let unserved: Vec<_> = plan.owner_claims.iter().filter(|(f, w)| !served(f, w)).cloned().collect();
    ensure!(unserved.is_empty(), "terrain page pass: unserved {unserved:?}");
    ensure!(plan.value_dwords.is_empty(), "terrain page pass: user value dwords without producer {:?}", plan.value_dwords);
    ensure!(!plan.bindings.iter().any(|b| matches!(b.source, Source::GlobalSamplers | Source::GlobalSamplerCount)),
        "terrain page pass reads the global sampler bank (no owner here)");
    plan.owner_claims.clear();
    let mut push = plan.push(|_, _| None)?;
    let ps_push = plan.stage(fs)?.push_offset;
    let (_, _, bytes) = push.iter_mut().find(|(f, o, _)| *f == fs && *o == ps_push).context("PS 6100 has no push block")?;
    let at = 4 * stride_at as usize;
    ensure!(at + 4 <= bytes.len(), "PS 6100 stride field outside its push block");
    bytes[at..at + 4].copy_from_slice(&rows_bind.stride.to_le_bytes());

    // ---- vertex input: VS 6341 over the expanded stream, engine declaration
    let vs = &stages.iter().find(|s| s.flags == vk::ShaderStageFlags::VERTEX).context("terrain route has no VS stage")?.lowered;
    ensure!(vs.vertex_inputs.is_empty(), "VS {} has plain vertex inputs, not authored fetches", vs.key.ordinal);
    let ids = unsafe { engine_ids(ctx) };
    let declaration = unsafe { crate::startup_ui_menu_graphics::vertex_decl::read_declaration(image, ids.recipe)? };
    let strides = [super::VERTEX_STRIDE as u32];
    let inputs = authored_vertex_inputs(ready, pass, vs, declaration.flags, &declaration.words, &strides)?;
    ensure!(inputs.iter().all(|i| i.binding == 0 && i.stride == strides[0]), "VS 6341 reads a stream other than the rectangle stream");
    let (stream, call) = unsafe { super::upload_expanded(request)? };

    // ---- render state (interner tables, as startup_reader_pipelines / startup_water_draws)
    ensure!(
        (ids.color as usize) < POOL_IDS && (ids.depth as usize) < POOL_IDS && (ids.raster as usize) < POOL_IDS,
        "state id outside the interner pools {:?}",
        (ids.color, ids.depth, ids.raster)
    );
    let at = |va: usize| image + PE_SHIFT + va;
    let color_key: [u8; COLOR_RECORD] =
        unsafe { rd(at(*COLOR_TABLE) + ids.color as usize * COLOR_RECORD) };
    let depth_key: [u8; 24] = unsafe { rd(at(*DEPTH_TABLE) + ids.depth as usize * DEPTH_RECORD) };
    let raster_key: [u8; 16] =
        unsafe { rd(at(*RASTER_TABLE) + ids.raster as usize * RASTER_RECORD) };
    let write_mask = unsafe { rd::<u64>(ctx + CTX_WRITE_MASK) };
    ensure!(request.color_formats.len() <= 8, "more than 8 colour attachments");
    let mut blend_keys = Vec::new();
    let mut blends = Vec::new();
    for (k, format) in request.color_formats.iter().enumerate() {
        let slot: [u8; 8] = color_key[4 + 8 * k..12 + 8 * k].try_into().expect("8-byte blend slot");
        let mask = if *format == vk::Format::UNDEFINED { 0 } else { ((write_mask >> (4 * k)) & 0xF) as u8 };
        blends.push(blend_state(slot, mask)?);
        blend_keys.push((slot, mask));
    }
    let stencil_reference = unsafe { rd::<u32>(ctx + CTX_STENCIL_REF) };
    let blend_constants: [u32; 4] = unsafe { rd(ctx + CTX_BLEND_CONSTANTS) };
    let depth = depth_stencil_state(depth_key, request.depth_format, stencil_reference)?;
    let cull = raster_cull(raster_key)?;
    let (viewport, scissor) = unsafe {
        let v: [f32; 6] = std::array::from_fn(|i| rd(ctx + CTX_VIEWPORT + 4 * i));
        let s: [i32; 4] = std::array::from_fn(|i| rd(ctx + CTX_SCISSOR + 4 * i));
        rectangles(v, s, request.extent)?
    };
    let key = StateKey {
        device: vk::Handle::as_raw(device.handle()),
        colors: request.color_formats.to_vec(),
        depth: request.depth_format,
        blend: blend_keys,
        depth_stencil: depth_key,
        stencil_reference,
        blend_constants,
        cull,
        attributes: inputs.iter().map(|i| (i.location, i.binding, i.format, i.offset)).collect(),
        stride: strides[0],
        array_len: bucket,
        bindings: plan.bindings.iter().map(|b| (b.binding, b.ty, b.stages, b.immutable_sampler())).collect(),
        push: plan.push_ranges().iter().map(|r| (r.stage_flags.as_raw(), r.offset, r.size)).collect(),
    };
    let pipeline = {
        let mut guard = PIPELINES.lock().ok().context("terrain pipeline lock poisoned")?;
        let cache = guard.get_or_insert_with(HashMap::new);
        match cache.get(&key) {
            Some(p) => p.clone(),
            None => {
                let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: key.stride, input_rate: vk::VertexInputRate::VERTEX }];
                let attributes: Vec<_> = key.attributes.iter().map(|&(location, binding, format, offset)|
                    vk::VertexInputAttributeDescription { location, binding, format, offset }).collect();
                let stencil_format = match key.depth {
                    vk::Format::S8_UINT | vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT => key.depth,
                    _ => vk::Format::UNDEFINED,
                };
                let fixed = Fixed {
                    bindings: &bindings,
                    attributes: &attributes,
                    cull: key.cull,
                    blend: &blends,
                    blend_constants: key.blend_constants.map(f32::from_bits),
                    depth: &depth,
                    colors: &key.colors,
                    depth_format: if key.depth == vk::Format::S8_UINT { vk::Format::UNDEFINED } else { key.depth },
                    stencil_format,
                };
                let built = Arc::new(unsafe { build(device, &plan, stages, claims.array_binding, bucket, &fixed)? });
                eprintln!("[terrain-pass] pipeline created: VS {} / PS {}, array bucket {bucket}", super::VS_ORDINAL, super::PS_ORDINAL);
                cache.insert(key, built.clone());
                built
            }
        }
    };

    // ---- owner descriptors (upload slices retired on the recording's timeline)
    let planned = |slot: SlotKey| -> Result<(u32, vk::DescriptorType)> {
        let b = plan.bindings.iter().find(|b| b.slot == Some(slot)).with_context(|| format!("{slot:?} has no planned binding"))?;
        ensure!(b.ty == vk::DescriptorType::STORAGE_BUFFER, "{slot:?} is planned as {:?}", b.ty);
        Ok((b.binding, b.ty))
    };
    let buffer = |slot: SlotKey, bytes: &[u8]| -> Result<DescriptorWrite> {
        let (binding, ty) = planned(slot)?;
        let slice = draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        // The lowered loads bound-check against this range; a larger range would make an
        // out-of-range row read upload bytes instead of the console's 0.
        ensure!(slice.range == bytes.len() as vk::DeviceSize, "{slot:?} upload range {} is not the engine size {}", slice.range, bytes.len());
        Ok(DescriptorWrite { set: 0, binding, ty, sampler: vk::Sampler::null(), resource: DescriptorResource::Buffer(slice) })
    };
    let count: BufferSlice = draws::upload(image, &dense.count_bytes(), vk::BufferUsageFlags::STORAGE_BUFFER)?;
    let extra_descriptors = vec![
        buffer(claims.constants, &dense.constants)?,
        buffer(claims.rows, &dense.rows)?,
        DescriptorWrite {
            set: 0,
            binding: claims.count_binding,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(count),
        },
        DescriptorWrite {
            set: 0,
            binding: claims.array_binding,
            ty: vk::DescriptorType::SAMPLED_IMAGE,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::ImageArray(elements.into()),
        },
    ];
    // The two rewritten blocks replace the engine bytes: their slots are served by the owner writes.
    let slots = plan
        .slots
        .iter()
        .map(|&(key, target)| (key, if key == claims.constants || key == claims.rows { SlotTarget::Unused } else { target }))
        .collect();
    ensure!(matches!(call, DrawCall::Auto { .. }), "terrain expanded draw is not direct nonindexed");
    Ok(NativePipeline {
        pipeline: pipeline.pipeline,
        layout: pipeline.layout,
        set_layouts: vec![pipeline.set_layout],
        immutable_samplers: u32::try_from(pipeline.samplers.len())?,
        extra_descriptors,
        slots,
        viewport,
        scissor,
        push,
        lease: pipeline,
        call: Some(call),
        extra_vertex: vec![(0, stream)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_are_classified_by_engine_handle_only() {
        let rows = classify_bind(0x41, 0x45, 0x41, 0x1000, 3 * 0x80, 0x80).unwrap();
        assert_eq!((rows.block, rows.slot(), rows.records()), (Block::Rows, 0x10, 3));
        assert_eq!(classify_bind(0x41, 0x45, 0x45, 0x1000, 0x174, 0x174).unwrap().block, Block::Constants);
        assert!(classify_bind(0x41, 0x45, 0x49, 0x1000, 0x80, 0x80).is_none());
        assert!(classify_bind(0, 0x45, 0, 0x1000, 0x80, 0x80).is_none(), "an uninterned handle never matches");
    }

    #[test]
    fn default_shadow_constants_require_the_current_worker_record_and_full_bind() {
        let image = 0x100000;
        let ctx = 0x200000;
        let bind = CpuBind { block: Block::Constants, handle: 0x1011, ptr: 0x300000, size: 0x174, stride: 0x174 };
        let word = ctx + 0x1E840 + 32 * 1028;
        let key = (image, ctx, bind.slot());
        let resolve = || default_shadow_constants(image, ctx, bind.handle, word, bind.ptr);
        assert_eq!(resolve(), None);
        BINDS.with_borrow_mut(|b| b.insert(key, bind));
        assert_eq!(resolve(), Some(bind.ptr));
        assert_eq!(default_shadow_constants(image + 1, ctx, bind.handle, word, bind.ptr), None);
        assert_eq!(default_shadow_constants(image, ctx + 8, bind.handle, word + 8, bind.ptr), None);
        assert_eq!(default_shadow_constants(image, ctx, bind.handle ^ 1, word, bind.ptr), None);
        assert_eq!(default_shadow_constants(image, ctx, bind.handle, word + 32, bind.ptr), None);
        assert_eq!(default_shadow_constants(image, ctx, bind.handle, word, bind.ptr + 8), None);
        assert_eq!(default_shadow_constants(image, 0, bind.handle, word, bind.ptr), None);
        assert_eq!(default_shadow_constants(image, usize::MAX, bind.handle, word, bind.ptr), None);
        assert_eq!(default_shadow_constants(image, ctx, 0, word, bind.ptr), None);
        for stale in [
            CpuBind { block: Block::Rows, ..bind },
            CpuBind { size: 2 * bind.size, ..bind },
            CpuBind { stride: 4, ..bind },
            CpuBind { ptr: 0, ..bind },
        ] {
            BINDS.with_borrow_mut(|b| b.insert(key, stale));
            assert_eq!(default_shadow_constants(image, ctx, bind.handle, word, stale.ptr), None);
        }
        BINDS.with_borrow_mut(|b| b.remove(&key));
    }

    #[test]
    fn bind_shapes_follow_the_ps6100_loads() {
        let ok = |block, size, stride| check_bind(&CpuBind { block, handle: 4, ptr: 0x1000, size, stride });
        assert!(ok(Block::Rows, 5 * 0x80, 0x80).is_ok());
        assert!(ok(Block::Rows, 0x78, 0x78).is_err(), "rows must cover +0x78..+0x7C");
        assert!(ok(Block::Rows, 0x81, 0x80).is_err(), "partial row");
        assert!(ok(Block::Constants, 0x174, 0x174).is_ok());
        assert!(ok(Block::Constants, 0x150, 0x150).is_err(), "constants must cover +0x150..+0x154");
    }

    #[test]
    fn array_buckets_pad_with_element_zero() {
        assert_eq!(array_bucket(0).unwrap(), 1);
        assert_eq!(array_bucket(5).unwrap(), 8);
        assert_eq!(padded(&[7, 8, 9], 4).unwrap(), vec![7, 8, 9, 7]);
        assert!(padded::<u8>(&[], 4).is_err());
        assert!(padded(&[1, 2, 3], 2).is_err());
    }
}
