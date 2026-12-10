//! r436: native owner of the UI-only output frame callback
//! `FinishRetailAlternateOutputRenderCallback` 05308C40 (spec
//! `docs/engine/native-renderer-spec/S8-alternate-output`, cuts K0..K9).
//!
//! The callback begins the frame (05308C5F, native non-admitted begin), publishes the rotating
//! constants / post-admission / decoration / skin work through their entry cuts, sets the pass
//! mode 0xBB (K0, the shared frame-mode owner), activates its camera stock (05308D65), binds and
//! clears the output (K2), draws the ordered-UI records with order >= 10000 through the stock walk
//! 053092F7..05309373 (record draw virtuals are the same native ordered-UI owners the regular route
//! reaches from 018E4600), closes the UI scope and composites (K7), and tail-jumps to the shared
//! frame end (01A1E520: finish mode 01A1E551, finish and present 01A1E599).
//!
//! Output structure (orchestrator r436 decision 2): stock binds the console primary and draws the
//! UI straight into it. Natively the route uses the regular route's structure: K2 binds the
//! offscreen colour (+ depth) the regular tail selects in the current transient mode (mode 0: the
//! regular targets of 05307B86/05307ECE; mode 1: the published scene colour [0BF1A5C0] with the
//! stock scene depth, which the callback's rbx already equals) through the shared attachment owner,
//! clears it with the title colour [AFAD5D8] (the primary gets the regular preclear to 0), the
//! records draw into it through the unchanged ordered-UI owners, and K7 composites it into the
//! primary with the regular composite owner (`regular_output(image, Some(colour), tls)`, the
//! 0113D213 path). The composite blends ONE / ONE_MINUS_SRC_ALPHA over the zero preclear, so the
//! SDR image equals stock (clear colour + UI records, no scene).
//!
//! Every operation enters through [`skylinevice_alternate_output`] from a byte-checked thunk
//! (`tools/title-startup/installers/ui/attach_ps5_alternate_output.py`). Return 1 continues at the
//! cut's rejoin; 0 is a refusal the thunk turns into its focused trap (already logged).
//! Selection probes (05308C40 entry and the three queue sites) enter through
//! [`skylinevice_alternate_output_probe`], which only logs.
use super::startup_regular_ui;
use super::startup_arena_regular_composition::regular_output;
use super::{WORKER_CONTEXT, effect_bridge_result, trace_renderer_frame};
use anyhow::{Context, Result, bail, ensure};
use sv_core::startup_guard_log::observe_once;

const SHIFT: usize = 0x10000;

/// Operations of [`skylinevice_alternate_output`] (thunk `esi`).
pub(crate) mod op {
    /// K1 05308D82: raster/depth/colour-mask presets (ctx only). Logs the preset ids.
    pub const PRESETS: u32 = 0;
    /// K2 05308F72: p0 = colour r15, p1 = depth rbx, p2 = HDR flag r12b.
    pub const ATTACHMENTS: u32 = 1;
    /// K3 053090BC: HDR / secondary second target (block O). Logs and skips.
    pub const SECOND_TARGET: u32 = 2;
    /// K5 053092AE: `011EE4D0(0, 8)` end of the UI pass. p0 = title TLS pointer.
    pub const END_OF_PASS: u32 = 3;
    /// K7 053093BE: p0 = title TLS pointer (`TLS + 0x1340`).
    pub const CLOSE_UI: u32 = 4;
    /// K8a 05309677: `02F5F0C0(rdi, rsi)` HDR blend of the separate UI. p0 = rdi, p1 = rsi.
    pub const HDR_BLEND: u32 = 5;
    /// K8b 05309686: `064FDA40(0, rsi, 1)` HDR -> primary transform. p1 = rsi.
    pub const HDR_TO_PRIMARY: u32 = 6;
    /// K9 053093F1: optional IM blit texture slot (block U).
    pub const IM_SLOT: u32 = 7;
}

/// Stock 0530901F..0530907E: `dword [AFAD5D8]` -> `(c & ff, c >> 8 & ff, c >> 16 & ff, c >> 24)`
/// converted with `vcvtdq2ps` and multiplied by the f32 `1/255` at 09C7CBC8 (0x3B808081): byte 0
/// is red. The stock default `0xFF000000` is the regular tuple (0, 0, 0, 1).
pub(crate) fn unpack_clear_rgba8(packed: u32) -> [f32; 4] {
    const SCALE: f32 = f32::from_bits(0x3b80_8081);
    std::array::from_fn(|lane| ((packed >> (8 * lane)) & 0xff) as f32 * SCALE)
}

/// Stock 05309336..05309349 (and the second half of `DrawOrderedUiRecordBanks` 018E4600): a
/// record of the active bank is drawn after the HDR composite iff `+0x10 == 1`, `+0x11 == 0`
/// and the signed order `+8 >= 10000`.
pub(crate) fn draws_post_hdr_record(enabled: u8, hidden: u8, order: i32) -> bool {
    enabled == 1 && hidden == 0 && order >= 10000
}

/// Stock 011EE70C..011EE754: the deferred quad bank of the render-thread buffer index is
/// `RetailDeferredUiQuadBanks + 0x7D08 * index`, its record count the u32 at `+0x7D00`.
pub(crate) fn deferred_quad_bank(base: usize, index: i32) -> (usize, usize) {
    let bank = base.wrapping_add((index as isize as usize).wrapping_mul(0x7d08));
    (bank, bank + 0x7d00)
}

/// The two title-visible stores of `011EE4D0` (011EE4EB, 011EE4F2), in stock order.
pub(crate) const END_OF_PASS_STORES: [(&str, u8); 2] =
    [("RetailUiPassEndFlagC353120", 0), ("RetailUiPassEndFlagA96CC44", 1)];

fn va(name: &str) -> usize {
    match name {
        "RetailUiPassEndFlagC353120" => sv_core::sym!("RetailUiPassEndFlagC353120"),
        "RetailUiPassEndFlagA96CC44" => sv_core::sym!("RetailUiPassEndFlagA96CC44"),
        _ => unreachable!("unknown alternate-output store {name}"),
    }
}

/// # Safety
/// Byte-checked thunks of the alternate-output callback pass the mapped title image, the
/// operation and its stock operands (see [`op`]).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_alternate_output(
    image: *mut u8,
    operation: u32,
    p0: usize,
    p1: usize,
    p2: usize,
) -> u32 {
    effect_bridge_result("alternate output", || {
        ensure!(!image.is_null(), "missing title image");
        unsafe { dispatch(image, operation, [p0, p1, p2]) }
    })
    .unwrap_or(0)
}

unsafe fn dispatch(image: *mut u8, operation: u32, p: [usize; 3]) -> Result<u32> {
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let half = |va: usize| unsafe { image.add(va + SHIFT).cast::<u16>().read_unaligned() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    match operation {
        op::PRESETS => {
            // Native passes derive their pipeline state; the presets are logged, not stored.
            let (raster, depth, mask) = (byte(sv_core::sym!("StartupRasterPreset1StateId")),
                half(sv_core::sym!("RetailDepthLessStateId")), half(sv_core::sym!("StartupColorMaskAllStateId")));
            observe_once("alternate output state presets", u64::from(raster) | u64::from(depth) << 8 | u64::from(mask) << 24, || {
                format!("05308D82 raster preset {raster:#x}, depth {depth:#06x}, colour mask {mask:#06x} (ctx only; native passes derive their state, skipped to 05308E5D)")
            });
            Ok(1)
        }
        op::ATTACHMENTS => unsafe { attachments(image, p[0], p[1], p[2] as u8) }.map(|()| 1),
        op::SECOND_TARGET => {
            observe_once("alternate output refusal", 0x0530_90bc, || format!(
                "K3 053090BC HDR/secondary second target (block O, PrepareSelectedRenderTargets 053091AE + clear 05309278) \
                 has no native owner: E7BBBB4={:#x}, E7BBAAC={:#x}, BF1A5B8={:#x}; block skipped to 0530927D",
                byte(sv_core::sym!("RendererHdrOutputEnable")), byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable")),
                byte(sv_core::sym!("ArenaAttachGlobal1232"))));
            Ok(1)
        }
        op::END_OF_PASS => unsafe { end_of_pass(image, p[0] as *const u8) }.map(|()| 1),
        op::CLOSE_UI => unsafe { close_ui(image, p[0] as *const u8) }.map(|()| 1),
        op::HDR_BLEND => {
            observe_once("alternate output refusal", 0x0530_9677, || format!(
                "K8a 05309677 BlendSeparateUiIntoHdrScene 02F5F0C0(ui {:#x}, colour {:#x}) (HDR arm, pass 28 \
                 CS_BLIT_UI_SDR_TO_BACKBUFFER) has no native owner; call skipped", p[0], p[1]));
            Ok(1)
        }
        op::HDR_TO_PRIMARY => {
            observe_once("alternate output refusal", 0x0530_9686, || format!(
                "K8b 05309686 TransformCompositedHdrSceneToPrimary 064FDA40(0, colour {:#x}, 1) (ACES, pass 26) \
                 has no native owner; call skipped", p[1]));
            Ok(1)
        }
        op::IM_SLOT => {
            let semantic = half(sv_core::sym!("g_retailImBlitOptionalTextureSemantic"));
            if semantic != 0 {
                observe_once("alternate output refusal", 0x0530_93f1 ^ u64::from(semantic) << 32, || format!(
                    "K9 053093F1 optional IM blit texture slot: semantic {semantic:#06x} (slot {}, bit {}), view \
                     [RetailImOptionalContextImage {:#x}]+0x28 has no native owner (regular route has none); block skipped",
                    semantic >> 2, semantic & 3, qword(sv_core::sym!("RetailImOptionalContextImage"))));
            }
            Ok(1)
        }
        _ => bail!("unknown alternate-output operation {operation}"),
    }
}

/// The offscreen colour/depth pair the regular tail selects in the current transient mode
/// (`skylinevice_record_regular_attachments` arms): mode 0 the regular targets (05307B86 colour,
/// 05307ECE depth), mode 1 the published scene colour `[0BF1A5C0]` (scene attachment 7) with the
/// stock scene depth (the callback's rbx, computed at 05308E6D..05308E9D like 0113CA7F..CAAF).
unsafe fn offscreen_selection(image: *const u8, stock_depth: usize) -> Result<(usize, usize)> {
    let mode = unsafe { image.add(sv_core::sym!("RetailTransientRendererMode") + SHIFT).read() };
    match mode {
        0 => {
            let targets = super::REGULAR_TARGETS.lock().ok().context("regular attachment lock poisoned")?;
            let color = targets[0].as_ref().with_context(|| format!(
                "alternate output has no offscreen UI colour in transient mode 0: the regular colour 05307B86 \
                 is not live (released by the handoff drain 0113D58D?); stock depth {stock_depth:#x}"))?;
            let depth = targets[1].as_ref().context("alternate output: regular colour without its regular depth 05307ECE")?;
            Ok((color.binding().title, depth.binding().title))
        }
        1 => {
            let color = unsafe { image.add(sv_core::sym!("OutputMode1SceneColorTargetImageOperand24") + SHIFT).cast::<usize>().read_unaligned() };
            ensure!(color != 0, "alternate output: transient mode 1 without the published scene colour [0BF1A5C0]");
            Ok((color, stock_depth))
        }
        mode => bail!("alternate output in unknown transient mode {mode}"),
    }
}

/// K2 05308F72..05309092: stock binds r15 (the console primary, the native primary token after
/// K2a) and rbx and clears to `[AFAD5D8]`. Natively: bind the regular route's offscreen UI colour
/// and depth through the shared attachment owner, clear it to the title colour, open the UI scope
/// and set the bound flag.
unsafe fn attachments(image: *mut u8, stock_color: usize, stock_depth: usize, hdr: u8) -> Result<()> {
    let packed = unsafe { image.add(sv_core::sym!("RetailAlternateOutputClearRgba8") + SHIFT).cast::<u32>().read_unaligned() };
    let clear = unpack_clear_rgba8(packed);
    ensure!(stock_color == super::startup_arena_regular_composition::regular_primary_token(),
        "alternate output selected colour {stock_color:#x} is not the primary (HDR {hdr}: the HDR arm [0BF1A5B0] has \
         no native owner; K2a refused when 0)");
    let (color, depth) = unsafe { offscreen_selection(image, stock_depth) }?;
    unsafe { super::record_regular_attachments_with_clear(image, color, depth, clear) }?;
    let output = startup_regular_ui::ui_default_output()?;
    let frame_key = WORKER_CONTEXT.with_borrow_mut(|context| -> Result<_> {
        let (owner, _) = context.binding.context("missing alternate output renderer")?;
        let viewport = context.slot.cpu_state(owner)?.defaults.viewport;
        let frame = context.first_frame.as_mut().context("missing alternate output frame")?;
        let pass = frame.regular_pass.as_ref().context("missing alternate output attachments")?;
        ensure!(frame.owner == owner && frame.mode == Some(0xbb)
            && frame.regular_ui.is_none() && frame.regular_snapshot.is_none()
            && frame.commands.active().is_some_and(|active| active.key() == pass.frame),
            "alternate output UI scope does not follow its attachments");
        // Saved attachment state of the scope (regular: phase 1 at SaveRegularAttachmentSelection).
        frame.regular_snapshot = Some(viewport);
        frame.regular_ui = Some(startup_regular_ui::RegularUiState::alternate_output(pass.frame, output));
        Ok(pass.frame)
    })?;
    unsafe { startup_regular_ui::startup_ui_context::alternate_output_bind(image as usize, color, depth) }?;
    if trace_renderer_frame(frame_key.epoch()) {
        eprintln!("SkylineVice alternate output bound offscreen colour {color:#x}, depth {depth:#x} (stock primary, depth \
            {stock_depth:#x}) and cleared to {clear:?} ([AFAD5D8] = {packed:#010x}) for {frame_key:?}; UI scope open");
    }
    Ok(())
}

/// K5 053092AE: `011EE4D0(0, 8)` for this caller. Title-visible CPU effects in stock order:
/// 1. 011EE4EB/011EE4F2: `C353120 = 0`, `A96CC44 = 1`;
/// 2. 011EE4F9 `011FF620` with `[09C7A2DC]`: `RetailFrameBitZeroConstantSource` row float `+0x0`
///    and `RetailFrameDirtyPhaseMasks` (`set_frame_context_float`);
/// 3. 011EE50B `0260E610(1)` with `[09C7A2DC]`: the same at `+0xC`;
/// 4. 011EE70C deferred quad walk: the loop itself stores nothing; each record goes to
///    `06E38DB0`, which has no native owner (`startup_bink_ui_frame.rs`, caller
///    ScriptDefaultTexture is not served): logged once with the count and skipped;
/// 5. 011EE9DB tail `0260E610(0)` with `[09C7A2DC]` (an ordered-equal no-op after 3 unless it
///    changed).
/// The context work (presets, colour mask, constants, IM slot restore, `ctx+0x20` dirty bits) is
/// the renderer's.
unsafe fn end_of_pass(image: *mut u8, tls: *const u8) -> Result<()> {
    use crate::native_renderer_context::{CameraCells, set_frame_context_float};
    ensure!(!tls.is_null(), "missing title TLS");
    for (name, value) in END_OF_PASS_STORES {
        unsafe { image.add(va(name) + SHIFT).write(value) };
    }
    let word = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    let value = f32::from_bits(word(sv_core::sym!("RetailUiPassEndFrameFloat")));
    let cells = CameraCells::from_image(image as usize);
    for (offset, function) in FRAME_FLOAT_SETTERS[..2].iter().copied() {
        unsafe { set_frame_context_float(&cells, tls as usize, offset, value, function) };
    }
    // 011EE70C: deferred 80-byte quads of the render-thread buffer bank (sub_6E38DB0 each).
    let index = word(sv_core::sym!("RetailRenderThreadBufferIndex")) as i32;
    let (bank, count_va) = deferred_quad_bank(sv_core::sym!("RetailDeferredUiQuadBanks"), index);
    if (0..2).contains(&index) {
        let count = word(count_va);
        if count != 0 {
            observe_once("alternate output deferred quads", u64::from(count) | (index as u64) << 32, || format!(
                "011EE4D0 deferred quad bank {bank:#x} (index {index}) holds {count} records (sub_6E38DB0 each); \
                 no native owner of 06E38DB0 (script quad, 06E3A5AC not served): not drawn, its CPU stores not replayed"));
        }
    } else {
        observe_once("alternate output deferred quads", 0xffff_0000_0000 | u64::from(index as u32), || format!(
            "011EE4D0 render-thread buffer index {index} is outside the two deferred quad banks; not read"));
    }
    let (offset, function) = FRAME_FLOAT_SETTERS[2];
    unsafe { set_frame_context_float(&cells, tls as usize, offset, value, function) };
    unsafe { observe_post_hdr_records(image) };
    Ok(())
}

/// `011EE4D0`'s frame float setters in stock order: (row offset, stock function).
pub(crate) const FRAME_FLOAT_SETTERS: [(usize, &str); 3] =
    [(0, "011FF620"), (0xC, "0260E610(1)"), (0xC, "0260E610(0)")];

/// Log once which ordered-UI records the stock walk 053092F7 will draw (order >= 10000).
unsafe fn observe_post_hdr_records(image: *const u8) {
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let word = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    if byte(sv_core::sym!("RetailFrameSchedulerEnableByte")) != 1 || byte(sv_core::sym!("RetailOrderedUiBankWalkEnable")) != 1 {
        return;
    }
    let bank = word(sv_core::sym!("MenuWitnessR56MenuN5Operand0AFAA0E4")) as usize;
    if bank > 1 {
        return;
    }
    let count = word(sv_core::sym!("MenuWitnessR56MenuN5Operand0AFAA0D8") + 4 * bank) as i32;
    let mut record = qword(sv_core::sym!("MenuWitnessR56MenuN5Operand0AFAA0C0") + 8 * bank) as *const u8;
    let base_stride = image as usize + sv_core::sym!("ReturnRetailOrderedRecordBaseStride") + SHIFT;
    let mut drawn = Vec::new();
    for _ in 0..count.clamp(0, 256) {
        if record.is_null() {
            break;
        }
        let vtable = unsafe { record.cast::<usize>().read_unaligned() };
        if vtable == 0 {
            break;
        }
        let stride = if unsafe { (vtable as *const u8).add(0x18).cast::<usize>().read_unaligned() } == base_stride {
            0x30
        } else {
            unsafe { (vtable as *const u8).sub(0x18).cast::<usize>().read_unaligned() }
        };
        let (enabled, hidden, order) = unsafe { (record.add(0x10).read(), record.add(0x11).read(), record.add(8).cast::<i32>().read_unaligned()) };
        if draws_post_hdr_record(enabled, hidden, order) {
            drawn.push((order, vtable.wrapping_sub(image as usize + SHIFT)));
        }
        if stride == 0 || stride > 0x1000 {
            break;
        }
        record = unsafe { record.add(stride) };
    }
    let key = drawn.iter().fold(count as u64, |key, (order, vtable)| key.rotate_left(7) ^ (*order as u64) ^ (*vtable as u64) << 20);
    observe_once("alternate output post-HDR UI records", key, || format!(
        "bank {bank}: {count} records, {} drawn by the stock walk 053092F7 into the offscreen UI colour (order >= 10000) as (order, vtable ELF VA): {drawn:x?}",
        drawn.len()));
}

/// K7 053093BE..053093D5: stock `if (+0x1222C == 1) +0x1222C = 0`; then the UI scope is closed
/// (the regular route's D122 restore) and the offscreen UI colour is composited into the primary
/// with the restored camera (the regular route's D213 `regular_output(image, Some(colour), tls)`).
/// The camera is the one the callback activated at 05308D65 (`RendererStartupContextArray[idx]`,
/// same index math as 0113D1EA).
unsafe fn close_ui(image: *mut u8, tls: *const u8) -> Result<()> {
    ensure!(!tls.is_null(), "missing title TLS");
    let flag = unsafe { startup_regular_ui::startup_ui_context::alternate_output_take_dirty(image as usize) }?;
    if !flag {
        observe_once("alternate output bound flag", 0, || {
            "053093C5 bound flag was already clear before the UI scope closed (a record draw consumed it); stock skips the store".to_owned()
        });
    }
    unsafe { startup_regular_ui::restore_regular_ui_attachments(image, tls) }?;
    let color = WORKER_CONTEXT.with_borrow(|context| -> Result<usize> {
        let frame = context.first_frame.as_ref().context("missing alternate output frame")?;
        let pass = frame.regular_pass.as_ref().context("missing alternate output attachments")?;
        ensure!(!pass.color_is_primary, "alternate output pass lost its offscreen colour");
        Ok(pass.color.as_ref().context("missing alternate output offscreen colour")?.0.binding().title)
    })?;
    unsafe { regular_output(image, Some(color), tls) }
}

/// Log-once selection probe at 05308C40 entry and the three queue sites (spec S8 section 1).
/// Never refuses; the stock instruction is replayed by the thunk.
///
/// # Safety
/// `image` is the mapped title; `site` the probe's ELF VA; `register` the thunk's raw `rax`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_alternate_output_probe(image: *const u8, site: u32, register: usize) -> u32 {
    if image.is_null() {
        return 1;
    }
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let word = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    let gates = [
        u64::from(word(sv_core::sym!("g_retailRegularRendererLifecycleMode"))),
        u64::from(byte(sv_core::sym!("RetailAlternateOutputRetireRequest"))),
        u64::from(byte(sv_core::sym!("RetailAlternateOutputSelectByteC353121"))),
        u64::from(byte(sv_core::sym!("RendererHdrOutputEnable"))),
        u64::from(byte(sv_core::sym!("RetailTransientRendererMode"))),
        u64::from(byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable"))),
        u64::from(word(sv_core::sym!("g_retailRegularRendererAdmissionState"))),
    ];
    let components = qword(sv_core::sym!("RetailRendererComponentTable"));
    let key = gates.iter().fold(u64::from(site) << 32, |key, gate| key.rotate_left(5) ^ gate)
        ^ (register as u64 & 0xff) << 56;
    observe_once("alternate output selection", key, || format!(
        "site {site:08X}: AFAD5F0 lifecycle {}, AFAD5DC {}, C353121 {}, E7BBBB4 {}, E384158 {}, E7BBAAC {}, \
         AFAEDF0 admission {}, E76F518 {components:#x}, rax {register:#x}{}",
        gates[0], gates[1], gates[2], gates[3], gates[4], gates[5], gates[6],
        crate::startup_frame_admission::current().map_or(String::new(), |marker| format!(", native frame {marker:?}"))));
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_unpack_matches_the_stock_lanes() {
        // Stock default 0xFF000000 is the regular route's (0, 0, 0, 1).
        assert_eq!(unpack_clear_rgba8(0xff00_0000).map(f32::to_bits), [0, 0, 0, 1.0f32.to_bits()]);
        // Byte 0 is red, byte 3 alpha; each lane is byte * f32(1/255).
        let [r, g, b, a] = unpack_clear_rgba8(0x8040_20ff);
        assert_eq!(r, 1.0);
        assert_eq!(g, 32.0 * f32::from_bits(0x3b80_8081));
        assert_eq!(b, 64.0 * f32::from_bits(0x3b80_8081));
        assert_eq!(a, 128.0 * f32::from_bits(0x3b80_8081));
        // f32 1/255 is the constant at 09C7CBC8, and every byte round-trips through UNORM8.
        assert_eq!(f32::from_bits(0x3b80_8081), 1.0f32 / 255.0);
        for value in 0..=255u32 {
            let lane = unpack_clear_rgba8(value)[0];
            assert_eq!((lane * 255.0).round() as u32, value);
        }
    }

    #[test]
    fn post_hdr_selection_is_the_stock_range() {
        assert!(draws_post_hdr_record(1, 0, 10000));
        assert!(draws_post_hdr_record(1, 0, i32::MAX));
        assert!(!draws_post_hdr_record(1, 0, 9999));
        assert!(!draws_post_hdr_record(1, 0, -1));
        assert!(!draws_post_hdr_record(0, 0, 20000));
        assert!(!draws_post_hdr_record(2, 0, 20000));
        assert!(!draws_post_hdr_record(1, 1, 20000));
    }

    #[test]
    fn end_of_pass_replays_the_stock_stores_in_order() {
        assert_eq!(END_OF_PASS_STORES, [("RetailUiPassEndFlagC353120", 0), ("RetailUiPassEndFlagA96CC44", 1)]);
        let mut image = vec![0xaau8; 0x10];
        // Replay against a fake image with the two cells at offsets 3 and 9.
        let cells = |name: &str| if name == "RetailUiPassEndFlagC353120" { 3 } else { 9 };
        for (name, value) in END_OF_PASS_STORES {
            image[cells(name)] = value;
        }
        assert_eq!((image[3], image[9]), (0, 1));
    }

    #[test]
    fn end_of_pass_frame_floats_follow_011ee4d0() {
        assert_eq!(FRAME_FLOAT_SETTERS, [(0, "011FF620"), (0xC, "0260E610(1)"), (0xC, "0260E610(0)")]);
    }

    #[test]
    fn deferred_bank_addressing() {
        assert_eq!(deferred_quad_bank(0x0c34_2ee0, 0), (0x0c34_2ee0, 0x0c34_2ee0 + 0x7d00));
        assert_eq!(deferred_quad_bank(0x0c34_2ee0, 1), (0x0c34_2ee0 + 0x7d08, 0x0c34_2ee0 + 0x7d08 + 0x7d00));
    }
}
