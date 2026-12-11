//! Version 1 plugin settings catalog and submission to the engine-owned queue.

use crate::startup_quality_live::{self, HostEnqueueError};
use std::ffi::c_char;
use sv_quality::{
    live::{FIELDS, Field, Request},
    startup_quality_knobs::KNOBS,
};

const LIVE_WRITABLE: u32 = 1 << 0;
const RESTART_ONLY: u32 = 1 << 1;
const INVALID_ARGUMENT: i32 = -1;
const UNSUPPORTED: i32 = -2;
const BAD_VALUE: i32 = -3;
const NOT_READY: i32 = -4;

#[repr(C)]
pub struct SvPluginSetting {
    pub key: [c_char; 128],
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub flags: u32,
}

struct Setting {
    key: &'static str,
    min: f64,
    max: f64,
    step: f64,
    restart_only: bool,
    field: Option<&'static Field>,
}

fn live_only_fields() -> impl Iterator<Item = &'static Field> {
    FIELDS
        .iter()
        .filter(|field| !KNOBS.iter().any(|knob| knob.key == field.key))
}

fn setting(index: u32) -> Option<Setting> {
    let index = index as usize;
    if let Some(knob) = KNOBS.get(index) {
        let restart_only = knob.restart_only();
        return Some(Setting {
            key: knob.key,
            min: knob.min,
            max: knob.max,
            step: knob.step,
            restart_only,
            field: FIELDS
                .iter()
                .find(|field| !restart_only && field.key == knob.key),
        });
    }
    let field = live_only_fields().nth(index - KNOBS.len())?;
    Some(Setting {
        key: field.key,
        min: f64::from(*field.choices.iter().min()?),
        max: f64::from(*field.choices.iter().max()?),
        step: 1.0, // The current live-only choices are contiguous integers.
        restart_only: false,
        field: Some(field),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_plugin_v1_setting_count() -> u32 {
    (KNOBS.len() + live_only_fields().count()) as u32
}

/// # Safety
/// A non-null `out` must point to writable, aligned storage for one `SvPluginSetting`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_plugin_v1_setting_info(index: u32, out: *mut SvPluginSetting) -> i32 {
    let Some(setting) = setting(index) else {
        return INVALID_ARGUMENT;
    };
    if out.is_null() || !out.is_aligned() {
        return INVALID_ARGUMENT;
    }
    let mut key = [0; 128];
    if setting.key.len() >= key.len() || setting.key.as_bytes().contains(&0) {
        return UNSUPPORTED;
    }
    for (dst, byte) in key.iter_mut().zip(setting.key.bytes()) {
        *dst = byte as c_char;
    }
    let flags = if setting.restart_only {
        RESTART_ONLY
    } else if setting.field.is_some() {
        LIVE_WRITABLE
    } else {
        0
    };
    // SAFETY: the caller supplies writable, aligned storage for the result.
    unsafe {
        out.write(SvPluginSetting {
            key,
            min: setting.min,
            max: setting.max,
            step: setting.step,
            flags,
        });
    }
    0
}

/// Returns 0 once an edit is queued, not when it has been applied.
#[unsafe(no_mangle)]
pub extern "C" fn sv_plugin_v1_setting_set(index: u32, value: f64) -> i32 {
    let Some(setting) = setting(index) else {
        return INVALID_ARGUMENT;
    };
    let Some(field) = setting.field else {
        return UNSUPPORTED;
    };
    if !(setting.min..=setting.max).contains(&value) {
        return BAD_VALUE;
    }
    // Match the exact admitted retail choice; never round or truncate an ABI input.
    let Some(choice) = field
        .choices
        .iter()
        .copied()
        .find(|&v| f64::from(v) == value)
    else {
        return BAD_VALUE;
    };
    match startup_quality_live::enqueue_host(Request {
        requires_pro: false,
        values: vec![(field.key, choice)],
    }) {
        Ok(()) => 0,
        Err(HostEnqueueError::BadValue) => BAD_VALUE,
        Err(HostEnqueueError::NotReady) => NOT_READY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, ffi::CStr, mem::MaybeUninit, ptr};

    fn info(index: u32) -> SvPluginSetting {
        let mut out = MaybeUninit::uninit();
        // SAFETY: out points to aligned storage for exactly one result.
        unsafe {
            assert_eq!(sv_plugin_v1_setting_info(index, out.as_mut_ptr()), 0);
            out.assume_init()
        }
    }

    fn key(info: &SvPluginSetting) -> &str {
        // SAFETY: a successful setting_info writes a NUL-terminated key.
        unsafe { CStr::from_ptr(info.key.as_ptr()) }
            .to_str()
            .unwrap()
    }

    fn index(name: &str) -> u32 {
        (0..sv_plugin_v1_setting_count())
            .find(|&index| key(&info(index)) == name)
            .unwrap()
    }

    #[test]
    fn catalog_keeps_knob_order_and_appends_unique_live_only_keys() {
        let entries: Vec<_> = (0..sv_plugin_v1_setting_count()).map(info).collect();
        let names: HashSet<_> = entries.iter().map(key).collect();
        assert_eq!(names.len(), entries.len());
        let appended: Vec<_> = FIELDS
            .iter()
            .filter(|field| !KNOBS.iter().any(|knob| knob.key == field.key))
            .map(|field| field.key)
            .collect();
        assert_eq!(
            entries[KNOBS.len()..].iter().map(key).collect::<Vec<_>>(),
            appended
        );
        for (index, knob) in KNOBS.iter().enumerate() {
            let info = &entries[index];
            assert_eq!(info.key[knob.key.len()], 0);
            assert_eq!(key(info), knob.key);
            assert_eq!(
                (info.min, info.max, info.step),
                (knob.min, knob.max, knob.step)
            );
            let flags = match knob.key {
                "advancedGraphics.treeQuality" | "advancedGraphics.sharpenEnabled" => LIVE_WRITABLE,
                _ if knob.restart_only() => RESTART_ONLY,
                _ => 0,
            };
            assert_eq!(info.flags, flags, "{}", knob.key);
        }
    }

    #[test]
    fn includes_all_three_live_fields_with_exact_metadata() {
        for (name, max) in [
            ("advancedGraphics.treeQuality", 3.0),
            ("advancedGraphics.sharpenEnabled", 1.0),
            ("advancedGraphics.imposterQuality", 3.0),
        ] {
            let info = info(index(name));
            assert_eq!(info.flags, LIVE_WRITABLE, "{name}");
            assert_eq!((info.min, info.max, info.step), (0.0, max, 1.0), "{name}");
        }
    }

    #[test]
    fn rejects_invalid_unsupported_and_unready_edits() {
        let tree = index("advancedGraphics.treeQuality");
        let hair = index("graphics.hairQuality");
        let end = sv_plugin_v1_setting_count();
        let mut out = MaybeUninit::uninit();
        // SAFETY: both null and a correctly allocated output are permitted.
        unsafe {
            assert_eq!(
                sv_plugin_v1_setting_info(tree, ptr::null_mut()),
                INVALID_ARGUMENT
            );
            assert_eq!(
                sv_plugin_v1_setting_info(end, out.as_mut_ptr()),
                INVALID_ARGUMENT
            );
        }
        assert_eq!(sv_plugin_v1_setting_set(end, 1.0), INVALID_ARGUMENT);
        assert_eq!(sv_plugin_v1_setting_set(hair, 1.0), UNSUPPORTED);
        for value in [f64::NAN, f64::INFINITY, -1.0, 1.5, 4.0] {
            assert_eq!(sv_plugin_v1_setting_set(tree, value), BAD_VALUE);
        }
        assert_eq!(sv_plugin_v1_setting_set(tree, 1.0), NOT_READY);
    }

    #[test]
    fn appended_imposter_rejects_bad_values_and_checks_readiness() {
        let imposter = index("advancedGraphics.imposterQuality");
        assert!(imposter as usize >= KNOBS.len());
        for value in [f64::NAN, f64::INFINITY, -1.0, 0.5, 4.0] {
            assert_eq!(sv_plugin_v1_setting_set(imposter, value), BAD_VALUE);
        }
        for value in [0.0, 1.0, 2.0, 3.0] {
            assert_eq!(sv_plugin_v1_setting_set(imposter, value), NOT_READY);
        }
    }
}
