//! Descriptor support for acceleration structures (docs/engine/vulkan-rt/design.md sections 2.1
//! and 4.4): the one place the native kernels get a `VK_DESCRIPTOR_TYPE_ACCELERATION_STRUCTURE_KHR`
//! binding, its descriptor write and the descriptor sets they bind a frame's TLAS through.
//!
//! The TLAS is written into a per-dispatch descriptor set. It never enters the bindless
//! update-after-bind set (`descriptorBindingAccelerationStructureUpdateAfterBind` is not
//! requested), and the title-shader binder (`startup_sv_binder`) has no acceleration-structure
//! kind: title stages that traverse a BVH are replaced by native kernels, not lowered.
//!
//! Every constructor takes [`RayTracingCaps`], which only exists when the device negotiated
//! `accelerationStructure` and `rayQuery` (`EnabledShaderFeatures::require_ray_tracing`).
//!
//! Spec rules relied on (Vulkan SDK 1.4.363.1 registry, `validusage.json`):
//! - a write of this descriptor type carries `VkWriteDescriptorSetAccelerationStructureKHR` in
//!   its `pNext` chain with `accelerationStructureCount == descriptorCount`
//!   (VUID-VkWriteDescriptorSet-descriptorType-02382);
//! - each written structure is a top-level one (VUID-...-pAccelerationStructures-03579) and
//!   `VK_NULL_HANDLE` needs the `nullDescriptor` feature (03580), which is not enabled: a null
//!   TLAS is refused here;
//! - a set must not be updated or its pool reset while a pending command buffer uses it
//!   (VUID-vkResetDescriptorPool-descriptorPool-00313), hence [`TraceSets::reset`]'s contract.

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use sv_vkcore::vk_device::RayTracingCaps;

/// One acceleration-structure binding of a set layout.
pub fn tlas_layout_binding(
    _caps: RayTracingCaps,
    binding: u32,
    stages: vk::ShaderStageFlags,
) -> vk::DescriptorSetLayoutBinding<'static> {
    vk::DescriptorSetLayoutBinding::default()
        .binding(binding)
        .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
        .descriptor_count(1)
        .stage_flags(stages)
}

/// Writes one top-level acceleration structure into `set` at `binding`.
///
/// # Safety
/// `set` was allocated from a layout whose `binding` is an acceleration-structure binding and
/// is not used by any pending command buffer; `tlas` is a live top-level structure of `device`
/// and stays alive until the last command buffer that binds `set` has completed.
pub unsafe fn write_tlas(
    device: &Device,
    _caps: RayTracingCaps,
    set: vk::DescriptorSet,
    binding: u32,
    tlas: vk::AccelerationStructureKHR,
) -> Result<()> {
    ensure!(
        set != vk::DescriptorSet::null() && tlas != vk::AccelerationStructureKHR::null(),
        "acceleration-structure descriptor write without a set or a TLAS"
    );
    let structures = [tlas];
    let mut info = vk::WriteDescriptorSetAccelerationStructureKHR::default().acceleration_structures(&structures);
    let mut write = vk::WriteDescriptorSet::default()
        .dst_set(set)
        .dst_binding(binding)
        .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
        .push_next(&mut info);
    // The count lives in the chained struct; the base struct has no array for this type.
    write.descriptor_count = 1;
    unsafe { device.update_descriptor_sets(&[write], &[]) };
    Ok(())
}

/// Sizes of a [`TraceSets`] pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceSetBudget {
    pub sets: u32,
    pub acceleration_structures: u32,
    pub storage_buffers: u32,
}

impl TraceSetBudget {
    /// The `VkDescriptorPoolSize` list; a zero count is left out (a pool size of 0 is invalid,
    /// VUID-VkDescriptorPoolSize-descriptorCount-00302).
    pub fn pool_sizes(self) -> Vec<vk::DescriptorPoolSize> {
        [
            (vk::DescriptorType::ACCELERATION_STRUCTURE_KHR, self.acceleration_structures),
            (vk::DescriptorType::STORAGE_BUFFER, self.storage_buffers),
        ]
        .into_iter()
        .filter(|(_, count)| *count != 0)
        .map(|(ty, descriptor_count)| vk::DescriptorPoolSize { ty, descriptor_count })
        .collect()
    }
}

/// Descriptor sets of the trace kernels for one recording: allocated per dispatch, all returned
/// together by [`TraceSets::reset`] once that recording has executed or was discarded.
pub struct TraceSets {
    device: Device,
    pool: vk::DescriptorPool,
    budget: TraceSetBudget,
    allocated: u32,
}

impl TraceSets {
    /// # Safety
    /// `device` is the device `caps` was negotiated on and outlives the returned pool.
    pub unsafe fn new(device: &Device, _caps: RayTracingCaps, budget: TraceSetBudget) -> Result<Self> {
        let sizes = budget.pool_sizes();
        ensure!(budget.sets != 0 && !sizes.is_empty(), "empty trace descriptor budget");
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(budget.sets).pool_sizes(&sizes),
                None,
            )
        }
        .context("create trace descriptor pool")?;
        Ok(Self { device: device.clone(), pool, budget, allocated: 0 })
    }

    /// A fresh set of `layout`, valid until the next [`TraceSets::reset`].
    pub fn allocate(&mut self, layout: vk::DescriptorSetLayout) -> Result<vk::DescriptorSet> {
        ensure!(self.allocated < self.budget.sets, "trace descriptor pool is exhausted ({} sets)", self.budget.sets);
        let layouts = [layout];
        // SAFETY: the pool and the layout are live objects of `self.device`; the pool is only
        // used behind `&mut self` (descriptor pools are externally synchronized).
        let sets = unsafe {
            self.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&layouts),
            )
        }
        .context("allocate trace descriptor set")?;
        self.allocated += 1;
        Ok(sets[0])
    }

    pub fn allocated(&self) -> u32 {
        self.allocated
    }

    /// Returns every set to the pool.
    ///
    /// # Safety
    /// No pending command buffer uses a set of this pool: the recording they were bound in has
    /// executed (its receipt is retired) or was discarded.
    pub unsafe fn reset(&mut self) -> Result<()> {
        if self.allocated != 0 {
            unsafe { self.device.reset_descriptor_pool(self.pool, vk::DescriptorPoolResetFlags::empty()) }
                .context("reset trace descriptor pool")?;
            self.allocated = 0;
        }
        Ok(())
    }
}

impl Drop for TraceSets {
    fn drop(&mut self) {
        // SAFETY: the owner drops this with the device idle or with no pending use (as `reset`).
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tlas_binding_is_one_acceleration_structure() {
        let binding = tlas_layout_binding(RayTracingCaps::default(), 3, vk::ShaderStageFlags::COMPUTE);
        assert_eq!(binding.binding, 3);
        assert_eq!(binding.descriptor_type, vk::DescriptorType::ACCELERATION_STRUCTURE_KHR);
        assert_eq!(binding.descriptor_count, 1);
        assert_eq!(binding.stage_flags, vk::ShaderStageFlags::COMPUTE);
    }

    #[test]
    fn pool_sizes_leave_out_zero_counts() {
        let sizes = TraceSetBudget { sets: 2, acceleration_structures: 1, storage_buffers: 3 }.pool_sizes();
        assert_eq!(sizes.len(), 2);
        assert_eq!(sizes[0].ty, vk::DescriptorType::ACCELERATION_STRUCTURE_KHR);
        assert_eq!(sizes[1].descriptor_count, 3);
        let only_buffers = TraceSetBudget { sets: 1, acceleration_structures: 0, storage_buffers: 1 }.pool_sizes();
        assert_eq!(only_buffers.len(), 1);
        assert_eq!(only_buffers[0].ty, vk::DescriptorType::STORAGE_BUFFER);
    }
}
