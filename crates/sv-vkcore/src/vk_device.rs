//! Single renderer device, queue lock, capabilities and pool lifetime.
use std::any::{Any, TypeId};
use std::ffi::CStr;
use std::ops::{Deref, Range};
use std::sync::{Mutex, MutexGuard};

use anyhow::{Context, Result, ensure};
use ash::{Device, Entry, Instance, ext, khr, vk};

use crate::vk_upload_ring::{UploadLimits, UploadQueue};

pub const TITLE_PAGE_BYTES: u64 = 64 * 1024;
static RENDERER_POOL: Mutex<Option<RendererPool>> = Mutex::new(None);

/// Optional preparation must never wait for the renderer while an effect is published.
pub fn try_shader_device() -> Option<(vk::Device, EnabledShaderFeatures)> {
    let guard = RENDERER_POOL.try_lock().ok()?;
    let pool = guard.as_ref()?;
    Some((pool.device.handle(), pool.enabled_shader_features))
}

/// Snapshot a required shader device outside any renderer or publication lock.
/// Wait for concurrent users, then release the pool before shader lowering.
/// Optional work under a publication lock must use `try_shader_device`.
pub fn required_shader_device() -> Result<(vk::Device, EnabledShaderFeatures)> {
    let guard = lock_renderer_pool()?;
    let pool = guard.as_ref().context("missing renderer pool")?;
    Ok((pool.device.handle(), pool.enabled_shader_features))
}

/// Flush the current cache before a diagnostic stop that will bypass Drop.
pub fn checkpoint_pipelines() {
    if let Ok(guard) = RENDERER_POOL.try_lock() {
        if let Some(pool) = guard.as_ref() {
            unsafe { crate::pipeline_cache::checkpoint(&pool.device) };
        }
    }
}

/// The sole serialization point for renderer device, queue and owner access.
/// Composition must not re-enter this lock from an operation borrowing the pool.
pub fn lock_renderer_pool() -> Result<MutexGuard<'static, Option<RendererPool>>> {
    RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))
}

/// Inspect existing upload receipts without waiting on the pool or the GPU.
/// A busy pool supplies no evidence. An old queue cannot certify this device.
pub fn try_upload_progress(points: &[crate::vk_upload_ring::UploadPoint]) -> Result<Option<crate::vk_upload_ring::UploadProgress>> {
    let guard = match RENDERER_POOL.try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
        Err(_) => anyhow::bail!("renderer pool lock poisoned"),
    };
    let queue = guard.as_ref().context("missing renderer pool")?.services.upload_ring.as_ref()
        .context("missing upload ring")?;
    Ok(Some(queue.progress(points)?.context("foreign or unsubmitted upload receipt")?))
}

/// Composition-owned resources live in the same slot and are retired before
/// their device. The device layer never dispatches into those subsystems by name.
pub trait PoolResources: Any + Send {
    fn retire(&mut self, device: &Device);

    /// Project a composition-owned bank without transferring its lifetime or lock.
    fn component_mut(&mut self, _kind: TypeId) -> Option<&mut dyn Any> {
        None
    }
}

/// Additional Vulkan features supplied by the device consumer at probe time.
pub struct DeviceExtras<P> {
    pub plan: P,
    pub extensions: &'static [&'static CStr],
    pub apply_core_features:
        fn(&P, &mut vk::PhysicalDeviceFeatures, &mut vk::PhysicalDeviceVulkan12Features<'_>),
    pub decompression: Option<vk::PhysicalDeviceMemoryDecompressionFeaturesNV<'static>>,
    pub maintenance5: Option<vk::PhysicalDeviceMaintenance5FeaturesKHR<'static>>,
}

/// Presentation feature ABI is supplied by the output implementation until
/// the pinned Vulkan bindings provide the extension directly.
pub trait PresentTimingFeature:
    Default + vk::ExtendsPhysicalDeviceFeatures2 + vk::ExtendsDeviceCreateInfo
{
    fn relative_time(&self) -> vk::Bool32;
    fn enable_relative_time(&mut self);
}

pub struct RendererInstance {
    pub entry: Entry,
    pub instance: Instance,
    surface_capabilities2: bool,
    surface_maintenance1: bool,
    /// Validation/debug-utils messenger (`vk_debug`); `None` unless requested and available.
    debug: Option<crate::vk_debug::DebugMessenger>,
}

impl Drop for RendererInstance {
    fn drop(&mut self) {
        if let Some(debug) = self.debug.take() {
            debug.destroy();
        }
        unsafe { self.instance.destroy_instance(None) };
    }
}

/// Shader features enabled on this logical device, not physical-device support.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnabledShaderFeatures {
    quad_control: bool,
    fragment_pixel_interlock: bool,
    explicit_gather_lod: bool,
    pub conservative_rasterization: bool,
    maximal_reconvergence: bool,
    runtime_descriptor_array: bool,
    null_descriptor: bool,
    compute_derivative_group_linear: bool,
    draw_indirect_first_instance: bool,
    independent_blend: bool,
    sampled_image_array_non_uniform_indexing: bool,
    storage_image_array_non_uniform_indexing: bool,
    fragment_stores_and_atomics: bool,
    storage_buffer_array_non_uniform_indexing: bool,
    uniform_texel_buffer_array_non_uniform_indexing: bool,
    sampler_filter_minmax: bool,
    sampler_mirror_clamp_to_edge: bool,
    descriptor_indexing: DescriptorIndexing,
    mesh_shader: MeshShaderSupport,
    ray_tracing: RayTracingSupport,
    clip_distance: bool,
    resource_min_lod: bool,
    image_gather_extended: bool,
    sample_rate_shading: bool,
    subgroup_size_control: bool,
    compute_full_subgroups: bool,
    maintenance5: bool,
}

/// Enabled Vulkan 1.2 descriptor-indexing binding features (r405 bindless heap set).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DescriptorIndexing {
    pub partially_bound: bool,
    pub update_unused_while_pending: bool,
    pub sampled_image_update_after_bind: bool,
}

/// Mesh work of one meshlet draw: workgroup 128 invocations (two Wave64 waves), up to 128 vertices and
/// 128 triangles (`ngg::mesh_lower` LANES / MAX_VERTICES / MAX_PRIMITIVES).
pub const MESH_WORKGROUP_INVOCATIONS: u32 = 128;
pub const MESH_MAX_OUTPUT_VERTICES: u32 = 128;
pub const MESH_MAX_OUTPUT_PRIMITIVES: u32 = 128;
/// Largest PARAM count of the lowered fast-launch census (r385 report section 3.1): 10 vec4 params plus position.
pub const MESH_MAX_PARAMS: u32 = 10;

/// The `VkPhysicalDeviceMeshShaderPropertiesEXT` limits the meshlet draw checks per pipeline and per draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshShaderCaps {
    pub max_work_group_count: [u32; 3],
    pub max_work_group_total_count: u32,
    pub max_work_group_invocations: u32,
    pub max_work_group_size_x: u32,
    pub max_output_vertices: u32,
    pub max_output_primitives: u32,
    pub max_output_memory_size: u32,
    pub max_output_components: u32,
    pub max_shared_memory_size: u32,
    pub per_vertex_granularity: u32,
    pub per_primitive_granularity: u32,
}

impl MeshShaderCaps {
    /// Conservative output storage of one meshlet workgroup with `params` vec4 PARAM outputs: every
    /// per-vertex location (position + params) as 16 bytes over the granularity-padded vertex count, and the
    /// triangle index triple padded to 16 bytes over the padded primitive count (spec "Mesh Shader Output").
    pub fn output_bytes(&self, params: u32) -> u64 {
        let pad = |n: u32, g: u32| u64::from(n.next_multiple_of(g.max(1)));
        pad(MESH_MAX_OUTPUT_VERTICES, self.per_vertex_granularity) * 16 * u64::from(1 + params)
            + pad(MESH_MAX_OUTPUT_PRIMITIVES, self.per_primitive_granularity) * 16
    }

    /// Budget for user vec4 outputs after reserving position and triangle
    /// indices. Use the same padded sizes as the final pipeline check.
    pub fn param_budget(&self) -> u32 {
        let fixed = self.output_bytes(0);
        let stride = self.output_bytes(1) - fixed;
        let by_memory = u64::from(self.max_output_memory_size).saturating_sub(fixed) / stride;
        (by_memory as u32).min((self.max_output_components / 4).saturating_sub(1))
    }

    /// Per-pipeline limits of one lowered mesh stage (`params` vec4 outputs, `lds_bytes` workgroup storage).
    pub fn check_stage(&self, params: u32, lds_bytes: u32) -> Result<()> {
        ensure!(self.output_bytes(params) <= u64::from(self.max_output_memory_size),
            "mesh stage with {params} params needs {} output bytes, above maxMeshOutputMemorySize {}",
            self.output_bytes(params), self.max_output_memory_size);
        ensure!(4 * (1 + params) <= self.max_output_components,
            "mesh stage with {params} params needs {} output components, above maxMeshOutputComponents {}",
            4 * (1 + params), self.max_output_components);
        ensure!(lds_bytes <= self.max_shared_memory_size,
            "mesh stage needs {lds_bytes} workgroup bytes, above maxMeshSharedMemorySize {}", self.max_shared_memory_size);
        Ok(())
    }
}

/// Whether `VK_EXT_mesh_shader` is enabled on this device, or the named reason it is not (logged once at
/// device init). There is no emulation: meshlet geometry draws are refused by this reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshShaderSupport {
    Enabled(MeshShaderCaps),
    Refused(&'static str),
}

impl Default for MeshShaderSupport {
    fn default() -> Self {
        MeshShaderSupport::Refused("VK_EXT_mesh_shader was not negotiated on this device")
    }
}

impl MeshShaderSupport {
    /// Device-init decision from the advertised extension, the `meshShader` feature and the limits the
    /// meshlet workgroup needs (one 128-invocation workgroup, 128 vertices / 128 triangles, 10 params).
    pub fn negotiate(advertised: bool, mesh_shader: vk::Bool32, caps: MeshShaderCaps) -> Self {
        let refuse = MeshShaderSupport::Refused;
        if !advertised {
            return refuse("device lacks VK_EXT_mesh_shader");
        }
        if mesh_shader != vk::TRUE {
            return refuse("VK_EXT_mesh_shader without the meshShader feature");
        }
        if caps.max_work_group_invocations < MESH_WORKGROUP_INVOCATIONS {
            return refuse("maxMeshWorkGroupInvocations below 128");
        }
        if caps.max_work_group_size_x < MESH_WORKGROUP_INVOCATIONS {
            return refuse("maxMeshWorkGroupSize[0] below 128");
        }
        if caps.max_output_vertices < MESH_MAX_OUTPUT_VERTICES {
            return refuse("maxMeshOutputVertices below 128");
        }
        if caps.max_output_primitives < MESH_MAX_OUTPUT_PRIMITIVES {
            return refuse("maxMeshOutputPrimitives below 128");
        }
        if caps.output_bytes(MESH_MAX_PARAMS) > u64::from(caps.max_output_memory_size) {
            return refuse("maxMeshOutputMemorySize below 128 vertices x 11 vec4 + 128 triangles");
        }
        if caps.max_work_group_count[0] == 0 || caps.max_work_group_total_count == 0 {
            return refuse("maxMeshWorkGroupCount[0] or maxMeshWorkGroupTotalCount is zero");
        }
        MeshShaderSupport::Enabled(caps)
    }
}

/// The `VkPhysicalDeviceAccelerationStructurePropertiesKHR` limits the native RT scene owner checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RayTracingCaps {
    pub min_scratch_offset_alignment: u32,
    pub max_instance_count: u64,
    pub max_primitive_count: u64,
    pub max_geometry_count: u64,
}

impl RayTracingCaps {
    /// Reads the limits from a physical device that advertises `VK_KHR_acceleration_structure`.
    ///
    /// # Safety
    /// `physical` belongs to `instance` and advertises the extension (the properties struct is
    /// only defined then).
    pub unsafe fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        let mut props = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut all = vk::PhysicalDeviceProperties2::default().push_next(&mut props);
        unsafe { instance.get_physical_device_properties2(physical, &mut all) };
        Self {
            min_scratch_offset_alignment: props.min_acceleration_structure_scratch_offset_alignment,
            max_instance_count: props.max_instance_count,
            max_primitive_count: props.max_primitive_count,
            max_geometry_count: props.max_geometry_count,
        }
    }
}

/// Whether acceleration structures and ray query are enabled on this device, or the named reason
/// they are not (logged once at device init). There is no software traversal: with `Refused` the
/// native RT scene owner cannot be created; selected RT requests receive a named error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayTracingSupport {
    Enabled(RayTracingCaps),
    Refused(&'static str),
}

impl Default for RayTracingSupport {
    fn default() -> Self {
        RayTracingSupport::Refused("ray tracing was not negotiated on this device")
    }
}

/// Offline negative-probe reason only. The coherent device init never applies env RT overrides.
pub const RAY_TRACING_DISABLED_BY_ENV: &str = "disabled by SKYLINEVICE_RT=0";

/// What device init found for ray tracing, before the decision.
#[derive(Clone, Copy, Debug)]
pub struct RayTracingProbe {
    /// `VK_KHR_acceleration_structure` and `VK_KHR_deferred_host_operations` advertised.
    pub accel_ext: bool,
    /// `VK_KHR_ray_query` advertised.
    pub ray_query_ext: bool,
    pub buffer_address: bool,
    pub acceleration_structure: vk::Bool32,
    pub ray_query: vk::Bool32,
    /// `R32G32B32_SFLOAT` has `ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR` buffer features.
    pub float3_vertex_format: bool,
    pub caps: RayTracingCaps,
}

impl RayTracingSupport {
    /// Device-init decision. Acceleration structures without ray query have no consumer, so
    /// `Enabled` needs both; each missing piece has its own reason.
    pub fn negotiate(probe: RayTracingProbe) -> Self {
        let refuse = RayTracingSupport::Refused;
        if !probe.accel_ext {
            return refuse("device lacks VK_KHR_acceleration_structure or VK_KHR_deferred_host_operations");
        }
        if !probe.ray_query_ext {
            return refuse("device lacks VK_KHR_ray_query");
        }
        if !probe.buffer_address {
            return refuse("bufferDeviceAddress feature is off");
        }
        if probe.acceleration_structure != vk::TRUE {
            return refuse("VK_KHR_acceleration_structure without the accelerationStructure feature");
        }
        if probe.ray_query != vk::TRUE {
            return refuse("VK_KHR_ray_query without the rayQuery feature");
        }
        if !probe.float3_vertex_format {
            return refuse("R32G32B32_SFLOAT lacks ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR");
        }
        let caps = probe.caps;
        if caps.max_instance_count == 0 || caps.max_primitive_count == 0 || caps.max_geometry_count == 0 {
            return refuse("an acceleration-structure count limit is zero");
        }
        if !caps.min_scratch_offset_alignment.is_power_of_two() {
            return refuse("minAccelerationStructureScratchOffsetAlignment is not a power of two");
        }
        RayTracingSupport::Enabled(caps)
    }

    /// Offline capability-probe helper only; NOT applied by native device initialization.
    pub fn with_env_override(self, value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("0") => RayTracingSupport::Refused(RAY_TRACING_DISABLED_BY_ENV),
            _ => self,
        }
    }

    pub fn is_enabled(self) -> bool {
        matches!(self, RayTracingSupport::Enabled(_))
    }
}

impl EnabledShaderFeatures {
    /// `VK_KHR_maintenance5` enabled on this device: buffer views may chain
    /// `VkBufferUsageFlags2CreateInfoKHR` to restrict their usage to the descriptor's texel usage.
    pub fn maintenance5(self) -> bool {
        self.maintenance5
    }

    /// Explicit null descriptors are legal only when enabled at device creation.
    pub fn null_descriptor(self) -> bool {
        self.null_descriptor
    }

    /// Enables linear compute derivative groups (SPIR-V capability 5350, CS1288).
    pub fn compute_derivative_group_linear(self) -> bool {
        self.compute_derivative_group_linear
    }

    /// Runtime "ray tracing supported" flag of this device.
    pub fn ray_tracing_support(self) -> RayTracingSupport {
        self.ray_tracing
    }

    /// The enabled acceleration-structure limits, or the named device-init refusal.
    pub fn require_ray_tracing(self) -> Result<RayTracingCaps> {
        match self.ray_tracing {
            RayTracingSupport::Enabled(caps) => Ok(caps),
            RayTracingSupport::Refused(why) => anyhow::bail!("ray tracing is unavailable: {why}"),
        }
    }

    /// The enabled mesh-shader limits, or the named device-init refusal.
    pub fn mesh_shader(self) -> Result<MeshShaderCaps> {
        match self.mesh_shader {
            MeshShaderSupport::Enabled(caps) => Ok(caps),
            MeshShaderSupport::Refused(why) => anyhow::bail!("meshlet geometry needs VK_EXT_mesh_shader: {why}"),
        }
    }

    pub fn mesh_shader_support(self) -> MeshShaderSupport {
        self.mesh_shader
    }

    /// Captured from the final VkDeviceCreateInfo core mask.
    pub fn draw_indirect_first_instance(self) -> bool {
        self.draw_indirect_first_instance
    }

    pub fn independent_blend(self) -> bool {
        self.independent_blend
    }

    /// Whether shaderClipDistance was enabled on this logical device.
    pub fn shader_clip_distance(self) -> bool {
        self.clip_distance
    }

    /// Call for every lowered stage declaring SPIR-V capability 32 (ClipDistance),
    /// before creating its shader module/pipeline. Stages without that capability
    /// must not be required to pass this check. Keep existing device-epoch checks:
    /// an enabled-feature snapshot is valid only for its owning logical device.
    pub fn check_clip_distance(self) -> Result<()> {
        ensure!(self.clip_distance,
            "SPIR-V ClipDistance capability (32) requires enabled shaderClipDistance on this logical device");
        Ok(())
    }

    pub fn shader_resource_min_lod(self) -> bool {
        self.resource_min_lod
    }

    /// Whether shaderImageGatherExtended was enabled on this logical device.
    pub fn shader_image_gather_extended(self) -> bool {
        self.image_gather_extended
    }

    /// Call for every lowered stage declaring SPIR-V capability 25 (ImageGatherExtended: gathers with
    /// non-constant or Offset operands, e.g. RDNA `image_gather4_lz_o`), before creating its module/pipeline.
    pub fn check_image_gather_extended(self) -> Result<()> {
        ensure!(self.image_gather_extended,
            "SPIR-V ImageGatherExtended capability (25) requires enabled shaderImageGatherExtended on this logical device");
        Ok(())
    }

    fn with_enabled_core_features(mut self, enabled: &vk::PhysicalDeviceFeatures) -> Self {
        self.fragment_stores_and_atomics = enabled.fragment_stores_and_atomics == vk::TRUE;
        self.draw_indirect_first_instance = enabled.draw_indirect_first_instance == vk::TRUE;
        self.independent_blend = enabled.independent_blend == vk::TRUE;
        self.clip_distance = enabled.shader_clip_distance == vk::TRUE;
        self.resource_min_lod = enabled.shader_resource_min_lod == vk::TRUE;
        self.image_gather_extended = enabled.shader_image_gather_extended == vk::TRUE;
        self.sample_rate_shading = enabled.sample_rate_shading == vk::TRUE;
        self
    }

    /// Use the exact Vulkan 1.3 feature mask supplied at device creation.
    pub fn with_enabled_vulkan13(mut self, enabled: &vk::PhysicalDeviceVulkan13Features<'_>) -> Self {
        self.subgroup_size_control = enabled.subgroup_size_control == vk::TRUE;
        self.compute_full_subgroups = enabled.compute_full_subgroups == vk::TRUE;
        self
    }

    /// `subgroupSizeControl` is enabled (required to chain a required subgroup size).
    pub fn subgroup_size_control(self) -> bool {
        self.subgroup_size_control
    }

    pub fn compute_full_subgroups(self) -> bool {
        self.compute_full_subgroups
    }

    /// SPIR-V `SampleRateShading` (capability 35) needs `sampleRateShading`.
    pub fn sample_rate_shading(self) -> bool {
        self.sample_rate_shading
    }

    pub fn check_subgroup_size_control(self) -> Result<()> {
        ensure!(
            self.subgroup_size_control,
            "a required subgroup size needs subgroupSizeControl (VUID-VkPipelineShaderStageCreateInfo-pNext-02755)"
        );
        Ok(())
    }

    pub fn check_sample_rate_shading(self) -> Result<()> {
        ensure!(
            self.sample_rate_shading,
            "SPIR-V SampleRateShading needs sampleRateShading (VUID-VkShaderModuleCreateInfo-pCode-08740)"
        );
        Ok(())
    }

    pub fn check_explicit_gather_lod(self) -> Result<()> {
        ensure!(self.explicit_gather_lod, "runtime-LOD gather requires VK_AMD_texture_gather_bias_lod");
        Ok(())
    }

    fn negotiate(
        maximal_reconvergence_advertised: bool,
        maximal_reconvergence_reported: vk::Bool32,
        quad_control_advertised: bool,
        quad_control_reported: vk::Bool32,
    ) -> Self {
        let maximal_reconvergence = maximal_reconvergence_advertised
            && maximal_reconvergence_reported == vk::TRUE;
        Self {
            maximal_reconvergence,
            quad_control: quad_control_advertised
                && maximal_reconvergence
                && quad_control_reported == vk::TRUE,
            ..Self::default()
        }
    }

    /// Use the exact Vulkan 1.2 feature mask supplied at device creation.
    pub fn with_enabled_vulkan12(mut self, enabled: &vk::PhysicalDeviceVulkan12Features<'_>) -> Self {
        self.runtime_descriptor_array = enabled.runtime_descriptor_array == vk::TRUE;
        self.sampled_image_array_non_uniform_indexing =
            enabled.shader_sampled_image_array_non_uniform_indexing == vk::TRUE;
        self.storage_image_array_non_uniform_indexing =
            enabled.shader_storage_image_array_non_uniform_indexing == vk::TRUE;
        self.uniform_texel_buffer_array_non_uniform_indexing =
            enabled.shader_uniform_texel_buffer_array_non_uniform_indexing == vk::TRUE;
        self.storage_buffer_array_non_uniform_indexing =
            enabled.shader_storage_buffer_array_non_uniform_indexing == vk::TRUE;
        self.sampler_filter_minmax = enabled.sampler_filter_minmax == vk::TRUE;
        self.sampler_mirror_clamp_to_edge = enabled.sampler_mirror_clamp_to_edge == vk::TRUE;
        self.descriptor_indexing = DescriptorIndexing {
            partially_bound: enabled.descriptor_binding_partially_bound == vk::TRUE,
            update_unused_while_pending: enabled.descriptor_binding_update_unused_while_pending == vk::TRUE,
            sampled_image_update_after_bind: enabled.descriptor_binding_sampled_image_update_after_bind == vk::TRUE,
        };
        self
    }

    /// Descriptor-indexing binding features enabled on this device.
    pub fn descriptor_indexing(self) -> DescriptorIndexing {
        self.descriptor_indexing
    }

    pub fn runtime_descriptor_array(self) -> bool {
        self.runtime_descriptor_array
    }

    pub fn sampled_image_array_non_uniform_indexing(self) -> bool {
        self.sampled_image_array_non_uniform_indexing
    }

    pub fn storage_image_array_non_uniform_indexing(self) -> bool {
        self.storage_image_array_non_uniform_indexing
    }

    pub fn fragment_stores_and_atomics(self) -> bool {
        self.fragment_stores_and_atomics
    }

    pub fn uniform_texel_buffer_array_non_uniform_indexing(self) -> bool {
        self.uniform_texel_buffer_array_non_uniform_indexing
    }

    pub fn storage_buffer_array_non_uniform_indexing(self) -> bool {
        self.storage_buffer_array_non_uniform_indexing
    }

    pub fn sampler_filter_minmax(self) -> bool {
        self.sampler_filter_minmax
    }

    pub fn sampler_mirror_clamp_to_edge(self) -> bool {
        self.sampler_mirror_clamp_to_edge
    }

    pub fn fragment_quad_control(self) -> bool {
        self.quad_control && self.maximal_reconvergence
    }

    pub fn check_fragment_pixel_interlock(self) -> Result<()> {
        ensure!(self.fragment_pixel_interlock,
            "ordered-pixel shader requires VK_EXT_fragment_shader_interlock and fragmentShaderPixelInterlock");
        Ok(())
    }

    pub fn maximal_reconvergence(self) -> bool {
        self.maximal_reconvergence
    }
}

pub struct DeviceServices {
    pub device: Device,
    memory: vk::DeviceMemory,
    timeline: vk::Semaphore,
    pub capacity: u64,
    pub startup_ranges: Option<[Range<vk::DeviceSize>; 2]>,
    pub physical: vk::PhysicalDevice,
    pub family: u32,
    pub core_features: vk::PhysicalDeviceFeatures,
    pub enabled_shader_features: EnabledShaderFeatures,
    pub max_sampler_anisotropy: f32,
    pub relative_present_timing: std::result::Result<(), &'static str>,
    pub swapchain_maintenance1: bool,
    pub owner: RendererInstance,
    pub upload_ring: Option<UploadQueue>,
}

pub struct RendererPool {
    services: DeviceServices,
    resources: Option<Box<dyn PoolResources>>,
}

impl Deref for RendererPool {
    type Target = DeviceServices;

    fn deref(&self) -> &Self::Target {
        &self.services
    }
}

impl Drop for RendererPool {
    fn drop(&mut self) {
        drop(self.services.upload_ring.take());
        let _ = unsafe { self.device.device_wait_idle() };
        if let Some(mut resources) = self.resources.take() {
            resources.retire(&self.device);
        }
        // Every pooled resource is retired above; release the sub-allocator's
        // blocks before the device goes away.
        crate::vk_memory::retire_device(&self.device);
        unsafe {
            crate::pipeline_cache::retire(&self.device);
            self.device.destroy_semaphore(self.timeline, None);
            self.device.free_memory(self.memory, None);
            self.device.destroy_device(None);
        }
    }
}

impl DeviceServices {
    /// A runtime-LOD gather owner must check each actual bound view's image configuration.
    /// An enabled VK_AMD_texture_gather_bias_lod is necessary but not sufficient.
    pub fn check_explicit_gather_lod_format(&self, image: &vk::PhysicalDeviceImageFormatInfo2<'_>) -> Result<()> {
        self.enabled_shader_features.check_explicit_gather_lod()?;
        let mut gather = vk::TextureLODGatherFormatPropertiesAMD::default();
        let mut format = vk::ImageFormatProperties2::default().push_next(&mut gather);
        unsafe {
            self.owner.instance.get_physical_device_image_format_properties2(self.physical, image, &mut format)
        }.with_context(|| format!("runtime-LOD gather format query failed for {:?}", image.format))?;
        ensure!(gather.supports_texture_gather_lod_bias_amd == vk::TRUE,
            "runtime-LOD gather unsupported for {:?} with {:?} tiling", image.format, image.tiling);
        Ok(())
    }

    pub fn ensure_upload_ring(&mut self) -> Result<()> {
        if self.upload_ring.is_none() {
            self.upload_ring = Some(unsafe {
                UploadQueue::new(
                    &self.owner.instance,
                    self.physical,
                    &self.device,
                    self.device.get_device_queue(self.family, 0),
                    self.family,
                    UploadLimits {
                        bytes: 32 * 1024 * 1024,
                        leases: 128,
                        batches: 8,
                        copies_per_batch: 32,
                    },
                )
            }?);
        }
        Ok(())
    }
}

impl RendererPool {
    pub fn services_mut(&mut self) -> &mut DeviceServices {
        &mut self.services
    }

    /// Check the composition owner without changing lock ownership or lifetime.
    pub fn parts_mut<R: PoolResources>(&mut self) -> Result<(&mut DeviceServices, &mut R)> {
        let resources = self
            .resources
            .as_deref_mut()
            .context("missing renderer resources")?;
        let resources = (resources as &mut dyn Any)
            .downcast_mut()
            .context("wrong renderer resource owner")?;
        Ok((&mut self.services, resources))
    }

    /// Borrow device services and a typed bank from the same pool instance.
    pub fn component_mut<R: Any + Send>(&mut self) -> Result<(&mut DeviceServices, &mut R)> {
        let resources = self.resources.as_deref_mut().context("missing renderer resources")?;
        let component = resources.component_mut(TypeId::of::<R>())
            .and_then(|component| component.downcast_mut::<R>())
            .context("wrong renderer resource owner")?;
        Ok((&mut self.services, component))
    }

    pub fn new<P, F: PresentTimingFeature>(
        capacity: u64,
        probe: impl Fn(&Instance, vk::PhysicalDevice, u32) -> Result<DeviceExtras<P>>,
        install: impl Fn(&Device) -> Result<()>,
        make_resources: impl FnOnce(P) -> Box<dyn PoolResources>,
    ) -> Result<Self> {
        unsafe {
            let entry = Entry::load().context("load Vulkan")?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"SkylineVice")
                .api_version(vk::API_VERSION_1_3);
            let mut extensions = vec![
                khr::surface::NAME.as_ptr(),
                khr::win32_surface::NAME.as_ptr(),
            ];
            let available = entry.enumerate_instance_extension_properties(None)?;
            let supports = |name| available.iter().any(|e| e.extension_name_as_c_str() == Ok(name));
            let surface_capabilities2 = supports(khr::get_surface_capabilities2::NAME);
            let surface_maintenance1 = surface_capabilities2 && supports(ext::surface_maintenance1::NAME);
            if surface_capabilities2 {
                extensions.push(khr::get_surface_capabilities2::NAME.as_ptr());
            }
            if surface_maintenance1 {
                extensions.push(ext::surface_maintenance1::NAME.as_ptr());
            }
            let mut debug_plan = crate::vk_debug::DebugPlan::probe(&entry);
            let layers = debug_plan.layers();
            if debug_plan.debug_utils {
                extensions.push(ext::debug_utils::NAME.as_ptr());
            }
            let mut instance_info = vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_layer_names(&layers)
                .enabled_extension_names(&extensions);
            if debug_plan.debug_utils {
                // Covers vkCreateInstance itself; the persistent messenger follows below.
                instance_info = instance_info.push_next(&mut debug_plan.create_info);
            }
            let instance = entry
                .create_instance(&instance_info, None)
                .context("create renderer Vulkan instance")?;
            let debug = debug_plan.attach(&entry, &instance);
            let owner = RendererInstance {
                entry,
                instance,
                surface_capabilities2,
                surface_maintenance1,
                debug,
            };
            let mut candidates = owner.instance.enumerate_physical_devices()?;
            candidates.sort_by_key(|&physical| {
                owner
                    .instance
                    .get_physical_device_properties(physical)
                    .device_type
                    != vk::PhysicalDeviceType::DISCRETE_GPU
            });

            let mut errors = Vec::new();
            for physical in candidates {
                match try_open_pool::<P, F>(&owner, physical, capacity, &probe, &install) {
                    Ok((
                        device,
                        family,
                        memory,
                        timeline,
                        core_features,
                        enabled_shader_features,
                        max_sampler_anisotropy,
                        relative_present_timing,
                        swapchain_maintenance1,
                        device_plan,
                    )) => {
                        let props = owner.instance.get_physical_device_properties(physical);
                        crate::pipeline_cache::register(&device, &props);
                        return Ok(Self {
                            services: DeviceServices {
                                device,
                                memory,
                                timeline,
                                capacity,
                                startup_ranges: None,
                                physical,
                                family,
                                core_features,
                                enabled_shader_features,
                                max_sampler_anisotropy,
                                relative_present_timing,
                                swapchain_maintenance1,
                                owner,
                                upload_ring: None,
                            },
                            resources: Some(make_resources(device_plan)),
                        });
                    }
                    Err(error) => errors.push(error.to_string()),
                }
            }
            anyhow::bail!(
                "no Vulkan device could back the renderer pool: {}",
                errors.join(", ")
            );
        }
    }
}

fn startup_ranges(first: u64, second: u64, capacity: u64) -> Result<[Range<vk::DeviceSize>; 2]> {
    let first = first
        .checked_next_multiple_of(TITLE_PAGE_BYTES)
        .context("first range size overflow")?;
    let second = second
        .checked_next_multiple_of(TITLE_PAGE_BYTES)
        .context("second range size overflow")?;
    let end = first
        .checked_add(second)
        .context("renderer ranges overflow")?;
    ensure!(
        end <= capacity,
        "renderer ranges need {end:#x} bytes from a {capacity:#x}-byte pool"
    );
    Ok([0..first, first..end])
}

pub fn reserve_startup_ranges(first: u64, second: u64) -> Result<()> {
    let mut pool = lock_renderer_pool()?;
    let pool = pool
        .as_mut()
        .context("Vulkan renderer device is unavailable")?;
    ensure!(
        pool.startup_ranges.is_none(),
        "renderer ranges already reserved"
    );
    // The title publishes two adjacent arena ranges after its console ring.
    // The native pool starts these at offset zero. Each future bind must
    // check its resource's Vulkan memory requirements against its own range.
    let ranges = startup_ranges(first, second, pool.capacity)?;
    eprintln!(
        "SkylineVice native device-local startup ranges: [{:#x}, {:#x}) and [{:#x}, {:#x})",
        ranges[0].start, ranges[0].end, ranges[1].start, ranges[1].end
    );
    pool.services.startup_ranges = Some(ranges);
    Ok(())
}

pub fn check_clear_configuration_formats(
    colors: &[vk::Format],
    depth: vk::Format,
) -> Result<()> {
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("Vulkan renderer device is unavailable")?;
    ensure!(
        pool.core_features.depth_clamp != 0,
        "Vulkan device lacks depth clamp for the title clear raster"
    );
    let features = |format| unsafe {
        pool.owner
            .instance
            .get_physical_device_format_properties(pool.physical, format)
            .optimal_tiling_features
    };
    for &format in colors {
        ensure!(
            features(format).contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT),
            "Vulkan format {format:?} lacks optimal color attachment support"
        );
    }
    ensure!(
        features(depth).contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT),
        "Vulkan format {depth:?} lacks optimal depth attachment support"
    );
    Ok(())
}

/// Instance/physical-device pair and the maintenance5 flag of the live renderer device, for texel-view
/// creation outside the pool lock (recordings must not re-enter [`lock_renderer_pool`]).
static TEXEL_VIEW_ENV: Mutex<Option<(Instance, vk::PhysicalDevice, bool)>> = Mutex::new(None);

fn texel_usage_feature(usage: vk::BufferUsageFlags) -> Option<vk::FormatFeatureFlags> {
    if usage == vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER {
        Some(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER)
    } else if usage == vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER {
        Some(vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER)
    } else {
        None
    }
}

/// Create a texel buffer view that serves exactly one descriptor type (`texel_usage` is `UNIFORM_TEXEL_BUFFER` or
/// `STORAGE_TEXEL_BUFFER`). With maintenance5 the view chains `VkBufferUsageFlags2CreateInfoKHR` so its usage is that
/// one bit, not the buffer's whole usage (VUID-VkBufferViewCreateInfo-format-08779). Without it the view inherits
/// `buffer_usage`; when that holds a texel usage the format does not support, the view is refused by name.
/// `buffer_usage` is `None` when the buffer's creation usage is not known (only `texel_usage` is then checked).
///
/// # Safety
/// `buffer` is a live buffer of `device`, created with `texel_usage`; offset/range satisfy the texel-buffer limits.
pub unsafe fn create_texel_buffer_view(
    device: &Device,
    buffer: vk::Buffer,
    buffer_usage: Option<vk::BufferUsageFlags>,
    format: vk::Format,
    offset: u64,
    range: u64,
    texel_usage: vk::BufferUsageFlags,
) -> Result<vk::BufferView> {
    let wanted = texel_usage_feature(texel_usage)
        .with_context(|| format!("texel buffer view usage {texel_usage:?} is neither UNIFORM_TEXEL_BUFFER nor STORAGE_TEXEL_BUFFER"))?;
    let (instance, physical, maintenance5) = TEXEL_VIEW_ENV
        .lock()
        .map_err(|_| anyhow::anyhow!("texel view environment lock poisoned"))?
        .clone()
        .context("texel buffer view: no renderer device")?;
    let features = unsafe { instance.get_physical_device_format_properties(physical, format) }.buffer_features;
    ensure!(features.contains(wanted), "texel buffer view {format:?} lacks {wanted:?}");
    let mut usage2 = vk::BufferUsageFlags2CreateInfoKHR::default().usage(vk::BufferUsageFlags2KHR::from_raw(u64::from(texel_usage.as_raw())));
    let mut info = vk::BufferViewCreateInfo::default().buffer(buffer).format(format).offset(offset).range(range);
    if maintenance5 {
        info = info.push_next(&mut usage2);
    } else if let Some(buffer_usage) = buffer_usage {
        for other in [vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER, vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER] {
            let need = texel_usage_feature(other).expect("texel usage");
            ensure!(
                !buffer_usage.contains(other) || features.contains(need),
                "texel buffer view {format:?} refused: VK_KHR_maintenance5 is unavailable, so the view inherits the buffer's \
                 {other:?} usage but the format lacks {need:?} (VUID-VkBufferViewCreateInfo-format-08779)"
            );
        }
    }
    Ok(unsafe { device.create_buffer_view(&info, None) }?)
}

pub fn with_startup_device<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>,
) -> Result<T> {
    let pool = lock_renderer_pool()?;
    let pool = pool.as_ref().context("missing renderer device")?;
    work(&pool.owner.instance, pool.physical, &pool.device)
}

#[cfg(test)]
mod tests {
    use super::{
        EnabledShaderFeatures, MESH_MAX_PARAMS, MeshShaderCaps, MeshShaderSupport, RAY_TRACING_DISABLED_BY_ENV,
        RayTracingCaps, RayTracingProbe, RayTracingSupport, TITLE_PAGE_BYTES, negotiate_core_features, startup_ranges,
        vk,
    };

    #[test]
    fn required_shader_device_waits_for_a_busy_pool() {
        use std::{sync::mpsc, time::Duration};

        let guard = super::lock_renderer_pool().unwrap();
        assert!(super::try_shader_device().is_none());
        let (ready, started) = mpsc::sync_channel(0);
        let (done, result) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            ready.send(()).unwrap();
            done.send(super::required_shader_device().map(|(device, _)| device)).unwrap();
        });
        started.recv().unwrap();
        let early = result.recv_timeout(Duration::from_millis(50));
        drop(guard);
        worker.join().unwrap();
        assert!(matches!(early, Err(mpsc::RecvTimeoutError::Timeout)));
        if let Err(error) = result.recv().unwrap() {
            assert_eq!(error.to_string(), "missing renderer pool");
        }
    }

    #[test]
    fn indirect_and_attachment_features_follow_the_enabled_device() {
        for first in [false, true] {
            for blend in [false, true] {
                let available = vk::PhysicalDeviceFeatures::default()
                    .draw_indirect_first_instance(first).independent_blend(blend);
                let features = EnabledShaderFeatures::default()
                    .with_enabled_core_features(&negotiate_core_features(&available));
                assert_eq!(features.draw_indirect_first_instance(), first);
                assert_eq!(features.independent_blend(), blend);
            }
        }
    }

    #[test]
    fn linear_derivatives_prefer_khr_and_never_request_quads() {
        assert!(!EnabledShaderFeatures::default().compute_derivative_group_linear());
        let khr = c"VK_KHR_compute_shader_derivatives";
        let nv = vk::NV_COMPUTE_SHADER_DERIVATIVES_NAME;
        for (advertised, expected) in [
            (&[][..], None),
            (&[nv][..], Some(nv)),
            (&[khr][..], Some(khr)),
            (&[nv, khr][..], Some(khr)),
        ] {
            let candidate = super::derivative_extension(|name| advertised.contains(&name));
            assert_eq!(candidate, expected);
            assert!(super::linear_derivative_request(candidate, vk::FALSE).is_none());
            let request = super::linear_derivative_request(candidate, vk::TRUE);
            assert_eq!(request.as_ref().map(|(name, _)| *name), expected);
            if let Some((_, features)) = request {
                assert_eq!(features.compute_derivative_group_linear, vk::TRUE);
                assert_eq!(features.compute_derivative_group_quads, vk::FALSE);
                assert!(features.p_next.is_null());
            }
        }
    }

    #[test]
    fn null_descriptors_are_optional_and_do_not_enable_other_robustness_features() {
        assert!(!EnabledShaderFeatures::default().null_descriptor());
        for advertised in [false, true] {
            for supported in [vk::FALSE, vk::TRUE] {
                let request = super::null_descriptor_request(advertised, supported);
                assert_eq!(request.is_some(), advertised && supported == vk::TRUE);
                if let Some(features) = request {
                    assert_eq!(features.null_descriptor, vk::TRUE);
                    assert_eq!(features.robust_buffer_access2, vk::FALSE);
                    assert_eq!(features.robust_image_access2, vk::FALSE);
                }
            }
        }
    }

    /// Spec minimum `VkPhysicalDeviceAccelerationStructurePropertiesKHR` values (required limits table).
    fn ray_probe() -> RayTracingProbe {
        RayTracingProbe {
            accel_ext: true,
            ray_query_ext: true,
            buffer_address: true,
            acceleration_structure: vk::TRUE,
            ray_query: vk::TRUE,
            float3_vertex_format: true,
            caps: RayTracingCaps {
                min_scratch_offset_alignment: 256,
                max_instance_count: (1 << 24) - 1,
                max_primitive_count: (1 << 29) - 1,
                max_geometry_count: (1 << 24) - 1,
            },
        }
    }

    #[test]
    fn ray_tracing_negotiation_names_each_refusal() {
        let probe = ray_probe();
        assert_eq!(RayTracingSupport::negotiate(probe), RayTracingSupport::Enabled(probe.caps));
        let refused = |s: RayTracingSupport| match s {
            RayTracingSupport::Refused(why) => why,
            other => panic!("{other:?}"),
        };
        let cases: [(RayTracingProbe, &str); 8] = [
            (RayTracingProbe { accel_ext: false, ..probe }, "VK_KHR_acceleration_structure"),
            (RayTracingProbe { ray_query_ext: false, ..probe }, "lacks VK_KHR_ray_query"),
            (RayTracingProbe { buffer_address: false, ..probe }, "bufferDeviceAddress"),
            (RayTracingProbe { acceleration_structure: vk::FALSE, ..probe }, "accelerationStructure feature"),
            (RayTracingProbe { ray_query: vk::FALSE, ..probe }, "rayQuery feature"),
            (RayTracingProbe { float3_vertex_format: false, ..probe }, "R32G32B32_SFLOAT"),
            (RayTracingProbe { caps: RayTracingCaps { max_instance_count: 0, ..probe.caps }, ..probe }, "limit is zero"),
            (
                RayTracingProbe { caps: RayTracingCaps { min_scratch_offset_alignment: 0, ..probe.caps }, ..probe },
                "power of two",
            ),
        ];
        for (case, needle) in cases {
            let why = refused(RayTracingSupport::negotiate(case));
            assert!(why.contains(needle), "{why:?} lacks {needle:?}");
        }
    }

    #[test]
    fn ray_tracing_env_override_and_accessors() {
        let enabled = RayTracingSupport::negotiate(ray_probe());
        assert_eq!(enabled.with_env_override(None), enabled);
        assert_eq!(enabled.with_env_override(Some("1")), enabled);
        assert_eq!(enabled.with_env_override(Some(" 0 ")), RayTracingSupport::Refused(RAY_TRACING_DISABLED_BY_ENV));
        // Never negotiated (default device features): refused by name, the non-RT path.
        let features = EnabledShaderFeatures::default();
        assert!(!features.ray_tracing_support().is_enabled());
        assert!(format!("{:#}", features.require_ray_tracing().unwrap_err()).contains("ray tracing is unavailable"));
        let features = EnabledShaderFeatures { ray_tracing: enabled, ..features };
        assert_eq!(features.require_ray_tracing().unwrap(), ray_probe().caps);
    }

    #[test]
    fn storage_image_indexing_and_fragment_stores_follow_independent_enabled_masks() {
        let mut enabled = EnabledShaderFeatures::default();
        for storage in [true, false] {
            for stores in [true, false] {
                let v12 = vk::PhysicalDeviceVulkan12Features::default()
                    .shader_sampled_image_array_non_uniform_indexing(!storage)
                    .shader_storage_buffer_array_non_uniform_indexing(!storage)
                    .shader_storage_image_array_non_uniform_indexing(storage);
                let core = vk::PhysicalDeviceFeatures::default().fragment_stores_and_atomics(stores);
                enabled = enabled.with_enabled_vulkan12(&v12).with_enabled_core_features(&core);
                assert_eq!(enabled.storage_image_array_non_uniform_indexing(), storage);
                assert_eq!(enabled.fragment_stores_and_atomics(), stores);
            }
        }
    }

    #[test]
    fn fragment_quad_control_requires_both_enabled_extensions_and_features() {
        for mask in 0..16 {
            let flag = |bit| if mask & (1 << bit) != 0 { vk::TRUE } else { vk::FALSE };
            let enabled = EnabledShaderFeatures::negotiate(
                flag(0) == vk::TRUE,
                flag(1),
                flag(2) == vk::TRUE,
                flag(3),
            );
            assert_eq!(enabled.maximal_reconvergence(), mask & 3 == 3);
            assert_eq!(enabled.fragment_quad_control(), mask == 15);
        }
    }

    #[test]
    fn uniform_texel_indexing_is_independent_of_sampled_images_and_storage_buffers() {
        for texel in [false, true] {
            for other in [false, true] {
                let v12 = vk::PhysicalDeviceVulkan12Features::default()
                    .shader_uniform_texel_buffer_array_non_uniform_indexing(texel)
                    .shader_storage_buffer_array_non_uniform_indexing(other)
                    .shader_sampled_image_array_non_uniform_indexing(other);
                let enabled = EnabledShaderFeatures::default().with_enabled_vulkan12(&v12);
                assert_eq!(enabled.uniform_texel_buffer_array_non_uniform_indexing(), texel);
                assert_eq!(enabled.storage_buffer_array_non_uniform_indexing(), other);
                assert_eq!(enabled.sampled_image_array_non_uniform_indexing(), other);
            }
        }
    }

    #[test]
    fn storage_buffer_and_sampled_image_non_uniform_indexing_are_independent() {
        for storage in [false, true] {
            for sampled in [false, true] {
                let v12 = vk::PhysicalDeviceVulkan12Features::default()
                    .shader_storage_buffer_array_non_uniform_indexing(storage)
                    .shader_sampled_image_array_non_uniform_indexing(sampled);
                let enabled = EnabledShaderFeatures::default().with_enabled_vulkan12(&v12);
                assert_eq!(enabled.storage_buffer_array_non_uniform_indexing(), storage);
                assert_eq!(enabled.sampled_image_array_non_uniform_indexing(), sampled);
            }
        }
    }

    #[test]
    fn clip_distance_negotiation_and_admission_follow_core_support() {
        for supported in [false, true] {
            let available = vk::PhysicalDeviceFeatures::default().shader_clip_distance(supported);
            let core = negotiate_core_features(&available);
            assert_eq!(core.shader_clip_distance == vk::TRUE, supported);
            let enabled = EnabledShaderFeatures::default().with_enabled_core_features(&core);
            assert_eq!(enabled.shader_clip_distance(), supported);
            assert_eq!(enabled.check_clip_distance().is_ok(), supported);
            if !supported {
                let error = enabled.check_clip_distance().unwrap_err().to_string();
                assert!(error.contains("ClipDistance capability (32)"));
                assert!(error.contains("enabled shaderClipDistance"));
            }
            // Enabling ClipDistance must not accidentally request CullDistance.
            assert_eq!(core.shader_cull_distance, vk::FALSE);
        }
    }

    #[test]
    fn clip_distance_admission_uses_final_mask_not_reported_support() {
        let available = vk::PhysicalDeviceFeatures::default().shader_clip_distance(true);
        let mut core = negotiate_core_features(&available);
        assert_eq!(core.shader_clip_distance, vk::TRUE);
        // Model DeviceExtras disabling a supported feature before vkCreateDevice.
        core.shader_clip_distance = vk::FALSE;
        let disabled = EnabledShaderFeatures::default().with_enabled_core_features(&core);
        assert!(!disabled.shader_clip_distance());
        assert!(disabled.check_clip_distance().is_err());
        // Replacing an old snapshot with a new device mask must not latch `true`.
        let old = disabled.with_enabled_core_features(&negotiate_core_features(&available));
        assert!(old.check_clip_distance().is_ok());
        assert!(old.with_enabled_core_features(&core).check_clip_distance().is_err());
        assert!(EnabledShaderFeatures::default().check_clip_distance().is_err());
    }

    #[test]
    fn image_gather_extended_negotiation_and_admission_follow_core_support() {
        for supported in [false, true] {
            let available = vk::PhysicalDeviceFeatures::default().shader_image_gather_extended(supported);
            let mut core = negotiate_core_features(&available);
            assert_eq!(core.shader_image_gather_extended == vk::TRUE, supported);
            let enabled = EnabledShaderFeatures::default().with_enabled_core_features(&core);
            assert_eq!(enabled.shader_image_gather_extended(), supported);
            assert_eq!(enabled.check_image_gather_extended().is_ok(), supported);
            // The admission follows the final create mask, not reported support.
            core.shader_image_gather_extended = vk::FALSE;
            let disabled = enabled.with_enabled_core_features(&core);
            let error = disabled.check_image_gather_extended().unwrap_err().to_string();
            assert!(error.contains("ImageGatherExtended capability (25)"));
            assert!(error.contains("shaderImageGatherExtended"));
        }
        assert!(EnabledShaderFeatures::default().check_image_gather_extended().is_err());
    }

    #[test]
    fn clip_distance_absence_preserves_unrelated_feature_negotiation() {
        let available = vk::PhysicalDeviceFeatures::default()
            .depth_clamp(true)
            .depth_bias_clamp(true)
            .sampler_anisotropy(true)
            .shader_storage_image_read_without_format(true);
        let core = negotiate_core_features(&available);
        assert_eq!(core.shader_clip_distance, vk::FALSE);
        assert_eq!(core.depth_clamp, vk::TRUE);
        assert_eq!(core.depth_bias_clamp, vk::TRUE);
        let depth_only = negotiate_core_features(&available.depth_bias_clamp(false));
        assert_eq!(depth_only.depth_clamp, vk::TRUE);
        assert_eq!(depth_only.depth_bias_clamp, vk::FALSE);
        assert_eq!(core.sampler_anisotropy, vk::TRUE);
        assert_eq!(core.shader_storage_image_read_without_format, vk::TRUE);
        // An optional missing ClipDistance feature must not reject device creation
        // or alter admission of unrelated quad/reconvergence shader stages.
        let enabled = EnabledShaderFeatures::negotiate(true, vk::TRUE, true, vk::TRUE)
            .with_enabled_core_features(&core);
        assert!(enabled.fragment_quad_control());
        assert!(enabled.maximal_reconvergence());
        assert!(!enabled.shader_clip_distance());
    }

    #[test]
    fn rounds_both_banks_and_rejects_overflow_or_overcommit() {
        let page = TITLE_PAGE_BYTES;
        assert_eq!(
            startup_ranges(1, page + 1, 3 * page).unwrap(),
            [0..page, page..3 * page]
        );
        assert!(startup_ranges(1, page + 1, 3 * page - 1).is_err());
        assert!(startup_ranges(u64::MAX, 1, u64::MAX).is_err());
        assert!(startup_ranges(u64::MAX - (page - 1), page, u64::MAX).is_err());
    }

    /// Spec minimum `VkPhysicalDeviceMeshShaderPropertiesEXT` values (limits.md, mesh table).
    fn spec_minimum_mesh() -> MeshShaderCaps {
        MeshShaderCaps {
            max_work_group_count: [65535; 3],
            max_work_group_total_count: 1 << 22,
            max_work_group_invocations: 128,
            max_work_group_size_x: 128,
            max_output_vertices: 256,
            max_output_primitives: 256,
            max_output_memory_size: 32768,
            max_output_components: 128,
            max_shared_memory_size: 28672,
            per_vertex_granularity: 1,
            per_primitive_granularity: 1,
        }
    }

    #[test]
    fn mesh_shader_negotiation_names_each_refusal() {
        let caps = spec_minimum_mesh();
        assert_eq!(MeshShaderSupport::negotiate(true, vk::TRUE, caps), MeshShaderSupport::Enabled(caps));
        let refused = |s: MeshShaderSupport| match s {
            MeshShaderSupport::Refused(why) => why,
            other => panic!("{other:?}"),
        };
        assert!(refused(MeshShaderSupport::negotiate(false, vk::TRUE, caps)).contains("lacks VK_EXT_mesh_shader"));
        assert!(refused(MeshShaderSupport::negotiate(true, vk::FALSE, caps)).contains("meshShader feature"));
        let low = MeshShaderCaps { max_work_group_invocations: 64, ..caps };
        assert!(refused(MeshShaderSupport::negotiate(true, vk::TRUE, low)).contains("maxMeshWorkGroupInvocations"));
        let low = MeshShaderCaps { max_output_primitives: 127, ..caps };
        assert!(refused(MeshShaderSupport::negotiate(true, vk::TRUE, low)).contains("maxMeshOutputPrimitives"));
        let low = MeshShaderCaps { max_output_memory_size: 16384, ..caps };
        assert!(refused(MeshShaderSupport::negotiate(true, vk::TRUE, low)).contains("maxMeshOutputMemorySize"));
        // 128 x 16 x 11 + 128 x 16 = 24576 bytes fits the 32768 minimum; 32-granularity changes nothing at 128.
        assert_eq!(caps.output_bytes(MESH_MAX_PARAMS), 24576);
        assert_eq!(MeshShaderCaps { per_vertex_granularity: 96, ..caps }.output_bytes(0), 192 * 16 + 128 * 16);
        assert_eq!(caps.param_budget(), 14);
        for limits in [caps, MeshShaderCaps { per_vertex_granularity: 96, ..caps },
            MeshShaderCaps { max_output_components: 31, ..caps }] {
            let budget = limits.param_budget();
            assert!(limits.check_stage(budget, 0).is_ok());
            assert!(limits.check_stage(budget + 1, 0).is_err());
        }
        assert!(caps.check_stage(4, 148 * 4).is_ok());
        assert!(caps.check_stage(40, 0).is_err(), "output components");
        let features = EnabledShaderFeatures::default();
        assert!(format!("{:#}", features.mesh_shader().unwrap_err()).contains("VK_EXT_mesh_shader"));
    }
}

// ash 0.38 exposes the NV name for the shared KHR/NV feature layout and sType.
fn derivative_extension(supports: impl Fn(&'static CStr) -> bool) -> Option<&'static CStr> {
    [c"VK_KHR_compute_shader_derivatives", vk::NV_COMPUTE_SHADER_DERIVATIVES_NAME]
        .into_iter()
        .find(|&name| supports(name))
}

fn linear_derivative_request(
    candidate: Option<&'static CStr>,
    supported: vk::Bool32,
) -> Option<(&'static CStr, vk::PhysicalDeviceComputeShaderDerivativesFeaturesNV<'static>)> {
    let name = candidate?;
    (supported == vk::TRUE).then(|| {
        (name, vk::PhysicalDeviceComputeShaderDerivativesFeaturesNV::default()
            .compute_derivative_group_linear(true))
    })
}

// The water patch array reserves T32 as a zero entry. Request just the feature
// for explicit null descriptors without carrying over the driver's query mask.
fn null_descriptor_request(
    advertised: bool,
    supported: vk::Bool32,
) -> Option<vk::PhysicalDeviceRobustness2FeaturesEXT<'static>> {
    (advertised && supported == vk::TRUE)
        .then(|| vk::PhysicalDeviceRobustness2FeaturesEXT::default().null_descriptor(true))
}

/// Opportunistically enable core shader features reported by the physical device.
/// ClipDistance is not a device-wide requirement: only stages declaring that
/// capability need it (Vulkan features-shaderClipDistance).
fn negotiate_core_features(available: &vk::PhysicalDeviceFeatures) -> vk::PhysicalDeviceFeatures {
    vk::PhysicalDeviceFeatures::default()
        .draw_indirect_first_instance(available.draw_indirect_first_instance == vk::TRUE)
        .independent_blend(available.independent_blend == vk::TRUE)
        .depth_clamp(available.depth_clamp != 0)
        .depth_bias_clamp(available.depth_bias_clamp == vk::TRUE)
        .shader_clip_distance(available.shader_clip_distance == vk::TRUE)
        .shader_resource_min_lod(available.shader_resource_min_lod == vk::TRUE)
        // Optional: only stages declaring ImageGatherExtended (25) need it (features-shaderImageGatherExtended).
        .shader_image_gather_extended(available.shader_image_gather_extended == vk::TRUE)
        .image_cube_array(available.image_cube_array != 0)
        .texture_compression_bc(available.texture_compression_bc != 0)
        .shader_storage_image_extended_formats(
            available.shader_storage_image_extended_formats == vk::TRUE,
        )
        .fragment_stores_and_atomics(available.fragment_stores_and_atomics == vk::TRUE)
        .shader_storage_image_read_without_format(
            available.shader_storage_image_read_without_format == vk::TRUE,
        )
        .shader_storage_image_write_without_format(
            available.shader_storage_image_write_without_format == vk::TRUE,
        )
        .sampler_anisotropy(available.sampler_anisotropy == vk::TRUE)
        .sample_rate_shading(available.sample_rate_shading == vk::TRUE)
        // r51-s7: terrain indirection stages index an R16_UINT storage-image array by mip.
        .shader_storage_image_array_dynamic_indexing(
            available.shader_storage_image_array_dynamic_indexing == vk::TRUE,
        )
}

unsafe fn try_open_pool<P, F: PresentTimingFeature>(
    owner: &RendererInstance,
    physical: vk::PhysicalDevice,
    capacity: u64,
    probe: &impl Fn(&Instance, vk::PhysicalDevice, u32) -> Result<DeviceExtras<P>>,
    install: &impl Fn(&Device) -> Result<()>,
) -> Result<(
    Device,
    u32,
    vk::DeviceMemory,
    vk::Semaphore,
    vk::PhysicalDeviceFeatures,
    EnabledShaderFeatures,
    f32,
    std::result::Result<(), &'static str>,
    bool,
    P,
)> {
    unsafe {
        let instance = &owner.instance;
        let mut maintenance = vk::PhysicalDeviceMaintenance3Properties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance);
        instance.get_physical_device_properties2(physical, &mut properties);
        let properties = properties.properties;
        let name = CStr::from_ptr(properties.device_name.as_ptr()).to_string_lossy();
        ensure!(
            properties.api_version >= vk::API_VERSION_1_3,
            "{name} lacks Vulkan 1.3"
        );
        ensure!(
            capacity <= maintenance.max_memory_allocation_size,
            "{name} allocation limit is below the requested pool size"
        );
        let win32_surface = khr::win32_surface::Instance::new(&owner.entry, instance);
        let family = instance
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .enumerate()
            .find(|&(index, q)| {
                q.queue_count != 0
                    && q.queue_flags
                        .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                    && win32_surface
                        .get_physical_device_win32_presentation_support(physical, index as u32)
            })
            .map(|(index, _)| index as u32)
            .with_context(|| {
                format!("{name} has no graphics, compute, and Windows presentation queue")
            })?;
        let memory = instance.get_physical_device_memory_properties(physical);
        let (index, _) = memory.memory_types[..memory.memory_type_count as usize]
            .iter()
            .enumerate()
            .filter(|(_, ty)| {
                ty.property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                    && !ty.property_flags.intersects(
                        vk::MemoryPropertyFlags::PROTECTED
                            | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
                    )
                    && memory.memory_heaps[ty.heap_index as usize].size >= capacity
            })
            .min_by_key(|(_, ty)| {
                ty.property_flags
                    .contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
            })
            .with_context(|| format!("{name} has no device-local memory type for the pool"))?;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let extensions = instance.enumerate_device_extension_properties(physical)?;
        let supports = |name| {
            extensions
                .iter()
                .any(|e| e.extension_name_as_c_str() == Ok(name))
        };
        // Ray tracing = acceleration structures + ray query in compute (docs/engine/vulkan-rt/design.md
        // D1/D2). VK_KHR_ray_tracing_pipeline is not enabled: no title-path consumer has hit/miss stages.
        // VK_KHR_deferred_host_operations is enabled only as a dependency of VK_KHR_acceleration_structure.
        let accel_extensions = [
            khr::acceleration_structure::NAME,
            khr::deferred_host_operations::NAME,
        ];
        let accel_candidate = accel_extensions.iter().copied().all(supports);
        let ray_query_candidate = accel_candidate && supports(khr::ray_query::NAME);
        let timing_extensions = [
            c"VK_EXT_present_timing",
            c"VK_KHR_present_id2",
            khr::calibrated_timestamps::NAME,
        ];
        let mut relative_present_timing = if !owner.surface_capabilities2 {
            Err("Vulkan instance lacks VK_KHR_get_surface_capabilities2")
        } else if !extensions.iter().any(|extension| {
            extension.extension_name_as_c_str() == Ok(timing_extensions[0])
                && extension.spec_version >= 3
        }) {
            Err("Vulkan device lacks VK_EXT_present_timing revision 3")
        } else if !timing_extensions[1..].iter().copied().all(supports) {
            Err("VK_EXT_present_timing needs VK_KHR_present_id2 and VK_KHR_calibrated_timestamps")
        } else {
            Ok(())
        };
        // The 1.3 baseline satisfies the core version and Vulkan-memory-model
        // extension dependency; only the two shader extension names are needed.
        let reconvergence_candidate = supports(khr::shader_maximal_reconvergence::NAME);
        let quad_candidate = reconvergence_candidate && supports(khr::shader_quad_control::NAME);
        let mut reconvergence = vk::PhysicalDeviceShaderMaximalReconvergenceFeaturesKHR::default();
        let mut quad = vk::PhysicalDeviceShaderQuadControlFeaturesKHR::default();
        let interlock_ext = c"VK_EXT_fragment_shader_interlock";
        let gather_ext = c"VK_AMD_texture_gather_bias_lod";
        let interlock_candidate = supports(interlock_ext);
        let mesh_candidate = supports(ext::mesh_shader::NAME);
        let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
        let mesh_caps = if mesh_candidate {
            let mut props = vk::PhysicalDeviceMeshShaderPropertiesEXT::default();
            let mut all = vk::PhysicalDeviceProperties2::default().push_next(&mut props);
            instance.get_physical_device_properties2(physical, &mut all);
            MeshShaderCaps {
                max_work_group_count: props.max_mesh_work_group_count,
                max_work_group_total_count: props.max_mesh_work_group_total_count,
                max_work_group_invocations: props.max_mesh_work_group_invocations,
                max_work_group_size_x: props.max_mesh_work_group_size[0],
                max_output_vertices: props.max_mesh_output_vertices,
                max_output_primitives: props.max_mesh_output_primitives,
                max_output_memory_size: props.max_mesh_output_memory_size,
                max_output_components: props.max_mesh_output_components,
                max_shared_memory_size: props.max_mesh_shared_memory_size,
                per_vertex_granularity: props.mesh_output_per_vertex_granularity,
                per_primitive_granularity: props.mesh_output_per_primitive_granularity,
            }
        } else {
            MeshShaderCaps::default()
        };
        let mut interlock = vk::PhysicalDeviceFragmentShaderInterlockFeaturesEXT::default();
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut acceleration = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
        let mut ray_query = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
        let mut timing = F::default();
        let maintenance_candidate = owner.surface_maintenance1 && supports(ext::swapchain_maintenance1::NAME);
        let mut maintenance1 = vk::PhysicalDeviceSwapchainMaintenance1FeaturesEXT::default();
        let robustness2_candidate = supports(ext::robustness2::NAME);
        let derivative_candidate = derivative_extension(supports);
        let mut derivatives = vk::PhysicalDeviceComputeShaderDerivativesFeaturesNV::default();
        let mut robustness2 = vk::PhysicalDeviceRobustness2FeaturesEXT::default();
        let mut features = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut v12)
            .push_next(&mut v13);
        if robustness2_candidate {
            features = features.push_next(&mut robustness2);
        }
        if derivative_candidate.is_some() {
            features = features.push_next(&mut derivatives);
        }
        if accel_candidate {
            features = features.push_next(&mut acceleration);
        }
        if ray_query_candidate {
            features = features.push_next(&mut ray_query);
        }
        if relative_present_timing.is_ok() {
            features = features.push_next(&mut timing);
        }
        if maintenance_candidate {
            features = features.push_next(&mut maintenance1);
        }
        if reconvergence_candidate {
            features = features.push_next(&mut reconvergence);
        }
        if quad_candidate {
            features = features.push_next(&mut quad);
        }
        if interlock_candidate {
            features = features.push_next(&mut interlock);
        }
        if mesh_candidate {
            features = features.push_next(&mut mesh);
        }
        instance.get_physical_device_features2(physical, &mut features);
        let mut core_features = negotiate_core_features(&features.features);
        if relative_present_timing.is_ok() && timing.relative_time() == vk::FALSE {
            relative_present_timing = Err("Vulkan device does not support presentAtRelativeTime");
        }
        ensure!(
            v12.timeline_semaphore != 0 && v13.synchronization2 != 0,
            "{name} lacks timeline semaphores or synchronization2"
        );
        ensure!(v13.dynamic_rendering != 0, "{name} lacks dynamic rendering");
        let buffer_address = v12.buffer_device_address != 0;
        let ray_tracing = RayTracingSupport::negotiate(RayTracingProbe {
            accel_ext: accel_candidate,
            ray_query_ext: ray_query_candidate,
            buffer_address,
            acceleration_structure: acceleration.acceleration_structure,
            ray_query: ray_query.ray_query,
            float3_vertex_format: instance
                .get_physical_device_format_properties(physical, vk::Format::R32G32B32_SFLOAT)
                .buffer_features
                .contains(vk::FormatFeatureFlags::ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR),
            caps: if accel_candidate { RayTracingCaps::query(instance, physical) } else { RayTracingCaps::default() },
        }); // Native capability only: selected RT/GI work cannot be waived by an env toggle.
        let ray_enabled = ray_tracing.is_enabled();
        let mut enabled_shader_features = EnabledShaderFeatures::negotiate(
            reconvergence_candidate,
            reconvergence.shader_maximal_reconvergence,
            quad_candidate,
            quad.shader_quad_control,
        );
        enabled_shader_features.fragment_pixel_interlock = interlock_candidate
            && interlock.fragment_shader_pixel_interlock == vk::TRUE
            && core_features.fragment_stores_and_atomics == vk::TRUE;
        enabled_shader_features.explicit_gather_lod = supports(gather_ext);
        enabled_shader_features.conservative_rasterization = supports(ext::conservative_rasterization::NAME);
        // Meshlet geometry (fast-launch NGG stages as MeshEXT): only `meshShader` is enabled; task shaders,
        // multiview and primitive shading rate are not used. Absent support is a named refusal, not a failure.
        enabled_shader_features.mesh_shader = MeshShaderSupport::negotiate(mesh_candidate, mesh.mesh_shader, mesh_caps);
        enabled_shader_features.ray_tracing = ray_tracing;
        let mesh_enabled = matches!(enabled_shader_features.mesh_shader, MeshShaderSupport::Enabled(_));
        let mut enable_mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default().mesh_shader(true);
        let mut enabled12 = vk::PhysicalDeviceVulkan12Features::default()
            .vulkan_memory_model(
                enabled_shader_features.fragment_quad_control() && v12.vulkan_memory_model == vk::TRUE,
            )
            // Lowered atomics use Device scope; with vulkanMemoryModel enabled that needs this
            // feature too (VUID-RuntimeSpirv-vulkanMemoryModel-06265).
            .vulkan_memory_model_device_scope(
                enabled_shader_features.fragment_quad_control()
                    && v12.vulkan_memory_model == vk::TRUE
                    && v12.vulkan_memory_model_device_scope == vk::TRUE,
            )
            .timeline_semaphore(true)
            // GPU timestamps of the opt-in breadcrumbs reset their ring from the host.
            .host_query_reset(crate::vk_diag::env_requested() && v12.host_query_reset == vk::TRUE)
            .buffer_device_address(buffer_address)
            .runtime_descriptor_array(v12.runtime_descriptor_array == vk::TRUE)
            .shader_sampled_image_array_non_uniform_indexing(
                v12.shader_sampled_image_array_non_uniform_indexing == vk::TRUE,
            )
            // The primary mesh-list shader indexes a runtime uniform texel array.
            .shader_uniform_texel_buffer_array_non_uniform_indexing(
                v12.shader_uniform_texel_buffer_array_non_uniform_indexing == vk::TRUE,
            )
            // InstanceCulling declares StorageBufferArrayNonUniformIndexing (5308).
            .shader_storage_buffer_array_non_uniform_indexing(
                v12.shader_storage_buffer_array_non_uniform_indexing == vk::TRUE,
            )
            .sampler_filter_minmax(v12.sampler_filter_minmax == vk::TRUE)
            .sampler_mirror_clamp_to_edge(v12.sampler_mirror_clamp_to_edge == vk::TRUE)
            .shader_storage_image_array_non_uniform_indexing(
                v12.shader_storage_image_array_non_uniform_indexing != 0,
            )
            // r405: the bindless heap set (sv_prim::startup_bindless_heap) checks these at init.
            .descriptor_binding_partially_bound(v12.descriptor_binding_partially_bound == vk::TRUE)
            .descriptor_binding_update_unused_while_pending(
                v12.descriptor_binding_update_unused_while_pending == vk::TRUE,
            )
            .descriptor_binding_sampled_image_update_after_bind(
                v12.descriptor_binding_sampled_image_update_after_bind == vk::TRUE,
            );
        let mut enabled13 = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .dynamic_rendering(true)
            .subgroup_size_control(v13.subgroup_size_control == vk::TRUE)
            .compute_full_subgroups(
                v13.subgroup_size_control == vk::TRUE && v13.compute_full_subgroups == vk::TRUE,
            );
        let mut device_extensions = vec![khr::swapchain::NAME.as_ptr()];
        let mut enable_derivatives =
            linear_derivative_request(derivative_candidate, derivatives.compute_derivative_group_linear);
        if let Some((name, _)) = &enable_derivatives {
            device_extensions.push(name.as_ptr());
        }
        let mut enable_robustness2 =
            null_descriptor_request(robustness2_candidate, robustness2.null_descriptor);
        if enable_robustness2.is_some() {
            device_extensions.push(ext::robustness2::NAME.as_ptr());
        }
        if mesh_enabled {
            // Requires VK_KHR_spirv_1_4 (core since Vulkan 1.2; the pool requires 1.3).
            device_extensions.push(ext::mesh_shader::NAME.as_ptr());
        }
        if enabled_shader_features.fragment_pixel_interlock {
            device_extensions.push(interlock_ext.as_ptr());
        }
        if enabled_shader_features.conservative_rasterization {
            device_extensions.push(ext::conservative_rasterization::NAME.as_ptr());
        }
        if enabled_shader_features.explicit_gather_lod {
            device_extensions.push(gather_ext.as_ptr());
        }
        let mut enabled_interlock = vk::PhysicalDeviceFragmentShaderInterlockFeaturesEXT::default()
            .fragment_shader_pixel_interlock(true);
        if enabled_shader_features.maximal_reconvergence() {
            device_extensions.push(khr::shader_maximal_reconvergence::NAME.as_ptr());
        }
        if enabled_shader_features.fragment_quad_control() {
            device_extensions.push(khr::shader_quad_control::NAME.as_ptr());
        }
        let mut enable_reconvergence =
            vk::PhysicalDeviceShaderMaximalReconvergenceFeaturesKHR::default()
                .shader_maximal_reconvergence(true);
        let mut enable_quad = vk::PhysicalDeviceShaderQuadControlFeaturesKHR::default()
            .shader_quad_control(true);
        let swapchain_maintenance1 = maintenance_candidate && maintenance1.swapchain_maintenance1 == vk::TRUE;
        if swapchain_maintenance1 {
            device_extensions.push(ext::swapchain_maintenance1::NAME.as_ptr());
        }
        let mut enable_maintenance1 = vk::PhysicalDeviceSwapchainMaintenance1FeaturesEXT::default()
            .swapchain_maintenance1(true);
        let mut extras = probe(instance, physical, family)?;
        device_extensions.extend(extras.extensions.iter().map(|name| name.as_ptr()));
        // maintenance5 (VkBufferUsageFlags2CreateInfoKHR on texel views, VUID-VkBufferViewCreateInfo-format-08779):
        // enabled whenever the device supports it, not only for the GDeflate decode backend. The device is created
        // as 1.3, so the extension is requested unless a consumer already listed it.
        if extras.maintenance5.is_none() && supports(khr::maintenance5::NAME) {
            let mut probe5 = vk::PhysicalDeviceMaintenance5FeaturesKHR::default();
            let mut query = vk::PhysicalDeviceFeatures2::default().push_next(&mut probe5);
            instance.get_physical_device_features2(physical, &mut query);
            if probe5.maintenance5 == vk::TRUE {
                extras.maintenance5 = Some(vk::PhysicalDeviceMaintenance5FeaturesKHR::default().maintenance5(true));
            }
        }
        let maintenance5_enabled = extras.maintenance5.is_some();
        if maintenance5_enabled {
            let name = khr::maintenance5::NAME.as_ptr();
            if !device_extensions.iter().any(|&e| CStr::from_ptr(e) == khr::maintenance5::NAME) {
                device_extensions.push(name);
            }
        }
        // Opt-in GPU breadcrumbs (SKYLINEVICE_GPU_BREADCRUMBS=1): nothing is requested when unset.
        let mut diagnostics = crate::vk_diag::DiagnosticFeatures::default();
        let mut enable_fault = vk::PhysicalDeviceFaultFeaturesEXT::default().device_fault(true);
        if crate::vk_diag::env_requested() {
            if supports(crate::vk_diag::CHECKPOINTS_NAME)
                && !device_extensions.iter().any(|&e| CStr::from_ptr(e) == crate::vk_diag::CHECKPOINTS_NAME)
            {
                device_extensions.push(crate::vk_diag::CHECKPOINTS_NAME.as_ptr());
                diagnostics.checkpoints = true;
            }
            if supports(crate::vk_diag::DEVICE_FAULT_NAME) {
                let mut probe_fault = vk::PhysicalDeviceFaultFeaturesEXT::default();
                let mut query = vk::PhysicalDeviceFeatures2::default().push_next(&mut probe_fault);
                instance.get_physical_device_features2(physical, &mut query);
                if probe_fault.device_fault == vk::TRUE
                    && !device_extensions.iter().any(|&e| CStr::from_ptr(e) == crate::vk_diag::DEVICE_FAULT_NAME)
                {
                    device_extensions.push(crate::vk_diag::DEVICE_FAULT_NAME.as_ptr());
                    diagnostics.device_fault = true;
                }
            }
        }
        (extras.apply_core_features)(&extras.plan, &mut core_features, &mut enabled12);
        let mut enabled_shader_features = enabled_shader_features
            .with_enabled_core_features(&core_features)
            .with_enabled_vulkan12(&enabled12)
            .with_enabled_vulkan13(&enabled13);
        if ray_enabled {
            device_extensions.extend(accel_extensions.iter().map(|name| name.as_ptr()));
            device_extensions.push(khr::ray_query::NAME.as_ptr());
        }
        if relative_present_timing.is_ok() {
            device_extensions.extend(timing_extensions.iter().map(|name| name.as_ptr()));
        }
        let mut enable_timing = F::default();
        enable_timing.enable_relative_time();
        let mut enable_acceleration = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut enable_ray_query = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&device_extensions)
            .enabled_features(&core_features)
            .push_next(&mut enabled12)
            .push_next(&mut enabled13);
        if let Some(features) = enable_robustness2.as_mut() {
            device_info = device_info.push_next(features);
        }
        if let Some((_, features)) = enable_derivatives.as_mut() {
            device_info = device_info.push_next(features);
        }
        if enabled_shader_features.maximal_reconvergence() {
            device_info = device_info.push_next(&mut enable_reconvergence);
        }
        if enabled_shader_features.fragment_quad_control() {
            device_info = device_info.push_next(&mut enable_quad);
        }
        if enabled_shader_features.fragment_pixel_interlock {
            device_info = device_info.push_next(&mut enabled_interlock);
        }
        if mesh_enabled {
            device_info = device_info.push_next(&mut enable_mesh);
        }
        if let Some(features) = extras.decompression.as_mut() {
            device_info = device_info.push_next(features);
        }
        if let Some(features) = extras.maintenance5.as_mut() {
            device_info = device_info.push_next(features);
        }
        if ray_enabled {
            device_info = device_info
                .push_next(&mut enable_acceleration)
                .push_next(&mut enable_ray_query);
        }
        if relative_present_timing.is_ok() {
            device_info = device_info.push_next(&mut enable_timing);
        }
        if swapchain_maintenance1 {
            device_info = device_info.push_next(&mut enable_maintenance1);
        }
        if diagnostics.device_fault {
            device_info = device_info.push_next(&mut enable_fault);
        }
        let device = instance
            .create_device(physical, &device_info, None)
            .with_context(|| format!("create Vulkan device on {name}"))?;
        crate::vk_diag::install(
            instance,
            &device,
            device.get_device_queue(family, 0),
            diagnostics,
            crate::vk_diag::env_requested() && v12.host_query_reset == vk::TRUE,
            instance.get_physical_device_properties(physical).limits.timestamp_period,
        );
        enabled_shader_features.null_descriptor = enable_robustness2.is_some();
        enabled_shader_features.compute_derivative_group_linear = enable_derivatives.is_some();
        enabled_shader_features.maintenance5 = maintenance5_enabled;
        *TEXEL_VIEW_ENV.lock().unwrap_or_else(|e| e.into_inner()) = Some((instance.clone(), physical, maintenance5_enabled));
        // Device API version is 1.3 (checked above): the sub-allocator may query
        // VkMemoryDedicatedRequirements and uses this device's nonCoherentAtomSize.
        crate::vk_memory::register_device(&device, &properties.limits, vk::API_VERSION_1_3);
        let mut address_flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let mut info = vk::MemoryAllocateInfo::default()
            .allocation_size(capacity)
            .memory_type_index(index as u32);
        if buffer_address {
            info = info.push_next(&mut address_flags);
        }
        match device.allocate_memory(&info, None) {
            Ok(memory) => {
                let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
                    .semaphore_type(vk::SemaphoreType::TIMELINE);
                let timeline = match device.create_semaphore(
                    &vk::SemaphoreCreateInfo::default().push_next(&mut timeline_info),
                    None,
                ) {
                    Ok(timeline) => timeline,
                    Err(error) => {
                        device.free_memory(memory, None);
                        crate::vk_memory::retire_device(&device);
                        device.destroy_device(None);
                        return Err(error).context("create renderer timeline");
                    }
                };
                if let Err(error) = install(&device) {
                    device.destroy_semaphore(timeline, None);
                    device.free_memory(memory, None);
                    crate::vk_memory::retire_device(&device);
                    device.destroy_device(None);
                    return Err(error).context("install engine completion timelines");
                }
                eprintln!(
                    "SkylineVice Vulkan renderer pool: {capacity} bytes on {name}, type {index}"
                );
                eprintln!(
                    "SkylineVice Vulkan queue features: timeline, synchronization2, dynamic rendering, buffer device address {buffer_address}, sampler anisotropy {} (limit {}x)",
                    core_features.sampler_anisotropy == vk::TRUE,
                    properties.limits.max_sampler_anisotropy,
                );
                eprintln!(
                    "SkylineVice Vulkan shader features: fragment quad control {}, maximal reconvergence {}, fragment stores and atomics {}, formatless storage read/write {}/{}, shaderClipDistance {}, shaderImageGatherExtended {}, shaderStorageBufferArrayNonUniformIndexing {}, shaderUniformTexelBufferArrayNonUniformIndexing {}, maintenance5 {}",
                    enabled_shader_features.fragment_quad_control(),
                    enabled_shader_features.maximal_reconvergence(),
                    core_features.fragment_stores_and_atomics == vk::TRUE,
                    core_features.shader_storage_image_read_without_format == vk::TRUE,
                    core_features.shader_storage_image_write_without_format == vk::TRUE,
                    enabled_shader_features.shader_clip_distance(),
                    enabled_shader_features.shader_image_gather_extended(),
                    enabled_shader_features.storage_buffer_array_non_uniform_indexing(),
                    enabled_shader_features.uniform_texel_buffer_array_non_uniform_indexing(),
                    enabled_shader_features.maintenance5(),
                );
                if crate::vk_diag::env_requested() {
                    eprintln!(
                        "SkylineVice Vulkan diagnostic features: device_diagnostic_checkpoints {}, deviceFault {}",
                        diagnostics.checkpoints, diagnostics.device_fault,
                    );
                }
                match enabled_shader_features.ray_tracing {
                    RayTracingSupport::Enabled(caps) => eprintln!(
                        "SkylineVice Vulkan ray tracing: enabled (accelerationStructure + rayQuery; maxInstanceCount {}, maxPrimitiveCount {}, maxGeometryCount {}, scratch alignment {})",
                        caps.max_instance_count, caps.max_primitive_count, caps.max_geometry_count,
                        caps.min_scratch_offset_alignment,
                    ),
                    RayTracingSupport::Refused(why) => eprintln!(
                        "SkylineVice Vulkan ray tracing: unavailable ({why}); selected RT work requires a supported native owner (no software traversal)"
                    ),
                }
                match enabled_shader_features.mesh_shader {
                    MeshShaderSupport::Enabled(caps) => eprintln!(
                        "SkylineVice Vulkan mesh shader: enabled (meshShader; maxMeshWorkGroupInvocations {}, output vertices/primitives {}/{}, output memory {} B, group count x {})",
                        caps.max_work_group_invocations, caps.max_output_vertices, caps.max_output_primitives,
                        caps.max_output_memory_size, caps.max_work_group_count[0],
                    ),
                    MeshShaderSupport::Refused(why) => eprintln!(
                        "SkylineVice Vulkan mesh shader: refused ({why}); meshlet geometry draws are refused by this reason (no emulation)"
                    ),
                }
                Ok((
                    device,
                    family,
                    memory,
                    timeline,
                    core_features,
                    enabled_shader_features,
                    properties.limits.max_sampler_anisotropy,
                    relative_present_timing,
                    swapchain_maintenance1,
                    extras.plan,
                ))
            }
            Err(error) => {
                crate::vk_memory::retire_device(&device);
                device.destroy_device(None);
                Err(error)
                    .with_context(|| format!("{name} could not allocate renderer pool memory"))
            }
        }
    }
}
