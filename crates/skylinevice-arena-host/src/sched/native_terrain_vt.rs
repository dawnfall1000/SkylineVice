//! r425: native terrain virtual-texture owner, stages 0 and 1 of
//! `docs/engine/native-renderer-spec/S7-terrain/spec.md`.
//!
//! `UpdateTerrainVirtualTextureState` 0354A0F0 (job type 33 body, GAME-CORE, runs stock) has its
//! renderer work inlined. Its renderer blocks are cut at boundaries verified by static liveness
//! (`target/wk-r425-terrain/handoff.md`, `r425_live.py`); the game-core CPU blocks between them run
//! stock. Installer: `tools/title-startup/installers/sched/attach_ps5_terrain_vt_cut.py`.
//!
//! | block | cut -> rejoin | native action | title-visible stores replayed |
//! |---|---|---|---|
//! | W | `0354A300 call 03745390` -> 0354A305 | BC1 of the keyed clear colour `09ABCB70` copied over the cells stock fills in the three texfamily atlases `0C36BA08/10/18` | `0C373100 := 1` |
//! | W tail | `0354A323 jmp 06445EB0` -> caller | CS_ClearPageFeedback (FXDB 2687) 31x17x1 on the feedback image `0C36BA48` | none |
//! | F | `0354A3AF` -> `0354B0D7` | empty request set: ring advance, lock cursor, zero grid, then the 06445EB0 clear | ring `+0x50`, `+0x40+4i`, lock cursor `+0x4C`, `g_terrainFeedbackGridCpu` (2048 B) |
//! | A | `0354B270` -> `0354B59E` / `0354D2F4` | none (resource-access bookkeeping is context tracking) | none (thunk only) |
//! | P+C | `0354BC2E` -> `0354D2F4` | named refusal (stage 2) | none performed |
//! | I+E | `0354D2FD` -> `0354E68B` | pending clear (CS_ClearIndirection), remap and update batches (FXDB 2691..2694) | `0C36C2C0 := 0` after the clear |
//!
//! Resources are the existing native owners of the engine objects (texfamily images resolved as
//! `startup_row181_rest.rs` does); stock `0643E0C0` already published their T32 heap indices into
//! `C36F560/C36F570`. Nothing here creates a resource or a descriptor slot.
//!
//! Recording: render jobs drain on the renderer worker (r372). The cuts record on the frame owner's
//! active recording (`begin_job_frame_recording`, then the context-free reader recorder); no render
//! scope spans guest code, so the recording handed to the passes is marked scope-free. With no
//! recording available the GPU part is skipped and logged once, and no title store that claims it
//! (`0C373100`, `0C36C2C0`) is made, so the stock gate retries on the next frame.

use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, Lease, NativeBinding, Recording};
use crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context;
use crate::startup_row181_rest::{BcRoot, terrain_bc_root};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
/// `g_terrainWarmupDoneByte`: zeroed by `0643E0C0`, set by the end of `RunTerrainWarmup 03745390`.
const WARMUP_DONE: usize = 0x0C37_3100;
/// Keyed clear colour of the three page-source targets (`0643D8A0`, xmmword `09ABCB70` = (1,0,1,1)).
const CLEAR_COLOUR: usize = 0x09AB_CB70;
const BC_CELLS: [usize; 3] = [0x0C36_BA08, 0x0C36_BA10, 0x0C36_BA18];
/// Feedback image view record (`C36BA48[0]`), R32_UINT 240x135 (`0643D8A0`, format byte 0x2A).
const FEEDBACK_VIEW: usize = 0x0C36_BA48;
/// The feedback view format: the lowering's component type and typed storage format follow it (AA3c).
const FEEDBACK_FORMAT: vk::Format = vk::Format::R32_UINT;
/// Typed-buffer-triple ring shell (`025D3360(shell, 2, 0x200, 4, 2, ...)`, flags `+0x54 = 2`).
const RING_SHELL: usize = 0x0C36_BA50;
/// `g_terrainFeedbackGridCpu`: 512 x u32, requests in [0..511), count in [511] (`0C36C264`).
const GRID_CPU: usize = 0x0C36_BA68;
const GRID_BYTES: usize = 0x800;
/// `RendererFrameEpoch` read at 0354AF1D / 0354E6AA.
const EPOCH: usize = 0x0E7B_B964;
/// Serial word `E7C53BC`; secondary threads (`[fs:0-0xF0] & 6`) read through the pointer `E7C53C8`.
const SERIAL: usize = 0x0E7C_53BC;
const SERIAL_POINTER: usize = 0x0E7C_53C8;
const TLS_THREAD_FLAGS: usize = 0xF0;
/// Technique selector byte of the feedback technique (hash 0xF435A83B, ordinal 1).
const FEEDBACK_SELECTOR: usize = 0x0C36_C299;
/// `g_terrainIndirectionClearPending` (0354D30E test, 0354D6C6 store).
const CLEAR_PENDING: usize = 0x0C36_C2C0;
/// Batch block `xmmword_C35A0B0`: remap batches at `+0x14288 + 0x808*[E6B6FEC]` (0354D6CD..D6FB),
/// update batches at `+0x12278 + 0x1008*[C36C324]` (0354E104..E12E); count at batch+4, data at +8.
const BATCHES: usize = 0x0C35_A0B0;
const REMAP_INDEX: usize = 0x0E6B_6FEC;
const REMAP_BATCH: usize = 0x14288;
const REMAP_STRIDE: usize = 0x808;
const UPDATE_INDEX: usize = 0x0C36_C324;
const UPDATE_BATCH: usize = 0x12278;
const UPDATE_STRIDE: usize = 0x1008;
/// Page cell edge of the warm-up copy loop (03745390: `N = root0.width / 264`, N x N cells).
const PAGE_TEXELS: u32 = 264;
/// 06445EB0 dispatch dimensions (0644610D..0644611A).
const FEEDBACK_CLEAR_GROUPS: [u32; 3] = [31, 17, 1];
const FEEDBACK_EFFECT: &str = "terrain_virtual_texture";
const FEEDBACK_TECHNIQUE: u32 = 0xF435_A83B;
const OK: u32 = 0;
const STOP: u32 = 2;

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}
unsafe fn wr<T>(address: usize, value: T) {
    unsafe { (address as *mut T).write_unaligned(value) }
}
fn title(image: usize, va: usize) -> usize {
    image + SHIFT + va
}

fn note(site: &'static str, describe: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once(site, 0, || format!("SkylineVice terrain VT: {}", describe()));
}

fn status(what: &'static str, result: std::thread::Result<Result<u32>>) -> u32 {
    match result {
        Ok(Ok(code)) => code,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::log_now(&format!("SkylineVice terrain VT: {what} refused: {error:#}"));
            STOP
        }
        Err(_) => {
            sv_core::startup_guard_log::log_now(&format!("SkylineVice terrain VT: {what} panicked"));
            STOP
        }
    }
}

// ------------------------------------------------------------------ GPU-free contracts

/// BC1 block of a constant opaque colour: color0 = color1 = RGB565(colour), all indices 0, which
/// decodes to color0 in both BC1 modes. Refuses colours RGB565 cannot carry exactly (the stock
/// compressor's output would then be an approximation this block does not reproduce).
pub(crate) fn bc1_constant_block(colour: [f32; 4]) -> Result<[u8; 8]> {
    ensure!(colour[3] == 1.0, "BC1 warm-up colour {colour:?} is not opaque");
    let quantize = |v: f32, max: u32| -> Result<u32> {
        let q = (v.clamp(0.0, 1.0) * max as f32).round() as u32;
        ensure!((q as f32 / max as f32 - v).abs() < 1e-6, "channel {v} is not exact in RGB565");
        Ok(q)
    };
    let c = (quantize(colour[0], 31)? << 11) | (quantize(colour[1], 63)? << 5) | quantize(colour[2], 31)?;
    let [lo, hi] = (c as u16).to_le_bytes();
    Ok([lo, hi, lo, hi, 0, 0, 0, 0])
}

/// Texel rectangle the warm-up copy loop covers on root 0 (and, through the stock whole-resource
/// copies, on roots 2/4): `N x N` cells of 264 with `N = width / 264`, none when `width < 264`
/// (03745390 tests `u16 [root0+56] >= 0x108`). Clipped to the image (a native copy cannot exceed it).
pub(crate) fn warmup_fill_extent(width: u32, height: u32) -> Option<[u32; 2]> {
    if width < PAGE_TEXELS {
        return None;
    }
    let side = (width / PAGE_TEXELS) * PAGE_TEXELS;
    Some([side.min(width), side.min(height)])
}

/// Ring-state normalization at 0354A3D5/E6AA (repeated at A4CA, A7F6, AE8E, AF19/E832): a tagged
/// state of an older epoch moves to the next slot (CAS), else the slot is `state & 0xF`.
/// Returns `(slot, Some((expected, new)))` when the CAS is issued.
pub(crate) fn ring_slot(state: u32, flags: u32, epoch: u32) -> (u32, Option<(u32, u32)>) {
    let slots = if flags & 8 == 0 { 3 } else { 1 };
    if state & 0x8000_0000 != 0 && ((epoch << 4) ^ state) & 0x7fff_fff0 != 0 {
        let next = (state.wrapping_add(1) & 0xF) % slots;
        (next, Some((state, next)))
    } else {
        (state & 0xF, None)
    }
}

/// State word stored at 0354AF44 / AFA5.
pub(crate) fn ring_state(slot: u32, epoch: u32) -> u32 {
    (epoch << 4) | slot | 0x8000_0000
}

/// `LockRetailDynamicRingSlotForCpu` 0133CA50 for the three-slot ring (`flags & 8 == 0`):
/// `(new read cursor [shell+0x4C], success)`. `stamps` are `[shell+0x40..0x4C)`, `serial` the word
/// the caller's thread reads (see [`SERIAL`]), `secondary` = `[fs:0-0xF0] & 6 != 0` (ready age 4,
/// else 6). A slot is ready when its stamp is odd and `2*serial - stamp + 1 >= age`.
pub(crate) fn lock_cursor(stamps: [u32; 3], cursor: u32, flags: u32, serial: u32, secondary: bool) -> Result<(u32, bool)> {
    ensure!(flags & 8 == 0, "single-slot ring (flags {flags:#x}) lock path is not ported");
    let n = 3u32;
    let age = if secondary { 4 } else { 6 };
    let ready = |stamp: u32| stamp & 1 != 0 && (2u32.wrapping_mul(serial)).wrapping_sub(stamp).wrapping_add(1) >= age;
    let wrap = 0u32.wrapping_sub(6); // -(4*1 + 2)
    let st = |i: u32| stamps[(i % n) as usize];
    let mut ebx = cursor;
    // 0133CA61..CA9C
    let mut r14 = if cursor < wrap { cursor } else { cursor % n };
    r14 = r14.wrapping_add(1);
    let next_stamp = st(r14);
    let cur_stamp = st(cursor);
    // 0133CAC9..CB27: the next slot must be ready, else keep the cursor.
    let mut enter_loop = false;
    if ready(st(r14)) {
        // 0133CB2D..CBB9
        if (next_stamp.wrapping_sub(cur_stamp) as i32) > 0 {
            enter_loop = true;
        } else if !(cur_stamp & 1 != 0 && ready(cur_stamp)) {
            enter_loop = true;
        }
    }
    if enter_loop {
        // 0133CBBF..CC79 (CDC7: wrap)
        let mut r13 = next_stamp;
        loop {
            ebx = r14;
            if r14 >= wrap {
                r14 = ebx % n;
            }
            r14 = r14.wrapping_add(1);
            let s = st(r14);
            if (s.wrapping_sub(r13) as i32) <= 0 || s & 1 == 0 {
                break;
            }
            r13 = s;
            if !ready(s) {
                break;
            }
        }
    }
    // 0133CC7B: store the cursor; 0133CC85..CD3D: success when its slot is ready or flags & 2.
    let success = ready(st(ebx)) || flags & 2 != 0;
    Ok((ebx, success))
}

/// Address of the remap (`remap`) or update batch the I block reads this frame.
pub(crate) fn batch_address(image: usize, remap: bool, index: u32) -> usize {
    let (base, stride) = if remap { (REMAP_BATCH, REMAP_STRIDE) } else { (UPDATE_BATCH, UPDATE_STRIDE) };
    title(image, BATCHES) + base + stride * index as usize
}

// ------------------------------------------------------------------ recording at a cut

fn record_at_cut(image: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool> {
    if unsafe { crate::startup_output::begin_job_frame_recording(image as *mut u8) }?.is_none() {
        return Ok(false);
    }
    chokes::try_with_recording(image, &mut |rec| {
        // The reader recorder reports dynamic rendering as a capability. At these guest cuts no
        // render scope is open (the frame owner never keeps one across guest code).
        let mut cut = Recording {
            device: rec.device,
            command: rec.command,
            frame: rec.frame,
            key: rec.key,
            dynamic_rendering: false,
            retain: &mut *rec.retain,
        };
        work(&mut cut)
    })
}

struct Staging {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}
impl Drop for Staging {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn staging_with(bytes: &[u8]) -> Result<Arc<Staging>> {
    crate::vk_device::with_startup_device(|instance, physical, device| unsafe {
        let buffer = device.create_buffer(
            &vk::BufferCreateInfo::default().size(bytes.len() as u64).usage(vk::BufferUsageFlags::TRANSFER_SRC),
            None,
        )?;
        let req = device.get_buffer_memory_requirements(buffer);
        let props = instance.get_physical_device_memory_properties(physical);
        let wanted = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let Some(index) = (0..props.memory_type_count).find(|&i| {
            req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(wanted)
        }) else {
            device.destroy_buffer(buffer, None);
            bail!("no host-visible coherent memory for the terrain warm-up blocks");
        };
        let memory = match device.allocate_memory(
            &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index),
            None,
        ) {
            Ok(m) => m,
            Err(e) => {
                device.destroy_buffer(buffer, None);
                return Err(e.into());
            }
        };
        let staging = Staging { device: device.clone(), buffer, memory };
        device.bind_buffer_memory(buffer, memory, 0)?;
        let ptr = device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?.cast::<u8>();
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        device.unmap_memory(memory);
        // Host writes before vkQueueSubmit are visible to the transfer (implicit host dependency).
        Ok(Arc::new(staging))
    })
}

fn bc_binding(root: &BcRoot) -> NativeBinding {
    NativeBinding::Image {
        owner: "r425-terrain-vt-warmup", dimensions: (1, 1),
        role: ImageRole::Sampled,
        image: root.image,
        view: vk::ImageView::null(),
        format: root.format,
        extent: root.extent,
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        clear: None,
        lease: Arc::new(root.clone()) as Lease,
    }
}

// ------------------------------------------------------------------ W

unsafe fn warmup(image: usize) -> Result<u32> {
    let mut roots = Vec::new();
    for (which, cell) in BC_CELLS.iter().enumerate() {
        roots.push(
            terrain_bc_root(image, which)?
                .with_context(|| format!("BC page root {cell:08X} has no native texfamily BC1 image"))?,
        );
    }
    let [w, h] = [roots[0].extent.width, roots[0].extent.height];
    ensure!(
        roots.iter().all(|r| r.extent == roots[0].extent && r.format == vk::Format::BC1_RGBA_UNORM_BLOCK),
        "terrain BC page roots differ in extent or format (stock copies root 0 whole into 2 and 4)"
    );
    let colour: [f32; 4] = unsafe { rd(title(image, CLEAR_COLOUR)) };
    let block = bc1_constant_block(colour)?;
    let fill = warmup_fill_extent(w, h);
    let staging = match fill {
        Some([fw, fh]) => {
            let blocks = (fw.div_ceil(4) * fh.div_ceil(4)) as usize;
            Some((staging_with(&block.repeat(blocks))?, [fw, fh], (blocks * 8) as u64))
        }
        None => None,
    };
    let recorded = record_at_cut(image, &mut |rec| {
        let Some((staging, [fw, fh], size)) = &staging else { return Ok(()) };
        (rec.retain)(staging.clone() as Lease)?;
        for root in &roots {
            let binding = bc_binding(root);
            chokes::use_image(rec, image, &binding, ImageUse::TransferDst)?;
            let region = crate::startup_row181_terrain_consumers::bc_copy_region(0, *size, 0, [w, h], [0, 0], [*fw, *fh])?;
            unsafe {
                rec.device.cmd_copy_buffer_to_image(
                    rec.command,
                    staging.buffer,
                    root.image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[region],
                )
            };
            // 03745390 ends with bookkeeping 129 on the three roots: sampled by the main view.
            chokes::use_image(rec, image, &binding, ImageUse::Sampled)?;
        }
        Ok(())
    })?;
    if !recorded {
        note("warmup-no-recording", || "warm-up has no active frame recording; 0C373100 stays 0 (retried next frame)".into());
        return Ok(OK);
    }
    unsafe { wr::<u8>(title(image, WARMUP_DONE), 1) };
    note("warmup-done", || {
        format!("warm-up filled atlases {w}x{h} ({fill:?}) with BC1 {block:02X?} of {colour:?}; 0C373100 := 1")
    });
    Ok(OK)
}

/// W: replaces `call RunTerrainWarmup` at 0354A300. 0 = done (or retried), 2 = named refusal.
///
/// # Safety
/// Only the byte-checked 0354A300 thunk calls this, on the title thread running job 33.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_vt_warmup(image: usize) -> u32 {
    status("warm-up (RunTerrainWarmup 03745390)", std::panic::catch_unwind(|| unsafe { warmup(image) }))
}

// ------------------------------------------------------------------ 06445EB0 (CS_ClearPageFeedback)

struct FeedbackClear {
    pipeline: Arc<crate::startup_texture_compression::dispatch::Pipeline>,
    push_bytes: usize,
}
static FEEDBACK_CLEAR: Mutex<Option<Arc<FeedbackClear>>> = Mutex::new(None);

pub(crate) fn retire() -> bool {
    FEEDBACK_CLEAR.lock().unwrap_or_else(|e| e.into_inner()).take().is_some()
}

fn feedback_clear_recipe(selector: u8) -> Result<Arc<FeedbackClear>> {
    if let Some(r) = FEEDBACK_CLEAR.lock().ok().context("feedback clear cache poisoned")?.clone() {
        return Ok(r);
    }
    use sv_shader::{BindingDetail, DescKind, ImageDim, Options, ResourcePath};
    let full = crate::sched::effect_services::full_effects()?;
    let db = full.prepare_effect(FEEDBACK_EFFECT)?;
    let effect = db.effect(FEEDBACK_EFFECT).context("terrain_virtual_texture effect missing")?;
    let bytes = db.catalog().bytes();
    let technique = effect
        .techniques
        .iter()
        .find(|t| crate::startup_effect_db::name_hash(&bytes[t.name.clone()]) == FEEDBACK_TECHNIQUE)
        .context("feedback technique 0xF435A83B missing")?;
    ensure!(
        technique.ordinal == usize::from(selector),
        "feedback selector {selector} is not the technique ordinal {}",
        technique.ordinal
    );
    // 06445FC0: `lea rax, [rsi + 8*rax]` = pass row +0 of the selected technique.
    let pass = effect.pass(technique.ordinal, 0).context("feedback clear pass missing")?;
    let crate::startup_effect_readiness::PassStages::Compute(id) = pass.stages else {
        bail!("feedback clear pass is not compute")
    };
    let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
    ensure!(id.family == 5 && id.ordinal == 2687, "feedback clear stage identity changed ({id:?})");
    let image = ResourcePath::user(0, 0);
    let mut reflection = sv_shader::reflect::ReflectOptions::default();
    // Engine proof: the feedback image is format byte 0x2A = R32_UINT (0643D8A0
    // CreateRetailColorTargetBacking, desc dword 0x8700F0, spec S7 §2.1); the store is integer.
    // AA3c: component and typed storage format follow the bound view format.
    reflection.comp_hints.insert(image.key(), crate::startup_sv_pixel_binding::binder::format_component(FEEDBACK_FORMAT));
    if let Some(storage) = crate::startup_sv_pixel_binding::binder::storage_image_format(FEEDBACK_FORMAT) {
        reflection.storage_formats.insert(image.key(), storage);
    }
    let lower = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input, &Options::default(), &reflection, Default::default(),
    )?;
    ensure!(
        lower.required_subgroup_size.is_none() && lower.workgroup == Some([8, 8, 1]),
        "feedback clear wave policy or group dimensions changed"
    );
    let d = &lower.descriptors;
    ensure!(
        d.len() == 1
            && d[0].set == 0
            && d[0].binding == 0
            && d[0].kind == (DescKind::StorageImage { dim: ImageDim::D2, arrayed: false, comp: crate::startup_sv_pixel_binding::binder::format_component(FEEDBACK_FORMAT) })
            && d[0].source == image
            && d[0].writable
            && d[0].detail == BindingDetail::Single,
        "feedback clear descriptor provenance changed: {d:?}"
    );
    // Only the USER[0] table pointer may reach the push block; the table itself is the binding.
    ensure!(
        lower.push.fields.iter().all(|f| f.name == "user") && lower.push.dwords <= 2,
        "feedback clear push ABI changed: {:?}",
        lower.push
    );
    let pipeline = crate::startup_texture_compression::dispatch::create_pipeline(
        &lower, &[vk::DescriptorType::STORAGE_IMAGE], false,
    )?;
    let recipe = Arc::new(FeedbackClear { pipeline, push_bytes: (lower.push.dwords * 4) as usize });
    Ok(FEEDBACK_CLEAR.lock().ok().context("feedback clear cache poisoned")?.get_or_insert(recipe).clone())
}

struct ClearPackage {
    device: Device,
    pool: vk::DescriptorPool,
    view: vk::ImageView,
    _recipe: Arc<FeedbackClear>,
    _source: Lease,
}
impl Drop for ClearPackage {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_image_view(self.view, None);
        }
    }
}

unsafe fn clear_feedback(image: usize) -> Result<u32> {
    let record = unsafe { rd::<usize>(title(image, FEEDBACK_VIEW)) };
    let source = unsafe { crate::startup_row181_terrain_consumers::binding(image, record) }?
        .context("feedback image 0C36BA48 is not native")?;
    let NativeBinding::Image { image: handle, format, extent, usage, range, dimensions, lease, .. } = source.clone() else {
        bail!("feedback image 0C36BA48 is a buffer")
    };
    ensure!(
        format == FEEDBACK_FORMAT
            && extent.width == 240
            && extent.height == 135
            && range.level_count == 1
            && range.layer_count == 1
            && usage.contains(vk::ImageUsageFlags::STORAGE),
        "feedback image is not the 240x135 R32_UINT storage target ({format:?} {extent:?} {usage:?})"
    );
    let selector = unsafe { rd::<u8>(title(image, FEEDBACK_SELECTOR)) };
    let recipe = feedback_clear_recipe(selector)?;
    let recorded = record_at_cut(image, &mut |rec| {
        let p = &recipe.pipeline;
        ensure!(rec.device.handle() == p.device.handle(), "feedback clear device changed");
        let device = rec.device;
        let mut usage_info = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
        let view = unsafe {
            device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(handle)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(FEEDBACK_FORMAT)
                    .subresource_range(range)
                    .push_next(&mut usage_info),
                None,
            )
        }?;
        let sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_IMAGE).descriptor_count(1)];
        let pool = match unsafe {
            device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None)
        } {
            Ok(pool) => pool,
            Err(e) => {
                unsafe { device.destroy_image_view(view, None) };
                return Err(e.into());
            }
        };
        let package = Arc::new(ClearPackage {
            device: device.clone(),
            pool,
            view,
            _recipe: recipe.clone(),
            _source: lease.clone(),
        });
        let layouts = [p.descriptors];
        let set = unsafe {
            device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts))?
        }[0];
        let info = vk::DescriptorImageInfo::default().image_view(view).image_layout(vk::ImageLayout::GENERAL);
        unsafe {
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                    .image_info(std::slice::from_ref(&info))],
                &[],
            )
        };
        let target = NativeBinding::Image {
            owner: "r425-terrain-vt-feedback-clear", dimensions: dimensions,
            role: ImageRole::Sampled,
            image: handle,
            view,
            format,
            extent,
            usage,
            range,
            clear: None,
            lease: package.clone() as Lease,
        };
        // Barrier from the image's last tracked use (main-view UAV writes, CS reads); the write
        // stays in the tracker for the next reader.
        chokes::use_image(rec, image, &target, ImageUse::ComputeStorageWrite)?;
        (rec.retain)(package.clone() as Lease)?;
        let [x, y, z] = FEEDBACK_CLEAR_GROUPS;
        unsafe {
            device.cmd_bind_pipeline(rec.command, vk::PipelineBindPoint::COMPUTE, p.pipeline);
            device.cmd_bind_descriptor_sets(rec.command, vk::PipelineBindPoint::COMPUTE, p.layout, 0, &[set], &[]);
            if recipe.push_bytes != 0 {
                device.cmd_push_constants(rec.command, p.layout, vk::ShaderStageFlags::COMPUTE, 0, &vec![0u8; recipe.push_bytes]);
            }
            device.cmd_dispatch(rec.command, x, y, z);
        }
        Ok(())
    })?;
    if recorded {
        note("feedback-clear", || "CS_ClearPageFeedback 2687 recorded (31x17x1) on 0C36BA48".into());
    } else {
        note("feedback-clear-no-recording", || "feedback clear has no active frame recording; skipped".into());
    }
    Ok(OK)
}

/// W tail: replaces `jmp sub_6445EB0` at 0354A323 (returns to 0354A0F0's caller).
///
/// # Safety
/// Only the byte-checked 0354A323 thunk calls this, on the title thread running job 33.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_vt_clear_feedback(image: usize) -> u32 {
    status("feedback clear (06445EB0)", std::panic::catch_unwind(|| unsafe { clear_feedback(image) }))
}

// ------------------------------------------------------------------ F

struct ThreadSerial {
    serial: u32,
    secondary: bool,
}

unsafe fn thread_serial(image: usize) -> Result<ThreadSerial> {
    let (tls, _) = unsafe { guest_thread_context(image) };
    ensure!(tls != 0, "renderer feedback without guest TLS");
    let secondary = unsafe { rd::<u32>(tls - TLS_THREAD_FLAGS) } & 6 != 0;
    let serial = if secondary {
        let pointer = unsafe { rd::<usize>(title(image, SERIAL_POINTER)) };
        ensure!(pointer != 0, "application root serial pointer E7C53C8 is null");
        unsafe { rd::<u32>(pointer) }
    } else {
        unsafe { rd::<u32>(title(image, SERIAL)) }
    };
    Ok(ThreadSerial { serial, secondary })
}

/// 0643AA30 and 0354AF44 share the epoch and thread-selected stamp clock.
/// The caller must be on the guest renderer thread with its live mapped image.
pub(crate) unsafe fn feedback_clock(image: usize) -> Result<(u32, u32, bool)> {
    let epoch = unsafe { rd::<u32>(title(image, EPOCH)) };
    let thread = unsafe { thread_serial(image)? };
    Ok((epoch, thread.serial, thread.secondary))
}

unsafe fn feedback(image: usize) -> Result<u32> {
    let shell = unsafe { rd::<usize>(title(image, RING_SHELL)) };
    ensure!(shell != 0 && shell % 4 == 0, "terrain feedback ring shell 0C36BA50 is {shell:#x}");
    let flags = unsafe { rd::<u32>(shell + 0x54) };
    let thread = unsafe { thread_serial(image) }?;
    // GPU-1 binds (0354A3BE..0354AE19): with an empty request set nothing is dispatched; their
    // only title-visible effect is the ring normalization (first CAS) repeated before the store.
    let state = unsafe { AtomicU32::from_ptr((shell + 0x50) as *mut u32) };
    let epoch = unsafe { rd::<u32>(title(image, EPOCH)) };
    let normalize = || {
        let (slot, cas) = ring_slot(state.load(Ordering::SeqCst), flags, epoch);
        if let Some((old, new)) = cas {
            let _ = state.compare_exchange(old, new, Ordering::SeqCst, Ordering::SeqCst);
        }
        slot
    };
    normalize(); // 0354A3D5
    let slot = normalize(); // 0354AF19
    // 0354AF44 / AFDB: state, then the slot's serial stamp. (flags & 8 would add a context flush.)
    state.store(ring_state(slot, epoch), Ordering::SeqCst);
    unsafe { wr::<u32>(shell + 0x40 + 4 * slot as usize, thread.serial.wrapping_mul(2).wrapping_add(1)) };
    // 0354B085 LockRetailDynamicRingSlotForCpu: the read cursor is title-visible.
    let stamps: [u32; 3] = unsafe { rd(shell + 0x40) };
    let cursor = unsafe { rd::<u32>(shell + 0x4C) };
    let (cursor, locked) = lock_cursor(stamps, cursor, flags, thread.serial, thread.secondary)?;
    unsafe { wr::<u32>(shell + 0x4C, cursor) };
    if locked {
        // 0354B0BE memcpy of the locked slot: the list of an empty feedback image (count 0).
        unsafe { std::ptr::write_bytes(title(image, GRID_CPU) as *mut u8, 0, GRID_BYTES) };
    }
    note("feedback", || format!("feedback block native with an empty request set (slot {slot}, cursor {cursor}, locked {locked})"));
    // 0354B0D2 call 06445EB0.
    unsafe { clear_feedback(image) }
}

/// F: block 0354A3AF..0354B0D7 (GPU-1, ring advance, readback, feedback clear).
///
/// # Safety
/// Only the byte-checked 0354A3AF thunk calls this, on the title thread running job 33.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_vt_feedback(image: usize) -> u32 {
    status("feedback block (0354A3AF..0354B0D7)", std::panic::catch_unwind(|| unsafe { feedback(image) }))
}

// ------------------------------------------------------------------ P + C

/// P+C: block 0354BC2E..0354D2F4 with `count = [C36B91C]` selected pages. Stage 2 (page render
/// with PS_VirtualTextureWrite 6100, BC1 compress, atlas copies) is not native: named refusal,
/// the block is skipped and the stock path continues at the indirection block.
///
/// # Safety
/// Only the byte-checked 0354BC2E thunk calls this.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_vt_pages_refused(_image: usize, count: u32) -> u32 {
    sv_core::startup_guard_log::observe_once("r425-terrain-vt-pages", u64::from(count.min(26)), || {
        format!(
            "SkylineVice terrain VT: refused page render/compress for {count} selected page(s) (stage 2: \
             PS_VirtualTextureWrite 6100 and the BC1 compress/copy are not native); block 0354BC2E..0354D2EF skipped"
        )
    });
    OK
}

// ------------------------------------------------------------------ I + E

unsafe fn indirection(image: usize) -> Result<u32> {
    if unsafe { crate::startup_output::begin_job_frame_recording(image as *mut u8) }?.is_none() {
        note("indirection-no-recording", || "indirection block has no active frame recording; pending clear kept, batches skipped".into());
        return Ok(OK);
    }
    // 0354D30E: pending clear, then 0354D6C6 `g_terrainIndirectionClearPending := 0`.
    if unsafe { rd::<u8>(title(image, CLEAR_PENDING)) } == 1 {
        let mut cleared = None;
        let recorded = record_at_cut(image, &mut |rec| {
            cleared = crate::startup_row181_terrain_compute::record_pending_clear_at_cut(rec, image)?;
            Ok(())
        })?;
        let (side, mips) = cleared
            .filter(|_| recorded)
            .context("pending indirection clear: 0C36C2D0 has no native paged backing")?;
        unsafe { wr::<u8>(title(image, CLEAR_PENDING), 0) };
        note("indirection-clear", || format!("pending indirection clear recorded ({side}x{side}, {mips} mips); 0C36C2C0 := 0"));
    }
    // 0354D6CD..: remap batch of the update thread's buffer; 0354E104..: update records.
    for remap in [true, false] {
        let index = unsafe { rd::<u32>(title(image, if remap { REMAP_INDEX } else { UPDATE_INDEX })) };
        let batch = batch_address(image, remap, index);
        let count = unsafe { rd::<u32>(batch + 4) };
        if count == 0 {
            continue;
        }
        let recorded = unsafe {
            crate::startup_row181_terrain_compute::indirection_batch_at_cut(image, batch, count, remap, &mut |work| {
                record_at_cut(image, work)
            })
        }?;
        ensure!(recorded, "indirection batch lost its frame recording");
        let kind = if remap { "remap" } else { "update" };
        sv_core::startup_guard_log::observe_once("r425-terrain-vt-indirection", u64::from(remap), || {
            format!("SkylineVice terrain VT: indirection {kind} batch of {count} recorded (FXDB 2691..2694)")
        });
    }
    Ok(OK)
}

/// I+E: block 0354D2FD..0354E68B after `BindRetailRotatingFrameConstantRows(ctx, 54)` (the thunk
/// calls that native entry first). `FlushRenderPhaseFrameConstants` 0354E686 has no title store.
///
/// # Safety
/// Only the byte-checked 0354D2FD thunk calls this, on the title thread running job 33.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_vt_indirection(image: usize) -> u32 {
    status("indirection block (0354D2FD..0354E68B)", std::panic::catch_unwind(|| unsafe { indirection(image) }))
}

#[cfg(test)]
#[path = "native_terrain_vt_tests.rs"]
mod tests;
