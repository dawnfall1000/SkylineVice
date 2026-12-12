//! Two terrain compute passes at the engine selection boundary. Neither path
//! consumes an AGC descriptor or a token-derived bindless index.
#[path = "startup_row181_terrain_feedback.rs"]
mod feedback;
#[path = "startup_row181_terrain_indirection.rs"]
mod indirection;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::startup_reader_deferred::{
    DeferredRecorder, guest_thread_context,
};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use crate::startup_reader_draws::DescriptorResource;
use crate::startup_row181_rest::{self as terrain, PagedBacking};
use crate::startup_row181_terrain_copy::page_table_descriptor;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex, OnceLock};

const SHIFT: usize = 0x10000;
const PENDING: usize = 0x0c36_c2c0;
const TABLE: usize = 0x0c36_ba60;
const GRID: usize = 0x0c36_ba50;
const SEMANTIC: usize = 0x0c36_c2a6;
const SIDE: usize = 0x0c36_c2b8;
const MIPS: usize = 0x0c36_c2bc;
const WORK: usize = 0x12124;
const TABLE_BYTES: u64 = 393_216;
const MAX_MIPS: u32 = 6;
const SETUP_FINGERPRINT: u64 = 0x56fb_549f_80f8_ed4d;
const CLEAR_FINGERPRINT: u64 = 0x253e_892c_bac9_6fee;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
// Native but not recorded. Do not mark work or clear the pending byte.
const DEFER: u32 = 3;
const STOP: u32 = 2;

static RECORDER: OnceLock<DeferredRecorder> = OnceLock::new();
static PIPELINES: Mutex<Option<Bank>> = Mutex::new(None);
pub(crate) fn register_recorder(rec: DeferredRecorder) -> Result<()> {
    RECORDER
        .set(rec)
        .map_err(|_| anyhow::anyhow!("duplicate terrain compute recorder"))
}

#[derive(Clone, Copy)]
struct Programs {
    setup: [u16; 3],
    clear: [u16; 3],
}

/// Lower only the exact mounted variants whose instruction effects were decoded.
/// The generated SPIR-V is not shipped with the runtime or taken from an SDK.
fn select_programs(
    virtual_texture: &EffectReadiness,
    indirection: &EffectReadiness,
) -> Result<Programs> {
    let resolve = |db: &EffectReadiness,
                   effect,
                   hash,
                   variation,
                   stage_name: &str,
                   fingerprint|
     -> Result<_> {
        let bytes = db.catalog().bytes();
        let effect = db
            .effect(effect)
            .context("terrain compute effect missing")?;
        let technique = effect
            .techniques
            .iter()
            .find(|t| crate::startup_effect_db::name_hash(&bytes[t.name.clone()]) == hash)
            .context("terrain compute technique missing")?;
        let pass = effect
            .pass(technique.ordinal, variation)
            .context("terrain compute variation missing")?;
        let PassStages::Compute(id) = pass.stages else {
            anyhow::bail!("terrain stage is not compute")
        };
        let stage = db.stage(id).context("terrain compute stage missing")?;
        let pg = stage
            .program
            .as_ref()
            .context("terrain compute stage has no program")?;
        let meta = pg
            .reflection
            .compute
            .as_ref()
            .context("no terrain compute metadata")?;
        let fnv = bytes[pg.code.clone()]
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            });
        ensure!(
            bytes[stage.name.clone()] == *stage_name.as_bytes()
                && fnv == fingerprint
                && pg.binary_type == 0
                && meta.workgroup == [8, 8, 1]
                && meta.lds_dwords == 0
                && meta.scratch_dwords_per_thread == 0,
            "terrain compute variant changed: {stage_name}, {fnv:016x}, {meta:?}"
        );
        Ok(meta.workgroup)
    };
    Ok(Programs {
        setup: resolve(
            virtual_texture,
            "terrain_virtual_texture",
            0xf435_a83b,
            1,
            "terrain_virtual_texture:CS_ClearFeedbackSetup_a61cfee3_Wrapped",
            SETUP_FINGERPRINT,
        )?,
        clear: resolve(
            indirection,
            "terrain_indirection_texture",
            0x2971_3f23,
            0,
            "terrain_indirection_texture:CS_ClearIndirection_4ae24fe1_Wrapped",
            CLEAR_FINGERPRINT,
        )?,
    })
}

// A small specialized SPIR-V emitter. Ops are SPIR-V core opcodes; output is
// 1.3, Vulkan StorageBuffer (Block), with no subgroup instructions or descriptors
// indexed dynamically. All conditional exits land at structured merge blocks.
struct Spv {
    top: Vec<u32>,
    ann: Vec<u32>,
    decl: Vec<u32>,
    body: Vec<u32>,
    next: u32,
}
fn op(dst: &mut Vec<u32>, opcode: u32, args: &[u32]) {
    dst.push(((1 + args.len() as u32) << 16) | opcode);
    dst.extend_from_slice(args);
}
impl Spv {
    fn id(&mut self) -> u32 {
        let n = self.next;
        self.next += 1;
        n
    }
    fn value(&mut self, opcode: u32, ty: u32, args: &[u32]) -> u32 {
        let id = self.id();
        let mut a = vec![ty, id];
        a.extend_from_slice(args);
        op(&mut self.body, opcode, &a);
        id
    }
    fn decl(&mut self, opcode: u32, args: &[u32]) -> u32 {
        let id = self.id();
        let mut a = vec![id];
        a.extend_from_slice(args);
        op(&mut self.decl, opcode, &a);
        id
    }
    fn variable(&mut self, ty: u32, class: u32) -> u32 {
        let id = self.id();
        op(&mut self.decl, 59, &[ty, id, class]);
        id
    }
    fn constant(&mut self, ty: u32, value: u32) -> u32 {
        let id = self.id();
        op(&mut self.decl, 43, &[ty, id, value]);
        id
    }
    fn descriptor(&mut self, ty: u32, class: u32, binding: u32) -> u32 {
        let id = self.variable(ty, class);
        op(&mut self.ann, 71, &[id, 34, 0]); // DescriptorSet 0
        op(&mut self.ann, 71, &[id, 33, binding]);
        id
    }
    fn branch_if(&mut self, condition: u32) -> u32 {
        let merge = self.id();
        let yes = self.id();
        op(&mut self.body, 247, &[merge, 0]);
        op(&mut self.body, 250, &[condition, yes, merge]);
        op(&mut self.body, 248, &[yes]);
        merge
    }
    fn end_if(&mut self, merge: u32) {
        op(&mut self.body, 249, &[merge]);
        op(&mut self.body, 248, &[merge]);
    }
}

fn lower(clear_mips: u32, wg: [u16; 3]) -> Vec<u32> {
    let mut s = Spv {
        top: vec![],
        ann: vec![],
        decl: vec![],
        body: vec![],
        next: 1,
    };
    op(&mut s.top, 17, &[1]); // Shader
    if clear_mips != 0 {
        op(&mut s.top, 17, &[49]);
    } // StorageImageExtendedFormats (R16ui)
    op(&mut s.top, 14, &[0, 1]); // Logical GLSL450
    let entry = s.id();
    let void = s.decl(19, &[]);
    let bool_t = s.decl(20, &[]);
    let uint = s.decl(21, &[32, 0]);
    let v2 = s.decl(23, &[uint, 2]);
    let v3 = s.decl(23, &[uint, 3]);
    let v4 = s.decl(23, &[uint, 4]);
    let fun = s.decl(33, &[void]);
    let p_in = s.decl(32, &[1, v3]);
    let gid = s.variable(p_in, 1);
    op(&mut s.ann, 71, &[gid, 11, 28]); // GlobalInvocationId
    op(&mut s.top, 15, &[5, entry, 0x6e69_616d, 0, gid]);
    op(
        &mut s.top,
        16,
        &[
            entry,
            17,
            u32::from(wg[0]),
            u32::from(wg[1]),
            u32::from(wg[2]),
        ],
    );
    let zero = s.constant(uint, 0);
    let params = s.decl(30, &[uint, uint]);
    op(&mut s.ann, 71, &[params, 2]); // Block
    op(&mut s.ann, 72, &[params, 0, 35, 0]); // Offset
    op(&mut s.ann, 72, &[params, 1, 35, 4]);
    let push = s.decl(32, &[9, params]); // PushConstant
    let push_uint = s.decl(32, &[9, uint]);
    let push = s.variable(push, 9);
    op(&mut s.body, 54, &[void, entry, 0, fun]);
    let block = s.id();
    op(&mut s.body, 248, &[block]);
    let side_ptr = s.value(65, push_uint, &[push, zero]);
    let strong_side = s.value(61, uint, &[side_ptr]);
    let xyz = s.value(61, v3, &[gid]);
    let x = s.value(81, uint, &[xyz, 0]);
    let y = s.value(81, uint, &[xyz, 1]);
    let z = s.value(81, uint, &[xyz, 2]);
    if clear_mips != 0 {
        let img = s.decl(25, &[uint, 1, 0, 0, 0, 2, 38]); // 2D R16ui storage image
        let p_img = s.decl(32, &[0, img]);
        let fifteen = s.constant(uint, 15);
        let texel = s.value(80, v4, &[fifteen, zero, zero, zero]);
        let coord = s.value(80, v2, &[x, y]);
        // Retail constants are (0,0,side,0). The offsets divided by 2^z
        // are zero; nonzero offsets belong to other variations, not this cut.
        for mip in 0..clear_mips {
            let index = s.constant(uint, mip);
            let extent = s.value(194, uint, &[strong_side, index]);
            let view = s.descriptor(p_img, 0, mip);
            op(&mut s.ann, 71, &[view, 25]); // NonReadable
            let mip_eq = s.value(170, bool_t, &[z, index]);
            let x_ok = s.value(176, bool_t, &[x, extent]);
            let y_ok = s.value(176, bool_t, &[y, extent]);
            let xy_ok = s.value(167, bool_t, &[x_ok, y_ok]);
            let inside = s.value(167, bool_t, &[mip_eq, xy_ok]);
            let merge = s.branch_if(inside);
            let target = s.value(61, img, &[view]);
            op(&mut s.body, 99, &[target, coord, texel]);
            s.end_if(merge);
        }
    } else {
        let arr = s.decl(29, &[uint]);
        op(&mut s.ann, 71, &[arr, 6, 4]); // ArrayStride
        let buf = s.decl(30, &[arr]);
        op(&mut s.ann, 71, &[buf, 2]); // Block
        op(&mut s.ann, 72, &[buf, 0, 35, 0]); // Offset
        let ptr = s.decl(32, &[12, buf]);
        let word = s.decl(32, &[12, uint]);
        let table = s.descriptor(ptr, 12, 0);
        let grid = s.descriptor(ptr, 12, 1);
        let three = s.constant(uint, 3);
        let two = s.constant(uint, 2);
        let grid_index = s.constant(uint, 511);
        let one = s.constant(uint, 1);
        let mips_ptr = s.value(65, push_uint, &[push, one]);
        let mip_count = s.value(61, uint, &[mips_ptr]);
        let xyz_zero = s.value(170, bool_t, &[z, zero]);
        let x_zero = s.value(170, bool_t, &[x, zero]);
        let y_zero = s.value(170, bool_t, &[y, zero]);
        let xy_zero = s.value(167, bool_t, &[x_zero, y_zero]);
        let first = s.value(167, bool_t, &[xyz_zero, xy_zero]);
        let merge = s.branch_if(first);
        let src = s.value(65, word, &[grid, zero, grid_index]);
        op(&mut s.body, 62, &[src, zero]);
        s.end_if(merge);
        // One invocation writes four neighboring zero bytes. This is equivalent
        // to the original R8 formatted stores, with no byte-write races and no
        // dependency on shaderInt8 or storageBuffer8BitAccess.
        let mask = s.value(199, uint, &[x, three]);
        let aligned = s.value(170, bool_t, &[mask, zero]);
        let x_ok = s.value(176, bool_t, &[x, strong_side]);
        let y_ok = s.value(176, bool_t, &[y, strong_side]);
        let z_ok = s.value(176, bool_t, &[z, mip_count]);
        let xy_ok = s.value(167, bool_t, &[x_ok, y_ok]);
        let za_ok = s.value(167, bool_t, &[z_ok, aligned]);
        let inside = s.value(167, bool_t, &[xy_ok, za_ok]);
        let merge = s.branch_if(inside);
        let zrow = s.value(132, uint, &[z, strong_side]);
        let row = s.value(128, uint, &[zrow, y]);
        let base = s.value(132, uint, &[row, strong_side]);
        let byte = s.value(128, uint, &[base, x]);
        let idx = s.value(194, uint, &[byte, two]);
        let dst = s.value(65, word, &[table, zero, idx]);
        op(&mut s.body, 62, &[dst, zero]);
        s.end_if(merge);
    }
    op(&mut s.body, 253, &[]);
    op(&mut s.body, 56, &[]);
    let mut out = vec![0x0723_0203, 0x0001_0300, 0, s.next, 0];
    out.extend(s.top);
    out.extend(s.ann);
    out.extend(s.decl);
    out.extend(s.body);
    out
}

/// A device-local bank of immutable pipelines. Descriptor sets and image views
/// remain per dispatch and retain the selected pipeline through the fence.
struct Bank {
    setup: Arc<Pipeline>,
    clear: Vec<Arc<Pipeline>>,
}

impl Bank {
    fn new(device: &Device, p: Programs, clear_count: u32, max_groups: [u32; 3]) -> Result<Self> {
        let setup = Arc::new(Pipeline::new(device, p.setup, 0, max_groups)?);
        let clear = (1..=clear_count)
            .map(|mips| Pipeline::new(device, p.clear, mips, max_groups).map(Arc::new))
            .collect::<Result<_>>()?;
        Ok(Self { setup, clear })
    }

    fn get(&self, device: &Device, clear_mips: u32) -> Result<Arc<Pipeline>> {
        ensure!(
            self.setup.device.handle() == device.handle(),
            "terrain pipeline device changed"
        );
        if clear_mips == 0 {
            Ok(self.setup.clone())
        } else {
            self.clear
                .get(clear_mips as usize - 1)
                .cloned()
                .context("missing prebuilt terrain clear mip-count variant")
        }
    }
}

pub(crate) fn prebuild(
    catalog: &crate::sched::effect_services::FullEffectCatalog,
) -> Result<()> {
    let setup = catalog.prepare_effect("terrain_virtual_texture")?;
    if let Err(error) = feedback::prebuild(&setup) {
        // The two feedback shaders have their own readiness. Do not withhold
        // the independent setup/pending-clear bank if either refuses.
        eprintln!("SkylineVice terrain feedback pipeline prebuild refused: {error:#}");
    }
    let clear = catalog.prepare_effect("terrain_indirection_texture")?;
    let programs = select_programs(&setup, &clear)?;
    // Keep the device alive during compile/publication; no archive or frame
    // lock is held. PIPELINES is acquired only after the driver calls return.
    crate::vk_device::with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let format = unsafe {
            instance.get_physical_device_format_properties(physical, vk::Format::R16_UINT)
        };
        let storage_image = format
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::STORAGE_IMAGE);
        let clear_count = if storage_image {
            MAX_MIPS
                .min(limits.max_per_stage_descriptor_storage_images)
                .min(limits.max_descriptor_set_storage_images)
        } else {
            0
        };
        let bank = Bank::new(device, programs, clear_count, limits.max_compute_work_group_count)?;
        let mut slot = PIPELINES
            .lock()
            .ok()
            .context("terrain pipelines poisoned")?;
        ensure!(slot.is_none(), "terrain pipelines already prebuilt");
        *slot = Some(bank);
        drop(slot);
        if crate::startup_witness_trace::enabled() {
            let tid = crate::startup_witness_trace::tid();
            // A successful full-FXDB return also occurs after a prebuild error
            // or when no R16_UINT clear variants could be made. Log what this
            // device actually published, not the catalog return or a dispatch.
            crate::startup_witness_trace::emit(
                "g6",
                sv_core::sym!("invoke_mode_one_main_effect_database_loader") as u32,
                "terrain_prebuild_bank",
                format_args!(
                    "tid={tid:x} device={:#x} setup={SETUP_FINGERPRINT:016x} clear={CLEAR_FINGERPRINT:016x} r16_storage_image={} clear_variants={clear_count} storage_limits={}/{}",
                    vk::Handle::as_raw(device.handle()),
                    u8::from(storage_image),
                    limits.max_per_stage_descriptor_storage_images,
                    limits.max_descriptor_set_storage_images,
                ),
            );
        }
        Ok(())
    })
}

pub(crate) fn retire_device() -> bool {
    let bank = PIPELINES.lock().unwrap_or_else(|e| e.into_inner()).take();
    bank.is_some() | feedback::retire() | indirection::retire() | crate::native_terrain_vt::retire()
}

/// r425: the pending indirection clear of the I block cut (`0354D2FD`, `native_terrain_vt`): the
/// same recorder the retired `0354D31B` arm used, on the cut's recording (no renderer context).
/// `Ok(None)` when 0C36C2D0 has no native paged backing; otherwise `(side, mips)` recorded.
pub(crate) fn record_pending_clear_at_cut(rec: &mut Recording<'_>, image: usize) -> Result<Option<(u32, u32)>> {
    let Some(page) = terrain::terrain_paged_backing(image)? else { return Ok(None) };
    let (side, mips) = (page.side, page.mips);
    record_clear(rec, image, page)?;
    trace_recorded(sv_core::sym!("WitnessR25WitnessGenTerrainIndirectionClear58") as u32, "terrain_indirection_clear", 0, rec.frame, side, mips);
    Ok(Some((side, mips)))
}

/// r425: one nonempty remap (`remap`) or update batch of the I block cut, dispatched with the
/// FXDB 2691..2694 recipes of the retired `0354D6F4` / `0354E126` arms. `run` supplies the cut's
/// recording; `Ok(false)` = no recording.
pub(crate) unsafe fn indirection_batch_at_cut(
    image: usize,
    batch: usize,
    count: u32,
    remap: bool,
    run: &mut dyn FnMut(&mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool>,
) -> Result<bool> {
    unsafe { indirection::route_with(image, batch, count, remap, run) }
}

struct Pipeline {
    device: Device,
    ty: vk::DescriptorType,
    count: u32,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    max_groups: [u32; 3],
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

impl Pipeline {
    fn new(device: &Device, wg: [u16; 3], clear_mips: u32, max_groups: [u32; 3]) -> Result<Self> {
        let (ty, count) = if clear_mips == 0 {
            (vk::DescriptorType::STORAGE_BUFFER, 2)
        } else {
            (vk::DescriptorType::STORAGE_IMAGE, clear_mips)
        };
        let mut p = Self {
            device: device.clone(),
            ty,
            count,
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            max_groups,
        };
        let bindings: Vec<_> = (0..count)
            .map(|i| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i)
                    .descriptor_type(ty)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            })
            .collect();
        unsafe {
            p.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let layouts = [p.set_layout];
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(8)];
            p.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let code = lower(clear_mips, wg);
            let shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(shader)
                .name(c"main");
            let result = device.create_compute_pipelines(
                sv_vkcore::pipeline_cache::handle(&device),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(p.layout)],
                None,
            );
            device.destroy_shader_module(shader, None);
            p.pipeline = match result {
                Ok(v) => v[0],
                Err((partial, e)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(e.into());
                }
            };
        }
        Ok(p)
    }
}

struct Dispatch {
    view: Vec<vk::ImageView>,
    program: Arc<Pipeline>,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    _paged: Option<PagedBacking>,
}
impl Drop for Dispatch {
    fn drop(&mut self) {
        unsafe {
            let device = &self.program.device;
            device.destroy_descriptor_pool(self.pool, None);
            for view in self.view.drain(..) {
                device.destroy_image_view(view, None);
            }
        }
    }
}
fn color(mip: u32) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_mip_level(mip)
        .level_count(1)
        .layer_count(1)
}
impl Dispatch {
    fn new(device: &Device, paged: Option<PagedBacking>) -> Result<Self> {
        let mips = paged.as_ref().map_or(0, |p| p.mips);
        let program = PIPELINES
            .lock()
            .ok()
            .context("terrain pipelines poisoned")?
            .as_ref()
            .context("terrain pipelines not prebuilt at FXDB mount")?
            .get(device, mips)?;
        let mut a = Self {
            view: vec![],
            program,
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            _paged: paged,
        };
        if let Some(page) = &a._paged {
            for i in 0..mips {
                let mut usage =
                    vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
                let ci = vk::ImageViewCreateInfo::default()
                    .image(page.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(vk::Format::R16_UINT)
                    .subresource_range(color(i))
                    .push_next(&mut usage);
                a.view.push(unsafe { device.create_image_view(&ci, None) }?);
            }
        }
        let sizes = [vk::DescriptorPoolSize::default()
            .ty(a.program.ty)
            .descriptor_count(a.program.count)];
        let layouts = [a.program.set_layout];
        unsafe {
            a.pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            a.set = device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(a.pool)
                    .set_layouts(&layouts),
            )?[0];
        }
        Ok(a)
    }
    fn issue(self: &Arc<Self>, rec: &mut Recording<'_>, side: u32, groups: [u32; 3]) -> Result<()> {
        use crate::startup_menu_emitters::{PreparedCompute, record_compute};
        let mut params = [0; 8];
        params[..4].copy_from_slice(&side.to_ne_bytes());
        params[4..].copy_from_slice(&groups[2].to_ne_bytes());
        let pass = PreparedCompute {
            pipeline: self.program.pipeline,
            layout: self.program.layout,
            descriptor_sets: vec![self.set],
            max_groups: self.program.max_groups,
            generation: rec.frame,
            push_constants: Some(params),
            lease: self.clone(),
        };
        // Already on the producer's recorder: never reopen the worker borrow.
        record_compute(rec, &pass, groups)
    }
}

unsafe fn get<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn put<T>(p: usize, v: T) {
    unsafe { (p as *mut T).write_unaligned(v) };
}
unsafe fn cell<T: Copy>(image: usize, va: usize) -> T {
    unsafe { get(image + SHIFT + va) }
}
fn barrier(rec: &Recording<'_>, buffers: &[vk::DescriptorBufferInfo], before: bool) {
    let stages = vk::PipelineStageFlags2::ALL_COMMANDS;
    let access = vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE;
    let compute = vk::PipelineStageFlags2::COMPUTE_SHADER;
    let write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let (a, b, c, d) = if before {
        (stages, access, compute, write)
    } else {
        (compute, write, stages, access)
    };
    let barriers: Vec<_> = buffers
        .iter()
        .map(|bfr| {
            vk::BufferMemoryBarrier2::default()
                .src_stage_mask(a)
                .src_access_mask(b)
                .dst_stage_mask(c)
                .dst_access_mask(d)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(bfr.buffer)
                .offset(bfr.offset)
                .size(bfr.range)
        })
        .collect();
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
        )
    };
}
fn record_setup(
    rec: &mut Recording<'_>,
    buffers: [vk::DescriptorBufferInfo; 2],
    side: u32,
    mips: u32,
) -> Result<()> {
    ensure!(
        !rec.dynamic_rendering
            && side != 0
            && side % 8 == 0
            && mips != 0
            && buffers[0].range == u64::from(side) * u64::from(side) * u64::from(mips)
            && buffers[1].range >= 2048,
        "invalid terrain setup recording"
    );
    let package = Arc::new(Dispatch::new(rec.device, None)?);
    let writes: Vec<_> = buffers
        .iter()
        .enumerate()
        .map(|(i, b)| {
            vk::WriteDescriptorSet::default()
                .dst_set(package.set)
                .dst_binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(std::slice::from_ref(b))
        })
        .collect();
    unsafe { rec.device.update_descriptor_sets(&writes, &[]) };
    barrier(rec, &buffers, true);
    package.issue(rec, side, [side / 8 + 1, side / 8 + 1, mips])?;
    barrier(rec, &buffers, false);
    Ok(())
}
fn record_clear(rec: &mut Recording<'_>, base: usize, page: PagedBacking) -> Result<()> {
    let (image, side, mips) = (page.image, page.side, page.mips);
    ensure!(
        !rec.dynamic_rendering
            && side != 0
            && side % 8 == 0
            && (1..=MAX_MIPS).contains(&mips)
            && side >> (mips - 1) != 0,
        "invalid terrain clear recording"
    );
    let package = Arc::new(Dispatch::new(rec.device, Some(page))?);
    let infos: Vec<_> = package
        .view
        .iter()
        .map(|&v| {
            vk::DescriptorImageInfo::default()
                .image_view(v)
                .image_layout(vk::ImageLayout::GENERAL)
        })
        .collect();
    let writes: Vec<_> = infos
        .iter()
        .enumerate()
        .map(|(i, info)| {
            vk::WriteDescriptorSet::default()
                .dst_set(package.set)
                .dst_binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .image_info(std::slice::from_ref(info))
        })
        .collect();
    unsafe { rec.device.update_descriptor_sets(&writes, &[]) };
    let binding = NativeBinding::Image {
        owner: "row181-terrain-clear", dimensions: (mips, 1),
        role: ImageRole::Sampled,
        image,
        view: package.view[0],
        format: vk::Format::R16_UINT,
        extent: vk::Extent3D {
            width: side,
            height: side,
            depth: 1,
        },
        usage: vk::ImageUsageFlags::STORAGE,
        range: color(0).level_count(mips),
        clear: None,
        lease: package.clone(),
    };
    chokes::use_image(rec, base, &binding, ImageUse::ComputeStorageWrite)?;
    package.issue(rec, side, [side / 8, side / 8, mips])?;
    Ok(())
}

fn grid_slot(rotation: &std::sync::atomic::AtomicU32, epoch: u32, slots: usize) -> usize {
    use std::sync::atomic::Ordering::{Relaxed, SeqCst};
    let word = rotation.load(Relaxed);
    // E6AA/E6EB normalize a stale tagged index with one CAS. Even on a
    // lost CAS the original invocation uses its locally computed remainder.
    if word & 0x8000_0000 != 0 && ((epoch << 4) ^ word) & 0x7fff_fff0 != 0 {
        let next = ((word.wrapping_add(1) & 15) as usize) % slots;
        let _ = rotation.compare_exchange(word, next as u32, SeqCst, SeqCst);
        next
    } else {
        ((word & 15) as usize) % slots
    }
}

pub(super) fn trace_recorded(
    site: u32,
    tag: &'static str,
    ctx: usize,
    frame: u64,
    side: u32,
    mips: u32,
) {
    use crate::startup_witness_trace::{emit, enabled, first, tid};
    // One first recording per site. This is not a GPU execution receipt.
    if enabled() && first(tag, u64::from(site)) {
        let tid = tid();
        emit(
            "g6",
            site,
            tag,
            format_args!("tid={tid:x} ctx={ctx:#x} generation={frame} side={side} mips={mips} recorded=1"),
        );
    }
}

unsafe fn route(image: usize, ctx: usize, clear: bool) -> Result<u32> {
    if clear && unsafe { cell::<u8>(image, PENDING) } != 1 {
        return Ok(STOCK);
    }
    let page = if clear {
        terrain::terrain_paged_backing(image)?
    } else {
        None
    };
    let shell = if clear {
        0
    } else {
        unsafe { cell::<usize>(image, GRID) }
    };
    let grid = if clear {
        None
    } else {
        terrain::terrain_grid_ranges(image, shell)?
    };
    let table = if clear {
        None
    } else {
        let record = unsafe { cell::<usize>(image, TABLE) };
        if record == 0 {
            None
        } else {
            unsafe { super::startup_row181_terrain_consumers::binding(image, record) }?
        }
    };
    if page.is_none() && grid.is_none() && table.is_none() {
        if clear {
            let effect = unsafe { cell::<usize>(image, 0x0C36_C310) };
            ensure!(
                crate::startup_output::startup_row180_passtables::owned_effect_name(image, effect)
                    .is_none(),
                "pending terrain clear has a native effect but no live paged backing"
            );
        } else {
            ensure!(
                terrain::skylinevice_row181_rest_terrain_selectors(image) == 0,
                "native terrain setup is missing both BA50 and BA60 publications"
            );
        }
        return Ok(STOCK);
    }
    let side = unsafe { cell::<u32>(image, SIDE) };
    let mips = unsafe { cell::<u32>(image, MIPS) };
    if !clear && mips == 0 {
        // A781 dispatches M groups in Z. There is no GPU work when M is
        // zero, but replay would still read the native console-null aliases.
        return Ok(DEFER);
    }
    let ctx = if ctx != 0 {
        ctx
    } else {
        unsafe { guest_thread_context(image) }.1
    };
    ensure!(
        ctx != 0 && unsafe { get::<u32>(ctx + 0x1e690) } == 0,
        "terrain compute has pending deferred work or no guest context"
    );
    let record = RECORDER
        .get()
        .context("terrain compute has no active recorder")?;
    if let Some(page) = page {
        ensure!(
            unsafe { cell::<u8>(image, PENDING) } == 1,
            "terrain clear pending byte changed"
        );
        let mut once = Some(page);
        ensure!(
            record(image, ctx, &mut |rec| {
                record_clear(rec, image, once.take().context("clear recorder repeated")?)?;
                trace_recorded(sv_core::sym!("WitnessR25WitnessGenTerrainIndirectionClear58") as u32, "terrain_indirection_clear", ctx, rec.frame, side, mips);
                Ok(())
            })?,
            "terrain clear has no owning recording"
        );
    } else {
        let grid = grid.context("native BA60 has no companion BA50 feedback counter")?;
        let NativeBinding::Buffer {
            buffer,
            offset: 0,
            range: TABLE_BYTES,
            shader_offset: 0,
            format: None,
            lease,
            ..
        } = table.context("native BA50 has no live BA60 alias")?
        else {
            anyhow::bail!("terrain compute BA60 is not its full raw range");
        };
        ensure!((shell + 0x50) % 4 == 0, "unaligned terrain rotation word");
        let rotation =
            unsafe { std::sync::atomic::AtomicU32::from_ptr((shell + 0x50) as *mut u32) };
        let slots = if unsafe { get::<u8>(shell + 0x54) } & 8 == 0 {
            3
        } else {
            1
        };
        let epoch = unsafe { cell::<u32>(image, sv_core::sym!("OutputAdvancePresentedFrameImageOperand5")) };
        let sem = unsafe { cell::<u16>(image, SEMANTIC) };
        let slot = 0x39c0 + 8 * usize::from(sem >> 2);
        ensure!(slot < 0x5540, "terrain BA60 semantic slot out of range");
        ensure!(
            record(image, ctx, &mut |rec| {
                // The first resolution is for stock access bookkeeping; the
                // second supplies the descriptor and may observe a newer word.
                grid_slot(rotation, epoch, slots);
                let counter = &grid[grid_slot(rotation, epoch, slots)];
                let mut info = vk::DescriptorBufferInfo::default()
                    .buffer(buffer)
                    .range(TABLE_BYTES);
                let mut hold = lease.clone();
                // Preserve the BA60 CPU publication and dirty lane where the
                // mounted title actually exposes a legacy semantic.
                if sem != 0 {
                    let published = unsafe { cell::<usize>(image, TABLE) };
                    if unsafe { get::<usize>(ctx + slot) } != published {
                        unsafe {
                            put(ctx + slot, published);
                            put(ctx + 0x20, get::<u64>(ctx + 0x20) | (0x10 << (sem & 3)));
                        }
                    }
                    let write = unsafe { page_table_descriptor(image, ctx, 0, 0) }?
                        .context("BA60 slot did not resolve")?;
                    let DescriptorResource::Buffer(b) = write.resource else {
                        anyhow::bail!("BA60 is not storage")
                    };
                    ensure!(
                        b.buffer == buffer && b.offset == 0 && b.range == TABLE_BYTES,
                        "BA60 generation changed during publication"
                    );
                    info = vk::DescriptorBufferInfo::default()
                        .buffer(b.buffer)
                        .offset(b.offset)
                        .range(b.range);
                    hold = b.lease;
                }
                (rec.retain)(hold)?;
                (rec.retain)(Arc::new(counter.clone()))?;
                record_setup(rec, [info, counter.binding()], side, mips)?;
                // A7E8..A856 repeats BA50 access bookkeeping; the buffer
                // barrier already supplies its ordering on this command stream.
                grid_slot(rotation, unsafe { cell::<u32>(image, sv_core::sym!("OutputAdvancePresentedFrameImageOperand5")) }, slots);
                trace_recorded(sv_core::sym!("WitnessR25WitnessGenTerrainFeedbackSetup57") as u32, "terrain_feedback_setup", ctx, rec.frame, side, mips);
                Ok(())
            })?,
            "terrain setup has no owning recording"
        );
    }
    unsafe { put(ctx + WORK, 1u8) };
    Ok(NATIVE)
}

/// Exact title cuts: setup (0, live ctx) and pending indirection clear (1, TLS).
/// Clear failures do not trap on the phase/pending byte; retry keeps it set.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_terrain_compute(
    image: usize,
    ctx: usize,
    mode: u32,
) -> u32 {
    if mode > 1 {
        return STOCK;
    }
    let clear = mode == 1;
    // A781 passes M directly as groupCountZ; no STOP on an empty dispatch.
    let nonempty_setup = !clear && unsafe { cell::<u32>(image, MIPS) } != 0;
    match std::panic::catch_unwind(|| unsafe { route(image, ctx, clear) }) {
        Ok(Ok(status)) => status,
        result => {
            if let Ok(Err(err)) = result {
                eprintln!("[arena] terrain compute {mode}: {err:#}");
            } else {
                eprintln!("[arena] terrain compute {mode} panic");
            }
            if nonempty_setup { STOP } else { DEFER }
        }
    }
}

#[cfg(test)]
mod prebuild_tests {
    use super::*;

    #[test]
    #[ignore = "requires a Vulkan device and the local retail shaders.rpf"]
    fn creates_verified_terrain_bank_before_lookup() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_one};
        use std::io::{Read, Seek, SeekFrom};
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else { return Ok(()) };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let p = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: p,
                opened_path: p,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        let setup =
            EffectReadiness::build_for_effect(db.clone(), false, "terrain_virtual_texture")?;
        let clear = EffectReadiness::build_for_effect(db, false, "terrain_indirection_texture")?;
        let programs = select_programs(&setup, &clear)?;
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let result = (|| -> Result<()> {
            let (physical, family) = unsafe { instance.enumerate_physical_devices()? }
                .into_iter()
                .find_map(|p| {
                    let format = unsafe {
                        instance.get_physical_device_format_properties(p, vk::Format::R16_UINT)
                    };
                    let limits = unsafe { instance.get_physical_device_properties(p) }.limits;
                    if !format
                        .optimal_tiling_features
                        .contains(vk::FormatFeatureFlags::STORAGE_IMAGE)
                        || limits.max_per_stage_descriptor_storage_images < MAX_MIPS
                        || limits.max_descriptor_set_storage_images < MAX_MIPS
                    {
                        return None;
                    }
                    unsafe { instance.get_physical_device_queue_family_properties(p) }
                        .iter()
                        .position(|q| {
                            q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::COMPUTE)
                        })
                        .map(|i| (p, i as u32))
                })
                .context("no device supports all terrain mip variants")?;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )?
            };
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            let result = (|| -> Result<()> {
                let bank = Bank::new(&device, programs, MAX_MIPS, limits.max_compute_work_group_count)?;
                assert_eq!(bank.get(&device, 0)?.ty, vk::DescriptorType::STORAGE_BUFFER);
                for mip in 1..=MAX_MIPS {
                    let a = bank.get(&device, mip)?;
                    assert_eq!(a.ty, vk::DescriptorType::STORAGE_IMAGE);
                    assert_eq!(a.count, mip);
                    assert!(Arc::ptr_eq(&a, &bank.get(&device, mip)?));
                }
                assert!(bank.get(&device, MAX_MIPS + 1).is_err());
                Ok(())
            })();
            unsafe { device.destroy_device(None) };
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
