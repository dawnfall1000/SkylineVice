//! Ordered-content recording on the active regular frame. The retained
//! capture and packet are engine identities; neither guest context is filled.

use std::num::NonZeroUsize;

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use super::startup_ui_host::WORKER_CONTEXT;
use crate::startup_guard_log::effect_bridge_result;
use super::startup_ordered_ui_viewport::skylinevice_publish_ordered_ui_viewport;
use crate::startup_regular_pass::{AttachmentAccess, RecordedRegularPass};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration, RecordingFrame};
use crate::startup_ui_draw::{UiDrawPipelines, UiDrawState, UiPassTargets};
use crate::startup_ui_ingress::{
    UiBatchKey, UiBoundTexture, UiGuestRead, UiIngressFrame, UiPreparedBatch, ordinary_targets,
};
use crate::startup_ui_material::{UiMaterialBranch, UiTransformRows};
use crate::startup_ui_mesh::{UiDrawInstances, UiIndexedDraw};

#[path = "startup_ui_transform.rs"]
pub(crate) mod transform;

// === package 12b (composite/fallback; owner: startup_ui_composite.rs) ===
#[path = "startup_ui_composite.rs"]
mod composite;
// UI video layer frame-texture draw (05210900 -> 051D9200 -> 081A8A40).
#[path = "startup_bink_ui_frame.rs"]
pub(crate) mod bink_ui_frame;
pub(crate) use composite::prebuild_fade_pipeline;
/// r436 alternate output 05308C40, cut K2 (05308F72): stock binds the selected colour
/// (`011EBD40(ctx, 1, &r15, 1)`) and depth (`011EB9D0(ctx, rbx, 1, 0)`) and stores the
/// target-bound flag `+0x1222C = 1` (05309009). The absent context's CPU fields are the
/// native thread render state: same explicit binding, flag set.
pub(crate) unsafe fn alternate_output_bind(image: usize, color: usize, depth: usize) -> anyhow::Result<()> {
    let slot = color;
    let has_color = usize::from(color != 0);
    unsafe {
        composite::dispatch(image as *const u8, composite::op::BIND,
            [std::ptr::from_ref(&slot).addr(), depth, has_color | 4, 0])
    }
    .map(|_| ())
}
/// AD5d: job 30 step 4 (`02DA5302..02DA548B`, non-secondary arm): stock selects colour `v509`
/// (`SelectRenderPhaseColorTargets(ctx, 1, &v509, 1)`) and the depth arm
/// (`SelectRenderPhaseDepthTarget(ctx, depth, 1, 0)`), stores `+0x1222C = 1`, `+0x123B2 |= 0x40`,
/// `+0x12124 = 1` and calls `PrepareSelectedRenderTargets(ctx, 0xFF, 0, 1)`: no clear, no
/// primary. The absent context's CPU fields are the native thread render state: the same
/// explicit binding with the target-bound flag set. The attachments themselves (scene
/// attachments 7 and 3/5) are bound by the job-30 scope owner
/// (`startup_job30_ui_scope::open`), which never touches the frame's primary, mode or regular
/// pass. Returns the state before the bind; [`job30_unbind`] restores it at the job's close so
/// the regular callback of the same recording starts from the state it has today.
pub(crate) fn job30_bind(color: usize, depth: usize) -> anyhow::Result<sv_frame::renderer_context::ThreadRenderState> {
    composite::job_scope_bind(color, depth)
}
/// AD5d: job 30 step 9 (`02DA7907..02DA7A5E` `PopRendererStateStack`): restore the thread render
/// state saved by [`job30_bind`].
pub(crate) fn job30_unbind(saved: sv_frame::renderer_context::ThreadRenderState) {
    composite::job_scope_restore(saved)
}
/// AD5d: `sub_5251F00` draw block `05251F70` inside the open job-30 scope: push when the target is
/// dirty, select `v509` (`colour`) with no depth, mark dirty, `RetailFadeDraw 08C10070` through
/// the regular fade owner, pop when pushed. Returns whether the fade recorded a draw.
///
/// # Safety
/// `image` is the mapped retail image, `tls` this worker's title TLS pointer (`TLS + 0x1340`).
pub(crate) unsafe fn job30_fade(image: *const u8, tls: *const u8, colour: usize) -> anyhow::Result<bool> {
    unsafe { composite::job_scope_fade(image, tls, colour) }
}
/// r436 alternate output, cut K7 (053093BE): stock `if (+0x1222C == 1) +0x1222C = 0`.
/// Returns the previous flag.
pub(crate) unsafe fn alternate_output_take_dirty(image: usize) -> anyhow::Result<bool> {
    unsafe { composite::dispatch(image as *const u8, composite::op::TAKE_DIRTY, [0; 4]) }.map(|flag| flag != 0)
}
// Movie draws target the same ordered UI pass as the surrounding layer.
// r106: given the regular pass selection (colour title, depth title or 0),
// an explicit rebind this frame wins; otherwise the selection itself.
pub(crate) fn movie_bound_target(pass_color: usize, pass_depth: usize) -> anyhow::Result<((usize, usize), &'static str)> {
    composite::effective_bound_target(pass_color, pass_depth).map(|(target, source)| (target, source.describe()))
}
pub(crate) unsafe fn begin_direct_movie(image: usize, target: usize, flags: usize, ba: u64) -> anyhow::Result<u32> {
    let pushed = unsafe { composite::begin_wrapped_movie(image as *const u8, [target, 0, ba as usize, flags])? };
    Ok(0x100 | pushed)
}
pub(crate) unsafe fn end_direct_movie(image: usize, target: usize, metadata: usize) -> anyhow::Result<()> {
    unsafe { composite::dispatch(image as *const u8, composite::op::MOVIE_END, [target, metadata, 0, 0])? };
    Ok(())
}
pub(crate) unsafe fn unbind_missing_movie(image: usize) -> anyhow::Result<()> {
    unsafe { composite::dispatch(image as *const u8, composite::op::BIND, [0, 0, 0, 0])? };
    unsafe { composite::dispatch(image as *const u8, composite::op::TAKE_DIRTY, [0; 4])? };
    Ok(())
}
// === end package 12b ===
// === package 12c (temporary group target + typed surface restore; owner: startup_ui_restore.rs) ===
#[path = "startup_ui_restore.rs"]
mod restore;
#[path = "startup_sf_child_viewport.rs"]
mod child_viewport;
#[path = "startup_sf_child_begin.rs"]
mod child_begin;
#[path = "startup_sf_child_material.rs"]
mod child_material;
#[path = "startup_sf_surface_fill.rs"]
mod surface_fill;
// r78: console half of 01A1FFA0 with a null context (attach_ps5_sf_hal_draw.py).
#[path = "startup_sf_hal_draw.rs"]
mod sf_hal_draw;
// r78: BeginDisplay default render target from the regular selection's engine records.
#[path = "startup_sf_default_target.rs"]
pub(crate) mod sf_default_target;
#[allow(unused_imports, reason = "the nonempty ordered draw owner reads the material identity")]
pub(crate) use child_material::{SfChildMaterial, ordered_draw_material};
// Registration entry points for the owner of the menu providers
// (`startup_output.rs`, next to `register_menu_providers`).
#[allow(unused_imports)]
pub(crate) use restore::{RestoreProvider, RestoreState, register_restore_provider};
#[allow(unused_imports)]
pub(crate) use restore::{LegacyCtxBlockA, restore_engine_pass_state};
// === end package 12c ===

static PARENT_RETURN_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ResumeRetailTypeOneUiAfterViewportContent") + 0x10000);
/// r181: return word of the queued route: `ApplyRetailScaleformCapturedChangesToHal` 00507400
/// calls 00512B40 through HAL vtable slot +0x30 at 00507428 (`ff 50 30`) for a queued movie
/// capture item (packet = item + 0x18, pending byte item + 0x50).
static QUEUED_RETURN_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ApplyRetailScaleformCaptureViewportReturn") + 0x10000);

thread_local! {
    /// r181: the 00512B40 frame of the ordered UI record currently open (any route). Set by
    /// `skylinevice_begin_ordered_ui_context`, cleared by the end hook.
    static ORDERED_PARENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// r181: `frame` is the 00512B40 frame of the ordered UI content: either reached directly from
/// 018E4A50 (return 018E4B82) or the frame of the open record of any other route (queued
/// 0050742B, unknown callers). Route-aware replacement of the 018E4B82-only parent checks.
pub(super) fn is_ordered_parent(image: usize, frame: usize) -> bool {
    frame != 0
        && (ORDERED_PARENT.with(|p| p.get()) == frame
            || unsafe { (frame as *const u8).add(8).cast::<usize>().read_unaligned() } == image + (*PARENT_RETURN_RVA))
}

/// Which caller reached the 00512B40 frame (its immediate return word).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrderedRoute {
    /// 018E4A50 (SubmitRetailUiMovieCaptureToRenderer): capture from the parent's capture cell.
    Direct,
    /// 00507400 queued capture item: capture identity = packet - 0x18.
    Queued,
    /// Any other caller: capture identity = packet (observed once).
    Other(usize),
}

fn ordered_route(image: usize, saved_return: usize) -> OrderedRoute {
    if image.checked_add(*PARENT_RETURN_RVA) == Some(saved_return) {
        OrderedRoute::Direct
    } else if image.checked_add(*QUEUED_RETURN_RVA) == Some(saved_return) {
        OrderedRoute::Queued
    } else {
        OrderedRoute::Other(saved_return.wrapping_sub(image + 0x10000))
    }
}

/// The capture identity of a non-direct route (no retained capture cell exists there).
fn routed_capture(route: OrderedRoute, packet: usize) -> Result<NonZeroUsize> {
    match route {
        OrderedRoute::Direct => bail!("direct route uses the parent's capture cell"),
        OrderedRoute::Queued => {
            let item = packet.checked_sub(0x18).context("queued capture packet below 0x18")?;
            let mut head = [0u8; 0x60];
            sv_core::startup_title_memory::read_title_memory(item as *const u8, &mut head)
                .with_context(|| format!("queued capture item {item:#x} is not readable"))?;
            sv_core::startup_guard_log::observe_once("ordered UI queued capture item", 1, || {
                let hex: String = head.iter().map(|b| format!("{b:02x}")).collect();
                format!("00507400 item {item:#x} (packet {packet:#x}): pending byte +0x50 = {:#x}; first 0x60 bytes {hex}", head[0x50])
            });
            NonZeroUsize::new(item).context("null queued capture item")
        }
        OrderedRoute::Other(ret) => {
            sv_core::startup_guard_log::observe_once("ordered UI content from an unmapped caller", ret as u64, || {
                format!("00512B40 returns to ELF {ret:#010x}; served with capture identity = packet {packet:#x}")
            });
            NonZeroUsize::new(packet).context("null ordered UI packet")
        }
    }
}

static RING_BYPASS_METHOD_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextRingBypassMethodRva") + 0x10000);
static RING_ORDINARY_METHOD_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReturnRetailOrderedUiRingSentinelMethod") + 0x10000);

// Status 3 enters the stock CPU ring driver. The installer must also pin
// the shared cache publisher and guard unserved draw/alternative dispatches.
fn ordered_ring_status(image: usize, flags: u32, method: usize, has_payload: bool) -> Result<u32> {
    if ring_proven_empty(image, flags, method, has_payload) {
        return Ok(1);
    }
    // r125 (AGENTS.md "Let the game's code run"): the stock CPU ring driver runs
    // for every active pair; an unmapped method or a payload is described once.
    // Its draws reach the native owners (or their own named refusals).
    if has_payload
        || !(image.checked_add(*RING_ORDINARY_METHOD_RVA) == Some(method)
            || image.checked_add(*RING_BYPASS_METHOD_RVA) == Some(method))
    {
        let rel = method.wrapping_sub(image);
        sv_core::startup_guard_log::observe_once("active ordered ring pair", (rel as u64) << 1 | u64::from(has_payload), || {
            format!("ring method {rel:#x}, payload {has_payload}, flags {flags:#x}; the stock ring driver runs")
        });
    }
    Ok(3)
}

fn ring_proven_empty(image: usize, flags: u32, method: usize, has_payload: bool) -> bool {
    // 00513D72/00514108: only this compare identity jumps around the
    // receiver +5C bit-3 test. No vcall occurs before that test.
    flags & 8 == 0
        && !has_payload
        && method != 0
        && image
            .checked_add((*RING_BYPASS_METHOD_RVA))
            .is_some_and(|bypass| method != bypass)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RecordScope {
    image: usize,
    receiver: NonZeroUsize,
    child_rbp: usize,
    capture: NonZeroUsize,
    packet: usize,
}

/// One owner per RegularUiState/FrameGeneration, independent of how many
/// movies the stock ordered traversal visits. Clearing a *CPU* record scope
/// never releases its recorded Vulkan dependencies.
#[derive(Default)]
pub(super) struct OrderedUiContent {
    scope: Option<RecordScope>,
    child_viewport: Option<child_viewport::State>,
    bound_viewport: Option<(OrderedUiTarget, [f32; 6])>,
    // Clip rows handed to 08D05150 at 08D05372, consumed by its draw window.
    surface_fill: Option<surface_fill::Pending>,
    // Native 0050E380 begin receipt; never a legacy context cell.
    child_begin: Option<child_begin::Receipt>,
    gpu: Option<(UiIngressFrame, UiDrawPipelines)>,
    // Renderer-local requested output mask, not a legacy context cell.
    output_masks: [Option<(NonZeroUsize, u8)>; 2],
    failed: bool,
    // package 12c
    temps: restore::TempState,
    restore_gpu: Option<restore::RestoreGpu>,
}

impl OrderedUiContent {
    fn open(&mut self, scope: RecordScope) -> Result<()> {
        ensure!(
            self.scope.is_none() && !self.failed,
            "nested or failed ordered UI scope"
        );
        self.scope = Some(scope);
        Ok(())
    }

    /// `(record scope open, failed)`.
    pub(super) fn open_or_failed(&self) -> (bool, bool) {
        (self.scope.is_some(), self.failed)
    }

    fn temps_mut(&mut self) -> &mut restore::TempState {
        &mut self.temps
    }

    fn scope_for_restore(&self) -> Option<RecordScope> {
        self.scope.filter(|_| !self.failed)
    }

    fn require_scope(&self, image: usize, child_rbp: usize) -> Result<RecordScope> {
        self.scope
            .filter(|s| !self.failed && s.image == image && s.child_rbp == child_rbp)
            .context("no matching admitted ordered UI record")
    }

    fn close(&mut self, image: usize, child_rbp: usize) -> Result<bool> {
        if self.scope.is_none() {
            return Ok(false); // stock no-viewport path
        }
        self.require_scope(image, child_rbp)?;
        self.scope = None;
        self.child_viewport = None;
        self.bound_viewport = None;
        self.surface_fill = None;
        self.child_begin = None;
        Ok(true)
    }
}

/// # Safety
/// Called by the viewport thunk at 00512C2A with a null console context (r181: no
/// return-chain admission; the route is decided here from `[child_rbp+8]`). The extra
/// arguments are the live child RBP and the original `00512B40` packet from
/// `[guest rsp+0x60]` (ELF `00512B83`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_ordered_ui_context(
    image: *const u8,
    receiver: *const u8,
    descriptor: *const u8,
    normalized: *const [f32; 4],
    child_rbp: *const u8,
    packet: usize,
) -> u32 {
    effect_bridge_result("begin ordered UI content", || {
        ensure!(
            !image.is_null() && !child_rbp.is_null() && packet != 0,
            "missing ordered UI frame or packet"
        );
        let saved_return = unsafe { child_rbp.add(8).cast::<usize>().read_unaligned() };
        crate::startup_witness_trace::ordered_viewport(
            image.addr(),
            saved_return,
            receiver.addr(),
            descriptor.addr(),
        );
        let route = ordered_route(image.addr(), saved_return);
        let capture = if route == OrderedRoute::Direct {
            // Child pushes the parent's R14 at [RBP-0x10]. Parent R14 is the
            // retained capture cell at 018E4A6C/018E4B60, not an address-sized ID
            // inferred from a descriptor or a newly created resource.
            let capture_cell = unsafe {
                child_rbp
                    .sub(0x10)
                    .cast::<*const *const u8>()
                    .read_unaligned()
            };
            ensure!(
                !capture_cell.is_null(),
                "ordered UI capture cell is missing"
            );
            let capture_ptr = unsafe { capture_cell.read_unaligned() };
            let capture =
                NonZeroUsize::new(capture_ptr.addr()).context("ordered UI capture is missing")?;
            ensure!(
                unsafe { capture_ptr.add(0x28).cast::<u32>().read_unaligned() } == 1
                    && unsafe { capture_ptr.add(0x30).cast::<usize>().read_unaligned() } == packet,
                "ordered UI packet is not the selected retained capture"
            );
            capture
        } else {
            routed_capture(route, packet)?
        };
        let status = unsafe {
            skylinevice_publish_ordered_ui_viewport(image, receiver, descriptor, normalized)
        };
        ensure!(
            status == 1,
            "ordered UI viewport was not published natively ({status})"
        );
        let receiver = NonZeroUsize::new(receiver.addr()).context("missing ordered UI renderer")?;
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let ui = context
                .first_frame
                .as_mut()
                .and_then(|frame| frame.regular_ui.as_mut())
                .context("ordered UI output is unprepared")?;
            ui.ordered_content.open(RecordScope {
                image: image.addr(),
                receiver,
                child_rbp: child_rbp.addr(),
                capture,
                packet,
            })?;
            ORDERED_PARENT.with(|p| p.set(child_rbp.addr()));
            Ok(1)
        })
    })
    .unwrap_or(2)
}

/// # Safety
/// The byte-checked hook supplies the exact call kind and child RBP. For kind
/// 0, RSI points at the stock pair from `00512EFF`; its first machine word
/// points at the object whose vptr the stock `00513D5E..72` would inspect.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_ui_context_gate(
    image: *const u8,
    receiver: *const u8,
    child_rbp: usize,
    kind: u32,
    pair: *const *const *const u8,
) -> u32 {
    effect_bridge_result("ordered UI content gate", || {
        let scope = WORKER_CONTEXT.with_borrow(|context| {
            let frame = context.first_frame.as_ref().context("missing ordered UI frame")?;
            let ui = frame.regular_ui.as_ref().context("missing ordered UI output")?;
            ensure!(frame.commands.active().is_some_and(|active| active.key() == ui.frame) && !ui.restored,
                "ordered UI gate has no active matching generation");
            ui.ordered_content.require_scope(image.addr(), child_rbp)
        })?;
        ensure!(scope.receiver.get() == receiver.addr(), "ordered UI receiver changed");
        let flags = unsafe { receiver.add(0x5c).cast::<u32>().read_unaligned() };
        match kind {
            0 => {
                ensure!(!pair.is_null(), "missing ordered UI pair");
                let object = unsafe { pair.read_unaligned() };
                ensure!(!object.is_null(), "missing ordered UI pair object");
                let vptr = unsafe { object.read_unaligned() };
                ensure!(!vptr.is_null(), "missing ordered UI pair vtable");
                let method = unsafe { vptr.add(0x20).cast::<usize>().read_unaligned() };
                let payload = unsafe { pair.add(1).read_unaligned() };
                let action = ordered_ring_status(image.addr(), flags, method, !payload.is_null())
                    .with_context(|| format!("ring capture {:#x} packet {:#x} flags {flags:#x} pair {pair:p} method {method:#x}", scope.capture, scope.packet))?;
                if action == 3 {
                    ensure!(unsafe { receiver.add(0xfd0).cast::<usize>().read_unaligned() } == receiver.addr(),
                        "ordered ring draw receiver is not the selected UI renderer");
                }
                Ok(action)
            }
            1 => {
                // 00511EB4/00512110: with (flags & 6) != 6 the helper does
                // not visit a single target record. Restrict the continuation
                // to the existing full-color pass and to 005135BE's short arm.
                let requested = unsafe { receiver.add(0x9f6b).read() };
                if flags & 6 == 6 {
                    // r59: the end of a native 00514750 -> 0050E380 begin.
                    // +9F6B is the saved ctx primitive (0050E4C8 / 00513582 /
                    // 08CF7AC6; 0xFF = none), not a colour mask; the native
                    // begin saved none. Status 4 runs the stock 00511EA0.
                    return child_begin::arm_end(image.addr(), receiver.addr(), child_rbp)
                        .with_context(|| format!("native child end (00513576), flags {flags:#x} saved primitive {requested:#x}"));
                }
                ensure!(flags & 6 != 6 && requested == 0xf
                    && unsafe { receiver.add(0x9f00).read() } != 1,
                    "active target flush or non-full color mask (00513576), flags {flags:#x} mask {requested:#x}");
                let token = ordered_ui_target(image.addr(), child_rbp)?;
                crate::vk_device::with_startup_device(|_, _, device| {
                    WORKER_CONTEXT.with_borrow_mut(|context| {
                        let frame = context.first_frame.as_mut().context("missing ordered UI recording")?;
                        let active = frame.commands.active().context("missing active command buffer")?;
                        let content = &mut frame.regular_ui.as_mut().context("missing ordered UI output")?.ordered_content;
                        let slot = content.output_masks.iter().position(|v| v.is_some_and(|(key, _)| key == token.renderer()))
                            .or_else(|| content.output_masks.iter().position(Option::is_none))
                            .context("unexpected ordered UI mask owner")?;
                        content.failed = true;
                        if let Some(temp) = content.temps.top_mut() {
                            // A temporary group target is the current target.
                            unsafe { restore::record_temp_scope(device, active, temp, |_| Ok(())) }?;
                        } else {
                            let pass = frame.regular_pass.as_mut().context("missing selected UI pass")?;
                            let targets = ordinary_targets(&frame.commands, pass, token.title_color(), token.title_depth(), token.area())?;
                            unsafe { record_attachment_scope(device, &frame.commands, active, pass, &targets, || Ok(())) }?;
                        }
                        let content = &mut frame.regular_ui.as_mut().context("missing ordered UI output")?.ordered_content;
                        content.output_masks[slot] = Some((token.renderer(), requested));
                        content.failed = false;
                        Ok(1)
                    })
                })
            }
            2 => {
                // 0051373D: null-context restore of the temporary target. The
                // thunk then runs the stock 00510D00, whose ctx block (00510DE9)
                // is skipped by the pop hook and whose CPU pop is stock.
                // r78: +258 is the CPU MatrixState; the console context is +9BA0.
                ensure!(unsafe { receiver.add(0x9ba0).cast::<usize>().read_unaligned() } == 0,
                    "temporary restore gate with a legacy context");
                restore::arm_restore(image, receiver)
                    .with_context(|| format!("saved target restore (0051373D), capture {:#x} packet {:#x} flags {flags:#x}", scope.capture, scope.packet))?;
                Ok(1)
            }
            _ => bail!("unknown ordered UI operation {kind}"),
        }
    }).unwrap_or(2)
}

/// # Safety
/// The normal cookie-checked `00513683` epilogue supplies its own RBP;
/// RBX is not used because stock may have rebased it for CPU-list cleanup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_end_ordered_ui_context(
    image: *const u8,
    child_rbp: usize,
) -> u32 {
    effect_bridge_result("end ordered UI content", || {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let Some(frame) = context.first_frame.as_mut() else {
                return Ok(0);
            };
            let Some(ui) = frame.regular_ui.as_mut() else {
                return Ok(0);
            };
            if ui.ordered_content.scope.is_some() {
                ensure!(
                    frame
                        .commands
                        .active()
                        .is_some_and(|active| active.key() == ui.frame)
                        && !ui.restored,
                    "ordered UI ended on a different generation"
                );
            }
            let closed = ui.ordered_content.close(image.addr(), child_rbp)?;
            if closed {
                ORDERED_PARENT.with(|p| p.set(0));
            }
            Ok(u32::from(closed))
        })
    })
    .unwrap_or(2)
}

/// Read-only identity of the selected native output. This is not a GPU lease;
/// the recorder revalidates the scope and acquires its own retained bindings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OrderedUiTarget {
    frame: FrameGeneration,
    renderer: NonZeroUsize,
    capture: NonZeroUsize,
    title_color: NonZeroUsize,
    title_depth: Option<NonZeroUsize>,
    extent: vk::Extent2D,
}

#[allow(
    dead_code,
    reason = "package 11 reads these accessors at its live dispatch"
)]
impl OrderedUiTarget {
    pub(crate) fn frame(self) -> FrameGeneration {
        self.frame
    }
    pub(crate) fn renderer(self) -> NonZeroUsize {
        self.renderer
    }
    pub(crate) fn capture(self) -> NonZeroUsize {
        self.capture
    }
    pub(crate) fn title_color(self) -> NonZeroUsize {
        self.title_color
    }
    pub(crate) fn title_depth(self) -> Option<NonZeroUsize> {
        self.title_depth
    }
    pub(crate) fn extent(self) -> vk::Extent2D {
        self.extent
    }

    fn area(self) -> vk::Rect2D {
        vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: self.extent,
        }
    }
}

pub(crate) fn ordered_ui_target(image: usize, child_rbp: usize) -> Result<OrderedUiTarget> {
    WORKER_CONTEXT.with_borrow(|context| {
        let (owner, _) = context.binding.context("missing ordered UI owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_ref()
            .context("missing ordered UI recording")?;
        let ui = frame
            .regular_ui
            .as_ref()
            .context("missing ordered UI state")?;
        let pass = frame
            .regular_pass
            .as_ref()
            .context("missing selected UI pass")?;
        let scope = ui.ordered_content.require_scope(image, child_rbp)?;
        ensure!(
            frame.owner == owner
                && ui.admits(frame.mode, frame.commands.active().map(|active| active.key()))
                && ui.output.is_some()
                && !ui.restored
                && !pass.color_is_primary
                && ui.frame == pass.frame,
            "ordered UI target does not belong to the selected offscreen frame"
        );
        let (color, access) = pass
            .color
            .as_ref()
            .context("missing ordered UI color lease")?;
        ensure!(
            access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            "ordered UI color is no longer an attachment"
        );
        let color = color.binding();
        let title_color = NonZeroUsize::new(color.title).unwrap();
        let title_depth = pass.depth.as_ref().map(|(target, _)| {
            NonZeroUsize::new(target.binding().title).unwrap()
        });
        pass.validate_rebind(
            &frame.commands,
            title_color.get(),
            title_depth.map_or(0, NonZeroUsize::get),
        )?;
        // package 12c: an active temporary group target is the current target
        // (the temporary holder always carries a depth texture: 02F66F80 a3 = 1).
        if let Some(temp) = ui.ordered_content.temps.top() {
            return Ok(OrderedUiTarget {
                frame: pass.frame,
                renderer: scope.receiver,
                capture: scope.capture,
                title_color: temp.image().token(),
                title_depth: temp.image().depth_token(),
                extent: temp.image().extent(),
            });
        }
        Ok(OrderedUiTarget {
            frame: pass.frame,
            renderer: scope.receiver,
            capture: scope.capture,
            title_color,
            title_depth,
            extent: color.extent,
        })
    })
}

/// Resolved engine-owned record for the *currently selected* ordinary batch.
/// The cache owner, not the context, must provide the mapped spans, the
/// current cache generation, and the actual material and per-plane leases.
pub(crate) struct OrderedPreparedDraw<'a, G> {
    pub guest: &'a G,
    pub key: UiBatchKey,
    pub prepared: &'a UiPreparedBatch,
    pub state: UiDrawState<'a>,
    pub selector: u32,
    pub position: UiTransformRows,
    pub texture: Option<UiBoundTexture>,
    pub indices: UiIndexedDraw,
}

/// Record the selected 01A1FFA0 ordinary draw into the same active regular
/// pass, at its original sequence point. This does not rebuild or traverse
/// the guest ring, emulate decoder packets, or infer a material from viewport.
///
/// # Safety
/// Called by the engine's matched prepared-batch owner after real selection
/// and before its console bind/emit. The provided Vulkan device is the frame
/// device; the command buffer has no open rendering scope. Sampled resources
/// must already be visible and in their tracked layouts. Keep the enclosing
/// RegularUiState through the matching fence or successful abort. An error
/// after entering this function requires abort, not stock replay or submit.
#[allow(
    dead_code,
    reason = "live cache/selected-material owner is not hooked yet"
)]
pub(crate) unsafe fn record_prepared_ordered_draw(
    image: usize,
    child_rbp: usize,
    device: &Device,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    readiness: &EffectReadiness,
    draw: OrderedPreparedDraw<'_, impl UiGuestRead>,
) -> Result<()> {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing ordered UI owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_mut()
            .context("missing ordered UI recording")?;
        let active = frame
            .commands
            .active()
            .context("missing active command buffer")?;
        let ui = frame
            .regular_ui
            .as_mut()
            .context("missing regular UI state")?;
        ensure!(
            frame.owner == owner
                && ui.admits(frame.mode, frame.commands.active().map(|active| active.key()))
                && ui.output.is_some()
                && active.key() == ui.frame
                && !ui.restored,
            "draw belongs to a different regular UI frame"
        );
        let content = &mut ui.ordered_content;
        let scope = content.require_scope(image, child_rbp)?;
        let trace = sv_core::svtrace::on().then(|| {
            let instances = match draw.indices.instances {
                UiDrawInstances::Single => 1,
                UiDrawInstances::Instanced(count) => u64::from(count),
            };
            (draw.indices.index_count, instances, draw.state.title_color.get(), draw.selector, ui.frame)
        });
        // Pre-poison so panic unwind cannot leave an apparently recordable frame.
        content.failed = true;
        let result = (|| {
            ensure!(
                draw.key.renderer == scope.receiver
                    && draw.key.capture == scope.capture
                    && draw.indices.index_count != 0,
                "prepared draw is not from the selected ordered capture"
            );
            ensure!(
                content
                    .output_masks
                    .iter()
                    .flatten()
                    .find(|(renderer, _)| *renderer == scope.receiver)
                    .is_none_or(|(_, mask)| *mask == draw.state.blend.context_mask),
                "draw disagrees with the ordered renderer's restored full-color mask"
            );
            if content.temps.is_active() {
                // package 12c: ordered draws go to the active temporary target.
                let (ingress, pipelines) = content
                    .gpu
                    .get_or_insert_with(|| (UiIngressFrame::new(active), UiDrawPipelines::new(device)));
                let temp = content.temps.top_mut().context("missing temporary target")?;
                ensure!(
                    draw.state.title_color == temp.image().token()
                        && draw.state.title_depth_stencil == temp.image().depth_token(),
                    "draw state does not name the active temporary target"
                );
                return unsafe {
                    restore::record_temp_scope(device, active, temp, |targets| {
                        ingress.record(
                            draw.guest,
                            &frame.commands,
                            pipelines,
                            instance,
                            physical,
                            readiness,
                            draw.key,
                            draw.prepared,
                            targets,
                            draw.state,
                            UiMaterialBranch::Ordinary,
                            draw.selector,
                            draw.position,
                            draw.texture,
                            draw.indices,
                        )
                    })
                };
            }
            let pass = frame
                .regular_pass
                .as_mut()
                .context("missing selected UI pass")?;
            let full_area = vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: pass
                    .color
                    .as_ref()
                    .context("missing selected UI color")?
                    .0
                    .binding()
                    .extent,
            };
            let targets = ordinary_targets(
                &frame.commands,
                pass,
                draw.state.title_color,
                draw.state.title_depth_stencil,
                full_area,
            )?;
            let (ingress, pipelines) = content
                .gpu
                .get_or_insert_with(|| (UiIngressFrame::new(active), UiDrawPipelines::new(device)));
            let draw_targets = targets.clone();
            unsafe {
                record_attachment_scope(device, &frame.commands, active, pass, &targets, || {
                    ingress.record(
                        draw.guest,
                        &frame.commands,
                        pipelines,
                        instance,
                        physical,
                        readiness,
                        draw.key,
                        draw.prepared,
                        draw_targets,
                        draw.state,
                        UiMaterialBranch::Ordinary,
                        draw.selector,
                        draw.position,
                        draw.texture,
                        draw.indices,
                    )
                })
            }
        })();
        content.failed = result.is_err();
        if let (Ok(()), Some((count, instances, title_color, selector, generation))) = (&result, trace) {
            // Owner of the selected ordinary batch draw: replaces the stock
            // RendererDrawIndexed call at SubmitRetailUiIndexedBatch.
            sv_core::svtrace::emit("native.draw", |e| {
                e.site(sv_core::sym!("SubmitRetailUiIndexedBatch") as u64)
                    .owner("ui.indexed_batch")
                    .u("count", u64::from(count))
                    .u("instances", instances)
                    .x("title_color", title_color as u64)
                    .x("selector", u64::from(selector))
                    .generation(u64::from(generation.epoch()));
            });
        }
        result
    })
}

unsafe fn record_attachment_scope(
    device: &Device,
    commands: &FrameCommands,
    active: RecordingFrame,
    pass: &mut RecordedRegularPass,
    targets: &UiPassTargets,
    record: impl FnOnce() -> Result<()>,
) -> Result<()> {
    pass.validate_rebind(
        commands,
        targets.title_color.get(),
        targets.title_depth_stencil.map_or(0, NonZeroUsize::get),
    )?;
    ensure!(
        pass.frame == active.key()
            && !pass.color_is_primary
            && (targets.stencil == vk::ImageView::null() || targets.stencil == targets.depth),
        "not the ordinary offscreen UI pass"
    );
    // AG: plan from the reader image tracker's recording-order state of both attachments.
    pass.sync_tracked_accesses()?;
    let (color, color_access) = pass.color.as_mut().context("missing UI color lease")?;
    let color = color.binding();
    let color_next = AttachmentAccess {
        layout: color_access.layout,
        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
    };
    ensure!(
        color_access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
            && *color.view == targets.color
            && *color.image == targets.color_image,
        "ordered UI cannot reuse the selected color"
    );
    let depth_next = pass.depth.as_ref().map(|(_, access)| AttachmentAccess {
        layout: access.layout,
        stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
            | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
        access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
            | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
    });
    let color_info = rendering_attachment(*color.view, color_next.layout);
    let mut barriers = [vk::ImageMemoryBarrier2::default(); 2];
    barriers[0] = reuse_attachment(*color.image, color.range, *color_access, color_next);
    let mut depth_info = None;
    if let Some(((depth, access), next)) = pass.depth.as_ref().zip(depth_next) {
        let depth = depth.binding();
        ensure!(
            *depth.view == targets.depth
                && *depth.image == targets.depth_stencil_image
                && depth.range.aspect_mask == restore::depth_aspects(depth.format)
                && matches!(
                    next.layout,
                    vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL
                        | vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
                ),
            "ordered UI cannot reuse the selected depth"
        );
        depth_info = Some(rendering_attachment(*depth.view, next.layout));
        barriers[1] = reuse_attachment(*depth.image, depth.range, *access, next);
    } else {
        ensure!(
            targets.depth == vk::ImageView::null(),
            "inconsistent UI depth scope"
        );
    }
    let mut scope = vk::RenderingInfo::default()
        .layer_count(1)
        .render_area(targets.render_area)
        .color_attachments(std::slice::from_ref(&color_info));
    if let Some(info) = depth_info.as_ref() {
        scope = scope.depth_attachment(info);
        if targets.stencil != vk::ImageView::null() {
            // Combined depth/stencil: the same view and layout for both planes.
            scope = scope.stencil_attachment(info);
        }
    }
    unsafe {
        record_load_scope(
            device,
            active.command_buffer(),
            &barriers[..1 + usize::from(depth_info.is_some())],
            &scope,
            record,
        )
    }?;
    // The following draw or regular compositor will use these actual accesses
    // as its source dependency. AG: recorded in the reader image tracker now (record time);
    // an abort of the recording restores the tracker through its journal.
    let (color, color_access) = pass.color.as_mut().context("missing UI color lease")?;
    color.record_access(color_access, color_next)?;
    if let Some(((depth, access), next)) = pass.depth.as_mut().zip(depth_next) {
        depth.record_access(access, next)?;
    }
    Ok(())
}

fn rendering_attachment(
    view: vk::ImageView,
    layout: vk::ImageLayout,
) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(layout)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::STORE)
}

fn reuse_attachment(
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    prior: AttachmentAccess,
    next: AttachmentAccess,
) -> vk::ImageMemoryBarrier2<'static> {
    vk::ImageMemoryBarrier2::default()
        .image(image)
        .subresource_range(range)
        .old_layout(prior.layout)
        .new_layout(next.layout)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(prior.stage)
        .src_access_mask(prior.access)
        .dst_stage_mask(next.stage)
        .dst_access_mask(next.access)
}

/// A resolved, single-layer/mip, single-sample 2D color image with known
/// extent and tracked access. The frame owner must retain the actual image
/// allocations until completion (or until a successful abort).
#[derive(Clone, Copy)]
#[allow(
    dead_code,
    reason = "retail temporary-surface owner is not yet resolved"
)]
struct OrderedCopySurface {
    image: vk::Image,
    format: vk::Format,
    extent: vk::Extent2D,
    access: AttachmentAccess,
}

/// Record only a proven byte-for-byte, unscaled color copy. This is not a
/// fallback for a surface draw with blending, channel masks, or sampling.
/// Both images must be nonaliasing, support the corresponding transfer
/// usage, and belong to this frame's graphics queue. The destination's
/// subresource must already be initialized: a partial restore cannot discard
/// the contents outside the copied rectangle.
#[allow(dead_code, reason = "retail surface draw is still guarded")]
unsafe fn record_ordered_surface_copy(
    device: &Device,
    frame: RecordingFrame,
    src: &mut OrderedCopySurface,
    dst: &mut OrderedCopySurface,
    src_offset: vk::Offset2D,
    dst_rect: vk::Rect2D,
) -> Result<()> {
    let size = dst_rect.extent;
    let fits = |offset: vk::Offset2D, extent: vk::Extent2D| {
        let within = |o, n, limit| {
            u32::try_from(o)
                .ok()
                .and_then(|o| o.checked_add(n))
                .is_some_and(|end| end <= limit)
        };
        within(offset.x, size.width, extent.width) && within(offset.y, size.height, extent.height)
    };
    ensure!(
        src.image != vk::Image::null() && dst.image != vk::Image::null() && src.image != dst.image,
        "ordered surface copy requires distinct native images"
    );
    ensure!(
        matches!(
            src.format,
            vk::Format::R8G8B8A8_UNORM | vk::Format::B8G8R8A8_UNORM
        ) && src.format == dst.format,
        "ordered surface copy needs matching 8-bit UNORM color"
    );
    ensure!(
        size.width != 0
            && size.height != 0
            && fits(src_offset, src.extent)
            && fits(dst_rect.offset, dst.extent),
        "ordered surface copy box is outside an image"
    );
    let full = dst_rect.offset == vk::Offset2D::default() && size == dst.extent;
    ensure!(
        src.access.layout != vk::ImageLayout::UNDEFINED
            && (dst.access.layout != vk::ImageLayout::UNDEFINED || full),
        "ordered surface copy would read or preserve undefined pixels"
    );
    let src_copy = AttachmentAccess {
        layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        stage: vk::PipelineStageFlags2::COPY,
        access: vk::AccessFlags2::TRANSFER_READ,
    };
    let dst_copy = AttachmentAccess {
        layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        stage: vk::PipelineStageFlags2::COPY,
        access: vk::AccessFlags2::TRANSFER_WRITE,
    };
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1);
    let layers = vk::ImageSubresourceLayers::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .layer_count(1);
    let offset = |xy: vk::Offset2D| vk::Offset3D {
        x: xy.x,
        y: xy.y,
        z: 0,
    };
    let barriers = [
        reuse_attachment(src.image, range, src.access, src_copy),
        reuse_attachment(dst.image, range, dst.access, dst_copy),
    ];
    unsafe {
        device.cmd_pipeline_barrier2(
            frame.command_buffer(),
            &vk::DependencyInfo::default().image_memory_barriers(&barriers),
        );
        device.cmd_copy_image(
            frame.command_buffer(),
            src.image,
            src_copy.layout,
            dst.image,
            dst_copy.layout,
            &[vk::ImageCopy::default()
                .src_subresource(layers)
                .dst_subresource(layers)
                .src_offset(offset(src_offset))
                .dst_offset(offset(dst_rect.offset))
                .extent(vk::Extent3D {
                    width: size.width,
                    height: size.height,
                    depth: 1,
                })],
        );
    }
    src.access = src_copy;
    dst.access = dst_copy;
    Ok(())
}

unsafe fn record_load_scope(
    device: &Device,
    command: vk::CommandBuffer,
    barriers: &[vk::ImageMemoryBarrier2<'_>],
    scope: &vk::RenderingInfo<'_>,
    record: impl FnOnce() -> Result<()>,
) -> Result<()> {
    // End the scope on ordinary errors *and* panic unwind; this command
    // buffer must then be reset before reuse.
    struct End<'a>(&'a Device, vk::CommandBuffer);
    impl Drop for End<'_> {
        fn drop(&mut self) {
            unsafe { self.0.cmd_end_rendering(self.1) };
        }
    }
    unsafe {
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().image_memory_barriers(barriers),
        );
        device.cmd_begin_rendering(command, scope);
    }
    let _end = End(device, command);
    record()
}

#[cfg(test)]
mod route_tests {
    use super::*;

    const PE: usize = 0x10000;

    #[test]
    fn routes_follow_the_00512b40_return_word() {
        let image = 0x9_0000_0000 - PE;
        // Independent ELF literals: 018E4B82 (018E4A50 call), 0050742B (00507428 call [rax+0x30]).
        assert_eq!(ordered_route(image, image + PE + 0x018E_4B82), OrderedRoute::Direct);
        assert_eq!(ordered_route(image, image + PE + 0x0050_742B), OrderedRoute::Queued);
        assert_eq!(ordered_route(image, image + PE + 0x0123_4567), OrderedRoute::Other(0x0123_4567));
    }

    #[test]
    fn queued_route_capture_is_the_item_below_the_packet() {
        // Synthetic queued capture item (00507400 r14): packet = item + 0x18, pending byte +0x50.
        let mut item = vec![0u8; 0x60];
        item[0x50] = 1;
        let base = item.as_ptr().addr();
        let capture = routed_capture(OrderedRoute::Queued, base + 0x18).unwrap();
        assert_eq!(capture.get(), base);
        // An unreadable item is a named refusal (before any trap), never a blind read.
        let error = format!("{:#}", routed_capture(OrderedRoute::Queued, 0x18 + 0x10).unwrap_err());
        assert!(error.contains("not readable"), "{error}");
        assert!(routed_capture(OrderedRoute::Queued, 0x10).is_err());
    }

    #[test]
    fn unmapped_route_is_served_with_the_packet_as_identity() {
        let capture = routed_capture(OrderedRoute::Other(0x0123_4567), 0x7_0000_1018).unwrap();
        assert_eq!(capture.get(), 0x7_0000_1018);
        assert!(routed_capture(OrderedRoute::Direct, 0x1000).is_err());
    }

    #[test]
    fn ordered_parent_accepts_the_direct_return_or_the_open_record_frame() {
        let image = 0x9_0000_0000 - PE;
        let mut direct = [0usize; 2];
        direct[1] = image + PE + 0x018E_4B82;
        let mut queued = [0usize; 2];
        queued[1] = image + PE + 0x0050_742B;
        let (d, q) = (direct.as_ptr().addr(), queued.as_ptr().addr());
        ORDERED_PARENT.with(|p| p.set(0));
        assert!(is_ordered_parent(image, d));
        assert!(!is_ordered_parent(image, q), "queued frame is a parent only while its record is open");
        ORDERED_PARENT.with(|p| p.set(q));
        assert!(is_ordered_parent(image, q) && is_ordered_parent(image, d));
        assert!(!is_ordered_parent(image, 0));
        ORDERED_PARENT.with(|p| p.set(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_zero};
    use crate::startup_ui_draw::{
        UiDrawFrame, UiRetailBlend, UiRetailDepthStencil, UiRetailRaster, UiRetailVertex,
    };
    use crate::startup_ui_material::{UiFill, UiMaterialInput};
    use crate::startup_ui_mesh::{
        UiConvertedSpan, UiDrawInstances, UiMeshCacheEntry, UiMeshCounts,
    };
    use ash::Entry;
    use std::{num::NonZeroU32, sync::Arc};

    struct SolidFixture {
        readiness: EffectReadiness,
        draw: UiDrawFrame,
        pipelines: UiDrawPipelines,
        mesh: UiMeshCacheEntry,
    }

    impl SolidFixture {
        unsafe fn load(
            path: &std::path::Path,
            frame: RecordingFrame,
            device: &Device,
            mem: &vk::PhysicalDeviceMemoryProperties,
        ) -> Result<Self> {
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
            let readiness = EffectReadiness::build_for_effect(
                Arc::new(catalog),
                false,
                "scaleform_shaders_base_text",
            )?;
            let vertices = [-1.0f32, -1.0, 3.0, -1.0, -1.0, 3.0]
                .map(f32::to_le_bytes)
                .concat();
            let mesh = unsafe {
                UiMeshCacheEntry::prepare(
                    device,
                    mem,
                    UiMeshCounts {
                        vertex_stride: NonZeroU32::new(8).unwrap(),
                        vertex_count: 3,
                        index_count: 3,
                    },
                    &[UiConvertedSpan {
                        vertices: &vertices,
                        indices: &[0, 1, 2],
                    }],
                )
            }?;
            Ok(Self {
                readiness,
                mesh,
                draw: UiDrawFrame::new(frame),
                pipelines: UiDrawPipelines::new(device),
            })
        }

        unsafe fn record(
            &mut self,
            commands: &FrameCommands,
            instance: &Instance,
            physical: vk::PhysicalDevice,
            targets: Arc<UiPassTargets>,
            width: u32,
            bgra: [u8; 4],
        ) -> Result<()> {
            let state = UiDrawState {
                vertex: UiRetailVertex {
                    stride: 8,
                    rows: &[[0, 0x162], [0, 0]],
                    fetch_format: vk::Format::R32G32_SFLOAT,
                },
                blend: UiRetailBlend {
                    slot: [0, 0, 0, 0, 0, 0, 0, 15],
                    context_mask: 15,
                },
                depth_stencil: UiRetailDepthStencil([0; 24]),
                raster: UiRetailRaster([3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
                blend_constants: [0.0; 4],
                stencil_reference: 0,
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                primitive_restart: false,
                sample_mask: 1,
                alpha_to_coverage: false,
                alpha_to_one: false,
                sample_shading: false,
                viewport: [0., 0., 3., 1., 0., 1.],
                scissor: [0, 0, width as i32, 1],
                title_color: targets.title_color,
                title_depth_stencil: None,
                title_texture: None,
            };
            unsafe {
                self.draw.record(
                    commands,
                    &mut self.pipelines,
                    instance,
                    physical,
                    &self.readiness,
                    &self.mesh,
                    targets,
                    &state,
                    UiMaterialInput {
                        branch: UiMaterialBranch::Ordinary,
                        fill_kind: 2,
                        selector: 0x800000,
                        position: UiTransformRows([[1., 0., 0., 0.], [0., 1., 0., 0.]]),
                        fill: UiFill::Solid { bgra },
                    },
                    UiIndexedDraw {
                        first_index_in_storage: 0,
                        cache_index_byte_offset: 0,
                        index_count: 3,
                        instances: UiDrawInstances::Single,
                    },
                )
            }
        }
    }

    #[test]
    fn flag_clear_does_not_admit_method_that_bypasses_stock_ring_test() {
        let image = 0x400000;
        let bypass = image + (*RING_BYPASS_METHOD_RVA);
        let other = image + 0x21550;
        assert!(ring_proven_empty(image, 0x400, other, false));
        assert!(!ring_proven_empty(image, 0, bypass, false));
        assert!(!ring_proven_empty(image, 8, other, false));
        assert!(!ring_proven_empty(image, 0, other, true));
    }

    #[test]
    fn live_ring_admission_is_not_an_empty_receipt() -> Result<()> {
        let image = 0x10000;
        let ordinary = image + (*RING_ORDINARY_METHOD_RVA);
        let bypass = image + (*RING_BYPASS_METHOD_RVA);
        assert_eq!(ordered_ring_status(image, 0, ordinary, false)?, 1);
        assert_eq!(ordered_ring_status(image, 8, ordinary, false)?, 3);
        assert_eq!(ordered_ring_status(image, 0, bypass, false)?, 3);
        // r125: a payload or an unmapped method still enters the stock driver.
        assert_eq!(ordered_ring_status(image, 8, ordinary, true)?, 3);
        assert_eq!(ordered_ring_status(image, 8, ordinary + 1, false)?, 3);
        Ok(())
    }

    #[test]
    fn scope_is_capture_local_and_failed_scope_cannot_finish() -> Result<()> {
        let mut content = OrderedUiContent::default();
        let mut s = RecordScope {
            image: 1,
            receiver: NonZeroUsize::new(2).unwrap(),
            child_rbp: 3,
            capture: NonZeroUsize::new(4).unwrap(),
            packet: 5,
        };
        assert!(!content.close(1, 3)?);
        content.open(s)?;
        assert!(content.open(s).is_err());
        assert!(content.require_scope(2, 3).is_err());
        assert!(content.close(1, 4).is_err());
        assert_eq!(content.require_scope(1, 3)?, s);
        assert!(content.close(1, 3)?);
        s.capture = NonZeroUsize::new(9).unwrap();
        content.open(s)?;
        assert_eq!(content.require_scope(1, 3)?, s);
        content.failed = true;
        assert!(content.close(1, 3).is_err());
        Ok(())
    }

    struct Gpu {
        instance: Instance,
        device: Option<Device>,
        image: vk::Image,
        view: vk::ImageView,
        image_memory: vk::DeviceMemory,
        composite: vk::Image,
        composite_memory: vk::DeviceMemory,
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
                    device.destroy_image(self.composite, None);
                    device.free_memory(self.composite_memory, None);
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    #[test]
    fn ordered_attachment_scopes_preserve_and_overwrite_in_sequence() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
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
                composite: vk::Image::null(),
                composite_memory: vk::DeviceMemory::null(),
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
                "ordered UI Vulkan fixture: {}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()?
                    .to_string_lossy()
            );
            let mem = instance.get_physical_device_memory_properties(physical);
            let mut features = vk::PhysicalDeviceVulkan13Features::default();
            instance.get_physical_device_features2(
                physical,
                &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut features),
            );
            ensure!(
                features.dynamic_rendering != 0 && features.synchronization2 != 0,
                "device lacks dynamic rendering or synchronization2"
            );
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
            let extent = vk::Extent3D {
                width: 3,
                height: 1,
                depth: 1,
            };
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            gpu.image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(extent)
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(
                        vk::ImageUsageFlags::COLOR_ATTACHMENT
                            | vk::ImageUsageFlags::TRANSFER_SRC
                            | vk::ImageUsageFlags::TRANSFER_DST,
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
            gpu.composite = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(extent)
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC),
                None,
            )?;
            gpu.composite_memory = choose(
                device.get_image_memory_requirements(gpu.composite),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            device.bind_image_memory(gpu.composite, gpu.composite_memory, 0)?;
            gpu.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(36)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            gpu.buffer_memory = choose(
                device.get_buffer_memory_requirements(gpu.buffer),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(gpu.buffer, gpu.buffer_memory, 0)?;

            let mut commands =
                FrameCommands::new(device, device.get_device_queue(family, 0), family)?;
            let frame = commands.begin(8)?.context("fixture recording busy")?;
            let command = frame.command_buffer();
            let area = vk::Rect2D::default().extent(vk::Extent2D {
                width: 3,
                height: 1,
            });
            let prior = AttachmentAccess {
                layout: vk::ImageLayout::UNDEFINED,
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
            };
            let next = AttachmentAccess {
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access: vk::AccessFlags2::COLOR_ATTACHMENT_READ
                    | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            };
            let attachment = rendering_attachment(gpu.view, next.layout);
            let init =
                [attachment
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .clear_value(vk::ClearValue {
                        color: vk::ClearColorValue {
                            float32: [0., 0., 1., 1.],
                        },
                    })];
            let init_scope = vk::RenderingInfo::default()
                .layer_count(1)
                .render_area(area)
                .color_attachments(&init);
            record_load_scope(
                device,
                command,
                &[reuse_attachment(gpu.image, range, prior, next)],
                &init_scope,
                || Ok(()),
            )?;
            let load = [attachment];
            let load_scope = vk::RenderingInfo::default()
                .layer_count(1)
                .render_area(area)
                .color_attachments(&load);
            let mut solid = std::env::var_os("SKYLINEVICE_UI_FIXTURE_FXDB")
                .map(|path| SolidFixture::load(std::path::Path::new(&path), frame, device, &mem))
                .transpose()?;
            if solid.is_some() {
                eprintln!("ordered UI Vulkan fixture: drawing two indexed SF_Solid batches");
            }
            let targets = Arc::new(UiPassTargets {
                title_color: NonZeroUsize::new(1).unwrap(),
                title_depth_stencil: None,
                color_image: gpu.image,
                color: gpu.view,
                color_format: format,
                depth: vk::ImageView::null(),
                depth_format: vk::Format::UNDEFINED,
                stencil: vk::ImageView::null(),
                stencil_format: vk::Format::UNDEFINED,
                depth_stencil_image: vk::Image::null(),
                extent: area.extent,
                samples: vk::SampleCountFlags::TYPE_1,
                render_area: area,
                keep_alive: Arc::new(()),
            });
            for (width, color, bgra) in [
                (2, [1., 0., 0., 1.], [0, 0, 255, 255]),
                (1, [0., 1., 0., 1.], [0, 255, 0, 255]),
            ] {
                record_load_scope(
                    device,
                    command,
                    &[reuse_attachment(gpu.image, range, next, next)],
                    &load_scope,
                    || {
                        if let Some(solid) = solid.as_mut() {
                            return solid.record(
                                &commands,
                                instance,
                                physical,
                                targets.clone(),
                                width,
                                bgra,
                            );
                        }
                        let clear = vk::ClearAttachment::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .clear_value(vk::ClearValue {
                                color: vk::ClearColorValue { float32: color },
                            });
                        let rect = vk::ClearRect::default()
                            .rect(vk::Rect2D::default().extent(vk::Extent2D { width, height: 1 }))
                            .layer_count(1);
                        device.cmd_clear_attachments(command, &[clear], &[rect]);
                        Ok(())
                    },
                )?;
            }
            let copy = AttachmentAccess {
                layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                stage: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_READ,
            };
            let copy_dst = AttachmentAccess {
                layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                stage: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_WRITE,
            };
            let barriers = [
                reuse_attachment(gpu.image, range, next, copy),
                reuse_attachment(gpu.composite, range, prior, copy_dst),
            ];
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&barriers),
            );
            let layers = vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1);
            let snapshot = |image, offset| {
                device.cmd_copy_image_to_buffer(
                    command,
                    image,
                    copy.layout,
                    gpu.buffer,
                    &[vk::BufferImageCopy::default()
                        .buffer_offset(offset)
                        .image_subresource(layers)
                        .image_extent(extent)],
                );
            };
            snapshot(gpu.image, 0);
            // Isolate target routing from the retail compositing shader. This
            // is an exact-copy fixture compositor, not a 018E484E lowering.
            device.cmd_copy_image(
                command,
                gpu.image,
                copy.layout,
                gpu.composite,
                copy_dst.layout,
                &[vk::ImageCopy::default()
                    .src_subresource(layers)
                    .dst_subresource(layers)
                    .extent(extent)],
            );
            let barriers = [reuse_attachment(gpu.composite, range, copy_dst, copy)];
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&barriers),
            );
            snapshot(gpu.composite, 12);
            record_load_scope(
                device,
                command,
                &[reuse_attachment(gpu.image, range, copy, next)],
                &load_scope,
                || {
                    let clear = vk::ClearAttachment::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .clear_value(vk::ClearValue {
                            color: vk::ClearColorValue {
                                float32: [1., 1., 0., 1.],
                            },
                        });
                    let rect = vk::ClearRect::default().layer_count(1).rect(vk::Rect2D {
                        offset: vk::Offset2D { x: 2, y: 0 },
                        extent: vk::Extent2D {
                            width: 1,
                            height: 1,
                        },
                    });
                    device.cmd_clear_attachments(command, &[clear], &[rect]);
                    Ok(())
                },
            )?;
            let restore_rect = vk::Rect2D::default().extent(vk::Extent2D {
                width: 1,
                height: 1,
            });
            let mut selected_surface = OrderedCopySurface {
                image: gpu.image,
                format,
                extent: area.extent,
                access: next,
            };
            let mut temporary_surface = OrderedCopySurface {
                image: gpu.composite,
                format,
                extent: area.extent,
                access: copy,
            };
            // Negative admission: a partial restore cannot claim to preserve an
            // undefined destination. The failed admission records no GPU work.
            let mut undefined = OrderedCopySurface {
                access: prior,
                ..selected_surface
            };
            assert!(
                record_ordered_surface_copy(
                    device,
                    frame,
                    &mut temporary_surface,
                    &mut undefined,
                    vk::Offset2D { x: 1, y: 0 },
                    restore_rect
                )
                .is_err()
            );
            record_ordered_surface_copy(
                device,
                frame,
                &mut temporary_surface,
                &mut selected_surface,
                vk::Offset2D { x: 1, y: 0 },
                restore_rect,
            )?;
            let barriers = [reuse_attachment(
                gpu.image,
                range,
                selected_surface.access,
                copy,
            )];
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&barriers),
            );
            snapshot(gpu.image, 24);
            let host = vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ);
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&[host]),
            );
            let submitted = commands.submit(frame.key(), vk::SubmitInfo::default())?;
            ensure!(
                commands.wait_complete(submitted, u64::MAX)?,
                "fixture GPU did not complete"
            );
            let mapped =
                device.map_memory(gpu.buffer_memory, 0, 36, vk::MemoryMapFlags::empty())?;
            let pixels = mapped.cast::<[[u8; 12]; 3]>().read();
            device.unmap_memory(gpu.buffer_memory);
            let selected = [0, 255, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255];
            let restored = [255, 0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 255];
            assert_eq!(pixels, [selected, selected, restored]);
            eprintln!(
                "ordered UI Vulkan readback: target {:?}; fixture composite {:?}; restored target {:?}",
                pixels[0], pixels[1], pixels[2]
            );
            Ok(())
        }
    }
}
