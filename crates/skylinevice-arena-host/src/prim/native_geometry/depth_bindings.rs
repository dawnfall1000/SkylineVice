//! Join each prepared job 65 shader to its placed meshlet view. The remaining
//! descriptors and user values are dependencies, not implied null bindings.
#[path = "shadow_inputs.rs"]
mod shadow_inputs;
#[path = "shadow_record.rs"]
mod shadow_record;

use super::depth_techniques::Packet;
use crate::native_geometry::{
    mesh_route, model_pass::Bins, terrain_banks, title_mem::TitleMemory,
    world_material::MaterialPlan,
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_meshlet_resources::StartupMeshletBuffer;
use crate::startup_native_pass_slots::{NativePassLink, native_pass_link};
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_reader_draws::{DescriptorWrite, SlotKey, SlotTarget, Table};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, PassUserData};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
    sync::Arc,
};

/// Shared reflection only. The placed buffer lease belongs to the individual
/// packet's MeshInputs, even when two packets use the same pass.
pub(crate) struct Linked {
    pub(crate) link: Arc<NativePassLink>,
    pub(crate) plan: BindPlan,
    pub(crate) slot: u16,
    pub(crate) meshlet_bindings: Vec<u32>,
}

fn select(
    slot: u16,
    slots: &[(SlotKey, SlotTarget)],
    bindings: impl Iterator<Item = (u32, vk::ShaderStageFlags, Option<SlotKey>)>,
) -> Result<Vec<u32>> {
    let mut matched = Vec::new();
    for (number, flags, key) in bindings {
        let Some(key) = key else { continue };
        if flags.contains(vk::ShaderStageFlags::MESH_EXT)
            && key.table == Table::A
            && key.slot == slot
            && slots
                .iter()
                .any(|(k, target)| *k == key && *target != SlotTarget::Unused)
        {
            matched.push(number);
        }
    }
    ensure!(
        !matched.is_empty(),
        "mesh program does not consume table A slot {slot}"
    );
    Ok(matched)
}

fn linked_plan(
    pass: &MaterialPlan<Arc<EffectReadiness>>,
    program: &mesh_route::Program,
) -> Result<(Arc<NativePassLink>, BindPlan)> {
    let link = native_pass_link(pass.image, pass.pass)?.context("missing depth FXDB link")?;
    ensure!(
        link.effect == pass.name && link.ordinal == pass.pass_ordinal,
        "expected {} pass {}, linked {} pass {}",
        pass.name,
        pass.pass_ordinal,
        link.effect,
        link.ordinal
    );
    let programs: Vec<_> = program
        .pass
        .stages
        .iter()
        .map(|stage| stage.program())
        .collect();
    let plan = (|| -> Result<_> {
        let user = PassUserData::from_link_bytes(link.user)?;
        binder::plan_with_inline(&user, &link.keys(), &programs)
    })()
    .with_context(|| {
        format!(
            "{} pass {} link_misses={:?}",
            link.effect, link.ordinal, link.misses
        )
    })?;
    Ok((link, plan))
}

fn link(packet: &Packet, program: &mesh_route::Program, slot: u16) -> Result<Arc<Linked>> {
    let (link, plan) = linked_plan(&packet.plan, program)?;
    let meshlet_bindings = select(
        slot,
        &plan.slots,
        plan.bindings.iter().map(|b| (b.binding, b.stages, b.slot)),
    )
    .with_context(|| format!("{} pass {} link_misses={:?}", link.effect, link.ordinal, link.misses))?;
    Ok(Arc::new(Linked {
        link,
        plan,
        slot,
        meshlet_bindings,
    }))
}

/// VS5146 consumes two UINT bank views plus CS674's indirect records.
/// The selected output geometry is rechecked before declaring vertex reads.
pub(super) struct ShadowBins {
    pub(super) geometry: Option<usize>,
    pub(super) program: Arc<mesh_route::Program>,
    pub(super) link: Arc<NativePassLink>,
    pub(super) plan: BindPlan,
    pub(super) writes: Vec<DescriptorWrite>,
    pub(super) input_errors: Vec<String>,
    pub(super) frame: sv_frame::FrameGeneration,
    pub(super) command: vk::CommandBuffer,
    pub(super) indirect: Arc<StartupMeshletBuffer>,
    pub(super) commands: Vec<(u32, u64)>,
    /// USER11 is relative to the private material upload.
    pub(super) material_offset: Option<u32>,
    /// One push payload for each indirect command in the same order.
    pub(super) pushes: Vec<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>>,
}

impl ShadowBins {
    pub(super) fn describe(&self) -> String {
        let mut line = format!(
            "VS5146 frame={:?} command={:?} indirect={:?} words/offsets={:?} resolved={:?} remaining=[",
            self.frame, self.command, self.indirect.binding().buffer, self.commands,
            self.writes.iter().map(|w| w.binding).collect::<Vec<_>>(),
        );
        for b in &self.plan.bindings {
            if b.immutable.is_some() || self.writes.iter().any(|w| w.binding == b.binding) {
                continue;
            }
            let _ = write!(line, " {}:{:?}={:?}", b.binding, b.ty, b.slot);
        }
        let _ = write!(
            line, " ] material_offset={:?} pushes={} values={:?} zero={:?} claims={:?} misses={:?} errors={:?}",
            self.material_offset, self.pushes.len(),
            self.plan.value_dwords, self.program.pass.required_zero_user_bits,
            self.plan.owner_claims, self.link.misses, self.input_errors
        );
        line
    }
}

// 000AEA35 addresses 32-byte records. The native mesh indirect command
// occupies the three dwords at +16, relative to the leased bank's base.
fn shadow_commands(bins: Bins, base: u64, range: u64) -> Result<Vec<(u32, u64)>> {
    ensure!(base % 4 == 0, "unaligned indirect bank base {base}");
    bins.commands().map(|(word, offset)| {
        let end = offset.checked_add(12).context("mesh command end")?;
        ensure!(end <= range, "mesh command {offset}..{end} exceeds {range}");
        base.checked_add(end).context("mesh command address overflow")?;
        Ok((word, base + offset))
    }).collect()
}

fn material_writes(
    pass: &MaterialPlan<Arc<EffectReadiness>>,
    material: usize,
    program: &mesh_route::Program,
    plan: &mut BindPlan,
) -> Result<Vec<DescriptorWrite>> {
    use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS};
    use crate::startup_native_pass_slots::engine_semantic_id;
    let mem = ImageMemory::live()?;
    ensure!(pass.image.checked_add(PE_BIAS) == Some(mem.global(0))
        && material != 0 && mem.u64_at(material)? as usize == pass.effect,
        "shadow material publication changed");
    let stage = program.pass.mesh().program();
    ensure!(plan.value_dwords == [(stage.flags, 10), (stage.flags, 11)],
        "shadow bin and material scalar window changed");
    let layout = mesh_route::model_material::shadow_material::claim(
        plan, &stage, engine_semantic_id(pass.image, 0, 0x7b09_bd38),
    )?;
    let (record, images) = shadow_record::prepare(&pass.ops, |dest, id| {
        super::material_image(&mem, pass.image, material, pass.effect, dest, id, vk::ImageViewType::TYPE_2D)
    })?;
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: the live device owner supplies the matching physical handle.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    layout.writes(pass.image, plan, &limits, &record, images)
}

pub(super) fn shadow_bins(
    pass: &MaterialPlan<Arc<EffectReadiness>>,
    selector: u8,
    relative: u32,
    first: u32,
    blocks: u32,
    geometry: Result<usize>,
    material: usize,
) -> Result<ShadowBins> {
    let bins = Bins::new(first, blocks)?;
    let effect = pass.readiness.effect(pass.name).context("missing shadow effect")?;
    let selected = effect.pass(usize::from(selector), relative as usize)
        .context("missing shadow variation")?;
    ensure!(
        pass.name == "standard_uber_4lyr_dpm_dfm_dm_hbb"
            && effect.ordinal == 684 && pass.effect_ordinal == effect.ordinal
            && selected.ordinal == 23 && pass.pass_ordinal == selected.ordinal,
        "unverified shadow tessellation {} pass {}", pass.name, pass.pass_ordinal
    );
    let PassStages::Graphics { vertex, fragment: None, .. } = &selected.stages else {
        anyhow::bail!("expected mesh-only shadow pass");
    };
    let input = sv_shader::fxdb::pass_stage_input(&pass.readiness, &selected.stages, *vertex)?;
    ensure!(
        (vertex.family, vertex.ordinal) == (0, 5146)
            && sv_shader::fnv1a64(input.code) == 0xe2e0_84eb_a232_af10,
        "unverified shadow mesh stage {vertex:?}"
    );
    let (device, enabled) = super::depth_pipeline::renderer()?;
    let program = mesh_route::depth_program(device.handle(), enabled, pass, selector, relative, false)?;
    let (link, mut plan) = linked_plan(pass, &program)?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let (mut writes, strides) = terrain_banks::claim_shadow(pass.image, &mut plan, &program.pass)?;
    let selected_geometry = geometry.as_ref().ok().copied();
    let mut inputs = shadow_inputs::resolve(pass.image, geometry, &mut plan, &user);
    writes.extend(inputs.writes);
    // Claim removes the owner entries before registry publication is checked.
    // Commit those removals only with the complete set of sampler writes.
    let original_claims = plan.owner_claims.clone();
    let samplers = (|| -> Result<_> {
        let programs: Vec<_> = program.pass.stages.iter().map(|stage| stage.program()).collect();
        let fixed = mesh_route::mesh_samplers::claim(&user, &mut plan, &programs)?;
        mesh_route::mesh_samplers::writes(pass.image, &device, &fixed)
    })();
    match samplers {
        Ok(verified) => writes.extend(verified),
        Err(error) => {
            plan.owner_claims = original_claims;
            inputs.errors.push(format!("shadow fixed global samplers: {error:#}"));
        }
    }
    // Keep the original slot targets and owner claims on any partial failure.
    let mut candidate = plan.clone();
    let material_offset = match material_writes(pass, material, &program, &mut candidate) {
        Ok(material_writes) => {
            writes.extend(material_writes);
            plan = candidate;
            Some(0)
        }
        Err(error) => {
            inputs.errors.push(format!("shadow material: {error:#}"));
            None
        }
    };
    let mut lease = None;
    crate::native_mainview::services::with_job_recording(&mut |rec| {
        let frame = rec.key.context("missing shadow frame generation")?;
        ensure!(rec.device.handle() == device.handle() && rec.command != vk::CommandBuffer::null(),
            "shadow recording changed");
        let bank = crate::startup_compute_items::tessellation_indirect(
            pass.image, frame, rec.command, first, blocks,
        )?;
        lease = Some((frame, rec.command, bank));
        Ok(())
    })?;
    let (frame, command, indirect) = lease.context("missing shadow indirect lease")?;
    let binding = indirect.binding();
    ensure!(binding.buffer != vk::Buffer::null(), "null shadow indirect buffer");
    let commands = shadow_commands(bins, binding.offset, binding.range)?;
    let pushes = match material_offset {
        Some(offset) => commands.iter()
            .map(|&(word, _)| terrain_banks::shadow_push(&plan, word, offset, strides))
            .collect::<Result<Vec<_>>>()?,
        None => Vec::new(),
    };
    Ok(ShadowBins {
        geometry: selected_geometry,
        program, link, plan, writes, input_errors: inputs.errors,
        frame, command, indirect, commands, material_offset, pushes,
    })
}

#[derive(Default)]
struct Stage {
    matched: usize,
    failed: usize,
    first_error: Option<String>,
    examples: Vec<Arc<Linked>>,
}

#[derive(Default)]
pub(super) struct Summary {
    matched: usize,
    failed: usize,
    unique: usize,
    stages: BTreeMap<(u8, u32), Stage>,
}

pub(super) fn prepare(mem: &dyn TitleMemory, packets: &mut [Packet]) -> Summary {
    let mut summary = Summary::default();
    let mut cache = HashMap::new();
    let mut location = None;
    for packet in packets {
        packet.linked = None;
        let (Some(mesh), Some(program)) = (&packet.mesh, &packet.program) else {
            continue;
        };
        let id = mesh.vertex_stage;
        let stage = summary.stages.entry((id.family, id.ordinal)).or_default();
        // Programs stay pinned by the packets for this entire batch.
        let key = (packet.plan.image, packet.plan.pass, Arc::as_ptr(program));
        let result = cache.entry(key).or_insert_with(|| {
            match location.get_or_insert_with(|| mesh_route::meshlet_location(mem)) {
                Ok((slot, _)) => link(packet, program, *slot),
                Err(error) => Err(anyhow::anyhow!("{error:#}")),
            }
        });
        let result = result
            .as_ref()
            .map_err(|error| format!("{error:#}"))
            .and_then(|linked| {
                if matches!(&mesh.meshlet, NativeBinding::Buffer { .. }) {
                    Ok(linked)
                } else {
                    Err("placed meshlet is not a buffer".into())
                }
            });
        match result {
            Ok(linked) => {
                packet.linked = Some(linked.clone());
                summary.matched += 1;
                stage.matched += 1;
                if !stage
                    .examples
                    .iter()
                    .any(|known| Arc::ptr_eq(known, linked))
                {
                    stage.examples.push(linked.clone());
                }
            }
            Err(error) => {
                summary.failed += 1;
                stage.failed += 1;
                stage
                    .first_error
                    .get_or_insert_with(|| error.chars().take(640).collect());
            }
        }
    }
    summary.unique = cache.len();
    summary
}

impl Summary {
    pub(super) fn describe(&self) -> String {
        let mut line = format!(
            "matched={} failed={} unique_program_pass={} stages={}",
            self.matched,
            self.failed,
            self.unique,
            self.stages.len()
        );
        for ((family, ordinal), stage) in self.stages.iter().take(16) {
            let _ = write!(
                line,
                " stage={family}-{ordinal} matched={} failed={} links={}",
                stage.matched,
                stage.failed,
                stage.examples.len()
            );
            if let Some(error) = &stage.first_error {
                let _ = write!(line, " first_error({error})");
            }
            for linked in stage.examples.iter().take(4) {
                let plan = &linked.plan;
                let _ = write!(
                    line,
                    " {} pass={} A[{}]->{:?} values={:?} owners={:?} misses={:?}",
                    linked.link.effect,
                    linked.link.ordinal,
                    linked.slot,
                    linked.meshlet_bindings,
                    plan.value_dwords,
                    plan.owner_claims,
                    linked.link.misses
                );
                for stage in &plan.stages {
                    let _ = write!(line, " {:?} remap={:?}", stage.flags, stage.remap);
                }
                for b in &plan.bindings {
                    let _ = write!(
                        line,
                        " b{}({:?} {:?} {:?}",
                        b.binding, b.stages, b.ty, b.source
                    );
                    if let Some(k) = b.slot {
                        let _ = write!(
                            line,
                            " {:?}[{}] stage={} dword={}",
                            k.table, k.slot, k.stage, k.dword
                        );
                    }
                    line.push(')');
                }
            }
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn shadow_commands_respect_relative_ranges_and_global_offsets() -> Result<()> {
        let bins = Bins::new(1, 2)?;
        assert_eq!(shadow_commands(bins, 256, 92)?, [(6, 304), (0x20_000c, 336)]);
        assert!(shadow_commands(bins, 256, 91).is_err());
        assert!(shadow_commands(bins, 1, 96).is_err());
        assert!(shadow_commands(bins, u64::MAX - 83, 96).is_err());
        Ok(())
    }

    #[test]
    fn exact_mesh_slot_uses_active_table_a_and_relocated_numbers() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(mem.global(0x0e3d_036a), &0x105u16.to_le_bytes())?;
        let (slot, _) = mesh_route::meshlet_location(&mem)?;
        assert_eq!(slot, 0x41);
        let key = SlotKey {
            stage: 1,
            table: Table::A,
            slot,
            dword: 6,
        };
        let used = SlotTarget::ReadOnlyFrameRoot {
            binding: 3,
            ty: vk::DescriptorType::STORAGE_BUFFER,
        };
        let mesh = vk::ShaderStageFlags::MESH_EXT;
        let pixel = vk::ShaderStageFlags::FRAGMENT;
        let bindings = [
            (3, mesh | pixel, Some(key)),
            (8, mesh, Some(key)),
            (4, pixel, Some(key)),
        ];
        assert_eq!(select(slot, &[(key, used)], bindings.into_iter())?, [3, 8]);
        assert!(select(slot, &[(key, SlotTarget::Unused)], bindings.into_iter()).is_err());
        assert!(select(slot, &[(key, used)], [(4, pixel, Some(key))].into_iter()).is_err());
        for wrong in [
            SlotKey {
                table: Table::C,
                ..key
            },
            SlotKey {
                slot: slot + 1,
                ..key
            },
        ] {
            assert!(select(slot, &[(wrong, used)], [(3, mesh, Some(wrong))].into_iter()).is_err());
        }
        let other = SlotKey { dword: 8, ..key };
        assert!(select(slot, &[(other, used)], bindings.into_iter()).is_err());
        Ok(())
    }
}
