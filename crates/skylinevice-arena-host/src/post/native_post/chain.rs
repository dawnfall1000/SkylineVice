//! Native post owner: `PostChain::run` evaluates the PO list in code order
//! (spec S5 section 6 native contract) and the `NativePass` objects exported
//! to the frame-graph registry.
//!
//! GPU recording is delegated to `PostRecorder`s registered per pass id. A
//! pass without a recorder is logged once and skipped, unless its output is
//! the colour the native composition owner reads next (`Missing::RefuseOutput`):
//! then the chain stops with a named refusal instead of compositing undefined
//! data. CPU-visible stock effects decoded so far (the capability cache and the
//! trinity byte at the nine `TEMPORAL_POINTS`) are written by the chain at
//! their passes, independent of recorders. The other direct stores of
//! `global_writes_post.tsv` (AF08870, BF0DE50/51, TAA state BF0E38x..48x,
//! trail/blur cells, dirty masks 0C036A00.., B3D2B48, CD26108) are not
//! reproduced yet: each sits behind a renderer-context or per-pass branch that
//! is not decoded, and the output passes refuse before a frame completes
//! natively (handoff: open items).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use anyhow::{Result, bail};
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, NativePass, PassId, RangeId};

use super::table::{Missing, PASSES, PoDef, TEMPORAL_POINTS, pass_index, segments};
use super::temporal::{self, Selection, TemporalTitle};

/// Native GPU recorder for one pass (one owner per `PO-xx`).
pub(crate) trait PostRecorder: Send + Sync {
    /// Records the pass segment `[first, last]` (tsv seq) into the selected
    /// range. `frame` carries the per-frame native post state.
    fn record(&self, ctx: &mut JobCtx<'_>, frame: &PostFrame, first: u16, last: u16) -> Result<()>;
}

/// Per-frame native post state handed to recorders.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PostFrame {
    /// Argument of 03837D00: -1 main view, else the secondary/UI view index.
    pub view: i32,
    /// Latest temporal selection (after PSML -> TAA2U forcing).
    pub temporal: Option<Selection>,
}

static RECORDERS: OnceLock<RwLock<Vec<Option<Arc<dyn PostRecorder>>>>> = OnceLock::new();

fn recorders() -> &'static RwLock<Vec<Option<Arc<dyn PostRecorder>>>> {
    RECORDERS.get_or_init(|| RwLock::new(vec![None; PASSES.len()]))
}

/// Registers the native recorder of `PO-xx` (before the first native frame).
#[allow(dead_code)]
pub(crate) fn register_recorder(id: &str, recorder: Arc<dyn PostRecorder>) -> Result<()> {
    let Some(index) = pass_index(id) else { bail!("unknown post pass {id}") };
    let mut table = recorders().write().map_err(|_| anyhow::anyhow!("post recorder table poisoned"))?;
    if table[index].is_some() {
        bail!("post pass {id} already has a native recorder");
    }
    table[index] = Some(recorder);
    Ok(())
}

fn recorder(index: usize) -> Option<Arc<dyn PostRecorder>> {
    recorders().read().ok().and_then(|table| table[index].clone())
}

static LOGGED: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

fn log_once(id: &'static str, line: impl FnOnce() -> String) {
    if LOGGED.lock().is_ok_and(|mut seen| seen.insert(id)) {
        eprintln!("SkylineVice native post: {}", line());
    }
}

/// Named refusal raised by an output pass without a recorder.
#[derive(Debug)]
pub(crate) struct OutputRefusal {
    pub pass: &'static str,
    pub why: String,
}

impl std::fmt::Display for OutputRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.pass, self.why)
    }
}

impl std::error::Error for OutputRefusal {}

/// Records one segment of `def`, or applies the missing-recorder policy.
fn record_segment(
    recorder: Option<Arc<dyn PostRecorder>>,
    def: &PoDef,
    ctx: &mut JobCtx<'_>,
    frame: &PostFrame,
    first: u16,
    last: u16,
) -> Result<bool> {
    if let Some(recorder) = recorder {
        recorder.record(ctx, frame, first, last)?;
        return Ok(true);
    }
    match def.missing {
        Missing::Skip => {
            log_once(def.id, || {
                format!(
                    "{} ({}) has no native recorder: logged once, skipped (ranges {:?}, rows {:?})",
                    def.id, def.title, def.ranges, def.spans
                )
            });
            Ok(false)
        }
        Missing::RefuseOutput => Err(OutputRefusal {
            pass: def.id,
            why: format!(
                "{} writes the post output colour that CompositeRetailSelectedColorIntoOutput 02F5F0C0 \
                 (native startup_composition) samples next; no native recorder exists, so the native \
                 post owner refuses instead of compositing undefined data (ranges {:?}, rows {:?})",
                def.title, def.ranges, def.spans
            ),
        }
        .into()),
    }
}

/// `NativePass` view of one PO (registry export, S5 D3). `record` serves the
/// first code segment; `PostChain` drives multi-segment passes (PO-05).
#[allow(dead_code)] // Built by `passes()` for the frame-graph registry.
pub(crate) struct PostPass {
    index: usize,
}

impl NativePass for PostPass {
    fn id(&self) -> PassId {
        PassId(PASSES[self.index].id)
    }

    fn range(&self) -> RangeId {
        PASSES[self.index].first_range()
    }

    fn gate(&self, globals: &EngineGlobals) -> Gate {
        PASSES[self.index].gate(globals)
    }

    fn record(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let def = &PASSES[self.index];
        let frame = PostFrame { view: -1, temporal: None };
        for &(first, last) in def.spans {
            record_segment(recorder(self.index), def, ctx, &frame, first, last)?;
        }
        Ok(())
    }
}

#[allow(dead_code)]
pub(crate) fn passes() -> Vec<Arc<dyn NativePass>> {
    (0..PASSES.len()).map(|index| Arc::new(PostPass { index }) as Arc<dyn NativePass>).collect()
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct PostRunReport {
    /// Pass ids in run order (segments of one pass appear once per segment).
    pub ran: Vec<&'static str>,
    pub gated_off: Vec<&'static str>,
    pub recorded: Vec<&'static str>,
    pub temporal: Vec<Selection>,
    pub ranges: Vec<RangeId>,
}

pub(crate) struct PostChain;

impl PostChain {
    /// `PostChain::run(view)`: every PO segment in code order: gate, select its
    /// ranges, stock CPU effects of the pass, record.
    pub(crate) fn run(view: i32, ctx: &mut JobCtx<'_>, title: &mut dyn TemporalTitle) -> Result<PostRunReport> {
        Self::run_with(view, ctx, title, &recorder)
    }

    /// `run` over an explicit recorder lookup (tests use a local table).
    pub(crate) fn run_with(
        view: i32,
        ctx: &mut JobCtx<'_>,
        title: &mut dyn TemporalTitle,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
    ) -> Result<PostRunReport> {
        Self::preflight(ctx.gates, lookup)?;
        let mut report = PostRunReport::default();
        let mut frame = PostFrame { view, temporal: None };
        for segment in segments() {
            let def = &PASSES[segment.pass];
            if def.gate(ctx.gates) == Gate::Skip {
                if report.gated_off.last() != Some(&def.id) {
                    report.gated_off.push(def.id);
                }
                continue;
            }
            report.ran.push(def.id);
            // The chain selects the pass's first range; a recorder spanning
            // several ranges (PO-14/16/18/19/21/25) switches inside.
            let range = def.first_range();
            if ctx.current_range() != Some(range) {
                ctx.select_range(range)?;
                report.ranges.push(range);
            }
            Self::cpu_effects(def.id, title, &mut frame, &mut report);
            if record_segment(lookup(segment.pass), def, ctx, &frame, segment.first, segment.last)? {
                report.recorded.push(def.id);
            }
        }
        Ok(report)
    }

    /// Refuses before any title write when a gated-on output pass has no
    /// recorder (all such passes are named in one line).
    pub(crate) fn preflight(
        globals: &EngineGlobals,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
    ) -> Result<()> {
        let missing: Vec<&'static str> = PASSES
            .iter()
            .enumerate()
            .filter(|(index, def)| {
                def.missing == Missing::RefuseOutput && def.gate(globals) == Gate::Run && lookup(*index).is_none()
            })
            .map(|(_, def)| def.id)
            .collect();
        let Some(&first) = missing.first() else { return Ok(()) };
        Err(OutputRefusal {
            pass: first,
            why: format!(
                "output passes [{}] have no native recorder; they write the post output colour that \
                 CompositeRetailSelectedColorIntoOutput 02F5F0C0 (native startup_composition) samples next, so the \
                 native post owner refuses instead of compositing undefined data",
                missing.join(" ")
            ),
        }
        .into())
    }

    fn cpu_effects(id: &'static str, title: &mut dyn TemporalTitle, frame: &mut PostFrame, report: &mut PostRunReport) {
        for &(origin, block, owner) in &TEMPORAL_POINTS {
            if owner != id {
                continue;
            }
            let selection = temporal::evaluate(title);
            if selection.forced() {
                log_once("temporal-forced", || {
                    format!(
                        "temporal reconstruction mode {} (PSML) selected at {origin:08X}/{block:08X}: \
                         recorded as TAA2U mode {} (PSML is never run)",
                        selection.title_mode, selection.native_mode
                    )
                });
            }
            frame.temporal = Some(selection);
            report.temporal.push(selection);
        }
    }
}
