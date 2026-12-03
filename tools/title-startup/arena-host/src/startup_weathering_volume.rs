//! Native ownership of the startup weathering volume's immutable vertex stream.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x1_0000;
const FIRST_SOURCE_LOAD: usize = 0x02c1_79e7;
const SECOND_SOURCE_LOAD: usize = 0x02c1_7a06;
const SOURCE_LOAD_STEP: usize = 0x22;
const VERTEX_COUNT: usize = 34;
const VERTEX_STRIDE: usize = 8;
const POSITION_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

pub(crate) struct WeatheringVolumeGeometry {
    buffer: OwnedBuffer,
}

impl WeatheringVolumeGeometry {
    pub(crate) fn vertex_buffer(&self) -> vk::Buffer {
        self.buffer.handle()
    }

    pub(crate) const fn vertex_count(&self) -> u32 {
        VERTEX_COUNT as u32
    }

    pub(crate) const fn position_format(&self) -> vk::Format {
        POSITION_FORMAT
    }

    pub(crate) const fn vertex_stride(&self) -> u32 {
        VERTEX_STRIDE as u32
    }

    pub(crate) const fn topology(&self) -> vk::PrimitiveTopology {
        vk::PrimitiveTopology::TRIANGLE_STRIP
    }
}

struct Publication {
    image: usize,
    geometry: Option<Arc<WeatheringVolumeGeometry>>,
}

static VOLUME: Mutex<Option<Publication>> = Mutex::new(None);

/// Read the retained vertex stream at the translated weathering-volume draw.
/// Keep its owner in the recording/submission receipt until GPU completion.
pub(crate) fn weathering_volume_geometry(
    image: usize,
) -> Result<Option<Arc<WeatheringVolumeGeometry>>> {
    let publication = VOLUME
        .lock()
        .ok()
        .context("weathering volume lock poisoned")?;
    let publication = publication
        .as_ref()
        .context("weathering volume is not initialized")?;
    ensure!(
        publication.image == image,
        "weathering volume image changed"
    );
    Ok(publication.geometry.clone())
}

/// Remove the startup owner at the observed teardown. In-flight draws must
/// already hold their own references until queue completion.
pub(crate) fn retire_weathering_volume_geometry(image: usize) -> Result<bool> {
    let mut publication = VOLUME
        .lock()
        .ok()
        .context("weathering volume lock poisoned")?;
    let Some(current) = publication.as_ref() else {
        return Ok(false);
    };
    ensure!(
        current.image == image,
        "weathering volume teardown image changed"
    );
    publication.take();
    Ok(true)
}

fn source_load(index: usize) -> usize {
    if index == 0 {
        FIRST_SOURCE_LOAD
    } else {
        SECOND_SOURCE_LOAD + (index - 1) * SOURCE_LOAD_STEP
    }
}

/// Preserve all vertex order and duplicates from the original CPU writes.
/// Each xyz value and w is exactly representable in half precision, so the
/// restricted conversion yields the same bits as stock VCVTPS2PH with RTZ.
fn encode_vertices(
    mut load: impl FnMut(usize) -> Result<[u32; 4]>,
) -> Result<[u8; VERTEX_COUNT * VERTEX_STRIDE]> {
    let mut vertices = [0; VERTEX_COUNT * VERTEX_STRIDE];
    for (index, destination) in vertices.chunks_exact_mut(VERTEX_STRIDE).enumerate() {
        let [x, y, z, w] = load(source_load(index))?;
        ensure!(
            w == 1.0_f32.to_bits(),
            "unexpected volume position w at {index}"
        );
        for (src, bytes) in [x, y, z]
            .into_iter()
            .zip(destination[..6].chunks_exact_mut(2))
        {
            ensure!(
                src & 0x7fff_ffff == 0.5_f32.to_bits(),
                "unexpected volume position component at {index}"
            );
            let half = 0x3800_u16 | ((src >> 16) as u16 & 0x8000);
            bytes.copy_from_slice(&half.to_le_bytes());
        }
        destination[6..].copy_from_slice(&0x3c00_u16.to_le_bytes());
    }
    Ok(vertices)
}

/// # Safety
/// Called only from the byte-verified mode dispatch at ELF 0x064D2CD0.
/// The mapped image has readable retail code and read-only data at the
/// validated source loads. Return 0 for original, 1 for 0x064D2CD5, 2 to trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_weathering_volume(
    image: *const u8,
    mode: u32,
) -> i32 {
    if mode != 2 {
        return 0;
    }
    effect_bridge_result("weathering volume geometry", || {
        ensure!(
            !image.is_null(),
            "missing loaded image for weathering volume"
        );
        let vertices = encode_vertices(|load| {
            let code = unsafe {
                image
                    .add(PE_SHIFT + load)
                    .cast::<[u8; 8]>()
                    .read_unaligned()
            };
            ensure!(
                code[..4] == [0xc5, 0xf8, 0x10, 0x05],
                "changed volume source load at {load:#x}"
            );
            let disp = i32::from_le_bytes(code[4..].try_into().unwrap());
            let source = (load + 8)
                .checked_add_signed(disp as isize)
                .filter(|va| {
                    matches!(
                        *va,
                        0x09ab_0f40
                            | 0x09ab_0380
                            | 0x09aa_db70
                            | 0x09aa_a720
                            | 0x09aa_b460
                            | 0x09ab_b690
                            | 0x09ab_b6f0
                            | 0x09ab_cfd0
                    )
                })
                .context("unverified weathering volume constant address")?;
            Ok(unsafe {
                image
                    .add(PE_SHIFT + source)
                    .cast::<[u32; 4]>()
                    .read_unaligned()
            })
        })?;
        let mut publication = VOLUME
            .lock()
            .ok()
            .context("weathering volume lock poisoned")?;
        ensure!(
            publication.is_none(),
            "weathering volume already initialized"
        );
        let buffer = with_startup_device(|instance, physical, device| {
            let supported = unsafe {
                instance.get_physical_device_format_properties(physical, POSITION_FORMAT)
            };
            ensure!(
                supported
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::VERTEX_BUFFER),
                "weathering vertex format lacks Vulkan vertex buffer support"
            );
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = match unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    vertices.len() as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            } {
                Ok(buffer) => buffer,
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
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            unsafe { buffer.write_full(&vertices)? };
            Ok(Some(buffer))
        })?;
        // The stock constructor can publish null on backing failure and
        // returns void. Retain that outcome independently of guard failures.
        let geometry = buffer.map(|buffer| Arc::new(WeatheringVolumeGeometry { buffer }));
        eprintln!(
            "SkylineVice weathering volume: {VERTEX_COUNT} x {VERTEX_STRIDE} bytes, {:?}",
            geometry.as_ref().map(|geometry| geometry.vertex_buffer())
        );
        *publication = Some(Publication {
            image: image.addr(),
            geometry,
        });
        Ok(())
    })
    .map_or(2, |()| 1)
}
