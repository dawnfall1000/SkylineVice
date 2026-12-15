//! Job 65, 02E365B1..02E368F9. Observe CPU selection inside the job lifetime.
//! Only a fully traversed and recorded batch can supply the job 65 pyramid.
use super::{opaque_list_jobs::list_address, title_mem::TitleMemory, world_list::*};
use anyhow::{Result, ensure};
use sv_core::startup_guard_log::observe_once;

#[path = "draw_break.rs"]
pub(crate) mod draw_break;
#[path = "caster_draw.rs"]
mod caster_draw;
#[path = "caster_indices.rs"]
mod caster_indices;
#[path = "caster_segment.rs"]
mod caster_segment;
#[path = "caster_sources.rs"]
mod caster_sources;
#[path = "caster_items.rs"]
mod caster_items;
#[path = "caster_bounds.rs"]
mod caster_bounds;
#[path = "caster_pass.rs"]
mod caster_pass;
#[path = "caster_ordinary.rs"]
pub(crate) mod caster_ordinary;
#[path = "caster_alternate.rs"]
pub(crate) mod caster_alternate;
#[path = "particle_models.rs"]
pub(crate) mod particle_models;
#[path = "caster_mesh.rs"]
pub(crate) mod caster_mesh;
#[path = "cascade_draw.rs"]
pub(crate) mod cascade_draw;
#[path = "cascade_items.rs"]
mod cascade_items;
#[path = "cascade_material.rs"]
pub(crate) mod cascade_material;
#[path = "depth_batch.rs"]
mod depth_batch;
#[path = "depth_bindings.rs"]
mod depth_bindings;
#[path = "depth_camera.rs"]
mod depth_camera;
#[path = "depth_commands.rs"]
mod depth_commands;
#[path = "depth_extras.rs"]
mod depth_extras;
#[path = "depth_first_root.rs"]
pub(super) mod depth_first_root;
pub(crate) use depth_first_root::{acquire as acquire_first_root, acquire_third as acquire_third_root};
pub(super) use depth_first_root::acquire_second as acquire_second_root;
pub(crate) use depth_frame_rows::projection_row;
#[path = "depth_frame_rows.rs"]
mod depth_frame_rows;
#[path = "depth_fixed.rs"]
mod depth_fixed;
#[path = "depth_item.rs"]
mod depth_item;
#[path = "depth_mesh.rs"]
mod depth_mesh;
#[path = "depth_materials.rs"]
mod depth_materials;
#[path = "depth_models.rs"]
mod depth_models;
pub(crate) use depth_models::{Span as AlternateSpan, alternate_spans};
#[path = "depth_pipeline.rs"]
mod depth_pipeline;
#[path = "depth_programs.rs"]
mod depth_programs;
#[path = "depth_raster.rs"]
mod depth_raster;

/// Early opaque jobs can enter a recording scope before its frame is bound.
pub(super) fn opaque_scissor(
    mem: &dyn TitleMemory,
) -> Option<(sv_frame::FrameGeneration, super::world_scissor::ScissorRect)> {
    let requested = sv_frame::recording_scope::current_native_recording().and_then(|s| s.frame);
    depth_raster::opaque_pending(mem, requested, depth_raster::worker_scissor()?)
}

#[path = "depth_reads.rs"]
mod depth_reads;
#[path = "shadow_draw.rs"]
mod shadow_draw;
#[path = "shadow_roots.rs"]
mod shadow_roots;
#[path = "shadow_tail.rs"]
mod shadow_tail;
#[path = "depth_record.rs"]
mod depth_record;
#[path = "depth_sets.rs"]
mod depth_sets;
#[path = "depth_storage.rs"]
mod depth_storage;
#[cfg(test)]
pub(super) use depth_storage::shadow_destination;
pub(crate) use depth_storage::{dictionary_image, fixed_sampled_as};
pub(super) use depth_storage::{material_image, material_gradient_image, TerrainTextures, shared_fixed_texture};
pub(super) use depth_storage::{billboard_inputs, billboard_stride};
#[path = "depth_target.rs"]
mod depth_target;
#[path = "depth_techniques.rs"]
mod depth_techniques;
#[path = "depth_transform.rs"]
pub(crate) mod depth_transform;
#[path = "depth_transforms.rs"]
mod depth_transforms;

fn offsets(flags: u32) -> impl Iterator<Item = usize> {
    [(2, 360), (4, 320), (1, 400)]
        .into_iter()
        .filter_map(move |(bit, offset)| (flags & bit != 0).then_some(offset))
}

// 0031DC30, 06345A20 and 00322D80 read these job-thread inputs.
// They are evidence only, not a choice between the two candidate paths.
fn model_tls(mem: &dyn TitleMemory) -> Result<Option<String>> {
    let Some(tls) = super::title_mem::guest_tls() else {
        return Ok(None);
    };
    ensure!(tls >= 4824, "invalid job TLS base");
    let fast = mem.u8_at(tls - 4286)?;
    let pass = mem.u64_at(tls - 232)?;
    let model_override = mem.u32_at(tls - 4820)?;
    let selector = mem.u32_at(tls - 4816)?;
    let geometry = mem.u32_at(tls - 4824)?;
    let callbacks = [
        mem.u64_at(tls - 4808)?,
        mem.u64_at(tls - 2760)?,
        mem.u64_at(tls - 2640)?,
        mem.u64_at(tls - 2744)?,
    ];
    let alternate = mem.u8_at(tls - 3399)?;
    let alternate_word = mem.u32_at(tls - 3444)?;
    Ok(Some(format!(
        "tls[-4286]={fast} [-232]={pass:#x} [-4820]={model_override:#x} [-4816]={selector} [-4824]={geometry:#x} callbacks[-4808,-2760,-2640,-2744]={callbacks:x?} [-3399]={alternate} [-3444]={alternate_word:#x}"
    )))
}

#[derive(Default)]
struct Spans {
    count: usize,
    first: Option<depth_models::Span>,
}

impl Spans {
    fn append(&mut self, spans: Vec<depth_models::Span>) {
        self.count += spans.len();
        if self.first.is_none() {
            self.first = spans.into_iter().next();
        }
    }
}

#[derive(Default)]
struct Models {
    tls: String,
    first_masks: Option<(u32, u32)>,
    lod: Spans,
    pass: Spans,
    materials: depth_materials::Summary,
    errors: usize,
    first_error: Option<String>,
}

impl Models {
    fn error(&mut self, error: anyhow::Error) {
        self.errors += 1;
        self.first_error.get_or_insert_with(|| format!("{error:#}"));
    }

    fn new(mem: &dyn TitleMemory) -> Self {
        let mut models = Self::default();
        match model_tls(mem) {
            Ok(Some(values)) => models.tls = values,
            Ok(None) => models.tls = "tls unavailable".into(),
            Err(error) => models.error(error),
        }
        models
    }

    fn capture(&mut self, mem: &dyn TitleMemory, inv: &ProxyInvocation<'_>, techniques: &mut depth_techniques::List) {
        let lane = u32::from(inv.params.flags & 31).trailing_zeros();
        if lane >= 4 {
            return;
        }
        let drawable = match mem.u64_at(inv.proxy as usize + 8) {
            Ok(0) => return,
            Ok(value) => value as usize,
            Err(error) => return self.error(error),
        };
        match depth_models::capture(mem, drawable, lane, inv.params.view_kind) {
            Ok(models) => {
                self.first_masks
                    .get_or_insert((models.exact_mask, models.fallback_mask));
                if inv.stage == ListStage::Execute {
                    self.materials.capture_with(
                        mem, inv.proxy as usize, drawable, inv.params.view_kind, &models.lod,
                        techniques.setup_profile(), |item| techniques.capture(mem, item),
                    );
                }
                self.lod.append(models.lod);
                self.pass.append(models.pass);
            }
            Err(error) => self.error(error),
        }
    }
}

const MODEL_FAMILIES: [u32; 3] = [0x0A1B_86D8, 0x0A1B_8D58, 0x0A1B_81E8];

struct Draws {
    raster: depth_raster::State,
    techniques: depth_techniques::List,
    transforms: depth_transform::Summary,
    models: [Option<Models>; 3],
}

impl Draws {
    fn capture(&mut self, mem: &dyn TitleMemory, inv: &ProxyInvocation<'_>) -> Result<()> {
        self.transforms.capture(mem, inv)?;
        if let Some(i) = MODEL_FAMILIES
            .iter()
            .position(|&va| mem.global(va) == inv.vptr as usize)
        {
            self.models[i]
                .get_or_insert_with(|| Models::new(mem))
                .capture(mem, inv, &mut self.techniques);
        }
        Ok(())
    }

    fn describe(&self, line: &mut String) {
        use std::fmt::Write;
        self.raster.describe(line);
        self.transforms.describe(line);
        self.techniques.describe(line);
        for (va, models) in MODEL_FAMILIES.into_iter().zip(&self.models) {
            let Some(m) = models else { continue };
            let _ = write!(
                line,
                " model_candidates={va:08x} assuming selector=3/all-models {} first_exact/fallback={:x?} lod_count={} first_lod={:?} pass_count={} first_pass={:?} errors={} first_error={:?}",
                m.tls,
                m.first_masks,
                m.lod.count,
                m.lod.first,
                m.pass.count,
                m.pass.first,
                m.errors,
                m.first_error
            );
            m.materials.describe(line);
        }
    }
}

struct First {
    proxy: u64,
    vptr: u64,
    class: u8,
    params: DrawParams,
}

struct Selection<'a> {
    mem: &'a dyn TitleMemory,
    class: u8,
    first: Option<First>,
    draws: Draws,
}

impl NativeListSink for Selection<'_> {
    fn begin_stage(&mut self, _: &WorldListCall, _: StageContext) -> Result<()> {
        Ok(())
    }
    fn end_stage(&mut self, _: ListStage, _: StageExit) -> Result<()> {
        Ok(())
    }
    fn stage_barrier(&mut self, _: &WorldListCall) -> Result<()> {
        Ok(())
    }
    fn abort_list(&mut self, _: &WorldListCall) -> Result<()> {
        Ok(())
    }
    fn batch_transition(&mut self, change: BatchTransition) -> Result<()> {
        self.draws.raster.transition(self.mem, change);
        Ok(())
    }

    fn predicate(&mut self, q: &PredicateQuery<'_>) -> Result<bool> {
        // 06456BA0
        self.class = self.mem.u8_at(q.proxy as usize + 0x138)?;
        Ok(!matches!(self.class, 6 | 27))
    }

    fn proxy(&mut self, inv: &ProxyInvocation<'_>) -> Result<ProxyOutcome> {
        if self.first.is_none() {
            self.first = Some(First {
                proxy: inv.proxy,
                vptr: inv.vptr,
                class: self.class,
                params: inv.params,
            });
        }
        let start = self.draws.techniques.packets().len();
        self.draws.capture(self.mem, inv)?;
        for packet in &mut self.draws.techniques.packets()[start..] {
            self.draws.raster.apply(packet);
        }
        Ok(ProxyOutcome::CpuOnly)
    }
}

fn select(
    mem: &dyn TitleMemory,
    header: usize,
    techniques: depth_techniques::List,
    incoming: Option<super::world_scissor::ScissorRect>,
) -> Result<(ListReceipt, Option<First>, Draws)> {
    let root = mem.global_ptr(0x0E6B_70A0)?;
    ensure!(root != 0, "missing job 65 queue root");
    let queue = mem.u64_at(root + 0x520)? as usize;
    ensure!(queue != 0, "missing job 65 queue");
    let call = WorldListCall {
        job: 65,
        // run_title_world_list loads the header and entries afresh at each stage.
        list: ListSnapshot {
            header,
            ..Default::default()
        },
        kind: 0,
        view: 1,
        queue_view: mem.u32_at(queue + 0x8c)?,
        input: 1,
        slice: -1,
        extra: 0,
        masks: ListMasks::default(),
        lod_gate: false,
        selection: ListSelection::from_selector(3),
        has_predicate: true,
        has_batch_transitions: true,
        record: RunRecord::default(),
    };
    let mut sink = Selection {
        mem,
        class: 0,
        first: None,
        draws: Draws {
            techniques,
            raster: depth_raster::State::new(mem, incoming),
            transforms: Default::default(),
            models: Default::default(),
        },
    };
    let receipt = run_title_world_list(&call, mem, &mut sink)?;
    Ok((receipt, sink.first, sink.draws))
}

pub(crate) fn observe(
    mem: &mut dyn TitleMemory,
    image: usize,
    phase: usize,
    flags: u32,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Option<sv_frame::FrameGeneration> {
    // Hold the real attachment lease through all list and pass preparation.
    let target = depth_target::acquire(mem);
    observe_once("job65 depth target", phase as u64, || match &target {
        Ok(target) => format!("phase={phase:#x} {}", target.describe()),
        Err(error) => format!("phase={phase:#x} unavailable {error:#}"),
    });
    let mut traversed = false;
    let mut packets = Vec::new();
    let camera_owner = std::cell::Cell::new(None);
    let mut projection = None;
    let mut viewport = Err(anyhow::anyhow!("no active depth camera"));
    let camera_frame = std::cell::Cell::new(None);
    let mut transforms = depth_transforms::Batch::default();
    let mut extras = None;
    if let Err(error) = depth_camera::with_camera(
        mem,
        phase,
        flags,
        |mem, camera| {
            viewport = depth_batch::viewport(mem, camera);
            projection = crate::native_mainview::job::publish_depth_camera(ctx, phase, camera)?;
            camera_owner.set(Some(camera));
            camera_frame.set(projection.as_ref().map(|p| p.frame));
            Ok(())
        },
        |mem| {
            traversed = observe_lists(mem, image, phase, flags, &mut packets, camera_frame.get());
            transforms = depth_transforms::Batch::capture(mem, camera_owner.get(), &packets);
            if camera_owner.get().is_some() && packets.iter().any(|p| p.requires_upload()) {
                extras = Some(depth_extras::Capture::new(mem));
            }
            Ok(())
        },
    ) {
        traversed = false;
        projection = None;
        extras = None;
        transforms = depth_transforms::Batch::default();
        observe_once("job65 depth camera error", 0, || {
            format!("phase={phase:#x} flags={flags:#x} {error:#}")
        });
    }

    // Camera restoration releases the mutable job-context borrow. Upload once
    // in traversal order, after the material bytes have been captured by value.
    let packet_count = packets.len();
    if packet_count != 0 {
        let planned = packets.iter().filter(|packet| packet.requires_upload()).count();
        let mut banks = depth_storage::Banks::resolve(mem, &mut packets);
        match depth_techniques::upload(packets, |bytes| {
            crate::native_mainview::job::upload_depth_records(ctx, bytes)
        }) {
            Ok(mut packets) => {
                let transform_summary = transforms.upload(&mut packets, |bytes| {
                    crate::native_mainview::job::upload_depth_transforms(ctx, bytes)
                });
                observe_once("job65 depth transforms", phase as u64, || {
                    format!("phase={phase:#x} {}", transform_summary.describe())
                });
                let programs = depth_programs::prepare(&mut packets);
                let links = depth_bindings::prepare(mem, &mut packets);
                let rows = depth_extras::upload(ctx, projection.as_ref().map(|p| p.frame), extras, &packets);
                banks.upload(ctx, projection.as_ref().map(|p| p.frame), &packets);
                let storage = depth_storage::prepare(mem, projection.as_ref(), &mut packets, &rows, banks);
                let pipelines = depth_pipeline::prepare(target.as_ref().ok(), &mut packets);
                let commands = depth_batch::prepare(
                    image,
                    target.as_ref().ok(),
                    projection.as_ref().map(|p| p.frame),
                    &viewport,
                    &packets,
                );
                observe_once("job65 depth commands", phase as u64, || {
                    let summary = match &commands {
                        Ok((batch, _)) => batch.describe(),
                        Err(error) => format!(
                            "sets=0 planned_draws=0 groups=0 missing={packet_count} error={}",
                            format!("{error:#}").chars().take(640).collect::<String>()
                        ),
                    };
                    format!("phase={phase:#x} raw_viewport={viewport:?} {summary}")
                });
                let outcome = match &commands {
                    Ok((_, Ok(recorded))) => Ok(recorded),
                    Ok((_, Err(error))) | Err(error) => Err(error),
                };
                observe_once("job65 depth recorded", outcome.is_ok() as u64, || {
                    let frame = projection.as_ref().map(|p| p.frame);
                    match outcome {
                        Ok(receipt) => format!(
                            "phase={phase:#x} frame={frame:?} roots={} draws={} groups={} omitted={} recorded on primary, submission pending",
                            receipt.roots, receipt.draws, receipt.groups, receipt.omitted
                        ),
                        Err(error) => format!("phase={phase:#x} frame={frame:?} recording incomplete {error:#}"),
                    }
                });
                observe_once("job65 depth pipelines", phase as u64, || {
                    format!("phase={phase:#x} {}", pipelines.describe())
                });
                observe_once("job65 depth storage", phase as u64, || {
                    format!("phase={phase:#x} {}", storage.describe())
                });
                observe_once("job65 depth mesh slots", phase as u64, || {
                    format!("phase={phase:#x} {}", links.describe())
                });
                observe_once("job65 depth mesh programs", phase as u64, || {
                    format!("phase={phase:#x} {}", programs.describe())
                });
                observe_once("job65 depth record bindings", phase as u64, || {
                    let uploaded = packets.iter().filter(|packet| packet.binding.is_some()).count();
                    let Some((packet, first)) = packets.iter().find_map(|packet| {
                        packet.binding.as_ref().map(|binding| (packet, binding))
                    }) else {
                        return format!("phase={phase:#x} planned={planned} uploaded=0 packets={packet_count}");
                    };
                    let (binding, info, (word, value)) = first.mesh_inputs();
                    format!(
                        "phase={phase:#x} planned={planned} uploaded={uploaded} first(material={:#x} relative={} effect={:#x} pass_ordinal={} handle={:#x} generation={} mesh_binding={binding} buffer={:?} offset={} range={} user[{word}]={value} source_geometry={:#x} source_index={} output_index={}) packets={packet_count}",
                        packet.item.material, packet.relative, packet.plan.effect,
                        packet.plan.pass_ordinal, packet.plan.pass, first.slice().generation,
                        info.buffer, info.offset, info.range, packet.item.source_geometry,
                        packet.item.source_index, packet.item.output_index,
                    )
                });
                if let Ok((batch, Ok(recorded))) = &commands {
                    if complete(traversed, packet_count, batch.plans.len(), recorded.omitted) {
                        return projection.as_ref().map(|p| p.frame);
                    }
                }
            }
            Err(error) => observe_once("job65 depth record upload error", phase as u64, || {
                format!("phase={phase:#x} planned={planned} usable_bindings=0 packets={packet_count} {error:#}")
            }),
        }
    }
    None
}

fn complete(traversed: bool, packets: usize, plans: usize, omitted: usize) -> bool {
    traversed && packets != 0 && packets == plans && omitted == 0
}

fn observe_lists(
    mem: &dyn TitleMemory,
    image: usize,
    phase: usize,
    flags: u32,
    packets: &mut Vec<depth_techniques::Packet>,
    frame: Option<sv_frame::FrameGeneration>,
) -> bool {
    let mut traversed = true;
    let mut scissor = depth_raster::inherited(mem, frame);
    for offset in offsets(flags) {
        let key = offset as u64;
        // 02E33470 reloads the current profile independently for each list.
        let techniques = depth_techniques::List::new(image, mem.u8_at(phase + 0x5e10));
        let result = list_address(mem, phase, offset)
            .and_then(|header| header.map(|h| select(mem, h, techniques, scissor)).transpose());
        match result {
            Ok(None) => traversed = false,
            Err(error) => {
                traversed = false;
                scissor = None;
                observe_once("job65 depth list error", key, || {
                    format!("phase={phase:#x} offset={offset} {error:#}")
                });
            }
            Ok(Some((receipt, first, mut draws))) => {
                scissor = draws.raster.scissor;
                let prep = receipt
                    .stage(ListStage::Prepare)
                    .copied()
                    .unwrap_or_default();
                let exec = receipt
                    .stage(ListStage::Execute)
                    .copied()
                    .unwrap_or_default();
                let state = if first.is_some() {
                    2
                } else if prep.visited != 0 || exec.visited != 0 {
                    1
                } else {
                    0
                };
                observe_once("job65 depth list", key * 3 + state, || {
                    let mut line = format!(
                        "phase={phase:#x} flags={flags:#x} offset={offset} loaded={}/{} selected_prepare={} selected_execute={} scissor_changes={}/{} closing={}/{}",
                        prep.visited,
                        exec.visited,
                        prep.selected,
                        exec.selected,
                        prep.transitions,
                        exec.transitions,
                        prep.closing_transitions,
                        exec.closing_transitions
                    );
                    if let Some(first) = first {
                        use std::fmt::Write;
                        let base = mem.global(0);
                        let vptr = first.vptr as usize;
                        let _ = write!(line, " proxy={:#x} vptr={vptr:#x}", first.proxy);
                        if let Some((_, end)) = sv_core::startup_core_win32::title_image() {
                            if (base..end).contains(&vptr) {
                                let _ = write!(line, " vptr_elf={:#x}", vptr - base);
                            }
                        }
                        let _ = write!(
                            line,
                            " proxy+138h={} params={:?}",
                            first.class, first.params
                        );
                    }
                    draws.describe(&mut line);
                    line
                });
                draws.techniques.append_packets(packets);
            }
        }
    }
    traversed
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[test]
    fn depth_receipt_requires_complete_lists_and_nonempty_matching_plans() {
        assert!(complete(true, 960, 960, 0));
        assert!(!complete(false, 960, 960, 0));
        assert!(!complete(true, 960, 957, 3));
        assert!(!complete(true, 960, 960, 1));
        assert!(!complete(true, 960, 959, 0));
        assert!(!complete(true, 0, 0, 0));
    }

    #[test]
    fn depth_order() {
        assert_eq!(offsets(0x1f).collect::<Vec<_>>(), [360, 320, 400]);
        assert_eq!(offsets(0x1d).collect::<Vec<_>>(), [320, 400]);
        assert_eq!(offsets(0x18).next(), None);
    }

    #[test]
    fn predicate_and_split_selection() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0E6B_70A0), 0x10000)?;
        m.put_u64(0x10520, 0x20000)?;
        m.put_u32(0x2008c, 91)?;
        let header = 0x30000;
        m.put_u32(header + HEADER_CAPACITY, 5)?;
        m.put_u32(header + HEADER_COUNT, 5)?;
        m.put_u64(header + HEADER_ENTRIES, 0x40000)?;
        for (i, (class, pass, mask)) in [(6, 8u16, 4), (27, 8, 4), (3, 8, 0), (7, 0, 4), (8, 8, 4)]
            .into_iter()
            .enumerate()
        {
            let at = 0x40000 + i * ENTRY_SIZE;
            let proxy = 0x50000 + i * 0x200;
            m.put_u64(at + 8, proxy as u64)?;
            m.write(at + 18, &pass.to_le_bytes())?;
            m.put_u32(at + 20, mask)?;
            m.put_u32(at + 28, 2)?;
            m.put_u64(proxy, m.g(0x1234) as u64)?;
            m.put_u8(proxy + 0x138, class)?;
        }
        let (receipt, first, unknown) = select(&m, header, depth_techniques::List::new(0, Ok(0)), None)?;
        let prepare = receipt.stage(ListStage::Prepare).unwrap();
        let execute = receipt.stage(ListStage::Execute).unwrap();
        assert_eq!((prepare.selected, execute.selected), (1, 2));
        for stage in [prepare, execute] {
            assert_eq!(stage.filtered_predicate, 2);
            assert_eq!(stage.cpu_only, stage.selected);
            assert_eq!(stage.recorded_proxy_invocations, 0);
            assert_eq!(stage.closing_transitions, 1);
        }
        let mut text = String::new();
        unknown.describe(&mut text);
        assert!(text.contains("distinct_unknown=1"));
        assert!(text.contains("prepare/execute=1/2"));
        let first = first.unwrap();
        assert_eq!(first.class, 8);
        let p = first.params;
        assert_eq!(
            (p.job, p.kind, p.view, p.queue_view, p.input, p.slice, p.lod),
            (65, 0, 1, 91, 1, -1, 255)
        );
        let proxy = 0x50800;
        m.put_u64(proxy, m.g(0x0A1B_86D8) as u64)?;
        m.put_u64(proxy + 0x123, 0xdead_beef)?;
        m.put_u8(proxy + 0x12b, 0xf7)?;
        m.put_f32(proxy + 0x40 + 48, 5.25)?;
        m.put_f32(proxy + 0x80 + 48, -0.25)?;
        let (_, _, mixed) = select(&m, header, depth_techniques::List::new(0, Ok(0)), None)?;
        text.clear();
        mixed.describe(&mut text);
        assert!(text.contains("family=0a1b86d8 prepare/execute=1/1"));
        assert!(text.contains("flags=0xdeadbeef"));
        assert!(text.contains("selector=7"));
        assert!(text.contains("translations=[5.25, 0.0, 0.0, 0.0]/[-0.25,"));
        assert!(text.contains("distinct_unknown=1"));
        Ok(())
    }
}
