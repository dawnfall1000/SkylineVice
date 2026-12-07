//! Shared direct compute encoding (r72: from `startup_menu_emitters`, so the
//! sv-prim bind-block owner and the arena menu emitters use one encoder).
use anyhow::{Result, ensure};
use ash::vk;

/// Shared final encoding for already admitted direct compute producers. The
/// borrowed bindings avoid allocating a descriptor-set vector on hot paths.
/// The producer owns dependencies, generation validation and fence retention.
pub struct DirectCompute<'a> {
    pub pipeline: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    pub sets: &'a [vk::DescriptorSet],
    pub push: &'a [u8],
    pub limits: [u32; 3],
}

impl DirectCompute<'_> {
    pub fn validate(&self, command: vk::CommandBuffer, groups: [u32; 3]) -> Result<()> {
        ensure!(command != vk::CommandBuffer::null(), "missing compute command buffer");
        ensure!(self.pipeline != vk::Pipeline::null() && self.layout != vk::PipelineLayout::null(),
            "compute pass has no prebuilt pipeline/layout");
        ensure!(self.sets.iter().all(|s| *s != vk::DescriptorSet::null()), "null compute descriptor set");
        ensure!(self.push.len() % 4 == 0, "unaligned compute push constants");
        ensure!(groups.into_iter().zip(self.limits).all(|(g, max)| max != 0 && g <= max),
            "compute group count exceeds device limits: {groups:?}");
        Ok(())
    }

    /// # Safety
    /// Validate first. Command buffer is actively recording outside rendering;
    /// the device, compatible bindings, declared push range and dependencies
    /// all belong to this recording and are retained through its completion.
    pub unsafe fn encode(&self, device: &ash::Device, command: vk::CommandBuffer, groups: [u32; 3]) {
        unsafe {
            device.cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            if !self.sets.is_empty() {
                device.cmd_bind_descriptor_sets(command, vk::PipelineBindPoint::COMPUTE,
                    self.layout, 0, self.sets, &[]);
            }
            if !self.push.is_empty() {
                device.cmd_push_constants(command, self.layout, vk::ShaderStageFlags::COMPUTE, 0, self.push);
            }
            device.cmd_dispatch(command, groups[0], groups[1], groups[2]);
        }
    }
}

