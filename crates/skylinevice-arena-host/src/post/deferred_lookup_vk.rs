//! Job 62 deferred lookup draws at 06F6A648, 06F6A8FE, 06F6ABB4,
//! 06F6B023, 06F6B3ED and 06F6B7C6. Each pass generates a full-screen
//! triangle from vertex IDs and reads the camera block from VS USER[2].

use crate::startup_deferred_cpu_recipes::DeferredRecipe;
use crate::startup_deferred_tiled_vk::{
    Binding, PreparedTiledBindings, ProxyRaster, Resource, StageBindings, TiledPipeline,
};
use crate::startup_effect_readiness::PassStages;
use crate::startup_reader_chokes::{Lease, Recording, apply_image_access};
use crate::startup_sv_pixel_binding::lower_stage_with_reflection;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::resource_access::{NativeAccess, Want};
use sv_shader::{BindingDetail, DescKind, Descriptor, Options, PushLayout, ResourcePath};
use sv_vkcore::startup_targets::SceneAttachment;
use sv_vkcore::vk_buffers::OwnedBuffer;

fn camera_descriptor<'a>(vertex: &'a [Descriptor], pixel: &[Descriptor]) -> Result<&'a Descriptor> {
    let [camera] = vertex else {
        bail!("lookup VS requires exactly one camera descriptor");
    };
    ensure!(
        camera.kind == DescKind::StorageBuffer
            && camera.detail == BindingDetail::Single
            && camera.set == 0
            && !camera.writable
            && camera.source == ResourcePath::user(2, 0)
            && pixel.is_empty(),
        "lookup resource ABI changed: VS {vertex:?}, PS {pixel:?}"
    );
    Ok(camera)
}

fn camera_bytes(camera: &[u8; 52]) -> [u8; 64] {
    let mut bytes = [0; 64];
    bytes[..camera.len()].copy_from_slice(camera);
    bytes
}

/// The lowerer reserves at least one user dword. In the verified stages
/// the first four user SGPRs are overwritten before scalar use, and the
/// pointer to the camera has already been resolved into a native binding.
fn unused_push(layout: &PushLayout) -> Result<Vec<u32>> {
    match layout.fields.as_slice() {
        [] if layout.dwords == 0 => Ok(Vec::new()),
        [field]
            if field.name == "user"
                && field.at == 0
                && field.dwords == layout.dwords
                && (1..=4).contains(&field.dwords) =>
        {
            Ok(vec![0; field.dwords as usize])
        }
        _ => bail!("lookup stage requires unresolved push data {layout:?}"),
    }
}

fn prepare(
    rec: &Recording<'_>,
    recipe: &DeferredRecipe,
    pixel: u32,
    format: vk::Format,
    camera: &[u8; 52],
) -> Result<Arc<PreparedTiledBindings>> {
    let (db, pass) = recipe
        .pass()
        .context("missing mounted deferred lookup pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = pass.stages
    else {
        bail!("lookup requires a linked graphics pass");
    };
    ensure!(
        (302..=307).contains(&pixel)
            && (vertex.family, vertex.ordinal) == (0, 151)
            && (fragment.family, fragment.ordinal) == (1, pixel),
        "lookup expected VS151/PS{pixel}, found {vertex:?}/{fragment:?}"
    );
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard
        .as_ref()
        .context("deferred lookup has no renderer pool")?;
    ensure!(
        pool.device.handle() == rec.device.handle(),
        "lookup recorder belongs to a different device"
    );
    let lower = |id| {
        let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
        lower_stage_with_reflection(
            &input,
            &Options::default(),
            &Default::default(),
            pool.enabled_shader_features,
        )
        .with_context(|| format!("lower lookup stage {id:?}"))
    };
    let stages = [lower(vertex)?, lower(fragment)?];
    let descriptor = camera_descriptor(&stages[0].descriptors, &stages[1].descriptors)?;
    let vs_push = unused_push(&stages[0].push)?;
    let ps_push = unused_push(&stages[1].push)?;

    // StartupRasterPreset2, StartupColorMaskAll and ClearDisabledDepthStencil.
    let raster = ProxyRaster {
        overestimate: false,
        formats: &[format],
        depth_format: vk::Format::UNDEFINED,
        stencil_format: vk::Format::UNDEFINED,
        vertex_bindings: &[],
        vertex_attributes: &[],
        raster: vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .depth_clamp_enable(false)
            .line_width(1.0),
        depth: vk::PipelineDepthStencilStateCreateInfo::default(),
        blend: &[vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)],
        sample_mask: u32::MAX,
    };
    let pipeline = TiledPipeline::build_with_features(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        pool.enabled_shader_features,
        &stages,
        Some(&raster),
    )?;
    let bytes = camera_bytes(camera);
    let len = bytes.len() as u64;
    let buffer = unsafe {
        let memory = pool
            .owner
            .instance
            .get_physical_device_memory_properties(pool.physical);
        let mut buffer = OwnedBuffer::allocate(
            &pool.device,
            &memory,
            len,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(&bytes)?;
        Arc::new(buffer)
    };
    let binding = Binding {
        source: descriptor.source.clone(),
        binding: descriptor.binding,
        resource: Resource::Buffer(
            vk::DescriptorBufferInfo::default()
                .buffer(buffer.handle())
                .range(len),
        ),
        lease: buffer,
    };
    pipeline.prepare_bindings(&[
        StageBindings {
            bindings: &[binding],
            push: &vs_push,
        },
        StageBindings {
            bindings: &[],
            push: &ps_push,
        },
    ])
}

fn viewport(extent: vk::Extent2D) -> vk::Viewport {
    vk::Viewport {
        x: 0.0,
        y: extent.height as f32,
        width: extent.width as f32,
        height: -(extent.height as f32),
        min_depth: 0.0,
        max_depth: 1.0,
    }
}

pub(crate) fn draw(
    image: usize,
    rec: &mut Recording<'_>,
    recipe: &DeferredRecipe,
    pixel: u32,
    target: Arc<SceneAttachment>,
    camera: &[u8; 52],
) -> Result<()> {
    let dst = target.binding();
    let range = dst.range;
    ensure!(
        rec.dynamic_rendering,
        "deferred lookup needs Vulkan dynamic rendering"
    );
    ensure!(
        *dst.image != vk::Image::null()
            && *dst.view != vk::ImageView::null()
            && dst.extent.width != 0
            && dst.extent.height != 0
            && dst.format != vk::Format::UNDEFINED
            && dst.samples == vk::SampleCountFlags::TYPE_1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1
            && target
                .image_usage()
                .contains(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED),
        "lookup PS{pixel} needs a single-sample, one-layer, one-mip sampled color target"
    );
    let bindings = prepare(rec, recipe, pixel, dst.format, camera)?;
    bindings.validate_recording(rec, true)?;
    let lease: Lease = target.clone();
    let transition = |rec: &mut Recording<'_>, state| {
        apply_image_access(
            rec,
            image,
            *dst.image,
            dst.format,
            Some((1, 1)),
            None,
            Want::State(state),
            &lease,
        )
    };
    transition(rec, NativeAccess::ColorAttachment.state())?;
    let area = vk::Rect2D::default().extent(dst.extent);
    let colors = [vk::RenderingAttachmentInfo::default()
        .image_view(*dst.view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::DONT_CARE)
        .store_op(vk::AttachmentStoreOp::STORE)];
    let rendering = vk::RenderingInfo::default()
        .render_area(area)
        .layer_count(1)
        .color_attachments(&colors);
    unsafe {
        rec.device.cmd_begin_rendering(rec.command, &rendering);
        rec.device
            .cmd_set_viewport(rec.command, 0, &[viewport(dst.extent)]);
        rec.device.cmd_set_scissor(rec.command, 0, &[area]);
        let result = bindings.draw_vertices(rec, 3, 1);
        rec.device.cmd_end_rendering(rec.command);
        result?;
    }
    let mut sampled = NativeAccess::Sampled.state();
    sampled.stage |= vk::PipelineStageFlags2::COMPUTE_SHADER;
    transition(rec, sampled)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_lookup_camera_and_clip() {
        let camera = std::array::from_fn(|i| (i + 1) as u8);
        let bytes = camera_bytes(&camera);
        assert_eq!(bytes[..52], camera);
        assert_eq!(bytes[52..], [0; 12]);
        let vp = viewport(vk::Extent2D {
            width: 128,
            height: 32,
        });
        assert_eq!((vp.x, vp.y, vp.width, vp.height), (0.0, 32.0, 128.0, -32.0));
    }

    #[test]
    fn deferred_lookup_resource_contract() {
        let mut camera = Descriptor {
            set: 0,
            binding: 7,
            kind: DescKind::StorageBuffer,
            source: ResourcePath::user(2, 0),
            writable: false,
            detail: BindingDetail::Single,
        };
        let check = |d: &Descriptor| camera_descriptor(std::slice::from_ref(d), &[]).is_ok();
        assert!(check(&camera));
        assert!(camera_descriptor(&[camera.clone()], &[camera.clone()]).is_err());
        camera.writable = true;
        assert!(!check(&camera));
        camera.writable = false;
        camera.source = ResourcePath::user(2, 4);
        assert!(!check(&camera));
    }

    #[test]
    fn deferred_lookup_no_unresolved_scalars() {
        let mut push = PushLayout {
            dwords: 4,
            fields: vec![sv_shader::PushField {
                name: "user".into(),
                at: 0,
                dwords: 4,
            }],
        };
        assert_eq!(unused_push(&push).unwrap(), [0; 4]);
        push.fields[0].name = "buffer_stride_0".into();
        assert!(unused_push(&push).is_err());
    }
}
