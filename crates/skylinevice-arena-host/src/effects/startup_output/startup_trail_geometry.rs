//! TrailIntersect static geometry built in retail ELF 02C21F60.

use crate::startup_guard_log::effect_bridge_result;
use super::startup_trail_intersect::skylinevice_startup_trail_intersect_native;
use crate::{
    vk_device::with_startup_device,
    vk_buffers::OwnedBuffer,
    startup_frame_commands::{FrameCommands, FrameGeneration},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};

static ROOTS: std::sync::LazyLock<[usize; 6]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("TrailGeometryLegacyCell0BF1DD70"),
        sv_core::sym!("TrailGeometryLegacyCell0BF1DD88"),
        sv_core::sym!("TrailGeometryLegacyCell0BF1DD78"),
        sv_core::sym!("TrailGeometryLegacyCell0BF1DD90"),
        sv_core::sym!("TrailGeometryLegacyCell0BF1DD80"),
        sv_core::sym!("TrailGeometryLegacyCell0BF1DD98"),
    ]
});
static INPUTS: std::sync::LazyLock<[(u32, u32, u32); 6]> = std::sync::LazyLock::new(|| {
    [
        (sv_core::sym!("CreateRetailFirstTrailIntersectVertexBuffer") as u32, 65, 12),
        (sv_core::sym!("TrailGeometryTrailIntersectGeometryAnchor6") as u32, 336, 2),
        (sv_core::sym!("TrailGeometryTrailIntersectGeometryAnchor7") as u32, 32, 12),
        (sv_core::sym!("TrailGeometryTrailIntersectGeometryAnchor8") as u32, 96, 2),
        (sv_core::sym!("TrailGeometryTrailIntersectGeometryAnchor9") as u32, 65, 12),
        (sv_core::sym!("TrailGeometryTrailIntersectGeometryAnchor10") as u32, 336, 2),
    ]
});

#[unsafe(no_mangle)]
pub static skylinevice_startup_trail_geometry_native: AtomicU8 = AtomicU8::new(0);

struct GeometryBuffer {
    buffer: OwnedBuffer,
    count: u32,
}

struct Owner {
    image: usize,
    buffers: [Option<Arc<GeometryBuffer>>; 6],
    next: usize,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

pub(crate) struct TrailGeometry {
    vertex: Arc<GeometryBuffer>,
    index: Arc<GeometryBuffer>,
}

impl TrailGeometry {
    pub(crate) fn vertex(&self) -> vk::Buffer {
        self.vertex.buffer.handle()
    }

    pub(crate) fn index(&self) -> vk::Buffer {
        self.index.buffer.handle()
    }

    pub(crate) fn index_count(&self) -> u32 {
        self.index.count
    }

    /// Keep both immutable buffers alive through the submission fence.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.vertex.clone())?;
        commands.retain(frame, self.index.clone())
    }
}

/// Returns the two buffers for the selected stock mesh, with a 12-byte
/// XYZ float vertex stride and UINT16 indices.
pub(crate) fn trail_geometry(image: usize, mesh: usize) -> Result<TrailGeometry> {
    ensure!(mesh < 3, "unknown TrailIntersect mesh selector");
    let owner = OWNER
        .lock()
        .ok()
        .context("TrailIntersect geometry owner poisoned")?;
    let owner = owner
        .as_ref()
        .filter(|owner| owner.image == image)
        .context("TrailIntersect geometry missing")?;
    let vertex = owner.buffers[mesh * 2]
        .clone()
        .context("TrailIntersect vertex allocation failed")?;
    let index = owner.buffers[mesh * 2 + 1]
        .clone()
        .context("TrailIntersect index allocation failed")?;
    Ok(TrailGeometry { vertex, index })
}

unsafe fn legacy_cells_empty(image: *const u8) -> bool {
    (*ROOTS)
        .into_iter()
        .all(|slot| unsafe { image.add(slot).cast::<usize>().read_unaligned() } == 0)
}

/// Returns 0 to replay stock, 1 for a native owner, 2 to guard changed inputs,
/// and 3 for the original allocation-null outcome. For statuses 1 and 3 the
/// stock CPU store receives null because the native identities stay in Rust.
///
/// # Safety
/// The exact engine call site provides its initialized source descriptor and
/// a source span which remains live until this function has copied it.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_trail_geometry(
    image: *const u8,
    site: u32,
    count: u32,
    stride: u32,
    descriptor: *const u8,
) -> u32 {
    effect_bridge_result("TrailIntersect geometry", || {
        if skylinevice_startup_trail_intersect_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let index = INPUTS
            .iter()
            .position(|&(candidate, _, _)| candidate == site)
            .context("unknown TrailIntersect geometry producer")?;
        ensure!(
            !image.is_null()
                && !descriptor.is_null()
                && INPUTS[index] == (site, count, stride)
                && unsafe { legacy_cells_empty(image) },
            "invalid TrailIntersect producer inputs"
        );
        let address = unsafe { descriptor.cast::<*const u8>().read_unaligned() };
        let byte_count = unsafe { descriptor.add(8).cast::<usize>().read_unaligned() };
        ensure!(
            !address.is_null()
                && address.addr().checked_add(byte_count).is_some()
                && byte_count == (count * stride) as usize
                && unsafe { std::slice::from_raw_parts(descriptor.add(0x10), 0x15) }
                    .iter()
                    .all(|&byte| byte == 0),
            "invalid TrailIntersect stack source descriptor"
        );
        let bytes = unsafe { std::slice::from_raw_parts(address, byte_count) };

        let mut current = OWNER
            .lock()
            .ok()
            .context("TrailIntersect geometry owner poisoned")?;
        let owner = current.get_or_insert_with(|| Owner {
            image: image.addr(),
            buffers: Default::default(),
            next: 0,
        });
        ensure!(
            owner.image == image.addr() && owner.next == index,
            "TrailIntersect geometry publication is out of order"
        );
        let usage = if stride == 12 {
            vk::BufferUsageFlags::VERTEX_BUFFER
        } else {
            vk::BufferUsageFlags::INDEX_BUFFER
        };
        let result = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    byte_count as u64,
                    usage,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            unsafe { buffer.write_full(bytes)? };
            Ok(Arc::new(GeometryBuffer { buffer, count }))
        });
        let (buffer, status) = match result {
            Ok(buffer) => (Some(buffer), 1),
            Err(error)
                if matches!(
                    error.downcast_ref::<vk::Result>().copied(),
                    Some(
                        vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                eprintln!("SkylineVice TrailIntersect geometry {site:#x} returned null: {error:#}");
                (None, 3)
            }
            Err(error) => return Err(error),
        };
        owner.buffers[index] = buffer;
        owner.next += 1;
        skylinevice_startup_trail_geometry_native.store(1, Ordering::Release);
        if owner.next == INPUTS.len() {
            eprintln!(
                "SkylineVice retained TrailIntersect geometry: {} of six buffers",
                owner.buffers.iter().flatten().count()
            );
        }
        Ok(status)
    })
    .unwrap_or(2)
}

/// # Safety
/// The original renderer teardown supplies its live image before releasing
/// the six title cells. Recordings retain their own leases.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_trail_geometry(image: *const u8) -> u32 {
    effect_bridge_result("retire TrailIntersect geometry", || {
        let mut current = OWNER
            .lock()
            .ok()
            .context("TrailIntersect geometry owner poisoned")?;
        if let Some(owner) = current.as_ref() {
            ensure!(
                !image.is_null()
                    && owner.image == image.addr()
                    && unsafe { legacy_cells_empty(image) },
                "TrailIntersect teardown owner changed"
            );
            current.take();
            skylinevice_startup_trail_geometry_native.store(0, Ordering::Release);
        }
        Ok(0)
    })
    .unwrap_or(2)
}
