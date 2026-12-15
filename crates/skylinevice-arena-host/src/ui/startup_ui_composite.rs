//! Package 12 (continued): the title's absent per-thread legacy render state
//! (`TLS-0x28`), the full-screen fade (`08C10070`) and the HDR composite
//! (`018E484E`) on the ordered menu path.
//!
//! Evidence (static, private IDA copy of `retail.i64`; nothing observed live):
//! * `TLS-0x28` is the legacy command/state context. Its fields read here are
//!   `+8` current command range, `+0x1222C` "bound color needs flush", the
//!   bound color list `+0x124D0/+0x1251C`, depth `+0x12510`, and the saved
//!   render-target stack `BF18A50 + 648*ctx[+0x12110]` pushed by `0648E6C0` and
//!   popped by `011DA9C0`. Every one of them is CPU bookkeeping for console
//!   command emission. The native frame does not own such a context.
//! * `018E4750..018E4764` admits the post-range path only when the low
//!   byte of the walker argument is zero and `(0E7BBBB4 | 0E7BBAAC) & 1`.
//!   `018E4826..018E4830` adds the UI predicate and clear cached secondary
//!   bit. Both output flags are zero on the retained single-output SDR path.
//!   For stable boolean flags on the primary route, arrival at `018E484E`
//!   into `02F5F0C0` implies its `0E7BBBB4 == 1` branch. That branch draws
//!   `SetRetailImDrawModeAndInputs(.., 5, ..)`, and the late-im selector byte 5
//!   is `CS_BLIT_UI_SDR_TO_BACKBUFFER` (technique 28, pass 28, VS 0:4,
//!   PS 1:23, side record 36), the HDR output blit. The SDR composite of the
//!   regular frame (`0113D213`) is `default_pos_cpv_tex` and is a different
//!   pass. This module therefore does not route `018E484E` to it.
//! * `08C10070` is a four-vertex `default_pos_cpv` rectangle strip (selector
//!   `RetailEarlyImDefaultPosCpvTechnique`, pass 0) over the whole bound color
//!   target. Its blend id is `HIWORD(0AF0AD80)`, the id the map warmup stores
//!   at `0363B432` for the SRC_ALPHA / ONE_MINUS_SRC_ALPHA recipe.

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use super::super::startup_ui_host::{WORKER_CONTEXT, with_effect_view};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_title_memory::regular_frame_admitted;
use crate::vk_device::with_startup_device;
use super::{record_load_scope, rendering_attachment, reuse_attachment};
use crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context;
use crate::startup_regular_pass::AttachmentAccess;
use crate::startup_callback_render::{
    PROGRESS_VERTEX_BYTES, PROGRESS_VERTEX_COUNT, ProgressPipeline, ProgressState,
    ProgressTransforms, ProgressVertices,
};
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameGeneration, RecordingFrame};
use crate::startup_ui_draw::ui_rectangles;

const SHIFT: usize = 0x1_0000;
// Guest globals, ELF VA (PE RVA = VA + SHIFT).
fn fade_value() -> usize {
    sv_core::sym!("UiCompositeFadeValue")
} // f32, fade alpha in [0,1]
fn fade_rgb() -> usize {
    sv_core::sym!("UiCompositeFadeRgb")
} // u32, low 24 bits R | G << 8 | B << 16
fn fade_state() -> usize {
    sv_core::sym!("UiCompositeFadeState")
} // high word = blend id (byte 1 is the caller's gate)
const FADE_INIT_BLEND_ID: u16 = 0x01FF; // initializer 035990CB, not a registered id
fn hdr_output() -> usize {
    sv_core::sym!("UiCompositeHdrOutput")
}
fn secondary_output() -> usize {
    sv_core::sym!("RendererConfiguredSecondaryOutputEnable")
}
fn selected_output_index() -> usize {
    sv_core::sym!("OutputAdvancePresentedFrameImageOperand6")
}
fn alternate_output_array() -> usize {
    sv_core::sym!("RendererAlternateOutputTargetArray")
}
fn scene_color_valid() -> usize {
    sv_core::sym!("ArenaAttachGlobal1232")
} // byte
fn scene_color() -> usize {
    sv_core::sym!("OutputMode1SceneColorTargetImageOperand24")
} // qword, engine target object
fn transient_flag() -> usize {
    sv_core::sym!("UiCompositeTransientFlag")
}
fn transient_mode() -> usize {
    sv_core::sym!("RetailTransientRendererMode")
}

/// Operations of the single export. The thunk supplies the exact stock site;
/// `p0..p3` are documented per operation.
pub(crate) mod op {
    /// `011F5120(ctx, range)`: p0 = range id.
    pub const RANGE: u32 = 0;
    /// Inline `if (flag == 1) flag = 0`. Returns the previous flag (0/1).
    pub const TAKE_DIRTY: u32 = 1;
    /// Inline test of `+0x1222C`, then `0648E6C0` push when set. Returns the
    /// previous flag (0/1).
    pub const PEEK_PUSH: u32 = 2;
    /// `011DA9C0(ctx)` restore of the pushed binding. Returns 0.
    pub const POP: u32 = 3;
    /// `053084E0` / `011EBD40 + 011EB9D0 + flag stores`: p0 = pointer to the
    /// color slot (may be null), p1 = depth object, p2 bit 0 = has color,
    /// bit 1 = request prepare, bit 2 = mark the target dirty. Returns 0.
    pub const BIND: u32 = 4;
    /// `08C10070`: p0 = title TLS pointer (`TLS + 0x1340`). Returns 0.
    pub const FADE: u32 = 5;
    /// `018E484E`: p0 = stock source, p1 = stock destination, p2 = TLS pointer.
    /// Currently always refuses after resolving the engine selection.
    pub const COMPOSITE_ALTERNATE: u32 = 6;
    /// `051E23E9`: p0 = target, p1/p2 = four clear floats, p3 = clear flag.
    pub const MOVIE_BEGIN: u32 = 7;
    /// `051E2422`: p0 = target result, p1 = packed stock bind/push flags.
    pub const MOVIE_END: u32 = 8;
    /// `018E52A6`: p0 = TLS pointer, p1 = the caller's `MarkRetailOrderedUiRenderCallback`
    /// flag byte. Always refuses after decoding the post-effect gates.
    pub const ORDERED_POST: u32 = 9;
    /// `0647F6F2`: p0 = TLS pointer. Always refuses after decoding the QR record.
    pub const QR_DRAW: u32 = 10;
    /// Absent-context frontiers of the shared post passes: p0 = TLS pointer,
    /// p1 = the gate's ELF VA (see `absent_frontier`). Always refuses.
    pub const ABSENT_CONTEXT: u32 = 11;
    /// Regular fade callback: inspect the scope flag; the stock caller owns the push.
    pub const FADE_PEEK_DIRTY: u32 = 12;
    /// Regular fade callback: mark the already selected attachment's scope dirty.
    pub const FADE_MARK_DIRTY: u32 = 13;
    /// Deferred W3 frontier: log ELF site (p0) and requested mode byte (p1) before UD2.
    pub const STOP_STARTUP_CALLBACK: u32 = 14;
}

use sv_frame::renderer_context::{Bound, ThreadRenderState, with_thread_render_state};
pub(super) use sv_frame::renderer_context::BoundSource;

fn active_frame() -> Result<FrameGeneration> {
    WORKER_CONTEXT.with_borrow(|context| {
        let (owner, _) = context.binding.context("missing renderer binding")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_ref()
            .context("missing renderer frame")?;
        let active = frame.commands.active().context("no active recording")?;
        ensure!(frame.owner == owner, "frame belongs to another renderer");
        Ok(active.key())
    })
}

fn with_state<T>(work: impl FnOnce(&mut ThreadRenderState) -> Result<T>) -> Result<T> {
    let frame = active_frame()?;
    with_thread_render_state(|state| {
        let thread = std::thread::current().id();
        ensure!(
            state.thread.is_none_or(|owner| owner == thread),
            "native thread render state moved between threads"
        );
        state.thread = Some(thread);
        state.reset_for(frame)?;
        work(state)
    })
}

/// The native binding the thread's absent legacy context would hold at
/// `+0x124D0`/`+0x12510` (colour, depth), for draws that target it.
#[allow(dead_code, reason = "r106: draws use effective_bound_target")]
pub(super) fn bound_target() -> Result<(usize, usize)> {
    with_state(|state| Ok((state.bound.color, state.bound.depth)))
}

/// r106: the target the absent context holds for a draw, given the regular
/// pass selection (colour title, depth title or 0): an explicit rebind on this
/// thread in this frame wins; otherwise the selection itself.
pub(super) fn effective_bound_target(pass_color: usize, pass_depth: usize) -> Result<((usize, usize), BoundSource)> {
    with_state(|state| Ok(state.effective(pass_color, pass_depth)))
}

/// Windows TLS pointer is `TLS + 0x1340`; `TLS-0x28` is the legacy context.
unsafe fn context_absent(tls: *const u8) -> Result<()> {
    ensure!(!tls.is_null(), "missing title TLS");
    ensure!(
        unsafe { tls.sub(0x28).cast::<usize>().read_unaligned() } == 0,
        "a live legacy thread context exists"
    );
    Ok(())
}

/// # Safety
/// Byte-checked thunks call this with the exact stock-site operands. `image`
/// is the mapped retail image. `p0..p3` are documented per [`op`]. The result is
/// 0/1 for success (see each operation) or 2 for a refusal, which the thunk
/// turns into the focused trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_thread_render_state(
    image: *const u8,
    operation: u32,
    p0: usize,
    p1: usize,
    p2: usize,
    p3: usize,
) -> u32 {
    effect_bridge_result("native thread render state", || {
        ensure!(!image.is_null(), "missing image");
        unsafe { dispatch(image, operation, [p0, p1, p2, p3]) }
    })
    .unwrap_or(2)
}

pub(super) unsafe fn dispatch(image: *const u8, operation: u32, p: [usize; 4]) -> Result<u32> {
    match operation {
        op::RANGE => unsafe { switch_ordered_range(image, p[0]) },
        op::MOVIE_BEGIN => unsafe { begin_wrapped_movie(image, p) },
        op::MOVIE_END => with_state(|state| {
            let Some((target, pushed)) = state.wrapped_movie else {
                // +34 may become 1 during the original no-begin path; that
                // path passes the zero target and metadata 0x100.
                ensure!(p[0] == 0 && p[1] == 0x100, "wrapped movie end has no matching begin");
                state.take_dirty();
                return Ok(0);
            };
            ensure!(target == p[0] && (0x100 | usize::from(pushed)) == p[1],
                "wrapped movie restore does not match the selected target/push");
            state.take_dirty();
            if pushed {
                state.pop()?;
            }
            state.wrapped_movie = None;
            Ok(0)
        }),
        op::TAKE_DIRTY => with_state(|state| Ok(u32::from(state.take_dirty()))),
        op::FADE_PEEK_DIRTY => with_state(|state| Ok(u32::from(state.dirty))),
        op::FADE_MARK_DIRTY => with_state(|state| {
            state.dirty = true;
            Ok(0)
        }),
        op::STOP_STARTUP_CALLBACK => {
            sv_core::startup_guard_log::observe_once(
                "startup callback 05309A50 absent context",
                p[1] as u64,
                || format!(
                    "RenderRetailStartupCallback: site={:08X} callback_mode={} (requested AL byte); W3 native target/state/clear/finish unavailable; stopping before context access",
                    p[0], p[1],
                ),
            );
            Ok(2)
        }
        op::PEEK_PUSH => with_state(|state| {
            let dirty = state.dirty;
            if dirty {
                state.push();
            }
            Ok(u32::from(dirty))
        }),
        op::POP => with_state(|state| state.pop().map(|()| 0)),
        op::BIND => {
            let color = if p[2] & 1 != 0 && p[0] != 0 {
                unsafe { (p[0] as *const usize).read_unaligned() }
            } else {
                0
            };
            with_state(|state| {
                state.bind(color, p[1], p[2] & 4 != 0);
                Ok(0)
            })
        }
        op::FADE => {
            unsafe { record_fade(image, p[0] as *const u8) }
        }
        op::COMPOSITE_ALTERNATE => {
            unsafe { context_absent(p[2] as *const u8)? };
            unsafe { refuse_alternate_composite(image, p[0], p[1], p[2] as *const u8) }
        }
        op::ORDERED_POST => {
            unsafe { context_absent(p[0] as *const u8)? };
            unsafe { refuse_ordered_post(image, p[1] as *const u8) }
        }
        op::QR_DRAW => {
            unsafe { context_absent(p[0] as *const u8)? };
            unsafe { refuse_qr_draw(image) }
        }
        op::ABSENT_CONTEXT => {
            unsafe { context_absent(p[0] as *const u8)? };
            let (pass, sites) = absent_frontier(p[1]).context("unknown absent-context gate")?;
            bail!(
                "{pass} needs the legacy context (TLS-0x28 absent; stock faults at {:#010x}). Stock sites it \
                 dominates: {sites}. No native pass owns its inputs yet",
                p[1]
            )
        }
        _ => bail!("unknown thread render state operation {operation}"),
    }
}

// ---------------------------------------------------------------------------
// Verified absent-context frontiers of the ordered post pass.
// ---------------------------------------------------------------------------

fn qr_records() -> usize {
    sv_core::sym!("QrResourcesRequestsRva")
} // two records of 1966 u16 words, selected by QR_SELECTOR
const QR_RECORD_BYTES: usize = 1966 * 2;
fn qr_selector() -> usize {
    sv_core::sym!("QrResourcesRequestSelectorRva")
} // u32, 0/1; 0647F440 reads record 1 - selector
fn post_bank() -> usize {
    sv_core::sym!("UiCompositePostBank")
}
const POST_BANK_STRIDE: usize = 73296;
fn post_bank_index() -> usize {
    sv_core::sym!("RetailRenderThreadBufferIndex")
} // i32 render-thread buffer index, high half of qword E6B6FE8

/// Gate bits of the ordered-UI post flag byte (`018E4CB0`), named by the stock
/// bank offsets that set them. Bit 2's own derivation (`018E4F50..4F75`) is
/// three positive floats and `(+10DF0 << 2) ^ 4`; it is listed as the
/// `+1D38/+1D3C` group by the first float pair only.
pub(crate) fn post_flag_names(flags: u8) -> Vec<&'static str> {
    const NAMES: [&str; 7] = [
        "bit0 effect strengths +1414/+1524/+1634/+1744/+1854 (RecordPostFxComposite arm)",
        "bit1 +1A50 or +1BCC",
        "bit2 +1D38/+1D3C group",
        "bit3 +10C90 > 0",
        "bit4 +1F90",
        "bit5 +2020 == 1 with +2054",
        "bit6 +404",
    ];
    NAMES.iter().enumerate().filter(|(bit, _)| flags & (1 << bit) != 0).map(|(_, n)| *n).collect()
}

/// Gate VA -> (stock pass, dominated sites). Every gate was verified in the
/// private IDA CFG as dominating the listed sites, with the context used
/// without a null test on all paths to them (r66 w2a2).
pub(crate) fn absent_frontier(gate: usize) -> Option<(&'static str, &'static str)> {
    Some(match gate {
        candidate if candidate == sv_core::sym!("UiCompositeSitesSite21") => (
            "footage rectangle 06495670 (binds color/depth via 011EBD40/011EB9D0, writes +123B2/+1222C/+12124)",
            "06495776 access 83 of the footage source, 06495879 three stride-24 vertices via 000FC310",
        ),
        candidate if candidate == sv_core::sym!("UiCompositeSitesSite22") => (
            "TurbulentDisplace pass 062BA480 (reads +12228/+12210/+12218 of the context)",
            "062BA667 access 83, 062BA944 DrawAuto(3), 062BAB9B rollover",
        ),
        candidate if candidate == sv_core::sym!("UiCompositeSitesSite23") => (
            "TurbulentDisplace constants 062BABE0",
            "062BAD58 PublishTransientShaderConstantRecord of 0x50 bytes (reads ctx+12620)",
        ),
        candidate if candidate == sv_core::sym!("UiCompositeSitesSite24") => (
            "fullscreen postfx with constants 062A8B60 (reads +12210/+12218)",
            "062A8D21 PublishTransientShaderConstantRecord of 32 bytes",
        ),
        candidate if candidate == sv_core::sym!("UiCompositeSitesSite25") => (
            "RecordPostFxComposite 06493D50 input reference",
            "064941E3 access 83 of the footage input",
        ),
        candidate if candidate == sv_core::sym!("UiCompositeSitesSite26") => (
            "RecordPostFxComposite 06493D50 constants",
            "06494B78 PublishTransientShaderConstantRecord of 0x1C0 bytes",
        ),
        _ => return None,
    })
}

unsafe fn refuse_ordered_post(image: *const u8, flags: *const u8) -> Result<u32> {
    ensure!(!flags.is_null(), "missing ordered post flag byte");
    let flags = unsafe { flags.read() };
    let named = post_flag_names(flags);
    let index = unsafe { image.add(post_bank_index() + SHIFT).cast::<i32>().read_unaligned() };
    bail!(
        "ordered UI post composite at 018E4F80 is active (flags {flags:#04x}: {}; post bank {index}, \
         {:#x}) with no legacy context. Stock faults at 018E52A6. Every pass below it (RecordPostFxComposite \
         06493D50, footage 06495670, TurbulentDisplace 062BA480/062BABE0, fullscreen constants 062A8B60, \
         alternate composites 018E5AE3/5E24/5EE6) needs a native ordered post pass and is not lowered",
        if named.is_empty() { "none decoded".to_owned() } else { named.join("; ") },
        post_bank() + POST_BANK_STRIDE * index.max(0) as usize
    )
}

unsafe fn refuse_qr_draw(image: *const u8) -> Result<u32> {
    let selector = unsafe { image.add(qr_selector() + SHIFT).cast::<u32>().read_unaligned() } & 1;
    let record = qr_records() + QR_RECORD_BYTES * (1 - selector as usize);
    let (enabled, published) = unsafe {
        (image.add(record + SHIFT).read(), image.add(record + SHIFT + 1).read())
    };
    bail!(
        "QR draw 0647F440 was requested (record {record:#x}: enabled {enabled}, published {published}) \
         with no legacy context. Stock faults when it loads TLS-0x28 at 0647F6F2. The qr_code pass \
         (access 83 at 0647F7CE, constant publication at 0647F8E7, DrawAuto 3) is not lowered"
    )
}

/// `018E5027` starts B8; `018E58EA` ends it before the B9 effect selection.
/// The absent guest context cannot own the stock grouped list or DCB span.
/// Both native ranges share one recording. Preserve its backing leases and
/// make the prior range's GPU writes visible to the successor; neither a
/// logical range change nor this dependency is a GPU completion receipt.
unsafe fn switch_ordered_range(image: *const u8, range: usize) -> Result<u32> {
    let (tls, ctx) = unsafe { guest_thread_context(image as usize) };
    ensure!(ctx == 0, "ordered range requires the absent title context");
    with_state(|state| {
        let close_b8 = match range {
            0xb8 => false,
            0xb9 if state.range == Some(0xb8) => true,
            0xb9 => bail!("B9 without its B8 predecessor"),
            _ => bail!("unrecognized ordered UI range {range:#x}"),
        };
        let key = state.frame.context("missing ordered range generation")?;
        // Render scopes are synchronous under the worker's mutable borrow;
        // a nested call must not emit a barrier into one of those scopes.
        // r72: the worker frame check and barrier run in the arena UI host (UI never names WORKER_CONTEXT).
        super::super::startup_ui_host::ordered_range_barrier(image as usize, tls, key, close_b8)?;
        state.range = Some(range as u32);
        Ok(0)
    })
}

// ---------------------------------------------------------------------------
// 018E484E: engine selection, then a precise refusal.
// ---------------------------------------------------------------------------

/// Engine choice at `018E4832..018E48B5`, from the live guest globals only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AlternateSource {
    /// `RendererAlternateOutputTargetArray[RendererSelectedOutputIndex]`
    /// when the secondary output is enabled. Unreachable at `018E484E`.
    SecondaryArray(u32),
    /// `BF1A5C0`, the selected scene color.
    SceneColor(usize),
    Null,
}

pub(crate) fn alternate_source(
    secondary: bool,
    scene_valid: bool,
    transient_flag: u8,
    transient_mode: u8,
    scene_color: usize,
    index: u32,
) -> AlternateSource {
    if secondary {
        AlternateSource::SecondaryArray(index)
    } else if scene_valid && (transient_flag != 1 || transient_mode == 1) {
        AlternateSource::SceneColor(scene_color)
    } else {
        AlternateSource::Null
    }
}

unsafe fn refuse_alternate_composite(
    image: *const u8,
    stock_source: usize,
    stock_destination: usize,
    tls: *const u8,
) -> Result<u32> {
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    let word = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    ensure!(
        unsafe { regular_frame_admitted(image) },
        "alternate composite outside an admitted regular frame"
    );
    // Native admission is deliberately narrower than the stock call site:
    // only the primary-route HDR case with no secondary output is diagnosed here.
    ensure!(
        byte(hdr_output()) & 1 == 1 && byte(secondary_output()) & 1 == 0,
        "018E484E reached without the HDR output flag"
    );
    ensure!(
        stock_destination == 0,
        "alternate composite supplies a destination"
    );
    let source = alternate_source(
        false,
        byte(scene_color_valid()) == 1,
        byte(transient_flag()),
        byte(transient_mode()),
        qword(scene_color()),
        word(selected_output_index()),
    );
    ensure!(
        source == AlternateSource::SceneColor(stock_source),
        "stock composite source {stock_source:#x} disagrees with the engine selection {source:?}"
    );
    // Destination selection at 02F5F23C..02F5F264: HDR flag and transient mode
    // choose the scene-mode color when TLS-0x418 is set, else the primary table.
    let scene_mode_slot = unsafe { tls.sub(0x418).cast::<usize>().read_unaligned() };
    let destination = if byte(transient_mode()) == 1 && scene_mode_slot != 0 {
        "scene-mode selected color"
    } else {
        "primary lease by title slot"
    };
    let _ = alternate_output_array();
    bail!(
        "HDR composite at 018E484E is not lowered: source {stock_source:#x} -> {destination}; \
         late-im selector 5 is CS_BLIT_UI_SDR_TO_BACKBUFFER (technique 28, pass 28, VS 0:4, \
         PS 1:23, side 36) and its pixel program needs a lowering and HDR payload plumbing"
    )
}

// 051E23E9 keeps the renderer's original wrapper and target identity. Only
// the existing offscreen color lease can be rebound without changing where
// the subsequent ordinary Scaleform draw records. A distinct movie-layer
// target or depth configuration needs its own draw-time lease publication.
pub(super) unsafe fn begin_wrapped_movie(image: *const u8, p: [usize; 4]) -> Result<u32> {
    let [target, rg, ba, flags] = p;
    with_state(|state| {
        ensure!(state.wrapped_movie.is_none(), "nested wrapped movie binding");
        Ok(())
    })?;
    if target != 0 {
        ensure!(unsafe { crate::startup_frame_admission::output_frame_admitted(image) }, "wrapped movie outside the regular frame");
        let clear = flags & 1 != 0 && [sv_core::sym!("UiCompositeWrappedMovieClearGate0E799700"), sv_core::sym!("UiCompositeWrappedMovieClearGate0E7586B2"), sv_core::sym!("UiCompositeWrappedMovieClearGate0E799701")]
            .into_iter().all(|va| unsafe { image.add(va + SHIFT).read() == 0 });
        with_startup_device(|_, _, device| {
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context.first_frame.as_mut().context("missing movie frame")?;
                let active = frame.commands.active().context("no active movie recording")?;
                let pass = frame.regular_pass.as_mut().context("missing movie pass")?;
                let ui = frame.regular_ui.as_ref().context("missing regular UI owner")?;
                ensure!(ui.frame == active.key() && ui.frame == pass.frame
                    && !ui.restored && ui.output.is_some() && !pass.color_is_primary
                    && pass.depth.is_none(), "wrapped movie does not own the active color-only UI pass");
                pass.validate_rebind(&frame.commands, target, 0)?;
                let (lease, access) = pass.color.as_mut().context("missing movie color lease")?;
                let color = lease.binding();
                ensure!(color.title == target
                    && access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    "wrapped movie target is not the selected native UI attachment");
                if clear {
                    ensure!(color.format == vk::Format::R8G8B8A8_UNORM
                        && color.range.layer_count == 1 && color.range.level_count == 1,
                        "unsupported wrapped movie clear attachment");
                    let floats = [rg as u32, (rg >> 32) as u32, ba as u32, (ba >> 32) as u32]
                        .map(f32::from_bits);
                    ensure!(floats.iter().all(|v| v.is_finite()), "nonfinite wrapped movie clear");
                    let next = AttachmentAccess {
                        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                        access: vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                    };
                    let attachment = rendering_attachment(*color.view, next.layout)
                        .load_op(vk::AttachmentLoadOp::CLEAR)
                        .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: floats } });
                    let scope = vk::RenderingInfo::default()
                        .layer_count(1)
                        .render_area(vk::Rect2D::default().extent(color.extent))
                        .color_attachments(std::slice::from_ref(&attachment));
                    unsafe { record_load_scope(device, active.command_buffer(),
                        &[reuse_attachment(*color.image, color.range, *access, next)], &scope,
                        || Ok(()))?; }
                    *access = next;
                }
                Ok(())
            })
        })?;
    }
    with_state(|state| {
        let pushed = state.dirty;
        if pushed {
            state.push();
        }
        state.bind(target, 0, true);
        state.wrapped_movie = Some((target, pushed));
        Ok(u32::from(pushed))
    })
}

// ---------------------------------------------------------------------------
// 08C10070: full-target fade rectangle.
// ---------------------------------------------------------------------------

/// Stock `08C10070` entry gate: no work unless the fade value is positive.
fn fade_alpha(fade: f32) -> Option<u8> {
    // ucomiss/jbe: NaN and values <= 0 return before any state is touched.
    (fade > 0.0).then(|| (fade * 255.0 + 0.5) as i32 as u32 as u8)
}

/// Four corners of the whole target in clip space, as a triangle strip. The
/// remaining records repeat the last corner: the extra strip triangles are
/// degenerate and rasterize nothing (the shared pipeline draws a fixed eight).
fn fade_vertices(rgb: u32, alpha: u8) -> [u8; PROGRESS_VERTEX_BYTES] {
    let rgba = (rgb & 0x00FF_FFFF) | (u32::from(alpha) << 24);
    let corners = [[-1.0f32, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
    let mut bytes = [0u8; PROGRESS_VERTEX_BYTES];
    for index in 0..PROGRESS_VERTEX_COUNT as usize {
        let [x, y] = corners[index.min(3)];
        let record = &mut bytes[index * 24..(index + 1) * 24];
        record[0..4].copy_from_slice(&x.to_le_bytes());
        record[4..8].copy_from_slice(&y.to_le_bytes());
        // z = 0 (stock writes zero at +8), color at +12, unused uv at +16.
        record[12..16].copy_from_slice(&rgba.to_le_bytes());
    }
    bytes
}

fn identity_transforms() -> ProgressTransforms {
    let mut a = [0u8; 64];
    for diagonal in 0..4 {
        a[(diagonal * 5) * 4..(diagonal * 5) * 4 + 4].copy_from_slice(&1.0f32.to_le_bytes());
    }
    ProgressTransforms { a, b: a }
}

/// SRC_ALPHA / ONE_MINUS_SRC_ALPHA colour and ONE / ZERO alpha, the recipe
/// the map warmup registers for this rectangle (`09C82920`, `09C961E8`).
pub(crate) fn fade_pipeline_state(
    attachment: &[vk::PipelineColorBlendAttachmentState; 1],
) -> vk::PipelineColorBlendStateCreateInfo<'_> {
    vk::PipelineColorBlendStateCreateInfo::default().attachments(attachment)
}

pub(crate) fn fade_blend_attachment() -> vk::PipelineColorBlendAttachmentState {
    vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)
}

pub(crate) fn build_fade_pipeline(
    device: &Device,
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    format: vk::Format,
) -> Result<ProgressPipeline> {
    if crate::startup_witness_trace::enabled() && crate::startup_witness_trace::first("fade_pipeline_format", format.as_raw() as u64) {
        crate::startup_witness_trace::emit("g11", 0, "fade_pipeline_format", format_args!("format={format:?}"));
    }
    let attachment = [fade_blend_attachment()];
    let blend = fade_pipeline_state(&attachment);
    // Raster preset 1: fill, no culling, no depth clamp (startup_output RETAIL_RASTER_DEFAULTS[1]).
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    // r51-s9: ProgressPipeline lowers im/default_pos_cpv by hand (sv-frame);
    // keep the build site on the shared sv-shader sample-contract rule.
    crate::startup_sv_pixel_binding::check_rasterization(
        &[crate::startup_sv_pixel_binding::ShaderOrigin::Hand("startup_callback_render::lower_program")],
        multisample.rasterization_samples,
    )?;
    unsafe {
        ProgressPipeline::new(
            device,
            readiness,
            &ProgressState {
                color_format: format,
                raster,
                multisample,
                blend,
            },
        )
    }
}

struct FadeBacking {
    _pipeline: Arc<ProgressPipeline>,
    _vertices: OwnedBuffer,
}

static FADE_PIPELINE: Mutex<Option<(vk::Device, Arc<ProgressPipeline>)>> = Mutex::new(None);

/// Build the fade pipeline before the first frame records it. The fade target
/// is statically the selected RGBA8 single-sample scene color (the recorder
/// refuses anything else), so the pipeline's only varying input is known.
/// Idempotent per device.
pub(crate) fn prebuild_fade_pipeline(
    device: &Device,
    readiness: &crate::startup_effect_readiness::EffectReadiness,
) -> Result<()> {
    let mut cache = FADE_PIPELINE
        .lock()
        .map_err(|_| anyhow::anyhow!("fade pipeline cache poisoned"))?;
    if cache.as_ref().is_none_or(|(owner, _)| *owner != device.handle()) {
        *cache = Some((
            device.handle(),
            Arc::new(build_fade_pipeline(device, readiness, vk::Format::R8G8B8A8_UNORM)?),
        ));
    }
    Ok(())
}

/// Record one fade rectangle into the already-open load/store scope's color.
///
/// # Safety
/// Outside rendering on `frame`; `image`/`view` are the single-sample RGBA8
/// color whose tracked access is `access`. The returned backing must be kept
/// until the frame's fence (or reset).
pub(crate) unsafe fn record_fade_quad(
    device: &Device,
    pipeline: &ProgressPipeline,
    frame: RecordingFrame,
    image: vk::Image,
    view: vk::ImageView,
    range: vk::ImageSubresourceRange,
    extent: vk::Extent2D,
    access: &mut AttachmentAccess,
    vertices: ProgressVertices,
    viewport: vk::Viewport,
    scissor: vk::Rect2D,
) -> Result<()> {
    let next = AttachmentAccess {
        layout: access.layout,
        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
    };
    ensure!(
        access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        "fade color is not an attachment"
    );
    let attachment = [rendering_attachment(view, next.layout)];
    let scope = vk::RenderingInfo::default()
        .layer_count(1)
        .render_area(vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent,
        })
        .color_attachments(&attachment);
    unsafe {
        record_load_scope(
            device,
            frame.command_buffer(),
            &[reuse_attachment(image, range, *access, next)],
            &scope,
            || pipeline.record(frame, vertices, &identity_transforms(), viewport, scissor),
        )?;
    }
    *access = next;
    Ok(())
}

unsafe fn record_fade(image: *const u8, tls: *const u8) -> Result<u32> {
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    ensure!(!tls.is_null(), "missing title TLS for fade");
    let ctx = unsafe { tls.sub(0x28).cast::<usize>().read_unaligned() };
    let scene = unsafe { image.add(scene_color() + SHIFT).cast::<usize>().read_unaligned() };
    let bound = if ctx != 0 {
        // A live title context can target the same engine view recorded natively.
        // Replay foreign frames and targets; do not infer native admission from TLS alone.
        if !unsafe { crate::startup_frame_admission::output_frame_admitted(image) }
            || !WORKER_CONTEXT.with_borrow(|worker| worker.first_frame.as_ref().is_some_and(|frame| {
                frame.commands.active().is_some_and(|recording| {
                    frame.regular_ui.as_ref().is_some_and(|ui| ui.frame == recording.key() && !ui.restored)
                })
            }))
        {
            return Ok(1);
        }
        let slot = |offset| unsafe { ((ctx + offset) as *const usize).read_unaligned() };
        let count = unsafe { ((ctx + 0x1251C) as *const u32).read_unaligned() };
        let bound = Bound { color: slot(0x124D0), depth: slot(0x12510), explicit: true };
        if scene == 0 || count != 1 || bound.color != scene || bound.depth != 0 {
            return Ok(1);
        }
        bound
    } else {
        ensure!(unsafe { crate::startup_frame_admission::output_frame_admitted(image) }, "fade outside an admitted regular frame");
        with_state(|state| Ok(state.bound))?
    };
    let fade = f32::from_bits(qword(fade_value()));
    let Some(alpha) = fade_alpha(fade) else {
        return Ok(0); // stock: jbe 08C10CC4, nothing drawn or touched
    };
    let state = qword(fade_state());
    let blend_id = (state >> 16) as u16;
    ensure!(
        blend_id != FADE_INIT_BLEND_ID,
        "fade blend id {blend_id:#06x} was never registered by the map warmup"
    );
    ensure!(
        bound.color != 0 && bound.depth == 0 && bound.color == scene,
        "fade target {:#x} is not the engine's selected scene color {scene:#x}",
        bound.color
    );
    let rgb = qword(fade_rgb());

    let memory = with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
    })?;
    let readiness = with_effect_view(false, |view| {
        let effects = view
            .effects
            .as_ref()
            .context("missing mounted effects")?;
        ensure!(
            effects.renderer == view.owner,
            "effects belong to another renderer"
        );
        Ok(Arc::clone(&effects.readiness))
    })?;
    with_startup_device(|_, _, device| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context.first_frame.as_mut().context("missing fade frame")?;
            let recording = frame.commands.active().context("no active recording")?;
            let scissor = frame.pending_scissor;
            let pass = frame
                .regular_pass
                .as_mut()
                .context("missing selected pass")?;
            let ui = frame.regular_ui.as_ref().context("missing regular UI")?;
            ensure!(
                ui.frame == recording.key()
                    && ui.frame == pass.frame
                    && !ui.restored
                    && ui.output.is_some()
                    && !pass.color_is_primary,
                "fade is outside the ordinary pre-restore UI pass"
            );
            let (target, access) = pass.color.as_mut().context("missing fade color")?;
            let binding = target.binding();
            ensure!(
                binding.title == bound.color
                    && binding.format == vk::Format::R8G8B8A8_UNORM
                    && binding.samples == vk::SampleCountFlags::TYPE_1,
                "fade bound color is not the selected RGBA8 target"
            );
            let (viewport, scissor) = ui_rectangles(
                [
                    0.0,
                    0.0,
                    binding.extent.width as f32,
                    binding.extent.height as f32,
                    0.0,
                    1.0,
                ],
                [
                    scissor.offset.x,
                    scissor.offset.y,
                    i32::try_from(scissor.extent.width)?,
                    i32::try_from(scissor.extent.height)?,
                ],
                binding.extent,
                vk::Rect2D {
                    offset: vk::Offset2D::default(),
                    extent: binding.extent,
                },
            )?;
            let pipeline = {
                let mut cache = FADE_PIPELINE
                    .lock()
                    .map_err(|_| anyhow::anyhow!("fade pipeline cache poisoned"))?;
                if cache
                    .as_ref()
                    .is_none_or(|(owner, _)| *owner != device.handle())
                {
                    *cache = Some((
                        device.handle(),
                        Arc::new(build_fade_pipeline(device, &readiness, binding.format)?),
                    ));
                }
                Arc::clone(&cache.as_ref().expect("fade pipeline").1)
            };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    PROGRESS_VERTEX_BYTES as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?
            };
            unsafe { buffer.write_full(&fade_vertices(rgb, alpha))? };
            let slice = ProgressVertices {
                buffer: buffer.handle(),
                offset: 0,
                size: PROGRESS_VERTEX_BYTES as u64,
            };
            unsafe {
                record_fade_quad(
                    device,
                    &pipeline,
                    recording,
                    *binding.image,
                    *binding.view,
                    binding.range,
                    binding.extent,
                    access,
                    slice,
                    viewport,
                    scissor,
                )?;
            }
            // Stock 08C10070 ends with the legacy target marked dirty by its caller;
            // the native binding already is, and the vertex buffer lives to the fence.
            frame.commands.retain(
                recording.key(),
                Arc::new(FadeBacking {
                    _pipeline: pipeline,
                    _vertices: buffer,
                }),
            )?;
            Ok(())
        })
    })?;
    Ok(0)
}

// ---------------------------------------------------------------------------
// AD5b: the same 08C10070 fade inside the native job 30 (02DA4F70 step 8).
// ---------------------------------------------------------------------------

/// The scene attachment 7 colour (`[0BF1A5C0]`, producer `04238DFD`) the job-30 fade draws
/// into, resolved by record identity. Only attachments of the keyed factory are served: the
/// attachment view of `sv_prim::startup_prim_keyedtarget::color_attachment` (never its sampled
/// view), one mip, one layer, 2D.
pub(crate) fn job30_fade_attachment(binding: &crate::startup_reader_chokes::NativeBinding) -> Result<vk::Extent2D> {
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    let NativeBinding::Image { role, image, view, format, extent, usage, range, .. } = binding else {
        bail!("job-30 fade colour is a buffer binding")
    };
    ensure!(
        *role == ImageRole::Color
            && *image != vk::Image::null()
            && *view != vk::ImageView::null()
            && usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1
            && extent.depth == 1
            && extent.width != 0
            && extent.height != 0
            && *format != vk::Format::UNDEFINED,
        "job-30 fade colour {binding:?} is not a single-plane 2D colour attachment"
    );
    Ok(vk::Extent2D { width: extent.width, height: extent.height })
}

/// Per-device, per-format pipeline of the job-30 fade (same program and state as the regular
/// fade, `build_fade_pipeline`; the regular cache is left untouched).
static JOB30_FADE_PIPELINE: Mutex<Option<(vk::Device, vk::Format, Arc<ProgressPipeline>)>> = Mutex::new(None);

/// `RetailFadeDraw 08C10070` reached from `sub_5251F00` inside the native job 30: the
/// draw block `05251F70` selects `v509` as colour with no depth, so `colour` is the
/// scene attachment 7 engine record the step-4 selection resolved (`job30_ui`). Same
/// vertices, blend, raster and program as `record_fade`; the target is the keyed attachment
/// view of that record, recorded on the job's frame recording
/// (`native_mainview::services::with_job_recording`) with LOAD/STORE and the shared reader
/// image tracker for its barriers (`drain_first_init_of`, `begin_color_image_attachment`:
/// the STORE -> LOAD/write dependency or the layout transition from the tracked state).
/// The context scissor has no native owner in a job: the full target is used (logged once).
/// Returns false when stock draws nothing (fade alpha <= 0 or NaN, `jbe 08C10CC4`).
///
/// # Safety
/// `image` is the mapped retail image; called on the renderer worker inside a native render job.
pub(crate) unsafe fn record_job30_fade(image: *const u8, colour: usize) -> Result<bool> {
    let dword = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    ensure!(!image.is_null() && colour != 0, "job-30 fade without an image or a colour record");
    let fade = f32::from_bits(dword(fade_value()));
    let Some(alpha) = fade_alpha(fade) else {
        return Ok(false);
    };
    let blend_id = (dword(fade_state()) >> 16) as u16;
    ensure!(blend_id != FADE_INIT_BLEND_ID, "fade blend id {blend_id:#06x} was never registered by the map warmup");
    let rgb = dword(fade_rgb());

    // The record keys scene attachment 7 (skylinevice_adopt_scene_attachment); its backing
    // `[record+8]` keys the keyedtarget publication with the attachment view.
    let backing = unsafe { (colour as *const usize).add(1).read_unaligned() };
    {
        let owners = sv_frame::startup_scene_registry::SCENE_ATTACHMENTS
            .lock()
            .ok()
            .context("scene attachment lock poisoned")?;
        let adopted = owners[7].as_ref().map(|owner| owner.target.binding().title);
        ensure!(
            adopted == Some(colour),
            "job-30 fade colour {colour:#x} is not scene attachment 7 (adopted {adopted:#x?})"
        );
    }
    let binding = sv_prim::startup_prim_keyedtarget::color_attachment(image.addr(), backing, colour)?
        .with_context(|| format!("job-30 fade colour {colour:#x} (backing {backing:#x}) has no keyed colour attachment"))?;
    let extent = job30_fade_attachment(&binding)?;
    let crate::startup_reader_chokes::NativeBinding::Image { image: vk_image, view, format, .. } = &binding else {
        unreachable!()
    };
    let (vk_image, view, format) = (*vk_image, *view, *format);
    sv_core::startup_guard_log::observe_once("job 30 fade scissor", 0, || {
        "SkylineVice job 30 fade (08C10070): the context scissor has no native owner inside the job; the full \
         target rectangle is used"
            .to_string()
    });
    let full = vk::Rect2D { offset: vk::Offset2D::default(), extent };
    let (viewport, scissor) = ui_rectangles(
        [0.0, 0.0, extent.width as f32, extent.height as f32, 0.0, 1.0],
        [0, 0, i32::try_from(extent.width)?, i32::try_from(extent.height)?],
        extent,
        full,
    )?;

    let memory = with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
    })?;
    let readiness = with_effect_view(false, |view| {
        let effects = view.effects.as_ref().context("missing mounted effects")?;
        ensure!(effects.renderer == view.owner, "effects belong to another renderer");
        Ok(Arc::clone(&effects.readiness))
    })?;
    // The job's segments are the regular frame owner's active recording (services.rs).
    let frame = WORKER_CONTEXT.with_borrow(|context| {
        context
            .first_frame
            .as_ref()
            .and_then(|frame| frame.commands.active())
            .context("job-30 fade without an active frame recording")
    })?;
    with_startup_device(|_, _, device| {
        let pipeline = {
            let mut cache = JOB30_FADE_PIPELINE.lock().map_err(|_| anyhow::anyhow!("job-30 fade pipeline cache poisoned"))?;
            if cache.as_ref().is_none_or(|(owner, cached, _)| *owner != device.handle() || *cached != format) {
                *cache = Some((device.handle(), format, Arc::new(build_fade_pipeline(device, &readiness, format)?)));
            }
            Arc::clone(&cache.as_ref().expect("job-30 fade pipeline").2)
        };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                PROGRESS_VERTEX_BYTES as u64,
                vk::BufferUsageFlags::VERTEX_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?
        };
        unsafe { buffer.write_full(&fade_vertices(rgb, alpha))? };
        let slice = ProgressVertices { buffer: buffer.handle(), offset: 0, size: PROGRESS_VERTEX_BYTES as u64 };
        let backing: crate::startup_reader_chokes::Lease = Arc::new(FadeBacking { _pipeline: Arc::clone(&pipeline), _vertices: buffer });
        crate::native_mainview::services::with_job_recording(&mut |rec| {
            ensure!(
                rec.key == Some(frame.key()) && rec.command == frame.command_buffer() && rec.dynamic_rendering,
                "job-30 fade recording is not the active frame recording"
            );
            (rec.retain)(Arc::clone(&backing))?;
            crate::startup_reader_chokes::drain_first_init_of(rec, image.addr(), vk_image)?;
            crate::startup_reader_chokes::begin_color_image_attachment(rec, image.addr(), &binding)?;
            let attachment = [rendering_attachment(view, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
            let scope = vk::RenderingInfo::default().layer_count(1).render_area(full).color_attachments(&attachment);
            // The barrier was recorded by the tracker above; the scope opens with none.
            unsafe { record_load_scope(rec.device, rec.command, &[], &scope, || pipeline.record(frame, slice, &identity_transforms(), viewport, scissor)) }
        })?;
        Ok(())
    })?;
    if sv_core::svtrace::on() {
        sv_core::svtrace::emit("native.draw", |e| {
            e.site(0x08c1_0070)
                .owner("ui.job30_fade")
                .u("count", u64::from(PROGRESS_VERTEX_COUNT))
                .u("alpha", u64::from(alpha))
                .target(colour as u64, format.as_raw(), extent.width, extent.height);
        });
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_frontier_gates_are_complete() {
        for gate in [sv_core::sym!("UiCompositeSitesSite21"), sv_core::sym!("UiCompositeSitesSite22"), sv_core::sym!("UiCompositeSitesSite23"), sv_core::sym!("UiCompositeSitesSite24"), sv_core::sym!("UiCompositeSitesSite25"), sv_core::sym!("UiCompositeSitesSite26")] {
            assert!(absent_frontier(gate).is_some(), "{gate:#x}");
        }
        assert!(absent_frontier(sv_core::sym!("UiCompositeSitesSite19")).is_none());
    }

    #[test]
    fn post_flag_names_follow_the_stock_gate_bits() {
        assert!(post_flag_names(0).is_empty());
        assert_eq!(post_flag_names(0x01).len(), 1);
        assert_eq!(post_flag_names(0x7f).len(), 7);
        assert!(post_flag_names(0x08)[0].contains("+10C90"));
    }

    #[test]
    fn push_pop_restores_binding_and_flag() {
        let mut state = ThreadRenderState::default();
        state.bind(0x10, 0, true);
        assert!(state.dirty);
        state.push(); // 0648E6C0 clears the flag and saves the old one
        assert!(!state.dirty);
        state.bind(0x20, 0, true);
        state.pop().unwrap(); // 011DA9C0
        assert_eq!(
            state.bound,
            Bound {
                color: 0x10,
                depth: 0,
                explicit: true,
            }
        );
        assert!(state.dirty);
        assert!(state.pop().is_err(), "restore without push must refuse");
    }

    /// r106: no rebind this frame -> the regular pass selection; an explicit
    /// bind wins; push/pop carry the flag; a frame reset clears it.
    #[test]
    fn effective_binding_follows_the_regular_selection_until_rebound() {
        let (c, d) = (0x10_0480_2ee0usize, 0x10_0427_d360usize);
        let mut state = ThreadRenderState::default();
        assert_eq!(state.effective(c, d), ((c, d), BoundSource::RegularSelection));
        // Push/pop of the never-rebound state keeps it the selection.
        state.push();
        state.bind(0x99, 0, false);
        assert_eq!(state.effective(c, d), ((0x99, 0), BoundSource::Explicit));
        state.pop().unwrap();
        assert_eq!(state.effective(c, d), ((c, d), BoundSource::RegularSelection));
        // An explicit bind (X, 0) survives a push/pop pair around another bind.
        state.bind(0x77, 0, true);
        state.push();
        state.bind(0x88, 0, true);
        state.pop().unwrap();
        assert_eq!(state.effective(c, d), ((0x77, 0), BoundSource::Explicit));
        // A frame change (reset_for -> start_frame) resets to the selection.
        state.start_frame(None);
        assert_eq!(state.effective(c, d), ((c, d), BoundSource::RegularSelection));
    }

    #[test]
    fn take_dirty_matches_inline_flag_clear() {
        let mut state = ThreadRenderState::default();
        assert!(!state.take_dirty());
        state.bind(1, 0, true);
        assert!(state.take_dirty());
        assert!(!state.take_dirty());
    }

    #[test]
    fn job30_fade_takes_only_a_single_plane_colour_attachment() {
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        use ash::vk::Handle;
        let binding = |role, usage, level_count, depth| NativeBinding::Image {
            owner: "keyedtarget",
            role,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D { width: 1920, height: 1080, depth },
            usage,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(level_count)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        };
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        assert_eq!(
            job30_fade_attachment(&binding(ImageRole::Color, usage, 1, 1)).unwrap(),
            vk::Extent2D { width: 1920, height: 1080 }
        );
        assert!(job30_fade_attachment(&binding(ImageRole::Sampled, usage, 1, 1)).is_err(), "sampled view");
        assert!(job30_fade_attachment(&binding(ImageRole::Color, vk::ImageUsageFlags::SAMPLED, 1, 1)).is_err());
        assert!(job30_fade_attachment(&binding(ImageRole::Color, usage, 2, 1)).is_err(), "one mip");
        assert!(job30_fade_attachment(&binding(ImageRole::Color, usage, 1, 2)).is_err(), "2D");
    }

    #[test]
    fn fade_gate_and_alpha_follow_stock() {
        assert_eq!(fade_alpha(0.0), None);
        assert_eq!(fade_alpha(-1.0), None);
        assert_eq!(fade_alpha(f32::NAN), None);
        assert_eq!(fade_alpha(1.0), Some(255));
        assert_eq!(fade_alpha(0.5), Some(128)); // 127.5 + 0.5 = 128.0
        assert_eq!(fade_alpha(0.001), Some(0));
    }

    #[test]
    fn fade_vertices_are_a_quad_plus_degenerate_padding() {
        let bytes = fade_vertices(0xFF_8040_20, 0x80);
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let color = |index: usize| {
            u32::from_le_bytes(bytes[index * 24 + 12..index * 24 + 16].try_into().unwrap())
        };
        assert_eq!([float(0), float(4)], [-1.0, -1.0]);
        assert_eq!([float(24), float(28)], [1.0, -1.0]);
        assert_eq!([float(48), float(52)], [-1.0, 1.0]);
        for index in 3..8 {
            assert_eq!([float(index * 24), float(index * 24 + 4)], [1.0, 1.0]);
        }
        // Only the low 24 color bits and the computed alpha are used.
        assert_eq!(color(0), 0x80_80_40_20);
    }

    #[test]
    fn alternate_source_follows_018e4832() {
        use AlternateSource::*;
        assert_eq!(alternate_source(true, true, 0, 0, 7, 3), SecondaryArray(3));
        assert_eq!(alternate_source(false, true, 0, 0, 7, 3), SceneColor(7));
        assert_eq!(alternate_source(false, true, 1, 0, 7, 3), Null);
        assert_eq!(alternate_source(false, true, 1, 1, 7, 3), SceneColor(7));
        assert_eq!(alternate_source(false, false, 0, 1, 7, 3), Null);
    }

    struct Gpu {
        instance: ash::Instance,
        device: Option<Device>,
        image: vk::Image,
        view: vk::ImageView,
        image_memory: vk::DeviceMemory,
        buffer: vk::Buffer,
        buffer_memory: vk::DeviceMemory,
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    device.destroy_buffer(self.buffer, None);
                    device.free_memory(self.buffer_memory, None);
                    device.destroy_image_view(self.view, None);
                    device.destroy_image(self.image, None);
                    device.free_memory(self.image_memory, None);
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    /// RTX fixture: the real `default_pos_cpv` pair lowered from the mounted
    /// FXDB, the real fade recorder, pixel readback. Needs
    /// SKYLINEVICE_UI_FIXTURE_FXDB (the mounted `sga_ps5_final_init.fxdb`).
    #[test]
    fn fade_rectangle_blends_and_respects_scissor_on_the_real_device() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_zero};
        use crate::startup_effect_readiness::EffectReadiness;
        let Some(path) = std::env::var_os("SKYLINEVICE_UI_FIXTURE_FXDB") else {
            eprintln!("fade fixture skipped: SKYLINEVICE_UI_FIXTURE_FXDB is not set");
            return Ok(());
        };
        let bytes = std::fs::read(path)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = decode_mode_zero(
            MountedMember {
                expected_path: name,
                opened_path: name,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?;
        let readiness = EffectReadiness::build_for_effect(Arc::new(catalog), false, "im")?;
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let mut gpu = Gpu {
                instance: entry.create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )?,
                device: None,
                image: vk::Image::null(),
                view: vk::ImageView::null(),
                image_memory: vk::DeviceMemory::null(),
                buffer: vk::Buffer::null(),
                buffer_memory: vk::DeviceMemory::null(),
            };
            let instance = &gpu.instance;
            let (physical, family) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|p| {
                    instance
                        .get_physical_device_queue_family_properties(p)
                        .iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                        .map(|family| (p, family as u32))
                })
                .context("no Vulkan graphics device")?;
            eprintln!(
                "fade Vulkan fixture: {}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()?
                    .to_string_lossy()
            );
            let mem = instance.get_physical_device_memory_properties(physical);
            let mut features = vk::PhysicalDeviceVulkan13Features::default()
                .dynamic_rendering(true)
                .synchronization2(true);
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            gpu.device = Some(
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut features),
                    None,
                )?,
            );
            let device = gpu.device.as_ref().unwrap();
            let choose = |req: vk::MemoryRequirements, flags| -> Result<_> {
                let index = (0..mem.memory_type_count)
                    .find(|&i| {
                        req.memory_type_bits & (1 << i) != 0
                            && mem.memory_types[i as usize].property_flags.contains(flags)
                    })
                    .context("fixture memory type unavailable")?;
                Ok(device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )?)
            };
            let format = vk::Format::R8G8B8A8_UNORM;
            let extent = vk::Extent2D {
                width: 3,
                height: 1,
            };
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            gpu.image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: 3,
                        height: 1,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(
                        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                    ),
                None,
            )?;
            gpu.image_memory = choose(
                device.get_image_memory_requirements(gpu.image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            device.bind_image_memory(gpu.image, gpu.image_memory, 0)?;
            gpu.view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(gpu.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(range),
                None,
            )?;
            gpu.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(12)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            gpu.buffer_memory = choose(
                device.get_buffer_memory_requirements(gpu.buffer),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(gpu.buffer, gpu.buffer_memory, 0)?;

            let pipeline = Arc::new(build_fade_pipeline(device, &readiness, format)?);
            let mut commands = crate::startup_frame_commands::FrameCommands::new(
                device,
                device.get_device_queue(family, 0),
                family,
            )?;
            let frame = commands.begin(8)?.context("fixture recording busy")?;
            let command = frame.command_buffer();
            let color = AttachmentAccess {
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access: vk::AccessFlags2::COLOR_ATTACHMENT_READ
                    | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            };
            let area = vk::Rect2D::default().extent(extent);
            // Engine-owned prior content: opaque blue.
            let init = [rendering_attachment(gpu.view, color.layout)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.0, 0.0, 1.0, 1.0],
                    },
                })];
            let init_scope = vk::RenderingInfo::default()
                .layer_count(1)
                .render_area(area)
                .color_attachments(&init);
            let undefined = AttachmentAccess {
                layout: vk::ImageLayout::UNDEFINED,
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
            };
            record_load_scope(
                device,
                command,
                &[reuse_attachment(gpu.image, range, undefined, color)],
                &init_scope,
                || Ok(()),
            )?;
            let mut access = color;
            let mut backing = Vec::new();
            for (rgb, alpha, scissor) in [
                // red at alpha 0x80 over the first two pixels
                (
                    0x0000_00FFu32,
                    0x80u8,
                    vk::Rect2D {
                        offset: vk::Offset2D { x: 0, y: 0 },
                        extent: vk::Extent2D {
                            width: 2,
                            height: 1,
                        },
                    },
                ),
                // opaque green on the last pixel only
                (
                    0x0000_FF00u32,
                    0xFFu8,
                    vk::Rect2D {
                        offset: vk::Offset2D { x: 2, y: 0 },
                        extent: vk::Extent2D {
                            width: 1,
                            height: 1,
                        },
                    },
                ),
            ] {
                let mut buffer = OwnedBuffer::allocate(
                    device,
                    &mem,
                    PROGRESS_VERTEX_BYTES as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                buffer.write_full(&fade_vertices(rgb, alpha))?;
                let slice = ProgressVertices {
                    buffer: buffer.handle(),
                    offset: 0,
                    size: PROGRESS_VERTEX_BYTES as u64,
                };
                let viewport = vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: 3.0,
                    height: 1.0,
                    min_depth: 0.0,
                    max_depth: 1.0,
                };
                record_fade_quad(
                    device,
                    &pipeline,
                    frame,
                    gpu.image,
                    gpu.view,
                    range,
                    extent,
                    &mut access,
                    slice,
                    viewport,
                    scissor,
                )?;
                backing.push(buffer);
            }
            let copy = AttachmentAccess {
                layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                stage: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_READ,
            };
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&[reuse_attachment(gpu.image, range, access, copy)]),
            );
            device.cmd_copy_image_to_buffer(
                command,
                gpu.image,
                copy.layout,
                gpu.buffer,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: 3,
                        height: 1,
                        depth: 1,
                    })],
            );
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COPY)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)]),
            );
            let submitted = commands.submit(frame.key(), vk::SubmitInfo::default())?;
            ensure!(
                commands.wait_complete(submitted, u64::MAX)?,
                "fixture GPU did not complete"
            );
            let mapped =
                device.map_memory(gpu.buffer_memory, 0, 12, vk::MemoryMapFlags::empty())?;
            let pixels = mapped.cast::<[u8; 12]>().read();
            device.unmap_memory(gpu.buffer_memory);
            drop(backing);
            eprintln!("fade Vulkan readback: {pixels:?}");
            let near = |got: u8, want: u8| got.abs_diff(want) <= 1;
            // SRC_ALPHA / ONE_MINUS_SRC_ALPHA, alpha = ONE / ZERO.
            assert!(
                near(pixels[0], 128)
                    && pixels[1] == 0
                    && near(pixels[2], 127)
                    && near(pixels[3], 128),
                "{pixels:?}"
            );
            assert!(
                near(pixels[4], 128)
                    && pixels[5] == 0
                    && near(pixels[6], 127)
                    && near(pixels[7], 128),
                "{pixels:?}"
            );
            // Scissor: the third pixel took only the later opaque green.
            assert_eq!(&pixels[8..12], &[0, 255, 0, 255]);
            Ok(())
        }
    }
}
