//! Native pipeline builder for the three fireVolumes stencil-only passes.
//!
//! Not registered as a draw provider: the title's SRT roots still need an engine-side
//! binding owner, and the shared DRAW-AUTO rendering scope must bind the stencil aspect.
//! No stock console descriptors are uploaded by this module.

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};
use sv_shader::{BindingDetail, DescKind, Lowered, Stage};

// Full retail member sga_ps5_final.fxdb, effect 66; hashes below are of ISA, not FXDB keys.
const PASSES: [(&str, u32, u64); 3] = [
    ("draw_stencil", 281, 0xacfb_563d_8a18_a6c8),
    ("draw_stencil_checkfalse", 282, 0x4076_50b7_fa98_b0f9),
    ("draw_stencil_checktrue", 283, 0x2ce0_2895_3588_1c77),
];

pub(crate) struct StencilProgram {
    lowered: Lowered,
}

impl StencilProgram {
    /// Both live binds (0260A56B/0260AA8C) select 0, variation 0. The warmup also
    /// visits selectors 1 and 2; retain their distinct modules and binding plans.
    pub(crate) fn prepare(
        readiness: &EffectReadiness,
        selector: usize,
        variation: usize,
    ) -> Result<Self> {
        let &(name, ordinal, fingerprint) = PASSES
            .get(selector)
            .context("unknown fireVolumes selector")?;
        let effect = readiness
            .effect("fireVolumes")
            .context("fireVolumes is not mounted")?;
        ensure!(variation == 0, "unknown fireVolumes variation {variation}");
        let technique = effect
            .techniques
            .get(selector)
            .context("fireVolumes technique is missing")?;
        ensure!(
            readiness.catalog().bytes().get(technique.name.clone()) == Some(name.as_bytes()),
            "fireVolumes selector {selector} is not {name}"
        );
        let pass = effect
            .pass(selector, variation)
            .context("fireVolumes pass is missing")?;
        let PassStages::Graphics {
            vertex,
            fragment: None,
            interpolants,
        } = &pass.stages
        else {
            bail!("fireVolumes {name} is not a vertex-only graphics pass");
        };
        ensure!(
            interpolants.is_empty() && vertex.family == 0 && vertex.ordinal == ordinal,
            "unexpected fireVolumes {name} linkage"
        );
        let input = sv_shader::fxdb::pass_stage_input(readiness, &pass.stages, *vertex)?;
        let lowered = sv_shader::lower(&input, &Default::default())?;
        ensure!(
            lowered.stage == Stage::Vertex
                && lowered.fingerprint == fingerprint
                && lowered.required_subgroup_size.is_none(),
            "fireVolumes {name} ISA or subgroup interface changed"
        );
        ensure!(
            lowered.outputs.len() == 1 && lowered.outputs[0].builtin == Some("Position"),
            "fireVolumes {name} does not export only Position"
        );
        let attrs = lowered
            .inputs
            .iter()
            .filter(|input| input.builtin.is_none())
            .collect::<Vec<_>>();
        ensure!(
            attrs.len() == 1
                && attrs[0].location == 0
                && attrs[0].components == 3
                && lowered.vertex_inputs.is_empty(),
            "unexpected fireVolumes {name} vertex interface"
        );
        ensure!(
            lowered.vertex_fetches.len() == 1
                && lowered.vertex_fetches[0].location == 0
                && lowered.vertex_fetches[0].source == sv_shader::fetch::FetchSource::TableSlot(0),
            "unexpected fireVolumes {name} fetch selector"
        );
        let check = selector != 0;
        let descriptors = &lowered.descriptors;
        ensure!(
            descriptors.len() == if check { 8 } else { 7 },
            "unexpected fireVolumes {name} descriptor count"
        );
        // (root user dword, one optional pointer load, final offset), indexed
        // by binding. The native producer resolves these to engine buffers.
        let mut sources = Vec::new();
        if check {
            sources.push((2, None, 0x10));
        }
        sources.extend([
            (2, None, 0),
            (2, Some(0x20), 0),
            (2, Some(0x28), 0),
            (0, None, 0x30),
            (0, None, 0x10),
            (0, None, 0x20),
            (0, None, 0),
        ]);
        for (binding, (descriptor, (user_sgpr, pointer_load, byte))) in
            descriptors.iter().zip(sources).enumerate()
        {
            let chain = pointer_load.map(|offset| (offset, false));
            ensure!(
                descriptor.set == 0
                    && descriptor.binding as usize == binding
                    && descriptor.kind == DescKind::StorageBuffer
                    && !descriptor.writable
                    && descriptor.detail == BindingDetail::Single
                    && !descriptor.source.dynamic
                    && descriptor.source.user_sgpr == user_sgpr
                    && descriptor.source.byte == byte
                    && descriptor.source.chain.iter().copied().eq(chain),
                "unexpected fireVolumes {name} descriptor {descriptor:?}"
            );
        }
        let expected = if check {
            &[
                ("user", 0, 8),
                ("buffer_stride_0", 8, 1),
                ("buffer_stride_7", 9, 1),
            ][..]
        } else {
            &[("user", 0, 8), ("buffer_stride_6", 8, 1)][..]
        };
        ensure!(
            lowered.push.dwords == if check { 10 } else { 9 }
                && lowered
                    .push
                    .fields
                    .iter()
                    .map(|f| (f.name.as_str(), f.at, f.dwords))
                    .eq(expected.iter().copied()),
            "unexpected fireVolumes {name} push layout"
        );
        Ok(Self { lowered })
    }

    pub(crate) fn shader(&self) -> &Lowered {
        &self.lowered
    }

    /// `state` is the actual decoded render state at DRAW-AUTO. The caller must
    /// use the current packed POSITION declaration and a dynamic rendering scope
    /// with the corresponding stencil attachment, not merely a depth view.
    pub(crate) fn build_pipeline(
        &self,
        device: &Device,
        state: &StencilState<'_>,
    ) -> Result<StencilPipeline> {
        let ds = state.depth_stencil;
        ensure!(
            matches!(
                state.depth_stencil_format,
                vk::Format::D16_UNORM_S8_UINT
                    | vk::Format::D24_UNORM_S8_UINT
                    | vk::Format::D32_SFLOAT_S8_UINT
            ),
            "fireVolumes requires a joint depth/stencil format"
        );
        ensure!(
            ds.stencil_test_enable == vk::TRUE,
            "fireVolumes without enabled stencil test"
        );
        // Generated record 0: a lone packed half position (engine format 0x0A).
        let position = crate::vk_formats::engine_format_to_vk(0x0a, 0)
            .context("fireVolumes position mapping")?;
        ensure!(
            state.vertex_format == position.format
                && state.vertex_stride == position.bytes_per_block,
            "fireVolumes POSITION declaration/stride differs from record 0"
        );
        ensure!(
            state.samples == vk::SampleCountFlags::TYPE_1,
            "fireVolumes multisample rasterization is not verified"
        );
        self.lowered
            .check_rasterization_samples(state.samples.as_raw())?;

        let mut out = StencilPipeline {
            device: device.clone(),
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            set: vk::DescriptorSetLayout::null(),
        };
        let bindings: Vec<_> = self
            .lowered
            .descriptors
            .iter()
            .map(|d| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(d.binding)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::VERTEX)
            })
            .collect();
        let set_ci = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        out.set = unsafe { device.create_descriptor_set_layout(&set_ci, None) }
            .context("fireVolumes descriptor layout")?;
        let sets = [out.set];
        let push = [vk::PushConstantRange {
            stage_flags: vk::ShaderStageFlags::VERTEX,
            offset: 0,
            size: self.lowered.push.dwords * 4,
        }];
        let layout_ci = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(&sets)
            .push_constant_ranges(&push);
        out.layout = unsafe { device.create_pipeline_layout(&layout_ci, None) }
            .context("fireVolumes pipeline layout")?;
        let module_ci = vk::ShaderModuleCreateInfo::default().code(&self.lowered.spirv);
        let module = unsafe { device.create_shader_module(&module_ci, None) }
            .context("fireVolumes vertex module")?;
        let stages = [vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(module)
            .name(c"main")];
        let streams = [vk::VertexInputBindingDescription {
            binding: 0,
            stride: state.vertex_stride,
            input_rate: vk::VertexInputRate::VERTEX,
        }];
        let attributes = [vk::VertexInputAttributeDescription {
            location: 0,
            binding: 0,
            format: state.vertex_format,
            offset: 0,
        }];
        let vertex = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&streams)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_STRIP);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(state.cull)
            .front_face(state.front_face)
            .line_width(1.0);
        let msaa = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let color = vec![
            vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::empty());
            state.color_formats.len()
        ];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&color);
        let dyns = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyns);
        let mut formats = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(state.color_formats)
            .depth_attachment_format(state.depth_stencil_format)
            .stencil_attachment_format(state.depth_stencil_format);
        let ci = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&msaa)
            .depth_stencil_state(ds)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(out.layout)
            .push_next(&mut formats);
        let created =
            unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[ci], None) };
        unsafe { device.destroy_shader_module(module, None) };
        match created {
            Ok(pipelines) => out.pipeline = pipelines[0],
            Err((pipelines, err)) => {
                for pipeline in pipelines.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                    unsafe { device.destroy_pipeline(pipeline, None) };
                }
                bail!("fireVolumes graphics pipeline: {err}");
            }
        }
        Ok(out)
    }
}

pub(crate) struct StencilState<'a> {
    pub(crate) color_formats: &'a [vk::Format],
    pub(crate) samples: vk::SampleCountFlags,
    pub(crate) depth_stencil_format: vk::Format,
    pub(crate) depth_stencil: &'a vk::PipelineDepthStencilStateCreateInfo<'a>,
    pub(crate) cull: vk::CullModeFlags,
    pub(crate) front_face: vk::FrontFace,
    pub(crate) vertex_format: vk::Format,
    pub(crate) vertex_stride: u32,
}

/// The recorder must retain this owner through frame retirement, just like
/// the slot buffers and vertex lease. Drop before destroying the device.
pub(crate) struct StencilPipeline {
    device: Device,
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) set: vk::DescriptorSetLayout,
}

impl Drop for StencilPipeline {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None)
            }
            if self.layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.layout, None)
            }
            if self.set != vk::DescriptorSetLayout::null() {
                self.device.destroy_descriptor_set_layout(self.set, None)
            }
        }
    }
}
