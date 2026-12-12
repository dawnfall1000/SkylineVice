//! Forward model visibility from 00300380, 063EEB00 and 01319F00.
//! One private row per draw. CS656 writes the actual mesh task count and
//! visible IDs. No CPU readback or indirect-count approximation.
use super::{
    model_pipeline,
    model_work::ModelWork,
    title_mem::{ImageMemory, LaneSlot, TitleMemory},
};
use crate::startup_reader_chokes::{ImageRole, ImageUse, NativeBinding, Recording};
use crate::startup_reader_draws::{self as draws, DescriptorResource, DescriptorWrite};
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::{self, EnabledShaderFeatures};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::startup_prim_texfamily::acquire_sampled_view;
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, Stage};

pub(super) fn contract(shader: &Lowered) -> Result<()> {
    use BindingDetail::*;
    use DescKind::*;
    ensure!(
        shader.stage == Stage::Compute
            && shader.key.family == 5
            && shader.key.ordinal == 656
            && shader.workgroup == Some([64, 1, 1]),
        "CS656 stage mismatch"
    );
    ensure!(
        shader.push.dwords == 7
            && shader.push.fields.len() == 2
            && shader
                .push
                .field("user")
                .is_some_and(|f| f.at == 0 && f.dwords == 6)
            && shader
                .push
                .field("buffer_stride_5")
                .is_some_and(|f| f.at == 6 && f.dwords == 1),
        "CS656 push mismatch {:?}",
        shader.push
    );
    ensure!(!shader.requires_explicit_gather_lod(), "CS656 missing integral red gather lowering");
    let array = "USER[0]{0x20}+0x0[]";
    let bindings = [
        (StorageBuffer, Single, "USER[2]+0x10"),
        (StorageBuffer, RuntimeBufferArray { entry_bytes: 16 }, array),
        (StorageBuffer, Single, "USER[2]+0x0"),
        (
            SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            Single,
            "USER[2]+0x20",
        ),
        (StorageBuffer, Single, "USER[2]+0x50"),
        (
            TexelBuffer {
                storage: true,
                comp: Comp::Uint,
            },
            TexelStoreChannels { channels: 1 },
            "USER[2]+0x40",
        ),
        (
            Sampler {
                static_words: Some([438, 16773120, 173015040, 0]),
            },
            Single,
            "USER[65535][0xffffffff]+0x0",
        ),
        (
            StorageBuffer,
            RuntimeBufferStrides { array_binding: 1 },
            array,
        ),
    ];
    ensure!(
        shader.descriptors.len() == bindings.len(),
        "CS656 descriptor count"
    );
    for (i, (kind, detail, path)) in bindings.into_iter().enumerate() {
        ensure!(
            shader.descriptors.iter().any(|d| d.set == 0
                && d.binding == i as u32
                && d.kind == kind
                && d.detail == detail
                && d.writable == matches!(i, 4 | 5)
                && d.source.key() == path),
            "CS656 descriptor {i} expected {path}"
        );
    }
    Ok(())
}

pub(super) struct Cull {
    pub memory: vk::PhysicalDeviceMemoryProperties,
    pub limits: vk::PhysicalDeviceLimits,
    pub output: NativeBinding,
    pub indirect: vk::Buffer,
    buffers: [vk::DescriptorBufferInfo; 6],
    shader: Arc<Lowered>,
    groups: u32,
    depth: vk::ImageView,
}
impl Cull {
    pub(super) fn dispatch(&self, rec: &mut Recording<'_>) -> Result<()> {
        let NativeBinding::Buffer { buffer, range, .. } = &self.output else {
            bail!("missing CS656 output")
        };
        model_pipeline::record(
            rec,
            &self.shader,
            self.buffers,
            *buffer,
            *range,
            self.depth,
            self.groups,
        )
    }
}

fn depth(image: usize, mem: &impl TitleMemory, rec: &mut Recording<'_>) -> Result<vk::ImageView> {
    let frame = rec.key.context("CS656 missing recording generation")?;
    let phase = mem.global_ptr(0x0d65_c1d0)?;
    ensure!(phase != 0, "CS656 missing phase");
    // 01319F00 selects the whole job65 destination or the engine black view.
    let pyramid = mem.u32_at(phase + 0x5e00)? & 8 != 0;
    let record = if pyramid {
        mem.global_ptr(0x0b3e_fca0)?
    } else {
        let black = mem.global_ptr(0x0e76_9ef0)?;
        ensure!(black != 0, "CS656 missing black view owner");
        mem.u64_at(black + 40)? as usize
    };
    let view = acquire_sampled_view(image, record, None)
        .with_context(|| format!("CS656 sampled record {record:#x} pyramid={pyramid}"))?;
    if pyramid {
        crate::startup_output::startup_row180_effects::require_model_pyramid(image, frame, &view)?;
        ensure!(
            view.format() == vk::Format::R32_SFLOAT,
            "CS656 pyramid format {:?}",
            view.format()
        );
    } else {
        ensure!(
            matches!(
                view.format(),
                vk::Format::R8G8B8A8_UNORM | vk::Format::B8G8R8A8_UNORM | vk::Format::R32_SFLOAT
            ),
            "CS656 black texture format {:?}",
            view.format()
        );
    }
    let native = view.image();
    ensure!(
        view.view_type() == vk::ImageViewType::TYPE_2D
            && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && native.extent.depth == 1,
        "CS656 needs sampled 2D texture"
    );
    let lease = Arc::new(view.clone());
    let binding = NativeBinding::Image {
        owner: "texfamily",
        role: ImageRole::Sampled,
        image: native.image,
        view: view.view(),
        format: view.format(),
        extent: native.extent,
        usage: native.usage,
        range: view.range(),
        dimensions: (native.mips, native.layers),
        clear: None,
        lease: lease.clone(),
    };
    (rec.retain)(lease)?;
    let mut write = [DescriptorWrite {
        set: 0,
        binding: 3,
        ty: vk::DescriptorType::SAMPLED_IMAGE,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Image {
            binding,
            layout_use: ImageUse::ComputeSampled,
        },
    }];
    draws::prepare_compute_images(rec, image, &mut write)?;
    ensure!(
        matches!(
            write[0].resource,
            DescriptorResource::Image {
                layout_use: ImageUse::ComputeSampled,
                ..
            }
        ),
        "CS656 depth must be read only"
    );
    Ok(view.view())
}

fn window(
    buffer: vk::Buffer,
    offset: u64,
    range: u64,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<vk::DescriptorBufferInfo> {
    ensure!(
        buffer != vk::Buffer::null()
            && offset % limits.min_storage_buffer_offset_alignment.max(1) == 0
            && range > 0
            && range % 4 == 0
            && range <= u64::from(limits.max_storage_buffer_range)
            && offset.checked_add(range).is_some(),
        "CS656 invalid storage window {buffer:?}+{offset:#x}/{range:#x}"
    );
    Ok(vk::DescriptorBufferInfo::default()
        .buffer(buffer)
        .offset(offset)
        .range(range))
}

pub(super) fn prepare(
    image: usize,
    rec: &mut Recording<'_>,
    enabled: EnabledShaderFeatures,
    tls: usize,
    work: &ModelWork,
    shader: Arc<Lowered>,
    mesh: &NativeBinding,
    meshlets: u32,
) -> Result<Cull> {
    use vk::{BufferUsageFlags as U, FormatFeatureFlags2 as F, MemoryPropertyFlags as M};
    let frame = rec.key.context("CS656 missing frame")?;
    // Variations 2 and 3 share CS656. Phase 65 uses the alternate
    // camera product and its own registered variation.
    ensure!(work.phase != 65, "CS656 phase 65 needs variation 3 registration");
    ensure!(
        enabled.runtime_descriptor_array() && enabled.storage_buffer_array_non_uniform_indexing(),
        "CS656 needs runtime storage buffer indexing"
    );
    let caps = enabled.mesh_shader()?;
    ensure!(
        work.count == meshlets
            && meshlets != 0
            && meshlets <= caps.max_work_group_count[0]
            && meshlets <= caps.max_work_group_total_count,
        "CS656 wrapper count {} vs mesh header {meshlets}",
        work.count
    );
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset: 0,
        lease,
        ..
    } = mesh
    else {
        bail!("CS656 needs a meshlet buffer at its descriptor base")
    };
    let (limits, memory, subgroup, features, core) =
        vk_device::with_startup_device(|instance, physical, device| {
            ensure!(
                device.handle() == rec.device.handle(),
                "CS656 renderer mismatch"
            );
            let mut sg = vk::PhysicalDeviceSubgroupProperties::default();
            let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut sg);
            let mut format = vk::FormatProperties3::default();
            // SAFETY: all queries use the physical device of this recording.
            unsafe {
                instance.get_physical_device_properties2(physical, &mut props);
                instance.get_physical_device_format_properties2(
                    physical,
                    vk::Format::R32_UINT,
                    &mut vk::FormatProperties2::default().push_next(&mut format),
                );
                Ok((
                    props.properties.limits,
                    instance.get_physical_device_memory_properties(physical),
                    sg.subgroup_size,
                    format.buffer_features,
                    instance.get_physical_device_features(physical),
                ))
            }
        })?;
    ensure!(
        features.contains(F::UNIFORM_TEXEL_BUFFER | F::STORAGE_TEXEL_BUFFER)
            && meshlets <= limits.max_texel_buffer_elements
            && work.groups <= limits.max_compute_work_group_count[0],
        "CS656 queue or dispatch exceeds device limits"
    );
    contract(&shader)?;
    crate::startup_sv_pixel_binding::check_enabled_features(&shader, enabled)?;
    ensure!(
        shader.required_subgroup_size.is_none_or(|n| n == subgroup)
            && shader.uses_lds_dwords.saturating_mul(4) <= limits.max_compute_shared_memory_size,
        "CS656 subgroup/LDS limits"
    );
    for op in shader.spirv[5..]
        .chunks_exact(2)
        .take_while(|op| op[0] == 0x20011)
    {
        if op[1] == 56 {
            ensure!(
                core.shader_storage_image_write_without_format != 0
                    && features.contains(F::STORAGE_WRITE_WITHOUT_FORMAT),
                "CS656 R32_UINT formatless write unavailable"
            );
        }
    }
    let mem = ImageMemory::live()?;
    let camera_slot = LaneSlot::read(&mem, tls)?.slot();
    ensure!(camera_slot < 5, "CS656 projection row {camera_slot}");
    let mut camera = [0u8; 288];
    mem.read(
        mem.global(sv_core::sym!("RetailCameraProjectionParameterRows") as u32) + 288 * camera_slot,
        &mut camera,
    )?;
    let blob = work.blob();
    let constants = work.constants(&mem)?;
    let mesh_info = window(*buffer, *offset, *range, &limits)?;
    (rec.retain)(lease.clone())?;
    // The array metadata has a descriptor count followed by two raw
    // strides. All CS656 source accesses use byte offsets.
    let mut upload = |bytes: &[u8]| -> Result<_> {
        let slice = draws::upload(image, bytes, U::STORAGE_BUFFER)?;
        ensure!(
            slice.range >= bytes.len() as u64,
            "CS656 short storage upload"
        );
        (rec.retain)(slice.lease)?;
        window(slice.buffer, slice.offset, bytes.len() as u64, &limits)
    };
    let inputs = [
        upload(&constants)?,
        upload(&blob)?,
        mesh_info,
        upload(&camera)?,
        upload([2u32, 0, 0].map(u32::to_le_bytes).as_flattened())?,
    ];
    let size = u64::from(meshlets) * 4;
    // SAFETY: these are new private allocations from the recording device.
    // The GPU atomic writes X, preserving Y=Z=1 even if no meshlets survive.
    let (arguments, queue) = unsafe {
        let mut args = OwnedBuffer::allocate(
            rec.device,
            &memory,
            12,
            U::STORAGE_BUFFER | U::INDIRECT_BUFFER,
            M::HOST_VISIBLE,
        )?;
        args.write_full([0u32, 1, 1].map(u32::to_le_bytes).as_flattened())?;
        let queue = OwnedBuffer::allocate(
            rec.device,
            &memory,
            size,
            U::STORAGE_TEXEL_BUFFER | U::UNIFORM_TEXEL_BUFFER,
            M::DEVICE_LOCAL,
        )?;
        (Arc::new(args), Arc::new(queue))
    };
    let indirect = arguments.handle();
    let args = window(indirect, 0, 12, &limits)?;
    (rec.retain)(arguments)?;
    // The shared texel provider requires an allocation-owner lease for
    // both usages, independently of the compute storage view.
    let owner: Arc<dyn Send + Sync> = queue.clone();
    crate::startup_texel_views::mark_texel_capable(queue.handle(), Arc::downgrade(&owner));
    (rec.retain)(owner)?;
    let output = NativeBinding::Buffer {
        owner: "model visibility queue",
        buffer: queue.handle(),
        offset: 0,
        range: size,
        shader_offset: 0,
        element_stride: Some(4),
        format: Some(vk::Format::R32_UINT),
        lease: queue,
    };
    let depth = depth(image, &mem, rec)?;
    sv_core::startup_guard_log::observe_once("model cull inputs", work.phase as u64, || {
        format!(
            "phase={} frame={frame:?} camera={camera_slot} depth={depth:?} groups={} meshlets={meshlets} mesh={mesh_info:?}",
            work.phase, work.groups
        )
    });
    Ok(Cull {
        memory,
        limits,
        output,
        indirect,
        shader,
        buffers: [inputs[0], inputs[1], inputs[2], inputs[3], args, inputs[4]],
        groups: work.groups,
        depth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    #[test]
    fn model_storage_subranges() {
        let l = vk::PhysicalDeviceLimits {
            min_storage_buffer_offset_alignment: 16,
            max_storage_buffer_range: 256,
            ..Default::default()
        };
        let b = vk::Buffer::from_raw(1);
        assert!(window(b, 16, 244, &l).is_ok());
        for (off, len) in [(1, 4), (0, 0), (0, 3), (0, 260), (u64::MAX - 15, 16)] {
            assert!(window(b, off, len, &l).is_err());
        }
    }
}
