//! Vulkan owner of the two ColorPicker compute pipelines. Pipelines are
//! created once per device; each recording takes a [`Package`] (descriptor
//! pool + set) that the caller keeps alive until the submission's fence, the
//! way the other native effect owners retain their per-command resources.
//!
//! The colour table is not allocated here: the engine's typed table root owns
//! the storage (keyed by the engine object) and the caller supplies its buffer
//! range. Recording never fabricates output: zero groups record nothing.

use crate::{MAX_REQUESTS, MAX_TILES, RECORD_DWORDS, reduction, set_picked};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;

pub struct Pipelines {
    device: Device,
    reduction_shader: vk::ShaderModule,
    reduction_set: vk::DescriptorSetLayout,
    reduction_layout: vk::PipelineLayout,
    reduction: vk::Pipeline,
    set_shader: vk::ShaderModule,
    set_set: vk::DescriptorSetLayout,
    set_layout: vk::PipelineLayout,
    set: vk::Pipeline,
}

impl Drop for Pipelines {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.reduction, None);
            self.device.destroy_pipeline(self.set, None);
            self.device.destroy_pipeline_layout(self.reduction_layout, None);
            self.device.destroy_pipeline_layout(self.set_layout, None);
            self.device.destroy_descriptor_set_layout(self.reduction_set, None);
            self.device.destroy_descriptor_set_layout(self.set_set, None);
            self.device.destroy_shader_module(self.reduction_shader, None);
            self.device.destroy_shader_module(self.set_shader, None);
        }
    }
}

fn layout_binding(binding: u32, ty: vk::DescriptorType) -> vk::DescriptorSetLayoutBinding<'static> {
    vk::DescriptorSetLayoutBinding::default()
        .binding(binding)
        .descriptor_type(ty)
        .descriptor_count(1)
        .stage_flags(vk::ShaderStageFlags::COMPUTE)
}

impl Pipelines {
    pub fn new(device: &Device) -> Result<Arc<Self>> {
        let mut p = Pipelines {
            device: device.clone(),
            reduction_shader: vk::ShaderModule::null(),
            reduction_set: vk::DescriptorSetLayout::null(),
            reduction_layout: vk::PipelineLayout::null(),
            reduction: vk::Pipeline::null(),
            set_shader: vk::ShaderModule::null(),
            set_set: vk::DescriptorSetLayout::null(),
            set_layout: vk::PipelineLayout::null(),
            set: vk::Pipeline::null(),
        };
        // Partially built values are released by Drop on any early return.
        unsafe {
            let code = reduction::spirv();
            p.reduction_shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .context("ColorPicker reduction shader module")?;
            let code = set_picked::spirv();
            p.set_shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .context("ColorPicker set-picked shader module")?;
            let bindings = [
                layout_binding(0, vk::DescriptorType::SAMPLED_IMAGE),
                layout_binding(1, vk::DescriptorType::SAMPLED_IMAGE),
                layout_binding(2, vk::DescriptorType::STORAGE_BUFFER),
                layout_binding(3, vk::DescriptorType::STORAGE_BUFFER),
            ];
            p.reduction_set = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let bindings = [
                layout_binding(0, vk::DescriptorType::STORAGE_BUFFER),
                layout_binding(1, vk::DescriptorType::STORAGE_BUFFER),
            ];
            p.set_set = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .offset(0)
                .size(4)];
            let layouts = [p.reduction_set];
            p.reduction_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .offset(0)
                .size(8)];
            let layouts = [p.set_set];
            p.set_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let make = |module, layout| -> Result<vk::Pipeline> {
                let stage = vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::COMPUTE)
                    .module(module)
                    .name(c"main");
                match device.create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout)],
                    None,
                ) {
                    Ok(v) => Ok(v[0]),
                    Err((partial, e)) => {
                        for p in partial {
                            device.destroy_pipeline(p, None);
                        }
                        Err(e.into())
                    }
                }
            };
            p.reduction = make(p.reduction_shader, p.reduction_layout)?;
            p.set = make(p.set_shader, p.set_layout)?;
        }
        Ok(Arc::new(p))
    }
}

/// Descriptor pool + set of one recording. Keep it alive until the fence of the
/// command buffer that uses it.
pub struct Package {
    pipelines: Arc<Pipelines>,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
}

impl Drop for Package {
    fn drop(&mut self) {
        unsafe {
            self.pipelines
                .device
                .destroy_descriptor_pool(self.pool, None)
        };
    }
}

/// Buffer ranges of one `CS_Reduction` dispatch.
pub struct ReductionInputs {
    /// Depth view (depth aspect or single-channel float), `SHADER_READ_ONLY` layout.
    pub depth: vk::ImageView,
    /// Colour view, `SHADER_READ_ONLY_OPTIMAL`.
    pub color: vk::ImageView,
    pub depth_layout: vk::ImageLayout,
    pub color_layout: vk::ImageLayout,
    /// `groups * 36` bytes of request records.
    pub records: vk::DescriptorBufferInfo,
    pub table: vk::DescriptorBufferInfo,
}

pub struct SetPickedInputs {
    /// `count * 8` bytes of `{dest, packed}` requests.
    pub requests: vk::DescriptorBufferInfo,
    pub table: vk::DescriptorBufferInfo,
}

fn pool(device: &Device, sampled: u32, storage: u32) -> Result<vk::DescriptorPool> {
    let mut sizes = vec![];
    if sampled != 0 {
        sizes.push(
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(sampled),
        );
    }
    sizes.push(
        vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(storage),
    );
    Ok(unsafe {
        device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )
    }?)
}

/// Order table access across ColorPicker compute and the independent graphics consumer.
pub fn table_barrier(
    device: &Device,
    cmd: vk::CommandBuffer,
    table: &vk::DescriptorBufferInfo,
    before: bool,
) {
    let all = vk::PipelineStageFlags2::ALL_COMMANDS;
    let rw = vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE;
    let cs = vk::PipelineStageFlags2::COMPUTE_SHADER;
    let w = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let (a, b, c, d) = if before { (all, rw, cs, w | vk::AccessFlags2::SHADER_STORAGE_READ) } else { (cs, w, all, rw) };
    let barrier = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(a)
        .src_access_mask(b)
        .dst_stage_mask(c)
        .dst_access_mask(d)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(table.buffer)
        .offset(table.offset)
        .size(table.range);
    unsafe {
        device.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().buffer_memory_barriers(std::slice::from_ref(&barrier)),
        )
    };
}

impl Pipelines {
    /// Prepare one `CS_Reduction` recording (`groups` tiles, 1..=35).
    pub fn reduction_package(self: &Arc<Self>, inputs: &ReductionInputs) -> Result<Package> {
        let device = &self.device;
        let pool = pool(device, 2, 2)?;
        let layouts = [self.reduction_set];
        let set = match unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&layouts),
            )
        } {
            Ok(v) => v[0],
            Err(e) => {
                unsafe { device.destroy_descriptor_pool(pool, None) };
                return Err(e.into());
            }
        };
        let package = Package { pipelines: Arc::clone(self), pool, set };
        let images = [
            vk::DescriptorImageInfo::default()
                .image_view(inputs.depth)
                .image_layout(inputs.depth_layout),
            vk::DescriptorImageInfo::default()
                .image_view(inputs.color)
                .image_layout(inputs.color_layout),
        ];
        let writes = [
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .image_info(&images[0..1]),
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .image_info(&images[1..2]),
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(2)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(std::slice::from_ref(&inputs.records)),
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(3)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(std::slice::from_ref(&inputs.table)),
        ];
        unsafe { device.update_descriptor_sets(&writes, &[]) };
        Ok(package)
    }

    /// Record one `CS_Reduction` dispatch of `groups` tiles. Zero groups record
    /// nothing (the engine's own gate keeps an empty queue from dispatching).
    /// The caller owns image layout transitions and request-record visibility.
    pub fn record_reduction(
        &self,
        cmd: vk::CommandBuffer,
        package: &Package,
        inputs: &ReductionInputs,
        groups: u32,
    ) -> Result<()> {
        if groups == 0 {
            return Ok(());
        }
        ensure!(groups <= MAX_TILES, "reduction group count {groups} exceeds {MAX_TILES}");
        ensure!(
            inputs.records.range >= u64::from(groups) * (RECORD_DWORDS as u64) * 4
                && inputs.table.range % 4 == 0
                && inputs.table.range != 0,
            "reduction buffer ranges too small"
        );
        let device = &self.device;
        table_barrier(device, cmd, &inputs.table, true);
        let limit = (inputs.table.range / 4) as u32;
        unsafe {
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.reduction);
            device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.reduction_layout,
                0,
                &[package.set],
                &[],
            );
            device.cmd_push_constants(
                cmd,
                self.reduction_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                &limit.to_le_bytes(),
            );
            device.cmd_dispatch(cmd, groups, 1, 1);
        }
        table_barrier(device, cmd, &inputs.table, false);
        Ok(())
    }

    pub fn set_picked_package(self: &Arc<Self>, inputs: &SetPickedInputs) -> Result<Package> {
        let device = &self.device;
        let pool = pool(device, 0, 2)?;
        let layouts = [self.set_set];
        let set = match unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&layouts),
            )
        } {
            Ok(v) => v[0],
            Err(e) => {
                unsafe { device.destroy_descriptor_pool(pool, None) };
                return Err(e.into());
            }
        };
        let package = Package { pipelines: Arc::clone(self), pool, set };
        let writes = [
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(std::slice::from_ref(&inputs.requests)),
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(std::slice::from_ref(&inputs.table)),
        ];
        unsafe { device.update_descriptor_sets(&writes, &[]) };
        Ok(package)
    }

    /// Record `CS_SetPickedColors` for `count` requests (`ceil(count / 64)`
    /// groups). `count == 0` records nothing.
    pub fn record_set_picked(
        &self,
        cmd: vk::CommandBuffer,
        package: &Package,
        inputs: &SetPickedInputs,
        count: u32,
    ) -> Result<()> {
        if count == 0 {
            return Ok(());
        }
        ensure!(count <= MAX_REQUESTS, "request count {count} exceeds {MAX_REQUESTS}");
        ensure!(
            inputs.requests.range >= u64::from(count) * 8
                && inputs.table.range % 4 == 0
                && inputs.table.range != 0,
            "set-picked buffer ranges too small"
        );
        let device = &self.device;
        table_barrier(device, cmd, &inputs.table, true);
        let mut push = [0u8; 8];
        push[..4].copy_from_slice(&count.to_le_bytes());
        push[4..].copy_from_slice(&((inputs.table.range / 4) as u32).to_le_bytes());
        unsafe {
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.set);
            device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.set_layout,
                0,
                &[package.set],
                &[],
            );
            device.cmd_push_constants(cmd, self.set_layout, vk::ShaderStageFlags::COMPUTE, 0, &push);
            device.cmd_dispatch(cmd, count.div_ceil(64), 1, 1);
        }
        table_barrier(device, cmd, &inputs.table, false);
        Ok(())
    }
}
