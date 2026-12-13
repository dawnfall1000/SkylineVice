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

pub(super) fn constants(bytes: &[u8]) -> Result<(Resource, Lease)> {
    ensure!(!bytes.is_empty(), "empty water constants");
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

#[derive(Clone, Copy, Debug)]
pub(super) struct Access {
    pub(super) image: vk::Image,
    pub(super) format: vk::Format,
    pub(super) range: vk::ImageSubresourceRange,
    pub(super) storage: bool,
    pub(super) immutable: bool,
    pub(super) read_old: bool,
    pub(super) generation: u64,
    pub(super) alias: bool,
}

pub(super) fn image_resource(view: vk::ImageView, access: Access) -> Resource {
    // The eager TXD upload publishes a read-only image to every shader
    // stage. Ocean-owned images alternate between writes and sampled reads.
    let layout = if access.immutable {
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
    } else {
        vk::ImageLayout::GENERAL
    };
    Resource::Image {
        info: vk::DescriptorImageInfo::default()
            .image_view(view)
            .image_layout(layout),
        format: access.format,
        comp: Comp::Float,
        dim: ImageDim::D2,
        arrayed: false,
        multisampled: false,
        storage: access.storage,
        mip_count: access.range.level_count,
    }
}

// 01BC6090 creates the persistent spectrum and final targets as 2D
// single-level images. The default alias has no independent subrange.
// Only these exact targets can use this path.
pub(super) fn persistent(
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
        alias: false,
        lease: Arc::new((view, owner)),
    })
}

pub(super) struct Step {
    pub(super) variation: usize,
    pub(super) bindings: Arc<PreparedTiledBindings>,
    pub(super) groups: [u32; 3],
    pub(super) accesses: Vec<Access>,
}

// Prepare only. A complete packet still needs producer readiness, alias
// transitions and a live recording before it can enter the queue.
pub(super) fn prepare(m: &dyn TitleMemory, image: usize, ocean: &Ocean) -> Result<Vec<Step>> {
    // The ClearExtra branch sends the R16 primary directly to CS728.
    prepare_impl(m, image, ocean, vk::Format::R16_SFLOAT)
}

pub(super) fn prepare_keyframe(
    m: &dyn TitleMemory,
    image: usize,
    ocean: &Ocean,
) -> Result<Vec<Step>> {
    // 0249EBAD passes the keyframe ring's R32 destination to 061545E0.
    ensure!(
        ocean.dispatches.last().is_some_and(|d| d.variation == 3),
        "keyframe requires CS728 output"
    );
    prepare_impl(m, image, ocean, vk::Format::R32_SFLOAT)
}

fn prepare_impl(
    m: &dyn TitleMemory,
    image: usize,
    ocean: &Ocean,
    primary_format: vk::Format,
) -> Result<Vec<Step>> {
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
                let access = Access {
                    image,
                    format,
                    range,
                    storage: false,
                    immutable: true,
                    read_old: false,
                    generation: 0,
                    alias: false,
                };
                accesses.push(access);
                return Ok((image_resource(view, access), lease));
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
                (3, Input::Storage(0x0B17_758A)) => {
                    persistent(m, image, record, primary_format, extent, true)?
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
            let access = Access {
                image: v.image,
                format: v.format,
                range: v.range,
                storage,
                immutable: false,
                read_old: false,
                generation: v.generation,
                alias: v.alias,
            };
            accesses.push(access);
            Ok((image_resource(v.view, access), v.lease))
        });
        match bound {
            Ok(bindings) => steps.push(Step {
                variation: d.variation,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_keeps_upload_layout_and_transforms_stay_general() {
        for (immutable, storage, expected) in [
            (true, false, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            (false, false, vk::ImageLayout::GENERAL),
            (false, true, vk::ImageLayout::GENERAL),
        ] {
            let access = Access {
                image: vk::Image::null(),
                format: vk::Format::R16_SFLOAT,
                range: vk::ImageSubresourceRange::default().level_count(1),
                storage,
                immutable,
                read_old: false,
                generation: if immutable { 0 } else { 1 },
                alias: false,
            };
            let Resource::Image {
                info,
                storage: writable,
                ..
            } = image_resource(vk::ImageView::null(), access)
            else {
                panic!("expected ocean image");
            };
            assert_eq!(info.image_layout, expected);
            assert_eq!(writable, storage);
        }
    }
}
