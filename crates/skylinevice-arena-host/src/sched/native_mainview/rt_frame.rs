//! Range 41 RT scene resources. A row 180 recipe identifies the label only.
//! The recording owner supplies the same-generation scene and its GPU leases.
use super::{rt_pairs, services};
use crate::native_geometry::title_mem::{PE_BIAS, TitleMemory};
use crate::startup_row180_bvh_markers::scene_marker;
use anyhow::{Context, Result, bail, ensure};
use sv_frame::frame_graph::JobCtx;

pub(super) struct Checked(usize, pub(super) usize);

impl Checked {
    // Called only during the synchronous range 41 producer, while the
    // selected object and the executing title worker TLS are still live.
    pub(super) fn placement_fade(&self, object: usize) -> [f32; 4] {
        let lanes: core::arch::x86_64::__m128;
        // SAFETY: 063FECDB passes the selected proxy in RDI. 0634D940 is
        // a CPU-only leaf family, with guest TLS loads patched by the base.
        // Its return uses all four lanes of XMM0 (0634DB6B..78).
        unsafe {
            core::arch::asm!(
                "call {helper}",
                helper = in(reg) self.global(0x0634_d940),
                in("rdi") object,
                lateout("xmm0") lanes,
                clobber_abi("sysv64"),
            );
            core::mem::transmute(lanes)
        }
    }
}
impl TitleMemory for Checked {
    fn global(&self, va: u32) -> usize {
        self.0 + PE_BIAS + va as usize
    }
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        sv_core::startup_title_memory::read_title_memory(address as *const u8, out)
    }
    fn write(&mut self, _: usize, _: &[u8]) -> Result<()> {
        bail!("read-only scene inputs")
    }
}

#[derive(Debug, PartialEq)]
struct Scene {
    lists: [u32; 2],
    nested: u32,
    entities: u32,
    layers: u32,
}
impl Scene {
    fn selected(&self) -> bool {
        self.lists != [0, 0] || self.nested != 0
    }

    fn components_without_draws(&self, completed: usize) -> bool {
        completed != 0
            && completed == self.lists[0] as usize + self.lists[1] as usize
            && self.nested == 0
            && self.entities == 0
    }
}

// 03232D1F short-circuits the nested producer read when either list is active.
fn scenes(mem: &dyn TitleMemory) -> Result<Vec<Scene>> {
    let count = mem.u32_at(mem.global(0x0BDB_4714))?;
    (0..count)
        .map(|i| {
            let p = mem.global(0x0BDB_4720) + (i as usize) * 0x460;
            let lists = [mem.u32_at(p + 0x9c)?, mem.u32_at(p + 0xac)?];
            let mut nested = 0;
            if lists == [0, 0] {
                let other = mem.u64_at(p + 0xd8)? as usize;
                if other != 0 {
                    nested = mem.u32_at(other.checked_add(0x114).context("RT nested list")?)?;
                }
            }
            Ok(Scene {
                lists,
                nested,
                entities: mem.u32_at(p + 0xbc)?,
                layers: mem.u32_at(p + 0x10c)?,
            })
        })
        .collect()
}

struct SceneInputs {
    index: usize,
    raster: super::rt_raster::Batch,
    models: super::rt_raster::Models,
    primary: Option<super::rt_raster::Primary>,
    layers: Option<super::rt_layers::Layers>,
    level_batches: Vec<(super::rt_queue::Item, u8, Vec<super::rt_level::Candidate>)>,
    unresolved: std::collections::BTreeMap<u8, usize>,
    errors: Vec<String>,
}

pub(crate) struct Staged {
    scenes: Vec<SceneInputs>,
}

#[derive(Debug, PartialEq, Eq)]
enum PrimaryWork {
    Empty,
    Build,
    Unresolved,
}

impl SceneInputs {
    fn work(&self) -> PrimaryWork {
        // Rejected models (unresolved transform/pose) and per-instance raster input errors are
        // omitted instances: the TLAS carries every instance with native geometry and each
        // omission is logged by name (AGENTS: independent world items continue; live3e failed
        // MV-07 after 97 world frames on 2 rejected of 458). Unresolved selection work still
        // blocks the scene.
        // Queue items of kinds without a native RT selector (live3m: kinds 9, 12, 19) are omitted
        // instances like rejected models, logged by kind and count; their mapping is queued (AO).
        if !self.unresolved.is_empty() {
            sv_core::startup_guard_log::observe_once("RT unhandled queue kinds omitted", self.unresolved.keys().fold(0u64, |k, &v| k.rotate_left(7) ^ v as u64), || {
                format!("scene {}: RT queue item kinds without a native selector omitted from the TLAS: {:?}", self.index, self.unresolved)
            });
        }
        if !self.errors.is_empty() || !self.models.rejected.is_empty() {
            sv_core::startup_guard_log::observe_once("RT primary instances omitted", self.index as u64, || {
                format!(
                    "scene {}: {} rejected models (first {:?}) and raster input errors {:?} omitted from the TLAS",
                    self.index,
                    self.models.rejected.len(),
                    self.models.rejected.first(),
                    self.errors.first()
                )
            });
        }
        match &self.primary {
            None => PrimaryWork::Unresolved,
            Some(p) if p.is_empty() => PrimaryWork::Empty,
            Some(_) => PrimaryWork::Build,
        }
    }
}

// 064137D0 walks BDB4720 + index * 460h in title order. Empty queues still
// contribute dependency pairs to range 41 but have no TLAS to publish.
fn emitting_primaries(work: impl IntoIterator<Item = (usize, PrimaryWork)>) -> Result<Vec<usize>> {
    let mut seen = std::collections::BTreeSet::new();
    let mut selected = Vec::new();
    for (index, scene) in work {
        ensure!(seen.insert(index), "duplicate RT scene {index}");
        match scene {
            PrimaryWork::Empty => {}
            PrimaryWork::Build => selected.push(index),
            PrimaryWork::Unresolved => bail!("unresolved RT primary for scene {index}"),
        }
    }
    ensure!(!selected.is_empty(), "no emitting RT primary");
    Ok(selected)
}

fn validate_recorded(expected: &[usize], recorded: &[usize], deferred: usize) -> Result<()> {
    ensure!(
        deferred == 0 && !expected.is_empty() && recorded == expected,
        "RT primaries expected={expected:?} recorded={recorded:?} deferred={deferred}"
    );
    Ok(())
}

impl Staged {
    fn summary(&self) -> String {
        self.scenes.iter().map(|s| {
            let counts = s.models.counts();
            let mut methods = std::collections::BTreeMap::new();
            for (_, level, children) in &s.level_batches {
                for child in children {
                    *methods.entry((*level, child.method, child.selected)).or_insert(0usize) += 1;
                }
            }
            let available = s.layers.as_ref().map(super::rt_layers::Layers::available);
            format!("scene {} primary={:?} remaining={available:?} culled={} reversed_rows={} level_bindings={} builds/bindings/triangles/rejected={counts:?} first={:?} level_batches={} level_methods={methods:x?} unhandled={:?} errors={:?}",
                s.index, s.work(), s.models.culled, s.models.reversed_rows, s.models.level_bindings(&s.raster), s.models.rejected.first(), s.level_batches.len(), s.unresolved, s.errors.first())
        }).collect::<Vec<_>>().join(", ")
    }

    fn record_models(&self, mem: &dyn TitleMemory) -> Result<(u32, usize, usize)> {
        let mut totals = (0u32, 0usize, 0usize);
        let indices = emitting_primaries(self.scenes.iter().map(|s| (s.index, s.work())))?;
        let mut completed = Vec::with_capacity(indices.len());
        use sv_rt::startup_rt_scene::{GeometryKey, SceneKey};
        let generation = crate::startup_output::active_frame_generation()?;
        for s in &self.scenes {
            let geometries = s.models.geometry();
            if geometries.is_empty() {
                continue;
            }
            let key = SceneKey {
                owner: GeometryKey {
                    object: (mem.global(0x0BDB_4720) + s.index * 0x460) as u64,
                    generation: generation.generation(),
                },
                frame: u64::from(generation.epoch()),
            };
            let recorded =
                crate::startup_output::record_job_rt_models(s.index, generation, key, &geometries)
                    .with_context(|| format!("scene {} Vulkan model builds", s.index))?;
            super::job::log_once(format!("rt-models-{}", s.index), || {
                format!(
                    "RT scene {} Vulkan BLAS recorded {:?} deferred={} frame={generation:?} inputs={}",
                    s.index,
                    recorded.stats(),
                    recorded.deferred().geometries.len(),
                    s.raster.describe()
                )
            });
            let deferred = recorded.deferred().geometries.len();
            totals.0 = totals.0.checked_add(recorded.stats().blas_built).context("RT BLAS count overflow")?;
            totals.1 = totals.1.checked_add(deferred).context("RT deferred count overflow")?;
            if indices.contains(&s.index) && deferred == 0 {
                let count = s
                    .primary
                    .as_ref()
                    .context("missing RT primary")?
                    .record(s.index, generation, recorded)
                    .with_context(|| format!("scene {} Vulkan primary TLAS", s.index))?;
                totals.2 = totals.2.checked_add(count).context("RT instance count overflow")?;
                completed.push(s.index);
                super::job::log_once(format!("rt-primary-scene-{}", s.index), || {
                    format!("064137D0 RT scene {} Vulkan primary TLAS recorded instances={count} frame={generation:?}", s.index)
                });
            }
        }
        validate_recorded(&indices, &completed, totals.1)?;
        crate::startup_output::publish_job_rt_builds(generation, &indices)?;
        Ok(totals)
    }
}

pub(crate) fn stage(image: usize, tls: usize, flags: u32) {
    if flags == 0 {
        return;
    }
    if let Err(e) = stage_selected(image, tls, flags) {
        super::job::log_once("rt-input-stage", || format!("RT input stage failed: {e:#}"));
    }
}

fn stage_selected(image: usize, tls: usize, flags: u32) -> Result<()> {
    crate::startup_output::job_rt_capabilities()?;
    let key = crate::startup_output::active_frame_generation()?;
    let mut staged = Staged { scenes: Vec::new() };
    let mem = Checked(image, tls);
    let list = scenes(&mem);
    let pairs = rt_pairs::acquire(&mem, tls, image).map(|p| (p.counts, p.pairs.len()));
    let epoch = mem.u32_at(mem.global(0x0E7B_B964));
    let selected = list.as_ref().map(|s| {
        s.iter()
            .enumerate()
            .filter(|(_, v)| flags != 0 && v.selected())
            .map(|(i, scene)| {
                let record = mem.global(0x0BDB_4720) + 0x460 * i;
                super::rt_queue::selected(&mem, record).map(|items| {
                    let mut raster = super::rt_raster::Batch::default();
                    let mut kinds = std::collections::BTreeMap::new();
                    let mut level_batches = Vec::new();
                    let mut unresolved = std::collections::BTreeMap::new();
                    let mut models = 0usize;
                    let mut empty_components = 0usize;
                    let mut sets = 0usize;
                    let mut errors = Vec::new();
                    let mut layers = super::rt_layers::Layers::read(&mem, record)
                        .map_err(|e| errors.push(format!("layers: {e:#}")))
                        .ok();
                    for item in &items {
                        *kinds.entry(item.kind).or_insert(0usize) += 1;
                        if matches!(item.kind, 6 | 27) {
                            match super::rt_placements::eligible(&mem, item.object) {
                                Ok(false) => continue,
                                Ok(true) => {}
                                Err(e) => {
                                    errors
                                        .push(format!("{} placement source: {e:#}", item.ordinal));
                                    continue;
                                }
                            }
                        }
                        match super::rt_drawable::level_batch(&mem, record, item) {
                            Ok(Some(level)) => {
                                match super::rt_level::candidates(&mem, item.object) {
                                    Ok(children) => {
                                        if level == 3 {
                                            super::rt_level::visit_registered(
                                                &mem,
                                                item.flags,
                                                &children,
                                                |child, set| {
                                                    sets += usize::from(set.count);
                                                    raster.collect_source(
                                                        &mem,
                                                        image,
                                                        record,
                                                        item,
                                                        &set,
                                                        Some(child),
                                                    )
                                                },
                                                |err| {
                                                    errors.push(format!(
                                                        "{} level {level}: {err:#}",
                                                        item.ordinal
                                                    ))
                                                },
                                            );
                                        }
                                        level_batches.push((*item, level, children));
                                    }
                                    Err(e) => errors.push(format!(
                                        "{} level {level} children: {e:#}",
                                        item.ordinal
                                    )),
                                }
                                continue;
                            }
                            Err(e) => {
                                errors.push(format!("{} level: {e:#}", item.ordinal));
                                continue;
                            }
                            Ok(None) => (),
                        }
                        if matches!(item.kind, 1 | 6 | 7 | 14 | 15 | 20 | 26 | 27) {
                            match super::rt_drawable::select(&mem, record, item) {
                                Ok(Some(set)) => {
                                    models += 1;
                                    sets += usize::from(set.count);
                                    if let Err(e) = raster.collect(&mem, image, record, item, &set)
                                    {
                                        errors.push(format!("{}: {e:#}", item.ordinal));
                                    }
                                }
                                Ok(None) => (),
                                Err(error) => errors.push(format!("{}: {error:#}", item.ordinal)),
                            }
                        } else if matches!(item.kind, 0 | 21) {
                            let result = (|| -> Result<()> {
                                let Some(model) =
                                    super::rt_queue::model_selection(&mem, record, item)?
                                else {
                                    return Ok(());
                                };
                                models += 1;
                                let mut selected_draw = false;
                                for part in
                                    super::rt_parts::candidates(&mem, model.owner, model.lod)?
                                {
                                    if let Some(set) =
                                        super::rt_parts::draw_set(&mem, &part, model.lod)?
                                    {
                                        selected_draw |= set.count != 0;
                                        sets += usize::from(set.count);
                                        raster.collect(&mem, image, record, item, &set)?;
                                    }
                                }
                                if !selected_draw {
                                    empty_components += 1;
                                }
                                Ok(())
                            })();
                            if let Err(e) = result {
                                errors.push(format!("{}: {e:#}", item.ordinal));
                            }
                        } else {
                            *unresolved.entry(item.kind).or_insert(0usize) += 1;
                        }
                    }
                    let prepared = raster.prepare_models();
                    let complete_groups = scene.components_without_draws(items.len())
                        && items.iter().all(|item| matches!(item.kind, 6 | 27))
                        && level_batches.is_empty()
                        && unresolved.is_empty()
                        && errors.is_empty();
                    let components_without_draws = scene.components_without_draws(empty_components)
                        && sets == 0
                        && level_batches.is_empty()
                        && unresolved.is_empty()
                        && errors.is_empty();
                    let primary = layers.as_mut().and_then(|layers| {
                        prepared
                            .select_primary(&mem, record, &raster, layers, components_without_draws, complete_groups.then_some(items.len()))
                            .map_err(|e| errors.push(format!("primary: {e:#}")))
                            .ok()
                    });
                    let info = (
                        i,
                        items.len(),
                        kinds,
                        (models, sets, errors.len(), errors.first().cloned()),
                        raster.describe(),
                        items.first().copied(),
                    );
                    staged.scenes.push(SceneInputs {
                        index: i,
                        raster,
                        models: prepared,
                        primary,
                        layers,
                        level_batches,
                        unresolved,
                        errors,
                    });
                    info
                })
            })
            .collect::<Vec<_>>()
    });
    super::job::log_once(format!("rt-41-{}", flags != 0), || {
        format!(
            "RT range 41 update={} epoch={epoch:?} selected={selected:?} scenes={list:?} resources={pairs:?} key={key:?} {}",
            flags != 0,
            staged.summary()
        )
    });
    for result in selected.map_err(|e| anyhow::anyhow!("{e:#}"))? {
        result?;
    }
    crate::startup_output::stage_job_rt_inputs(key, staged)
}

pub(crate) fn consume(ctx: &mut JobCtx<'_>) -> Result<()> {
    let command = *ctx.segment().context("RT scene segment")?;
    consume_on(command, |lane, key, range| {
        ctx.declare()?.declare_title(lane, key, range, 0x83)
    })
}

fn consume_on(
    command: ash::vk::CommandBuffer,
    mut declare: impl FnMut(u32, u64, u64) -> Result<()>,
) -> Result<()> {
    let env = services::job_env()?;
    let mem = Checked(env.image, env.tls);
    let marker = scene_marker(env.image);
    let inputs = rt_pairs::acquire(&mem, env.tls, env.image);
    let mut scene = crate::startup_output::acquire_job_rt_build();
    if marker.is_err() || inputs.is_err() || scene.is_err() {
        let staged = crate::startup_output::take_job_rt_inputs();
        if marker.is_ok() && inputs.is_ok() && scene.is_err() {
            if let Ok(ref batch) = staged {
                services::with_job_recording(&mut |rec| {
                    ensure!(
                        rec.key.is_some() && rec.command == command,
                        "RT model recording changed"
                    );
                    Ok(())
                })?;
                let (recorded, pending, instances) = batch.record_models(&mem)
                    .with_context(|| format!("064137D0 scene assembly incomplete: {}", batch.summary()))?;
                ensure!(
                    instances != 0 && pending == 0,
                    "064137D0 scene assembly incomplete: BLAS recorded={recorded} deferred={pending}: {}",
                    batch.summary()
                );
                scene = crate::startup_output::acquire_job_rt_build();
                super::job::log_once("rt-primary-recorded", || {
                    format!(
                        "064137D0 Vulkan primary TLAS recorded instances={instances} BLAS={recorded} deferred={pending} {}",
                        batch.summary()
                    )
                });
            }
        }
        if marker.is_err() || inputs.is_err() || scene.is_err() {
            let staged = staged.map(|s| s.summary());
            bail!(
                "064137D0 range 41 publication: marker={:?} pairs={:?} scene={:?} records={:?} staged={staged:?}",
                marker.as_ref().map(|m| m.name_hash),
                inputs.as_ref().map(|s| (&s.counts, s.pairs.len())),
                scene.as_ref().map(|s| s.instance_count),
                scenes(&mem)
            );
        }
    }
    let marker = marker?;
    let scene = scene?;
    let inputs = inputs?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key.is_some() && rec.command == command,
            "RT scene recording changed"
        );
        (rec.retain)(marker.clone())?;
        (rec.retain)(scene.resources.clone())?;
        Ok(())
    })?;
    // 06413832 orders both registered sides on graphics after the scene wait.
    for side in inputs.pairs.iter().flatten() {
        if side.resource.is_some() {
            declare(0, side.input.key as u64, side.input.range)?;
        }
    }
    // 064139DE..064139F7 uses lane one for scratch and the same order-only kind as the pairs.
    let scratch = mem.global_ptr(0x0BDB_05D8)?;
    if scratch != 0
        && mem
            .u16_at(scratch.checked_add(0x12).context("scratch id")?)?
            .wrapping_sub(1)
            < mem.u16_at(mem.global(0x0E7B_BC50))?
    {
        declare(1, scratch as u64, 0xffff_ffff_ffff)?;
    }
    Ok(())
}

fn access_enabled(mem: &impl TitleMemory) -> Result<bool> {
    Ok(mem.u8_at(mem.global(0x0BDB_7AB2))? == 1)
}

fn mark_access(mem: &mut impl TitleMemory, ctx: usize, lane: u8, key: usize, range: u64)
    -> Result<Option<crate::native_geometry::resource_access_entry::Declaration>>
{
    // 064138F0, 06413961 and 064139F0 precede the bookkeeping gate in 0023F890.
    mem.put_u8(ctx + 0x12124, 1)?;
    crate::native_geometry::resource_access_entry::title_declaration(mem, ctx, lane, key, range, 0x83)
}

unsafe fn guest_access(image: usize) -> Result<()> {
    use crate::native_geometry::transient_publish::RawMemory;
    use sv_prim::startup_resource_access::{Declared, Sink, declare_engine};
    if !access_enabled(&Checked(image, 0))? {
        return Ok(());
    }
    // SAFETY: the patched CALL runs synchronously on the title thread.
    let (tls, ctx) = unsafe {
        crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image)
    };
    ensure!(tls != 0, "MainView RT access missing guest TLS");
    let env = services::JobEnv { image, tls };
    if let Ok(active) = services::job_env() {
        ensure!(active == env, "MainView RT recording belongs to another job");
    }
    services::with_job_env(env, || {
        let mut current = None;
        services::try_job_resource_access_recording(&mut |rec| {
            current = rec.key.map(|key| (key, rec.command));
            Ok(())
        })?;
        let (frame, command) = current.context("MainView RT access outside frame recording")?;
        consume_on(command, |lane, key, range| {
            ensure!(sv_frame::thread_render_state::is_state_block(ctx),
                "MainView RT declaration missing writable render state");
            let Some(d) = mark_access(&mut RawMemory(image), ctx, lane as u8, key as usize, range)? else {
                return Ok(());
            };
            services::with_job_recording(&mut |rec| {
                ensure!(rec.key == Some(frame) && rec.command == command, "MainView RT frame changed");
                // SAFETY: consume_on selected a registered, live title record.
                let result = unsafe {
                    declare_engine(image, Sink::Record(rec), d.lane, d.a2, d.record, d.packed, d.kind)
                }?;
                ensure!(matches!(result, Declared::Recorded { .. }),
                    "MainView RT access {key:#x} lane {lane} unresolved: {result:?}");
                Ok(())
            })
        })
    })
}

/// Stock MainView CALL 0369F89D only. Native range 41 already calls consume directly.
///
/// # Safety
/// The installer supplies the live mapped image on the executing guest thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_mainview_rt_access(image: usize) -> u32 {
    match std::panic::catch_unwind(|| unsafe { guest_access(image) }) {
        Ok(Ok(())) => return 1,
        Ok(Err(err)) => eprintln!("MainView RT access 0369F89D: {err:#}"),
        Err(_) => eprintln!("MainView RT access 0369F89D panicked"),
    }
    2
}

#[cfg(test)]
mod tests {
    use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};

    #[test]
    fn rt_frame_guest_access_requires_exact_scene_flag() {
        let mut mem = FakeMemory::default();
        for flag in [0, 1, 2, 255] {
            mem.put_u8(mem.global(0x0BDB_7AB2), flag).unwrap();
            assert_eq!(super::access_enabled(&mem).unwrap(), flag == 1);
        }
    }

    #[test]
    fn rt_frame_work_precedes_bookkeeping_for_both_lanes() {
        let mut mem = FakeMemory::default();
        let ctx = 0x200000;
        for enabled in [0, 1, 2] {
            for (lane, range) in [(0, 123), (1, 0xffff_ffff_ffff)] {
                mem.put_u8(ctx + 0x12124, 0).unwrap();
                mem.put_u8(ctx + 0x1218c, enabled).unwrap();
                let d = super::mark_access(&mut mem, ctx, lane, 42, range).unwrap();
                assert_eq!(mem.u8_at(ctx + 0x12124).unwrap(), 1);
                assert_eq!(d.is_some(), enabled == 1);
                if let Some(d) = d {
                    assert_eq!((d.lane, d.a2, d.record, d.packed, d.kind), (lane, lane, 42, range, 0x83));
                }
            }
        }
    }

    use super::{PrimaryWork::*, Scene, emitting_primaries, validate_recorded};

    #[test]
    fn rt_frame_preserves_emitting_scene_indices() {
        assert_eq!(emitting_primaries([(0, Build), (1, Empty)]).unwrap(), [0]);
        assert_eq!(emitting_primaries([(2, Empty), (5, Build)]).unwrap(), [5]);
        assert_eq!(emitting_primaries([(0, Build), (1, Build)]).unwrap(), [0, 1]);
        assert_eq!(emitting_primaries([(2, Build), (3, Empty), (5, Build)]).unwrap(), [2, 5]);
    }

    #[test]
    fn rt_frame_rejects_missing_or_ambiguous_selection() {
        assert!(emitting_primaries([]).is_err());
        assert!(emitting_primaries([(0, Empty), (1, Empty)]).is_err());
        assert!(emitting_primaries([(0, Build), (1, Unresolved)]).is_err());
        assert!(emitting_primaries([(0, Build), (0, Build)]).is_err());
        assert!(emitting_primaries([(0, Empty), (0, Build)]).is_err());
    }

    #[test]
    fn rt_frame_requires_all_selected_tlas_before_publication() {
        assert!(validate_recorded(&[0, 1], &[0, 1], 0).is_ok());
        assert!(validate_recorded(&[0, 1], &[0, 1], 1).is_err());
        for actual in [&[][..], &[0], &[1], &[0, 0], &[1, 0], &[0, 1, 2]] {
            assert!(validate_recorded(&[0, 1], actual, 0).is_err());
        }
    }

    #[test]
    fn rt_frame_empty_requires_completed_component_walk() {
        let mut scene = Scene {
            lists: [1, 0],
            nested: 0,
            entities: 0,
            layers: 1,
        };
        assert!(scene.components_without_draws(1));
        assert!(!scene.components_without_draws(0));
        scene.lists[1] = 1;
        assert!(!scene.components_without_draws(1));
        assert!(scene.components_without_draws(2));
        scene.entities = 1;
        assert!(!scene.components_without_draws(2));
        scene.lists = [0, 0];
        scene.entities = 0;
        scene.nested = 1;
        assert!(!scene.components_without_draws(0));
    }
}
