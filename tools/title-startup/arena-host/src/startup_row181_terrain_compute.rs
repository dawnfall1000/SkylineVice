//! Two terrain compute passes at the engine selection boundary. Neither path
//! consumes an AGC descriptor or a token-derived bindless index.
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::startup_reader_deferred::{
    DeferredRecorder, guest_thread_context,
};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use crate::startup_reader_draws::DescriptorResource;
use crate::startup_row181_rest::{self as terrain, PagedImage};
use crate::startup_row181_terrain_copy::page_table_descriptor;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, OnceLock};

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
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
// Native but not recorded. Do not mark work or clear the pending byte.
const DEFER: u32 = 3;
const STOP: u32 = 2;

static RECORDER: OnceLock<DeferredRecorder> = OnceLock::new();
static PROGRAMS: OnceLock<Programs> = OnceLock::new();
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
pub(crate) fn register_programs(
    virtual_texture: &EffectReadiness,
    indirection: &EffectReadiness,
) -> Result<()> {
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
    let p = Programs {
        setup: resolve(
            virtual_texture,
            "terrain_virtual_texture",
            0xf435_a83b,
            1,
            "terrain_virtual_texture:CS_ClearFeedbackSetup_a61cfee3_Wrapped",
            0x56fb_549f_80f8_ed4d,
        )?,
        clear: resolve(
            indirection,
            "terrain_indirection_texture",
            0x2971_3f23,
            0,
            "terrain_indirection_texture:CS_ClearIndirection_4ae24fe1_Wrapped",
            0x253e_892c_bac9_6fee,
        )?,
    };
    let _ = PROGRAMS.set(p); // idempotent for the same two verified programs
    Ok(())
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

fn lower(clear: bool, side: u32, mips: u32, wg: [u16; 3]) -> Vec<u32> {
    let mut s = Spv {
        top: vec![],
        ann: vec![],
        decl: vec![],
        body: vec![],
        next: 1,
    };
    op(&mut s.top, 17, &[1]); // Shader
    if clear {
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
    let strong_side = s.constant(uint, side);
    op(&mut s.body, 54, &[void, entry, 0, fun]);
    let block = s.id();
    op(&mut s.body, 248, &[block]);
    let xyz = s.value(61, v3, &[gid]);
    let x = s.value(81, uint, &[xyz, 0]);
    let y = s.value(81, uint, &[xyz, 1]);
    let z = s.value(81, uint, &[xyz, 2]);
    if clear {
        let img = s.decl(25, &[uint, 1, 0, 0, 0, 2, 38]); // 2D R16ui storage image
        let p_img = s.decl(32, &[0, img]);
        let fifteen = s.constant(uint, 15);
        let texel = s.value(80, v4, &[fifteen, zero, zero, zero]);
        let coord = s.value(80, v2, &[x, y]);
        // Retail constants are (0,0,side,0). The offsets divided by 2^z
        // are zero; nonzero offsets belong to other variations, not this cut.
        for mip in 0..mips {
            let index = s.constant(uint, mip);
            let extent = s.constant(uint, side >> mip);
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
        let mip_count = s.constant(uint, mips);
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

// The command's fence owns the descriptor sets, views and their image root.
// A fresh package avoids descriptor updates to a previous submission in flight.
struct Dispatch {
    device: Device,
    view: Vec<vk::ImageView>,
    shader: vk::ShaderModule,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pool: vk::DescriptorPool,
    pipeline: vk::Pipeline,
    set: vk::DescriptorSet,
    _paged: Option<PagedImage>,
}
impl Drop for Dispatch {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_shader_module(self.shader, None);
            for view in self.view.drain(..) {
                self.device.destroy_image_view(view, None);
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
    fn new(
        device: &Device,
        paged: Option<PagedImage>,
        side: u32,
        mips: u32,
        wg: [u16; 3],
    ) -> Result<Self> {
        let mut a = Self {
            device: device.clone(),
            view: vec![],
            shader: vk::ShaderModule::null(),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pool: vk::DescriptorPool::null(),
            pipeline: vk::Pipeline::null(),
            set: vk::DescriptorSet::null(),
            _paged: paged,
        };
        let (ty, count) = if let Some(page) = &a._paged {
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
            (vk::DescriptorType::STORAGE_IMAGE, mips)
        } else {
            (vk::DescriptorType::STORAGE_BUFFER, 2)
        };
        let code = lower(!a.view.is_empty(), side, mips, wg);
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
            a.shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            a.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let layouts = [a.set_layout];
            a.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts),
                None,
            )?;
            let sizes = [vk::DescriptorPoolSize::default()
                .ty(ty)
                .descriptor_count(count)];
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
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(a.shader)
                .name(c"main");
            a.pipeline = match device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(a.layout)],
                None,
            ) {
                Ok(v) => v[0],
                Err((partial, e)) => {
                    for p in partial {
                        device.destroy_pipeline(p, None);
                    }
                    return Err(e.into());
                }
            };
        }
        Ok(a)
    }
    fn issue(&self, rec: &Recording<'_>, groups: [u32; 3]) {
        unsafe {
            rec.device.cmd_bind_pipeline(
                rec.command,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline,
            );
            rec.device.cmd_bind_descriptor_sets(
                rec.command,
                vk::PipelineBindPoint::COMPUTE,
                self.layout,
                0,
                &[self.set],
                &[],
            );
            rec.device
                .cmd_dispatch(rec.command, groups[0], groups[1], groups[2]);
        }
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
    wg: [u16; 3],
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
    let package = Arc::new(Dispatch::new(rec.device, None, side, mips, wg)?);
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
    (rec.retain)(package.clone())?;
    barrier(rec, &buffers, true);
    package.issue(rec, [side / 8 + 1, side / 8 + 1, mips]);
    barrier(rec, &buffers, false);
    Ok(())
}
fn record_clear(
    rec: &mut Recording<'_>,
    base: usize,
    page: PagedImage,
    wg: [u16; 3],
) -> Result<()> {
    let (image, side, mips) = (page.image, page.side, page.mips);
    ensure!(
        !rec.dynamic_rendering
            && side != 0
            && side % 8 == 0
            && (1..=MAX_MIPS).contains(&mips)
            && side >> (mips - 1) != 0,
        "invalid terrain clear recording"
    );
    let package = Arc::new(Dispatch::new(rec.device, Some(page), side, mips, wg)?);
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
        owner: "row181-terrain-clear",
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
    package.issue(rec, [side / 8, side / 8, mips]);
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

unsafe fn route(image: usize, ctx: usize, clear: bool) -> Result<u32> {
    if clear && unsafe { cell::<u8>(image, PENDING) } != 1 {
        return Ok(STOCK);
    }
    let page = if clear {
        terrain::terrain_paged_image(image)?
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
    if PROGRAMS.get().is_none() {
        let db = crate::startup_output::startup_full_effect_mount::full_effects()?;
        let virtual_texture = db.prepare_effect("terrain_virtual_texture")?;
        let indirection = db.prepare_effect("terrain_indirection_texture")?;
        register_programs(&virtual_texture, &indirection)?;
    }
    let programs = PROGRAMS
        .get()
        .context("terrain compute mounted shader not verified")?;
    let record = RECORDER
        .get()
        .context("terrain compute has no active recorder")?;
    if let Some(page) = page {
        ensure!(
            unsafe { cell::<u8>(image, PENDING) } == 1,
            "terrain clear pending byte changed"
        );
        crate::renderer_memory::with_startup_device(|instance, physical, _| {
            let fp = unsafe {
                instance.get_physical_device_format_properties(physical, vk::Format::R16_UINT)
            };
            // StorageImageExtendedFormats is a core SPIR-V capability in Vulkan;
            // the device feature guarantees a format set but is not an enable bit.
            ensure!(
                fp.optimal_tiling_features
                    .contains(vk::FormatFeatureFlags::STORAGE_IMAGE),
                "R16_UINT storage write unsupported"
            );
            Ok(())
        })?;
        let mut once = Some(page);
        ensure!(
            record(image, ctx, &mut |rec| record_clear(
                rec,
                image,
                once.take().context("clear recorder repeated")?,
                programs.clear
            ))?,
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
        let epoch = unsafe { cell::<u32>(image, 0x0e7b_b964) };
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
                record_setup(rec, [info, counter.binding()], side, mips, programs.setup)?;
                // A7E8..A856 repeats BA50 access bookkeeping; the buffer
                // barrier already supplies its ordering on this command stream.
                grid_slot(rotation, unsafe { cell::<u32>(image, 0x0e7b_b964) }, slots);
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
