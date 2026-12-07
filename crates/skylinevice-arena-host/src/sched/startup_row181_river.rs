//! Row 181 river flow-cache tiles (04192660 32-iteration loop) and the water tile images that
//! share the same factory 062C5FB0 (0650C910 -> 0386DBF0 -> 0386F240/0386F860).
//!
//! ONE native image per tile, owned by `startup_prim_texfamily`: stock 062C5FB0 reaches
//! `0386A690` key 0 (062C60C4) -> `01BC7E10` (backing, texfamily) -> `01BC71C0` (aux colour view,
//! texfamily; this record is the "root wrapper" stored in cell+0) and then `01BC9780`
//! (062C6102; the alias, textureview -> texfamily `texture_view_of_native`). This module never
//! creates an image: it *publishes and tracks* the pair per tile cell (`publish_cell`), derives the
//! engine mip count / first-use layout from the backing's own fields, retires alias before root
//! (`retire_cell`, hook 069A0199 for the river), and lowers the console consumers that read the
//! tile (CPU->GPU upload `03CF2A40`, see `capture_upload`). Native objects never enter guest cells.
use crate::vk_device::with_startup_device;
use crate::startup_prim_texfamily::{
    NativeBacking, NativeImage, publish_upload_layout, resolve_backing, resolve_view, tracked_upload_layout,
};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
const SHIFT: usize = 0x10000;
/// ELF cells: owner object (BF1A6A0) and tile table (BF1A6A8).
static OWNER_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RiverOwnerCell"));
static TABLE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RiverTableCell"));
const TILES: usize = 32;
const RECORD: usize = 0x290;
/// Record i is table + i*0x290; root slot +0x278, alias slot +0x280 (069A0199/069A01FC teardown).
const ROOT_SLOT: usize = 0x278;
/// Engine format 0x32 (R8G8_UINT, 16 bit/texel in 09E8DC40[0x31]), 64x64, 1 mip.
const FORMAT_CODE: u8 = 0x32;
const EDGE: u32 = 64;
/// Water tile cells (0386F520 -> BF68980.., 0386F8E0/0386FA30 -> BF6E058..): the two static
/// regions their 062C5FB0 calls publish into. Any other cell is refused by `adopt_water_cell`.
static WATER_CELLS: std::sync::LazyLock<[(usize, usize); 2]> = std::sync::LazyLock::new(|| {
    [
        (
            sv_core::sym!("g_WaterGridState"),
            sv_core::sym!("Row181RiverWaterCells0BF68E00"),
        ),
        (
            sv_core::sym!("g_WaterWaveState"),
            sv_core::sym!("Row181RiverWaterCells0BF6E300"),
        ),
    ]
});

/// Byte footprint the owner class A398EF0 slot +40 (03CF2A30) reports:
/// `u64[owner+360] * u32[owner+37C]` = one slice of mip 0 times layers.
/// Reproduces 03CF2520 for non-block 2D colour formats only; block, depth and 3D formats return
/// None so the stock query keeps answering them.
pub(crate) fn tile_footprint(width: u32, height: u32, code: u8) -> Option<u64> {
    if matches!(code, 0x14 | 0x28 | 0x37 | 0x76) {
        return None;
    }
    let f = crate::vk_formats::engine_format_to_vk(code, 0)?;
    if f.block_extent.width != 1 || f.block_extent.height != 1 || f.block_extent.depth != 1 {
        return None;
    }
    if f.aspect != vk::ImageAspectFlags::COLOR {
        return None;
    }
    Some(u64::from(width) * u64::from(height) * u64::from(f.bytes_per_block))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    /// River flow-cache tile with its table ordinal.
    River(usize),
    /// Water tile published by a 0650C910-ancestry 062C5FB0 call.
    Water,
}

/// First use of a tile, derived only from engine evidence: the backing's usage word
/// (`backing+0x0E`, = 062C5FB0's `flags|0xA8`; bit 0x80 storage/UAV, 0x20 colour target, 0x08
/// sampled), the image description (mips/layers) and the engine clear colour (flags & 0x60).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FirstUse {
    pub layout: vk::ImageLayout,
    pub stages: vk::PipelineStageFlags,
    pub access: vk::AccessFlags,
    pub clear: Option<[f32; 4]>,
    pub range: vk::ImageSubresourceRange,
}

pub(crate) fn first_use_for(
    flags: u16,
    usage: vk::ImageUsageFlags,
    mips: u32,
    layers: u32,
    clear: [f32; 4],
) -> Result<FirstUse> {
    ensure!(
        mips >= 1 && layers >= 1,
        "engine description without mips/layers"
    );
    let (layout, stages, access) = if flags & 0x80 != 0 {
        // State kind 5 of 01BCB3A0 (`a4 & 0x80`): read/write storage.
        ensure!(
            usage.contains(vk::ImageUsageFlags::STORAGE),
            "engine usage 0x80 (storage) but the native image lacks STORAGE"
        );
        (
            vk::ImageLayout::GENERAL,
            vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE,
        )
    } else if flags & 0x20 != 0 && usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
        (
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags::COLOR_ATTACHMENT_READ | vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
        )
    } else {
        ensure!(
            flags & 0x08 != 0,
            "engine usage {flags:#x} has no sampled/target/storage bit"
        );
        (
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags::FRAGMENT_SHADER | vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::AccessFlags::SHADER_READ,
        )
    };
    let clear = if flags & 0x60 != 0 {
        ensure!(
            usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
            "engine clear colour but the native image lacks TRANSFER_DST"
        );
        Some(clear)
    } else {
        None
    };
    Ok(FirstUse {
        layout,
        stages,
        access,
        clear,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(mips)
            .layer_count(layers),
    })
}

struct Tile {
    // Drop order = declaration order: alias lease before the root lease.
    alias: Arc<NativeImage>,
    root: Arc<NativeBacking>,
    alias_view: vk::ImageView,
    family: Family,
    backing: usize,
    first_use: FirstUse,
    initialized: bool,
    pending: Option<Vec<u8>>,
    /// Native CPU half of a linear water tile (see `cpu_view`).
    cpu: Option<CpuView>,
}

/// The engine's CPU view of a linear water tile. Stock derives it as `[[cell]+8]+0x18` (the
/// console address of the backing storage, which a native backing leaves 0) at the eleven
/// derivation sites of `0386F520` / `0386FA30` / `039992A0`; the CPU then clears it
/// (`0386F6EE..0386F840` memsets, `w*h*bpp`) and reads it row-major with pitch `w`
/// (`01158EE0` via the `0386F260` records). One host-visible, host-coherent, persistently mapped
/// Vulkan buffer of exactly mip 0 / layer 0 (`tile_footprint`) per tile, zero-initialised,
/// usable as a transfer source for a later GPU upload. Retired with its tile (republish of the
/// cell or `drain`).
pub(crate) struct CpuView {
    dev: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    ptr: usize,
    bytes: u64,
}
impl Drop for CpuView {
    fn drop(&mut self) {
        unsafe {
            self.dev.unmap_memory(self.memory);
            self.dev.destroy_buffer(self.buffer, None);
            self.dev.free_memory(self.memory, None);
        }
    }
}
impl CpuView {
    fn allocate(bytes: u64) -> Result<Self> {
        ensure!(bytes != 0, "empty CPU view");
        with_startup_device(|instance, physical, dev| unsafe {
            let buffer = dev.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(bytes)
                    .usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let req = dev.get_buffer_memory_requirements(buffer);
            let props = instance.get_physical_device_memory_properties(physical);
            let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let Some(ty) = (0..props.memory_type_count).find(|&k| {
                req.memory_type_bits & (1 << k) != 0
                    && props.memory_types[k as usize].property_flags.contains(want)
            }) else {
                dev.destroy_buffer(buffer, None);
                bail!("no host-coherent memory for the water CPU view");
            };
            let memory = dev
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(ty),
                    None,
                )
                .inspect_err(|_| dev.destroy_buffer(buffer, None))?;
            let fail = |e: vk::Result| {
                dev.destroy_buffer(buffer, None);
                dev.free_memory(memory, None);
                e
            };
            dev.bind_buffer_memory(buffer, memory, 0).map_err(fail)?;
            let p = dev
                .map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
                .map_err(fail)?;
            std::ptr::write_bytes(p.cast::<u8>(), 0, bytes as usize);
            Ok(Self { dev: dev.clone(), buffer, memory, ptr: p as usize, bytes })
        })
    }
}

/// Engine meaning of a CPU-view derivation site (ELF VAs, image-relative after `+SHIFT`).
/// `0386F520` grid: cells BF68C50 + k*0x20, k 0..4 format 0x29 (4 B), k 5..9 format 0x10 (8 B),
/// cleared by `memset([cell+0x10], 0, [BF68BD8]*[BF68BDC]*bpp)`; `0386FA30` wave tiles: cells in
/// BF6E290..BF6E5F0, slot cell+0x10; `039992A0` records (in the 0D84A1C0 object at +0x4413B0 /
/// +0x441318): slot cell+0x18 with `u32 bpp,w,h` at +0x20/+0x24/+0x28.
static GRID_CELLS: std::sync::LazyLock<(usize, usize)> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("g_WaterGridTiles"),
        sv_core::sym!("Row181RiverGridCells0BF68D90"),
    )
});
static GRID_SECOND_FAMILY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RiverGridSecondFamily"));
static GRID_EDGE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_WaterGridEdge"));
static WAVE_CELLS: std::sync::LazyLock<(usize, usize)> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("Row181RiverWaveCells0BF6E290"),
        sv_core::sym!("Row181RiverWaveCells0BF6E5F0"),
    )
});

/// Publish the native CPU view of the water tile at `cell` into `slot`. `Ok(false)`: the
/// backing is not a texfamily native backing (stock derivation replays).
///
/// # Safety
/// `cell` and `slot` must be the guest addresses the audited derivation sites compute.
pub(crate) unsafe fn cpu_view(image: usize, cell: usize, slot: usize) -> Result<bool> {
    ensure!(image != 0 && cell != 0 && cell % 8 == 0, "bad CPU-view cell");
    let elf = cell.wrapping_sub(image + SHIFT);
    let record = slot == cell + 0x18;
    ensure!(slot == cell + 0x10 || record, "CPU-view slot is not cell+0x10/+0x18");
    let expect = if !record && (GRID_CELLS.0..GRID_CELLS.1).contains(&elf) {
        ensure!((elf - GRID_CELLS.0) % 0x20 == 0, "grid cell misaligned");
        let edge = |o| unsafe { ((image + SHIFT + *GRID_EDGE + o) as *const i32).read_unaligned() };
        let (w, h) = (edge(0), edge(4));
        ensure!(w > 0 && h > 0, "water grid edge {w}x{h}");
        let bpp = if elf < *GRID_SECOND_FAMILY { 4 } else { 8 };
        Some(w as u64 * h as u64 * bpp)
    } else if !record && (WAVE_CELLS.0..WAVE_CELLS.1).contains(&elf) {
        None
    } else if record {
        let rd = |o| unsafe { ((cell + o) as *const u32).read_unaligned() } as u64;
        Some(rd(0x20) * rd(0x24) * rd(0x28))
    } else {
        bail!("CPU-view cell {elf:#x} outside the audited water regions");
    };
    let wrapper = word(cell);
    ensure!(wrapper != 0, "CPU-view cell has no root wrapper");
    let backing = word(wrapper + 8);
    ensure!(backing != 0, "CPU-view root has no backing");
    // Track (or re-track after heap reuse) the cell; a non-native backing stays stock.
    if tile(image, cell).is_none_or(|t| t.backing != backing)
        && publish_cell(image, cell, Family::Water)? == Published::NotNative
    {
        return Ok(false);
    }
    let bytes = {
        let b = bank()?;
        let t = b.get(&(image, cell)).context("water tile vanished")?;
        let d = t.root.desc;
        tile_footprint(u32::from(d.w), u32::from(d.h), d.fmt)
            .with_context(|| format!("no linear CPU footprint for {d:?}"))?
    };
    if let Some(e) = expect {
        ensure!(e == bytes, "engine CPU size {e} != native mip-0 footprint {bytes}");
    }
    let existing = |b: &BTreeMap<(usize, usize), Tile>| {
        b.get(&(image, cell))
            .filter(|t| t.backing == backing)
            .and_then(|t| t.cpu.as_ref().filter(|c| c.bytes == bytes).map(|c| c.ptr))
    };
    // Bind first: a guard created in the match scrutinee lives until the end of the
    // match, and the None arm locks the bank again (self-deadlock seen in r52-witness).
    let found = existing(&*bank()?);
    let ptr = match found {
        Some(p) => p,
        None => {
            // Allocate outside the bank lock (record_pending takes bank, then the device).
            let view = CpuView::allocate(bytes)?;
            let mut b = bank()?;
            match existing(&b) {
                Some(p) => p,
                None => {
                    let t = b
                        .get_mut(&(image, cell))
                        .filter(|t| t.backing == backing)
                        .context("water tile retired during CPU-view allocation")?;
                    let p = view.ptr;
                    t.cpu = Some(view);
                    p
                }
            }
        }
    };
    unsafe { (slot as *mut usize).write_unaligned(ptr) };
    Ok(true)
}
static BANK: Mutex<BTreeMap<(usize, usize), Tile>> = Mutex::new(BTreeMap::new());

#[derive(Clone)]
pub(crate) struct TileView {
    pub family: Family,
    pub root: Arc<NativeBacking>,
    pub alias_image: Arc<NativeImage>,
    pub alias_view: vk::ImageView,
    pub backing: usize,
    pub first_use: FirstUse,
}
fn view_of(t: &Tile) -> TileView {
    TileView {
        family: t.family,
        root: t.root.clone(),
        alias_image: t.alias.clone(),
        alias_view: t.alias_view,
        backing: t.backing,
        first_use: t.first_use,
    }
}
fn bank() -> Result<std::sync::MutexGuard<'static, BTreeMap<(usize, usize), Tile>>> {
    BANK.lock()
        .map_err(|_| anyhow::anyhow!("row181 river bank poisoned"))
}

pub(crate) fn tile(image: usize, cell: usize) -> Option<TileView> {
    bank().ok()?.get(&(image, cell)).map(view_of)
}
/// River tile by table ordinal.
pub(crate) fn river_tile(image: usize, ordinal: usize) -> Option<TileView> {
    bank()
        .ok()?
        .iter()
        .find(|((i, _), t)| *i == image && t.family == Family::River(ordinal))
        .map(|(_, t)| view_of(t))
}
/// Native consumers resolve by the engine backing pointer (`[[cell]+8]`).
pub(crate) fn tile_for_backing(image: usize, backing: usize) -> Option<(usize, TileView)> {
    bank()
        .ok()?
        .iter()
        .find(|((i, _), t)| *i == image && t.backing == backing)
        .map(|((_, c), t)| (*c, view_of(t)))
}
pub(crate) fn has_tiles(image: usize) -> bool {
    bank()
        .map(|b| b.keys().any(|(i, _)| *i == image))
        .unwrap_or(false)
}
/// Alias before root. Stock CPU teardown continues afterwards; in-flight leases survive.
pub(crate) fn retire_cell(image: usize, cell: usize) -> bool {
    let taken = bank().ok().and_then(|mut b| b.remove(&(image, cell)));
    taken.is_some()
}
/// Caller drains before frame leases and the device are destroyed, outside the renderer lock.
pub(crate) fn drain() {
    let taken = std::mem::take(&mut *BANK.lock().unwrap_or_else(|e| e.into_inner()));
    drop(taken);
}

fn word(p: usize) -> usize {
    unsafe { (p as *const usize).read_unaligned() }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Published {
    Tracked,
    /// The backing is not a texfamily native backing (declined -> stock/console, or keyed
    /// transient owned by keyedtarget). Nothing is tracked and nothing is fabricated.
    NotNative,
}

/// Identity + admission proof for one tile cell, then track it. `cell` is the guest address of
/// the `{root wrapper, alias, data VA}` triple 062C5FB0 fills (`a1`).
pub(crate) fn publish_cell(image: usize, cell: usize, family: Family) -> Result<Published> {
    ensure!(image != 0 && cell != 0 && cell % 8 == 0, "bad tile cell");
    let wrapper = word(cell);
    ensure!(wrapper != 0, "stock root wrapper null (062C60D5 not run)");
    let backing = word(wrapper + 8);
    ensure!(backing != 0, "stock root has no backing");
    let record = word(cell + 8);
    let Some(root) = resolve_backing(image, backing) else {
        return Ok(Published::NotNative);
    };
    ensure!(record != 0, "alias record missing (062C6102 not run)");
    let (_, alias_view, alias, _) = resolve_view(image, record)
        .context("alias record is not a texfamily record (stock 01BC9780 arm)")?;
    ensure!(
        Arc::ptr_eq(&alias, &root.image),
        "alias and root are different images"
    );
    let d = root.desc;
    ensure!(
        d.samples == 0 && d.kind == 1 && d.cnt >= 1,
        "tile is not a single-sample 2D image: {d:?}"
    );
    ensure!(
        u32::from(d.mips) == root.image.mips && u32::from(d.cnt) == root.image.layers,
        "engine mips/layers differ from the native image"
    );
    if let Family::River(_) = family {
        ensure!(
            d.w == EDGE as u16
                && d.h == EDGE as u16
                && d.fmt == FORMAT_CODE
                && d.mips == 1
                && d.cnt == 1,
            "river tile description is not 64x64 R8G8_UINT x1 mip: {d:?}"
        );
    }
    let flags = unsafe { ((backing + 14) as *const u16).read_unaligned() };
    let first_use = first_use_for(
        flags,
        root.image.usage,
        root.image.mips,
        root.image.layers,
        root.clear,
    )?;
    let mut b = bank()?;
    // A re-published cell (heap reuse of a retired backing) drops the stale pair first.
    let stale = b.remove(&(image, cell));
    drop(stale);
    b.insert(
        (image, cell),
        Tile {
            alias,
            root,
            alias_view,
            family,
            backing,
            first_use,
            initialized: false,
            pending: None,
            cpu: None,
        },
    );
    Ok(Published::Tracked)
}

/// Water consumer entry: resolve (and lazily track) a water tile cell by its static address.
/// `Ok(None)`: the cell is outside the water regions or its backing is not a texfamily one
/// (keyed 0x280004 tiles of 0386F8E0 belong to keyedtarget/row252, unlowered here).
pub(crate) fn adopt_water_cell(image: usize, cell: usize) -> Result<Option<TileView>> {
    let elf = cell
        .checked_sub(image + SHIFT)
        .context("cell below image")?;
    if !WATER_CELLS.iter().any(|&(lo, hi)| (lo..hi).contains(&elf)) {
        return Ok(None);
    }
    if let Some(t) = tile(image, cell) {
        return Ok(Some(t));
    }
    Ok(match publish_cell(image, cell, Family::Water)? {
        Published::Tracked => tile(image, cell),
        Published::NotNative => None,
    })
}

// ------------------------------------------------------------------ first use / upload
pub(crate) struct Staging {
    dev: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}
impl Drop for Staging {
    fn drop(&mut self) {
        unsafe {
            self.dev.destroy_buffer(self.buffer, None);
            self.dev.free_memory(self.memory, None);
        }
    }
}
fn clear_value(format: vk::Format, c: [f32; 4]) -> Result<vk::ClearColorValue> {
    let name = format!("{format:?}");
    if name.ends_with("UINT") || name.ends_with("SINT") {
        ensure!(
            c.iter().all(|v| v.to_bits() == 0),
            "non-zero engine clear of integer format {name}"
        );
        Ok(vk::ClearColorValue { uint32: [0; 4] })
    } else {
        Ok(vk::ClearColorValue { float32: c })
    }
}
#[allow(clippy::too_many_arguments)]
unsafe fn barrier(
    dev: &Device,
    cmd: vk::CommandBuffer,
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    old: vk::ImageLayout,
    new: vk::ImageLayout,
    src: (vk::PipelineStageFlags, vk::AccessFlags),
    dst: (vk::PipelineStageFlags, vk::AccessFlags),
) {
    let b = vk::ImageMemoryBarrier::default()
        .src_access_mask(src.1)
        .dst_access_mask(dst.1)
        .old_layout(old)
        .new_layout(new)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range);
    unsafe {
        dev.cmd_pipeline_barrier(
            cmd,
            src.0,
            dst.0,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[b],
        )
    };
}

/// Lowering of the stock CPU->console copy `03CF2A40` (vtable A398EF0+0x30; call at 01355135,
/// `rsi` = CPU tile bytes, `rdx` = `[backing+0x18]`, a console GPU address that stays 0 for a
/// native backing). Copies the engine's CPU tile now (the CPU buffer is reused by the engine) and
/// queues it for the next recording. `Ok(false)`: not a tracked tile, stock replays.
///
/// # Safety
/// `src` must address the engine's CPU tile (`tile_footprint` bytes).
pub(crate) unsafe fn capture_upload(image: usize, backing: usize, src: usize) -> Result<bool> {
    let mut b = bank()?;
    let Some(t) = b
        .iter_mut()
        .find(|((i, _), t)| *i == image && t.backing == backing)
        .map(|(_, t)| t)
    else {
        return Ok(false);
    };
    ensure!(src != 0, "CPU tile source null");
    let d = t.root.desc;
    let bytes =
        tile_footprint(u32::from(d.w), u32::from(d.h), d.fmt).context("tile footprint unknown")?;
    t.pending =
        Some(unsafe { std::slice::from_raw_parts(src as *const u8, bytes as usize) }.to_vec());
    Ok(true)
}

/// Record the engine's first-use barrier/clear and any captured CPU upload of every tile of
/// `image` into `cmd`. Keep the returned staging leases until the submission's fence signals.
pub(crate) fn record_pending(image: usize, cmd: vk::CommandBuffer) -> Result<Vec<Arc<Staging>>> {
    let mut leases = Vec::new();
    let mut b = bank()?;
    with_startup_device(|instance, physical, dev| unsafe {
        for ((i, _), t) in b.iter_mut() {
            if *i != image || (t.initialized && t.pending.is_none()) {
                continue;
            }
            let img = t.root.image.image;
            let fu = t.first_use;
            let tracked = tracked_upload_layout(image, img)?;
            let (old, src) = if let Some(layout) = tracked {
                (layout, (vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE))
            } else if t.initialized {
                (fu.layout, (fu.stages, fu.access))
            } else {
                (
                    vk::ImageLayout::UNDEFINED,
                    (
                        vk::PipelineStageFlags::TOP_OF_PIPE,
                        vk::AccessFlags::empty(),
                    ),
                )
            };
            let xfer = (
                vk::PipelineStageFlags::TRANSFER,
                vk::AccessFlags::TRANSFER_WRITE,
            );
            let initial_clear = !t.initialized && fu.clear.is_some();
            let need_xfer = initial_clear || t.pending.is_some();
            if !need_xfer {
                barrier(
                    dev,
                    cmd,
                    img,
                    fu.range,
                    old,
                    fu.layout,
                    src,
                    (fu.stages, fu.access),
                );
                t.initialized = true;
                continue;
            }
            ensure!(
                t.root
                    .image
                    .usage
                    .contains(vk::ImageUsageFlags::TRANSFER_DST),
                "tile image lacks TRANSFER_DST for the engine clear/upload"
            );
            barrier(
                dev,
                cmd,
                img,
                fu.range,
                old,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                src,
                xfer,
            );
            if let (false, Some(c)) = (t.initialized, fu.clear) {
                let v = clear_value(t.root.image.format, c)?;
                dev.cmd_clear_color_image(
                    cmd,
                    img,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &v,
                    &[fu.range],
                );
                if t.pending.is_some() {
                    let m = vk::MemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
                    dev.cmd_pipeline_barrier(
                        cmd,
                        xfer.0,
                        xfer.0,
                        vk::DependencyFlags::empty(),
                        &[m],
                        &[],
                        &[],
                    );
                }
            }
            if let Some(bytes) = t.pending.take() {
                let buffer = dev.create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(bytes.len() as u64)
                        .usage(vk::BufferUsageFlags::TRANSFER_SRC),
                    None,
                )?;
                let req = dev.get_buffer_memory_requirements(buffer);
                let props = instance.get_physical_device_memory_properties(physical);
                let want =
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
                let ty = (0..props.memory_type_count).find(|&k| {
                    req.memory_type_bits & (1 << k) != 0
                        && props.memory_types[k as usize].property_flags.contains(want)
                });
                let Some(ty) = ty else {
                    dev.destroy_buffer(buffer, None);
                    bail!("no host-coherent memory for the tile upload");
                };
                let memory = dev
                    .allocate_memory(
                        &vk::MemoryAllocateInfo::default()
                            .allocation_size(req.size)
                            .memory_type_index(ty),
                        None,
                    )
                    .inspect_err(|_| dev.destroy_buffer(buffer, None))?;
                let lease = Arc::new(Staging {
                    dev: dev.clone(),
                    buffer,
                    memory,
                });
                dev.bind_buffer_memory(buffer, memory, 0)?;
                let p =
                    dev.map_memory(memory, 0, bytes.len() as u64, vk::MemoryMapFlags::empty())?;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>(), bytes.len());
                dev.unmap_memory(memory);
                let d = t.root.desc;
                let region = vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: u32::from(d.w),
                        height: u32::from(d.h),
                        depth: 1,
                    });
                dev.cmd_copy_buffer_to_image(
                    cmd,
                    buffer,
                    img,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[region],
                );
                leases.push(lease);
            }
            barrier(
                dev,
                cmd,
                img,
                fu.range,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                fu.layout,
                xfer,
                (fu.stages, fu.access),
            );
            t.initialized = true;
            // The clear covers the complete range; a copy writes only mip 0, layer 0.
            let complete = initial_clear || tracked.is_some()
                || (t.root.image.mips == 1 && t.root.image.layers == 1);
            publish_upload_layout(image, img, complete.then_some(fu.layout))?;
        }
        Ok(())
    })?;
    Ok(leases)
}

/// Status protocol of the thunks. op 0/1/3: 0 = replay the stock window, anything else = focused
/// UD2. op 2: 0 = replay stock, 1 = handled natively (stock call skipped), else UD2.
/// op 0 = publish after a `062C5FB0` call in the river loop (hook 04192787; a = RBX cell, b = R13
///        offset), op 1 = retire tile ordinal a (hook 069A0199; a = R14),
/// op 2 = CPU->GPU tile upload capture (hook 0135512E; a = backing (RAX), b = CPU source (RSI)),
/// op 3 = guard of a console alias-bind reader (hooks 0021D0A8, 013556F9): trap while any native
///        river tile exists (the bind reads the alias descriptor, not lowered), else stock.
/// op 4 = CPU view of a linear water tile (the eleven `[[cell]+8]+0x18` derivations in 0386F520,
///        0386FA30, 039992A0; a = cell, b = slot): 1 = native view published into the slot
///        (stock derivation skipped), 0 = not a native backing (replay stock), else UD2.
///
/// # Safety
/// Only the audited thunks may pass a mapped image and live guest registers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_river(
    image: usize,
    op: u32,
    a: usize,
    b: usize,
) -> u32 {
    let run = || -> Result<u32> {
        ensure!(image != 0);
        match op {
            1 => {
                let table = word(image + SHIFT + *TABLE_CELL);
                ensure!(table != 0 && a < TILES, "retire outside the river table");
                retire_cell(image, table + a * RECORD + ROOT_SLOT);
                Ok(0)
            }
            2 => Ok(u32::from(unsafe { capture_upload(image, a, b) }?)),
            4 => Ok(u32::from(unsafe { cpu_view(image, a, b) }?)),
            3 => {
                if bank()?
                    .iter()
                    .any(|((i, _), t)| *i == image && matches!(t.family, Family::River(_)))
                {
                    bail!(
                        "alias bind reader reached with native river tiles (descriptor consumer not lowered)"
                    );
                }
                Ok(0)
            }
            0 => {
                let (cell, offset) = (a, b);
                let table = word(image + SHIFT + *TABLE_CELL);
                ensure!(table != 0, "river table null");
                ensure!(
                    offset % RECORD == 0 && offset / RECORD < TILES,
                    "bad tile offset"
                );
                ensure!(
                    cell == table + offset + ROOT_SLOT,
                    "cell is not the river tile table slot"
                );
                let owner = word(image + SHIFT + *OWNER_CELL);
                if owner != 0 {
                    let guest = word(owner + 0x360) as u64
                        * u64::from(unsafe { ((owner + 0x37c) as *const u32).read_unaligned() });
                    let native = tile_footprint(EDGE, EDGE, FORMAT_CODE).context("footprint")?;
                    ensure!(guest == native, "footprint {guest} != native {native}");
                }
                if publish_cell(image, cell, Family::River(offset / RECORD))?
                    == Published::NotNative
                {
                    eprintln!(
                        "row181 river tile {}: backing not native (texfamily declined); untracked",
                        offset / RECORD
                    );
                }
                Ok(0)
            }
            _ => bail!("unknown river op"),
        }
    };
    match std::panic::catch_unwind(run) {
        Ok(Ok(n)) => n,
        Ok(Err(e)) => {
            eprintln!("row181 river op={op}: {e:#}");
            2
        }
        Err(_) => 2,
    }
}
