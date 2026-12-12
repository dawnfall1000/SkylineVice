//! Join each prepared job 65 shader to its placed meshlet view. The remaining
//! descriptors and user values are dependencies, not implied null bindings.
use super::depth_techniques::Packet;
use crate::native_geometry::{mesh_route, title_mem::TitleMemory};
use crate::startup_native_pass_slots::{NativePassLink, native_pass_link};
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_reader_draws::{SlotKey, SlotTarget, Table};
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

fn link(packet: &Packet, program: &mesh_route::Program, slot: u16) -> Result<Arc<Linked>> {
    let pass = &packet.plan;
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
    let (plan, meshlet_bindings) = (|| -> Result<_> {
        let user = PassUserData::from_link_bytes(link.user)?;
        let plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
        let matched = select(
            slot,
            &plan.slots,
            plan.bindings.iter().map(|b| (b.binding, b.stages, b.slot)),
        )?;
        Ok((plan, matched))
    })()
    .with_context(|| {
        format!(
            "{} pass {} link_misses={:?}",
            link.effect, link.ordinal, link.misses
        )
    })?;
    Ok(Arc::new(Linked {
        link,
        plan,
        slot,
        meshlet_bindings,
    }))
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
