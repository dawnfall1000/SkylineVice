//! Standalone DLL root for the state-registry fixture (no arena main wiring).
//!
//! Provides the real Rust registry plus a real Vulkan device (the RTX GPU) and
//! exported probes the Python thunk fixture calls. The *golden* checks compare
//! the registry's native state against the console words the stock retail
//! interners/packer produced in the synthetic image, decoded here with the
//! hardware register layouts (KytyPS5 gpu_defs.h, pinned AnyPS5
//! GuestSamplerResource.cpp) and not with the title's own tables.
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]

use sv_prim::startup_state_registry;

use ash::{Device, Entry, Instance, vk};
use startup_state_registry as reg;
use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

const PE_SHIFT: usize = 0x10000;

struct Dev {
    entry: Entry,
    instance: Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    caps: reg::SamplerCaps,
    dual_source: bool,
    conservative: bool,
    name: String,
}
unsafe impl Sync for Dev {}
unsafe impl Send for Dev {}
static DEV: OnceLock<Dev> = OnceLock::new();

fn dev() -> &'static Dev {
    DEV.get_or_init(|| unsafe {
        let entry = Entry::load().expect("vulkan loader");
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = entry
            .create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
            .expect("instance");
        let physical = instance
            .enumerate_physical_devices()
            .expect("devices")
            .into_iter()
            .find(|&d| {
                instance.get_physical_device_properties(d).device_type
                    == vk::PhysicalDeviceType::DISCRETE_GPU
            })
            .expect("a discrete GPU");
        let props = instance.get_physical_device_properties(physical);
        let name = props
            .device_name_as_c_str()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let exts = instance
            .enumerate_device_extension_properties(physical)
            .unwrap();
        let has = |n: &CStr| {
            exts.iter()
                .any(|e| e.extension_name_as_c_str().map(|x| x == n).unwrap_or(false))
        };
        let custom_ext = has(c"VK_EXT_custom_border_color");
        let conservative_ext = has(c"VK_EXT_conservative_rasterization");

        let mut f12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut custom = vk::PhysicalDeviceCustomBorderColorFeaturesEXT::default();
        let mut f2 = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut f12)
            .push_next(&mut f13);
        if custom_ext {
            f2 = f2.push_next(&mut custom);
        }
        instance.get_physical_device_features2(physical, &mut f2);
        let f = f2.features;
        let mut want = vk::PhysicalDeviceFeatures::default()
            .sampler_anisotropy(f.sampler_anisotropy == vk::TRUE)
            .depth_clamp(f.depth_clamp == vk::TRUE)
            .fill_mode_non_solid(f.fill_mode_non_solid == vk::TRUE)
            .dual_src_blend(f.dual_src_blend == vk::TRUE)
            .independent_blend(f.independent_blend == vk::TRUE)
            .depth_bounds(f.depth_bounds == vk::TRUE);
        let mut w12 = vk::PhysicalDeviceVulkan12Features::default()
            .sampler_mirror_clamp_to_edge(f12.sampler_mirror_clamp_to_edge == vk::TRUE)
            .sampler_filter_minmax(f12.sampler_filter_minmax == vk::TRUE);
        let mut w13 = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(f13.dynamic_rendering == vk::TRUE);
        let mut wcustom = vk::PhysicalDeviceCustomBorderColorFeaturesEXT::default()
            .custom_border_colors(custom.custom_border_colors == vk::TRUE)
            .custom_border_color_without_format(
                custom.custom_border_color_without_format == vk::TRUE,
            );
        let mut extensions: Vec<*const c_char> = Vec::new();
        if custom_ext && custom.custom_border_colors == vk::TRUE {
            extensions.push(c"VK_EXT_custom_border_color".as_ptr());
        }
        if conservative_ext {
            extensions.push(c"VK_EXT_conservative_rasterization".as_ptr());
        }
        let priorities = [1.0f32];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&priorities)];
        let mut info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_features(&want)
            .enabled_extension_names(&extensions)
            .push_next(&mut w12)
            .push_next(&mut w13);
        if custom_ext && custom.custom_border_colors == vk::TRUE {
            info = info.push_next(&mut wcustom);
        }
        let device = instance
            .create_device(physical, &info, None)
            .expect("device");
        want = vk::PhysicalDeviceFeatures::default();
        let _ = want;
        let caps = reg::SamplerCaps {
            anisotropy: (f.sampler_anisotropy == vk::TRUE)
                .then_some(props.limits.max_sampler_anisotropy),
            max_lod_bias: props.limits.max_sampler_lod_bias,
            custom_border: custom_ext
                && custom.custom_border_colors == vk::TRUE
                && custom.custom_border_color_without_format == vk::TRUE,
            minmax: f12.sampler_filter_minmax == vk::TRUE,
            mirror_clamp: f12.sampler_mirror_clamp_to_edge == vk::TRUE,
        };
        Dev {
            entry,
            instance,
            physical,
            device,
            caps,
            dual_source: f.dual_src_blend == vk::TRUE,
            conservative: conservative_ext,
            name,
        }
    })
}

fn put_err(err: *mut u8, len: usize, msg: &str) {
    if err.is_null() || len == 0 {
        return;
    }
    let n = msg.len().min(len - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(msg.as_ptr(), err, n);
        *err.add(n) = 0;
    }
}

unsafe fn gu32(image: usize, va: usize) -> u32 {
    unsafe { ((image + va + PE_SHIFT) as *const u32).read_unaligned() }
}
unsafe fn gu64(image: usize, va: usize) -> u64 {
    unsafe { ((image + va + PE_SHIFT) as *const u64).read_unaligned() }
}
unsafe fn gf32(image: usize, va: usize) -> f32 {
    f32::from_bits(unsafe { gu32(image, va) })
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_device_name(buf: *mut u8, cap: usize) -> usize {
    let n = dev().name.as_bytes();
    let k = n.len().min(cap);
    unsafe { std::ptr::copy_nonoverlapping(n.as_ptr(), buf, k) };
    k
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_claim_sampler(image: usize) -> u32 {
    u32::from(unsafe { reg::claim_sampler_table(image) }.is_ok())
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_defaults(keys: *const u8, sampler: *const u8) -> u32 {
    let keys = unsafe { keys.cast::<[reg::ColorKey; 12]>().read_unaligned() };
    let sampler = unsafe { sampler.cast::<reg::SamplerKey>().read_unaligned() };
    let blends = reg::default_blends();
    let (spec, authored_lod) = reg::default_sampler();
    u32::from(
        sampler == reg::DEFAULT_SAMPLER_KEY
            && spec == reg::SamplerSpec::from_key(&sampler, &|_| 0).unwrap()
            && authored_lod == f32::from_le_bytes(sampler[32..].try_into().unwrap())
            && keys.iter().zip(blends).all(|(k, b)| {
                reg::ColorBlendState::from_key(k)
                    .is_ok_and(|s| s.blends == [Some(b); 8] && s.masks == [15; 8])
            }),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_default_mask(mask: u8) -> u32 {
    reg::default_color_requests(mask)
        .iter()
        .enumerate()
        .fold(0, |all, (i, &enabled)| {
            all | if enabled { 15 << (i * 4) } else { 0 }
        })
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_claim_draw(image: usize) -> u32 {
    u32::from(unsafe { reg::claim_draw_records(image) }.is_ok())
}

/// bit0 anisotropy, bit1 custom border, bit2 minmax, bit3 mirror clamp, bit4 dual source, bit5 conservative.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_caps() -> u32 {
    let d = dev();
    u32::from(d.caps.anisotropy.is_some())
        | u32::from(d.caps.custom_border) << 1
        | u32::from(d.caps.minmax) << 2
        | u32::from(d.caps.mirror_clamp) << 3
        | u32::from(d.dual_source) << 4
        | u32::from(d.conservative) << 5
}

// ---- independent hardware enumerations (KytyPS5 gpu_defs.h) ----------------------------------
fn hw_factor(hw: u32) -> Option<vk::BlendFactor> {
    use vk::BlendFactor as F;
    Some(match hw {
        0 => F::ZERO,
        1 => F::ONE,
        2 => F::SRC_COLOR,
        3 => F::ONE_MINUS_SRC_COLOR,
        4 => F::SRC_ALPHA,
        5 => F::ONE_MINUS_SRC_ALPHA,
        6 => F::DST_ALPHA,
        7 => F::ONE_MINUS_DST_ALPHA,
        8 => F::DST_COLOR,
        9 => F::ONE_MINUS_DST_COLOR,
        10 => F::SRC_ALPHA_SATURATE,
        13 => F::CONSTANT_COLOR,
        14 => F::ONE_MINUS_CONSTANT_COLOR,
        15 => F::SRC1_COLOR,
        16 => F::ONE_MINUS_SRC1_COLOR,
        17 => F::SRC1_ALPHA,
        18 => F::ONE_MINUS_SRC1_ALPHA,
        _ => return None,
    })
}
fn hw_op(hw: u32) -> Option<vk::BlendOp> {
    Some(match hw {
        0 => vk::BlendOp::ADD,
        1 => vk::BlendOp::SUBTRACT,
        2 => vk::BlendOp::MIN,
        3 => vk::BlendOp::MAX,
        4 => vk::BlendOp::REVERSE_SUBTRACT,
        _ => return None,
    })
}
fn hw_compare(hw: u32) -> vk::CompareOp {
    [
        vk::CompareOp::NEVER,
        vk::CompareOp::LESS,
        vk::CompareOp::EQUAL,
        vk::CompareOp::LESS_OR_EQUAL,
        vk::CompareOp::GREATER,
        vk::CompareOp::NOT_EQUAL,
        vk::CompareOp::GREATER_OR_EQUAL,
        vk::CompareOp::ALWAYS,
    ][(hw & 7) as usize]
}
fn hw_stencil(hw: u32) -> Option<vk::StencilOp> {
    Some(match hw {
        0 => vk::StencilOp::KEEP,
        1 => vk::StencilOp::ZERO,
        3 => vk::StencilOp::REPLACE,
        5 => vk::StencilOp::INCREMENT_AND_CLAMP,
        6 => vk::StencilOp::DECREMENT_AND_CLAMP,
        7 => vk::StencilOp::INVERT,
        8 => vk::StencilOp::INCREMENT_AND_WRAP,
        9 => vk::StencilOp::DECREMENT_AND_WRAP,
        _ => return None,
    })
}

fn blend_from_word(v: u32) -> Result<Option<reg::AttachmentBlend>, String> {
    if v & (1 << 30) == 0 {
        return Ok(None);
    }
    let f = |hw| hw_factor(hw).ok_or(format!("hw factor {hw:#x}"));
    let o = |hw| hw_op(hw).ok_or(format!("hw op {hw:#x}"));
    Ok(Some(reg::AttachmentBlend {
        color: reg::BlendEq {
            src: f(v & 0x1f)?,
            dst: f((v >> 8) & 0x1f)?,
            op: o((v >> 5) & 7)?,
        },
        alpha: reg::BlendEq {
            src: f((v >> 16) & 0x1f)?,
            dst: f((v >> 24) & 0x1f)?,
            op: o((v >> 21) & 7)?,
        },
    }))
}

/// Compare the native colour state of `id` with the stock record's CB words.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_golden_color(image: usize, id: u32, err: *mut u8, len: usize) -> i32 {
    let run = || -> Result<(), String> {
        let state = unsafe { reg::color_state(image, id) }
            .map_err(|e| format!("native decode: {e:#}"))?
            .ok_or("id is not live")?;
        let rec = unsafe { gu64(image, reg::COLOR.base + 0x10 + 8 * id as usize) } as usize;
        let at = |off: usize| unsafe { ((rec + off) as *const u32).read_unaligned() };
        let dual_flag = unsafe { ((rec + 88) as *const u8).read() } != 0;
        if dual_flag != state.dual_source {
            return Err(format!(
                "dual-source flag stock {dual_flag} native {}",
                state.dual_source
            ));
        }
        let composite = at(92);
        for slot in 0..8usize {
            let mask = ((composite >> (4 * slot)) & 0xf) as u8;
            if mask != state.masks[slot] {
                return Err(format!(
                    "slot {slot} mask stock {mask:#x} native {:#x}",
                    state.masks[slot]
                ));
            }
        }
        let is_dual = |slot: usize| {
            state.blends[slot].is_some_and(|b| {
                use vk::BlendFactor as F;
                [b.color.src, b.color.dst, b.alpha.src, b.alpha.dst]
                    .iter()
                    .any(|f| {
                        matches!(
                            *f,
                            F::SRC1_COLOR
                                | F::ONE_MINUS_SRC1_COLOR
                                | F::SRC1_ALPHA
                                | F::ONE_MINUS_SRC1_ALPHA
                        )
                    })
            })
        };
        // The stock record keeps one dual-source control word (+84): the last
        // enabled slot with a SRC1 factor wins. Other slots keep their own pair.
        if let Some(last) = (0..8usize).rev().find(|&s| is_dual(s)) {
            let stock = blend_from_word(at(84))?;
            if stock != state.blends[last] {
                return Err(format!(
                    "dual-source blend stock {stock:?} native {:?} (slot {last})",
                    state.blends[last]
                ));
            }
        }
        for slot in 0..8usize {
            if is_dual(slot) {
                continue;
            }
            let word = at(0x14 + 8 * slot);
            let stock = blend_from_word(word)?;
            if stock != state.blends[slot] {
                return Err(format!(
                    "slot {slot} blend stock {stock:?} (word {word:#010x}) native {:?}",
                    state.blends[slot]
                ));
            }
        }
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            put_err(err, len, &e);
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_golden_depth(image: usize, id: u32, err: *mut u8, len: usize) -> i32 {
    let run = || -> Result<(), String> {
        let state = unsafe { reg::depth_state(image, id) }
            .map_err(|e| format!("native decode: {e:#}"))?
            .ok_or("id is not live")?;
        let rec = unsafe { gu64(image, reg::DEPTH.base + 0x10 + 8 * id as usize) } as usize;
        let at = |off: usize| unsafe { ((rec + off) as *const u32).read_unaligned() };
        let depth = at(0x14);
        let ops = at(0x1c);
        let (front_ref, back_ref) = (at(0x24), at(0x2c));
        let check = |name: &str, ok: bool| {
            if ok {
                Ok(())
            } else {
                Err(format!("{name} differs (depth {depth:#x} ops {ops:#x})"))
            }
        };
        check("stencil enable", (depth & 1 != 0) == state.stencil_test)?;
        check("z enable", (depth & 2 != 0) == state.depth_test)?;
        check("z write", (depth & 4 != 0) == state.depth_write)?;
        check("depth bounds", (depth & 8 != 0) == state.depth_bounds)?;
        check("zfunc", hw_compare((depth >> 4) & 7) == state.depth_compare)?;
        check("backface", (depth & 0x80 != 0) == state.two_sided)?;
        check(
            "front func",
            hw_compare((depth >> 8) & 7) == state.front.compare,
        )?;
        check(
            "back func",
            hw_compare((depth >> 20) & 7) == state.back.compare,
        )?;
        let op = |hw| hw_stencil(hw).ok_or(format!("hw stencil op {hw:#x}"));
        check("front fail", op(ops & 0xf)? == state.front.fail)?;
        check("front pass", op((ops >> 4) & 0xf)? == state.front.pass)?;
        check(
            "front zfail",
            op((ops >> 8) & 0xf)? == state.front.depth_fail,
        )?;
        check("back fail", op((ops >> 12) & 0xf)? == state.back.fail)?;
        check("back pass", op((ops >> 16) & 0xf)? == state.back.pass)?;
        check(
            "back zfail",
            op((ops >> 20) & 0xf)? == state.back.depth_fail,
        )?;
        check(
            "front masks",
            ((front_ref >> 8) & 0xff) as u8 == state.front.read_mask
                && ((front_ref >> 16) & 0xff) as u8 == state.front.write_mask
                && (front_ref >> 24) as u8 == state.front.op_value,
        )?;
        check(
            "back masks",
            ((back_ref >> 8) & 0xff) as u8 == state.back.read_mask
                && ((back_ref >> 16) & 0xff) as u8 == state.back.write_mask
                && (back_ref >> 24) as u8 == state.back.op_value,
        )?;
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            put_err(err, len, &e);
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_golden_raster(image: usize, id: u32, err: *mut u8, len: usize) -> i32 {
    let run = || -> Result<(), String> {
        let state = unsafe { reg::raster_state(image, id) }
            .map_err(|e| format!("native decode: {e:#}"))?
            .ok_or("id is not live")?;
        let rec = unsafe { gu64(image, reg::RASTER.base + 0x10 + 8 * id as usize) } as usize;
        let at = |off: usize| unsafe { ((rec + off) as *const u32).read_unaligned() };
        let mode = at(0x14);
        let clip = at(0x1c);
        let check = |name: &str, ok: bool| {
            if ok {
                Ok(())
            } else {
                Err(format!("{name} differs (mode {mode:#x} clip {clip:#x})"))
            }
        };
        let cull = match (mode & 1 != 0, mode & 2 != 0) {
            (false, false) => vk::CullModeFlags::NONE,
            (true, false) => vk::CullModeFlags::FRONT,
            (false, true) => vk::CullModeFlags::BACK,
            (true, true) => vk::CullModeFlags::FRONT_AND_BACK,
        };
        check("cull", cull == state.cull_mode)?;
        let face = if mode & 4 != 0 {
            vk::FrontFace::CLOCKWISE
        } else {
            vk::FrontFace::COUNTER_CLOCKWISE
        };
        check("face", face == state.front_face)?;
        let poly = |ptype: u32| match ptype {
            0 => vk::PolygonMode::POINT,
            1 => vk::PolygonMode::LINE,
            _ => vk::PolygonMode::FILL,
        };
        check(
            "polygon mode",
            poly((mode >> 5) & 7) == state.polygon_mode
                && poly((mode >> 8) & 7) == state.polygon_mode,
        )?;
        let bias_bits = (mode >> 11) & 3;
        check(
            "bias enable",
            (bias_bits == 3) == state.bias_enabled() && (bias_bits == 0) == !state.bias_enabled(),
        )?;
        let f = |off: usize| f32::from_bits(at(off));
        check(
            "front slope*16",
            f(0x24) == f32::from_bits(state.bias_slope_bits) * 16.0,
        )?;
        check(
            "back slope*16",
            f(0x34) == f32::from_bits(state.bias_slope_bits) * 16.0,
        )?;
        check(
            "constant offset",
            f(0x2c) == f32::from_bits(state.bias_constant_bits) && f(0x3c) == f(0x2c),
        )?;
        check("clamp slot", at(0x44) == state.bias_clamp_bits)?;
        check(
            "depth clamp",
            (clip >> 26 & 3 == 3) == state.depth_clamp
                && (clip >> 26 & 3 == 0) == !state.depth_clamp,
        )?;
        check("dx clip space", clip & 0x80000 != 0)?;
        check("conservative", (at(0x54) & 3 == 3) == state.conservative)?;
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            put_err(err, len, &e);
            -1
        }
    }
}

/// Decode the stock S# words with the pinned AnyPS5 semantics and compare with
/// the registry's decode of `slot`. 0 equal, 1 registry declined (reason in
/// `err`), -1 mismatch.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_golden_sampler(
    image: usize,
    slot: u32,
    words: *const u32,
    err: *mut u8,
    len: usize,
) -> i32 {
    use vk::{Filter as F, SamplerAddressMode as A, SamplerMipmapMode as M};
    let w: [u32; 4] = unsafe { (words as *const [u32; 4]).read_unaligned() };
    let spec = match reg::sampler_spec(image, slot) {
        Ok(Some(s)) => s,
        Ok(None) => {
            put_err(err, len, "slot not recorded");
            return -1;
        }
        Err(e) => {
            put_err(err, len, &format!("{e:#}"));
            return 1;
        }
    };
    let run = || -> Result<(), String> {
        let addr = |raw: u32| match raw {
            0 => A::REPEAT,
            1 => A::MIRRORED_REPEAT,
            2 => A::CLAMP_TO_EDGE,
            3 | 5 | 7 => A::MIRROR_CLAMP_TO_EDGE,
            _ => A::CLAMP_TO_BORDER,
        };
        let filter = |raw: u32| if raw & 1 != 0 { F::LINEAR } else { F::NEAREST };
        let address = [addr(w[0] & 7), addr((w[0] >> 3) & 7), addr((w[0] >> 6) & 7)];
        let (mag_raw, min_raw, mip_raw) = ((w[2] >> 20) & 3, (w[2] >> 22) & 3, (w[2] >> 26) & 3);
        let aniso_filter = mag_raw >= 2 || min_raw >= 2;
        let ratio = [1u8, 2, 4, 8, 16][(((w[0] >> 9) & 7) as usize).min(4)];
        let bias_sec = (((w[2] >> 14) & 0x3f) as i32 ^ 0x20) - 0x20;
        let reduction = match (w[0] >> 29) & 3 {
            1 => vk::SamplerReductionMode::MIN,
            2 => vk::SamplerReductionMode::MAX,
            _ => vk::SamplerReductionMode::WEIGHTED_AVERAGE,
        };
        let border_type = w[3] >> 30;
        let reads_border = address.contains(&A::CLAMP_TO_BORDER);
        let border = if !reads_border {
            reg::Border::TransparentBlack
        } else {
            match border_type {
                0 => reg::Border::TransparentBlack,
                1 => reg::Border::OpaqueBlack,
                2 => reg::Border::OpaqueWhite,
                _ => {
                    let idx = (w[3] & 0xfff) as usize;
                    let base = 0x0E3B_F370 + idx * 16;
                    reg::Border::Custom(std::array::from_fn(|i| unsafe {
                        gu32(image, base + 4 * i)
                    }))
                }
            }
        };
        let compare_bits = (w[0] >> 12) & 7;
        let want_compare = match spec.compare {
            Some(op) => (hw_compare(compare_bits) == op)
                .then_some(())
                .ok_or(format!("compare func {compare_bits} vs {op:?}"))?,
            None => (compare_bits == 0)
                .then_some(())
                .ok_or("compare func set without enable")?,
        };
        let _ = want_compare;
        let mismatch = |what: &str, a: String, b: String| {
            Err(format!("{what}: stock-decoded {a} vs registry {b}"))
        };
        if address != spec.address {
            return mismatch(
                "address",
                format!("{address:?}"),
                format!("{:?}", spec.address),
            );
        }
        if filter(mag_raw) != spec.mag || filter(min_raw) != spec.min {
            return mismatch(
                "filters",
                format!("{mag_raw}/{min_raw}"),
                format!("{:?}/{:?}", spec.mag, spec.min),
            );
        }
        if (if mip_raw == 2 { M::LINEAR } else { M::NEAREST }) != spec.mipmap || mip_raw == 0 {
            return mismatch(
                "mip filter",
                format!("{mip_raw}"),
                format!("{:?}", spec.mipmap),
            );
        }
        if (aniso_filter.then_some(ratio).filter(|&r| r > 1)) != spec.anisotropy {
            return mismatch(
                "anisotropy",
                format!("{aniso_filter}/{ratio}"),
                format!("{:?}", spec.anisotropy),
            );
        }
        if bias_sec as i8 != spec.lod_bias_sixteenths {
            return mismatch(
                "lod bias sec",
                format!("{bias_sec}"),
                format!("{}", spec.lod_bias_sixteenths),
            );
        }
        if (w[1] & 0xfff, (w[1] >> 12) & 0xfff) != (0, 0xfff) {
            return mismatch(
                "lod range",
                format!("{:#x}/{:#x}", w[1] & 0xfff, (w[1] >> 12) & 0xfff),
                "0/0xfff".into(),
            );
        }
        if reduction != spec.reduction {
            return mismatch(
                "reduction",
                format!("{reduction:?}"),
                format!("{:?}", spec.reduction),
            );
        }
        if border != spec.border {
            return mismatch(
                "border",
                format!("{border:?}"),
                format!("{:?}", spec.border),
            );
        }
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            put_err(err, len, &e);
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_sampler_error(image: usize, slot: u32, err: *mut u8, len: usize) -> i32 {
    match reg::sampler_spec(image, slot) {
        Ok(Some(_)) => 0,
        Ok(None) => -1,
        Err(e) => {
            put_err(err, len, &format!("{e:#}"));
            1
        }
    }
}

/// Create the real VkSampler for `slot`; 1 created, 0 unsupported at the
/// requested binding (reason in `err`), -1 missing slot.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_vk_sampler(image: usize, slot: u32, err: *mut u8, len: usize) -> i32 {
    let d = dev();
    let compare =
        reg::sampler_spec(image, slot).is_ok_and(|s| s.is_some_and(|s| s.compare.is_some()));
    match reg::sampler_for_slot(&d.device, &d.caps, image, slot, compare) {
        Ok(Some(s)) if s != vk::Sampler::null() => 1,
        Ok(_) => -1,
        Err(e) => {
            put_err(err, len, &format!("{e:#}"));
            0
        }
    }
}

/// out: colors, depths, rasters, sampler_slots, sampler_specs, vk_samplers, observed.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_compare_variant(image: usize, slot: u32) -> u32 {
    let d = dev();
    let sampler = |compare| {
        reg::sampler_for_slot(&d.device, &d.caps, image, slot, compare)
            .ok()
            .flatten()
            .filter(|s| *s != vk::Sampler::null())
    };
    let (a, b) = (sampler(false), sampler(true));
    u32::from(a.is_some() && b.is_some() && a != b && a == sampler(false) && b == sampler(true))
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_stats(image: usize, out: *mut u64) {
    let s = reg::stats(image);
    let v = [
        s.colors,
        s.depths,
        s.rasters,
        s.sampler_slots,
        s.sampler_specs,
        s.vk_samplers,
    ]
    .map(|x| x as u64);
    for (i, x) in v.iter().enumerate() {
        unsafe { *out.add(i) = *x };
    }
    unsafe { *out.add(6) = s.observed };
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_retire() -> u32 {
    u32::from(reg::retire_device(&dev().device))
}

// Minimal SPIR-V (hand encoded): vertex writes gl_Position = (0,0,0,1); fragment is empty.
const VERT: &[u32] = &[
    0x07230203, 0x00010000, 0, 12, 0, //
    0x00020011, 1, // OpCapability Shader
    0x0003000e, 0, 1, // OpMemoryModel Logical GLSL450
    0x0006000f, 0, 1, 0x6e69616d, 0, 2, // OpEntryPoint Vertex %1 "main" %2
    0x00040047, 2, 11, 0, // OpDecorate %2 BuiltIn Position
    0x00020013, 3, // %3 = OpTypeVoid
    0x00030021, 4, 3, // %4 = OpTypeFunction %3
    0x00030016, 5, 32, // %5 = OpTypeFloat 32
    0x00040017, 6, 5, 4, // %6 = OpTypeVector %5 4
    0x00040020, 7, 3, 6, // %7 = OpTypePointer Output %6
    0x0004003b, 7, 2, 3, // %2 = OpVariable %7 Output
    0x0004002b, 5, 8, 0, // %8 = OpConstant %5 0.0
    0x0004002b, 5, 9, 0x3f800000, // %9 = OpConstant %5 1.0
    0x0007002c, 6, 10, 8, 8, 8, 9, // %10 = OpConstantComposite %6 0 0 0 1
    0x00050036, 3, 1, 0, 4, // %1 = OpFunction %3 None %4
    0x000200f8, 11, // %11 = OpLabel
    0x0003003e, 2, 10,         // OpStore %2 %10
    0x000100fd, // OpReturn
    0x00010038, // OpFunctionEnd
];
const FRAG: &[u32] = &[
    0x07230203, 0x00010000, 0, 5, 0, //
    0x00020011, 1, //
    0x0003000e, 0, 1, //
    0x0005000f, 4, 1, 0x6e69616d, 0, // OpEntryPoint Fragment %1 "main"
    0x00030010, 1, 7, // OpExecutionMode %1 OriginUpperLeft
    0x00020013, 2, //
    0x00030021, 3, 2, //
    0x00050036, 2, 1, 0, 3, //
    0x000200f8, 4,          //
    0x000100fd, //
    0x00010038, //
];

/// Build a real graphics pipeline (dynamic rendering, 2 colour targets +
/// D32_SFLOAT_S8_UINT) from the registry states of the three stock ids.
/// 1 created, 0 skipped for a missing device feature (reason in `err`), -1 failure.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_vk_pipeline(
    image: usize,
    color: u32,
    depth: u32,
    raster: u32,
    err: *mut u8,
    len: usize,
) -> i32 {
    let d = dev();
    let run = || -> Result<i32, String> {
        let c = unsafe { reg::color_state(image, color) }
            .map_err(|e| format!("{e:#}"))?
            .ok_or("colour id not live")?;
        let ds = unsafe { reg::depth_state(image, depth) }
            .map_err(|e| format!("{e:#}"))?
            .ok_or("depth id not live")?;
        let r = unsafe { reg::raster_state(image, raster) }
            .map_err(|e| format!("{e:#}"))?
            .ok_or("raster id not live")?;
        if c.dual_source && !d.dual_source {
            return Ok(0);
        }
        let ds_info = ds.to_vk().map_err(|e| format!("{e:#}"))?;
        let mut conservative = vk::PipelineRasterizationConservativeStateCreateInfoEXT::default()
            .conservative_rasterization_mode(vk::ConservativeRasterizationModeEXT::OVERESTIMATE);
        let mut raster_info = r.to_vk();
        if r.conservative {
            if !d.conservative {
                return Ok(0);
            }
            raster_info = raster_info.push_next(&mut conservative);
        }
        unsafe {
            let vs = d
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(VERT), None)
                .map_err(|e| e.to_string())?;
            let fs = d
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(FRAG), None)
                .map_err(|e| e.to_string())?;
            let layout = d
                .device
                .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
                .map_err(|e| e.to_string())?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vs)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fs)
                    .name(c"main"),
            ];
            let attachments: [_; 2] = [c.attachment(0), c.attachment(1)];
            let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
            let vi = vk::PipelineVertexInputStateCreateInfo::default();
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let vp = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let ms = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let dynamic = [
                vk::DynamicState::VIEWPORT,
                vk::DynamicState::SCISSOR,
                vk::DynamicState::STENCIL_REFERENCE,
            ];
            let dyn_info = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
            let formats = [vk::Format::R8G8B8A8_UNORM, vk::Format::R16G16B16A16_SFLOAT];
            let mut rendering = vk::PipelineRenderingCreateInfo::default()
                .color_attachment_formats(&formats)
                .depth_attachment_format(vk::Format::D32_SFLOAT_S8_UINT)
                .stencil_attachment_format(vk::Format::D32_SFLOAT_S8_UINT);
            let info = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vi)
                .input_assembly_state(&ia)
                .viewport_state(&vp)
                .rasterization_state(&raster_info)
                .multisample_state(&ms)
                .depth_stencil_state(&ds_info)
                .color_blend_state(&blend)
                .dynamic_state(&dyn_info)
                .layout(layout)
                .push_next(&mut rendering);
            let made = d
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None);
            let result = match made {
                Ok(p) => {
                    d.device.destroy_pipeline(p[0], None);
                    Ok(1)
                }
                Err((_, e)) => Err(format!("create_graphics_pipelines: {e}")),
            };
            d.device.destroy_pipeline_layout(layout, None);
            d.device.destroy_shader_module(fs, None);
            d.device.destroy_shader_module(vs, None);
            result
        }
    };
    match run() {
        Ok(v) => v,
        Err(e) => {
            put_err(err, len, &e);
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_intern(
    image: *const u8,
    key: *const u8,
    kind: u32,
) -> u32 {
    unsafe { reg::skylinevice_state_registry_intern(image, key, kind) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_pack_sampler(
    image: *const u8,
    key: *const u8,
    slot: u32,
) -> u32 {
    unsafe { reg::skylinevice_state_registry_pack_sampler(image, key, slot) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_state_registry_sampler_is_native(
    image: *const u8,
    slot: u32,
) -> u32 {
    reg::skylinevice_state_registry_sampler_is_native(image, slot)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_record(
    image: *const u8,
    key: *const u8,
    record: *mut u8,
    kind: u32,
    id: u32,
) -> u32 {
    unsafe { reg::skylinevice_state_registry_record(image, key, record, kind, id) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_state_is_native(
    image: *const u8,
    kind: u32,
    id: u32,
) -> u32 {
    unsafe { reg::skylinevice_state_registry_state_is_native(image, kind, id) }
}
