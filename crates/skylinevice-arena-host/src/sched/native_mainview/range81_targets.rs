//! MV-15 range-81 attachment state (brief O1; contract L "MV-15 entry").
//!
//! Inline `SelectRenderPhaseColorTargets(ctx, 1, {[0BF1A3A0]}, 1)` at 036B6A0F/036B6A5A and
//! `SelectRenderPhaseDepthTarget(ctx, [0D6663E0], 1, 1)` at 036B6A89/036B6BC6, the viewport
//! `(0,0,W,H,0,1)` from the color view's mip extent and the scissor rewrite at 036B6C2A..036B6D54.
//! Depth flag 1 is read-only depth ([I] from the `Depth11Alias` view options (1,1)): depth test
//! without writes, `DEPTH_STENCIL_READ_ONLY_OPTIMAL`.
//!
//! Scissor inset (036B6C7B..036B6D18, `[0BF6DF1D] == 1` under the gate): ported in operand order
//! by [`inset_rect`]; the constants are read from the image ([`InsetConstants`]).
use super::job::log_once;
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    startup_reader_chokes::{self as chokes, NativeBinding},
};
use anyhow::{Result, bail};
use ash::vk;
use sv_frame::frame_graph::JobCtx;

const COLOR_CELL: u32 = 0x0BF1_A3A0;
const DEPTH_CELL: u32 = 0x0D66_63E0;
const GATE_A: u32 = 0x0BF6_DF00; // must be 0
const GATE_B: u32 = 0x0BF6_DF11; // must be 1
const GATE_C: u32 = 0x0BF6_DF10; // must be 0xFF
const GATE_INSET: u32 = 0x0BF6_DF1D; // 1: margins derived from [0BF6DF14]
/// `float [0BF6DF14]`: inset fraction (036B6C87).
const INSET_FRACTION: u32 = 0x0BF6_DF14;
/// ELF constants of the inset (036B6C7B..036B6CE0, and 036A65ED for `[rsp+0xD0]`).
const K_C534: u32 = 0x09C7_C534; // -16.0
const K_B784: u32 = 0x09C7_B784; // 0.5
const K_BC04: u32 = 0x09C7_BC04; // -0.5
const K_ONE: u32 = 0x09C7_A2DC; // 1.0
const K_BE20: u32 = 0x09C7_BE20; // 0x80000000, broadcast into [rsp+0xD0] at 036A65ED/036A65FE

pub(crate) struct Range81Targets {
    pub color: NativeBinding,
    pub depth: NativeBinding,
    /// Depth flag 1: depth test without writes, read-only layout.
    pub depth_read_only: bool,
    /// `(0, 0, W, H, 0, 1)` from the color view's mip extent.
    pub viewport: vk::Viewport,
    /// `Some` only when the 036B6C2A gate holds (inset by [`inset_rect`] when `[0BF6DF1D]==1`);
    /// `None` inherits the native job's scissor.
    pub scissor: Option<vk::Rect2D>,
}

/// The ELF constants the inset reads (bit patterns, read from the image).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InsetConstants {
    /// `dword 09C7C534` (retail -16.0).
    pub k534: f32,
    /// `dword 09C7B784` (retail 0.5).
    pub k784: f32,
    /// `dword 09C7BC04` (retail -0.5).
    pub kc04: f32,
    /// `dword 09C7A2DC` (retail 1.0).
    pub one: f32,
    /// `dword 09C7BE20` (retail 0x80000000): the `[rsp+0xD0]` mask.
    pub mask: u32,
}

impl InsetConstants {
    fn read(m: &dyn TitleMemory) -> Result<Self> {
        let dword = |va: u32| m.u32_at(m.global(va));
        Ok(Self {
            k534: f32::from_bits(dword(K_C534)?),
            k784: f32::from_bits(dword(K_B784)?),
            kc04: f32::from_bits(dword(K_BC04)?),
            one: f32::from_bits(dword(K_ONE)?),
            mask: dword(K_BE20)?,
        })
    }
}

/// `vcvttss2si r32`: NaN and out-of-range give the integer indefinite `0x80000000`.
fn cvttss2si(v: f32) -> i32 {
    if v.is_nan() || v >= 2_147_483_648.0 || v < -2_147_483_648.0 { i32::MIN } else { v as i32 }
}

/// `vminss d, a, b`: `a < b ? a : b` (the second operand on NaN).
fn minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// 036B6C7B..036B6D18 in operand order: `[rsp+0x160..0x16C] = (x, y, w - 2x, h - 2y)` with
/// `w = ebx`, `h = ecx`, `f = [0BF6DF14]`:
///
/// ```text
/// q = k534 / float(h); s = f + q
/// t = (s < 0) ? 0 : minss(one, s); t = (f == one) ? 0 : t        (vcmpeqss/vandnps)
/// x = cvtt((float(w) & mask) + k784)
/// p = t * float(h); y = cvtt(((p < 0) ? kc04 : k784) + p)          (vblendvps)
/// ```
/// Integer arithmetic wraps as the 32-bit `add`/`sub` do.
pub(crate) fn inset_rect(w: i32, h: i32, f: f32, k: &InsetConstants) -> [i32; 4] {
    let hf = h as f32; // vcvtsi2ss xmm0, ecx
    let s = f + k.k534 / hf; // vdivss, vaddss xmm2, xmm1, xmm2
    let eq_one = f == k.one; // vcmpeqss xmm1, xmm1, xmm5
    let min = minss(k.one, s); // vminss xmm3, xmm5, xmm2
    let t = if s < 0.0 { f32::from_bits(0) } else { min }; // vcmpltss + vandnps
    let t = if eq_one { f32::from_bits(0) } else { t }; // vandnps xmm1, xmm1, xmm2
    let wf = f32::from_bits((w as f32).to_bits() & k.mask); // vcvtsi2ss, vandps [rsp+0xD0]
    let p = t * hf; // vmulss xmm0, xmm1, xmm0
    let xr = wf + k.k784; // vaddss xmm2, xmm2, [09C7B784]
    let round = if p < 0.0 { k.kc04 } else { k.k784 }; // vcmpltss, vblendvps
    let x = cvttss2si(xr);
    let y = cvttss2si(round + p); // vaddss xmm0, xmm1, xmm0
    [x, y, w.wrapping_sub(x.wrapping_add(x)), h.wrapping_sub(y.wrapping_add(y))]
}

pub(crate) fn targets(ctx: &JobCtx<'_>, image: usize) -> Result<Range81Targets> {
    let _ = ctx;
    let m = ImageMemory::live()?;
    resolve(&m, &mut |record| scene_color_binding(record).or_else(|| chokes::resolve_attachment(image, record)))
}

/// Colour0 `[0BF1A3A0]` holds the address of the native `SCENE_COLOR` primary record (a host
/// object). Resolve it by identity with the lease that keeps the image alive through the
/// recording; any other record (and the companion) falls through to the reader choke.
/// The creation clear is not carried: range 81 draws over existing scene colour.
pub(crate) fn scene_color_binding(record: usize) -> Option<NativeBinding> {
    let lease = sv_frame::startup_scene_registry::lookup_scene_color(record).ok().flatten()?;
    Some(NativeBinding::Image {
        owner: "scene-color",
        role: chokes::ImageRole::Color,
        image: lease.image,
        view: lease.view,
        format: lease.format,
        extent: vk::Extent3D { width: lease.extent.width, height: lease.extent.height, depth: 1 },
        usage: lease.usage,
        range: lease.range,
        dimensions: (lease.range.level_count, lease.range.layer_count),
        clear: None,
        lease: lease.target,
    })
}

fn resolve(
    m: &dyn TitleMemory,
    resolve: &mut dyn FnMut(usize) -> Option<NativeBinding>,
) -> Result<Range81Targets> {
    let mut missing: Vec<String> = Vec::new();
    let mut cell = |name: &str, va: u32, want_depth: bool| -> Option<NativeBinding> {
        let record = match m.global_ptr(va) {
            Ok(0) => {
                missing.push(format!("{name} [{va:08X}] is null"));
                return None;
            }
            Ok(record) => record,
            Err(e) => {
                missing.push(format!("{name} [{va:08X}] unreadable: {e:#}"));
                return None;
            }
        };
        let Some(binding) = resolve(record) else {
            missing.push(format!("{name} [{va:08X}] record {record:#x} has no native attachment"));
            return None;
        };
        match &binding {
            NativeBinding::Image { format, usage, .. } => {
                let is_depth = matches!(
                    *format,
                    vk::Format::D16_UNORM
                        | vk::Format::X8_D24_UNORM_PACK32
                        | vk::Format::D32_SFLOAT
                        | vk::Format::D16_UNORM_S8_UINT
                        | vk::Format::D24_UNORM_S8_UINT
                        | vk::Format::D32_SFLOAT_S8_UINT
                );
                let flag = if want_depth {
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                } else {
                    vk::ImageUsageFlags::COLOR_ATTACHMENT
                };
                if is_depth != want_depth || !usage.contains(flag) {
                    missing.push(format!("{name} [{va:08X}] is {binding:?} usage {usage:?}, not an attachment of that kind"));
                    return None;
                }
            }
            NativeBinding::Buffer { .. } => {
                missing.push(format!("{name} [{va:08X}] resolved to a buffer"));
                return None;
            }
        }
        Some(binding)
    };
    let color = cell("range-81 color0", COLOR_CELL, false);
    let depth = cell("range-81 read-only depth", DEPTH_CELL, true);
    let (Some(color), Some(depth)) = (color, depth) else {
        bail!("range-81 targets: {}", missing.join("; "));
    };
    let NativeBinding::Image { extent, range, .. } = &color else { unreachable!() };
    let width = (extent.width >> range.base_mip_level).max(1);
    let height = (extent.height >> range.base_mip_level).max(1);
    let viewport = vk::Viewport {
        x: 0.,
        y: 0.,
        width: width as f32,
        height: height as f32,
        min_depth: 0.,
        max_depth: 1.,
    };
    let byte = |va: u32| m.u8_at(m.global(va));
    let gate = (byte(GATE_A), byte(GATE_B), byte(GATE_C), byte(GATE_INSET));
    let (scissor, raw) = match gate {
        (Ok(0), Ok(1), Ok(0xFF), Ok(inset)) => {
            // 036B6C51..036B6C6C: rect = (0, 0, W, H); 036B6C75 skips the inset unless [0BF6DF1D]==1.
            let (w, h) = (i32::try_from(width)?, i32::try_from(height)?);
            let rect = if inset == 1 {
                let f = m.f32_at(m.global(INSET_FRACTION))?;
                inset_rect(w, h, f, &InsetConstants::read(m)?)
            } else {
                [0, 0, w, h]
            };
            (Some(scissor_rect(rect)?), Some(rect))
        }
        (Ok(_), Ok(_), Ok(_), Ok(_)) => (None, None),
        _ => bail!("range-81 targets: scissor gate cells [0BF6DF00/10/11/1D] unreadable"),
    };
    log_once("range81-targets", || {
        format!(
            "range-81 targets color {color:?} depth {depth:?} (read-only) viewport {width}x{height} \
             gate {:?} stock rect {raw:?} scissor {scissor:?}",
            [gate.0.ok(), gate.1.ok(), gate.2.ok(), gate.3.ok()]
        )
    });
    Ok(Range81Targets { color, depth, depth_read_only: true, viewport, scissor })
}

/// The stock `(x, y, w, h)` rect as a Vulkan scissor. A negative extent (stock `w - 2x` below
/// zero) is the empty rect the hardware would apply; a negative offset (NaN fraction:
/// `cvttss2si` indefinite) has no Vulkan scissor and is refused by name.
fn scissor_rect([x, y, w, h]: [i32; 4]) -> Result<vk::Rect2D> {
    anyhow::ensure!(x >= 0 && y >= 0, "range-81 scissor inset produced a negative offset ({x}, {y}); no Vulkan scissor");
    Ok(vk::Rect2D {
        offset: vk::Offset2D { x, y },
        extent: vk::Extent2D { width: w.max(0) as u32, height: h.max(0) as u32 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETAIL: InsetConstants = InsetConstants { k534: -16.0, k784: 0.5, kc04: -0.5, one: 1.0, mask: 0x8000_0000 };

    #[test]
    fn inset_matches_hand_computed_values() {
        // h = 1024: q = -16/1024 = -0.015625 exactly; f = 0.265625 -> s = 0.25, p = 256, y = 256.
        assert_eq!(inset_rect(1920, 1024, 0.265625, &RETAIL), [0, 256, 1920, 512]);
        // The x margin is trunc((float(w) & sign) + 0.5) = 0 for any w >= 0.
        assert_eq!(inset_rect(1280, 1024, 0.265625, &RETAIL)[0], 0);
        // f == 1.0 clears the fraction (vcmpeqss/vandnps): full rect.
        assert_eq!(inset_rect(1920, 1080, 1.0, &RETAIL), [0, 0, 1920, 1080]);
        // s < 0 clamps to +0: f = 0 -> full rect.
        assert_eq!(inset_rect(1920, 1024, 0.0, &RETAIL), [0, 0, 1920, 1024]);
        // s > 1 clamps to 1 (minss): y = h, height = h - 2h (stock wraps negative).
        assert_eq!(inset_rect(1920, 1024, 2.0, &RETAIL), [0, 1024, 1920, -1024]);
        // h = 512, f = 0.53125: s = 0.5, p = 256, y = 256 -> height 0.
        assert_eq!(inset_rect(800, 512, 0.53125, &RETAIL), [0, 256, 800, 0]);
        // Round half away from zero through the +0.5 constant: h = 64, f = 0.2890625:
        // s = 0.2890625 - 0.25 = 0.0390625, p = 2.5, y = trunc(3.0) = 3.
        assert_eq!(inset_rect(64, 64, 0.2890625, &RETAIL), [0, 3, 64, 58]);
    }

    #[test]
    fn inset_nan_fraction_is_the_integer_indefinite_and_refused_as_a_scissor() {
        let rect = inset_rect(1920, 1080, f32::NAN, &RETAIL);
        assert_eq!(rect[1], i32::MIN);
        // 2 * i32::MIN wraps to 0: the stock height is h.
        assert_eq!(rect[3], 1080);
        assert!(scissor_rect(rect).is_err());
    }

    #[test]
    fn negative_stock_extent_is_the_empty_scissor() {
        let r = scissor_rect([0, 1024, 1920, -1024]).unwrap();
        assert_eq!((r.offset.y, r.extent.width, r.extent.height), (1024, 1920, 0));
    }

    #[test]
    fn constants_follow_the_image_bits() {
        let k = InsetConstants { k534: -8.0, ..RETAIL };
        // h = 1024: q = -1/128; f = 0.2578125 -> s = 0.25 -> y = 256.
        assert_eq!(inset_rect(100, 1024, 0.2578125, &k)[1], 256);
        // An all-ones mask keeps float(w): x = trunc(w + 0.5) = w, width = w - 2w.
        let k = InsetConstants { mask: u32::MAX, ..RETAIL };
        assert_eq!(inset_rect(10, 1024, 0.265625, &k), [10, 256, -10, 512]);
    }

    #[test]
    fn range81_scene_color_mismatch_falls_through() {
        // Nothing published (or a different address, or the companion slot): not the scene colour.
        assert!(scene_color_binding(0).is_none());
        assert!(scene_color_binding(0xffdd_36d9_90).is_none());
    }

    /// Match: a published `SCENE_COLOR` is resolved by the identity of its primary record, with
    /// a lease that outlives the registry entry; the companion is not range 81's colour.
    #[test]
    fn range81_scene_color_match_resolves_by_identity_rtx() -> Result<()> {
        use sv_frame::startup_scene_registry::{PackedVtables, PublishedSceneColor, SCENE_COLOR};
        use sv_vkcore::startup_targets::{SceneColorTarget, TitleAttachmentDesc};
        use sv_vkcore::vk_targets::StartupClear;
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance =
            unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let physical = *unsafe { instance.enumerate_physical_devices()? }
            .first()
            .ok_or_else(|| anyhow::anyhow!("no Vulkan device"))?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .ok_or_else(|| anyhow::anyhow!("no graphics queue"))? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None)?
        };
        let mut fields = [0u8; 14];
        fields[0..2].copy_from_slice(&256u16.to_le_bytes());
        fields[2..4].copy_from_slice(&128u16.to_le_bytes());
        fields[4..6].copy_from_slice(&1u16.to_le_bytes());
        fields[6..10].copy_from_slice(&0x00ff_0a01u32.to_le_bytes());
        fields[10] = 1;
        fields[13] = 0x10;
        let desc = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 256, height: 128 },
            layers: 1,
            kind: 1,
            format: 0x0a,
            layout_request: 0xff,
            sample_mode: 0,
            mip_levels: 1,
            options: 0,
            option_byte: 0x10,
            usage_flags: 0x1a8,
            clear: StartupClear::Color([0.0; 4]),
        };
        let allocate = || PublishedSceneColor::new(
            1,
            (fields, 0x1a8, [0; 4]),
            unsafe { SceneColorTarget::create(&instance, physical, &device, desc)? },
            &PackedVtables { backing: 0x1000_0000, color_view: 0x1000_0100, sampled_view: 0x1000_0200, companion_view: 0x1000_0300 },
        );
        let owner = allocate()?;
        let generation = owner.resource_publication();
        let publication = owner.publication();
        *SCENE_COLOR.lock().unwrap() = Some(owner);
        let binding = scene_color_binding(publication.attachment).expect("primary resolves");
        let NativeBinding::Image { role, format, extent, usage, lease, .. } = &binding else { panic!() };
        assert_eq!(*role, chokes::ImageRole::Color);
        assert_eq!(*format, vk::Format::R16G16B16A16_SFLOAT);
        assert_eq!((extent.width, extent.height), (256, 128));
        assert!(usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT));
        assert!(scene_color_binding(publication.companion).is_none());
        assert!(scene_color_binding(publication.attachment + 1).is_none());
        // The lease keeps the image alive after the registry entry is dropped.
        let keep = lease.clone();
        drop(SCENE_COLOR.lock().unwrap().take());
        drop(binding);
        // Reallocating on the same output must not alias the still-leased image.
        let replacement = allocate()?;
        assert_ne!(replacement.resource_publication(), generation);
        drop(keep);
        Ok(())
    }
}
