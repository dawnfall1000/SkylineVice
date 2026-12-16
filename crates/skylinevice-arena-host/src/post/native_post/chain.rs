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
//!
//! W0 (U3 section 6): every run carries one [`FrameRecord`], the `frame_contract::PostFrame`
//! leased from the existing owners for this call (selected output = the frame's primary lease),
//! or the reason it could not be acquired. Without a record no recorder runs: each pass then
//! follows its missing-recorder policy, so nothing records without its leases.
//!
//! AB3 section 9 / AD1: a PO either has one whole-PO [`PostRecorder`] (`register_recorder`) or
//! per-row [`SiteRecorder`]s (`register_site`), never both. Without a whole-PO recorder the
//! segment walks its rows in tsv order inside the PO child scope: a registered site records its
//! row; an unregistered row follows the PO's missing policy per row (`Skip`: logged once per
//! row; `RefuseOutput`: the whole PO is refused in preflight unless every row has a site).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};

use anyhow::{Result, bail};
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, NativePass, PassId, RangeId};
use sv_frame::recording_scope::{self as scope, BindOwner, Domain, Producer, ScopeRequest};

pub(crate) use super::frame_contract::PostFrame;
use super::table::{Missing, PASSES, PoDef, TEMPORAL_POINTS, pass_index, segments};
use super::temporal::{self, Selection, TemporalTitle};

/// Native GPU recorder for one pass (one owner per `PO-xx`).
pub(crate) trait PostRecorder: Send + Sync {
    /// Records the pass segment `[first, last]` (tsv seq) into the selected
    /// range. `frame` is the leased per-call post frame record (selected output lease, temporal
    /// selection, receipts); a write onto the selected output is reported with
    /// `PostFrame::note_output_write`.
    fn record(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, first: u16, last: u16) -> Result<()>;
}

/// The post frame record of one chain run, or why the owners could not lease one (named; every
/// recorder is then treated as absent for this run).
pub(crate) type FrameRecord = std::result::Result<PostFrame, String>;

static RECORDERS: OnceLock<RwLock<Vec<Option<Arc<dyn PostRecorder>>>>> = OnceLock::new();

fn recorders() -> &'static RwLock<Vec<Option<Arc<dyn PostRecorder>>>> {
    RECORDERS.get_or_init(|| RwLock::new(vec![None; PASSES.len()]))
}

/// One row-level native operation inside a PO span (AB3 section 9). `seq` is the tsv row the
/// chain is at; one recorder may own several rows of one PO.
pub(crate) trait SiteRecorder: Send + Sync {
    /// `Ok(true)` when the row recorded GPU work, `Ok(false)` when its stock behaviour records
    /// nothing (e.g. a zero bank); a refusal records nothing.
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool>;
}

/// Row owners of the post chain: tsv `seq` -> site recorder. A seq belongs to exactly one PO
/// (the table partitions the 214 rows), so the seq alone keys it.
#[derive(Clone, Default)]
pub(crate) struct SiteTable {
    rows: BTreeMap<u16, Arc<dyn SiteRecorder>>,
}

impl SiteTable {
    /// Adds `seqs` of `po` (first registrant per seq wins; a duplicate, an empty list or a seq
    /// outside the PO's spans bails). `has_whole` = the PO already has a whole-PO recorder.
    pub(crate) fn register(&mut self, po: &str, seqs: &[u16], rec: Arc<dyn SiteRecorder>, has_whole: bool) -> Result<()> {
        let Some(index) = pass_index(po) else { bail!("unknown post pass {po}") };
        let def = &PASSES[index];
        if has_whole {
            bail!("post pass {po} has a whole-PO native recorder; register_site and register_recorder are exclusive");
        }
        if seqs.is_empty() {
            bail!("post pass {po}: register_site with no rows");
        }
        for (i, &seq) in seqs.iter().enumerate() {
            if !def.spans.iter().any(|&(a, b)| (a..=b).contains(&seq)) {
                bail!("post pass {po} has no row {seq} (spans {:?})", def.spans);
            }
            if seqs[..i].contains(&seq) || self.rows.contains_key(&seq) {
                bail!("post pass {po} row {seq} already has a native site recorder");
            }
        }
        for &seq in seqs {
            self.rows.insert(seq, rec.clone());
        }
        Ok(())
    }

    pub(crate) fn get(&self, seq: u16) -> Option<Arc<dyn SiteRecorder>> {
        self.rows.get(&seq).cloned()
    }

    /// Any row of the PO has a site.
    pub(crate) fn any(&self, def: &PoDef) -> bool {
        def.spans.iter().any(|&(a, b)| self.rows.range(a..=b).next().is_some())
    }

    /// Every row of every span of the PO has a site.
    pub(crate) fn owns_all(&self, def: &PoDef) -> bool {
        def.spans.iter().all(|&(a, b)| (a..=b).all(|seq| self.rows.contains_key(&seq)))
    }

    /// Unowned rows of the PO (for the refusal line).
    fn unowned(&self, def: &PoDef) -> Vec<u16> {
        def.spans.iter().flat_map(|&(a, b)| a..=b).filter(|seq| !self.rows.contains_key(seq)).collect()
    }
}

static SITES: OnceLock<RwLock<SiteTable>> = OnceLock::new();
/// Serializes `register_recorder` / `register_site` so their exclusivity check is atomic.
static REGISTRATION: Mutex<()> = Mutex::new(());

fn sites() -> &'static RwLock<SiteTable> {
    SITES.get_or_init(|| RwLock::new(SiteTable::default()))
}

fn site_snapshot() -> SiteTable {
    sites().read().map(|table| table.clone()).unwrap_or_default()
}

/// Registers the native recorder of `PO-xx` (before the first native frame).
#[allow(dead_code)]
pub(crate) fn register_recorder(id: &str, recorder: Arc<dyn PostRecorder>) -> Result<()> {
    let _serial = REGISTRATION.lock().map_err(|_| anyhow::anyhow!("post registration lock poisoned"))?;
    let Some(index) = pass_index(id) else { bail!("unknown post pass {id}") };
    if sites().read().map_err(|_| anyhow::anyhow!("post site table poisoned"))?.any(&PASSES[index]) {
        bail!("post pass {id} has native site recorders; register_recorder and register_site are exclusive");
    }
    let mut table = recorders().write().map_err(|_| anyhow::anyhow!("post recorder table poisoned"))?;
    if table[index].is_some() {
        bail!("post pass {id} already has a native recorder");
    }
    table[index] = Some(recorder);
    Ok(())
}

/// Registers `rec` as the native owner of rows `seqs` of `po` (before the first native frame).
/// Bails if the PO has a whole-PO recorder or a row is already taken (AB3 section 9).
#[allow(dead_code)] // Registered by the wave-1/2 site owners (rec_postfx, rec_blur users).
pub(crate) fn register_site(po: &str, seqs: &[u16], rec: Arc<dyn SiteRecorder>) -> Result<()> {
    let _serial = REGISTRATION.lock().map_err(|_| anyhow::anyhow!("post registration lock poisoned"))?;
    let has_whole = pass_index(po).is_some_and(|index| recorder(index).is_some());
    sites()
        .write()
        .map_err(|_| anyhow::anyhow!("post site table poisoned"))?
        .register(po, seqs, rec, has_whole)
}

/// Row sites of the shared native recorders (AD2 `rec_blur`: PO-18 row 101, PO-28 rows 212/214),
/// registered once before the first native chain run. A registration failure is logged; the
/// rows then follow their PO's missing policy.
fn ensure_builtin_sites() {
    static BUILTIN: Once = Once::new();
    BUILTIN.call_once(|| {
        if let Err(error) = super::rec_blur::register_blur_sites() {
            eprintln!("SkylineVice native post: blur row sites not registered: {error:#}");
        }
        // AP: the output-pass row sites (PO-16, PO-25, PO-20/27).
        if let Err(error) = super::register_output_sites() {
            eprintln!("SkylineVice native post: output-pass row sites not registered: {error:#}");
        }
        // AL2: the BlurFilters raster backend on the rec_postfx raster core.
        if let Err(error) = super::live_env::install_blur_raster() {
            eprintln!("SkylineVice native post: BlurFilters raster backend not installed: {error:#}");
        }
    });
}

fn recorder(index: usize) -> Option<Arc<dyn PostRecorder>> {
    recorders().read().ok().and_then(|table| table[index].clone())
}

static LOGGED: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
static LOGGED_ROWS: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());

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

/// Records one segment of `def`, or applies the missing-recorder policy. `sites` is `None`
/// when the run has no leased frame record (every site is masked then).
fn record_segment(
    recorder: Option<Arc<dyn PostRecorder>>,
    sites: Option<&SiteTable>,
    def: &PoDef,
    ctx: &mut JobCtx<'_>,
    frame: Option<&mut PostFrame>,
    first: u16,
    last: u16,
) -> Result<bool> {
    // t_47b44aa2 finding 5: the segment records inside the pass's own child scope, which
    // declares its `po_domain` (an unknown id stays a mixed body).
    let domain = po_domain(def.id).unwrap_or(Domain::Unspecified);
    let frame = match (recorder, frame) {
        (Some(recorder), Some(frame)) => {
            scope::with_child(domain, Producer::Pass(def.id), || recorder.record(ctx, frame, first, last))??;
            return Ok(true);
        }
        (_, frame) => frame,
    };
    if let (Some(sites), Some(frame)) = (sites, frame)
        && sites.any(def)
    {
        // Per-row walk (AB3 section 9): sites record their rows in tsv order; the other rows
        // follow the PO policy per row. A `RefuseOutput` PO only gets here when preflight found
        // every row owned; a row that is still unowned refuses the whole PO by name.
        return scope::with_child(domain, Producer::Pass(def.id), || -> Result<bool> {
            let mut recorded = false;
            for seq in first..=last {
                if let Some(site) = sites.get(seq) {
                    match (site.record_site(ctx, frame, seq), def.missing) {
                        (Ok(wrote), _) => recorded |= wrote,
                        (Err(error), _) if error.is::<super::lut_bake::LutRecordingFailure>() => return Err(error),
                        // A site checks every input before it records (rec_blur `raw_pass`), so
                        // a refusal leaves nothing half-recorded. In a `Skip` PO (no output
                        // colour) the refused row and the rest of the PO are omitted by name and
                        // the chain continues, as for a PO without a recorder; an output PO
                        // propagates the refusal.
                        (Err(error), _) if error.is::<super::po17::RecordingFailure>() => return Err(error),
                        // The independent triangle at 03848DE9 is also reached when
                        // the grid takes its skip edge to 03848B80.
                        (Err(error), Missing::Skip) if def.id == "PO-17" && seq == 99 => {
                            if LOGGED_ROWS.lock().is_ok_and(|mut seen| seen.insert(seq)) {
                                eprintln!("SkylineVice PO-17 grid omitted, continuing luminance: {error:#}");
                            }
                            continue;
                        }
                        (Err(error), Missing::Skip) => {
                            if LOGGED_ROWS.lock().is_ok_and(|mut seen| seen.insert(seq)) {
                                eprintln!(
                                    "SkylineVice native post: {} ({}) row {seq} site refused, the rest of the pass \
                                     is omitted (logged once): {error:#}",
                                    def.id, def.title
                                );
                            }
                            return Ok(recorded);
                        }
                        (Err(error), Missing::RefuseOutput) => return Err(error),
                    }
                    continue;
                }
                match def.missing {
                    Missing::Skip => {
                        if LOGGED_ROWS.lock().is_ok_and(|mut seen| seen.insert(seq)) {
                            eprintln!(
                                "SkylineVice native post: {} ({}) row {seq} has no native site recorder: logged once, \
                                 skipped (other rows of the pass have sites)",
                                def.id, def.title
                            );
                        }
                    }
                    Missing::RefuseOutput => {
                        return Err(OutputRefusal {
                            pass: def.id,
                            why: format!(
                                "{} row {seq} has no native site recorder; the pass writes the post output colour \
                                 that CompositeRetailSelectedColorIntoOutput 02F5F0C0 samples next (unowned rows {:?})",
                                def.title,
                                sites.unowned(def)
                            ),
                        }
                        .into());
                    }
                }
            }
            Ok(recorded)
        })?;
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

    fn domain(&self) -> Domain {
        po_domain(PASSES[self.index].id).unwrap_or(Domain::Unspecified)
    }

    fn record(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        // The registry export has no leased post frame record (only `PostChain::run` acquires
        // one), so the pass follows its missing-recorder policy here.
        let def = &PASSES[self.index];
        log_once("registry-export-no-record", || {
            "a PO pass ran through the frame-graph PostPass export, which carries no leased post frame \
             record; its recorder is not called (PostChain::run drives the post passes)"
                .into()
        });
        for &(first, last) in def.spans {
            record_segment(None, None, def, ctx, None, first, last)?;
        }
        Ok(())
    }
}

/// Renderer domain of each PO from the stock calls in its `passlist_post_03837D00.tsv` span
/// (t_9035cb1c). `Unspecified` only where the span records both domains; the mixed branches are
/// named per row. `None` = not a PO id.
pub(crate) fn po_domain(id: &str) -> Option<Domain> {
    use Domain::{Compute, Graphics, Unspecified};
    Some(match id {
        // Seq 1-2: SelectPostFxFrameRecordingBank + UpdatePostFxExposureAndTonemapConstants: no
        // draw or dispatch; the frame constants feed the compute (PO-02, PO-05) and graphics
        // passes alike.
        "PO-01" => Unspecified,
        // Seq 3-7: postfx_aces typed view + RecordScheduledItemComputeDispatch 03838647.
        "PO-02" => Compute,
        // Seq 8: RecordRetailSrAttachmentAndComputePass = im rectangle draw + compute item.
        "PO-03" => Unspecified,
        // Seq 9-10: SelectPostFxHdrOutputParameters + RendererCopyRegion.
        "PO-04" => Graphics,
        // Seq 11-12, 16-18: taa_utilities RecordScheduledItemComputeDispatch x5.
        "PO-05" => Compute,
        // Seq 13-15: DOF constants + RendererCopyRegion.
        "PO-06" => Graphics,
        // Seq 19-21: HeatHaze RendererDrawAuto x3.
        "PO-07" => Graphics,
        // Seq 22-34: RecordDepthOfFieldComputeStage / TileStages / PostFxComputeStageA/B
        // (compute) and CopyPostFxTarget x3 (RendererCopyRegion).
        "PO-08" => Unspecified,
        // Seq 35-53: TrailIntersect RendererDrawAuto / RendererDrawIndexed.
        "PO-09" => Graphics,
        // Seq 54-57: RecordBlurFiltersPyramid 062B3420 -> RecordBlurFiltersCopy/HdrCopy
        // (DrawBlurFiltersQuad).
        "PO-10" => Graphics,
        // Seq 58-61: Bink footage rectangle + draw (graphics) and RecordDepthOfField 062A4030
        // (DispatchDepthOfFieldIndirect + DrawDepthOfFieldComposite).
        "PO-11" => Unspecified,
        // Seq 62-66: ScreenTrail / EntityMask RendererDrawAuto, capability queries (CPU).
        "PO-12" => Graphics,
        // Seq 67-76: DispatchNestedTaa2Compute + TemporalAA compute items 69/70 (compute) and
        // TemporalAA RendererDrawAuto 71/72 + im rectangle 73-76 (graphics).
        "PO-13" => Unspecified,
        // Seq 77-87: im rectangle layer, bloom and motion-blur draws (graphics) and
        // RecordMotionBlurTilePass compute item + EmitRetailComputeDispatchStateFlush (compute).
        "PO-14" => Unspecified,
        // Seq 88-89: RecordLensFlares (DispatchLensFlaresCompute + rectangle/indirect draws) and
        // RecordBloomMipPass draws.
        "PO-15" => Unspecified,
        // Seq 90-98: RecordPostFxPhaseComputePass + RecordExposureAdaptationCompute (compute)
        // and RecordPostFxLutBake / composite layers (draws).
        "PO-16" => Unspecified,
        // Seq 99-100: BilateralGrid compute item (compute) + LocalExposure RendererDrawAuto.
        "PO-17" => Unspecified,
        // Seq 101-106: RecordBlurFiltersPass (DrawBlurFiltersQuad), HDR output, tonemap
        // overlay, RendererDrawAuto.
        "PO-18" => Graphics,
        // Seq 107-112: RecordPostFxCompositeCompute (compute) and im rectangle / footage
        // rectangle draws + RendererCopyRegion.
        "PO-19" => Unspecified,
        // Seq 113-122: postfx compute item 0384B53D (compute) and technique fullscreen /
        // rectangle draws.
        "PO-20" => Unspecified,
        // Seq 123-138: im rectangles, legacy TAA resolve constants, TemporalAA / composite /
        // mosaic / turbulent-displace RendererDrawAuto, blur pyramid copies, RendererCopyRegion.
        "PO-21" => Graphics,
        // Seq 139-152: BlurredEdges RendererDrawAuto, blur filter passes, im rectangles.
        "PO-22" => Graphics,
        // Seq 153-159: TelescopicSight RendererDrawAuto, temporal input copies, blur pass.
        "PO-23" => Graphics,
        // Seq 160-165: blur copies / passes / separable passes (draws), fullscreen draw.
        "PO-24" => Graphics,
        // Seq 166-180: RecordPostFxCompositeCompute 176 + LUT bake compute items (compute) and
        // composite / turbulent / mosaic draws.
        "PO-25" => Unspecified,
        // Seq 181-193: radar rectangle, DrawDrawableModelLod, fullscreen draws, Bink movie.
        "PO-26" => Graphics,
        // Seq 194-197: menu postfx compute item 03857016 (compute) and RecordPostFxFootage draws.
        "PO-27" => Unspecified,
        // Seq 198-214: im rectangle draws, blur passes, copies (graphics) and compute item
        // 03858E4E (compute).
        "PO-28" => Unspecified,
        _ => return None,
    })
}

/// Declared domain of the whole post chain `03837D00`: its PO list records both domains
/// ([`po_domain`] has Compute and Graphics passes), so the chain is a mixed body and each
/// segment declares its own narrower domain.
pub(crate) const POST_CHAIN_DOMAIN: Domain = Domain::Unspecified;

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
    pub(crate) fn run(
        image: usize,
        view: i32,
        record: &mut FrameRecord,
        ctx: &mut JobCtx<'_>,
        title: &mut dyn TemporalTitle,
    ) -> Result<PostRunReport> {
        Self::run_scoped(image, view, record, ctx, title, &recorder)
    }

    /// The chain inside a native job (job 30 `02DA4F70`, call `02DA50E4`): a child scope of the
    /// job's recording scope declaring [`POST_CHAIN_DOMAIN`] (same frame and bind owner).
    pub(crate) fn run_in_job(
        view: i32,
        record: &mut FrameRecord,
        ctx: &mut JobCtx<'_>,
        title: &mut dyn TemporalTitle,
    ) -> Result<PostRunReport> {
        ensure_builtin_sites();
        scope::with_child(
            POST_CHAIN_DOMAIN,
            Producer::Region(super::entry::RENDER_FRAME_WITH_TEMPORAL_RECONSTRUCTION),
            || Self::run_with(view, record, ctx, title, &recorder),
        )?
    }

    /// [`Self::run_with`] inside the post chain's own owner recording scope (t_47b44aa2 finding
    /// 5): `03837D00` declares [`POST_CHAIN_DOMAIN`]; every segment then enters its pass's child
    /// scope with its `po_domain`. The post entry runs on the frame thread without a job, so its
    /// binds go to the active frame's tables.
    pub(crate) fn run_scoped(
        image: usize,
        view: i32,
        record: &mut FrameRecord,
        ctx: &mut JobCtx<'_>,
        title: &mut dyn TemporalTitle,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
    ) -> Result<PostRunReport> {
        ensure_builtin_sites();
        let request = ScopeRequest {
            image,
            frame: None,
            domain: POST_CHAIN_DOMAIN,
            bind_owner: BindOwner::ActiveFrame,
            producer: Producer::Region(super::entry::RENDER_FRAME_WITH_TEMPORAL_RECONSTRUCTION),
        };
        scope::with_native_recording(request, || Self::run_with(view, record, ctx, title, lookup))
    }

    /// `run` over an explicit recorder lookup (tests use a local table) and the registered
    /// site recorders. Without a leased `record` every recorder is masked (logged once with the
    /// reason).
    pub(crate) fn run_with(
        view: i32,
        record: &mut FrameRecord,
        ctx: &mut JobCtx<'_>,
        title: &mut dyn TemporalTitle,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
    ) -> Result<PostRunReport> {
        Self::run_with_sites(view, record, ctx, title, lookup, &site_snapshot())
    }

    /// [`Self::run_with`] over an explicit site table (tests use a local one).
    pub(crate) fn run_with_sites(
        view: i32,
        record: &mut FrameRecord,
        ctx: &mut JobCtx<'_>,
        title: &mut dyn TemporalTitle,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
        sites: &SiteTable,
    ) -> Result<PostRunReport> {
        let leased = match &*record {
            Ok(frame) => {
                anyhow::ensure!(
                    frame.view == view,
                    "post frame record of view {} handed to the 03837D00 call of view {view}",
                    frame.view
                );
                true
            }
            Err(why) => {
                if (0..PASSES.len()).any(|index| lookup(index).is_some()) {
                    log_once("frame-record-missing", || {
                        format!(
                            "no leased post frame record for view {view} ({why}): registered PO recorders are \
                             not called; each pass follows its missing-recorder policy"
                        )
                    });
                }
                false
            }
        };
        let masked = |index: usize| if leased { lookup(index) } else { None };
        let lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>> = &masked;
        let sites = leased.then_some(sites);
        Self::preflight_with_sites(ctx.gates, lookup, sites)?;
        let mut report = PostRunReport::default();
        for segment in segments() {
            let def = &PASSES[segment.pass];
            if let Ok(frame) = record.as_mut() {
                super::po19::capture(frame, segment.first);
            }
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
            if matches!(segment.first, 9 | 54) && let Ok(frame) = record.as_mut() {
                title.scene_inputs(segment.first, frame);
            }
            Self::cpu_effects(def.id, title, record, &mut report);
            if def.id == "PO-13" && let Ok(frame) = record.as_ref() {
                super::rsf_inputs::observe(frame);
            }
            // A sited segment counts as recorded when at least one of its sites ran.
            if record_segment(lookup(segment.pass), sites, def, ctx, record.as_mut().ok(), segment.first, segment.last)? {
                report.recorded.push(def.id);
            }
        }
        Ok(report)
    }

    /// Refuses before any title write when a gated-on output pass has no
    /// recorder (all such passes are named in one line).
    #[allow(dead_code)] // Kept for callers without site recorders.
    pub(crate) fn preflight(
        globals: &EngineGlobals,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
    ) -> Result<()> {
        Self::preflight_with_sites(globals, lookup, None)
    }

    /// [`Self::preflight`] where an output pass is also owned when every one of its rows has a
    /// site recorder (AB3 section 9: a partially sited `RefuseOutput` pass still refuses).
    pub(crate) fn preflight_with_sites(
        globals: &EngineGlobals,
        lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
        sites: Option<&SiteTable>,
    ) -> Result<()> {
        let missing: Vec<&'static str> = PASSES
            .iter()
            .enumerate()
            .filter(|(index, def)| {
                def.missing == Missing::RefuseOutput
                    && def.gate(globals) == Gate::Run
                    && lookup(*index).is_none()
                    && !sites.is_some_and(|sites| sites.owns_all(def))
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

    fn cpu_effects(id: &'static str, title: &mut dyn TemporalTitle, record: &mut FrameRecord, report: &mut PostRunReport) {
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
            if let Ok(frame) = record {
                frame.temporal = Some(selection);
            }
            report.temporal.push(selection);
        }
    }
}
