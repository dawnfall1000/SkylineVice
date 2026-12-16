//! Weathering accumulate (CS 5-3145) and classifier (CS 5-3146) owners, and the stage join the
//! r54-p5 binder gets for them and for the 128 tiled draw stages (r55-n3). Child of
//! `startup_row180_weathering3`.
//!
//! ELF VAs; PE RVA = VA + `0x10000`. Static evidence (Capstone over the retail ELF,
//! `tools/census/r54_p9_cut_liveness.py`, `docs/engine/ps5-weathering-tiled-generators.md`); no title edge
//! of any owner here is observed.
//!
//! # The cuts
//!
//! * accumulate `0633AF55 .. 0633B0F3` (function `0633AA60`), join `0633B0F8`: dispatch
//!   `(((w >> mip) + 7) >> 3, ((h >> mip) + 7) >> 3, 1)` where `obj = [0B3F4ED0]`,
//!   `tex = [obj+8]`, `w = u16 [tex+0x38]`, `h = u16 [tex+0x3A]`, `mip = (byte [obj+0x12] >> 1) & 0xF`
//!   (`0633B0AE..0633B0F0`; `cmp extent,1`/`adc extent,7` yields one group even at zero).
//! * classifier `0633BFE2 .. 0633C15A` (function `0633B760`), join `0633C15F`: dispatch
//!   `(tilesX, tilesY, 1)` = `([0B3F53E4], [0B3F53E8], 1)`, 16x16 lanes per group.
//!
//! Both windows are pure skips (`tools/census/r54_p9_cut_liveness.py`). Their ctx bindings (slot
//! words `0B3F4F6C..`, `0092E0D0` view binds, `0023F890` state calls) run **before** the window and
//! stay stock except the shared 062FDC60 tile access producer, so the engine's own ctx slot tables (`ctx+0x40`, `ctx+0x39C0`, `ctx+0x5540`) hold the
//! views the dispatch would read. The higher MV06 handoff instead supplies the producer's views
//! directly, before those context tables have been populated.
//!
//! The mounted FXDB link supplies both engine tables to the binder: USER[0] is shared table 0,
//! USER[2] is table 1, and neither stage uses the global bank. Reflection + live context slots
//! identify the views. The recipe layout owns the two literal samplers at original bindings 12/13.
//! Unserved bindings, value dwords and view contracts are still focused pre-dispatch refusals.
#![allow(dead_code)]

use super::weathering_pass::{self, ComputeRecord};
use super::weathering_recipes::{Pipeline, Recipe};
use super::{DONE, STOCK, SHIFT, bridge, guest_u64, read, weathering_driver as driver};
use crate::startup_effect_readiness::{PassStages, StageId};
use crate::startup_native_pass_slots::{self as links, NativePassLink};
use crate::startup_output::startup_row180_passtables::owned_effect_readiness;
use crate::startup_reader_chokes::{self as chokes, ImageUse, Lease, NativeBinding};
use crate::startup_reader_draws::{self, SlotKey, SlotTarget, Table};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, PassUserData, PlannedBinding, StageProgram};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim};

/// Accumulate cut site (`mov rax,[0B3F4EB8]`) and join.
pub(crate) static ACCUMULATE_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering2AnchorsAnchor4"));
pub(crate) static ACCUMULATE_JOIN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering3AccumulateJoin"));
/// Classifier cut site and join.
pub(crate) static CLASSIFIER_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering2AnchorsAnchor5"));
pub(crate) static CLASSIFIER_JOIN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering3ClassifierJoin"));
/// `mov rax,[0B3F4ED0]` at `0633B0AE`: the accumulate source object.
static ACCUMULATE_OBJECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringComputeAccumulateObjectCell"));
/// Engine ctx slot tables (`startup_reader_draws`: A/B at `+0x40`, C/D at `+0x39C0`, F at `+0x5540`).
const CTX_SLOTS_AB: usize = 0x40;
const CTX_SLOTS_CD: usize = 0x39C0;
const CTX_SLOTS_F: usize = 0x5540;
const CTX_PENDING_A: usize = 0x6200;
const CTX_PENDING_F: usize = 0x7080;
const COMPUTE_USER_LAYOUT: [u8; 12] = [0, 2, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0xff, 0, 0xff, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ComputeStage {
    Accumulate,
    Classify,
}

impl ComputeStage {
    pub(crate) fn recipe(self) -> Recipe {
        match self {
            Self::Accumulate => Recipe::Accumulate,
            Self::Classify => Recipe::Classify,
        }
    }

    pub(crate) fn site(self) -> usize {
        match self {
            Self::Accumulate => (*ACCUMULATE_SITE),
            Self::Classify => (*CLASSIFIER_SITE),
        }
    }

    fn selection(self) -> (usize, u8, StageId, u8) {
        let (row, selector, ordinal, side) = match self {
            Self::Accumulate => (0, 1, 3145, 5),
            Self::Classify => (3, 2, 3146, 8),
        };
        (row, selector, StageId { family: 5, ordinal }, side)
    }
}

/// Pure: accumulate groups from the source texture extent and mip (`0633B0BF..0633B0F0`).
pub(crate) fn accumulate_groups(width: u16, height: u16, mip: u8) -> [u32; 3] {
    let shifted = |v: u16| (u32::from(v) >> u32::from(mip & 0xF)).div_ceil(8).max(1);
    [shifted(width), shifted(height), 1]
}

/// Pure: the classifier dispatches one 16x16 group per tile (`00920B80(ctx, tx, ty, 1)`).
pub(crate) fn classifier_groups(tiles: [u32; 2]) -> [u32; 3] {
    [tiles[0], tiles[1], 1]
}

fn compute_user_data(layout: [u8; 12]) -> Result<PassUserData> {
    ensure!(layout == COMPUTE_USER_LAYOUT, "unexpected Weathering compute user layout {layout:02x?}");
    Ok(PassUserData {
        tables: [Some(layout[0]), Some(layout[1]), None, None],
        ..Default::default()
    })
}

fn selected_link(image: usize, effect_addr: usize, stage: ComputeStage) -> Result<(StageId, Arc<NativePassLink>)> {
    let (name, ready) = owned_effect_readiness(image, effect_addr).context("Weathering effect left the native registry")?;
    ensure!(name == super::NAME, "unexpected compute effect {name}");
    let effect = ready.effect(name).context("Weathering effect left the mounted FXDB")?;
    let technique = ready.technique(effect, "Weathering").context("Weathering aux technique missing")?;
    let (row, local_selector, id, side) = stage.selection();
    let selector = read::<1>(image + SHIFT + super::SELECTOR_CELL)?[0];
    let pass = effect.pass(technique.ordinal, row).context("Weathering compute row missing")?;
    ensure!(
        usize::from(selector) == technique.ordinal
            && matches!(pass.stages, PassStages::Compute(selected) if selected == id)
            && effect.local_stages[5].get(usize::from(local_selector - 1)) == Some(&id),
        "Weathering {stage:?} selector {selector} does not select mounted CS 5-{}", id.ordinal
    );
    // Both published +C60 entries are registry handles, not guest compute-stage structs.
    let array = guest_u64(effect_addr + 0xc60)?;
    ensure!(array != 0, "Weathering +C60 compute list is absent");
    let handle = guest_u64(array + 8 * usize::from(local_selector))?;
    let link = links::native_compute_link(image, handle)?.context("Weathering compute stage has no mounted slot owner")?;
    ensure!(
        link.effect == name && link.ordinal == id.ordinal as usize
            && link.tables.iter().map(|t| (t.stage, t.side_index)).eq([(0, 0), (1, side)]),
        "Weathering {stage:?} compute stage or side-record selection changed"
    );
    Ok((id, link))
}

// ---------------------------------------------------------------------------------- the join

/// A bind plan translated into the recipe pipeline's own layout.
pub(crate) struct Joined {
    pub(crate) plan: BindPlan,
    /// One target per slot key, in the pipeline's `(set, binding)` numbering.
    pub(crate) slots: Vec<(SlotKey, SlotTarget)>,
    /// `(stage, push offset, bytes)` with every proven pointer dword zero.
    pub(crate) push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
}

fn stage_programs<'a>(pipeline: &'a Pipeline, flags: &[vk::ShaderStageFlags]) -> Vec<StageProgram<'a>> {
    pipeline
        .stages
        .iter()
        .zip(flags)
        .map(|(stage, &stage_flags)| StageProgram {
            flags: stage_flags,
            lowered: &stage.lowered,
            vertex_tables: Vec::new(),
            // The lowered `user` push field is max(1, user_end) dwords: dwords past it are padding.
            user_end: stage.lowered.push.fields.iter().find(|f| f.name == "user").map_or(0, |f| f.dwords as u16),
        })
        .collect()
}

/// Join the reflected stages of `pipeline` (one `flags` entry per stage) with the engine slots.
pub(crate) fn join_stages(
    pipeline: &Pipeline,
    flags: &[vk::ShaderStageFlags],
    user: &PassUserData,
    keys: &[SlotKey],
) -> Result<Joined> {
    ensure!(pipeline.stages.len() == flags.len(), "pipeline has {} stages, expected {}", pipeline.stages.len(), flags.len());
    let programs = stage_programs(pipeline, flags);
    let plan = binder::plan(user, keys, &programs).context("weathering stage join")?;
    ensure!(
        plan.owner_claims.is_empty(),
        "weathering stages need owners the engine tables do not serve: {:?}",
        plan.owner_claims
    );
    ensure!(
        plan.value_dwords.is_empty(),
        "weathering stages read user value dwords with no producer: {:?}",
        plan.value_dwords
    );
    let mut missing_samplers = Vec::new();
    for (stage_plan, stage) in plan.stages.iter().zip(&pipeline.stages) {
        for &(original, relocated) in &stage_plan.remap {
            let Some(words) = plan.bindings.iter().find(|b| b.binding == relocated).and_then(|b| b.immutable) else {
                continue;
            };
            if !pipeline.has_immutable_sampler(stage.set, original, words) {
                missing_samplers.push(format!(
                    "set {} binding {original} static sampler {words:08x?}", stage.set
                ));
            }
        }
    }
    ensure!(missing_samplers.is_empty(), "weathering missing immutable sampler owners: {}", missing_samplers.join(", "));
    for (planned, built) in plan.stages.iter().zip(&pipeline.stages) {
        ensure!(
            planned.push_offset == built.push_offset && planned.push_dwords == built.lowered.push.dwords,
            "binder push layout {}+{} differs from the pipeline's {}+{}",
            planned.push_offset,
            planned.push_dwords,
            built.push_offset,
            built.lowered.push.dwords
        );
    }
    let mut slots: Vec<(SlotKey, SlotTarget)> = Vec::new();
    for (key, target) in &plan.slots {
        let target = match target {
            SlotTarget::Descriptor { binding, ty, .. } => {
                let planned = plan
                    .bindings
                    .iter()
                    .find(|b| b.binding == *binding)
                    .context("binder target without its planned binding")?;
                let mut found = None;
                for (index, (stage_plan, stage)) in plan.stages.iter().zip(&pipeline.stages).enumerate() {
                    if !planned.stages.contains(flags[index]) {
                        continue;
                    }
                    let original = stage_plan
                        .remap
                        .iter()
                        .find(|(_, relocated)| relocated == binding)
                        .map(|(original, _)| *original)
                        .with_context(|| format!("planned binding {binding} is not in stage {index}"))?;
                    ensure!(
                        found.replace((stage.set, original)).is_none(),
                        "{key:?} is read by several stages; a native pipeline carries one target per slot (shared-set layout needed)"
                    );
                }
                let (set, original) = found.context("planned binding read by no stage")?;
                SlotTarget::Descriptor { set, binding: original, ty: *ty, sampler: vk::Sampler::null(), shader_offset_ok: false }
            }
            other => *other,
        };
        slots.push((*key, target));
    }
    let push = plan.push(|_, _| None)?;
    Ok(Joined { plan, slots, push })
}

// -------------------------------------------------------------------- ctx slot to native view

fn upload_storage(image: usize, bytes: &[u8]) -> Result<NativeBinding> {
    let slice = startup_reader_draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
    Ok(NativeBinding::Buffer {
        owner: "Weathering frame upload",
        buffer: slice.buffer,
        offset: slice.offset,
        range: slice.range,
        element_stride: None,
        shader_offset: 0,
        format: None,
        lease: slice.lease,
    })
}

fn require_slot_semantic(image: usize, cell: usize, key: SlotKey) -> Result<()> {
    let id = u16::from_le_bytes(read::<2>(image + SHIFT + cell)?);
    ensure!(id != 0 && key.slot == ((id >> 2) & 0x7ff),
        "{key:?}: does not match the published semantic at ELF {cell:#010x}");
    Ok(())
}

// Class-3 6719481A at 0633AAD8 / 0633B7CD names the same mutable 11×16 shell.
// Capture the latest shadow into a storage-capable frame lease for either caller.
fn vertex_binding(image: usize, key: SlotKey, stage: ComputeStage) -> Result<NativeBinding> {
    let field = if stage == ComputeStage::Accumulate { 32 } else { 14 };
    require_slot_semantic(image, 0x0B3F_4F60, key)?;
    ensure!((key.stage, key.table, key.dword) == (1, Table::F, field),
        "{key:?}: expected the Weathering {stage:?} vertex slot");
    let vertices = super::acquire_vertices(image)?.context("Weathering vertex shadow absent")?;
    let (_generation, bytes) = vertices.shadow();
    upload_storage(image, &bytes)
}

pub(crate) fn accumulate_vertices(image: usize, key: SlotKey) -> Result<NativeBinding> {
    vertex_binding(image, key, ComputeStage::Accumulate)
}

fn classifier_flags_record(image: usize, key: SlotKey) -> Result<usize> {
    require_slot_semantic(image, 0x0B3F_53B0, key)?;
    ensure!((key.stage, key.table, key.dword) == (1, Table::D, 10),
        "{key:?}: expected the Weathering classifier atomic slot");
    let flags = guest_u64(image + SHIFT + (*driver::FLAGS_UAV_CELL))?;
    ensure!(flags != 0, "{key:?}: the C09 flags UAV is absent");
    Ok(flags)
}

fn slot_binding(image: usize, ctx: usize, stage: ComputeStage, key: SlotKey, binding: u32) -> Result<NativeBinding> {
    let (table, pending) = match key.table {
        Table::A => (CTX_SLOTS_AB, Some(CTX_PENDING_A)),
        Table::B => (CTX_SLOTS_AB, None),
        Table::C | Table::D => (CTX_SLOTS_CD, None),
        Table::F => (CTX_SLOTS_F, Some(CTX_PENDING_F)),
    };
    let slot = usize::from(key.slot);
    let record = guest_u64(ctx + table + 8 * slot)?;
    ensure!(record != 0, "{key:?}: ctx slot is null but the lowered program reads it");
    let pending = match pending {
        Some(at) => usize::from(u16::from_le_bytes(read::<2>(ctx + at + 2 * slot)?)),
        None => 0,
    };
    match (stage, binding) {
        (ComputeStage::Accumulate, 0) | (ComputeStage::Classify, 6) => {
            ensure!(record == image + SHIFT + super::VERTEX_CELL && pending == 0,
                "{key:?}: the Weathering vertex shell is not the bound F slot");
            return vertex_binding(image, key, stage);
        }
        (ComputeStage::Classify, 8) => {
            // Class-3 07487391: the producer at 0013799D/001379A5 binds the 0x1e0 camera bytes.
            require_slot_semantic(image, 0x0E3D_1D12, key)?;
            ensure!((key.stage, key.table, key.dword) == (1, Table::F, 15) && pending == 0x1e0,
                "{key:?}: expected the context's 0x1e0 pending camera block, got {pending:#x}");
            return upload_storage(image, &read::<0x1e0>(record)?);
        }
        (ComputeStage::Classify, 11) => {
            ensure!(record == classifier_flags_record(image, key)?,
                "{key:?}: classifier atomic slot is not the published C09 flags UAV");
        }
        _ => {}
    }
    if pending != 0 {
        ensure!(key.table == Table::A, "{key:?}: unexpected pending-byte producer");
        let mut bytes = vec![0; pending];
        crate::startup_title_memory::read_title_memory(record as *const u8, &mut bytes)?;
        return upload_storage(image, &bytes);
    }
    // The shared resolver may dereference a view record's identity word. Check that the
    // context really holds a readable record, rather than a GPU address or stale slot value.
    let _ = guest_u64(record.checked_add(0x18).context("view record address overflow")?)?;
    let resolved = if key.table == Table::A {
        // r311: a context-inline buffer record (00936560 / 01342DE0) resolves with the context.
        unsafe { chokes::resolve_slot_binding(image, ctx, key.slot, record) }?
    } else {
        chokes::resolve_binding(image, record)?
    };
    let resolved = resolved
        .with_context(|| format!("{key:?}: view record {record:#x} has no native owner"))?;
    if let NativeBinding::Image { format, .. } = &resolved {
        if format!("{format:?}").contains("INT") && key.table == Table::B {
            let words = read::<0x40>(record).map(|b| {
                b.chunks_exact(8).map(|c| format!("{:016x}", u64::from_le_bytes(c.try_into().unwrap()))).collect::<Vec<_>>().join(" ")
            });
            sv_core::startup_guard_log::observe_once("Weathering integer view record", record as u64, || {
                format!("Weathering {key:?}: integer view record {record:#x} ({format:?}) words {words:?}")
            });
        }
    }
    Ok(resolved)
}

// Dictionary images are published in SHADER_READ_ONLY_OPTIMAL. Like the
// shared compute recorder, pin every view and exclude immutable samples
// from the writable image tracker. Never transition them through UNDEFINED.
fn immutable_sample(owner: &str, role: chokes::ImageRole, usage: vk::ImageUsageFlags, ty: vk::DescriptorType) -> bool {
    owner == startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER
        && role == chokes::ImageRole::Sampled && usage == vk::ImageUsageFlags::SAMPLED
        && ty == vk::DescriptorType::SAMPLED_IMAGE
}

fn float_view_format(format: vk::Format, aspect: vk::ImageAspectFlags) -> bool {
    // CS3146 samples depth at binding 7. The UINT suffix describes the unselected stencil plane.
    if matches!(format, vk::Format::D32_SFLOAT_S8_UINT | vk::Format::D24_UNORM_S8_UINT
        | vk::Format::D16_UNORM_S8_UINT | vk::Format::D32_SFLOAT | vk::Format::X8_D24_UNORM_PACK32
        | vk::Format::D16_UNORM)
    {
        return aspect == vk::ImageAspectFlags::DEPTH;
    }
    let name = format!("{format:?}");
    aspect == vk::ImageAspectFlags::COLOR && format != vk::Format::UNDEFINED
        && !name.contains("UINT") && !name.contains("SINT")
}

fn validate_view(binding: &PlannedBinding, native: &NativeBinding, limits: &vk::PhysicalDeviceLimits) -> Result<()> {
    binder::check_native(binding, native)?;
    match (&binding.kind, native) {
        (DescKind::StorageBuffer, NativeBinding::Buffer { buffer, offset, range, shader_offset, .. }) => {
            ensure!(*buffer != vk::Buffer::null() && *range != 0 && *range <= u64::from(limits.max_storage_buffer_range)
                && *offset % limits.min_storage_buffer_offset_alignment.max(1) == 0 && *shader_offset == 0,
                "unsupported Weathering storage slice: {native:?}");
        }
        (DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float | Comp::Uint | Comp::Sint }
        | DescKind::StorageImage { dim: ImageDim::D2, arrayed: false, comp: Comp::Float | Comp::Uint | Comp::Sint },
        NativeBinding::Image { owner, image, view, extent, format, range, role, usage, .. }) => {
            // These owners create single-sample images. NativeBinding does not expose a sample
            // count, so do not admit an unknown owner on the strength of the reflected type.
            ensure!((matches!(*owner, "texfamily" | "packed-scene" | "C26 probe bank" | "keyedtarget")
                || immutable_sample(owner, *role, *usage, binding.ty))
                && *image != vk::Image::null() && *view != vk::ImageView::null()
                && extent.width != 0 && extent.height != 0 && extent.depth == 1
                && range.layer_count == 1 && range.level_count != 0,
                "no single-sample 2D Weathering view contract for {native:?}");
            if let DescKind::SampledImage { comp: comp @ (Comp::Uint | Comp::Sint), .. } = binding.kind {
                // The lowering declares the bound view's integer class (the component signature, AA3b);
                // `check_native` above already refused a declaration the view's format contradicts.
                ensure!(range.aspect_mask == vk::ImageAspectFlags::COLOR && binder::format_component(*format) == comp,
                    "Weathering integer binding requires a {comp:?} color view, got {format:?} aspect {:?}", range.aspect_mask);
            } else if binding.detail != BindingDetail::AtomicImageR32Uint {
                ensure!(float_view_format(*format, range.aspect_mask),
                    "Weathering float image has an incompatible format {format:?} or aspect {:?}", range.aspect_mask);
            }
            if binding.ty == vk::DescriptorType::STORAGE_IMAGE {
                ensure!(range.level_count == 1 && range.aspect_mask == vk::ImageAspectFlags::COLOR,
                    "Weathering storage view must select one color mip: {native:?}");
            }
        }
        _ => bail!("unproved Weathering descriptor contract {:?}: {native:?}", binding.kind),
    }
    Ok(())
}

fn check_slots(
    ordinal: u32,
    slots: &BTreeMap<u32, (SlotKey, vk::DescriptorType)>,
    mut check: impl FnMut(u32, SlotKey, vk::DescriptorType) -> Result<()>,
) -> Result<()> {
    let mut failures = Vec::new();
    for (&binding, &(key, ty)) in slots {
        if let Err(error) = check(binding, key, ty) {
            failures.push(format!("binding {binding} {key:?} {error:#}"));
        }
    }
    ensure!(failures.is_empty(), "Weathering CS 5-{ordinal} validated {}/{} bindings, {}",
        slots.len() - failures.len(), slots.len(), failures.join(", "));
    Ok(())
}

fn published_effect(image: usize) -> Result<usize> {
    ensure!(image != 0, "missing Weathering image");
    let effect = guest_u64(image + SHIFT + super::EFFECT_CELL)?;
    ensure!(effect != 0 && super::skylinevice_row180_passtables_is_effect(image, effect) == 1,
        "Weathering effect {effect:#x} is not published");
    Ok(effect)
}

/// 0369F586 selects the accumulate producer before any stock context binding.
pub(crate) fn record_accumulate(
    image: usize,
    groups: [u32; 3],
    resolve: impl FnMut(SlotKey, u32) -> Result<NativeBinding>,
) -> Result<()> {
    record_stage(image, published_effect(image)?, ComputeStage::Accumulate, groups, resolve)
}

/// 0369F58B enters 0633B210 with the classifier enabled. The caller supplies
/// the pass inputs after tracking tile access, before stock context packing.
pub(crate) fn record_classifier(
    image: usize,
    groups: [u32; 3],
    mut resolve: impl FnMut(SlotKey, u32) -> Result<NativeBinding>,
) -> Result<()> {
    record_stage(image, published_effect(image)?, ComputeStage::Classify, groups, |key, binding| {
        match binding {
            6 => vertex_binding(image, key, ComputeStage::Classify),
            11 => {
                let record = classifier_flags_record(image, key)?;
                let _ = guest_u64(record.checked_add(0x18).context("flags UAV address overflow")?)?;
                chokes::resolve_binding(image, record)?
                    .with_context(|| format!("{key:?}: C09 flags UAV {record:#x} has no native owner"))
            }
            _ => resolve(key, binding),
        }
    })
}

/// The views the compute stage binds, as (planned binding, view) for the component signature. The
/// atomic R32_UINT binding is already lowered with its exact typed storage declaration.
fn bound_views(
    plan: &BindPlan,
    slots: &BTreeMap<u32, (SlotKey, vk::DescriptorType)>,
    resolved: &BTreeMap<u32, NativeBinding>,
) -> Result<(Vec<binder::BoundView>, Vec<binder::BoundView>)> {
    let (mut all, mut typed) = (Vec::new(), Vec::new());
    for (binding, (key, _)) in slots {
        let planned = plan.bindings.iter().find(|b| b.slot == Some(*key)).context("Weathering slot lost its reflected binding")?;
        let Some(native) = resolved.get(binding) else { continue };
        if let Some(view) = binder::BoundView::of_native(planned.binding, native) {
            all.push(view);
            if planned.detail != BindingDetail::AtomicImageR32Uint {
                typed.push(view);
            }
        }
    }
    Ok((all, typed))
}

/// Select the pipeline of the bound views' component signature (the base for the default
/// signature), adopt its declarations into `plan` and apply the `check_components` rule.
#[allow(clippy::too_many_arguments)]
fn select_variant(
    image: usize,
    device: &ash::Device,
    effect: usize,
    recipe: Recipe,
    base: &Arc<Pipeline>,
    plan: &mut BindPlan,
    slots: &BTreeMap<u32, (SlotKey, vk::DescriptorType)>,
    resolved: &BTreeMap<u32, NativeBinding>,
) -> Result<Arc<Pipeline>> {
    const FLAGS: [vk::ShaderStageFlags; 1] = [vk::ShaderStageFlags::COMPUTE];
    let (views, typed) = bound_views(plan, slots, resolved)?;
    let comps = binder::component_signature(plan, &stage_programs(base, &FLAGS), &typed)
        .with_context(|| format!("Weathering {recipe:?} component signature"))?;
    let pipeline = if comps.is_empty() {
        base.clone()
    } else {
        let (_, ready) = owned_effect_readiness(image, effect).context("Weathering effect left the native registry")?;
        let variant = crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline::compute_variant(
            image, device, recipe, &ready, &comps,
        )
        .with_context(|| format!("Weathering {recipe:?} component variant {comps:?}"))?;
        binder::specialize(plan, &stage_programs(base, &FLAGS), &stage_programs(&variant, &FLAGS))?;
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (recipe, &comps).hash(&mut hasher);
            hasher.finish()
        };
        sv_core::startup_guard_log::observe_once("Weathering component variant", key, || {
            format!("Weathering {recipe:?} component variant {comps:?}")
        });
        variant
    };
    binder::check_components(plan, &views).with_context(|| format!("Weathering {recipe:?} bound views"))?;
    Ok(pipeline)
}

fn record_stage(
    image: usize,
    effect: usize,
    stage: ComputeStage,
    groups: [u32; 3],
    mut resolve: impl FnMut(SlotKey, u32) -> Result<NativeBinding>,
) -> Result<()> {
    let recipe = stage.recipe();
    let (id, link) = selected_link(image, effect, stage)?;
    let user = compute_user_data(link.user)?;
    let (device, limits, atomic) = crate::vk_device::with_startup_device(|instance, physical, device| {
        // SAFETY: both arguments identify the same live startup Vulkan device.
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let flags = unsafe { instance.get_physical_device_format_properties(physical, vk::Format::R32_UINT) };
        Ok((device.clone(), limits, flags.optimal_tiling_features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE_ATOMIC)))
    })?;
    use crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline as prepared;
    // The base (default signature) pipeline joins the engine slots; the bound views then pick the variant.
    let base = prepared::compute(image, &device, recipe)?;
    let [abi] = base.stages.as_slice() else { bail!("Weathering compute pipeline is not single-stage") };
    ensure!(abi.set == 0 && base.sets.len() == 1 && abi.lowered.key.family == id.family
        && abi.lowered.key.ordinal == id.ordinal, "Weathering compute pipeline does not match CS 5-{}", id.ordinal);
    let joined = join_stages(&base, &[vk::ShaderStageFlags::COMPUTE], &user, &link.keys())?;
    ensure!(
        joined.push.len() <= 1 && joined.push.iter().all(|(_, offset, _)| *offset == 0),
        "compute push block is not a single range at offset 0"
    );
    let push: Vec<u8> = joined.push.into_iter().next().map(|(_, _, bytes)| bytes).unwrap_or_default();
    let mut plan = joined.plan;
    let mut slots = BTreeMap::new();
    for (key, target) in joined.slots {
        let SlotTarget::Descriptor { set, binding, ty, .. } = target else { continue };
        ensure!(set == 0 && slots.insert(binding, (key, ty)).is_none(), "duplicate or foreign Weathering descriptor binding {binding}");
    }
    ensure!(slots.keys().copied().eq(0..12) && abi.lowered.descriptors.len() == 14
        && base.immutable_sampler_count(0) == 2,
        "Weathering {recipe:?} reflected descriptor coverage changed");
    // Resolve every bound view first: they decide the lowered component types (AA3b,
    // VUID-vkCmdDispatch-format-07753). Resolution may itself borrow the frame to upload data.
    let mut resolved: BTreeMap<u32, NativeBinding> = BTreeMap::new();
    check_slots(id.ordinal, &slots, |binding, key, _ty| {
        // n1 supports slot 0 as stock does. A candidate in a table/class with a semantic
        // miss must not be interpreted as a native binding to slot 0.
        ensure!(key.slot != 0 || !link.misses.iter().any(|&(s, t, _)| s == key.stage && t == key.table),
            "Weathering CS 5-{} binding {binding} {key:?} has an unresolved semantic slot", id.ordinal);
        resolved.insert(binding, resolve(key, binding)?);
        Ok(())
    })?;
    let (pipeline, abi) = {
        let pipeline = select_variant(image, &device, effect, recipe, &base, &mut plan, &slots, &resolved)?;
        let abi = pipeline.stages.first().context("Weathering variant has no stage")?.lowered.clone();
        (pipeline, abi)
    };
    // Resolution may itself borrow the frame to upload data. Finish all independent
    // checks before borrowing a recording or writing any descriptors.
    let mut resources: Vec<(NativeBinding, ImageUse)> = Vec::new();
    let mut buffer_reads = Vec::new();
    let mut writes: Vec<(u32, vk::DescriptorType, NativeBinding)> = Vec::new();
    let mut image_access = BTreeMap::new();
    check_slots(id.ordinal, &slots, |binding, key, ty| {
        let planned = plan.bindings.iter().find(|b| b.slot == Some(key)).context("Weathering slot lost its reflected binding")?;
        let view = resolved.remove(&binding).context("Weathering binding was not resolved")?;
        validate_view(planned, &view, &limits).with_context(|| format!("bound {view:?}"))?;
        if stage == ComputeStage::Classify && binding == 11 {
            ensure!(atomic && planned.detail == BindingDetail::AtomicImageR32Uint, "Weathering classifier binding 11 lacks R32_UINT atomic support");
            driver::check_classifier_flags(image, [groups[0], groups[1]], &view)?;
        }
        if let NativeBinding::Image { image: handle, owner, role, usage, .. } = &view {
            let access = match ty {
                vk::DescriptorType::SAMPLED_IMAGE => ImageUse::ComputeSampled,
                vk::DescriptorType::STORAGE_IMAGE if planned.detail == BindingDetail::AtomicImageR32Uint => ImageUse::ComputeStorageReadWrite,
                vk::DescriptorType::STORAGE_IMAGE => ImageUse::ComputeStorageWrite,
                _ => bail!("{key:?}: {view:?} cannot back compute descriptor {ty:?}"),
            };
            // The shared tracker operates on whole images; do not leave different bindings
            // in incompatible layouts on the same underlying image.
            let mounted = immutable_sample(owner, *role, *usage, ty);
            if let Some(previous) = image_access.get(handle) {
                ensure!(*previous == (access, mounted), "Weathering binding {binding} aliases an incompatible image use");
            } else {
                if mounted {
                    ensure!(!chokes::partial_compute_views(image, [*handle])?.contains(&true),
                        "Weathering binding {binding} requires a complete dictionary upload");
                } else {
                    resources.push((view.clone(), access));
                }
                image_access.insert(*handle, (access, mounted));
            }
        } else if let NativeBinding::Buffer { owner, buffer, offset, range, .. } = &view {
            ensure!(abi.descriptors.iter().any(|d| d.binding == binding && !d.writable),
                "Weathering binding {binding} is not a read-only buffer");
            if *owner != "Weathering frame upload" {
                buffer_reads.push(vk::DescriptorBufferInfo::default().buffer(*buffer).offset(*offset).range(*range));
            }
        }
        writes.push((binding, ty, view));
        Ok(())
    })?;
    chokes::with_recording(image, &mut |rec| {
        ensure!(pipeline.on_device(rec.device), "Weathering recording device changed");
        let leases = writes.iter().map(|(_, _, view)| match view {
            NativeBinding::Image { lease, .. } | NativeBinding::Buffer { lease, .. } => lease.clone(),
        }).collect();
        let sizes: Vec<vk::DescriptorPoolSize> = [
            vk::DescriptorType::SAMPLED_IMAGE,
            vk::DescriptorType::STORAGE_IMAGE,
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::SAMPLER,
        ]
        .into_iter()
        .filter_map(|ty| {
            let count = if ty == vk::DescriptorType::SAMPLER {
                pipeline.immutable_sampler_count(0)
            } else {
                writes.iter().filter(|(_, t, _)| *t == ty).count() as u32
            };
            (count != 0).then(|| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(count))
        })
        .collect();
        let pool = unsafe {
            rec.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None)
        }?;
        let bindings = Arc::new(PoolLease { device: rec.device.clone(), pool, _pipeline: pipeline.clone(), _views: leases });
        let sets = unsafe {
            rec.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&pipeline.sets),
            )
        }?;
        let set = *sets.first().context("missing weathering compute descriptor set")?;
        let images: Vec<[vk::DescriptorImageInfo; 1]> = writes
            .iter()
            .map(|(_, ty, view)| match view {
                NativeBinding::Image { view, .. } => [vk::DescriptorImageInfo::default().image_view(*view).image_layout(
                    if *ty == vk::DescriptorType::STORAGE_IMAGE {
                        vk::ImageLayout::GENERAL
                    } else {
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                    },
                )],
                NativeBinding::Buffer { .. } => [vk::DescriptorImageInfo::default()],
            })
            .collect();
        let buffers: Vec<[vk::DescriptorBufferInfo; 1]> = writes
            .iter()
            .map(|(_, _, view)| match view {
                NativeBinding::Buffer { buffer, offset, range, .. } => {
                    [vk::DescriptorBufferInfo::default().buffer(*buffer).offset(*offset).range(*range)]
                }
                NativeBinding::Image { .. } => [vk::DescriptorBufferInfo::default()],
            })
            .collect();
        let updates: Vec<vk::WriteDescriptorSet<'_>> = writes
            .iter()
            .enumerate()
            .map(|(i, (binding, ty, view))| {
                let write = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(*binding).descriptor_type(*ty);
                match view {
                    NativeBinding::Image { .. } => write.image_info(&images[i]),
                    NativeBinding::Buffer { .. } => write.buffer_info(&buffers[i]),
                }
            })
            .collect();
        unsafe { rec.device.update_descriptor_sets(&updates, &[]) };
        let sets = [set];
        let record = ComputeRecord {
            pipeline: pipeline.clone(),
            dispatch: crate::startup_menu_emitters::DirectCompute {
                pipeline: pipeline.pipeline,
                layout: pipeline.layout,
                sets: &sets,
                push: &push,
                limits: limits.max_compute_work_group_count,
            },
            groups,
            frame: rec.frame,
            resources: &resources,
            buffer_reads: &buffer_reads,
            lease: bindings,
        };
        unsafe { weathering_pass::record_compute_stage(rec, image, &record, recipe) }
    })
    .with_context(|| format!("weathering {recipe:?} dispatch"))
}

struct PoolLease {
    device: ash::Device,
    pool: vk::DescriptorPool,
    _pipeline: Arc<Pipeline>,
    _views: Vec<Lease>,
}

impl Drop for PoolLease {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

// ------------------------------------------------------------------------------------ the cuts

fn groups_for(image: usize, ctx: usize, stage: ComputeStage) -> Result<[u32; 3]> {
    let _ = ctx;
    match stage {
        ComputeStage::Classify => {
            let (contract, _grid) = driver::TileContract::read(image)?;
            Ok(classifier_groups(contract.tiles))
        }
        ComputeStage::Accumulate => {
            let object = guest_u64(image + SHIFT + (*ACCUMULATE_OBJECT_CELL))?;
            ensure!(object != 0, "accumulate source object {ACCUMULATE_OBJECT_CELL:#010x} is null");
            let texture = guest_u64(object + 8)?;
            ensure!(texture != 0, "accumulate source object {object:#x} has no texture at +8");
            let width = u16::from_le_bytes(read::<2>(texture + 0x38)?);
            let height = u16::from_le_bytes(read::<2>(texture + 0x3A)?);
            let mip = (read::<1>(object + 0x12)?[0] >> 1) & 0xF;
            Ok(accumulate_groups(width, height, mip))
        }
    }
}

/// # Safety
/// `image` is the live title image, `ctx` the stock block's renderer context (guest `RBX` for the
/// accumulate window, `R14` for the classifier window).
unsafe fn compute_cut(image: usize, ctx: usize, effect: usize, stage: ComputeStage) -> Result<u32> {
    ensure!(image != 0 && ctx != 0, "missing compute image or context");
    let groups = groups_for(image, ctx, stage)?;
    record_stage(image, effect, stage, groups, |key, binding| slot_binding(image, ctx, stage, key, binding))?;
    // Stock sets byte [ctx+0x12124] = 1 right before the call (0633B0C9, 0633C152).
    unsafe { (ctx as *mut u8).add(0x12124).write(1) };
    Ok(DONE)
}

fn cut(image: usize, site: usize, ctx: usize, stage: ComputeStage, what: &str) -> u32 {
    let Ok(cell) = guest_u64(image + SHIFT + super::EFFECT_CELL) else {
        return STOCK;
    };
    if cell == 0 || super::skylinevice_row180_passtables_is_effect(image, cell) != 1 {
        return STOCK;
    }
    bridge(what, || {
        ensure!(
            site.wrapping_sub(image + SHIFT) == stage.site(),
            "{what} cut at {:#x} is not ELF {:#x}",
            site.wrapping_sub(image + SHIFT),
            stage.site()
        );
        unsafe { compute_cut(image, ctx, cell, stage) }
    })
}

/// Accumulate cut ABI `(image, site, ctx)`: 0 stock, 1 native -> join `0633B0F8`, 2 focused stop.
/// `ctx` is guest `RBX` (`0633AF84` stores through it).
///
/// # Safety
/// `site` is the guest address of the cut instruction.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_weathering_accumulate(image: usize, site: usize, ctx: usize) -> u32 {
    cut(image, site, ctx, ComputeStage::Accumulate, "accumulate dispatch")
}

#[path = "startup_weathering_tile_access.rs"]
mod tile_access;

/// 062FDC60 is also used by 0315EA39. Both callers discard RAX.
/// The block is installed in guest TLS -28 for the owning job scope.
fn track_tiles(image: usize) -> Result<u32> {
    use crate::native_geometry::{resource_access_entry::Declaration, transient_publish::RawMemory};
    use sv_prim::startup_resource_access::{Declared, Sink, declare_engine};
    let ctx = sv_frame::thread_render_state::current().unwrap_or_default();
    let declare = |d: Declaration| -> Result<()> {
        if !sv_frame::resource_access::declare_enabled() {
            return Ok(());
        }
        let recorded = chokes::try_with_recording(image, &mut |rec| {
            // SAFETY: publish read the registry id from this live backing and
            // the calling job still owns its views and render state.
            let result = unsafe {
                declare_engine(image, Sink::Record(rec), d.lane, d.a2, d.record, d.packed, d.kind)
            }?;
            ensure!(matches!(result, Declared::Recorded { .. }),
                "weathering access {d:?} unresolved: {result:?}");
            Ok(())
        })?;
        ensure!(recorded, "weathering access {d:?} without an active recording");
        Ok(())
    };
    tile_access::publish(&mut RawMemory(image), ctx, declare, |block, slot| {
        // The native C0 table never issues legacy references. A real legacy
        // release may append through +12180, absent from a native block.
        // SAFETY: the slot belongs to this thread's current block.
        let status = unsafe {
            crate::startup_slot_ref_release::skylinevice_finalize_texture_slot(block, slot, 0, block, slot)
        };
        ensure!(status == crate::startup_slot_ref_release::CONTINUE, "weathering C0 slot {slot} requires legacy retirement");
        Ok(())
    })?;
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| eprintln!("SkylineVice weathering 062FDC60 tile access published ctx={ctx:#x}"));
    Ok(DONE)
}

/// Classifier cut ABI `(image, site, ctx)`: 0 stock, 1 native -> join `0633C15F`, 2 focused stop.
/// `ctx` is guest `R14` (`0633C142` stores through it).
///
/// # Safety
/// `site` is the guest address of the cut instruction.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_weathering_classifier(image: usize, site: usize, ctx: usize) -> u32 {
    if site.wrapping_sub(image + SHIFT) == sv_core::sym!("WeatheringTileAccessEntry") as usize {
        return bridge("tile resource access 062FDC60", || track_tiles(image));
    }
    cut(image, site, ctx, ComputeStage::Classify, "classifier dispatch")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifier_samples_only_depth_from_depth_stencil_formats() {
        use vk::ImageAspectFlags as Aspect;
        for format in [vk::Format::D32_SFLOAT_S8_UINT, vk::Format::D24_UNORM_S8_UINT, vk::Format::D16_UNORM_S8_UINT] {
            assert!(float_view_format(format, Aspect::DEPTH));
            assert!(!float_view_format(format, Aspect::STENCIL));
            assert!(!float_view_format(format, Aspect::DEPTH | Aspect::STENCIL));
            assert!(!float_view_format(format, Aspect::COLOR));
        }
    }

    #[test]
    fn float_views_reject_integer_color_and_stencil() {
        use vk::ImageAspectFlags as Aspect;
        assert!(float_view_format(vk::Format::D32_SFLOAT, Aspect::DEPTH));
        assert!(float_view_format(vk::Format::R16_UNORM, Aspect::COLOR));
        assert!(!float_view_format(vk::Format::S8_UINT, Aspect::STENCIL));
        for format in [vk::Format::R16_UINT, vk::Format::R16_SINT, vk::Format::UNDEFINED] {
            assert!(!float_view_format(format, Aspect::COLOR));
            assert!(!float_view_format(format, Aspect::DEPTH));
        }
    }

    #[test]
    fn mounted_samples_never_admit_storage_or_mutable_aliases() {
        let owner = startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER;
        let sample = chokes::ImageRole::Sampled;
        let usage = vk::ImageUsageFlags::SAMPLED;
        let ty = vk::DescriptorType::SAMPLED_IMAGE;
        assert!(immutable_sample(owner, sample, usage, ty));
        assert!(!immutable_sample(owner, sample, usage, vk::DescriptorType::STORAGE_IMAGE));
        assert!(!immutable_sample(owner, sample, usage | vk::ImageUsageFlags::STORAGE, ty));
        assert!(!immutable_sample("texfamily", sample, usage, ty));
    }

    #[test]
    fn validates_later_bindings_after_independent_failures() {
        let key = SlotKey { stage: 1, table: Table::F, slot: 1, dword: 32 };
        let slots = BTreeMap::from([0, 1, 2, 3].map(|i| (i, (key, vk::DescriptorType::STORAGE_BUFFER))));
        let mut visited = Vec::new();
        let error = check_slots(3145, &slots, |binding, _, _| {
            visited.push(binding);
            match binding {
                0 => bail!("missing shadow"),
                2 => bail!("invalid view"),
                _ => Ok(()),
            }
        }).unwrap_err().to_string();
        assert_eq!(visited, [0, 1, 2, 3]);
        for expected in ["5-3145", "validated 2/4", "binding 0", "missing shadow", "binding 2", "invalid view"] {
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn accumulate_groups_follow_the_stock_shift_and_round() {
        // 0633B0D2..0633B0F0: (w >> mip) + 7 >> 3 per axis.
        assert_eq!(accumulate_groups(1920, 1080, 0), [240, 135, 1]);
        assert_eq!(accumulate_groups(1920, 1080, 1), [120, 68, 1]);
        assert_eq!(accumulate_groups(7, 1, 0), [1, 1, 1]);
        assert_eq!(accumulate_groups(8, 9, 0), [1, 2, 1]);
        // the mip field is four bits
        assert_eq!(accumulate_groups(256, 256, 0x1F), accumulate_groups(256, 256, 0xF));
    }

    #[test]
    fn classifier_is_one_group_per_tile() {
        assert_eq!(classifier_groups([60, 34]), [60, 34, 1]);
    }


    #[test]
    fn cut_windows_and_joins_are_distinct() {
        assert!(*ACCUMULATE_JOIN > *ACCUMULATE_SITE && *CLASSIFIER_JOIN > *CLASSIFIER_SITE);
        assert_eq!(ComputeStage::Accumulate.site(), (*ACCUMULATE_SITE));
        assert_eq!(ComputeStage::Classify.recipe(), Recipe::Classify);
    }

    // ---- AM: the bound views' component signature (AA3b) on the CS3146 mask and depth bindings ----

    fn desc(binding: u32, kind: DescKind, byte: u32) -> sv_shader::Descriptor {
        sv_shader::Descriptor {
            set: 0, binding, kind,
            source: sv_shader::ResourcePath { user_sgpr: 2, chain: vec![(0x10, false)], byte, dynamic: false },
            writable: false, detail: BindingDetail::Single,
        }
    }

    fn sampled(comp: Comp) -> DescKind {
        DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp }
    }

    /// B199/B200 (the two masks, declared Uint by the static hints) and B447 (declared Float).
    fn classifier_stage(masks: Comp, depth: Comp) -> sv_shader::Lowered {
        sv_shader::Lowered {
            stage: sv_shader::Stage::Compute,
            key: sv_shader::StageKey { family: 5, ordinal: 3146 },
            spirv: Vec::new(), workgroup: Some([16, 16, 1]), wave: sv_shader::WaveModel::Workgroup,
            required_subgroup_size: None,
            descriptors: vec![
                desc(4, sampled(masks), 0x7e0),
                desc(5, sampled(masks), 0x4c0),
                desc(9, sampled(depth), 0x7f0),
            ],
            push: Default::default(), vertex_inputs: vec![], vertex_fetches: vec![], inputs: vec![], outputs: vec![],
            uses_lds_dwords: 0, fingerprint: 0, notes: vec![], single_sample_contract: false,
            requires_fragment_quad_control: false,
        }
    }

    fn program(stage: &sv_shader::Lowered) -> StageProgram<'_> {
        StageProgram { flags: vk::ShaderStageFlags::COMPUTE, lowered: stage, vertex_tables: vec![], user_end: 0 }
    }

    fn texfamily(format: vk::Format) -> NativeBinding {
        use ash::vk::Handle;
        NativeBinding::Image {
            owner: "texfamily", role: chokes::ImageRole::Sampled,
            image: vk::Image::from_raw(1), view: vk::ImageView::from_raw(2), format,
            extent: vk::Extent3D { width: 4, height: 4, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            dimensions: (1, 1), clear: None, lease: Arc::new(()),
        }
    }

    fn views(plan: &BindPlan, masks: vk::Format, depth: vk::Format) -> Vec<binder::BoundView> {
        let of = |binding, format| binder::BoundView::of_native(binding, &texfamily(format)).expect("view");
        let planned: Vec<u32> = plan.bindings.iter().map(|b| b.binding).collect();
        assert_eq!(planned.len(), 3);
        vec![of(planned[0], masks), of(planned[1], masks), of(planned[2], depth)]
    }

    #[test]
    fn rgba8_uint_views_on_masks_and_depth_yield_a_uint_variant_that_passes_check_components() -> Result<()> {
        let base = classifier_stage(Comp::Uint, Comp::Float);
        let programs = [program(&base)];
        let mut plan = binder::plan(&PassUserData::default(), &[], &programs)?;
        let rgba = vk::Format::R8G8B8A8_UINT;
        let bound = views(&plan, rgba, rgba);
        // The masks already declare Uint; only the Float-declared B447 needs a hint.
        let comps = binder::component_signature(&plan, &programs, &bound)?;
        assert_eq!(comps.0.len(), 1);
        assert_eq!((comps.0[0].comp, comps.0[0].path.as_str()), (Comp::Uint, base.descriptors[2].source.key().as_str()));
        assert!(!comps.is_empty() && comps != binder::CompSignature::default());
        // The base declaration refuses the Float-declared binding until the variant is adopted.
        assert!(binder::check_components(&plan, &bound).is_err());
        let variant = classifier_stage(Comp::Uint, Comp::Uint);
        binder::specialize(&mut plan, &programs, &[program(&variant)])?;
        binder::check_components(&plan, &bound)?;
        for planned in &plan.bindings {
            let native = texfamily(rgba);
            validate_view(planned, &native, &vk::PhysicalDeviceLimits::default())?;
        }
        Ok(())
    }

    #[test]
    fn default_r16_uint_masks_and_float_depth_keep_the_base_pipeline_key() -> Result<()> {
        let base = classifier_stage(Comp::Uint, Comp::Float);
        let programs = [program(&base)];
        let plan = binder::plan(&PassUserData::default(), &[], &programs)?;
        let bound = views(&plan, vk::Format::R16_UINT, vk::Format::D32_SFLOAT);
        let comps = binder::component_signature(&plan, &programs, &bound)?;
        assert!(comps.is_empty());
        assert_eq!(comps, binder::CompSignature::default());
        binder::check_components(&plan, &bound)?;
        let mask = plan.bindings.iter().find(|b| b.binding == bound[0].binding).expect("mask binding");
        validate_view(mask, &texfamily(vk::Format::R16_UINT), &vk::PhysicalDeviceLimits::default())?;
        Ok(())
    }

    #[test]
    fn a_float_view_on_a_uint_mask_still_refuses() -> Result<()> {
        let base = classifier_stage(Comp::Uint, Comp::Float);
        let programs = [program(&base)];
        let plan = binder::plan(&PassUserData::default(), &[], &programs)?;
        let bound = views(&plan, vk::Format::R8G8B8A8_UNORM, vk::Format::D32_SFLOAT);
        // A Float view never produces a hint: the Uint declaration cannot be retyped to it.
        assert!(binder::component_signature(&plan, &programs, &bound)?.is_empty());
        let error = format!("{:#}", binder::check_components(&plan, &bound).unwrap_err());
        assert!(error.contains("component type refusal") && error.contains("R8G8B8A8_UNORM"), "{error}");
        let mask = plan.bindings.iter().find(|b| b.binding == bound[0].binding).expect("mask binding");
        assert!(validate_view(mask, &texfamily(vk::Format::R8G8B8A8_UNORM), &vk::PhysicalDeviceLimits::default()).is_err());
        Ok(())
    }

    #[test]
    fn integer_mask_views_must_be_color_aspect_of_the_declared_class() -> Result<()> {
        let base = classifier_stage(Comp::Sint, Comp::Float);
        let programs = [program(&base)];
        let plan = binder::plan(&PassUserData::default(), &[], &programs)?;
        let mask = plan.bindings.iter().find(|b| b.binding == views(&plan, vk::Format::R8_SINT, vk::Format::D32_SFLOAT)[0].binding).expect("mask");
        let limits = vk::PhysicalDeviceLimits::default();
        validate_view(mask, &texfamily(vk::Format::R8G8B8A8_SINT), &limits)?;
        assert!(validate_view(mask, &texfamily(vk::Format::R8G8B8A8_UINT), &limits).is_err());
        let mut stencil = texfamily(vk::Format::R8G8B8A8_SINT);
        if let NativeBinding::Image { range, .. } = &mut stencil {
            range.aspect_mask = vk::ImageAspectFlags::STENCIL;
        }
        assert!(validate_view(mask, &stencil, &limits).is_err());
        Ok(())
    }
}
