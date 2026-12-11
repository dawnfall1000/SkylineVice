//! Parent-only offscreen execution of the actual selected CS282 through the
//! production prepared descriptor/lease backend. No fixture shader is used.
use super::*;
use crate::startup_deferred_tiled_vk::{TiledPass, lower_pass};
use crate::startup_effect_db::{MountedMember, decode_mode_one};
use crate::startup_effect_readiness::{EffectReadiness, StageId};
use ash::{Device, Entry, Instance};
use std::{
    ffi::{CStr, c_void},
    io::{Read, Seek, SeekFrom},
    sync::Mutex,
};

struct VkFixture {
    _entry: Entry,
    instance: Instance,
    device: Device,
    queue: vk::Queue,
    physical: vk::PhysicalDevice,
    pool: vk::CommandPool,
    command: vk::CommandBuffer,
    debug: ash::ext::debug_utils::Instance,
    messenger: vk::DebugUtilsMessengerEXT,
    messages: Box<Mutex<Vec<(bool, String)>>>,
}
unsafe extern "system" fn validation(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _ty: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    user: *mut c_void,
) -> vk::Bool32 {
    if !data.is_null() && !user.is_null() {
        let msg = unsafe { (*data).p_message };
        if !msg.is_null() {
            let text = unsafe { CStr::from_ptr(msg) }
                .to_string_lossy()
                .into_owned();
            let messages = unsafe { &*(user as *const Mutex<Vec<(bool, String)>>) };
            messages.lock().unwrap_or_else(|e| e.into_inner()).push((
                severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR),
                text,
            ));
        }
    }
    vk::FALSE
}
impl VkFixture {
    unsafe fn create() -> Result<Self> {
        let entry = unsafe { Entry::load() }?;
        let layer = c"VK_LAYER_KHRONOS_validation";
        ensure!(
            unsafe { entry.enumerate_instance_layer_properties() }?
                .iter()
                .any(|p| unsafe { CStr::from_ptr(p.layer_name.as_ptr()) } == layer),
            "required Khronos validation layer unavailable"
        );
        let mut messages = Box::new(Mutex::new(Vec::<(bool, String)>::new()));
        let user = (&mut *messages as *mut Mutex<Vec<(bool, String)>>).cast();
        let mut callback = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                    | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(validation))
            .user_data(user);
        let extensions = [
            ash::ext::debug_utils::NAME.as_ptr(),
            c"VK_EXT_validation_features".as_ptr(),
        ];
        let layers = [layer.as_ptr()];
        let enabled = [vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION];
        let mut validation_features =
            vk::ValidationFeaturesEXT::default().enabled_validation_features(&enabled);
        let app = vk::ApplicationInfo::default()
            .application_name(c"selected-lighting-cs282-fixture")
            .api_version(vk::API_VERSION_1_3);
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_layer_names(&layers)
            .enabled_extension_names(&extensions)
            .push_next(&mut validation_features)
            .push_next(&mut callback);
        let instance = unsafe { entry.create_instance(&info, None) }?;
        let debug = ash::ext::debug_utils::Instance::new(&entry, &instance);
        let messenger = match unsafe { debug.create_debug_utils_messenger(&callback, None) } {
            Ok(m) => m,
            Err(e) => {
                unsafe { instance.destroy_instance(None) };
                return Err(e.into());
            }
        };
        let setup = (|| -> Result<_> {
            let mut selected = None;
            for physical in unsafe { instance.enumerate_physical_devices() }? {
                let props = unsafe { instance.get_physical_device_properties(physical) };
                if props.api_version < vk::API_VERSION_1_3 {
                    continue;
                }
                if let Some((family, _)) =
                    unsafe { instance.get_physical_device_queue_family_properties(physical) }
                        .iter()
                        .enumerate()
                        .find(|(_, p)| {
                            p.queue_flags
                                .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                        })
                {
                    selected = Some((physical, family as u32));
                    break;
                }
            }
            let (physical, family) = selected.context("no Vulkan1.3 graphics/compute device")?;
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default();
            let mut f = vk::PhysicalDeviceFeatures2::default().push_next(&mut v13);
            unsafe { instance.get_physical_device_features2(physical, &mut f) };
            ensure!(
                v13.synchronization2 != 0 && v13.dynamic_rendering != 0,
                "required Vulkan1.3 features unavailable"
            );
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let features = unsafe { instance.get_physical_device_features(physical) };
            let mut enabled13 = vk::PhysicalDeviceVulkan13Features::default()
                .synchronization2(true)
                .dynamic_rendering(true);
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .enabled_features(&features)
                        .push_next(&mut enabled13),
                    None,
                )
            }?;
            let objects = (|| -> Result<_> {
                let queue = unsafe { device.get_device_queue(family, 0) };
                let pool = unsafe {
                    device.create_command_pool(
                        &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                        None,
                    )
                }?;
                match unsafe {
                    device.allocate_command_buffers(
                        &vk::CommandBufferAllocateInfo::default()
                            .command_pool(pool)
                            .level(vk::CommandBufferLevel::PRIMARY)
                            .command_buffer_count(1),
                    )
                } {
                    Ok(commands) => Ok((queue, pool, commands[0])),
                    Err(e) => {
                        unsafe { device.destroy_command_pool(pool, None) };
                        Err(e.into())
                    }
                }
            })();
            match objects {
                Ok((q, p, c)) => Ok((physical, device, q, p, c, features)),
                Err(e) => {
                    unsafe { device.destroy_device(None) };
                    Err(e)
                }
            }
        })();
        match setup {
            Ok((physical, device, queue, pool, command, _)) => Ok(Self {
                _entry: entry,
                instance,
                device,
                queue,
                physical,
                pool,
                command,
                debug,
                messenger,
                messages,
            }),
            Err(e) => {
                unsafe {
                    debug.destroy_debug_utils_messenger(messenger, None);
                    instance.destroy_instance(None)
                };
                Err(e)
            }
        }
    }
    fn destroy(self) -> Vec<(bool, String)> {
        // Explicit teardown lets the test inspect validation after device AND
        // instance destruction, with callback storage alive throughout.
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.debug
                .destroy_debug_utils_messenger(self.messenger, None);
            self.instance.destroy_instance(None);
        }
        self.messages
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
    }
}
struct Buffer {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    ptr: usize,
}
unsafe impl Send for Buffer {}
unsafe impl Sync for Buffer {}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            self.device.unmap_memory(self.memory);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}
unsafe fn buffer(f: &VkFixture) -> Result<Arc<Buffer>> {
    let buffer = unsafe {
        f.device.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(256)
                .usage(vk::BufferUsageFlags::STORAGE_BUFFER)
                .sharing_mode(vk::SharingMode::EXCLUSIVE),
            None,
        )
    }?;
    let req = unsafe { f.device.get_buffer_memory_requirements(buffer) };
    let props = unsafe { f.instance.get_physical_device_memory_properties(f.physical) };
    let index = (0..props.memory_type_count).find(|i| {
        req.memory_type_bits & (1 << i) != 0
            && props.memory_types[*i as usize].property_flags.contains(
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )
    });
    let Some(index) = index else {
        unsafe { f.device.destroy_buffer(buffer, None) };
        bail!("no coherent fixture memory");
    };
    let memory = match unsafe {
        f.device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(index),
            None,
        )
    } {
        Ok(m) => m,
        Err(e) => {
            unsafe { f.device.destroy_buffer(buffer, None) };
            return Err(e.into());
        }
    };
    let mapped = (|| -> Result<usize> {
        unsafe { f.device.bind_buffer_memory(buffer, memory, 0) }?;
        Ok(unsafe {
            f.device
                .map_memory(memory, 0, req.size, vk::MemoryMapFlags::empty())
        }? as usize)
    })();
    let ptr = match mapped {
        Ok(p) => p,
        Err(e) => {
            unsafe {
                f.device.destroy_buffer(buffer, None);
                f.device.free_memory(memory, None)
            };
            return Err(e);
        }
    };
    unsafe { std::ptr::write_bytes(ptr as *mut u8, 0xa5, 256) };
    Ok(Arc::new(Buffer {
        device: f.device.clone(),
        buffer,
        memory,
        ptr,
    }))
}

#[test]
#[ignore = "parent-only: original local FXDB, Vulkan1.3 and synchronization validation required"]
fn selected_laser_prepared_gpu() -> Result<()> {
    let mut file = sv_core::dump::open_shaders_rpf_for_test()
        .context("original source dump required; no silent fixture skip")?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0e90_0dbf];
    file.read_exact(&mut bytes)?;
    let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: member,
            opened_path: member,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )?;
    let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, "deferred_tiled")?;
    let id = StageId {
        family: 5,
        ordinal: 282,
    };
    stage_transform::checked_stage(&db, id)?;
    let code = lower_pass(&db, TiledPass::Classification(7))?;
    ensure!(
        code.len() == 1 && code[0].workgroup == Some([32, 1, 1]),
        "fixture source selected stage changed"
    );
    let f = unsafe { VkFixture::create() }?;
    let result = (|| -> Result<()> {
        let features = unsafe { f.instance.get_physical_device_features(f.physical) };
        let pipeline =
            TiledPipeline::build(&f.instance, f.physical, &f.device, &features, &code, None)?;
        let allocation = unsafe { buffer(&f) }?;
        let info = vk::DescriptorBufferInfo::default()
            .buffer(allocation.buffer)
            .offset(0)
            .range(256);
        let bindings = [Binding {
            source: sv_shader::ResourcePath::user(2, 0x20),
            binding: code[0].descriptors[0].binding,
            resource: Resource::Buffer(info),
            lease: allocation.clone(),
        }];
        let stage = StageBindings {
            bindings: &bindings,
            push: &[0, 0, 0, 0, 8],
        };
        let prepared = pipeline.prepare_bindings(&[stage])?;
        ensure!(
            prepared.validate_grid([0, 1, 1]).is_err(),
            "zero work is not a recorded dispatch"
        );
        unsafe {
            f.device
                .begin_command_buffer(f.command, &vk::CommandBufferBeginInfo::default())
        }?;
        let mut held = Vec::<Lease>::new();
        let mut retain = |lease| {
            held.push(lease);
            Ok(())
        };
        let mut rec = Recording {
            device: &f.device,
            command: f.command,
            frame: 1,
            key: None,
            dynamic_rendering: true,
            retain: &mut retain,
        }; // capability true; NO graphics scope open
        struct WaitBeforeLeaseDrop<'a>(&'a Device);
        impl Drop for WaitBeforeLeaseDrop<'_> {
            fn drop(&mut self) {
                let _ = unsafe { self.0.device_wait_idle() };
            }
        }
        let _wait = WaitBeforeLeaseDrop(&f.device);
        unsafe {
            prepared.dispatch(&mut rec, [1, 1, 1])?;
        }
        let barrier = vk::BufferMemoryBarrier2::default()
            .buffer(allocation.buffer)
            .offset(0)
            .size(256)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ);
        unsafe {
            f.device.cmd_pipeline_barrier2(
                f.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
            );
            f.device.end_command_buffer(f.command)?;
            f.device.queue_submit(
                f.queue,
                &[vk::SubmitInfo::default().command_buffers(&[f.command])],
                vk::Fence::null(),
            )?;
            f.device.queue_wait_idle(f.queue)?;
        }
        for i in 0..32usize {
            let words =
                unsafe { std::slice::from_raw_parts((allocation.ptr + i * 8) as *const u32, 2) };
            ensure!(
                words == [0x7f7f_ffff, 0xa5a5_a5a5],
                "actual CS282 result mismatch at record {i}: {words:x?}"
            );
        }
        ensure!(
            !held.is_empty(),
            "production prepared backend did not retain descriptors/resources"
        );
        Ok(())
    })();
    let validation = f.destroy();
    for (_, message) in &validation {
        eprintln!("selected-lighting fixture validation: {message}");
    }
    result?;
    ensure!(
        !validation.iter().any(|(error, _)| *error),
        "validation errors in selected production recorder fixture"
    );
    Ok(())
}
