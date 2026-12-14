//! Binder adapter for the immediate rectangle producers which record directly,
//! not through the guest renderer's native-reader entry. The existing typed
//! callback keeps attachment state, rectangle expansion and coverage checks.
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_reader_chokes::{ImageUse, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, NativeDraw, Table,
};
use crate::startup_sv_pixel_binding::binder::{
    self, BindPlan, FixedGraphics, PassUserData, SvRoute,
};
use crate::vk_buffers::OwnedBuffer;

#[derive(Clone, Copy)]
pub(crate) enum ImRect {
    Mode15,
    Composition,
}

/// These are typed producer fields, not emulated guest context slots. The
/// stock FXDB link resolves the hash/class into one field of a pass table.
const COLOUR: u16 = 1;
const VIEW: u16 = 2;
const PROJECTION: u16 = 3;

pub(crate) struct ImRectRoute {
    pass: ImRect,
    plan: BindPlan,
    route: SvRoute<PipelineKey>,
    attrs: Vec<vk::VertexInputAttributeDescription>,
}

/// Everything `record` bakes into the pipeline besides the pass identity:
/// device, target format, the complete attachment blend state and the blend
/// constants. The two producers record with different blends into the same
/// format, so a key without the blend state would replay the first draw's blend.
type PipelineKey = (u64, vk::Format, [u32; 8], [u32; 4]);

fn pipeline_key(
    device: u64,
    format: vk::Format,
    blend: &vk::PipelineColorBlendAttachmentState,
    constants: [f32; 4],
) -> PipelineKey {
    let blend = [
        blend.blend_enable,
        blend.src_color_blend_factor.as_raw() as u32,
        blend.dst_color_blend_factor.as_raw() as u32,
        blend.color_blend_op.as_raw() as u32,
        blend.src_alpha_blend_factor.as_raw() as u32,
        blend.dst_alpha_blend_factor.as_raw() as u32,
        blend.alpha_blend_op.as_raw() as u32,
        blend.color_write_mask.as_raw(),
    ];
    (device, format, blend, constants.map(f32::to_bits))
}

impl ImRectRoute {
    /// Repeat the authored pass/table join against the mounted copy; neither
    /// synthetic fields nor sampler state can extend to an unproved variation.
    pub(crate) fn prepare(ready: &EffectReadiness, pass: ImRect) -> Result<Self> {
        let (technique, ordinal, vs, ps) = match pass {
            ImRect::Mode15 => ("CS_BLIT_COLOUR", 38, 4, 33),
            ImRect::Composition => ("default_pos_cpv_tex", 92, 3, 74),
        };
        let entry = ready.effect("im").context("missing im effect")?;
        let tech = ready
            .technique(entry, technique)
            .with_context(|| format!("missing im/{technique}"))?;
        let linked = entry
            .pass(tech.ordinal, 0)
            .context("missing im rectangle pass")?;
        let vertex = StageId {
            family: 0,
            ordinal: vs,
        };
        let fragment = StageId {
            family: 1,
            ordinal: ps,
        };
        ensure!(
            linked.ordinal == ordinal
                && matches!(&linked.stages,
            PassStages::Graphics { vertex: v, fragment: Some(p), .. } if (*v, *p) == (vertex, fragment)),
            "changed im/{technique} stage pair or pass ordinal"
        );
        let link = crate::startup_native_pass_slots::link_graphics_pass(
            ready,
            entry,
            "im",
            ordinal,
            &mut |class, hash| {
                let field = match (pass, class, hash) {
                    (ImRect::Mode15, 3, 0x7E6F_E9B6) => COLOUR,
                    (ImRect::Composition, 0, 0x1D97_0B17) => COLOUR,
                    (ImRect::Composition, 0, 0x4FA5_D763) => VIEW,
                    (ImRect::Composition, 3, 0x0748_7391) => PROJECTION,
                    _ => return 0,
                };
                field << 2
            },
        )?;
        ensure!(
            link.misses.is_empty(),
            "unresolved im producer fields {:?}",
            link.misses
        );
        crate::startup_menu_sv_routes::require_binder_route("im", technique, 0)?;
        let route = SvRoute::for_identity(
            ready,
            crate::startup_menu_sv_routes::PassIdentity::of_ordinal(ready, "im", tech.ordinal, 0)?,
            Default::default(),
        )?;
        let user = PassUserData::from_link_bytes(link.user)?;
        let stages: Vec<_> = route
            .stages
            .iter()
            .map(binder::LoweredStage::program)
            .collect();
        let plan = binder::plan(&user, &link.keys(), &stages)?;
        plan.require_complete()?;
        let vs = &route
            .stages
            .iter()
            .find(|s| s.flags == vk::ShaderStageFlags::VERTEX)
            .context("no im rectangle vertex stage")?
            .lowered;
        let extension = &ready.catalog().bytes()[ready
            .stage(vertex)
            .context("missing mounted im vertex")?
            .extension
            .clone()];
        use sv_shader::fetch::{self, DeclarationElement as E};
        let attrs = fetch::attributes(
            &fetch::resolve_slots(&vs.vertex_fetches, extension)?,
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
                .context("im rectangle attribute format")?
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
        ensure!(
            !attrs.is_empty(),
            "im rectangle has no authored vertex fetch"
        );
        Ok(Self {
            pass,
            plan,
            route,
            attrs,
        })
    }

    pub(crate) fn with_sampler_limit(mut self, limit: f32) -> Self {
        self.route.sampler_anisotropy_limit = Some(limit);
        self
    }

    /// The caller already validated and opened the original rendering scope.
    /// All uploads here are CPU writes to coherent/flushed native allocations;
    /// the pre-transitioned source stays owned by the caller's attachment
    /// tracker. Do not send it through a second reader-choke transition.
    pub(crate) unsafe fn record(
        &mut self,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        frame: crate::startup_frame_commands::RecordingFrame,
        format: vk::Format,
        viewport: vk::Viewport,
        scissor: vk::Rect2D,
        blend: vk::PipelineColorBlendAttachmentState,
        blend_constants: [f32; 4],
        vertices: &[u8],
        a: &[u8],
        b: Option<&[u8]>,
        image: Option<&NativeBinding>,
    ) -> Result<Lease> {
        ensure!(
            format == vk::Format::R8G8B8A8_UNORM,
            "im rectangle target format {format:?}"
        );
        let upload = |data: &[u8], usage| -> Result<BufferSlice> {
            ensure!(!data.is_empty(), "empty im rectangle input");
            let range = data.len() as u64;
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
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
        };
        let (topology, count) = match self.pass {
            ImRect::Mode15 => {
                ensure!(
                    a.len() == 0x60 && b.is_none() && image.is_none(),
                    "bad mode-15 inputs"
                );
                (vk::PrimitiveTopology::TRIANGLE_LIST, 6)
            }
            ImRect::Composition => {
                ensure!(
                    a.len() == 0x40 && b.is_some_and(|b| b.len() == 0x1a0) && image.is_some(),
                    "bad composition inputs"
                );
                (vk::PrimitiveTopology::TRIANGLE_STRIP, 4)
            }
        };
        ensure!(vertices.len() == count * 24, "im rectangle vertex length");
        let mut writes = Vec::new();
        for binding in &self.plan.bindings {
            let Some(slot) = binding.slot else {
                ensure!(
                    binding.immutable.is_some(),
                    "unserved im rectangle binding {binding:?}"
                );
                continue;
            };
            let resource = match (slot.table, slot.slot, binding.ty) {
                (Table::A | Table::F, COLOUR, vk::DescriptorType::STORAGE_BUFFER) => {
                    DescriptorResource::Buffer(upload(a, vk::BufferUsageFlags::STORAGE_BUFFER)?)
                }
                (Table::F, PROJECTION, vk::DescriptorType::STORAGE_BUFFER) => {
                    DescriptorResource::Buffer(upload(
                        b.context("missing im projection block")?,
                        vk::BufferUsageFlags::STORAGE_BUFFER,
                    )?)
                }
                (Table::B, VIEW, vk::DescriptorType::SAMPLED_IMAGE) => {
                    let native = image.context("missing im sample")?;
                    binder::check_native(binding, native)?;
                    DescriptorResource::Image {
                        binding: native.clone(),
                        layout_use: ImageUse::Sampled,
                    }
                }
                _ => bail!("unexpected im rectangle shader binding {binding:?}"),
            };
            writes.push(DescriptorWrite {
                set: 0,
                binding: binding.binding,
                ty: binding.ty,
                sampler: vk::Sampler::null(),
                resource,
            });
        }
        let depth = vk::PipelineDepthStencilStateCreateInfo::default();
        let fixed = FixedGraphics {
            vertex_bindings: &[vk::VertexInputBindingDescription {
                binding: 0,
                stride: 24,
                input_rate: vk::VertexInputRate::VERTEX,
            }],
            vertex_attributes: &self.attrs,
            topology,
            raster: FixedGraphics::fill(vk::CullModeFlags::NONE, vk::FrontFace::COUNTER_CLOCKWISE),
            blend: &[blend],
            blend_constants,
            depth: &depth,
            color_formats: &[format],
            depth_format: vk::Format::UNDEFINED,
            stencil_format: vk::Format::UNDEFINED,
            samples: vk::SampleCountFlags::TYPE_1,
            overestimate: false,
        };
        let vertex = upload(vertices, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        let requested = self.route.identity().clone();
        let p = self.route.finish_pipeline(
            device,
            &requested,
            &pipeline_key(vk::Handle::as_raw(device.handle()), format, &blend, blend_constants),
            &fixed,
            viewport,
            scissor,
            vec![(0, vertex)],
            self.plan.clone(),
            |_, _| None,
        )?;
        let native = NativeDraw {
            pipeline: p.pipeline,
            layout: p.layout,
            set_layouts: p.set_layouts,
            immutable_samplers: p.immutable_samplers,
            descriptors: writes,
            vertex: p.extra_vertex,
            index: None,
            call: DrawCall::Auto {
                vertex_count: count as u32,
                first_vertex: 0,
                instances: 1,
            },
            viewport,
            scissor,
            push: p.push,
            leases: vec![p.lease],
        };
        let mut retained: Vec<Lease> = vec![];
        let mut rec = Recording {
            device,
            command: frame.command_buffer(),
            frame: frame.key().generation(),
            key: Some(frame.key()),
            dynamic_rendering: true,
            retain: &mut |lease| {
                retained.push(lease);
                Ok(())
            },
        };
        unsafe { draws::record_in_scope(&mut rec, &native)? };
        Ok(Arc::new(retained))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_menu_sv_routes::{PassIdentity, StageBoundPipelines};

    /// r58: mode 15 and the composition rectangle record different blends into
    /// the same R8G8B8A8 target; neither may reuse a pipeline built for the other.
    #[test]
    fn im_rect_pipeline_key_includes_distinct_blend_state() {
        use vk::{BlendFactor as F, BlendOp as Op, ColorComponentFlags as Mask};
        let format = vk::Format::R8G8B8A8_UNORM;
        let none = [0.0; 4];
        let opaque = vk::PipelineColorBlendAttachmentState::default().color_write_mask(Mask::RGBA);
        let over = opaque
            .blend_enable(true)
            .src_color_blend_factor(F::SRC_ALPHA)
            .dst_color_blend_factor(F::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(Op::ADD)
            .src_alpha_blend_factor(F::ONE)
            .dst_alpha_blend_factor(F::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(Op::ADD);
        let key = pipeline_key(1, format, &over, none);
        assert_eq!(key, pipeline_key(1, format, &over, none));
        assert_ne!(key, pipeline_key(1, format, &opaque, none), "same format and constants, other blend");
        for variant in [
            over.blend_enable(false),
            over.src_color_blend_factor(F::ONE),
            over.dst_color_blend_factor(F::ZERO),
            over.color_blend_op(Op::MAX),
            over.src_alpha_blend_factor(F::ZERO),
            over.dst_alpha_blend_factor(F::ONE),
            over.alpha_blend_op(Op::REVERSE_SUBTRACT),
            over.color_write_mask(Mask::R | Mask::G | Mask::B),
        ] {
            assert_ne!(key, pipeline_key(1, format, &variant, none), "every attachment blend field is pipeline state");
        }
        assert_ne!(key, pipeline_key(1, format, &over, [1.0, 0.0, 0.0, 0.0]));
        assert_ne!(key, pipeline_key(2, format, &over, none));

        let identity = PassIdentity { effect: "im".into(), technique: 38, variation: 0, stages: vec![], links: 0 };
        let mut cache: StageBoundPipelines<PipelineKey, &str> = StageBoundPipelines::new(identity.clone());
        cache.insert(&identity, pipeline_key(1, format, &opaque, none), "opaque").expect("own pass");
        assert_eq!(cache.get(&identity, &pipeline_key(1, format, &over, none)).expect("own pass"), None,
            "a blended draw must build its own pipeline, not replay the opaque one");
        cache.insert(&identity, key, "over").expect("own pass");
        assert_eq!(cache.get(&identity, &pipeline_key(1, format, &opaque, none)).expect("own pass"), Some(&"opaque"));
        assert_eq!(cache.get(&identity, &key).expect("own pass"), Some(&"over"));
        assert_eq!(cache.len(), 2);
    }
}
