//! PS2489 loads the global bank at PC474 and slot 66 at PC480. PC510 is
//! an ordinary sample even though another binding in this shader uses Dref.
use crate::startup_reader_draws::{DescriptorResource, DescriptorWrite, SlotTarget};
use crate::startup_state_registry as state;
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, PassUserData, Source, StageProgram};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use sv_shader::{BindingDetail, DescKind, Descriptor};

fn unique<T>(mut iter: impl Iterator<Item = T>) -> Option<T> {
    let first = iter.next()?;
    iter.next().is_none().then_some(first)
}

fn destination(
    plan: &BindPlan,
    flags: vk::ShaderStageFlags,
    d: &Descriptor,
) -> Result<(u32, usize)> {
    let stage = unique(plan.stages.iter().filter(|s| s.flags == flags))
        .context("missing or duplicate sampler stage")?;
    let &(_, binding) = unique(stage.remap.iter().filter(|(src, _)| *src == d.binding))
        .context("missing or duplicate sampler relocation")?;
    let b = unique(plan.bindings.iter().filter(|b| b.binding == binding))
        .context("missing or duplicate sampler binding")?;
    ensure!(
        b.ty == vk::DescriptorType::SAMPLER
            && b.stages == flags
            && b.slot.is_none()
            && b.immutable.is_none()
            && b.kind == d.kind
            && b.detail == d.detail
            && unique(
                plan.stages
                    .iter()
                    .flat_map(|s| &s.remap)
                    .filter(|(_, dst)| *dst == binding)
            )
            .is_some()
            && !plan.slots.iter().any(|(_, target)| matches!(target,
                SlotTarget::Descriptor { set: 0, binding: dst, .. }
                | SlotTarget::ReadOnlyFrameRoot { binding: dst, .. } if *dst == binding
            )),
        "invalid or shared mesh sampler destination {binding}"
    );
    let Source::Owner(what) = &b.source else {
        anyhow::bail!("mesh sampler binding {binding} already served");
    };
    ensure!(
        binder::classify(d).map_err(anyhow::Error::msg)? == b.source,
        "mesh sampler binding {binding} has a different source"
    );
    // plan_impl labels claims with the original stage-local binding.
    let prefix = format!("binding {}: ", d.binding);
    let (index, (_, claim)) = unique(
        plan.owner_claims
            .iter()
            .enumerate()
            .filter(|(_, (stage, text))| *stage == flags && text.starts_with(&prefix)),
    )
    .context("missing or ambiguous mesh sampler claim")?;
    ensure!(
        claim.strip_prefix(&prefix) == Some(what.as_str()),
        "wrong mesh sampler claim {claim}"
    );
    Ok((binding, index))
}

pub(in crate::native_geometry) fn claim(
    user: &PassUserData,
    plan: &mut BindPlan,
    programs: &[StageProgram<'_>],
) -> Result<Vec<(u32, u32, bool)>> {
    let mut claims = Vec::new();
    if user.global != Some(0) || user.block_owner(0).is_some() {
        return Ok(claims);
    }
    let mut indices = Vec::new();
    for program in programs {
        for d in &program.lowered.descriptors {
            let path = &d.source;
            if !matches!(d.kind, DescKind::Sampler { static_words: None })
                || path.dynamic
                || path.user_sgpr != 0
                || path.chain != [(0, true)]
            {
                continue;
            }
            ensure!(
                d.set == 0
                    && !d.writable
                    && matches!(
                        d.detail,
                        BindingDetail::Single | BindingDetail::ComparisonSampler
                    )
                    && path.byte % 16 == 0
                    && path.byte / 16 < state::SAMPLER_SLOTS,
                "invalid fixed mesh sampler {d:?}"
            );
            let (binding, index) = destination(plan, program.flags, d)?;
            ensure!(
                !indices.contains(&index),
                "duplicate sampler claim for binding {binding}"
            );
            indices.push(index);
            claims.push((
                binding,
                path.byte / 16,
                d.detail == BindingDetail::ComparisonSampler,
            ));
        }
    }
    // Preserve all claims if even one relocation or sampler contract failed.
    indices.sort_unstable();
    for i in indices.into_iter().rev() {
        plan.owner_claims.remove(i);
    }
    Ok(claims)
}

pub(in crate::native_geometry) fn writes(
    image: usize,
    device: &Device,
    claims: &[(u32, u32, bool)],
) -> Result<Vec<DescriptorWrite>> {
    if claims.is_empty() {
        return Ok(Vec::new());
    }
    let (_, caps) = binder::sampler_device(device)?;
    claims
        .iter()
        .map(|&(binding, slot, compare)| {
            let sampler = state::sampler_for_slot(device, &caps, image, slot, compare)?
                .with_context(|| {
                    format!("unpublished mesh sampler {slot} for binding {binding}")
                })?;
            ensure!(sampler != vk::Sampler::null(), "null mesh sampler {slot}");
            Ok(DescriptorWrite {
                set: 0,
                binding,
                ty: vk::DescriptorType::SAMPLER,
                sampler,
                // The state registry retains the Vulkan object until idle teardown.
                resource: DescriptorResource::Sampler(Arc::new(sampler)),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_shader::{Lowered, ResourcePath, Stage, StageKey, WaveModel};

    fn sampler(binding: u32) -> Descriptor {
        Descriptor {
            binding,
            set: 0,
            kind: DescKind::Sampler { static_words: None },
            detail: BindingDetail::Single,
            source: ResourcePath {
                user_sgpr: 0,
                chain: vec![(0, true)],
                byte: 0x420,
                dynamic: false,
            },
            writable: false,
        }
    }

    fn fixture(descriptors: Vec<Descriptor>) -> Lowered {
        Lowered {
            stage: Stage::Pixel,
            key: StageKey {
                family: 1,
                ordinal: 2489,
            },
            spirv: vec![],
            workgroup: None,
            wave: WaveModel::Subgroup,
            required_subgroup_size: None,
            descriptors,
            push: Default::default(),
            vertex_inputs: vec![],
            vertex_fetches: vec![],
            inputs: vec![],
            outputs: vec![],
            uses_lds_dwords: 0,
            fingerprint: 0,
            notes: vec![],
            single_sample_contract: false,
            requires_fragment_quad_control: false,
        }
    }

    fn setup(stage: &Lowered) -> Result<(PassUserData, BindPlan, [StageProgram<'_>; 1])> {
        let programs = [StageProgram {
            flags: vk::ShaderStageFlags::FRAGMENT,
            lowered: stage,
            vertex_tables: vec![],
            user_end: 2,
        }];
        let user = PassUserData {
            global: Some(0),
            ..Default::default()
        };
        Ok((
            user,
            binder::plan_with_inline(&user, &[], &programs)?,
            programs,
        ))
    }

    #[test]
    fn comparison_is_per_binding_and_owner_removal_is_exact() -> Result<()> {
        let mut comparison = sampler(2);
        comparison.detail = BindingDetail::ComparisonSampler;
        let mut immutable = sampler(8);
        immutable.kind = DescKind::Sampler {
            static_words: Some([0; 4]),
        };
        let mut dynamic = sampler(9);
        dynamic.source.dynamic = true;
        let mut other = sampler(11);
        other.source.chain = vec![(0, false)];
        let stage = fixture(vec![comparison, immutable, dynamic, other, sampler(12)]);
        let (user, mut plan, programs) = setup(&stage)?;
        let mut expected = plan.clone();
        expected.owner_claims = expected.owner_claims[1..3].to_vec();
        assert_eq!(
            claim(&user, &mut plan, &programs)?,
            [(0, 66, true), (4, 66, false)]
        );
        assert_eq!(plan, expected);
        Ok(())
    }

    #[test]
    fn missing_global_or_table_collision_keeps_owner() -> Result<()> {
        let stage = fixture(vec![sampler(12)]);
        let (mut user, mut plan, programs) = setup(&stage)?;
        let before = plan.clone();
        user.global = None;
        assert!(claim(&user, &mut plan, &programs)?.is_empty());
        user.global = Some(0);
        user.tables[2] = Some(0);
        assert!(claim(&user, &mut plan, &programs)?.is_empty());
        assert_eq!(plan, before);
        Ok(())
    }

    #[test]
    fn invalid_contract_does_not_consume_earlier_claims() -> Result<()> {
        let mut bad = sampler(13);
        for i in 0..4 {
            match i {
                0 => bad.source.byte = 0x421,
                1 => bad.source.byte = state::SAMPLER_SLOTS * 16,
                2 => {
                    bad = sampler(13);
                    bad.writable = true;
                }
                _ => {
                    bad = sampler(13);
                    bad.detail = BindingDetail::AtomicImageR32Uint;
                }
            }
            let stage = fixture(vec![sampler(12), bad.clone()]);
            let (user, mut plan, programs) = setup(&stage)?;
            let before = plan.clone();
            assert!(claim(&user, &mut plan, &programs).is_err());
            assert_eq!(plan, before);
        }
        Ok(())
    }

    #[test]
    fn ambiguous_or_missing_owner_and_relocation_are_refused() -> Result<()> {
        let stage = fixture(vec![sampler(12), sampler(13)]);
        let (user, plan, programs) = setup(&stage)?;
        for i in 0..5 {
            let mut bad = plan.clone();
            match i {
                0 => bad.owner_claims.truncate(1),
                1 => bad.owner_claims.push(plan.owner_claims[1].clone()),
                2 => bad.stages[0].remap.push((13, 1)),
                3 => bad.stages[0].remap.push((14, 1)),
                _ => bad.bindings.push(plan.bindings[1].clone()),
            }
            let before = bad.clone();
            assert!(claim(&user, &mut bad, &programs).is_err());
            assert_eq!(bad, before);
        }
        Ok(())
    }
}
