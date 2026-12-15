//! Scheduled InstanceCulling batch preparation. Native storage publication
//! leaves the GPU culling dispatch pending and the scheduler outcome unchanged.

mod batch;
mod inputs;
mod item_constants;
mod lane_outputs;
mod mesh_lists;
pub(crate) mod meshlet_queue;
mod phase_images;
mod phase_inputs;
mod prop;
pub(crate) use prop::{
    caster_row, grass_lod_frame, model_extra, model_geometry_row, proxy_geometry_row,
    reveal_geometry_row, tile_geometry_row,
};
mod prop_pipeline;
mod proxy_rows;
pub(crate) use proxy_rows::{billboard_lanes, billboard_row, ProxyArguments, ProxyCommand, ProxyRows, proxy_rows};
mod read_items;
mod read_only;
#[cfg(test)]
mod read_only_gpu_test;
mod row_map;
mod schedule;
mod storage;
pub(crate) use storage::capture_depth_inputs;

use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_effect_readiness::PassStages;
use crate::startup_output::startup_row180_next::declared_readiness;
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Publication {
    Published,
    NoRecording,
    Failed,
}

static REPORTED: LazyLock<Mutex<BTreeSet<(u32, Publication)>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));

fn group_stage(
    mem: &dyn TitleMemory,
    image: usize,
    technique: u8,
    pass: u32,
) -> Result<(u32, u64)> {
    let handle = mem.u64_at(mem.global(0x0BF6_EC48))? as usize;
    let ready = declared_readiness(image, "InstanceCulling", handle)
        .with_context(|| format!("unowned InstanceCulling effect {handle:#x}"))?;
    let effect = ready
        .effect("InstanceCulling")
        .context("missing InstanceCulling")?;
    let idx = effect
        .techniques
        .get(usize::from(technique))
        .context("missing technique")?
        .passes
        .clone()
        .nth(pass as usize)
        .context("missing technique variation")?;
    let row = effect.passes.get(idx).context("missing linked pass")?;
    let PassStages::Compute(id) = &row.stages else {
        bail!("linked pass is not compute")
    };
    Ok((
        id.ordinal,
        ready.stage(*id).context("missing compute stage")?.key,
    ))
}

struct GroupSummary {
    technique: u8,
    pass: u32,
    count: usize,
    owner: usize,
    source_count: u32,
}

thread_local! {
    static SUMMARY: std::cell::RefCell<Vec<GroupSummary>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn group_summary(mem: &dyn TitleMemory, image: usize, groups: &[GroupSummary]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for group in groups {
        let _ = write!(
            text,
            " [technique={} pass={} items={} first_owner={:#x} source_count={}",
            group.technique, group.pass, group.count, group.owner, group.source_count
        );
        match group_stage(mem, image, group.technique, group.pass) {
            Ok((ordinal, key)) => {
                let _ = write!(text, " cs={ordinal} key={key:#018x}]");
            }
            Err(err) => {
                let _ = write!(text, " stage_error={err:#}]");
            }
        }
    }
    text
}

struct MeshSummary {
    counts: usize,
    triples: usize,
    overflows: usize,
    wanted: usize,
    leased: usize,
    missing: Option<String>,
}

fn capture_mesh_lists(
    mem: &dyn TitleMemory,
    image: usize,
    batch: &mut batch::Prepared,
) -> Result<MeshSummary> {
    let lists = mesh_lists::build(mem, batch)?;
    let mut aliases = Vec::new();
    aliases.try_reserve_exact(lists.resources.len())?;
    for &object in &lists.resources {
        // 028C7910..7920. Never follow the console descriptor at alias +18h.
        let aux = mem.u64_at(object.checked_add(0x28).context("mesh alias overflow")?)?;
        aliases.push((object, aux as usize));
    }
    let mut views = Vec::new();
    views.try_reserve_exact(aliases.len())?;
    let mut missing = None;
    if !aliases.is_empty() {
        // 01357CF0 publishes these placed mesh aliases in the raw view pool.
        sv_prim::startup_rawview_pool::with_owner(image, |owner| {
            for &(object, aux) in &aliases {
                // Preserve the one-based indices even when a view cannot be leased.
                match owner.lease_initialized_view(object, aux) {
                    Ok(view) => views.push(Some(view)),
                    Err(err) => {
                        missing.get_or_insert_with(|| format!("mesh={object:#x} alias={aux:#x} {err:#}"));
                        views.push(None);
                    }
                }
            }
            Ok(())
        })?.context("mesh list view owner unavailable")?;
    }
    let summary = MeshSummary {
        counts: lists.counts.len(),
        triples: lists.triples.len() / 3,
        overflows: lists.overflows,
        wanted: lists.resources.len(),
        leased: views.iter().flatten().count(),
        missing,
    };
    batch.mesh_lists = Some(lists);
    batch.mesh_views = views;
    Ok(summary)
}

/// Called in the skipped 024A0070 job's recording scope, before its deferred drain.
pub(crate) fn prepare_pending(image: usize, phase_object: usize) {
    let mut phase = None;
    let prepared = ImageMemory::live().and_then(|mem| {
        phase = Some(mem.u32_at(phase_object + 8)?);
        Ok((batch::prepare(&mem, phase_object)?, mem))
    });
    let (mut batch, mem) = match prepared {
        Ok((Some(batch), mem)) => (batch, mem),
        Ok((None, _)) => return,
        Err(err) => {
            if REPORTED
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert((phase.unwrap_or(u32::MAX), Publication::Failed))
            {
                eprintln!(
                    "SkylineVice InstanceCulling 024A0070 image={image:#x} object={phase_object:#x} phase={phase:?} preparation failed: {err:#} GPU dispatch pending"
                );
            }
            return;
        }
    };
    let phase = batch.phase;
    let work = batch.work;
    let table = batch.table;
    let records = batch.records.len();
    let rows = batch.rows.len();
    let map_bytes = batch.map_bytes;
    let argument_rows = batch.argument_rows;
    let capacity = batch.capacity;

    // Publication consumes the batch. Reuse scratch space for the scalar
    // snapshot until first success. Only the diagnostic summary is deduplicated.
    let published = REPORTED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&(phase, Publication::Published));
    let mut snapshot = Vec::new();
    if !published {
        snapshot = SUMMARY.with(|scratch| scratch.take());
        snapshot.extend(batch.groups.iter().filter_map(|group| {
            let first = group.items.first()?;
            Some(GroupSummary {
                technique: group.technique,
                pass: group.pass,
                count: group.items.len(),
                owner: batch.records[first.record_index as usize].owner,
                source_count: first.source_count,
            })
        }));
    }
    // Setup transfers remain valid independently of the culling schedule.
    let plan = schedule::build(&batch, |technique, pass| group_stage(&mem, image, technique, pass))
        .map(|schedule| {
            let counts = (schedule.indices.len(), schedule.segments.len());
            batch.schedule = Some(schedule);
            counts
        });
    let input_result = plan.is_ok().then(|| {
        inputs::build(&mem, &batch).map(|mut inputs| {
            // Capture the current allocation before the producer can retire
            // the alias. Storage retains the leases through the frame fence.
            let acquired = inputs.acquire(&mem, image);
            let item_bytes = item_constants::build(&mem, &batch).map(|blocks| {
                inputs.item_constants = blocks;
                inputs.item_constants.len()
            });
            let row_bytes = item_constants::build_rows(&mem, &batch).map(|(spans, data)| {
                inputs.item_row_spans = spans;
                inputs.item_row_data = data;
                (std::mem::size_of_val(inputs.item_row_spans.as_slice()), inputs.item_row_data.len())
            });
            let lanes = lane_outputs::build(&mem, &batch).map(|layout| {
                let present = layout.offsets.iter().filter(|&&offset| offset != u32::MAX).count();
                let summary = (present, layout.offsets.len(), layout.bytes);
                inputs.lane_outputs = Some(layout);
                summary
            });
            let counts = (
                inputs.words.len() / 8,
                inputs.data.len(),
                inputs.direct,
                inputs.resources.len(),
                inputs.absent,
                inputs.mask_offsets.iter().filter(|&&offset| offset != u32::MAX).count(),
                inputs.mask_data.len(),
                (item_bytes, row_bytes, lanes),
                acquired,
                inputs.first_unresolved.take(),
            );
            batch.inputs = Some(inputs);
            counts
        })
    });
    let mesh_result = capture_mesh_lists(&mem, image, &mut batch);
    let phase_result = phase_inputs::build(&mem, image, work).map(|blocks| {
        let summary = (
            blocks.worker.is_some(),
            blocks.shared.is_some(),
            blocks.fallback,
            blocks.worker_images,
            blocks.shared_images,
            blocks.worker_capture.clone(),
            blocks.shared_capture.clone(),
        );
        batch.phase_inputs = Some(blocks);
        summary
    });
    let selection_clear_words = batch.selection_clear_words;
    let dispatch_setup = batch.dispatch_setup;
    let result = (|| {
        if dispatch_setup {
            crate::startup_meshlet_tessellation::verify_dispatch_setup(image)
                .context("InstanceCulling dispatch setup pass 10")?;
        }
        if selection_clear_words != 0 {
            crate::startup_meshlet_tessellation::verify_selection_clear(image)
                .context("InstanceCulling selection clear pass 11")?;
        }
        storage::publish(image, batch)
    })();
    let status = match &result {
        Ok(true) => Publication::Published,
        Ok(false) => Publication::NoRecording,
        Err(_) => Publication::Failed,
    };
    if REPORTED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((phase, status))
    {
        let groups = group_summary(&mem, image, &snapshot);
        let plan = match plan {
            Ok((indices, segments)) => {
                let prior_keys = mem.u32_at(work + 0x19c).ok();
                format!("indices={indices} segments={segments} prior_keys={prior_keys:?}")
            }
            Err(err) => format!("schedule_error={err:#}"),
        };
        let inputs = match input_result {
            Some(Ok((
                rows, bytes, direct, descriptors, absent, masks, mask_bytes,
                (item_bytes, row_bytes, lanes), acquired, missing,
            ))) => {
                let items = match item_bytes {
                    Ok(bytes) => format!("item_constant_bytes={bytes}"),
                    Err(error) => format!("item_constants_error={error:#}"),
                };
                let item_rows = match row_bytes {
                    Ok((spans, data)) => format!("item_row_span_bytes={spans} item_row_data_bytes={data}"),
                    Err(error) => format!("item_rows_error={error:#}"),
                };
                let lanes = match lanes {
                    Ok((present, total, bytes)) => format!("lane_slots={present}/{total} lane_bytes={bytes}"),
                    Err(error) => format!("lane_outputs_error={error:#}"),
                };
                let leases = match acquired {
                    Ok(n) => format!("leased={n} first_unresolved={missing:?}"),
                    Err(err) => format!("lease_error={err:#}"),
                };
                format!("input_rows={rows} data_bytes={bytes} direct={direct} descriptors={descriptors} absent={absent} masks={masks}/{rows} mask_bytes={mask_bytes} {items} {item_rows} {lanes} {leases}")
            }
            Some(Err(err)) => format!("input_error={err:#}"),
            None => "inputs=unscheduled".to_owned(),
        };
        let meshes = match mesh_result {
            Ok(summary) => format!(
                "mesh_counts={} triples={} overflows={} mesh_views={}/{} unresolved={:?}",
                summary.counts, summary.triples, summary.overflows,
                summary.leased, summary.wanted, summary.missing,
            ),
            Err(error) => format!("mesh_error={error:#}"),
        };
        let constants = match phase_result {
            Ok((worker, shared, fallback, local, other, worker_capture, shared_capture)) => format!(
                "worker={worker} shared={shared} fallback={fallback} image_slots={local:?}/{other:?} native_worker={} native_shared={}",
                phase_images::summary(worker_capture.as_deref()),
                phase_images::summary(shared_capture.as_deref()),
            ),
            Err(error) => format!("constants_error={error:#}"),
        };
        let outcome = match result {
            Ok(true) => "published".to_owned(),
            Ok(false) => "no recording".to_owned(),
            Err(err) => format!("publication failed: {err:#}"),
        };
        eprintln!(
            "SkylineVice InstanceCulling 024A0070 image={image:#x} object={phase_object:#x} phase={phase} work={work:#x} table={table:#x} records={records} rows={rows} map_bytes={map_bytes} argument_rows={argument_rows} dispatch_setup={dispatch_setup} selection_clear_words={selection_clear_words} capacity={capacity} {plan} {inputs} {meshes} {constants} {outcome} GPU dispatch pending{groups}"
        );
    }
    if !published {
        snapshot.clear();
        SUMMARY.with(|scratch| scratch.replace(snapshot));
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Variant {
    Prop,
    Cs621,
    Cs624,
    Cs625,
    Cs629,
    Slod,
    Cs639,
}

impl Variant {
    pub(crate) const WORKGROUP: [u32; 3] = [64, 1, 1];

    /// Exact technique, variation and mounted shader keys from world63k phase 35.
    pub(crate) fn from_stage(technique: u8, variation: u32, key: u64) -> Option<Self> {
        match (technique, variation, key) {
            (0, 0, 0xb1cb6dc5cf83a872) => Some(Self::Prop),
            (0, 2, 0x08000330b44c780e) => Some(Self::Cs621),
            (1, 0, 0xb62de39a5b739ace) => Some(Self::Cs624),
            (1, 1, 0xffdc674c67822822) => Some(Self::Cs625),
            (2, 0, 0x906b10941838b423) => Some(Self::Cs629),
            (3, 0, 0x1d63f69627d8044a) => Some(Self::Slod),
            (4, 0, 0x999e375a7223a20d) => Some(Self::Cs639),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Item {
    /// A native index into the batch's item table; never an AGC-relative VA.
    pub(crate) record_index: u32,
    /// `source+8`, copied to record+0x40 at 024A17D3.
    pub(crate) source_count: u32,
    /// item+0x94, added to state+8 at 024A2468 before the capacity gate.
    pub(crate) capacity_charge: u32,
    /// item+0x74 and item+0x50, reduced at 024A247E..024A24AB.
    pub(crate) range_start: u32,
    pub(crate) range_len: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Accumulators {
    pub(crate) charged: u32,
    pub(crate) min_start: u32,
    pub(crate) max_end: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Segment {
    pub(crate) variant: Variant,
    pub(crate) consumed: usize,
    pub(crate) state: Accumulators,
    /// A segment that consumed records but generated no groups does not
    /// dispatch or advance the scalar passed to the next dispatch.
    pub(crate) dispatch: Option<Dispatch>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Dispatch {
    pub(crate) groups: [u32; 3],
    pub(crate) first_lane: u32,
    pub(crate) next_lane: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlanError {
    InvalidCapacity,
    Overflow,
    WorkListTooSmall,
}

// 024A24B3 converts the zero-extended dword to f32, then the retail scale
// at 09C7D530 is exactly 1/64. Round toward +infinity, not integral div_ceil:
// as an example, source_count=2^30+1 rounds down upon conversion to f32.
fn item_groups(source_count: u32) -> u32 {
    ((source_count as f32) * (1.0 / 64.0)).ceil() as u32
}

/// Plan one contiguous stock segment at 024A2439..024A26A9. The first
/// item exceeding the charge limit stays unconsumed. The engine's refill/
/// subsequent passes are separate and must not be inferred from this result.
/// The caller supplies already-owned storage for the native index list.
/// An error leaves that list untouched.
pub(crate) fn plan_segment(
    variant: Variant,
    items: &[Item],
    mut state: Accumulators,
    capacity: u32,
    first_lane: u32,
    work_list: &mut [u32],
) -> Result<Segment, PlanError> {
    if state.charged > capacity {
        return Err(PlanError::InvalidCapacity);
    }
    let mut consumed = 0;
    let mut groups = 0u32;
    for item in items {
        let charged = state
            .charged
            .checked_add(item.capacity_charge)
            .ok_or(PlanError::Overflow)?;
        if charged > capacity {
            break;
        }
        let end = item
            .range_start
            .checked_add(item.range_len)
            .ok_or(PlanError::Overflow)?;
        groups = groups
            .checked_add(item_groups(item.source_count))
            .ok_or(PlanError::Overflow)?;
        state = Accumulators {
            charged,
            min_start: state.min_start.min(item.range_start),
            max_end: state.max_end.max(end),
        };
        consumed += 1;
    }
    let next_lane = groups
        .checked_mul(Variant::WORKGROUP[0])
        .and_then(|lanes| first_lane.checked_add(lanes))
        .ok_or(PlanError::Overflow)?;
    let dest = work_list
        .get_mut(..groups as usize)
        .ok_or(PlanError::WorkListTooSmall)?;
    let mut at = 0;
    for item in &items[..consumed] {
        let end = at + item_groups(item.source_count) as usize;
        dest[at..end].fill(item.record_index);
        at = end;
    }
    Ok(Segment {
        variant,
        consumed,
        state,
        dispatch: (groups != 0).then_some(Dispatch {
            groups: [groups, 1, 1],
            first_lane,
            next_lane,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INITIAL: Accumulators = Accumulators {
        charged: 2,
        min_start: u32::MAX,
        max_end: 0,
    };

    fn item(index: u32, count: u32, charge: u32, start: u32, len: u32) -> Item {
        Item {
            record_index: index,
            source_count: count,
            capacity_charge: charge,
            range_start: start,
            range_len: len,
        }
    }

    #[test]
    fn world63k_variants_require_all_three_identity_fields() {
        for (technique, pass, key, variant) in [
            (0, 2, 0x08000330b44c780e, Variant::Cs621),
            (1, 0, 0xb62de39a5b739ace, Variant::Cs624),
            (1, 1, 0xffdc674c67822822, Variant::Cs625),
            (2, 0, 0x906b10941838b423, Variant::Cs629),
            (4, 0, 0x999e375a7223a20d, Variant::Cs639),
        ] {
            assert_eq!(Variant::from_stage(technique, pass, key), Some(variant));
            assert_eq!(Variant::from_stage(technique ^ 1, pass, key), None);
            assert_eq!(Variant::from_stage(technique, pass ^ 1, key), None);
            assert_eq!(Variant::from_stage(technique, pass, key ^ 1), None);
        }
    }

    #[test]
    fn exact_stage_identity_does_not_alias_pass_zero_or_other_variations() {
        let prop = 0xb1cb6dc5cf83a872;
        let slod = 0x1d63f69627d8044a;
        assert_eq!(Variant::from_stage(0, 0, prop), Some(Variant::Prop));
        assert_eq!(Variant::from_stage(3, 0, slod), Some(Variant::Slod));
        assert_eq!(Variant::from_stage(0, 0, slod), None);
        assert_eq!(Variant::from_stage(3, 1, slod), None);
    }

    #[test]
    fn dispatch_groups_count_list_entries_without_rounding_again() {
        let mut work = [99; 5];
        let s = plan_segment(
            Variant::Prop,
            &[
                item(7, 65, 3, 30, 2),
                item(8, 0, 1, 20, 1),
                item(4, 64, 2, 60, 2),
                item(5, 64, 1, 80, 2),
                item(3, 64, 0, 10, 2),
            ],
            INITIAL,
            8,
            128,
            &mut work,
        )
        .unwrap();
        assert_eq!(s.consumed, 3);
        assert_eq!(
            s.state,
            Accumulators {
                charged: 8,
                min_start: 20,
                max_end: 62
            }
        );
        assert_eq!(
            s.dispatch,
            Some(Dispatch {
                groups: [3, 1, 1],
                first_lane: 128,
                next_lane: 320
            })
        );
        assert_eq!(work, [7, 7, 4, 99, 99]);
        assert_eq!(item_groups((1 << 30) + 1), 1 << 24);
    }

    #[test]
    fn empty_is_not_a_dispatch_and_refusals_do_not_publish() {
        let mut work = [99; 2];
        let s = plan_segment(
            Variant::Slod,
            &[item(4, 0, 1, 5, 1)],
            INITIAL,
            3,
            1,
            &mut work,
        )
        .unwrap();
        assert_eq!(s.consumed, 1);
        assert_eq!(s.dispatch, None);
        assert_eq!(
            plan_segment(
                Variant::Slod,
                &[item(4, 129, 1, 5, 1)],
                INITIAL,
                3,
                1,
                &mut work
            ),
            Err(PlanError::WorkListTooSmall)
        );
        assert_eq!(
            plan_segment(
                Variant::Slod,
                &[item(4, 1, 1, 5, 1)],
                INITIAL,
                3,
                u32::MAX,
                &mut work
            ),
            Err(PlanError::Overflow)
        );
        assert_eq!(work, [99; 2]);
    }
}
