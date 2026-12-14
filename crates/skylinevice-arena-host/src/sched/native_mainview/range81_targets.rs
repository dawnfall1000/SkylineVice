//! MV-15 range-81 attachment state (brief O1; contract L "MV-15 entry").
//!
//! Inline `SelectRenderPhaseColorTargets(ctx, 1, {[0BF1A3A0]}, 1)` at 036B6A0F/036B6A5A and
//! `SelectRenderPhaseDepthTarget(ctx, [0D6663E0], 1, 1)` at 036B6A89/036B6BC6, the viewport
//! `(0,0,W,H,0,1)` from the color view's mip extent and the scissor rewrite at 036B6C2A..036B6D54.
//! Depth flag 1 is read-only depth ([I] from the `Depth11Alias` view options (1,1)): depth test
//! without writes, `DEPTH_STENCIL_READ_ONLY_OPTIMAL`.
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

pub(crate) struct Range81Targets {
    pub color: NativeBinding,
    pub depth: NativeBinding,
    /// Depth flag 1: depth test without writes, read-only layout.
    pub depth_read_only: bool,
    /// `(0, 0, W, H, 0, 1)` from the color view's mip extent.
    pub viewport: vk::Viewport,
    /// `Some` only when the 036B6C2A gate holds; `None` inherits the native job's scissor.
    pub scissor: Option<vk::Rect2D>,
    /// The gate held with `[0BF6DF1D]==1`: stock insets the rect by float-derived margins
    /// (036B6C7B..036B6D18) that are not ported; `scissor` is then the un-inset full rect.
    pub scissor_inset_unported: bool,
}

pub(crate) fn targets(ctx: &JobCtx<'_>, image: usize) -> Result<Range81Targets> {
    let _ = ctx;
    let m = ImageMemory::live()?;
    resolve(&m, &mut |record| chokes::resolve_attachment(image, record))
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
    let (scissor, inset) = match gate {
        (Ok(0), Ok(1), Ok(0xFF), Ok(i)) => (
            Some(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D { width, height },
            }),
            i == 1,
        ),
        (Ok(_), Ok(_), Ok(_), Ok(_)) => (None, false),
        _ => bail!("range-81 targets: scissor gate cells [0BF6DF00/10/11/1D] unreadable"),
    };
    log_once("range81-targets", || {
        format!(
            "range-81 targets color {color:?} depth {depth:?} (read-only) viewport {width}x{height} \
             gate {:?} scissor {scissor:?} inset_unported {inset}",
            [gate.0.ok(), gate.1.ok(), gate.2.ok(), gate.3.ok()]
        )
    });
    Ok(Range81Targets {
        color,
        depth,
        depth_read_only: true,
        viewport,
        scissor,
        scissor_inset_unported: inset,
    })
}
