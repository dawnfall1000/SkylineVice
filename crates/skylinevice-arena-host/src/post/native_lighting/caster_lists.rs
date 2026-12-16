//! Range 54. Re-read the job's lists at each AF2A0 stage. No title
//! object or camera pointer outlives the selected phase.
#[path = "caster_billboard_constants.rs"]
mod caster_billboard_constants;
#[path = "caster_member_state.rs"]
mod caster_member_state;
#[path = "caster_particle.rs"]
mod caster_particle;
#[path = "caster_proxy.rs"]
mod caster_proxy;
#[path = "caster_transient.rs"]
mod caster_transient;
use super::{
    caster_array, caster_billboard,
    caster_rows::{List, Rows},
};
use crate::native_geometry::depth_lists::cascade_draw::{self, MissingDraw};
use crate::native_geometry::depth_lists::caster_ordinary::{self, ListCapture};
use crate::{
    native_geometry::{title_mem::TitleMemory, world_list::*},
    native_mainview::{job, services},
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;
use sv_frame::{frame_graph::JobCtx, renderer_context, thread_render_state};

fn call(row: List, job: u32, index: u32, slice: u32, selector: u32) -> WorldListCall {
    let mut record = RunRecord::default();
    match row.offset {
        18 => record.preserved = [0, 1, 0],
        19 => record.preserved = [0, 0, 1],
        _ => (),
    }
    WorldListCall {
        job,
        list: ListSnapshot {
            header: row.address as usize,
            ..Default::default()
        },
        kind: row.kind,
        view: 2,
        queue_view: index,
        input: row.pass,
        slice: slice as i32,
        extra: 0,
        masks: ListMasks::default(),
        lod_gate: matches!(row.offset, 15 | 17),
        selection: ListSelection::from_selector(selector),
        has_predicate: false,
        has_batch_transitions: false,
        record,
    }
}

struct Sink<'a, 'ctx> {
    ctx: &'a mut JobCtx<'ctx>,
    camera: Option<&'a job::DepthProjection>,
    camera_address: usize,
    raw: [f32; 6],
    slice: i32,
    recorded: usize,
    billboards: usize,
    models: [usize; 2],
    capture: ListCapture,
    mem: &'a dyn TitleMemory,
    tls: usize,
    offset: u32,
    target: &'a (u64, NativeBinding),
    fixed: &'a mut crate::native_geometry::world_material::FixedState,
    pending: BTreeMap<(u32, usize), (usize, String)>,
    empty: usize,
}
impl Sink<'_, '_> {
    fn components(&mut self, obj: usize, p: DrawParams) -> Result<usize> {
        use super::cascade_proxy::{self, Work};
        ensure!(
            (23..=26).contains(&p.job),
            "unsupported component job {}",
            p.job
        );
        let state = thread_render_state::current().context("missing component state")?;
        let profile = self.mem.u8_at(state + 0x125d2)?;
        let work =
            cascade_proxy::caster(self.ctx, self.mem, obj, p.to_bytes(), self.camera, profile)?;
        let targets = std::slice::from_ref(self.target);
        // Each 0637A2EF iteration is an independent component draw. Retain
        // fixed-state changes even when a pass has no usable pipeline.
        let mut packets = Vec::new();
        let mut pending = Vec::new();
        for batch in work {
            let Work::Components(models) = batch else {
                pending.push(format!("{batch:x?}"));
                continue;
            };
            for (model, result) in models {
                match result {
                    Ok(mut draws) => {
                        let failures = draws.caster_pipelines(self.fixed, targets)?;
                        for (index, packet) in draws.packets.drain(..).enumerate() {
                            if packet.program.is_some()
                                && packet.storage.is_some()
                                && packet.pipeline.is_some()
                            {
                                packets.push(packet);
                            } else {
                                let reason = failures.get(&index)
                                    .map(|error| format!("{error:#}"))
                                    .unwrap_or_else(|| "incomplete caster packet".into());
                                pending.push(format!(
                                    "item={} {} pass={} program={} storage={} pipeline={} reason={reason}",
                                    model.item,
                                    packet.plan.name,
                                    packet.plan.pass_ordinal,
                                    packet.program.is_some(),
                                    packet.storage.is_some(),
                                    packet.pipeline.is_some()
                                ));
                            }
                        }
                    }
                    Err(e) if e.is::<ash::vk::Result>() => return Err(e),
                    Err(e) => pending.push(format!("item={} {e:#}", model.item)),
                }
            }
        }
        if packets.is_empty() {
            if !pending.is_empty() {
                return Err(MissingDraw(format!("skipped components {pending:?}")).into());
            }
            return Ok(0);
        }
        let command = *self
            .ctx
            .segment()
            .context("missing caster component segment")?;
        let (draws, _) = crate::native_geometry::depth_lists::cascade_draw::record(
            services::job_env()?.image,
            command,
            &mut packets,
            targets,
            self.raw,
        )?;
        self.recorded += draws;
        super::log_once("caster-components", || {
            format!(
                "slice={} job={} profile={profile} component_draws={draws} pending_models={} recorded, submission pending",
                self.slice,
                p.job,
                pending.len()
            )
        });
        if !pending.is_empty() {
            crate::native_geometry::depth_lists::draw_break::skipped(
                "range54 component",
                self.slice,
                || {
                    format!(
                        "slice={} skipped components={} first={}",
                        self.slice,
                        pending.len(),
                        pending[0]
                    )
                },
            );
        }
        Ok(draws)
    }

    /// 0638B780 steps in stock order. Returns the recorded draw count and the
    /// named reason for every call that could not be issued.
    fn alternate(
        &mut self,
        p: DrawParams,
        stage: ListStage,
        steps: Vec<caster_proxy::Step>,
    ) -> Result<(usize, Vec<String>)> {
        use caster_proxy::Step;
        // Stores of 07D15DC0 go through their own handle on the same image.
        let mut title = crate::native_geometry::title_mem::ImageMemory::live()?;
        let mut draws = 0;
        let mut pending = Vec::new();
        for step in steps {
            let batch = match step {
                Step::Pending(reason) => {
                    pending.push(reason);
                    continue;
                }
                Step::Child(batch) => Some(batch),
                Step::Member { item, member, direct, batch } => {
                    let label = format!("member {member:x?}");
                    if !self.member_predicate(&mut title, item, direct, &label, &mut pending)? {
                        continue;
                    }
                    batch
                }
                Step::Special(special) => {
                    self.special(p, stage, &mut title, special, &mut draws, &mut pending)?;
                    continue;
                }
            };
            let Some(batch) = batch else { continue };
            self.alternate_draw(p, stage, &batch, None, &mut draws, &mut pending)?;
        }
        self.recorded += draws;
        Ok((draws, pending))
    }

    /// The vt+120h predicate: 07D1B230, or 07D15DC0 installed directly (F1).
    /// True when the stock call goes on to 00330780 and the draw.
    fn member_predicate(
        &mut self,
        title: &mut crate::native_geometry::title_mem::ImageMemory,
        item: usize,
        direct: bool,
        label: &str,
        pending: &mut Vec<String>,
    ) -> Result<bool> {
        use caster_member_state::Member;
        let state = if direct {
            caster_member_state::state_update(title, self.tls, item)?
        } else {
            caster_member_state::prepare(title, self.tls, item)?
        };
        match state {
            Member::Skip => Ok(false),
            Member::Pending(reason) => {
                sv_core::startup_guard_log::observe_once(
                    "alternate visibility member",
                    item as u64,
                    || reason.clone(),
                );
                pending.push(format!("{label} {reason}"));
                Ok(false)
            }
            Member::Draw { publish } => {
                self.member_publication(publish)?;
                Ok(true)
            }
        }
    }

    /// One native 003324B0 request after its caller chose the pair.
    fn alternate_draw(
        &mut self,
        p: DrawParams,
        stage: ListStage,
        batch: &caster_proxy::Batch,
        special: Option<crate::native_geometry::depth_lists::caster_alternate::Special>,
        draws: &mut usize,
        pending: &mut Vec<String>,
    ) -> Result<()> {
        let mut draw = match batch.draw() {
            Ok(Some(draw)) => draw,
            Ok(None) => return Ok(()),
            Err(reason) => {
                pending.push(reason);
                return Ok(());
            }
        };
        draw.special = special;
        // 00322D80-style Prepare traversal captures only mode 4 tails.
        if stage == ListStage::Prepare {
            if draw.spans.iter().any(|s| s.mode != 0) {
                pending.push(format!("alternate prepare capture item={:x}", draw.item));
            }
            return Ok(());
        }
        use crate::native_geometry::depth_lists::caster_alternate::{self, Outcome};
        match caster_alternate::record(
            self.ctx,
            self.camera,
            self.raw,
            self.mem,
            self.tls,
            p,
            &draw,
            self.fixed,
            self.target,
        ) {
            Ok(Outcome::Empty) => {}
            Ok(Outcome::Recorded(n)) => *draws += n,
            Ok(Outcome::Partial { draws: n, reason }) => {
                *draws += n;
                pending.push(reason);
            }
            Err(e) if e.is::<MissingDraw>() => pending.push(format!("{e:#}")),
            Err(e) => return Err(e),
        }
        Ok(())
    }

    /// 0032B052 special member route: the item's predicate, 00330780's bit-1
    /// publish, then each 003324B0 call with its instance count. 037B1660
    /// binds each entry's 24-byte records at `word_C62C1AA` for its call.
    fn special(
        &mut self,
        p: DrawParams,
        stage: ListStage,
        title: &mut crate::native_geometry::title_mem::ImageMemory,
        special: caster_proxy::SpecialStep,
        draws: &mut usize,
        pending: &mut Vec<String>,
    ) -> Result<()> {
        use caster_proxy::SpecialArm;
        use crate::native_geometry::depth_lists::caster_alternate::Special;
        let item = special.item;
        let label = format!("special item={item:x} method={:x}", special.method);
        if !self.member_predicate(title, item, special.direct, &label, pending)? {
            return Ok(());
        }
        let records = match special.publish {
            Some((address, count)) => match self.special_publish(title, item, address, count) {
                Ok(records) => records,
                Err(e) if e.is::<MissingDraw>() => {
                    pending.push(format!("{label} {e:#}"));
                    return Ok(());
                }
                Err(e) => return Err(e),
            },
            None => None,
        };
        let slot = self.mem.u16_at(self.mem.global(0x0c62_c1aa))?;
        for call in special.draws {
            // 037B1660.c:672..700 binds the entry's structured buffer first.
            let bound = match call.entry {
                Some(entry) if slot != 0 && entry.records != 0 => {
                    let Some(bytes) = entry.count.checked_mul(24) else {
                        pending.push(format!(
                            "{label} entry records {:x} count={} exceed the slot range",
                            entry.records, entry.count
                        ));
                        continue;
                    };
                    let (binds, _) = job::services(self.ctx).context("special entry services")?;
                    sv_prim::bind_tables::entries::bind_inline_cpu(
                        &mut binds.tables,
                        sv_prim::bind_tables::Route::GraphicsOnly,
                        slot,
                        entry.records as usize,
                        bytes,
                        24,
                        0,
                    )?;
                    true
                }
                _ => false,
            };
            // ctx+74268 is the per-draw raster selection, restored after the call.
            let saved = self.fixed.raster;
            if let Some(entry) = call.entry
                && !special.keep_view
            {
                self.fixed.raster = Some(entry.view);
            }
            let result = match call.arm {
                SpecialArm::Empty(_) => Ok(()),
                SpecialArm::Refused(reason) => {
                    pending.push(reason);
                    Ok(())
                }
                SpecialArm::Draw { batch, .. } => self.alternate_draw(
                    p,
                    stage,
                    &batch,
                    Some(Special { count: call.count, records }),
                    draws,
                    pending,
                ),
            };
            self.fixed.raster = saved;
            if bound {
                // 037B1660.c:698 / :788: TLS-10ECh holds the entry window for the call
                // only. No title code runs between, so the net store is zero.
                special_tls_init(title, self.tls)?;
                title.put_u32(self.tls - 4332, 0)?;
            }
            result?;
        }
        Ok(())
    }

    /// 00330780 for item+5Dh bit 1: TLS-1100h/-10F8h/-10F0h when
    /// `qword_E383EA0` is set, then the `word_E383E9E` instance slot.
    fn special_publish(
        &mut self,
        title: &mut crate::native_geometry::title_mem::ImageMemory,
        item: usize,
        address: usize,
        count: u32,
    ) -> Result<Option<(u16, usize, u32)>> {
        let tls = self.tls;
        let gate = self.mem.u64_at(self.mem.global(0x0e38_3ea0))?;
        sv_core::startup_guard_log::observe_once("alternate special E383EA0", gate, || {
            format!("qword_E383EA0={gate:x} item={item:x} records={address:x} instances={count}")
        });
        if gate != 0 {
            special_tls_init(title, tls)?;
            title.put_u64(tls - 4352, address as u64)?;
            title.put_u64(tls - 4344, u64::from(count.wrapping_mul(128)))?;
            title.put_u32(tls - 4336, 0)?;
        }
        let semantic = self.mem.u16_at(self.mem.global(0x0e38_3e9e))?;
        if semantic == 0 {
            return Ok(None);
        }
        // The V# carries count & 1FFFFFFh records of 128 bytes; a larger count
        // would bind a different range than the draws consume.
        let bytes = count.checked_mul(128).ok_or_else(|| {
            MissingDraw(format!("special instance count {count:#x} exceeds the 25-bit V# range"))
        })?;
        let (binds, _) = job::services(self.ctx).context("special instance services")?;
        sv_prim::bind_tables::entries::bind_inline_cpu(
            &mut binds.tables,
            sv_prim::bind_tables::Route::GraphicsOnly,
            semantic,
            address,
            bytes,
            128,
            0,
        )?;
        Ok(Some((semantic, address, count)))
    }

    /// 07D15DC0 sets dirty bit 40 on both contexts; 07D1B2D9 publishes the
    /// member's three-vec4 F record before its draws.
    fn member_publication(&mut self, publish: Option<(u16, usize)>) -> Result<()> {
        let constants = publish
            .map(|(id, address)| -> Result<_> {
                let mut bytes = [0u8; 48];
                self.mem.read_gpu_input(address, &mut bytes)?;
                Ok((id, bytes))
            })
            .transpose()?;
        let (binds, ring) = job::services(self.ctx).context("alternate member services")?;
        binds.tables.gfx.mark_worker_dirty();
        if let Some(compute) = binds.tables.compute.as_mut() {
            compute.mark_worker_dirty();
        }
        if let Some((id, bytes)) = constants {
            sv_prim::bind_tables::publish_transient(
                &mut binds.tables,
                sv_prim::bind_tables::Route::Graphics,
                &mut ring.ring,
                id,
                &bytes,
            )?;
        }
        Ok(())
    }
}

/// The lazy TLS-10C1h init both 00330780 and 037B1660 run before a TLS store.
fn special_tls_init(title: &mut dyn TitleMemory, tls: usize) -> Result<()> {
    if title.u8_at(tls - 4289)? == 0 {
        let flags = title.u8_at(tls - 4496)?;
        title.put_u8(tls - 4496, flags & !1)?;
        title.put_u8(tls - 4289, 1)?;
    }
    Ok(())
}

impl NativeListSink for Sink<'_, '_> {
    fn begin_stage(&mut self, _: &WorldListCall, _: StageContext) -> Result<()> {
        Ok(())
    }
    fn end_stage(&mut self, stage: ListStage, exit: StageExit) -> Result<()> {
        if stage == ListStage::Prepare && exit == StageExit::Failed {
            self.capture.fail();
        }
        Ok(())
    }
    fn abort_list(&mut self, _: &WorldListCall) -> Result<()> {
        Ok(())
    }
    fn stage_barrier(&mut self, _: &WorldListCall) -> Result<()> {
        self.capture.barrier(services::job_env()?.image, self.slice, self.offset)
    }
    fn predicate(&mut self, _: &PredicateQuery<'_>) -> Result<bool> {
        bail!("unexpected caster predicate")
    }
    fn batch_transition(&mut self, _: BatchTransition) -> Result<()> {
        bail!("unexpected caster batch")
    }
    fn proxy(&mut self, inv: &ProxyInvocation<'_>) -> Result<ProxyOutcome> {
        let m = self.mem;
        let f = (m.u64_at(
            (inv.vptr as usize)
                .checked_add(0x30)
                .context("caster vtable")?,
        )? as usize)
            .wrapping_sub(m.global(0));
        let p = inv.params;
        let obj = inv.proxy as usize;
        let mut pending_outcome = ProxyOutcome::CpuOnly;
        let selected = match f {
            0x003e85d0 => match self.components(obj, p) {
                Ok(0) => None,
                Ok(_) => return Ok(ProxyOutcome::Recorded),
                Err(error) if error.is::<MissingDraw>() => Some(format!("{error:#}")),
                Err(error) => return Err(error),
            },
            0x063487d0 => match caster_array::select(m, self.tls, obj, p.kind, self.offset)? {
                None => None,
                Some(s) => {
                    use crate::native_geometry::depth_lists::caster_mesh::{self, Outcome};
                    let before = self.recorded;
                    let array = if let Some(source) = s.array {
                        match caster_mesh::prepare(
                            self.ctx,
                            self.camera,
                            self.raw,
                            self.slice,
                            m,
                            self.tls,
                            obj,
                            source,
                            p.view_kind,
                            caster_mesh::Layout::Array,
                            self.fixed,
                            self.target,
                        ) {
                            Ok(Outcome::Recorded(n)) => {
                                self.recorded += n;
                                if s.alternate.is_none() {
                                    return Ok(ProxyOutcome::Recorded);
                                }
                                None
                            }
                            Ok(Outcome::Pending(detail)) => Some(detail),
                            Ok(Outcome::Empty) => None,
                            Err(e) => return Err(e),
                        }
                    } else {
                        None
                    };
                    let alternate = s
                        .alternate
                        .map(|source| caster_array::billboard(m, obj, source))
                        .transpose();
                    match alternate {
                        Ok(Some(Some(b))) => {
                            let constants =
                                caster_billboard_constants::capture(m, b.record, b.textures);
                            let prepared =
                                crate::native_geometry::mesh_route::billboard_cascade::prepare(
                                    self.ctx,
                                    self.camera,
                                    b.wind_key,
                                    services::job_env()?.image,
                                    b.technique,
                                    *self.fixed,
                                    self.target,
                                    m,
                                    self.tls,
                                    b.source,
                                    b.variant,
                                    self.slice,
                                    b.textures[0],
                                    constants.as_ref().ok().copied(),
                                );
                            let prepared = match prepared {
                                Ok(draw) => {
                                    if draw.errors.is_empty() && b.indirect {
                                        crate::native_geometry::mesh_route::billboard_cascade::record(
                                       services::job_env()?.image,m,b.source,b.variant,p.job,p.slice,self.target,self.raw,&draw)?;
                                        Ok(None)
                                    } else {
                                        Ok(Some(draw))
                                    }
                                }
                                Err(e) if e.is::<ash::vk::Result>() => return Err(e),
                                Err(e) => Err(e),
                            };
                            let status = match prepared {
                                Ok(None) => {
                                    self.recorded += 1;
                                    self.billboards += 1;
                                    if array.is_none() {
                                        return Ok(ProxyOutcome::Recorded);
                                    }
                                    "recorded".to_owned()
                                }
                                Ok(Some(draw)) => format!(
                                    "pipeline={:?} pushes={} writes={} errors={:?} remaining={:?}",
                                    draw.pipeline.pipeline,
                                    draw.push.len(),
                                    draw.writes.len(),
                                    draw.errors,
                                    draw.plan
                                        .bindings
                                        .iter()
                                        .filter(|v| v.immutable.is_none()
                                            && !draw.writes.iter().any(|w| w.binding == v.binding))
                                        .map(|v| (v.binding, v.slot))
                                        .collect::<Vec<_>>(),
                                ),
                                Err(e) => format!("prepare={e:#}"),
                            };
                            Some(format!(
                                "billboard technique={} textures={:x?} wind={:x} indirect={} instances={} constants={:?} {status} array={array:?}",
                                b.technique,
                                b.textures,
                                b.wind_key,
                                b.indirect,
                                b.instances,
                                constants.as_ref().map(|row| row.len())
                            ))
                        }
                        Err(e) => Some(format!("billboard={e:#} array={array:?}")),
                        _ if array.is_none() && self.recorded > before => {
                            return Ok(ProxyOutcome::Recorded);
                        }
                        _ => array,
                    }
                }
            },
            0x0637be10 => {
                match caster_billboard::select(m, self.tls, obj, p.kind, p.input)? {
                    None => None,
                    Some(entry) => match caster_particle::selected(m, self.tls, entry, p.job) {
                        Ok(false) => None,
                        Ok(true) => {
                            let before = self.recorded;
                            let result = caster_particle::draw_emitters(
                                m,
                                self.tls,
                                entry,
                                p.kind,
                                p.view_kind,
                                |drawable, semantic, records| {
                                    let n=crate::native_geometry::depth_lists::particle_models::record(
                                self.ctx,self.camera,self.raw,self.fixed,self.target,m,self.tls,drawable,p.view_kind,semantic,records)?;
                                    self.recorded += n;
                                    super::log_once("particle-shadow-draw", || {
                                        format!(
                                            "particle shadow records={} semantic={semantic:x} draws={n} recorded",
                                            records.len()
                                        )
                                    });
                                    Ok(())
                                },
                            );
                            match result {
                                Ok(None) if self.recorded > before => {
                                    return Ok(ProxyOutcome::Recorded);
                                }
                                Ok(value) => value,
                                Err(e) if e.is::<MissingDraw>() => {
                                    Some(format!("particle system={entry:x} {e:#}"))
                                }
                                Err(e) => return Err(e),
                            }
                        }
                        Err(e) => Some(format!("particle system={entry:x} {e:#}")),
                    },
                }
            }
            0x063509e0 => {
                use crate::native_geometry::depth_lists::caster_mesh::{self, Outcome};
                let prepared = caster_transient::select(m, self.tls, obj, p).and_then(|source| {
                    let Some(source) = source else {
                        return Ok(Outcome::Empty);
                    };
                    caster_mesh::prepare(
                        self.ctx,
                        self.camera,
                        self.raw,
                        self.slice,
                        m,
                        self.tls,
                        obj,
                        source,
                        p.view_kind,
                        caster_mesh::Layout::Transient,
                        self.fixed,
                        self.target,
                    )
                });
                match prepared {
                    Ok(Outcome::Empty) => None,
                    Ok(Outcome::Recorded(n)) => {
                        self.recorded += n;
                        eprintln!(
                            "SkylineVice native lighting: transient caster obj={obj:x} draws={n} recorded"
                        );
                        return Ok(ProxyOutcome::Recorded);
                    }
                    Ok(Outcome::Pending(detail)) => Some(format!("transient obj={obj:x} {detail}")),
                    Err(e) => return Err(e),
                }
            }
            0x0638a010 => {
                use caster_proxy::Alternate;
                match caster_proxy::alternate(m, obj, p, self.tls, self.camera_address)? {
                    Alternate::Empty => None,
                    Alternate::Pending(detail) => Some(detail),
                    Alternate::Steps(steps, detail) => {
                        let (draws, pending) = self.alternate(p, inv.stage, steps)?;
                        super::log_once(&format!("caster-alternate-{}", self.slice), || {
                            format!(
                                "slice={} obj={obj:x} alternate_draws={draws} pending={} recorded",
                                self.slice,
                                pending.len()
                            )
                        });
                        if pending.is_empty() {
                            if draws != 0 {
                                return Ok(ProxyOutcome::Recorded);
                            }
                            None
                        } else {
                            if draws != 0 {
                                pending_outcome = ProxyOutcome::Recorded;
                            }
                            Some(format!("{} first={} {detail}", pending.len(), pending[0]))
                        }
                    }
                }
            }
            0x0634ffd0 | 0x0634fd60 | 0x063540a0 => {
                use caster_ordinary::Outcome;
                let compound = f == 0x063540a0;
                let carried = compound || f == 0x0634ffd0;
                let result = (|| -> Result<Outcome> {
                    if compound {
                        if let Some(reason) = caster_proxy::compound_pending(m, obj, p)? {
                            return Err(MissingDraw(reason).into());
                        }
                        // 06342505 precedes both compound routes. This is
                        // the original CPU invalidation of the thread's cached
                        // rows. The context dirty flags are null guarded.
                        // SAFETY: Live range 54 worker, active title TLS and
                        // staged image, no arguments or returned resources.
                        let invalidate: extern "sysv64" fn() = unsafe {
                            std::mem::transmute(m.global(0x02603d00))
                        };
                        invalidate();
                    }
                    caster_ordinary::record(
                        self.ctx,
                        self.camera,
                        self.raw,
                        m,
                        self.tls,
                        obj,
                        p,
                        carried,
                        if compound { caster_proxy::embedded_force(m, obj)? } else { None },
                        inv.stage,
                        &mut self.capture,
                        self.fixed,
                        self.target,
                    )
                })();
                match result {
                    Ok(Outcome::Empty) => None,
                    Ok(Outcome::Prepared) => return Ok(ProxyOutcome::Recorded),
                    Ok(Outcome::Recorded(n)) => {
                        self.recorded += n;
                        self.models[usize::from(p.input != 32)] += n;
                        return Ok(ProxyOutcome::Recorded);
                    }
                    Ok(Outcome::Partial { draws, reason }) => {
                        self.recorded += draws;
                        self.models[usize::from(p.input != 32)] += draws;
                        pending_outcome = ProxyOutcome::Recorded;
                        Some(format!("obj={obj:x} view={:x} {reason}", p.view_kind))
                    }
                    Err(e) if !e.is::<MissingDraw>() => return Err(e),
                    Err(e) if carried && !compound => {
                        Some(format!("{} {e:#}", caster_proxy::carried(m, obj, p)?))
                    }
                    Err(e) => {
                        if inv.stage == ListStage::Prepare && p.input == 1 {
                            self.capture.fail();
                        }
                        Some(format!("obj={obj:x} view={:x} {e:#}", p.view_kind))
                    }
                }
            }
            _ => Some(format!(
                "vt={:x} obj={obj:x} lane={} view={:x}",
                (inv.vptr as usize).wrapping_sub(m.global(0)),
                inv.entry.lane_tzcnt(),
                p.view_kind
            )),
        };
        if let Some(detail) = selected {
            crate::native_geometry::depth_lists::draw_break::skipped(
                "range54 proxy",
                (self.slice, self.offset, f),
                || {
                    format!(
                        "slice={} list={:x} method={f:x} obj={obj:x} skipped {detail}",
                        self.slice, self.offset
                    )
                },
            );
            self.pending
                .entry((self.offset, f))
                .or_insert((0, detail))
                .0 += 1;
            Ok(pending_outcome)
        } else {
            self.empty += 1;
            Ok(ProxyOutcome::ExplicitEmpty)
        }
    }
}

pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    m: &mut dyn TitleMemory,
    slice: u32,
    rows: &Rows,
    target: (u64, NativeBinding),
) -> Result<bool> {
    let env = services::job_env()?;
    let tls = env.tls;
    let phase = ctx.job.argument as usize;
    let camera = m.global(rows.camera_va);
    let frame = unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) }?
        .context("caster frame")?
        .key();
    let (binds, ring) = job::services(ctx).context("caster frame services")?;
    ring.enter_frame(frame);
    binds
        .camera
        .begin_frame(((frame.slot() as u64) << 56) | frame.generation());
    let _scope = if thread_render_state::current().is_none() {
        Some(thread_render_state::enter(
            env.image,
            tls,
            renderer_context::thread_context_id(),
        )?)
    } else {
        None
    };
    let state = thread_render_state::current().context("caster state")?;
    let saved = m.u32_at(tls - 0xa3c)?;
    let lane = m.u8_at(tls - 0x144)? as usize;
    let profile = m.u32_at(m.global(0xbe85dd0))? as i32;
    let tier = m.u8_at(state + 0x125d2)?;
    let result = (|| -> Result<bool> {
        let projection = job::cascade_camera(ctx, phase, camera)?;
        super::cascade_lists::viewport(m, camera)?;
        unsafe {
            let select: extern "sysv64" fn(usize, u32) = std::mem::transmute(m.global(0x11e66e0));
            select(phase, slice);
        }
        m.put_u32(tls - 0x1304, slice)?;
        if slice >= 3 && m.u32_at(m.global(0xbe86bf4))? == 0 {
            m.put_u8(tls - 0x10c4, 1)?;
        }
        let dynamic = m.u8_at(m.global(0xbf143bc))? & 1 != 0;
        if dynamic {
            m.put_u32(tls - 0x12d0, 1)?;
        }
        m.put_u32(tls - 0xa3c, 1)?;
        let mut raw = [0f32; 6];
        for (i, d) in raw.iter_mut().enumerate() {
            *d = m.f32_at(camera + 0x718 + 4 * i)?;
        }
        cascade_draw::validate_targets(std::slice::from_ref(&target))?;
        let mut recorded = 0;
        let mut billboards = 0;
        let mut models = [0; 2];
        let mut pending = BTreeMap::new();
        let mut empty = 0;
        let mut errors = Vec::new();
        let mut modes = Vec::new();
        let late = m.u32_at(m.global(0xbe85dd8))? as i32;
        let mut fixed = crate::native_geometry::world_material::FixedState {
            color: None,
            depth: Some(m.u16_at(state + 0x1221e)?),
            raster: Some(m.u8_at(state + 0x1221c)?),
            stencil: Some(m.u32_at(state + 0x12218)?),
        };
        for row in rows.lists {
            if matches!(row.offset, 0 | 16) {
                fixed.color = Some(m.u16_at(m.global(0xe392a56))?);
                let id = if row.offset == 0 { profile } else { late };
                m.put_u8(state + 0x125d1, 0)?;
                m.put_u8(state + 0x125d2, if id < 0 { 2 } else { id as u8 })?;
            }
            if row.offset == 6 {
                m.put_u64(tls - 0xe8, 0)?;
                let mode = if !dynamic {
                    1
                } else if m.u8_at(tls - 0x1323)? & 1 != 0 {
                    3
                } else {
                    4
                };
                m.put_u32(tls - 0x12d0, mode)?;
            }
            if row.count <= 0 {
                continue;
            }
            let selector = m.u32_at(tls - 0x12d0)?;
            modes.push((row.offset, selector));
            let call = call(row, ctx.key.job_type, rows.index, slice, selector);
            let mut sink = Sink {
                ctx,
                camera: projection.as_ref(),
                camera_address: camera,
                raw,
                slice: slice as i32,
                recorded,
                billboards,
                models,
                capture: ListCapture::default(),
                mem: m,
                tls,
                offset: row.offset,
                target: &target,
                fixed: &mut fixed,
                pending,
                empty,
            };
            if let Err(e) = run_title_world_list(&call, m, &mut sink) {
                errors.push(format!(
                    "list {} entries={:#x} {e:#}",
                    row.offset, row.entries
                ));
            }
            recorded = sink.recorded;
            billboards = sink.billboards;
            models = sink.models;
            pending = sink.pending;
            empty = sink.empty;
        }
        super::log_once(&format!("caster-{slice}"), || {
            format!(
                "range54 slice={slice} all={} profile={profile} projection={} target={:x} modes={modes:?} recorded={recorded} empty={empty} billboards={billboards} models={models:?} pending={pending:x?} errors={errors:?}",
                rows.all,
                projection.is_some(),
                target.0
            )
        });
        ensure!(
            rows.all,
            "partial caster update requires 011EEB60 for slice {slice}"
        );
        for ((offset, method), (count, first)) in &pending {
            super::log_once(&format!("caster-skip-{slice}-{offset}-{method}"), || {
                format!(
                    "range54 slice={slice} list={offset:x} method={method:x} skipped_proxies={count} recorded_draws={recorded} first={first}"
                )
            });
        }
        ensure!(
            errors.is_empty(),
            "caster slice {slice} depth draws pending {pending:x?} errors={errors:?}"
        );
        Ok(pending.is_empty())
    })();
    let cleanup = [
        m.put_u8(state + 0x125d1, 0),
        m.put_u8(state + 0x125d2, tier),
        m.put_u8(tls - 0x10c4, 0),
        m.put_u32(tls - 0x1304, u32::MAX),
        m.put_u32(tls - 0xa3c, saved),
        m.put_u64(tls - 0xe8, 0),
        m.put_u8(m.global(0xbe85b68) + 4 * lane, 0),
    ];
    let flushed = job::services(ctx).context("caster frame close")?.1.flush();
    let no_pending = result?;
    for field in cleanup {
        field?;
    }
    flushed?;
    Ok(no_pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_local_flags_do_not_leak() {
        for offset in 0..20 {
            let row = List {
                offset,
                address: 1,
                count: 0,
                entries: 0,
                kind: 3,
                pass: 1,
            };
            let c = call(row, 23, 3, 0, 3);
            assert_eq!(c.lod_gate, offset == 15 || offset == 17);
            assert_eq!(
                c.record.preserved,
                [0, u8::from(offset != 19), u8::from(offset != 18)]
            );
        }
    }
}
