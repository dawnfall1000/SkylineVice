//! Native images behind the default aliases and transform pairs of 01BC6090.
use super::{
    water_ocean::Ocean, water_ocean_bind::Input, water_ocean_packet, water_placement::WaterView,
    water_txd,
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_deferred_tiled_vk::{PreparedTiledBindings, Resource};
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::{Lease, NativeBinding};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_shader::{Comp, ImageDim};

fn constants(bytes: &[u8; 112]) -> Result<(Resource, Lease)> {
    crate::vk_device::with_startup_device(|instance, physical, device| {
        // SAFETY: the buffer is private until the complete coherent write.
        let mut buf = unsafe {
            sv_vkcore::vk_buffers::OwnedBuffer::allocate(
                device,
                &instance.get_physical_device_memory_properties(physical),
                bytes.len() as u64,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?
        };
        unsafe {
            buf.write_full(bytes)?;
        }
        Ok((
            Resource::Buffer(
                vk::DescriptorBufferInfo::default()
                    .buffer(buf.handle())
                    .range(bytes.len() as u64),
            ),
            Arc::new(buf) as Lease,
        ))
    })
}

fn image_resource(view: vk::ImageView, format: vk::Format, levels: u32, storage: bool) -> Resource {
    Resource::Image {
        info: vk::DescriptorImageInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::GENERAL),
        format,
        comp: Comp::Float,
        dim: ImageDim::D2,
        arrayed: false,
        multisampled: false,
        storage,
        mip_count: levels,
    }
}

// 01BC6090 creates the persistent spectrum and final targets as 2D
// single-level images. The default alias has no independent subrange.
// Only these exact targets can use this path.
fn persistent(
    m: &dyn TitleMemory,
    image: usize,
    record: usize,
    expected: vk::Format,
    extent: vk::Extent2D,
    storage: bool,
) -> Result<WaterView> {
    let key = super::water_jobs::backing(m, record)?;
    let owner = tex::resolve_backing(image, key).context("ocean persistent backing unavailable")?;
    let native = &owner.image;
    ensure!(
        native.format == expected
            && native.extent
                == vk::Extent3D {
                    width: extent.width,
                    height: extent.height,
                    depth: 1
                }
            && native.layers == 1
            && native.mips == 1
            && owner.desc.kind == 1
            && !native.depth
            && native
                .usage
                .contains(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE),
        "ocean target {key:#x} {:?} {:?} mips={} expected {expected:?} {extent:?}",
        native.format,
        native.extent,
        native.mips
    );
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .layer_count(1)
        .level_count(1);
    let view = crate::vk_device::with_startup_device(|_, _, device| {
        let flags = if storage {
            vk::ImageUsageFlags::STORAGE
        } else {
            vk::ImageUsageFlags::SAMPLED
        };
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(flags);
        let info = vk::ImageViewCreateInfo::default()
            .image(native.image)
            .format(expected)
            .view_type(vk::ImageViewType::TYPE_2D)
            .subresource_range(range)
            .components(if storage {
                vk::ComponentMapping::default()
            } else {
                native.swizzle
            })
            .push_next(&mut usage);
        // SAFETY: the backing lease owns this exact format and range.
        Ok(crate::vk_targets::OwnedImageView {
            device: device.clone(),
            view: unsafe { device.create_image_view(&info, None) }?,
        })
    })?;
    Ok(WaterView {
        image: native.image,
        view: view.view,
        format: expected,
        range,
        extent,
        generation: owner.generation,
        lease: Arc::new((view, owner)),
    })
}

pub(super) struct Step {
    pub(super) bindings: Arc<PreparedTiledBindings>,
    pub(super) groups: [u32; 3],
    pub(super) accesses: Vec<(vk::Image, vk::ImageSubresourceRange, bool)>,
}

// Prepare only. A complete packet still needs producer readiness, alias
// transitions and a live recording before it can enter the queue.
pub(super) fn prepare(m: &dyn TitleMemory, image: usize, ocean: &Ocean) -> Result<Vec<Step>> {
    let bank = crate::startup_row181_rest::water_programs(image)?;
    let stages = &ocean.dispatches;
    let extent = vk::Extent2D {
        width: stages
            .iter()
            .find(|d| d.variation == 2)
            .context("ocean columns")?
            .groups[0],
        height: stages
            .iter()
            .find(|d| d.variation == 1)
            .context("ocean rows")?
            .groups[1],
    };
    let constants = constants(&ocean.constants)?;
    let mut transforms = std::collections::BTreeMap::new();
    let mut spectrum = None;
    let mut steps = Vec::new();
    let mut errors = Vec::new();
    for d in stages {
        let program = bank.ocean(d.variation)?;
        let mut accesses = Vec::new();
        let bound = water_ocean_packet::prepare(&program, |input| {
            let (storage, semantic, records) = match input {
                Input::Constants => return Ok(constants.clone()),
                Input::Sampled(s) => (false, s, &d.sampled),
                Input::Storage(s) => (true, s, &d.storage),
                Input::StaticSampler => bail!("pipeline must own static sampler"),
            };
            let record = records
                .iter()
                .find(|(slot, _)| *slot == semantic)
                .context("unpublished ocean semantic")?
                .1;
            if input == Input::Sampled(0x0B17_757C) {
                let NativeBinding::Image {
                    image,
                    view,
                    format,
                    range,
                    lease,
                    ..
                } = water_txd::acquire(m, record)?
                else {
                    bail!("CS725 dictionary is a buffer")
                };
                accesses.push((image, range, false));
                return Ok((
                    image_resource(view, format, range.level_count, false),
                    lease,
                ));
            }
            let v = match (d.variation, input) {
                (0, Input::Storage(0x0B17_7588)) => {
                    let v = persistent(m, image, record, vk::Format::R32G32_SFLOAT, extent, true)?;
                    spectrum = Some((v.image, v.generation));
                    v
                }
                (1, Input::Sampled(0x0B17_757A)) => {
                    let v = persistent(m, image, record, vk::Format::R32G32_SFLOAT, extent, false)?;
                    if stages.first().is_some_and(|s| s.variation == 0) {
                        ensure!(
                            spectrum == Some((v.image, v.generation)),
                            "spectrum generation mismatch"
                        );
                    }
                    v
                }
                (1 | 2, Input::Storage(_)) => {
                    let (reader, format) = transform_output(d.variation, semantic)?;
                    let key = super::water_jobs::backing(m, record)?;
                    let (dst, src) =
                        super::water_placement::transform(image, key, record, format, extent)?;
                    ensure!(
                        transforms.insert(reader, (key, src)).is_none(),
                        "duplicate ocean output"
                    );
                    dst
                }
                (2..=4, Input::Sampled(_)) => {
                    let (key, src) = transforms
                        .remove(&semantic)
                        .context("missing ocean producer")?;
                    ensure!(
                        super::water_jobs::backing(m, record)? == key,
                        "ocean input does not reference writer"
                    );
                    src
                }
                (4, Input::Storage(0x0B17_7586)) => {
                    // 01BC6090 can use a keyed target for grid+70.
                    // world70zg cascade 2 publishes its +78 UAV in row 252.
                    let key = super::water_jobs::backing(m, record)?;
                    if tex::resolve_backing(image, key).is_some() {
                        persistent(m, image, record, vk::Format::R16G16_SFLOAT, extent, true)?
                    } else {
                        super::water_placement::early_output(
                            image,
                            key,
                            record,
                            vk::Format::R16G16_SFLOAT,
                            extent,
                        )?
                    }
                }
                (4, Input::Storage(0x0B17_758A)) => {
                    persistent(m, image, record, vk::Format::R16_SFLOAT, extent, true)?
                }
                _ => bail!("unverified CS{} ocean target {input:x?}", 725 + d.variation),
            };
            accesses.push((v.image, v.range, storage));
            Ok((
                image_resource(v.view, v.format, v.range.level_count, storage),
                v.lease,
            ))
        });
        match bound {
            Ok(bindings) => steps.push(Step {
                bindings,
                groups: d.groups,
                accesses,
            }),
            Err(err) => errors.push(err.context(format!("CS{}", 725 + d.variation))),
        }
    }
    if !errors.is_empty() {
        let first = errors.remove(0);
        return Err(first.context(format!(
            "{} prepared, additional ocean failures {errors:?}",
            steps.len()
        )));
    }
    Ok(steps)
}

fn transform_output(variation: usize, semantic: u32) -> Result<(u32, vk::Format)> {
    for slot in [0x0B17_7572, 0x0B17_7574, 0x0B17_7576, 0x0B17_7578] {
        if let Ok((writer, format)) = super::water_jobs::transform_slot(variation, slot) {
            if writer == semantic {
                return Ok((slot, format));
            }
        }
    }
    bail!("unknown ocean transform {variation} output {semantic:#x}")
}
