//! Range 41 RT scene resources. A row 180 recipe identifies the label only.
//! The recording owner supplies the same-generation scene and its GPU leases.
use super::{rt_pairs, services};
use crate::native_geometry::title_mem::{PE_BIAS, TitleMemory};
use crate::startup_row180_bvh_markers::scene_marker;
use anyhow::{Context, Result, bail, ensure};
use sv_frame::frame_graph::JobCtx;

struct Checked(usize);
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

pub(crate) fn observe(image: usize, tls: usize, flags: u32) {
    // Diagnostic only. Do not walk thousands of guest objects once the
    // log for this arm is complete. The consuming path acquires fresh leases.
    use std::sync::atomic::{AtomicBool, Ordering};
    static OBSERVED: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    if OBSERVED[usize::from(flags != 0)].swap(true, Ordering::Relaxed) {
        return;
    }
    let mem = Checked(image);
    let list = scenes(&mem);
    let pairs = rt_pairs::acquire(&mem, tls, image).map(|p| (p.counts, p.pairs.len()));
    let epoch = mem.u32_at(mem.global(0x0E7B_B964));
    let selected = list.as_ref().map(|s| {
        s.iter()
            .enumerate()
            .filter(|(_, v)| flags != 0 && v.selected())
            .map(|(i, _)| {
                let record = mem.global(0x0BDB_4720) + 0x460 * i;
                super::rt_queue::selected(&mem, record).map(|items| {
                    let mut raster = super::rt_raster::Batch::default();
                    let mut kinds = std::collections::BTreeMap::new();
                    let mut models = 0usize;
                    let mut sets = 0usize;
                    let mut errors = Vec::new();
                    for item in &items {
                        *kinds.entry(item.kind).or_insert(0usize) += 1;
                        if matches!(item.kind, 6 | 26 | 27) {
                            match super::rt_drawable::select(&mem, record, item) {
                                Ok(Some(set)) => {
                                    models += 1;
                                    sets += usize::from(set.count);
                                    if let Err(e) = raster.collect(&mem, image, record, item, &set) {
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
                                for part in
                                    super::rt_parts::candidates(&mem, model.owner, model.lod)?
                                {
                                    if let Some(set) =
                                        super::rt_parts::draw_set(&mem, &part, model.lod)?
                                    {
                                        sets += usize::from(set.count);
                                        raster.collect(&mem, image, record, item, &set)?;
                                    }
                                }
                                Ok(())
                            })();
                            if let Err(e) = result {
                                errors.push(format!("{}: {e:#}", item.ordinal));
                            }
                        }
                    }
                    (
                        i,
                        items.len(),
                        kinds,
                        (models, sets, errors.len(), errors.first().cloned()),
                        raster.describe(),
                        items.first().copied(),
                    )
                })
            })
            .collect::<Vec<_>>()
    });
    super::job::log_once(format!("rt-41-{}", flags != 0), || {
        format!(
            "RT range 41 update={} epoch={epoch:?} selected={selected:?} scenes={list:?} resources={pairs:?}",
            flags != 0
        )
    });
}

pub(crate) fn consume(ctx: &mut JobCtx<'_>) -> Result<()> {
    let env = services::job_env()?;
    let mem = Checked(env.image);
    let marker = scene_marker(env.image);
    let inputs = rt_pairs::acquire(&mem, env.tls, env.image);
    let scene = crate::startup_output::acquire_job_rt_scene();
    if marker.is_err() || inputs.is_err() || scene.is_err() {
        bail!(
            "064137D0 range 41 publication: marker={:?} pairs={:?} scene={:?} records={:?}",
            marker.as_ref().map(|m| m.name_hash),
            inputs.as_ref().map(|s| (&s.counts, s.pairs.len())),
            scene.as_ref().map(|s| s.view.instance_count),
            scenes(&mem)
        );
    }
    let marker = marker?;
    let scene = scene?;
    let inputs = inputs?;
    let command = *ctx.segment().context("RT scene consumer segment")?;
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
            ctx.declare()?
                .declare_title(0, side.input.key as u64, side.input.range, 0x83)?;
        }
    }
    let scratch = mem.global_ptr(0x0BDB_05D8)?;
    if scratch != 0
        && mem
            .u16_at(scratch.checked_add(0x12).context("scratch id")?)?
            .wrapping_sub(1)
            < mem.u16_at(mem.global(0x0E7B_BC50))?
    {
        ctx.declare()?
            .declare_title(0, scratch as u64, 0xffff_ffff_ffff, 1)?;
    }
    Ok(())
}
