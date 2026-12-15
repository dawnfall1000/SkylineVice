//! MV-15 (range 81) im records, 036B7D2E..036B8D8B: the per-record loop over
//! `[0BDAF818]` (stride 0x60, `[0BDAF814]` records, capacity `[0BDAF810]`)
//! in stock order ([`record_steps`]).
//!
//! Entry for the plan's `ContextBlock::On { records }` step:
//! [`record_im_records`]. The block-level timer begin/end stay with the caller
//! (`NativeStep::GpuTimerBegin`, nothing recorded).
//!
//! Per record (contract K section 3, M sections 2-6, brief O3):
//!
//! | step | stock | native |
//! |---|---|---|
//! | R1 | 036B7DB3 query begin | nothing (GPU timing) |
//! | R2 | 036B7DE5 `ResolveRetailTechniquePassAndRecipe([0BDAF828], ctx, 0x5C, 0)` | pass-93 publication check |
//! | R3 | 036B7DEA switch 09D2F714 | [`ProxyShape`]; `> 3` jumps to 036B87A5 (no draw, no row 258) |
//! | R4 world | shape 0: inline setter 036B7E0E..036B82E5; shapes 1..3: `sub_11DE310` (036B8670/8564/874C) | [`set_camera_world`]: the CPU stores, the T publish and the row-260 K tail (`C+0x6C4 != 0 \|\| C+0x6C0 != C+0x6C8`), `C+0x715 = 0` |
//! | R4 draw | `RendererDrawIndexed` (036B83D9) / `SubmitDeferredLightingFullscreenHelper` (01987310) | pass-93 indexed draw of the row-180 mesh into the range-81 attachments |
//! | R5 | row 258: `if C[0x715]==0 { ActivateViewportCameraConstants(C, identity) }; C[0x715]=1` | `native_mainview::job::viewport_camera_constants(.., ImRecords)` |
//! | R6 | 036B890E query end | nothing |
//!
//! The world matrix is built with the stock fma chain ([`world_matrix`]); shape 0's inline setter
//! stores exactly what 011DE310 stores (w lanes of rows 0..2 forced to 0, so T row0.w, the VS30
//! vertex colour lane, is 0 for every shape; M section 3: reproduced, not fixed).
//!
//! The three fixed-function ids `[0BDAF820]` (raster, `ctx+0x1221C`), `[0BDAF822]` (depth,
//! `+0x1221E`) and `[0BDAF824]` (color, `+0x12228`) pushed at 036B7B79..036B7D22 are passed through
//! to the state registry as stock feeds them; depth writes are off because the range-81 depth is
//! read-only.
//!
//! A draw whose native inputs are missing is skipped by name (receipt `skipped`); the CPU camera
//! stores and row 258 still run in stock order.
use super::range81_raster::{self as raster, Kind, Program};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::{
        job::{log_once, viewport_camera_constants},
        plan::CameraSite,
        range81_targets::{self, Range81Targets},
        services::job_env,
    },
    native_renderer_context::set_camera_world,
    startup_output::startup_row180_geometry,
    startup_sv_pixel_binding::binder::{self, BindPlan, SvPipeline},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_frame::{
    frame_graph::JobCtx,
    startup_unlit_boxes::{FrameSummary, ProxyShape, RECORD_STRIDE, UNLIT_SELECTOR, UnlitBoxRecord, UnlitMesh},
};

/// `dword 0BDAF810`: capacity of the record array.
const RECORD_CAPACITY: u32 = 0x0BDA_F810;
/// `dword 0BDAF814`: visible record count (block gate 036B7B6C, reload 036B7D2E).
const RECORD_COUNT: u32 = 0x0BDA_F814;
/// `qword 0BDAF818`: the 0x60-byte records.
const RECORD_ARRAY: u32 = 0x0BDA_F818;
/// `byte 0BDAF820`, `word 0BDAF822`, `word 0BDAF824`: the fixed-function ids
/// 036B7B79..036B7D22 pushes into ctx +0x1221C / +0x1221E / +0x12228.
const STATE_IDS: [u32; 3] = [0x0BDA_F820, 0x0BDA_F822, 0x0BDA_F824];
/// `qword 0BDAF828` / `byte 0BDAF830`: im effect and technique selector (R2).
const IM_EFFECT: u32 = 0x0BDA_F828;
const IM_SELECTOR: u32 = 0x0BDA_F830;
/// `[fs:0]-0x20`: the active camera (`r14` / `rdi` of every R4 setter).
const TLS_ACTIVE_CAMERA: usize = 0x20;
/// Row-180 mesh vertex stride (`startup_row180_geometry`, `Row180UnlitWarmupLayout`).
const VERTEX_STRIDE: u32 = 24;

/// What one MV-15 im block did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImRecordsReceipt {
    pub(crate) summary: FrameSummary,
    /// Draws recorded on the job's segment.
    pub(crate) recorded: u32,
    /// Draws not recorded, by record and reason.
    pub(crate) skipped: Vec<String>,
}

/// One stock step of a record (036B7D81..036B89C7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImStep {
    /// R1 036B7DB3.
    QueryBegin,
    /// R2 036B7DE5.
    SelectPass,
    /// R4 world setter: `inline` = shape 0 (036B7E0E..036B82E5), else `sub_11DE310`. Includes the
    /// T publish and the row-260 K tail, then `C+0x715 = 0` (036B82E5 / 011DE310 exit).
    World { inline: bool },
    /// R4 pass-93 draw of the mesh.
    Draw(UnlitMesh),
    /// R5 row 258 (036B877F..036B879D, call 036B8A5F).
    Row258,
    /// R6 036B890E.
    QueryEnd,
}

/// The stock step order of one record.
pub(crate) fn record_steps(shape: ProxyShape) -> Vec<ImStep> {
    use ImStep::*;
    match shape.mesh() {
        Some(mesh) => vec![QueryBegin, SelectPass, World { inline: shape == ProxyShape::Box }, Draw(mesh), Row258, QueryEnd],
        // 036B7DF1 `ja 036B87A5`: past the row-258 guard, straight to the query end.
        None => vec![QueryBegin, SelectPass, QueryEnd],
    }
}

/// The 4x4 world matrix every shape hands its setter, in the stock fma order (036B7E0E..036B7E6A
/// for shape 0, 036B8498..036B8539 for shapes 1..3; both chains are identical):
/// `r0 = b2*0 + (b1*0 + b0*e0)`, `r1 = b2*0 + (b1*e1 + b0*0)`, `r2 = b2*e2 + (b1*0 + b0*0)`,
/// `r3 = 0*b2 + (0*b1 + (0*b0 + c))`. The w lanes are not read by the setter (rows 0..2 forced
/// to 0, row 3 to 1.0); they are 0 here.
pub(crate) fn world_matrix(rec: &UnlitBoxRecord) -> [[f32; 4]; 4] {
    let [b0, b1, b2] = rec.basis;
    let [e0, e1, e2] = rec.extents;
    let c = rec.center;
    let mut m = [[0.0f32; 4]; 4];
    for l in 0..3 {
        m[0][l] = b2[l].mul_add(0.0, b1[l].mul_add(0.0, b0[l] * e0));
        m[1][l] = b2[l].mul_add(0.0, b1[l].mul_add(e1, b0[l] * 0.0));
        m[2][l] = b2[l].mul_add(e2, b1[l].mul_add(0.0, b0[l] * 0.0));
        m[3][l] = 0.0f32.mul_add(b2[l], 0.0f32.mul_add(b1[l], 0.0f32.mul_add(b0[l], c[l])));
    }
    m
}

/// Executes the steps of [`record_steps`]; the live one records on the job.
pub(crate) trait ImExecutor {
    fn step(&mut self, step: ImStep, rec: &UnlitBoxRecord) -> Result<()>;
}

/// Run every record in stock order.
pub(crate) fn run(exec: &mut dyn ImExecutor, records: &[UnlitBoxRecord]) -> Result<FrameSummary> {
    let mut summary = FrameSummary { records: records.len(), ..FrameSummary::default() };
    for rec in records {
        for step in record_steps(rec.shape) {
            exec.step(step, rec)?;
            if let ImStep::Draw(mesh) = step {
                summary.draws[mesh.bank_index()] += 1;
            }
        }
        if rec.shape.mesh().is_none() {
            summary.no_draw += 1;
        }
    }
    Ok(summary)
}

/// Reads the live list exactly as 036B7D2E does and runs the stock per-record
/// loop. `records` is the plan's `On { records }` count; stock reloads the
/// cell, so the reloaded value is used and a difference is logged once.
pub(crate) fn record_im_records(ctx: &mut JobCtx<'_>, records: u32) -> Result<ImRecordsReceipt> {
    let mem = ImageMemory::live()?;
    let image = sv_core::startup_core_win32::title_image().context("im records: title image is not attached")?.0;
    let count = mem.u32_at(mem.global(RECORD_COUNT))?;
    if count != records {
        log_once("mv15-im-count-reload", || format!("MV-15 im records: plan count {records}, 036B7D2E reload {count}"));
    }
    let ids = (
        mem.u8_at(mem.global(STATE_IDS[0]))?,
        mem.u16_at(mem.global(STATE_IDS[1]))?,
        mem.u16_at(mem.global(STATE_IDS[2]))?,
    );
    log_once("mv15-im-state-ids", || {
        format!("MV-15 im fixed-function ids [0BDAF820]={:#x} [0BDAF822]={:#x} [0BDAF824]={:#x}", ids.0, ids.1, ids.2)
    });
    if count == 0 {
        // 036B7D3B: zero after the reload goes straight to 036B8D8B.
        return Ok(ImRecordsReceipt { summary: FrameSummary::default(), recorded: 0, skipped: Vec::new() });
    }
    let capacity = mem.u32_at(mem.global(RECORD_CAPACITY))?;
    ensure!(count <= capacity, "im record count [0BDAF814]={count} exceeds capacity [0BDAF810]={capacity}");
    let array = mem.global_ptr(RECORD_ARRAY)?;
    ensure!(array != 0, "im records: [0BDAF818] is null with {count} records");
    let mut bytes = vec![0u8; count as usize * RECORD_STRIDE];
    mem.read(array, &mut bytes)?;
    let decoded = UnlitBoxRecord::decode_live(&bytes, count, capacity)?;
    let env = job_env()?;
    ensure!(env.tls != 0, "im records without guest TLS (the setters read [fs:0]-0x20)");
    let phase = ctx.job.argument as usize;
    let targets = range81_targets::targets(ctx, image).map_err(|e| format!("{e:#}"));
    let mut exec = LiveExecutor {
        ctx,
        image,
        tls: env.tls,
        phase,
        effect: mem.global_ptr(IM_EFFECT)?,
        selector: mem.u8_at(mem.global(IM_SELECTOR))?,
        ids,
        targets,
        pass: None,
        program: None,
        pipelines: BTreeMap::new(),
        recorded: 0,
        skipped: Vec::new(),
    };
    let summary = run(&mut exec, &decoded)?;
    let (recorded, skipped) = (exec.recorded, exec.skipped);
    log_once("mv15-im-recorded", || format!("MV-15 im records {summary:?}: {recorded} draws recorded, {} skipped", skipped.len()));
    Ok(ImRecordsReceipt { summary, recorded, skipped })
}

struct LiveExecutor<'a, 'j> {
    ctx: &'a mut JobCtx<'j>,
    image: usize,
    tls: usize,
    phase: usize,
    effect: usize,
    selector: u8,
    /// `(raster [0BDAF820], depth [0BDAF822], color [0BDAF824])`.
    ids: (u8, u16, u16),
    targets: std::result::Result<Range81Targets, String>,
    /// R2 result: `Some(Err)` = the pass-93 publication is not native (draws refused).
    pass: Option<std::result::Result<(), String>>,
    program: Option<std::result::Result<Arc<Program>, String>>,
    /// Pipelines by primitive byte `[mesh+8]`.
    pipelines: BTreeMap<u8, std::result::Result<Arc<SvPipeline>, String>>,
    recorded: u32,
    skipped: Vec<String>,
}

impl LiveExecutor<'_, '_> {
    fn select_pass(&self) -> Result<()> {
        ensure!(
            self.effect != 0
                && crate::startup_output::startup_row180_tail::unlit::skylinevice_row180_unlit_is_native(self.image, self.effect) == 1,
            "im effect [0BDAF828]={:#x} is not the native row-180 publication",
            self.effect
        );
        ensure!(
            self.selector == UNLIT_SELECTOR,
            "im selector [0BDAF830]={:#x} is not technique 8E1ECA88 ({UNLIT_SELECTOR:#x})",
            self.selector
        );
        Ok(())
    }

    fn program(&mut self) -> Result<Arc<Program>> {
        if self.program.is_none() {
            let built = (|| -> Result<Arc<Program>> {
                let (db, _, ordinal) = crate::startup_output::startup_row180_passtables::selected_pass(
                    self.image,
                    self.effect,
                    usize::from(self.selector),
                    0,
                )
                .context("im effect table has no selected pass-93 row")?;
                let (_, enabled) = crate::vk_device::try_shader_device().context("im draw device")?;
                Ok(Arc::new(raster::program(self.image, &db, "im", ordinal, enabled)?))
            })();
            self.program = Some(built.map_err(|e| format!("{e:#}")));
        }
        self.program.clone().unwrap().map_err(anyhow::Error::msg)
    }

    fn pipeline(&mut self, prim: u8, targets_formats: (vk::Format, vk::Format)) -> Result<(Arc<SvPipeline>, Arc<Program>)> {
        let program = self.program()?;
        if !self.pipelines.contains_key(&prim) {
            let built = build_pipeline(self.image, &program, prim, self.ids, targets_formats).map_err(|e| format!("{e:#}"));
            self.pipelines.insert(prim, built.map(Arc::new));
        }
        let pipeline = self.pipelines[&prim].clone().map_err(anyhow::Error::msg)?;
        Ok((pipeline, program))
    }

    fn draw(&mut self, mesh: UnlitMesh) -> Result<()> {
        if let Some(Err(why)) = &self.pass {
            bail!("R2: {why}");
        }
        let targets = match &self.targets {
            Ok(t) => t,
            Err(e) => bail!("range-81 targets: {e}"),
        };
        let formats = raster::target_formats(targets)?;
        let geometry = startup_row180_geometry::geometry(self.image, mesh.bank_index())?
            .with_context(|| format!("mesh {:08X} has no native buffers", mesh.slot_va()))?;
        let mem = ImageMemory::live()?;
        let object = mem.global_ptr(mesh.slot_va())?;
        ensure!(object != 0, "mesh object [{:08X}] is null (stock reads [mesh+8] at once)", mesh.slot_va());
        let prim = mem.u8_at(object + 8)?;
        let count = u32::from(mem.u16_at(object + 0xA)?);
        ensure!(
            count == geometry.index_count && count == mesh.counts()[1],
            "mesh {:08X}: stock index count w[+0xA]={count}, native {}",
            mesh.slot_va(),
            geometry.index_count
        );
        let (pipeline, program) = self.pipeline(prim, formats)?;
        let plan: &BindPlan = &program.plan;
        // The world setter's T publication drains here (services sync) before the slot is read.
        let inputs = raster::acquire(self.ctx, self.image, &program)?;
        let packet = raster::packet(self.image, pipeline, plan, inputs, geometry.leases().to_vec())?;
        let targets = self.targets.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        raster::record(
            self.ctx,
            self.image,
            targets,
            packet,
            plan,
            Kind::Indexed { vertex: geometry.vertex(), index: geometry.index(), count },
            "MV-15 im record",
        )
    }
}

impl ImExecutor for LiveExecutor<'_, '_> {
    fn step(&mut self, step: ImStep, rec: &UnlitBoxRecord) -> Result<()> {
        match step {
            ImStep::QueryBegin => {
                // R1 = PrepareDeferredLightingContextWork: SetCx(GpuTimerBeginRegisterList)
                // + EventWrite(57), GPU timing only (as NativeStep::GpuTimerBegin).
                log_once("mv15-im-query-begin", || format!("MV-15 im R1 query begin (slot {}) records nothing natively", rec.query_slot));
            }
            ImStep::SelectPass => {
                if self.pass.is_none() {
                    self.pass = Some(self.select_pass().map_err(|e| format!("{e:#}")));
                }
            }
            ImStep::World { inline } => {
                // SAFETY: this thread's guest TLS base; the setter reads `[fs:0]-0x20`.
                let camera = unsafe { ((self.tls - TLS_ACTIVE_CAMERA) as *const usize).read_unaligned() };
                // Stock stores through it at once (036B7EB8 / 011DE310): no camera = no continuation.
                ensure!(camera != 0, "im record world setter without an active camera [fs:0]-0x20");
                let m = world_matrix(rec);
                // SAFETY: live title camera object and this thread's TLS; the publication is queued
                // on the running job and drains before the draw reads its T slot.
                let _saved = unsafe { set_camera_world(self.image, self.tls, camera, &m) };
                log_once(format!("mv15-im-world-{inline}"), || {
                    format!(
                        "MV-15 im R4 {} world setter: camera {camera:#x} matrix {m:?}",
                        if inline { "inline (036B7E0E)" } else { "011DE310" }
                    )
                });
            }
            ImStep::Draw(mesh) => match self.draw(mesh) {
                Ok(()) => self.recorded += 1,
                Err(e) => self.skipped.push(format!("slot {} {:?} {mesh:?}: {e:#}", rec.query_slot, rec.shape)),
            },
            ImStep::Row258 => viewport_camera_constants(self.ctx, self.phase, CameraSite::ImRecords)?,
            ImStep::QueryEnd => {
                // R6: DcbEventWrite(57) / CbReleaseMem on the record's query slot.
                log_once("mv15-im-query-end", || format!("MV-15 im R6 query end (slot {}) records nothing natively", rec.query_slot));
            }
        }
        Ok(())
    }
}

/// `Row180UnlitWarmupLayout` (`0252B410` packing `usage | index << 3 | fmt << 7 | offset << 13 |
/// semantic << 26`) matched to the VS inputs by semantic.
fn vertex_layout(stages: &[binder::LoweredStage]) -> Result<Vec<vk::VertexInputAttributeDescription>> {
    let words = crate::startup_output::startup_row180_tail::unlit::unlit_layout_words();
    let elements: Vec<(u32, u8, u32)> = words.iter().map(|&w| (w >> 26, ((w >> 7) & 0x3f) as u8, (w >> 13) & 0x1fff)).collect();
    let mut attributes = Vec::new();
    for stage in stages.iter().filter(|s| s.flags == vk::ShaderStageFlags::VERTEX) {
        for input in stage.lowered.inputs.iter().filter(|i| i.builtin.is_none()) {
            let &(_, fmt, offset) = elements
                .iter()
                .find(|(semantic, ..)| *semantic == input.semantic)
                .with_context(|| format!("VS input location {} semantic {} not in the unlit layout {words:08x?}", input.location, input.semantic))?;
            let format = match fmt {
                6 => vk::Format::R32G32B32_SFLOAT,
                other => bail!("unlit layout element format {other} (semantic {}) has no native vertex format", input.semantic),
            };
            attributes.push(vk::VertexInputAttributeDescription::default().location(input.location).binding(0).format(format).offset(offset));
        }
    }
    Ok(attributes)
}

/// The pass-93 pipeline for primitive `prim` with the pushed fixed-function ids.
fn build_pipeline(
    image: usize,
    program: &Program,
    prim: u8,
    (raster_id, depth_id, color_id): (u8, u16, u16),
    (color_format, depth_format): (vk::Format, vk::Format),
) -> Result<SvPipeline> {
    use crate::startup_state_registry as state;
    // [I] engine primitive 4 = triangle list (every row-180 index count is a multiple of 3; the
    // context byte returns to 4 after each draw), 5 = the AGC strip.
    let topology = match prim {
        4 => vk::PrimitiveTopology::TRIANGLE_LIST,
        5 => vk::PrimitiveTopology::TRIANGLE_STRIP,
        other => bail!("mesh primitive byte {other:#x} has no native topology"),
    };
    ensure!(
        sv_core::startup_core_win32::title_image().is_some_and(|(base, _)| base == image),
        "state registry unavailable for image {image:#x}"
    );
    // SAFETY: the live title image was checked above; each lookup checks its interner.
    let (color, raster, depth) = unsafe {
        (state::color_state(image, color_id.into())?, state::raster_state(image, raster_id.into())?, state::depth_state(image, depth_id.into())?)
    };
    let color = color.with_context(|| format!("no color state {color_id} ([0BDAF824])"))?;
    let raster = raster.with_context(|| format!("no raster state {raster_id} ([0BDAF820])"))?;
    let depth = depth.with_context(|| format!("no depth state {depth_id} ([0BDAF822])"))?;
    ensure!(
        raster.polygon_mode == vk::PolygonMode::FILL
            && !raster.bias_enabled()
            && !raster.depth_clamp
            && !raster.conservative
            && !raster.overestimate
            && raster.opaque_flags == 0,
        "raster state {raster_id} needs state the native pipeline does not carry: {raster:?}"
    );
    ensure!(color.opaque_head == 0 && !color.dual_source, "color state {color_id}: unsupported flags {color:?}");
    ensure!(!depth.depth_bounds, "depth state {depth_id}: depth bounds have no native owner: {depth:?}");
    // A stencil test that always passes and keeps every value has no observable effect (and
    // writes nothing into the read-only range-81 depth/stencil): drop it. Anything else would
    // test or write the read-only stencil and stays refused by name.
    let effectless = |f: &sv_prim::startup_state_registry::StencilFace| {
        f.compare == vk::CompareOp::ALWAYS
            && [f.fail, f.pass, f.depth_fail].iter().all(|op| *op == vk::StencilOp::KEEP)
    };
    ensure!(
        !depth.stencil_test || (effectless(&depth.front) && (!depth.two_sided || effectless(&depth.back))),
        "depth state {depth_id}: stencil test on the read-only range-81 stencil has no native owner: {depth:?}"
    );
    let depth = {
        let mut d = depth;
        d.stencil_test = false;
        d
    };
    let blend = color.attachment(0);
    raster::check_blend(&blend, "im color state")?;
    let mut ds = depth.to_vk()?;
    if depth.depth_write {
        log_once("mv15-im-depth-write", || format!("MV-15 im: depth state {depth_id} writes depth; off for the read-only range-81 depth"));
    }
    ds.depth_write_enable = vk::FALSE;
    let attributes = vertex_layout(&program.stages)?;
    binder::check_vertex_inputs(&program.stages, &attributes)?;
    let bindings = [vk::VertexInputBindingDescription::default().binding(0).stride(VERTEX_STRIDE).input_rate(vk::VertexInputRate::VERTEX)];
    let fixed = binder::FixedGraphics {
        vertex_bindings: if attributes.is_empty() { &[] } else { &bindings },
        vertex_attributes: &attributes,
        topology,
        raster: binder::FixedGraphics::fill(raster.cull_mode, raster.front_face),
        blend: &[blend],
        blend_constants: [0.0; 4],
        depth: &ds,
        color_formats: &[color_format],
        depth_format,
        stencil_format: if raster::has_stencil(depth_format) { depth_format } else { vk::Format::UNDEFINED },
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    let (_, enabled) = crate::vk_device::try_shader_device().context("im draw device")?;
    let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    // SAFETY: the active renderer device and its enabled features; packets retain the pipeline.
    unsafe { binder::build_graphics(&device, &program.plan, &program.stages, &fixed, enabled) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(shape: ProxyShape) -> UnlitBoxRecord {
        UnlitBoxRecord {
            basis: [[1.0, 2.0, 3.0], [-4.0, 5.0, 0.5], [0.25, -0.0, 7.0]],
            center: [10.0, -20.0, 30.0],
            extents: [2.0, 3.0, 4.0],
            query_slot: 7,
            shape,
        }
    }

    #[derive(Default)]
    struct Log(Vec<(u32, ImStep)>);
    impl ImExecutor for Log {
        fn step(&mut self, step: ImStep, rec: &UnlitBoxRecord) -> Result<()> {
            self.0.push((rec.query_slot, step));
            Ok(())
        }
    }

    #[test]
    fn per_record_order_interleaves_setter_draw_and_row_258() {
        use ImStep::*;
        let mut records = vec![record(ProxyShape::Box), record(ProxyShape::Shape2), record(ProxyShape::NoDraw(9)), record(ProxyShape::Shape3)];
        for (i, r) in records.iter_mut().enumerate() {
            r.query_slot = i as u32;
        }
        let mut log = Log::default();
        let summary = run(&mut log, &records).unwrap();
        let expect = [
            (0, QueryBegin), (0, SelectPass), (0, World { inline: true }), (0, Draw(UnlitMesh::Box)), (0, Row258), (0, QueryEnd),
            (1, QueryBegin), (1, SelectPass), (1, World { inline: false }), (1, Draw(UnlitMesh::Bf00f40)), (1, Row258), (1, QueryEnd),
            // Kind > 3: 036B7DF1 `ja 036B87A5`, past the row-258 guard.
            (2, QueryBegin), (2, SelectPass), (2, QueryEnd),
            (3, QueryBegin), (3, SelectPass), (3, World { inline: false }), (3, Draw(UnlitMesh::Bf00f28)), (3, Row258), (3, QueryEnd),
        ];
        assert_eq!(log.0, expect);
        assert_eq!((summary.records, summary.no_draw, summary.draws), (4, 1, [1, 1, 0, 1]));
    }

    #[test]
    fn shape_one_draws_bf00f38_through_the_out_of_line_setter() {
        assert_eq!(
            record_steps(ProxyShape::Shape1),
            [ImStep::QueryBegin, ImStep::SelectPass, ImStep::World { inline: false }, ImStep::Draw(UnlitMesh::Bf00f38), ImStep::Row258, ImStep::QueryEnd]
        );
    }

    #[test]
    fn world_matrix_follows_the_stock_fma_chain() {
        let r = record(ProxyShape::Box);
        let m = world_matrix(&r);
        assert_eq!(m[0], [2.0, 4.0, 6.0, 0.0]);
        assert_eq!(m[1], [-12.0, 15.0, 1.5, 0.0]);
        assert_eq!(m[2], [1.0, 0.0, 28.0, 0.0]);
        assert_eq!(m[3], [10.0, -20.0, 30.0, 0.0]);
        // b0*e0 = -0 plus the +0 products of the zero multipliers is +0 (the fma chain adds them).
        let mut neg = r;
        neg.basis[0][1] = -0.0;
        assert_eq!(world_matrix(&neg)[0][1].to_bits(), 0.0f32.to_bits());
        // An infinite basis lane poisons the rows it is multiplied by zero into (stock, not fixed).
        let mut inf = r;
        inf.basis[1][0] = f32::INFINITY;
        let m = world_matrix(&inf);
        assert!(m[0][0].is_nan() && m[1][0].is_infinite() && m[2][0].is_nan() && m[3][0].is_nan());
    }
}
