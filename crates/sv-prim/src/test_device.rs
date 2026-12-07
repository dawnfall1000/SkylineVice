//! Test-only Vulkan device for sv-prim fixtures (RTX GPU). Enables the Khronos validation layer
//! when installed and counts its warnings/errors in `MESSAGES`.
#![cfg(all(test, feature = "fixture-support"))]
use ash::{Entry, vk};
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) static MESSAGES: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn messenger(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _kind: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user: *mut c_void,
) -> vk::Bool32 {
    if severity.intersects(vk::DebugUtilsMessageSeverityFlagsEXT::WARNING | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        MESSAGES.fetch_add(1, Ordering::SeqCst);
        let text = unsafe { (*data).message_as_c_str() }.map(|m| m.to_string_lossy().into_owned()).unwrap_or_default();
        eprintln!("validation: {text}");
    }
    vk::FALSE
}

pub(crate) struct Dev {
    _entry: Entry,
    pub(crate) instance: ash::Instance,
    pub(crate) physical: vk::PhysicalDevice,
    pub(crate) device: ash::Device,
    pub(crate) validation: bool,
    _messenger: Option<vk::DebugUtilsMessengerEXT>,
}
// SAFETY: the handles are internally synchronized for this single-threaded test.
unsafe impl Sync for Dev {}
unsafe impl Send for Dev {}
static DEV: OnceLock<Dev> = OnceLock::new();

pub(crate) fn dev() -> &'static Dev {
    DEV.get_or_init(|| unsafe {
        let entry = Entry::load().expect("vulkan loader");
        let layer = c"VK_LAYER_KHRONOS_validation";
        let validation = entry
            .enumerate_instance_layer_properties()
            .unwrap_or_default()
            .iter()
            .any(|l| l.layer_name_as_c_str().is_ok_and(|n| n == layer));
        let layers = if validation { vec![layer.as_ptr()] } else { vec![] };
        let extensions = if validation { vec![ash::ext::debug_utils::NAME.as_ptr()] } else { vec![] };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let mut debug = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(vk::DebugUtilsMessageSeverityFlagsEXT::WARNING | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR)
            .message_type(vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION | vk::DebugUtilsMessageTypeFlagsEXT::GENERAL)
            .pfn_user_callback(Some(messenger));
        let mut info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_layer_names(&layers)
            .enabled_extension_names(&extensions);
        if validation {
            info = info.push_next(&mut debug);
        }
        let instance = entry.create_instance(&info, None).expect("instance");
        // The pNext messenger only covers instance creation; keep a real one for the device calls.
        let messenger = validation.then(|| {
            ash::ext::debug_utils::Instance::new(&entry, &instance)
                .create_debug_utils_messenger(&debug, None)
                .expect("debug messenger")
        });
        let physical = instance
            .enumerate_physical_devices()
            .expect("devices")
            .into_iter()
            .find(|&d| instance.get_physical_device_properties(d).device_type == vk::PhysicalDeviceType::DISCRETE_GPU)
            .expect("a discrete GPU");
        let device = instance
            .create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&[
                        vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&[1.0]),
                    ])
                    // synchronization2 (core 1.3, still opt-in) for the fixtures' barriers.
                    .push_next(&mut vk::PhysicalDeviceVulkan13Features::default().synchronization2(true)),
                None,
            )
            .expect("device");
        Dev { _entry: entry, instance, physical, device, validation, _messenger: messenger }
    })
}


pub(crate) fn register() {
    crate::register_fixture_device(|| {
        let d = dev();
        (&d.instance, d.physical, &d.device)
    });
}

/// Queue 0 is shared by every fixture; vkQueueSubmit requires external synchronization of the
/// queue (spec: "Threading Behavior"), and the test harness runs tests on parallel threads.
pub(crate) fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
