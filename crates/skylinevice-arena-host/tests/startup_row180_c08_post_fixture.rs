//! Standalone DLL root for the misc buffer-view fixture (no arena main wiring).
//! Provides the real Rust owner with a standalone Vulkan device (the RTX GPU),
//! plus a few exported probes the Python thunk fixture calls.
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]

mod vk_device {
    use anyhow::{Context, Result};
    use ash::{Device, Entry, Instance, vk};
    use std::sync::OnceLock;

    pub(crate) struct Dev {
        pub(crate) entry: Entry,
        pub(crate) instance: Instance,
        pub(crate) physical: vk::PhysicalDevice,
        pub(crate) device: Device,
    }
    // SAFETY: the loader, instance and device are internally synchronized handles.
    unsafe impl Sync for Dev {}
    unsafe impl Send for Dev {}

    pub(crate) static DEV: OnceLock<Dev> = OnceLock::new();

    pub(crate) fn dev() -> &'static Dev {
        DEV.get_or_init(|| unsafe {
            let entry = Entry::load().expect("vulkan loader");
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let instance = entry
                .create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)
                .expect("instance");
            let physical = instance
                .enumerate_physical_devices()
                .expect("devices")
                .into_iter()
                .find(|&d| {
                    instance.get_physical_device_properties(d).device_type == vk::PhysicalDeviceType::DISCRETE_GPU
                })
                .expect("a discrete GPU");
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&[
                        vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&[1.0]),
                    ]),
                    None,
                )
                .expect("device");
            Dev { entry, instance, physical, device }
        })
    }

    pub(crate) fn with_startup_device<T>(
        work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>,
    ) -> Result<T> {
        let d = dev();
        work(&d.instance, d.physical, &d.device).context("fixture device")
    }
}

#[path = "../src/abi/startup_prim_exports.rs"]
mod startup_prim_exports;

use sv_prim::startup_prim_misc;
#[path = "../src/sched/startup_row180_c08_post.rs"]
mod startup_row180_c08_post;

use ash::vk;
use startup_prim_misc::{Layout, live_descriptor};

/// out[0] buffer handle, out[1] offset, out[2] range, out[3] vk format (0 = none),
/// out[4] layout (1 structured, 2 raw, 3 typed), out[5] generation.
/// Returns 1 when `aux` carries a native alias.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_descriptor(image: usize, aux: usize, out: *mut u64) -> u32 {
    match live_descriptor(image, aux) {
        Ok(Some(d)) => {
            let layout = match d.layout {
                Layout::Structured => 1,
                Layout::Raw => 2,
                Layout::Typed { .. } => 3,
            };
            let words = [
                ash::vk::Handle::as_raw(d.buffer.unwrap_or(vk::Buffer::null())),
                d.offset,
                d.range,
                d.format.map_or(0, |f| f.as_raw() as u64),
                layout,
                d.generation,
            ];
            unsafe { std::ptr::copy_nonoverlapping(words.as_ptr(), out, words.len()) };
            1
        }
        _ => 0,
    }
}

/// Device-side copy of `len` bytes of `buffer` at `offset` into `out`.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_back(buffer: u64, offset: u64, len: u64, out: *mut u8) -> u32 {
    use ash::vk::Handle;
    let d = vk_device::dev();
    unsafe {
        let dev = &d.device;
        let staging = dev
            .create_buffer(&vk::BufferCreateInfo::default().size(len).usage(vk::BufferUsageFlags::TRANSFER_DST), None)
            .unwrap();
        let req = dev.get_buffer_memory_requirements(staging);
        let props = d.instance.get_physical_device_memory_properties(d.physical);
        let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let index = (0..props.memory_type_count)
            .find(|&i| req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(want))
            .unwrap();
        let memory = dev
            .allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)
            .unwrap();
        dev.bind_buffer_memory(staging, memory, 0).unwrap();
        let queue = dev.get_device_queue(0, 0);
        let pool = dev.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(0), None).unwrap();
        let cmd = dev
            .allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
            .unwrap()[0];
        dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()).unwrap();
        dev.cmd_copy_buffer(
            cmd,
            vk::Buffer::from_raw(buffer),
            staging,
            &[vk::BufferCopy::default().src_offset(offset).size(len)],
        );
        dev.end_command_buffer(cmd).unwrap();
        let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
        let cmds = [cmd];
        dev.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], fence).unwrap();
        dev.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        let mapped = dev.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap();
        std::ptr::copy_nonoverlapping(mapped.cast::<u8>(), out, len as usize);
        dev.unmap_memory(memory);
        dev.destroy_fence(fence, None);
        dev.destroy_command_pool(pool, None);
        dev.destroy_buffer(staging, None);
        dev.free_memory(memory, None);
    }
    1
}

/// Hold / drop a recorder lease on the alias (Win64 ABI probes).
#[unsafe(no_mangle)]
pub extern "C" fn fixture_retain(image: usize, aux: usize) -> u32 {
    startup_prim_misc::with_owner(image, |o| o.retain(aux).map(|_| ())).ok().flatten().map_or(0, |_| 1)
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_release(image: usize, aux: usize) -> u32 {
    startup_prim_misc::with_owner(image, |o| o.release(aux)).ok().flatten().map_or(0, |_| 1)
}

/// Native aliases currently live for `image`.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_live_views(image: usize) -> u32 {
    startup_prim_misc::with_owner(image, |o| Ok(o.live_views() as u32)).ok().flatten().unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_device_name(out: *mut u8, cap: usize) -> usize {
    sv_prim::register_fixture_device(|| {
        let d = vk_device::dev();
        (&d.instance, d.physical, &d.device)
    });
    let d = vk_device::dev();
    let props = unsafe { d.instance.get_physical_device_properties(d.physical) };
    let name = props.device_name_as_c_str().unwrap().to_bytes();
    let n = name.len().min(cap);
    unsafe { std::ptr::copy_nonoverlapping(name.as_ptr(), out, n) };
    n
}
