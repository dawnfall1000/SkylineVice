//! Job 65 direct depth pushes. The mounted stage must prove that USER[10]
//! only controls the list branch. No other scalar has a default value.
use super::{BindPlan, Packet};
use crate::native_geometry::mesh_draw;
use crate::startup_effect_readiness::{PassStages, StageId};
use anyhow::{Context, Result, ensure};
use ash::vk::{self, ShaderStageFlags as Flags};
use std::{collections::HashMap, sync::Arc};
use sv_shader::ngg::mesh_lower::IndirectSelection;

pub(super) type Push = Vec<(Flags, u32, Vec<u8>)>;

fn selector(
    selection: IndirectSelection,
    required: &[(u32, u32)],
    values: &[(Flags, u16)],
) -> Result<u16> {
    ensure!(
        (selection.user_dword, selection.mask) == (10, 1 << 28),
        "unexpected direct selector {selection:?}"
    );
    ensure!(
        required == [(selection.user_dword, selection.mask)],
        "mesh contract {required:?} differs from {selection:?}"
    );
    let index = u16::try_from(selection.user_dword)?;
    ensure!(
        values == [(Flags::MESH_EXT, index)],
        "expected only mesh USER[{index}], found {values:?}"
    );
    Ok(index)
}

fn direct_value(index: u16, stage: Flags, word: u16) -> Option<u32> {
    (stage == Flags::MESH_EXT && word == index).then_some(0)
}

fn validate_base(
    bytes: &[u8],
    layout: &sv_shader::PushLayout,
    required: &[(u32, u32)],
) -> Result<()> {
    ensure!(bytes.len() % 4 == 0, "unaligned mesh push bytes");
    let mut words: Vec<u32> = bytes
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect();
    let packed = mesh_draw::apply_push_contract(&mut words, layout, required, 0)?;
    ensure!(
        packed.cleared.is_empty(),
        "mesh push selected an indirect list"
    );
    ensure!(
        packed
            .words
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .eq(bytes.iter().copied()),
        "initial meshlet base must be zero"
    );
    Ok(())
}

fn mounted(packet: &Packet) -> Result<(&PassStages, StageId)> {
    let mesh = packet.mesh.as_ref().context("missing depth mesh")?;
    ensure!(
        mesh.visibility == 0,
        "visibility mode {} has no direct selector",
        mesh.visibility
    );
    let material = &packet.plan;
    let ready = &material.readiness;
    let effect = ready
        .effect(material.name)
        .filter(|e| e.ordinal == material.effect_ordinal)
        .context("depth push effect changed")?;
    let pass = effect
        .passes
        .get(material.pass_ordinal)
        .filter(|p| p.ordinal == material.pass_ordinal)
        .context("depth push pass changed")?;
    ensure!(
        matches!(&pass.stages,PassStages::Graphics{vertex,fragment,..} if *vertex==mesh.vertex_stage && *fragment==mesh.fragment_stage),
        "depth push stage identity changed"
    );
    Ok((&pass.stages, mesh.vertex_stage))
}

fn validate_push(push: &Push, layout: &sv_shader::PushLayout, required: &[(u32, u32)]) -> Result<()> {
    let mut blocks = push
        .iter()
        .filter(|(stage, _, _)| *stage == Flags::MESH_EXT);
    let (_, _, bytes) = blocks.next().context("missing mesh push")?;
    ensure!(blocks.next().is_none(), "duplicate mesh push");
    validate_base(bytes, layout, required)
}

fn material_words(
    selection: IndirectSelection,
    required: &[(u32, u32)],
    values: &[(Flags, u16)],
    binding: u32,
    relative: (u32, u32),
) -> Result<()> {
    ensure!(
        values == [(Flags::MESH_EXT, 10), (Flags::MESH_EXT, 11)],
        "unexpected material scalar inputs {values:?}"
    );
    selector(selection, required, &values[..1])?;
    ensure!(
        binding == 7 && relative == (11, 0),
        "unexpected material binding {binding} or relative offset {relative:?}"
    );
    Ok(())
}

/// Binding 7 starts at the uploaded record, so s45 is relative to that
/// descriptor. Recheck the packet's lease on each draw, outside the cache.
pub(super) fn material(packet: &Packet, plan: &BindPlan) -> Result<Push> {
    let (stages, vertex) = mounted(packet)?;
    let program = packet.program.as_ref().context("missing material mesh program")?;
    let input = sv_shader::fxdb::pass_stage_input(&packet.plan.readiness, stages, vertex)?;
    let selection = sv_shader::ngg::direct_material_selector(&input)?
        .context("unproved material depth mesh selector")?;
    let required = &program.pass.required_zero_user_bits;
    let record = packet.binding.as_ref().context("missing material upload")?;
    let (binding, info, relative) = record.mesh_inputs();
    material_words(selection, required, &plan.value_dwords, binding, relative)?;
    let slice = record.slice();
    ensure!(
        info.buffer != vk::Buffer::null() && info.buffer == slice.buffer
            && info.offset == slice.offset && info.range == 80 && info.range == slice.range,
        "material descriptor does not cover the retained record"
    );
    let remap = &plan.stage(Flags::MESH_EXT)?.remap;
    let (_, relocated) = remap.iter().find(|(source, _)| *source == binding)
        .context("missing material mesh binding 7")?;
    ensure!(
        plan.bindings.iter().any(|b| b.binding == *relocated
            && b.stages.contains(Flags::MESH_EXT) && b.ty == vk::DescriptorType::STORAGE_BUFFER),
        "material mesh binding 7 has no storage descriptor"
    );
    let push = plan.push(|stage, word| {
        if stage == Flags::MESH_EXT && u32::from(word) == relative.0 {
            Some(relative.1)
        } else {
            direct_value(10, stage, word)
        }
    })?;
    validate_push(&push, &program.pass.mesh().lowered.push, required)?;
    Ok(push)
}

// The packet batch retains each Arc through this cache's lifetime. Inline
// descriptor leases vary per packet but cannot alter the stage push layout.
#[derive(Default)]
pub(super) struct Cache {
    entries: HashMap<(usize, usize, usize, usize), (Push, u16)>,
}

impl Cache {
    pub(super) fn initial(&mut self, packet: &Packet, plan: &BindPlan) -> Result<(Push, u16)> {
        let (stages, vertex) = mounted(packet)?;
        let program = packet.program.as_ref().context("missing mesh program")?;
        let linked = packet.linked.as_ref().context("missing mesh link")?;
        let material = &packet.plan;
        let ready = &material.readiness;
        let key = (
            Arc::as_ptr(program).addr(),
            Arc::as_ptr(linked).addr(),
            Arc::as_ptr(ready).addr(),
            material.pass,
        );
        if let Some(result) = self.entries.get(&key) {
            return Ok(result.clone());
        }
        let input = sv_shader::fxdb::pass_stage_input(ready, stages, vertex)?;
        let selection = sv_shader::ngg::direct_selector_only(&input)?
            .context("unproved direct depth mesh selector")?;
        let required = &program.pass.required_zero_user_bits;
        let index = selector(selection, required, &plan.value_dwords)?;
        let push = plan.push(|stage, word| direct_value(index, stage, word))?;
        validate_push(&push, &program.pass.mesh().lowered.push, required)?;
        self.entries.insert(key, (push.clone(), index));
        Ok((push, index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_requires_selector_and_record_relative_word() -> Result<()> {
        let proof = IndirectSelection { user_dword: 10, mask: 1 << 28, branch_pc: 0x7c };
        let required = [(10, 1 << 28)];
        let values = [(Flags::MESH_EXT, 10), (Flags::MESH_EXT, 11)];
        material_words(proof, &required, &values, 7, (11, 0))?;
        assert!(material_words(proof, &required, &values[..1], 7, (11, 0)).is_err());
        assert!(material_words(proof, &required, &values, 6, (11, 0)).is_err());
        assert!(material_words(proof, &required, &values, 7, (11, 80)).is_err());
        assert!(material_words(proof, &required, &values, 7, (10, 0)).is_err());
        assert!(material_words(proof, &[], &values, 7, (11, 0)).is_err());
        let other = [values[0], (Flags::FRAGMENT, 11)];
        assert!(material_words(proof, &required, &other, 7, (11, 0)).is_err());
        Ok(())
    }

    #[test]
    fn only_proven_direct_word_gets_a_value() -> Result<()> {
        let proof = IndirectSelection {
            user_dword: 10,
            mask: 1 << 28,
            branch_pc: 0x7c,
        };
        let required = [(10, 1 << 28)];
        let values = [(Flags::MESH_EXT, 10)];
        let index = selector(proof, &required, &values)?;
        assert_eq!(direct_value(index, Flags::MESH_EXT, 10), Some(0));
        assert_eq!(direct_value(index, Flags::FRAGMENT, 10), None);
        assert_eq!(direct_value(index, Flags::MESH_EXT, 11), None);
        assert!(selector(proof, &[(10, 1 << 27)], &values).is_err());
        assert!(selector(proof, &required, &[values[0], (Flags::MESH_EXT, 11)]).is_err());
        assert!(selector(proof, &required, &[(Flags::FRAGMENT, 10)]).is_err());
        assert!(
            selector(
                IndirectSelection {
                    user_dword: 9,
                    ..proof
                },
                &required,
                &values
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn initial_push_has_direct_selector_and_zero_range_base() -> Result<()> {
        let layout = sv_shader::PushLayout {
            dwords: 12,
            fields: vec![
                sv_shader::PushField {
                    name: "user".into(),
                    at: 0,
                    dwords: 11,
                },
                sv_shader::PushField {
                    name: sv_shader::ngg::MESHLET_BASE_FIELD.into(),
                    at: 11,
                    dwords: 1,
                },
            ],
        };
        let required = [(10, 1 << 28)];
        let mut bytes = [0; 48];
        validate_base(&bytes, &layout, &required)?;
        bytes[43] = 0x10;
        assert!(validate_base(&bytes, &layout, &required).is_err());
        bytes[43] = 0;
        bytes[44] = 1;
        assert!(validate_base(&bytes, &layout, &required).is_err());
        assert!(validate_base(&bytes[..44], &layout, &required).is_err());
        Ok(())
    }
}
