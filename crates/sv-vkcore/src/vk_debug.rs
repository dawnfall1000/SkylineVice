//! Vulkan validation and debug-utils output for the renderer instance, routed to the log.
//!
//! On when `SKYLINEVICE_VK_VALIDATION=1`, off when `=0`; unset means on in debug builds and
//! off in release builds. When on, `VK_LAYER_KHRONOS_validation` is enabled if the loader
//! lists it (an SDK that is not installed system-wide is found through `VK_ADD_LAYER_PATH`),
//! and a `VK_EXT_debug_utils` messenger reports warnings and errors of the layer, the loader
//! and the driver. Each line goes through `sv_core::startup_guard_log::log_now`, so it lands
//! in the arena log (`*.log.err`) in call order.
//!
//! Spec: VK_EXT_debug_utils. The callback runs on the thread that made the Vulkan call, can
//! run on several threads at once, must not call Vulkan and must return `VK_FALSE`.
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use ash::{Entry, Instance, ext, vk};
use sv_core::startup_guard_log::log_now;

pub const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
/// Lines logged per distinct message id; a per-frame message would otherwise flood the log.
pub const LINES_PER_MESSAGE_ID: u32 = 4;

static WARNINGS: AtomicU32 = AtomicU32::new(0);
static ERRORS: AtomicU32 = AtomicU32::new(0);
static SEEN: Mutex<Option<HashMap<i32, u32>>> = Mutex::new(None);

/// Warnings and errors reported since process start, including the ones not logged.
pub fn message_counts() -> (u32, u32) {
    (WARNINGS.load(Ordering::Relaxed), ERRORS.load(Ordering::Relaxed))
}

/// `SKYLINEVICE_VK_VALIDATION` value to the request; `None` (unset) follows the build kind.
pub fn parse_request(value: Option<&str>, debug_build: bool) -> bool {
    match value.map(str::trim) {
        None | Some("") => debug_build,
        Some(v) => !matches!(v.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"),
    }
}

fn requested() -> bool {
    parse_request(std::env::var("SKYLINEVICE_VK_VALIDATION").ok().as_deref(), cfg!(debug_assertions))
}

/// What to do with the n-th (1-based) sighting of one message id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    Log,
    /// Logged, and it is the last line for this id.
    LogLast,
    Drop,
}

pub fn admit(sighting: u32) -> Admit {
    match sighting {
        n if n < LINES_PER_MESSAGE_ID => Admit::Log,
        n if n == LINES_PER_MESSAGE_ID => Admit::LogLast,
        _ => Admit::Drop,
    }
}

unsafe extern "system" fn callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    kind: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user: *mut c_void,
) -> vk::Bool32 {
    // A panic must not unwind into the driver.
    let _ = std::panic::catch_unwind(|| {
        let Some(data) = (unsafe { data.as_ref() }) else { return };
        let error = severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR);
        if error { &ERRORS } else { &WARNINGS }.fetch_add(1, Ordering::Relaxed);
        let sighting = {
            let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
            let count = seen.get_or_insert_with(HashMap::new).entry(data.message_id_number).or_insert(0);
            *count = count.saturating_add(1);
            *count
        };
        let verdict = admit(sighting);
        if verdict == Admit::Drop {
            return;
        }
        let text = |s: Option<&CStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let name = text(unsafe { data.message_id_name_as_c_str() });
        let message = text(unsafe { data.message_as_c_str() });
        let tail = if verdict == Admit::LogLast { " (further lines for this id are counted, not logged)" } else { "" };
        log_now(&format!(
            "SkylineVice Vulkan {} {kind:?} [{name} {:#x}]: {message}{tail}",
            if error { "ERROR" } else { "WARNING" },
            data.message_id_number,
        ));
        if sighting == 1 && kind.contains(vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION) {
            log_now(&format!("SkylineVice Vulkan call site of {:#x}:\n{}", data.message_id_number, call_site()));
        }
    });
    vk::FALSE
}

/// Our own frames of the calling thread's stack (the callback runs inside the Vulkan call).
/// Function names need the DLL's PDB with private symbols (a release build with
/// `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`); without it only export names resolve.
fn call_site() -> String {
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    let frames = own_frames(&trace, 12);
    if frames.is_empty() { "  (no symbols: the DLL's PDB was not found)".to_string() } else { frames.join("\n") }
}

/// `N: function` lines of this workspace's crates, each with its `at file:line` when present.
pub fn own_frames(trace: &str, limit: usize) -> Vec<String> {
    let mut frames: Vec<String> = Vec::new();
    let mut open = false;
    for line in trace.lines().map(str::trim) {
        if own_frame(line) {
            if frames.len() == limit {
                break;
            }
            frames.push(format!("  {line}"));
            open = true;
        } else if let (true, Some(location)) = (open, line.strip_prefix("at ")) {
            // Keep the path from the crate directory on.
            let short = location.rfind("crates").map_or(location, |at| &location[at..]);
            if let Some(last) = frames.last_mut() {
                last.push_str(&format!(" ({short})"));
            }
            open = false;
        } else {
            open = false;
        }
    }
    frames
}

/// Keeps `N: path::function` lines of this workspace's crates, drops this module and std.
pub fn own_frame(line: &str) -> bool {
    let Some((_, symbol)) = line.split_once(": ") else { return false };
    (symbol.starts_with("sv_") || symbol.starts_with("skylinevice_")) && !symbol.contains("vk_debug::")
}

fn messenger_info() -> vk::DebugUtilsMessengerCreateInfoEXT<'static> {
    vk::DebugUtilsMessengerCreateInfoEXT::default()
        .message_severity(
            vk::DebugUtilsMessageSeverityFlagsEXT::WARNING | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
        )
        .message_type(
            vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
        )
        .pfn_user_callback(Some(callback))
}

/// Instance-creation half: which layer and extension to enable, and the `pNext` messenger
/// that covers `vkCreateInstance`/`vkDestroyInstance` themselves.
pub struct DebugPlan {
    pub layer: bool,
    pub debug_utils: bool,
    pub create_info: vk::DebugUtilsMessengerCreateInfoEXT<'static>,
}

impl DebugPlan {
    /// Reads the request and what the loader offers; logs the outcome once.
    pub fn probe(entry: &Entry) -> Self {
        let mut plan = Self { layer: false, debug_utils: false, create_info: messenger_info() };
        if !requested() {
            return plan;
        }
        plan.layer = unsafe { entry.enumerate_instance_layer_properties() }
            .unwrap_or_default()
            .iter()
            .any(|l| l.layer_name_as_c_str().is_ok_and(|n| n == VALIDATION_LAYER));
        // The extension is offered by the loader/driver or, failing that, by the layer.
        let offers = |layer: Option<&CStr>| {
            unsafe { entry.enumerate_instance_extension_properties(layer) }
                .unwrap_or_default()
                .iter()
                .any(|e| e.extension_name_as_c_str() == Ok(ext::debug_utils::NAME))
        };
        plan.debug_utils = offers(None) || (plan.layer && offers(Some(VALIDATION_LAYER)));
        log_now(&format!(
            "SkylineVice Vulkan validation requested: layer {} ({}), debug-utils messenger {}",
            VALIDATION_LAYER.to_string_lossy(),
            if plan.layer { "enabled" } else { "not installed; set VK_ADD_LAYER_PATH to the SDK Bin directory" },
            if plan.debug_utils { "enabled" } else { "unavailable" },
        ));
        plan
    }

    pub fn layers(&self) -> Vec<*const std::ffi::c_char> {
        if self.layer { vec![VALIDATION_LAYER.as_ptr()] } else { Vec::new() }
    }

    /// The persistent messenger for every call after instance creation.
    pub fn attach(&self, entry: &Entry, instance: &Instance) -> Option<DebugMessenger> {
        if !self.debug_utils {
            return None;
        }
        let loader = ext::debug_utils::Instance::new(entry, instance);
        match unsafe { loader.create_debug_utils_messenger(&self.create_info, None) } {
            Ok(handle) => Some(DebugMessenger { loader, handle }),
            Err(error) => {
                log_now(&format!("SkylineVice Vulkan debug messenger not created: {error}"));
                None
            }
        }
    }
}

pub struct DebugMessenger {
    loader: ext::debug_utils::Instance,
    handle: vk::DebugUtilsMessengerEXT,
}

impl DebugMessenger {
    /// Must run before `vkDestroyInstance` (spec: all child objects destroyed first).
    pub fn destroy(self) {
        let (warnings, errors) = message_counts();
        log_now(&format!("SkylineVice Vulkan validation summary: {errors} errors, {warnings} warnings"));
        unsafe { self.loader.destroy_debug_utils_messenger(self.handle, None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_request_follows_env_then_build_kind() {
        assert!(parse_request(None, true));
        assert!(!parse_request(None, false));
        assert!(!parse_request(Some(""), false));
        assert!(parse_request(Some("1"), false));
        assert!(parse_request(Some("on"), false));
        for off in ["0", "off", "FALSE", " no "] {
            assert!(!parse_request(Some(off), true), "{off}");
        }
    }

    #[test]
    fn validation_call_site_keeps_own_frames() {
        assert!(own_frame("12: sv_prim::startup_prim_texfamily::build_backing"));
        assert!(own_frame("3: skylinevice_arena::abi::renderer_output::create_output"));
        assert!(!own_frame("1: sv_vkcore::vk_debug::callback"));
        assert!(!own_frame("7: ash::device::Device::create_image_view"));
        assert!(!own_frame("at D:\\SkylineVice\\crates\\sv-prim\\src\\lib.rs:10"));
        let trace = "0: std::backtrace::Backtrace::force_capture\n   at /rustc/x/lib.rs:1\n1: sv_vkcore::vk_debug::callback\n   at D:\\w\\crates\\sv-vkcore\\src\\vk_debug.rs:80\n2: ash::device::Device::create_image_view\n   at C:\\cargo\\ash\\device.rs:9\n3: sv_prim::views::make\n   at D:\\w\\crates\\sv-prim\\src\\views.rs:42\n4: skylinevice_place_transient_slot\n";
        assert_eq!(
            own_frames(trace, 12),
            ["  3: sv_prim::views::make (crates\\sv-prim\\src\\views.rs:42)", "  4: skylinevice_place_transient_slot"]
        );
        assert_eq!(own_frames(trace, 1).len(), 1);
    }

    #[test]
    fn validation_lines_per_id_are_bounded() {
        assert_eq!(admit(1), Admit::Log);
        assert_eq!(admit(LINES_PER_MESSAGE_ID - 1), Admit::Log);
        assert_eq!(admit(LINES_PER_MESSAGE_ID), Admit::LogLast);
        assert_eq!(admit(LINES_PER_MESSAGE_ID + 1), Admit::Drop);
        assert_eq!(admit(u32::MAX), Admit::Drop);
    }
}
