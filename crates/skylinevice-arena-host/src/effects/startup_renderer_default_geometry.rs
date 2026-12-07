use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x1_0000;
static DEFAULT_SLOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row188189Row188189Global148"));
static GRID_SLOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RendererDefaultGeometryGridSlots"));
static GRID_VERTEX_COUNTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RendererDefaultGeometryGridVertexCounts")
    });
static GRID_REPLICAS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RendererDefaultGeometryGridReplicas"));
const GRID_DIMENSIONS: usize = 6;

static INDEX_96: std::sync::LazyLock<[usize; 6]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("RendererDefaultGeometrySeed17"),
        sv_core::sym!("RendererDefaultGeometrySeed18"),
        sv_core::sym!("RendererDefaultGeometrySeed19"),
        sv_core::sym!("RendererDefaultGeometrySeed20"),
        sv_core::sym!("RendererDefaultGeometrySeed21"),
        sv_core::sym!("RendererDefaultGeometrySeed22"),
    ]
});
static INDEX_168: std::sync::LazyLock<[usize; 10]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("RendererDefaultGeometrySeed25"),
        sv_core::sym!("RendererDefaultGeometrySeed26"),
        sv_core::sym!("RendererDefaultGeometrySeed27"),
        sv_core::sym!("RendererDefaultGeometrySeed28"),
        sv_core::sym!("RendererDefaultGeometrySeed29"),
        sv_core::sym!("RendererDefaultGeometrySeed30"),
        sv_core::sym!("RendererDefaultGeometrySeed31"),
        sv_core::sym!("RendererDefaultGeometrySeed32"),
        sv_core::sym!("RendererDefaultGeometrySeed33"),
        sv_core::sym!("RendererDefaultGeometrySeed34"),
    ]
});
static INDEX_192: std::sync::LazyLock<[usize; 12]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("RendererDefaultGeometrySeed37"),
        sv_core::sym!("RendererDefaultGeometrySeed38"),
        sv_core::sym!("RendererDefaultGeometrySeed39"),
        sv_core::sym!("RendererDefaultGeometrySeed40"),
        sv_core::sym!("RendererDefaultGeometrySeed41"),
        sv_core::sym!("RendererDefaultGeometrySeed42"),
        sv_core::sym!("RendererDefaultGeometrySeed43"),
        sv_core::sym!("RendererDefaultGeometrySeed44"),
        sv_core::sym!("RendererDefaultGeometrySeed45"),
        sv_core::sym!("RendererDefaultGeometrySeed46"),
        sv_core::sym!("RendererDefaultGeometrySeed47"),
        sv_core::sym!("RendererDefaultGeometrySeed48"),
    ]
});

#[derive(Clone, Copy)]
pub(crate) enum DefaultGeometryResource {
    Structured(usize),
    StaticIndices(usize),
    Grid { row: usize, column: usize },
}

pub(crate) struct DefaultGeometryBuffer {
    storage: OwnedBuffer,
    pub(crate) count: u32,
    pub(crate) stride: u32,
}

impl DefaultGeometryBuffer {
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.storage.handle()
    }

    pub(crate) fn byte_len(&self) -> vk::DeviceSize {
        u64::from(self.count) * u64::from(self.stride)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct GridDimensions {
    pub(crate) vertices_per_patch: u16,
    pub(crate) patches_per_buffer: u16,
}

struct Grid {
    dimensions: GridDimensions,
    indices: Option<Arc<DefaultGeometryBuffer>>,
}

struct Publication {
    image: usize,
    structured: [Option<Arc<DefaultGeometryBuffer>>; 3],
    static_indices: [Option<Arc<DefaultGeometryBuffer>>; 3],
    grids: [[Grid; GRID_DIMENSIONS]; GRID_DIMENSIONS],
}

static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_renderer_default_geometry_is_native: AtomicU8 = AtomicU8::new(0);

/// Retain the returned owner in any submission that consumes this buffer.
/// A published None represents the original constructor's null result.
pub(crate) fn renderer_default_geometry_buffer(
    image: usize,
    resource: DefaultGeometryResource,
) -> Result<Option<Arc<DefaultGeometryBuffer>>> {
    let owner = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("default geometry owner poisoned"))?;
    let owner = owner
        .as_ref()
        .context("default geometry is not initialized")?;
    ensure!(owner.image == image, "default geometry image changed");
    let buffer = match resource {
        DefaultGeometryResource::Structured(index) => owner.structured.get(index),
        DefaultGeometryResource::StaticIndices(index) => owner.static_indices.get(index),
        DefaultGeometryResource::Grid { row, column } => owner
            .grids
            .get(row)
            .and_then(|row| row.get(column))
            .map(|grid| &grid.indices),
    };
    Ok(buffer
        .context("default geometry selector out of range")?
        .clone())
}

fn grid_indices(row: usize, column: usize) -> (GridDimensions, Vec<u8>) {
    let vertices_across = row + 2;
    let vertices_per_patch = vertices_across * (column + 2);
    let patches_per_buffer = 64 / vertices_per_patch;
    let count = 6 * (row + 1) * (column + 1) * patches_per_buffer;
    let mut bytes = Vec::with_capacity(count * 2);
    for patch in 0..patches_per_buffer {
        for y in 0..=column {
            for x in 0..=row {
                let top = patch * vertices_per_patch + y * vertices_across + x;
                let bottom = top + vertices_across;
                for index in [top, top + 1, bottom, bottom, top + 1, bottom + 1] {
                    bytes.extend_from_slice(&(index as u16).to_le_bytes());
                }
            }
        }
    }
    let dimensions = GridDimensions {
        vertices_per_patch: vertices_per_patch as u16,
        patches_per_buffer: patches_per_buffer as u16,
    };
    (dimensions, bytes)
}

fn initialize_buffer(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    source: &[u8],
    stride: u32,
    usage: vk::BufferUsageFlags,
) -> Result<Option<Arc<DefaultGeometryBuffer>>> {
    let count = u32::try_from(source.len() / stride as usize)?;
    ensure!(
        source.len() == count as usize * stride as usize,
        "partial default geometry element"
    );
    let result = (|| unsafe {
        let mut buffer = OwnedBuffer::allocate(
            device,
            memory,
            source.len() as u64,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(source)?;
        Ok::<_, anyhow::Error>(buffer)
    })();
    match result {
        Ok(storage) => Ok(Some(Arc::new(DefaultGeometryBuffer {
            storage,
            count,
            stride,
        }))),
        Err(error)
            if matches!(
                error.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            eprintln!("SkylineVice default geometry allocation failed: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// # Safety
/// Called once at the byte-verified stock call 0x02F397CA. The pinned mapped PE
/// supplies read-only template spans and writable original scalar tables.
/// The scheduler must exclude consumers during this original startup call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_renderer_default_geometry(image: *mut u8) -> i32 {
    effect_bridge_result("renderer default geometry", || {
        ensure!(
            !image.is_null(),
            "missing renderer default geometry mapped image"
        );
        let title_bytes = |elf: usize, len: usize| unsafe {
            std::slice::from_raw_parts(image.add(PE_SHIFT + elf), len)
        };
        ensure!(
            title_bytes(sv_core::sym!("RendererDefaultGeometrySite02C1F840"), 13)
                == [
                    0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53
                ]
                && title_bytes(sv_core::sym!("RendererDefaultGeometrySite02C1FA55"), 5)
                    == [0xe8, 0xe6, 0x7d, 0x34, 0x06]
                && title_bytes(sv_core::sym!("RendererDefaultGeometrySite02C1FB1A"), 5)
                    == [0xe8, 0x71, 0x9e, 0x8a, 0xfe]
                && title_bytes(sv_core::sym!("RendererDefaultGeometrySite02C1FE5D"), 5)
                    == [0xe8, 0x0e, 0xf5, 0xff, 0xff],
            "unexpected renderer default geometry producer"
        );
        ensure!(
            title_bytes(*DEFAULT_SLOTS, 6 * 8)
                .iter()
                .chain(title_bytes(
                    *GRID_SLOTS,
                    GRID_DIMENSIONS * GRID_DIMENSIONS * 8
                ))
                .all(|&byte| byte == 0),
            "stock default geometry is already published"
        );

        let mut first = [0; 0x40];
        let one = 1.0_f32.to_le_bytes();
        first[0x14..0x18].copy_from_slice(&one);
        first[0x20..0x24].copy_from_slice(&one);
        for word in first[0x30..].chunks_exact_mut(4) {
            word.copy_from_slice(title_bytes(
                sv_core::sym!("RegularUiSkylinevicePrepareRegularUiOutputImageOperand2"),
                4,
            ));
        }
        let structured_sources = [
            &first[..],
            title_bytes(sv_core::sym!("RendererDefaultGeometryTable09EBD390"), 0x90),
            title_bytes(sv_core::sym!("RendererDefaultGeometryTable09EBD420"), 0x80),
        ];
        let mut owner = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("default geometry owner poisoned"))?;
        ensure!(
            owner.is_none(),
            "renderer default geometry already initialized"
        );
        let publication = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut structured = [const { None }; 3];
            for (slot, source) in structured.iter_mut().zip(structured_sources) {
                *slot = initialize_buffer(
                    device,
                    &memory,
                    source,
                    16,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                )?;
            }
            let mut static_indices = [const { None }; 3];
            for (index, (slot, sources)) in static_indices
                .iter_mut()
                .zip([&INDEX_96[..], &INDEX_168[..], &INDEX_192[..]])
                .enumerate()
            {
                let mut bytes = Vec::with_capacity(sources.len() * 32 + 16);
                for &source in sources {
                    bytes.extend_from_slice(title_bytes(source, 32));
                }
                if index == 1 {
                    bytes.extend_from_slice(title_bytes(
                        sv_core::sym!("RendererDefaultGeometryTable09AB1560"),
                        16,
                    ));
                }
                *slot = initialize_buffer(
                    device,
                    &memory,
                    &bytes,
                    2,
                    vk::BufferUsageFlags::INDEX_BUFFER,
                )?;
            }
            let mut grids = std::array::from_fn(|_| {
                std::array::from_fn(|_| Grid {
                    dimensions: GridDimensions::default(),
                    indices: None,
                })
            });
            for (row, entries) in grids.iter_mut().enumerate() {
                for (column, entry) in entries.iter_mut().enumerate() {
                    let (dimensions, bytes) = grid_indices(row, column);
                    let indices = initialize_buffer(
                        device,
                        &memory,
                        &bytes,
                        2,
                        vk::BufferUsageFlags::INDEX_BUFFER,
                    )?;
                    *entry = Grid {
                        dimensions,
                        indices,
                    };
                }
            }
            Ok(Publication {
                image: image.addr(),
                structured,
                static_indices,
                grids,
            })
        })?;

        // These two original tables contain CPU draw parameters only.
        // Keep their padding and all original resource-pointer slots intact.
        for (row, entries) in publication.grids.iter().enumerate() {
            for (column, entry) in entries.iter().enumerate() {
                let offset = PE_SHIFT + (row * GRID_DIMENSIONS + column) * 2;
                unsafe {
                    image
                        .add(*GRID_VERTEX_COUNTS + offset)
                        .cast::<u16>()
                        .write_unaligned(entry.dimensions.vertices_per_patch);
                    image
                        .add(*GRID_REPLICAS + offset)
                        .cast::<u16>()
                        .write_unaligned(entry.dimensions.patches_per_buffer);
                }
            }
        }
        let count = publication
            .structured
            .iter()
            .filter(|slot| slot.is_some())
            .count()
            + publication
                .static_indices
                .iter()
                .filter(|slot| slot.is_some())
                .count()
            + publication
                .grids
                .iter()
                .flatten()
                .filter(|slot| slot.indices.is_some())
                .count();
        *owner = Some(publication);
        skylinevice_renderer_default_geometry_is_native.store(1, Ordering::Release);
        eprintln!("SkylineVice default geometry: {count}/42 Vulkan buffers initialized");
        Ok(())
    })
    .map_or(2, |()| 1)
}

/// Release the startup owner at 0x081E41DA. In-flight draws retain their Arc.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_renderer_default_geometry(image: *const u8) -> i32 {
    effect_bridge_result("retire renderer default geometry", || {
        let mut owner = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("default geometry owner poisoned"))?;
        if let Some(publication) = owner.as_ref() {
            ensure!(
                publication.image == image.addr(),
                "default geometry teardown image changed"
            );
            owner.take();
            skylinevice_renderer_default_geometry_is_native.store(0, Ordering::Release);
        }
        Ok(())
    })
    .map_or(2, |()| 1)
}
