//! Job 30 (`02DA4F70`) UI half, the parts independent of the postfx recorders (brief AD5,
//! contract `docs/engine/boundary-coverage/batch-live1/AB11-job30-ui-contract.md`).
//!
//! * (a) [`Job30UiScope`]: the job-scoped Scaleform target override set from the step-4
//!   selection ([`OutputSelection::ui_target`]) and read first by
//!   `ui/startup_sf_default_target` (`0050E3BE` cut). It carries the engine colour/depth view
//!   records the stock `0050E700` RenderTarget holder retains. No engine view record exists for
//!   the primary output (AB11 section 9 item 3) and no adopted record exists for the other arms,
//!   so `records` is `None` today and the default-target cut takes the stock null-context route
//!   (nothing drawn, logged by name).
//! * (b) [`fade_draws`]: the `sub_5251F00` entry gate, decoded from the ELF bytes
//!   `05251F00..05251F70` (not the pseudoc, which lost the `vucomiss` branches):
//!
//!   | ELF VA | bytes | meaning |
//!   |---|---|---|
//!   | `05251F19..05251F29` | `mov rax,[0DC90BE0]; test; je; cmp dword [rax+14h],0; jne exit` | `DC90BE0 == 0 \|\| [DC90BE0+0x14] == 0` |
//!   | `05251F2F` | `cmp qword [0E7688D8],0; je exit` | `E7688D8 != 0` |
//!   | `05251F3D` | `vmovss xmm0,[0AF0AD7C]` | fade value `UiCompositeFadeValue` |
//!   | `05251F45..05251F48` | `test dil,dil; je 05251F62` | arg 0 skips the blend-id byte test |
//!   | `05251F4E..05251F5D` | `vucomiss xmm0,0; jbe 05251F62; cmp byte [0AF0AD81],0; jne 05251F70; jmp exit` | arg 1: fade > 0 and `BYTE1(UiCompositeFadeState)` |
//!   | `05251F62..05251F6A` | `vucomiss xmm0,0; jbe exit` | fade > 0 (both args), then the draw block `05251F70` |
//!
//!   So `sub_5251F00(0)` draws the fade whenever the CPU gate holds and fade > 0 (it is **not**
//!   a no-op, contrary to AB11 finding 2); `(1)` additionally needs the blend-id byte. The draw
//!   block selects `v509`-or-null as colour, no depth, and calls `RetailFadeDraw 08C10070`.
//! * (c) [`qr_gate`]: `DrawRetailQrCode 0647F440` request byte
//!   `QrResourcesRequestsRva[1966 * (1 - QrResourcesRequestSelectorRva)]` (pseudoc 87-89).
//! * (d) [`Step7Gates`] / [`observe_bank_block`]: log-once observations of the step-6/7 gate
//!   bytes at `02DA7683` and the step-5a count `dword_CD27E70`.
//!
//! Native draw owners: the fade recorder (`ui/startup_ui_composite.rs::record_fade`) and the
//! Scaleform HAL draws (`ui/startup_sf_hal_draw.rs`) record only into the regular callback's
//! ordered UI pass (`WORKER_CONTEXT.first_frame.regular_pass`, non-primary RGBA8 scene colour);
//! neither has a job-30 target. Every requested draw here is therefore omitted by name.

use std::cell::RefCell;
use std::num::NonZeroUsize;

use super::output_select::{
    ColorArm, DepthArm, HDR_OUTPUT_ENABLE, ORDERED_UI_OUTPUT_POLICY, ORDERED_UI_SOURCE_ENABLE, OutputSelection,
    SECONDARY_OUTPUT_ENABLE, SelectorTitle, TRANSIENT_RENDERER_MODE,
};

/// `sub_5251F00` gate cells (ELF VA, decoded above).
pub(crate) const FADE_SUPPRESS_OWNER: u32 = 0x0DC9_0BE0;
pub(crate) const FADE_SUPPRESS_FIELD: u64 = 0x14;
pub(crate) const FADE_ENABLE_OWNER: u32 = 0x0E76_88D8;
pub(crate) const FADE_VALUE: u32 = 0x0AF0_AD7C;
pub(crate) const FADE_BLEND_GATE_BYTE: u32 = 0x0AF0_AD81;
/// `QrResourcesRequestsRva` (two records of 1966 u16) and `QrResourcesRequestSelectorRva`.
pub(crate) const QR_REQUESTS: u32 = 0x0BF0_1080;
pub(crate) const QR_REQUEST_BYTES: i64 = 1966 * 2;
pub(crate) const QR_REQUEST_SELECTOR: u32 = 0x0BF0_2F8C;
/// Step 5a ordered-UI rectangle payload count (`02DA550F`, pseudoc 479).
pub(crate) const ORDERED_UI_RECT_COUNT: u32 = 0x0CD2_7E70;

// ---------------------------------------------------------------------------------------------
// (a) Scaleform target override.
// ---------------------------------------------------------------------------------------------

/// The job-30 step-4 UI target, as the Scaleform default-target cut should see it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Job30UiTarget {
    pub view: u32,
    /// [`OutputSelection::ui_target`].
    pub arm: ColorArm,
    pub cell: u64,
    pub depth: DepthArm,
    /// Engine `(colour, depth)` view records over the target's native image, for stock
    /// `0050E700`. `None`: no record exists for this arm (primary output: none adopted).
    pub records: Option<(NonZeroUsize, NonZeroUsize)>,
}

thread_local! {
    static JOB30_UI_TARGET: RefCell<Option<Job30UiTarget>> = const { RefCell::new(None) };
}

/// The override of the running job 30 on this thread, if any.
pub(crate) fn current_target() -> Option<Job30UiTarget> {
    JOB30_UI_TARGET.with_borrow(|cell| *cell)
}

/// Holds the override for the rest of the job body; cleared on drop (the job's end, including
/// early `?` returns).
pub(crate) struct Job30UiScope(());

impl Job30UiScope {
    pub(crate) fn enter(target: Job30UiTarget) -> Self {
        JOB30_UI_TARGET.with_borrow_mut(|cell| *cell = Some(target));
        Job30UiScope(())
    }
}

impl Drop for Job30UiScope {
    fn drop(&mut self) {
        JOB30_UI_TARGET.with_borrow_mut(|cell| *cell = None);
    }
}

/// Build the override from the step-4 selection. The engine view records are resolved per arm;
/// none exists yet for any arm (logged once per arm).
pub(crate) fn target_for(view: u32, selection: &OutputSelection) -> Job30UiTarget {
    let (arm, cell) = selection.ui_target();
    sv_core::startup_guard_log::observe_once("job 30 ui target record", arm_key(arm), || {
        format!(
            "SkylineVice job 30 (02DA4F70): step-4 UI target {arm:?} (cell {cell:#x}, depth {:?}) has no engine \
             colour/depth view record (the primary output is not a 0386A690 factory target and no record is \
             adopted for it; ordered-UI source / alternate outputs have no native lease): the Scaleform \
             default target 0050E3BE takes the stock null-context route for job 30",
            selection.depth
        )
    });
    Job30UiTarget { view, arm, cell, depth: selection.depth, records: None }
}

pub(crate) fn arm_key(arm: ColorArm) -> u64 {
    match arm {
        ColorArm::AlternateOutput { index } => 0x100 | u64::from(index),
        ColorArm::OrderedUiSource => 0x200,
        ColorArm::SceneModeSelected => 0x300,
        ColorArm::SelectedOutput { index } => 0x400 | u64::from(index),
        ColorArm::Unresolved => 0x500,
    }
}

// ---------------------------------------------------------------------------------------------
// (b) sub_5251F00 fade gate, (c) QR gate.
// ---------------------------------------------------------------------------------------------

/// The CPU and float gate of `sub_5251F00(arg)` (table in the module header): true when stock
/// reaches the draw block `05251F70` (and `RetailFadeDraw 08C10070`).
pub(crate) fn fade_draws(title: &dyn SelectorTitle, arg: bool) -> bool {
    let owner = title.qword(FADE_SUPPRESS_OWNER);
    let suppressed = owner != 0 && title.absolute_qword(owner.wrapping_add(FADE_SUPPRESS_FIELD)) as u32 != 0;
    if suppressed || title.qword(FADE_ENABLE_OWNER) == 0 {
        return false;
    }
    // vucomiss xmm0, 0 / jbe: NaN and values <= 0 exit.
    let fade = f32::from_bits(title.dword(FADE_VALUE));
    if !(fade > 0.0) {
        return false;
    }
    !arg || title.byte(FADE_BLEND_GATE_BYTE) != 0
}

/// `(selector, request byte)` of `DrawRetailQrCode 0647F440` (pseudoc 87-89: `v14 = 1 -
/// (u32)selector; if (LOBYTE(requests[1966 * v14]) != 1) return`).
pub(crate) fn qr_gate(title: &dyn SelectorTitle) -> (u32, u8) {
    let selector = title.dword(QR_REQUEST_SELECTOR);
    let index = 1i64 - i64::from(selector);
    let record = i64::from(QR_REQUESTS).wrapping_add(QR_REQUEST_BYTES.wrapping_mul(index));
    let byte = u32::try_from(record).map_or(0, |va| title.byte(va));
    (selector, byte)
}

// ---------------------------------------------------------------------------------------------
// (d) Gate observations.
// ---------------------------------------------------------------------------------------------

/// Step-6/7 gate bytes at `02DA7683` (AB11 section 4, U3 Q3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Step7Gates {
    pub v509: u64,
    pub hdr_output_bbb4: u8,
    pub secondary_baac: u8,
    pub source_enable_5b8: u8,
    pub policy_b3: u8,
    pub transient_mode: u8,
}

impl Step7Gates {
    pub(crate) fn read(title: &dyn SelectorTitle, selection: &OutputSelection) -> Self {
        Step7Gates {
            v509: selection.source_cell,
            hdr_output_bbb4: title.byte(HDR_OUTPUT_ENABLE),
            secondary_baac: title.byte(SECONDARY_OUTPUT_ENABLE),
            source_enable_5b8: title.byte(ORDERED_UI_SOURCE_ENABLE),
            policy_b3: title.byte(ORDERED_UI_OUTPUT_POLICY),
            transient_mode: title.byte(TRANSIENT_RENDERER_MODE),
        }
    }

    /// One log key per distinct byte combination (and `v509` nullness).
    pub(crate) fn key(&self) -> u64 {
        u64::from(self.v509 != 0) << 40
            | u64::from(self.hdr_output_bbb4) << 32
            | u64::from(self.secondary_baac) << 24
            | u64::from(self.source_enable_5b8) << 16
            | u64::from(self.policy_b3) << 8
            | u64::from(self.transient_mode)
    }
}

pub(crate) fn observe_step7(view: u32, gates: Step7Gates, selection: &OutputSelection) {
    sv_core::startup_guard_log::observe_once("job 30 step 7 gates", gates.key(), || {
        format!(
            "SkylineVice job 30 (02DA4F70) view {view}: 02DA7683 gates v509={:#x} 0E7BBBB4={} 0E7BBAAC={} \
             0BF1A5B8={} 0E7BBBB3={} TransientMode={} (source {:?}, destination {:?})",
            gates.v509,
            gates.hdr_output_bbb4,
            gates.secondary_baac,
            gates.source_enable_5b8,
            gates.policy_b3,
            gates.transient_mode,
            selection.source,
            selection.destination
        )
    });
}

/// Step 5a `dword_CD27E70` (ordered-UI turbulent-displace / `DeadEyeTargets` rectangles):
/// logged once per value class (zero / nonzero), returns the count.
pub(crate) fn observe_bank_block(title: &dyn SelectorTitle) -> u32 {
    let count = title.dword(ORDERED_UI_RECT_COUNT);
    sv_core::startup_guard_log::observe_once("job 30 step 5a CD27E70", u64::from(count != 0), || {
        format!("SkylineVice job 30 (02DA4F70): 02DA550F dword_CD27E70 = {count} (step-5a rectangle payload count)")
    });
    count
}

// ---------------------------------------------------------------------------------------------
// Step 8 in stock order.
// ---------------------------------------------------------------------------------------------

/// What step 8 found requested (each requested draw is omitted by name).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Step8 {
    pub fade_before_qr: bool,
    pub qr_selector: u32,
    pub qr_requested: bool,
    pub fade_after_banks: bool,
}

/// Step 8 (`02DA7836..02DA7876`, pseudoc 2412-2430): `sub_5251F00(0)`, `DrawRetailQrCode`, the
/// scheduler once-byte, `DrawOrderedUiRecordBanks(0)`, `sub_5251F00(1)`.
pub(crate) fn step8(title: &dyn SelectorTitle, target: &Job30UiTarget, omit: &dyn Fn(&'static str, &'static str)) -> Step8 {
    let mut step = Step8 { fade_before_qr: fade_draws(title, false), ..Default::default() };
    if step.fade_before_qr {
        omit(
            "02DA7836 sub_5251F00(0) -> RetailFadeDraw 08C10070 (fade gate holds)",
            "the native fade (startup_ui_composite record_fade) records only into the regular callback's ordered UI \
             pass; no job-30 target",
        );
    }
    let (selector, byte) = qr_gate(title);
    step.qr_selector = selector;
    step.qr_requested = byte == 1;
    sv_core::startup_guard_log::observe_once("job 30 QR gate", u64::from(selector) << 8 | u64::from(byte), || {
        format!(
            "SkylineVice job 30 (02DA4F70): 02DA783B DrawRetailQrCode gate: QrResourcesRequestSelectorRva={selector}, \
             request byte={byte} ({})",
            if byte == 1 { "requested" } else { "not requested: stock returns" }
        )
    });
    if step.qr_requested {
        omit(
            "02DA783B DrawRetailQrCode 0647F440 3-vertex qr_code pass (request byte 1)",
            "the qr_code program (InitializeRetailQrCodeRenderResources technique) is not mapped to a native pass",
        );
    }
    omit(
        "02DA784x RetailFrameSchedulerOwnerOnceByte guard (sub_3E53970), RetailFrameSchedulerEnableByte = 1",
        "stock CPU of the job body; not replayed by the native job (outside brief AD5)",
    );
    if target.records.is_none() {
        omit(
            "02DA7860 DrawOrderedUiRecordBanks(0) 018E4600 (Scaleform HUD record banks < 10000)",
            "the job-30 UI target has no engine view record for the 0050E700 default target, and the Scaleform HAL \
             draw owner records only into the regular callback's ordered UI pass",
        );
    }
    step.fade_after_banks = fade_draws(title, true);
    if step.fade_after_banks {
        omit(
            "02DA7876 sub_5251F00(1) -> RetailFadeDraw 08C10070 (fade gate holds)",
            "the native fade (startup_ui_composite record_fade) records only into the regular callback's ordered UI \
             pass; no job-30 target",
        );
    }
    step
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;
    use crate::native_post::output_select::select;

    #[derive(Default)]
    struct Cells {
        bytes: BTreeMap<u32, u8>,
        dwords: BTreeMap<u32, u32>,
        qwords: BTreeMap<u32, u64>,
        absolute: BTreeMap<u64, u64>,
    }

    impl SelectorTitle for Cells {
        fn byte(&self, va: u32) -> u8 {
            self.bytes.get(&va).copied().unwrap_or(0)
        }
        fn dword(&self, va: u32) -> u32 {
            self.dwords.get(&va).copied().unwrap_or(0)
        }
        fn qword(&self, va: u32) -> u64 {
            self.qwords.get(&va).copied().unwrap_or(0)
        }
        fn absolute_qword(&self, address: u64) -> u64 {
            self.absolute.get(&address).copied().unwrap_or(0)
        }
        fn tls_qword(&self, _offset: usize) -> Option<u64> {
            Some(0)
        }
    }

    #[test]
    fn fade_gate_follows_the_elf_bytes() {
        let mut cells = Cells::default();
        cells.dwords.insert(FADE_VALUE, 0.5f32.to_bits());
        assert!(!fade_draws(&cells, false) && !fade_draws(&cells, true), "E7688D8 == 0 exits");
        cells.qwords.insert(FADE_ENABLE_OWNER, 0x10);
        // Arg 0 needs only fade > 0 (je 05251F62 skips the byte test).
        assert!(fade_draws(&cells, false));
        assert!(!fade_draws(&cells, true), "arg 1 needs byte [0AF0AD81]");
        cells.bytes.insert(FADE_BLEND_GATE_BYTE, 1);
        assert!(fade_draws(&cells, true));
        // DC90BE0 non-null with a nonzero dword at +0x14 suppresses both.
        cells.qwords.insert(FADE_SUPPRESS_OWNER, 0x2000);
        assert!(fade_draws(&cells, false), "+0x14 still zero");
        cells.absolute.insert(0x2014, 0xFFFF_FFFF_0000_0001);
        assert!(!fade_draws(&cells, false) && !fade_draws(&cells, true));
        cells.absolute.insert(0x2014, 0xFFFF_FFFF_0000_0000);
        assert!(fade_draws(&cells, true), "only the low dword is compared");
        for fade in [0.0f32, -1.0, f32::NAN] {
            cells.dwords.insert(FADE_VALUE, fade.to_bits());
            assert!(!fade_draws(&cells, false) && !fade_draws(&cells, true), "fade {fade}: jbe exits");
        }
    }

    #[test]
    fn qr_gate_reads_the_record_opposite_the_selector() {
        let mut cells = Cells::default();
        cells.bytes.insert(QR_REQUESTS + 3932, 1);
        assert_eq!(qr_gate(&cells), (0, 1), "selector 0 reads record 1");
        cells.dwords.insert(QR_REQUEST_SELECTOR, 1);
        assert_eq!(qr_gate(&cells), (1, 0), "selector 1 reads record 0");
        cells.bytes.insert(QR_REQUESTS, 1);
        assert_eq!(qr_gate(&cells), (1, 1));
    }

    #[test]
    fn step7_gates_key_distinguishes_every_byte() {
        let mut cells = Cells::default();
        let base = Step7Gates::read(&cells, &select(&cells)).key();
        for va in [HDR_OUTPUT_ENABLE, SECONDARY_OUTPUT_ENABLE, ORDERED_UI_SOURCE_ENABLE, ORDERED_UI_OUTPUT_POLICY, TRANSIENT_RENDERER_MODE] {
            cells.bytes.insert(va, 1);
            assert_ne!(Step7Gates::read(&cells, &select(&cells)).key(), base, "{va:#x}");
            cells.bytes.remove(&va);
        }
    }

    #[test]
    fn the_override_is_job_scoped() {
        let cells = Cells::default();
        let target = target_for(4, &select(&cells));
        assert_eq!(target.arm, ColorArm::SelectedOutput { index: 0 });
        assert!(target.records.is_none(), "no engine view record for the primary output");
        assert!(current_target().is_none());
        {
            let _scope = Job30UiScope::enter(target);
            assert_eq!(current_target(), Some(target));
        }
        assert!(current_target().is_none(), "cleared at the end of the job");
    }

    #[test]
    fn step8_omits_requested_draws_in_stock_order() {
        let mut cells = Cells::default();
        let target = target_for(0, &select(&cells));
        let seen = RefCell::new(Vec::new());
        let omit = |step: &'static str, _why: &'static str| seen.borrow_mut().push(step);
        let quiet = step8(&cells, &target, &omit);
        assert_eq!((quiet.fade_before_qr, quiet.qr_requested, quiet.fade_after_banks), (false, false, false));
        assert_eq!(seen.borrow().len(), 2, "only the CPU once-byte and the record banks are named");
        seen.borrow_mut().clear();
        cells.qwords.insert(FADE_ENABLE_OWNER, 1);
        cells.dwords.insert(FADE_VALUE, 1.0f32.to_bits());
        cells.bytes.insert(FADE_BLEND_GATE_BYTE, 1);
        cells.bytes.insert(QR_REQUESTS + 3932, 1);
        let all = step8(&cells, &target, &omit);
        assert!(all.fade_before_qr && all.qr_requested && all.fade_after_banks);
        let order: Vec<&str> = seen.borrow().iter().map(|s| &s[..8]).collect();
        assert_eq!(order, ["02DA7836", "02DA783B", "02DA784x", "02DA7860", "02DA7876"]);
    }
}
