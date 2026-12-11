//! Terrain warmup atlas-to-page MOVE, not the preceding compression dispatch.
//! Exact engine call sites select the operation; no AGC descriptor is decoded.
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::startup_reader_deferred::DeferredRecorder;
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding};
use crate::startup_reader_draws::{BufferSlice, DescriptorResource, DescriptorWrite};
use crate::startup_row181_rest::{terrain_atlas, terrain_bc_root};
use crate::startup_row181_terrain_consumers::{bc_copy_region, binding};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, OnceLock};

const ELF_BIAS: usize = 0x10000;
fn shell() -> usize {
    sv_core::sym!("Row181TerrainCopyShell_0C36BA20")
}
fn atlas() -> usize {
    sv_core::sym!("Row181RestAtlasCell")
}
fn bc0() -> usize {
    sv_core::sym!("Row181TerrainCopyBc0_0C36BA08")
}
fn table() -> usize {
    sv_core::sym!("Row181TerrainCopyTable_0C36BA60")
}
fn table_semantic() -> usize {
    sv_core::sym!("Row181TerrainCopyTableSemantic_0C36C2A6")
}
const CTX_WORK: usize = 0x12124;
const CTX_DEFERRED: usize = 0x1E690;
const PAGE: u32 = 264;
const BLOCKS: u32 = 66;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

// Same context-qualified, out-of-rendering primary used by reader-deferred.
static RECORDER: OnceLock<DeferredRecorder> = OnceLock::new();
pub(crate) fn register_recorder(recorder: DeferredRecorder) -> Result<()> {
    RECORDER
        .set(recorder)
        .map_err(|_| anyhow::anyhow!("terrain copy recorder already registered"))
}

unsafe fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn cell<T: Copy>(image: usize, va: usize) -> T {
    unsafe { read(image + ELF_BIAS + va) }
}

/// Resolve the exact BA60 CPU publication in the terrain semantic slot. Native
/// reflection supplies `set` and `descriptor`; the guest semantic is not a
/// Vulkan binding number. No stock slot, dirty bit, or legacy word is changed.
#[allow(dead_code)] // called by the terrain pass provider once its shader is lowered
pub(crate) unsafe fn page_table_descriptor(
    image: usize,
    ctx: usize,
    set: u32,
    descriptor: u32,
) -> Result<Option<DescriptorWrite>> {
    let semantic = unsafe { cell::<u16>(image, table_semantic()) };
    if semantic == 0 {
        return Ok(None);
    }
    let record = unsafe { cell::<usize>(image, table()) };
    if record == 0 {
        return Ok(None);
    }
    let Some(native) = (unsafe { binding(image, record) })? else {
        return Ok(None);
    };
    let slot = 0x39c0 + 8 * usize::from(semantic >> 2);
    ensure!(
        slot < 0x5540 && unsafe { read::<usize>(ctx + slot) } == record,
        "terrain page table is not bound to the published semantic slot"
    );
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset: 0,
        format: None,
        lease,
        ..
    } = native
    else {
        anyhow::bail!("terrain page table requires the untyped zero-base raw view");
    };
    Ok(Some(DescriptorWrite {
        set,
        binding: descriptor,
        ty: vk::DescriptorType::STORAGE_BUFFER,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Buffer(BufferSlice {
            buffer,
            offset,
            range,
            lease,
        }),
    }))
}

/// Existing Vk layout state is mandatory. In particular a stock dispatch or
/// allocation of the R32G32 image does not prove that the atlas contains BC1.
unsafe fn copy(image: usize, return_va: usize, ctx: usize, dst: usize, src: usize) -> Result<u32> {
    let frame = return_va == sv_core::sym!("Row181TerrainCopyAnchorsAnchor20");
    if !frame && ![sv_core::sym!("Row181TerrainCopySite_03745726"), sv_core::sym!("Row181TerrainCopySite_03745CA9")].contains(&return_va) {
        return Ok(STOCK);
    }
    ensure!(
        ctx != 0 && dst != 0 && src != 0,
        "null terrain copy argument"
    );
    let (d, s) = unsafe { (read::<usize>(dst + 8), read::<usize>(src + 8)) };
    let (bc0, atlas_cell) = unsafe { (cell::<usize>(image, bc0()), cell::<usize>(image, atlas())) };
    let atlas = if s != 0 && s == atlas_cell {
        terrain_atlas(image)?
    } else {
        None
    };
    let root = if d == 0 {
        None
    } else if frame {
        unsafe { super::startup_row181_terrain_consumers::bc_access(image, d) }?
    } else if d == bc0 {
        terrain_bc_root(image, 0)?
    } else {
        None
    };
    if root.is_none() && atlas.is_none() {
        return Ok(STOCK);
    }
    let (Some(root), Some(atlas)) = (root, atlas) else {
        anyhow::bail!("mixed terrain atlas/BC page copy")
    };
    ensure!(atlas.backing == s, "stale terrain atlas generation");
    let shell = unsafe { cell::<usize>(image, shell()) };
    ensure!(
        shell != 0 && unsafe { read::<u8>(shell + 0x58) == 1 && read::<usize>(shell + 0x20) == s },
        "terrain shell no longer selects the atlas"
    );
    for r in [dst, src] {
        ensure!(
            unsafe {
                read::<u32>(r) == 0
                    && read::<u64>(r + 0x10) == 0
                    && read::<u64>(r + 0x18) == u64::MAX
                    && read::<u32>(r + 0x38) == 0
            },
            "terrain copy is not the mip-zero engine image region"
        );
    }
    let [x, y, z, x1, y1, z1] = unsafe { read::<[u32; 6]>(dst + 0x20) };
    let [sx, sy, sz, sx1, sy1, sz1] = unsafe { read::<[u32; 6]>(src + 0x20) };
    ensure!(
        (frame || (sx == 0 && sy == 0))
            && sz == 0 && sz1 == 1
            && sx.checked_add(BLOCKS) == Some(sx1) && sy.checked_add(BLOCKS) == Some(sy1)
            && sx1 <= 330 && sy1 <= 330
            && x % PAGE == 0
            && y % PAGE == 0
            && z == 0
            && z1 == 1
            && x.checked_add(PAGE) == Some(x1)
            && y.checked_add(PAGE) == Some(y1),
        "terrain copy is not one complete BC page"
    );
    // Prove the region against actual BC1 texel/block geometry before recording.
    let _ = bc_copy_region(
        0,
        u64::from(BLOCKS * BLOCKS * 8),
        0,
        [root.extent.width, root.extent.height],
        [x, y],
        [PAGE, PAGE],
    )?;
    ensure!(
        unsafe { read::<u32>(ctx + CTX_DEFERRED) } == 0,
        "terrain page copy has earlier deferred renderer operations"
    );
    let src_handle = atlas.image;
    let dst_handle = root.image;
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1);
    let src_binding = NativeBinding::Image {
        owner: "row181-terrain-atlas", dimensions: (1, 1),
        role: ImageRole::Sampled,
        image: src_handle,
        view: atlas.views.sampled.context("atlas sampled view missing")?,
        format: vk::Format::R32G32_UINT,
        extent: vk::Extent3D {
            width: 330,
            height: 330,
            depth: 1,
        },
        usage: vk::ImageUsageFlags::TRANSFER_SRC,
        range,
        clear: None,
        lease: Arc::new(atlas),
    };
    let root_record = unsafe { read::<usize>(d + 0x28) };
    let dst_binding =
        unsafe { binding(image, root_record) }?.context("native BC inline view missing")?;
    ensure!(
        matches!(&dst_binding, NativeBinding::Image { image, format, usage, .. }
        if *image == dst_handle && *format == vk::Format::BC1_RGBA_UNORM_BLOCK
            && usage.contains(vk::ImageUsageFlags::TRANSFER_DST)),
        "BC inline image does not match the terrain owner"
    );
    ensure!(
        tex::resolve_backing(image, d).is_some_and(|b| b.generation == root.generation),
        "terrain BC root generation changed"
    );
    let layers = vk::ImageSubresourceLayers::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .layer_count(1);
    // Both texel blocks are 8 bytes. As the source is uncompressed, extent
    // is in source texels; Vulkan scales it by the destination block extent.
    let region = vk::ImageCopy::default()
        .src_subresource(layers)
        .src_offset(vk::Offset3D { x: sx as i32, y: sy as i32, z: 0 })
        .dst_subresource(layers)
        .dst_offset(vk::Offset3D {
            x: x as i32,
            y: y as i32,
            z: 0,
        })
        .extent(vk::Extent3D {
            width: BLOCKS,
            height: BLOCKS,
            depth: 1,
        });
    let rec = RECORDER
        .get()
        .context("terrain copy has no primary recorder")?;
    ensure!(
        rec(image, ctx, &mut |rec| {
            if frame {
                crate::startup_texture_compression::dispatch::require_frame_write(
                    rec, image, ctx, src_handle, [sx1, sy1],
                )?;
            }
            chokes::use_image(rec, image, &src_binding, ImageUse::TransferSrc)?;
            chokes::use_image(rec, image, &dst_binding, ImageUse::TransferDst)?;
            unsafe {
                rec.device.cmd_copy_image(
                    rec.command,
                    src_handle,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    dst_handle,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[region],
                );
            }
            use crate::startup_witness_trace::{emit, enabled, first, tid};
            if enabled() && first("terrain_page_copy_recorded", return_va as u64) {
                let tid = tid();
                let generation = rec.frame;
                emit(
                    "s2",
                    (return_va - 5) as u32,
                    "terrain_page_copy_recorded",
                    format_args!(
                        "tid={tid:x} ctx={ctx:#x} generation={generation} dst={d:#x} src={s:#x} x={x} y={y} sx={sx} sy={sy} recorded=1"
                    ),
                );
            }
            Ok(())
        })?,
        "terrain copy is not on its active primary"
    );
    unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
    Ok(NATIVE)
}

/// The three exact native page-loop callers only. 0 replays the original CALL
/// with its original return word, 1 rejoins, 2 diagnoses an actual copy.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_terrain_copy(
    image: usize,
    return_va: usize,
    ctx: usize,
    dst: usize,
    src: usize,
) -> u32 {
    match std::panic::catch_unwind(|| unsafe { copy(image, return_va, ctx, dst, src) }) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("[arena] terrain page copy {return_va:08x}: {err:#}");
            STOP
        }
        Err(_) => {
            eprintln!("[arena] terrain page copy {return_va:08x} panic");
            STOP
        }
    }
}
