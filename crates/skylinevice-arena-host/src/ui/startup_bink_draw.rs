//! Native rage_bink pass, split at stock extraction/constant packing and at
//! the two immediate-mode vertex producers. No guest shader tables are built.
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_bink::{BinkEffect, BinkPassViews};
use crate::startup_bink_frames::{self as frames, rd};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, NativeDraw, Table,
};
use crate::startup_sv_pixel_binding::binder::{
    self, BindPlan, FixedGraphics, PassUserData, SvRoute,
};
use anyhow::{Context, Result, bail, ensure};
use ash::{
    Device,
    vk::{self, Handle},
};
use std::{cell::RefCell, sync::Arc};

const TEXTURE: u16 = 1; // +0..4: Y, Cb/Cr, A, HDR in extracted order
const LUT: u16 = 6;
const VIDEO: u16 = 7;
const TRANSFORM: u16 = 8;
const PROJECTION: u16 = 9;
const NAMES: [&str; 4] = [
    "bink_opaque",
    "bink_alpha",
    "bink_hdr_opaque",
    "bink_hdr_alpha",
];
const STRIDE: usize = 24;

struct Pass {
    plan: BindPlan,
    route: SvRoute<(u64, vk::Format, vk::Format, vk::PrimitiveTopology, u8)>,
    attrs: Vec<vk::VertexInputAttributeDescription>,
}

pub(crate) struct DrawPasses {
    passes: [Pass; 4],
}

impl DrawPasses {
    pub(crate) fn prepare(ready: &EffectReadiness, effect: &BinkEffect) -> Result<Self> {
        let entry = ready.effect("rage_bink").context("rage_bink not mounted")?;
        let mut passes = Vec::new();
        for (i, pass) in effect.passes.iter().enumerate() {
            let ordinal = usize::from(pass.technique);
            let pass_row = entry
                .pass(ordinal, 0)
                .context("missing rage_bink pass zero")?;
            ensure!(
                pass_row.record == pass.record,
                "different rage_bink pass record"
            );
            let link = crate::startup_native_pass_slots::link_graphics_pass(
                ready,
                entry,
                "rage_bink",
                pass_row.ordinal,
                &mut |class, hash| {
                    let slot = match (class, hash) {
                        (0, 0x67b0_56a7) => TEXTURE,
                        (0, 0xfb94_d43e) => TEXTURE + 1,
                        (0, 0x483b_a257) => TEXTURE + 2,
                        (0, 0xc05b_baf3) => TEXTURE + 3,
                        (0, 0xcea8_5a13) => TEXTURE + 4,
                        (0, 0xd0f9_4b0b) => LUT,
                        (3, 0xed10_3734) => VIDEO,
                        (0, 0x1d97_0b17) => TRANSFORM,
                        (3, 0x0748_7391) => PROJECTION,
                        _ => return 0,
                    };
                    slot << 2
                },
            )?;
            ensure!(
                link.misses.is_empty(),
                "{} unjoined fields: {:?}",
                NAMES[i],
                link.misses
            );
            let identity = crate::startup_menu_sv_routes::PassIdentity::of_ordinal(
                ready,
                "rage_bink",
                ordinal,
                0,
            )?;
            let route = SvRoute::for_identity(ready, identity, Default::default())?;
            let programs: Vec<_> = route
                .stages
                .iter()
                .map(binder::LoweredStage::program)
                .collect();
            let plan = binder::plan(
                &PassUserData::from_link_bytes(link.user)?,
                &link.keys(),
                &programs,
            )?;
            plan.require_complete()?;
            let vertex = route
                .stages
                .iter()
                .find(|p| p.flags == vk::ShaderStageFlags::VERTEX)
                .context("missing Bink VS")?;
            let extension = &ready.catalog().bytes()[ready
                .stage(pass.vertex)
                .context("missing Bink vertex header")?
                .extension
                .clone()];
            use sv_shader::fetch::{self, DeclarationElement as E};
            let attrs = fetch::attributes(
                &fetch::resolve_slots(&vertex.lowered.vertex_fetches, extension)?,
                &[
                    E {
                        semantic: 0,
                        engine_format: 0x06,
                        offset: 0,
                        stream: 0,
                    },
                    E {
                        semantic: 24,
                        engine_format: 0x1c,
                        offset: 12,
                        stream: 0,
                    },
                    E {
                        semantic: 28,
                        engine_format: 0x10,
                        offset: 16,
                        stream: 0,
                    },
                ],
                &[24],
            )?
            .into_iter()
            .map(|attribute| -> Result<_> {
                let format = crate::vk_formats::engine_format_to_vk(attribute.engine_format, 0)
                    .context("Bink vertex format")?
                    .format;
                Ok(vk::VertexInputAttributeDescription {
                    location: attribute.location,
                    binding: u32::from(attribute.binding),
                    format,
                    offset: attribute.offset,
                })
            })
            .collect::<Result<Vec<_>>>()?;
            binder::check_vertex_inputs(&route.stages, &attrs)?;
            passes.push(Pass { plan, route, attrs });
        }
        Ok(Self {
            passes: passes.try_into().ok().context("missing Bink techniques")?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lane {
    Offscreen,
    Ui,
}
impl Lane {
    fn count(self) -> usize {
        if self == Self::Offscreen { 4 } else { 3 }
    }
    fn name(self) -> &'static str {
        if self == Self::Offscreen {
            "offscreen"
        } else {
            "direct_ui"
        }
    }
    fn index(i: u32) -> Result<Self> {
        match i {
            0 => Ok(Self::Offscreen),
            1 => Ok(Self::Ui),
            _ => bail!("unknown Bink caller lane {i}"),
        }
    }
}

struct Prepared {
    image: usize,
    movie: usize,
    hbink: usize,
    camera: usize,
    lane: Lane,
    set: usize,
    roots: [usize; 5],
    lut: usize,
    constants: [u8; 0xa0],
    vertices: Option<Box<[u8]>>,
}
#[derive(Clone, Copy)]
struct Offscreen {
    image: usize,
    view: usize,
    request: usize,
}
thread_local! {
    static DRAW: RefCell<Option<Prepared>> = const { RefCell::new(None) };
    static OFFSCREEN: RefCell<Option<Offscreen>> = const { RefCell::new(None) };
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_target(
    image: usize,
    view: usize,
    tcb: usize,
    request: usize,
) -> u32 {
    frames::ffi("offscreen_target", 0, 0, || {
        ensure!(tcb != 0 && request != 0, "missing offscreen request or TCB");
        if view != 0 {
            movie_attachment(image, view)?;
        }
        OFFSCREEN.with_borrow_mut(|current| {
            *current = Some(Offscreen {
                image,
                view,
                request,
            })
        });
        Ok(())
    })
}

fn scoped_target(image: usize) -> Result<Offscreen> {
    let target = OFFSCREEN
        .with_borrow(|current| *current)
        .context("no offscreen Bink target selected")?;
    ensure!(
        target.image == image && target.view != 0,
        "missing selected native movie target"
    );
    Ok(target)
}

fn movie_attachment(image: usize, view: usize) -> Result<NativeBinding> {
    let binding = chokes::resolve_attachment(image, view).context("no native movie frame view")?;
    let NativeBinding::Image {
        owner: "texfamily",
        role: ImageRole::Color,
        format: vk::Format::R8G8B8A8_UNORM,
        image: handle,
        range,
        ..
    } = &binding
    else {
        bail!("offscreen Bink target is not the native UNORM frame-texture alias");
    };
    let backing = unsafe { rd::<usize>(view + 8) };
    let texture = crate::startup_prim_texfamily::resolve_backing(image, backing)
        .context("offscreen Bink frame backing has retired")?;
    ensure!(
        texture.image.image == *handle
            && texture.desc.fmt == 0x1d
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "offscreen Bink target does not match the sRGB frame backing"
    );
    Ok(binding)
}

fn vertex(vertices: &mut Vec<u8>, xy: [u8; 8], color: u32, uv: [f32; 2]) {
    vertices.extend(xy);
    vertices.extend([0; 4]);
    vertices.extend(color.to_le_bytes());
    vertices.extend(uv.into_iter().flat_map(f32::to_le_bytes));
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_offscreen(
    image: usize,
    alpha: u32,
    frame: usize,
) -> u32 {
    frames::ffi("offscreen_draw", 0, 0, || {
        let mut p = DRAW
            .with_borrow_mut(Option::take)
            .context("no prepared offscreen Bink draw")?;
        ensure!(
            p.image == image && p.lane == Lane::Offscreen && frame != 0,
            "offscreen producer identity changed"
        );
        let color = (alpha << 24) | 0x00ff_ffff;
        let mut vertices = Vec::with_capacity(4 * STRIDE);
        for (offset, uv) in [
            (0x50, [0.0f32, 1.0]),
            (0x60, [0.0, 0.0]),
            (0x70, [1.0, 1.0]),
            (0x80, [1.0, 0.0]),
        ] {
            vertex(&mut vertices, unsafe { rd(frame - offset) }, color, uv);
        }
        let target = scoped_target(image)?;
        ensure!(
            unsafe { rd::<usize>(target.request + 8) } == p.movie,
            "offscreen Bink request changed its movie"
        );
        p.vertices = Some(vertices.into_boxed_slice());
        unsafe { record_draw(p) }
    })
}

fn color_attachment(
    view: vk::ImageView,
    clear: Option<[f32; 4]>,
) -> vk::RenderingAttachmentInfo<'static> {
    let info = vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::STORE);
    match clear {
        Some(float32) => info
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32 },
            }),
        None => info,
    }
}

fn clear_target(
    rec: &mut Recording<'_>,
    image: usize,
    target: &NativeBinding,
    value: [f32; 4],
) -> Result<()> {
    let NativeBinding::Image {
        view,
        extent,
        format,
        role: ImageRole::Color,
        ..
    } = target
    else {
        bail!("Bink clear requires a native color attachment");
    };
    ensure!(
        chokes::float_clear_supported(*format),
        "Bink target does not support a float attachment clear"
    );
    chokes::begin_color_image_attachment(rec, image, target)?;
    // The backing is sRGB, the attachment UNORM. Clear via the view so
    // a fractional engine value is not sRGB-encoded by a raw image clear.
    let attachments = [color_attachment(*view, Some(value))];
    unsafe {
        rec.device.cmd_begin_rendering(
            rec.command,
            &vk::RenderingInfo::default()
                .layer_count(1)
                .render_area(vk::Rect2D::default().extent(vk::Extent2D {
                    width: extent.width,
                    height: extent.height,
                }))
                .color_attachments(&attachments),
        );
        rec.device.cmd_end_rendering(rec.command);
    }
    Ok(())
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_fallback_clear(image: usize, value: usize) -> u32 {
    frames::ffi("offscreen_clear", 0, 0, || {
        ensure!(value != 0, "missing Bink clear value");
        let target = movie_attachment(image, scoped_target(image)?.view)?;
        chokes::with_recording(image, &mut |rec| {
            clear_target(rec, image, &target, unsafe { rd(value) })
        })
    })
}

/// The stock block is already built, including its precise reciprocal UV
/// scaling, LUT-present word, brightness and optional HDR scalar.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_prepare_draw(
    image: usize,
    movie: usize,
    frame: usize,
    camera: usize,
) -> u32 {
    frames::ffi("prepare_draw", movie, 0, || {
        ensure!(
            movie != 0 && frame != 0 && camera != 0,
            "missing admitted Bink inputs or active camera"
        );
        let caller = unsafe { rd::<usize>(frame + 8) }
            .checked_sub(image)
            .context("foreign Bink caller")?;
        let lane = if caller == sv_core::sym!("RetailBinkOffscreenExtractCall") + 0x10000 + 5 {
            Lane::Offscreen
        } else if caller == sv_core::sym!("RetailBinkDirectExtractCall") + 0x10000 + 5 {
            Lane::Ui
        } else {
            bail!("unowned 089E0AB0 caller {caller:#x}")
        };
        let roots: [usize; 5] = unsafe { rd(frame - 0xc8) };
        let constants: [u8; 0xa0] = unsafe { rd(frame - 0x170) };
        let lut = unsafe { rd::<usize>(frame - 0x178) };
        ensure!(
            roots[..3].iter().all(|&x| x != 0),
            "Bink extraction did not provide three color planes"
        );
        ensure!(
            u32::from_le_bytes(constants[0x70..0x74].try_into()?) == u32::from(lut != 0),
            "stock Bink LUT flag changed after constant packing"
        );
        let hbink = unsafe { rd(movie + 0x50) };
        let set = unsafe { rd::<u32>(movie + 0x6c) } as usize;
        DRAW.with_borrow_mut(|current| {
            ensure!(current.is_none(), "nested Bink draw preparation");
            *current = Some(Prepared {
                image,
                movie,
                hbink,
                camera,
                lane,
                set,
                roots,
                lut,
                constants,
                vertices: None,
            });
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_direct_context(
    image: usize,
    tcb: usize,
    layer: usize,
) -> u32 {
    frames::ffi("direct_context", 0, 0, || {
        ensure!(tcb != 0 && layer != 0, "missing direct Bink context inputs");
        ensure!(
            unsafe { rd::<usize>(tcb - 0x28) } == 0,
            "direct movie context is not the native ordered UI path"
        );
        ensure!(
            unsafe { rd::<usize>(image + 0x10000 + sv_core::sym!("ThirdFinishWeakCell")) } == 0,
            "direct movie context has a legacy renderer instrumentation callback"
        );
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_direct(
    image: usize,
    color: u32,
    frame: usize,
    size: f64,
) -> u32 {
    frames::ffi("direct_draw", 0, 0, || {
        let mut p = DRAW
            .with_borrow_mut(Option::take)
            .context("no prepared direct Bink draw")?;
        ensure!(
            p.image == image && p.lane == Lane::Ui && frame != 0,
            "direct producer identity changed"
        );
        let xy: [f32; 2] = unsafe { rd(frame - 0x70) };
        let wh = size.to_bits();
        let hi = [
            xy[0] + f32::from_bits(wh as u32),
            xy[1] + f32::from_bits((wh >> 32) as u32),
        ];
        let mut vertices = Vec::with_capacity(3 * STRIDE);
        for (pos, uv) in [
            (xy, [0.0, 0.0]),
            ([xy[0], hi[1]], [0.0, 1.0]),
            (hi, [1.0, 1.0]),
        ] {
            vertex(
                &mut vertices,
                pos.map(f32::to_le_bytes).as_flattened().try_into()?,
                color,
                uv,
            );
        }
        p.vertices = Some(vertices.into_boxed_slice());
        unsafe { record_draw(p) }
    })
}

fn owned_bytes(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    data: &[u8],
    usage: vk::BufferUsageFlags,
) -> Result<BufferSlice> {
    ensure!(!data.is_empty(), "empty Bink draw data");
    let range = data.len() as u64;
    let mut buffer = unsafe {
        crate::vk_buffers::OwnedBuffer::allocate(
            device,
            memory,
            range,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?
    };
    unsafe { buffer.write_full(data)? };
    Ok(BufferSlice {
        buffer: buffer.handle(),
        offset: 0,
        range,
        lease: Arc::new(buffer),
    })
}

impl Pass {
    fn build(
        &mut self,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        lane: Lane,
        format: vk::Format,
        depth_format: vk::Format,
        viewport: vk::Viewport,
        scissor: vk::Rect2D,
        views: &BinkPassViews,
        mask: u8,
        vertices: &[u8],
        transforms: BufferSlice,
        projection: BufferSlice,
        constants: &[u8; 0xa0],
        planes: &[Option<NativeBinding>; 5],
        lut: &NativeBinding,
    ) -> Result<NativeDraw> {
        ensure!(
            vertices.len() == lane.count() * STRIDE,
            "wrong Bink vertex stream length"
        );
        let (topology, expanded) = match lane {
            Lane::Offscreen => (vk::PrimitiveTopology::TRIANGLE_STRIP, vertices.to_vec()),
            Lane::Ui => (
                vk::PrimitiveTopology::TRIANGLE_LIST,
                crate::startup_terrain_raster::expand_rect_list(vertices)?,
            ),
        };
        let vertex = owned_bytes(
            device,
            memory,
            &expanded,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        let video = owned_bytes(
            device,
            memory,
            constants,
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        let mut descriptors = Vec::new();
        for entry in &self.plan.bindings {
            let Some(key) = entry.slot else {
                ensure!(entry.immutable.is_some(), "unserved Bink descriptor");
                continue;
            };
            let resource = match (key.table, key.slot) {
                (Table::A, TRANSFORM) => DescriptorResource::Buffer(transforms.clone()),
                (Table::F, PROJECTION) => DescriptorResource::Buffer(projection.clone()),
                (Table::F, VIDEO) => DescriptorResource::Buffer(video.clone()),
                (Table::B, slot @ TEXTURE..=5) => {
                    let b = planes[(slot - TEXTURE) as usize]
                        .as_ref()
                        .context("missing selected Bink plane")?;
                    binder::check_native(entry, b)?;
                    DescriptorResource::Image {
                        binding: b.clone(),
                        layout_use: ImageUse::Sampled,
                    }
                }
                (Table::B, LUT) => {
                    binder::check_native(entry, lut)?;
                    DescriptorResource::Image {
                        binding: lut.clone(),
                        layout_use: ImageUse::Sampled,
                    }
                }
                _ => bail!("unserved Bink pass binding {key:?}"),
            };
            descriptors.push(DescriptorWrite {
                set: 0,
                binding: entry.binding,
                ty: entry.ty,
                sampler: vk::Sampler::null(),
                resource,
            });
        }
        let blend = vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(views.blend.color.src)
            .dst_color_blend_factor(views.blend.color.dst)
            .color_blend_op(views.blend.color.op)
            .src_alpha_blend_factor(views.blend.alpha.src)
            .dst_alpha_blend_factor(views.blend.alpha.dst)
            .alpha_blend_op(views.blend.alpha.op)
            .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(mask)));
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(views.depth.test)
            .depth_write_enable(views.depth.write)
            .depth_compare_op(views.depth.compare);
        let fixed = FixedGraphics {
            vertex_bindings: &[vk::VertexInputBindingDescription {
                binding: 0,
                stride: STRIDE as u32,
                input_rate: vk::VertexInputRate::VERTEX,
            }],
            vertex_attributes: &self.attrs,
            topology,
            raster: FixedGraphics::fill(views.raster.cull, vk::FrontFace::COUNTER_CLOCKWISE),
            blend: &[blend],
            blend_constants: [0.0; 4],
            depth: &depth,
            color_formats: &[format],
            depth_format,
            stencil_format: vk::Format::UNDEFINED,
            samples: vk::SampleCountFlags::TYPE_1,
            overestimate: false,
        };
        let identity = self.route.identity().clone();
        let p = self.route.finish_pipeline(
            device,
            &identity,
            &(
                device.handle().as_raw(),
                format,
                depth_format,
                topology,
                mask,
            ),
            &fixed,
            viewport,
            scissor,
            vec![(0, vertex)],
            self.plan.clone(),
            |_, _| None,
        )?;
        Ok(NativeDraw {
            pipeline: p.pipeline,
            layout: p.layout,
            set_layouts: p.set_layouts,
            immutable_samplers: p.immutable_samplers,
            descriptors,
            vertex: p.extra_vertex,
            index: None,
            call: DrawCall::Auto {
                vertex_count: (expanded.len() / STRIDE) as u32,
                first_vertex: 0,
                instances: 1,
            },
            viewport,
            scissor,
            push: p.push,
            leases: vec![p.lease],
        })
    }
}

struct Output<'a> {
    id: usize,
    view: vk::ImageView,
    extent: vk::Extent2D,
    format: vk::Format,
    scissor: vk::Rect2D,
    path: OutputPath<'a>,
}

enum OutputPath<'a> {
    Movie(&'a NativeBinding),
    Ui {
        image: vk::Image,
        range: vk::ImageSubresourceRange,
        before: sv_frame::startup_regular_pass::AttachmentAccess,
    },
}

unsafe fn record_draw(p: Prepared) -> Result<()> {
    let image = p.image;
    let vertices = p
        .vertices
        .as_ref()
        .context("Bink vertex producer did not write geometry")?;
    // 089E1022..1044 chooses the technique from the A and HDR plane roots.
    let slot = BinkPassViews::slot(p.roots[3] != 0, p.roots[4] != 0);
    let clear = if unsafe { rd::<u8>(p.movie + 0x201) } == 1 {
        Some(unsafe {
            rd::<[f32; 4]>(image + 0x10000 + sv_core::sym!("RetailBinkAlphaClearValue"))
        })
    } else {
        None
    };
    use crate::startup_output::default_cells::{SampledDefaultSource, acquire_sampled_default};
    let default_lut = p.lut == 0;
    let lut = if default_lut {
        let owner = acquire_sampled_default(
            image,
            SampledDefaultSource::Backing(sv_core::sym!("RetailDefaultWhite3dSlot") as u32),
        )
        .context("missing stock Bink white 3D LUT owner")?;
        // r209: the stock White3d record of its engine cell, resolved through the registry.
        NativeBinding::Image {
            owner: "retail_default_white_3d", dimensions: (owner.image.mips, owner.image.layers),
            role: ImageRole::Sampled,
            image: owner.vk_image(),
            view: owner.sampled_view(),
            format: owner.format,
            extent: owner.image.extent,
            usage: owner.image.usage,
            clear: None,
            range: owner.range,
            lease: owner.image,
        }
    } else {
        let lut_view = unsafe { rd::<usize>(p.lut + 0x28) };
        chokes::resolve_binding(image, lut_view)?.context("authored Bink LUT not native")?
    };
    let memory = crate::vk_device::with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
    })?;
    let block: [u8; 0x1d0] = unsafe { rd(p.camera + 0x240) };
    let (a, b) = crate::startup_output::camera_constant_blocks(&block);
    let render = |rec: &mut Recording<'_>, output: Output<'_>| -> Result<()> {
        if default_lut {
            let NativeBinding::Image { image: handle, .. } = lut else {
                unreachable!()
            };
            chokes::adopt_layout(
                image,
                handle,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                vk::PipelineStageFlags2::FRAGMENT_SHADER,
                vk::AccessFlags2::SHADER_SAMPLED_READ,
            )?;
        }
        frames::drain(rec, image)?;
        let (decoded, planes) = frames::selected(image, p.movie, p.hbink, p.set, p.roots)?;

        let Output {
            id,
            view,
            extent,
            format,
            scissor,
            ref path,
        } = output;
        let full = vk::Rect2D::default().extent(extent);
        let (viewport, scissor) = crate::startup_ui_draw::ui_rectangles(
            [
                0.0,
                0.0,
                extent.width as f32,
                extent.height as f32,
                0.0,
                1.0,
            ],
            [
                scissor.offset.x,
                scissor.offset.y,
                scissor.extent.width.try_into()?,
                scissor.extent.height.try_into()?,
            ],
            extent,
            full,
        )?;
        let draw = {
            let mut archive = ARCHIVE_STARTUP
                .lock()
                .map_err(|_| anyhow::anyhow!("archive bank poisoned"))?;
            let comp = &mut archive.as_mut().context("no Bink archive")?.composition;
            let views = comp
                .bink_views
                .as_ref()
                .context("no native Bink pass views")?;
            let pass = &mut comp
                .bink_draws
                .as_mut()
                .context("no lowered rage_bink pass owner")?
                .passes[slot];
            let a = owned_bytes(
                rec.device,
                &memory,
                &a,
                vk::BufferUsageFlags::STORAGE_BUFFER,
            )?;
            let b = owned_bytes(
                rec.device,
                &memory,
                &b,
                vk::BufferUsageFlags::STORAGE_BUFFER,
            )?;
            pass.build(
                rec.device,
                &memory,
                p.lane,
                format,
                vk::Format::UNDEFINED,
                viewport,
                scissor,
                views,
                15,
                vertices,
                a,
                b,
                &p.constants,
                &planes,
                &lut,
            )?
        };
        unsafe {
            draws::prepare_reads(rec, image, &draw)?;
        }
        let attachment = color_attachment(view, clear);
        let mut ui_barrier = None;
        let backing = match path {
            OutputPath::Movie(binding) => {
                chokes::begin_color_image_attachment(rec, image, binding)?;
                unsafe { rd::<usize>(id + 8) }
            }
            OutputPath::Ui {
                image: handle,
                range,
                before,
            } => {
                ui_barrier = Some(
                    vk::ImageMemoryBarrier2::default()
                        .image(*handle)
                        .subresource_range(*range)
                        .old_layout(before.layout)
                        .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .src_stage_mask(before.stage)
                        .src_access_mask(before.access)
                        .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                        .dst_access_mask(
                            vk::AccessFlags2::COLOR_ATTACHMENT_READ
                                | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                        )
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED),
                );
                0 // This output is a regular pass lease, not a guest texture backing.
            }
        };
        unsafe {
            if let Some(barrier) = ui_barrier {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
            }
            rec.device.cmd_begin_rendering(
                rec.command,
                &vk::RenderingInfo::default()
                    .layer_count(1)
                    .render_area(full)
                    .color_attachments(&[attachment]),
            );
            let result = draws::record_in_scope(rec, &draw);
            rec.device.cmd_end_rendering(rec.command);
            result?;
        }
        let key = rec.key.context("missing Bink draw receipt")?;
        sv_core::startup_guard_log::log_now(&format!(
            "bink_frame_draw movie={:#x} hbink={:#x} decode_generation={} decoded_frame={} set={} lane={} target_backing={backing:#x} target_view={id:#x} extent={}x{} format={format:?} technique={} recording={key:?}",
            p.movie,
            p.hbink,
            decoded.generation,
            decoded.number,
            decoded.set,
            p.lane.name(),
            extent.width,
            extent.height,
            NAMES[slot]
        ));
        Ok(())
    };
    match p.lane {
        Lane::Offscreen => {
            let target = scoped_target(image)?;
            let color = movie_attachment(image, target.view)?;
            let NativeBinding::Image {
                view,
                format,
                extent,
                ..
            } = color
            else {
                unreachable!()
            };
            let extent = vk::Extent2D {
                width: extent.width,
                height: extent.height,
            };
            chokes::with_recording(image, &mut |rec| {
                render(
                    rec,
                    Output {
                        id: target.view,
                        view,
                        format,
                        extent,
                        scissor: vk::Rect2D::default().extent(extent),
                        path: OutputPath::Movie(&color),
                    },
                )
            })
        }
        Lane::Ui => {
            // r106: compare against what the context holds: an explicit rebind this
            // frame, else the regular pass selection.
            let selection = crate::startup_worker_context::WORKER_CONTEXT.with_borrow(|ctx| -> Result<(usize, usize)> {
                let pass = ctx.first_frame.as_ref().and_then(|f| f.regular_pass.as_ref())
                    .context("missing direct Bink pass")?;
                let color = pass.color.as_ref().context("missing direct Bink color")?.0.binding().title;
                Ok((color, pass.depth.as_ref().map_or(0, |(t, _)| t.binding().title)))
            })?;
            let (bound, bound_source) =
                crate::startup_output::startup_regular_ui::startup_ui_context::movie_bound_target(
                    selection.0, selection.1,
                )?;
            let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
            crate::startup_worker_context::WORKER_CONTEXT.with_borrow_mut(|ctx| {
                let frame = ctx
                    .first_frame
                    .as_mut()
                    .context("missing direct Bink frame")?;
                let active = frame
                    .commands
                    .active()
                    .context("no active direct Bink recording")?;
                let key = active.key();
                let ui = frame
                    .regular_ui
                    .as_ref()
                    .context("missing ordered UI state")?;
                let pass = frame
                    .regular_pass
                    .as_mut()
                    .context("missing direct Bink pass")?;
                ensure!(
                    ui.accepts_movie_draw(key)
                        && key == pass.frame
                        && !pass.color_is_primary
                        && pass.depth.is_none(),
                    "direct Bink requires the ordered color-only, pre-restore UI pass"
                );
                let (color, access) = pass.color.as_mut().context("missing direct Bink color")?;
                // AG: the reader image tracker's recording-order state is the barrier source.
                color.sync_access(access)?;
                let binding = color.binding();
                ensure!(
                    bound == (binding.title, 0)
                        && binding.samples == vk::SampleCountFlags::TYPE_1
                        && access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    "direct Bink output is not the bound native UI color ({bound_source})"
                );
                render(
                    &mut Recording {
                        device: &device,
                        command: active.command_buffer(),
                        frame: key.generation(),
                        key: Some(key),
                        dynamic_rendering: true,
                        retain: &mut |lease| frame.commands.retain(key, lease),
                    },
                    Output {
                        id: bound.0,
                        view: *binding.view,
                        extent: binding.extent,
                        format: binding.format,
                        scissor: frame.pending_scissor,
                        path: OutputPath::Ui {
                            image: *binding.image,
                            range: binding.range,
                            before: *access,
                        },
                    },
                )?;
                // AG: recorded in the reader image tracker at record time.
                let next = sv_frame::startup_regular_pass::AttachmentAccess {
                    layout: access.layout,
                    stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                    access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                };
                color.record_access(access, next)?;
                Ok(())
            })
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_direct_wrap(
    image: usize,
    target: usize,
    flags: usize,
    ba: f64,
) -> u32 {
    let mut result = 0;
    frames::ffi("direct_wrap", 0, 0, || {
        result = unsafe {
            crate::startup_output::startup_regular_ui::startup_ui_context::begin_direct_movie(
                image,
                target,
                flags,
                ba.to_bits(),
            )?
        };
        Ok(())
    });
    result
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_direct_restore(
    image: usize,
    target: usize,
    metadata: usize,
) -> u32 {
    frames::ffi("direct_restore", 0, 0, || unsafe {
        crate::startup_output::startup_regular_ui::startup_ui_context::end_direct_movie(
            image, target, metadata,
        )
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_no_wrapped_target(image: usize) -> u32 {
    frames::ffi("no_wrapped_target", 0, 0, || unsafe {
        crate::startup_output::startup_regular_ui::startup_ui_context::unbind_missing_movie(image)
    })
}

#[cfg(test)]
#[path = "startup_bink_draw_fixture.rs"]
mod fixture;

pub(crate) fn retire_device() -> bool {
    DRAW.with_borrow_mut(|p| *p = None);
    OFFSCREEN.with_borrow_mut(|p| *p = None);
    let mut archive = ARCHIVE_STARTUP.lock().unwrap_or_else(|e| e.into_inner());
    archive.as_mut().is_some_and(|archive| {
        archive.composition.bink_views = None;
        archive.composition.bink_draws.take().is_some()
    })
}
