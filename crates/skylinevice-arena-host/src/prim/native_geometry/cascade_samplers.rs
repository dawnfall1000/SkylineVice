//! PS 1-1418 uses a fixed sampler at USER[0]{0}+520h and a runtime
//! array in the same bank. The pipeline owns the array's count buffer.
use super::{BindPlan, DescriptorWrite, Packet, PassUserData, Source};
use crate::native_geometry::mesh_route::mesh_samplers;
use crate::startup_sv_pixel_binding::binder::{self, StageProgram};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_shader::BindingDetail;

const PIXEL: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
const FIXED_SLOT: u32 = 0x520 / 16;

fn claim(user: &PassUserData, plan: &mut BindPlan, pixel: StageProgram<'_>) -> Result<u32> {
    let key = pixel.lowered.key;
    ensure!(
        pixel.flags == PIXEL && (key.family, key.ordinal) == (1, 1418),
        "unexpected cascade sampler stage {key}"
    );
    let remap = &plan.stage(PIXEL)?.remap;
    let resolve = |local: u32| -> Result<_> {
        let mut mapped = remap.iter().filter(|&&(src, _)| src == local);
        let &(_, dst) = mapped.next().context("missing cascade sampler remap")?;
        ensure!(mapped.next().is_none(), "ambiguous sampler remap {local}");
        let b = plan
            .bindings
            .iter()
            .find(|b| b.binding == dst)
            .context("missing cascade sampler")?;
        ensure!(
            b.stages == PIXEL && b.slot.is_none() && b.immutable.is_none(),
            "unexpected cascade sampler owner at {dst}"
        );
        Ok(b)
    };
    let fixed = resolve(11)?.binding;
    let array = resolve(12)?;
    let count = resolve(15)?;
    // binder::global_sampler_bindings verifies the global chain, non-compare
    // use, and matching count. Check that the count follows the remapped array.
    ensure!(
        array.source == Source::GlobalSamplers
            && array.ty == vk::DescriptorType::SAMPLER
            && array.detail == (BindingDetail::RuntimeSamplerArray { entry_bytes: 16 })
            && count.source == Source::GlobalSamplerCount
            && count.ty == vk::DescriptorType::STORAGE_BUFFER
            && count.detail
                == (BindingDetail::RuntimeSamplerCount {
                    array_binding: array.binding
                }),
        "cascade sampler array or count differs from PS 1-1418"
    );
    let claims = mesh_samplers::claim(user, plan, &[pixel])?;
    ensure!(
        claims == [(fixed, FIXED_SLOT, false)],
        "unexpected fixed cascade samplers {claims:?}"
    );
    Ok(fixed)
}

pub(super) fn prepare(packet: &Packet, plan: &mut BindPlan) -> Result<Vec<DescriptorWrite>> {
    let linked = packet.linked.as_ref().context("missing cascade link")?;
    let user = PassUserData::from_link_bytes(linked.link.user)?;
    let program = packet.program.as_ref().context("missing cascade program")?;
    let pixel = program
        .pass
        .stages
        .iter()
        .find(|s| s.flags == PIXEL)
        .context("missing cascade pixel stage")?;
    let mut next = plan.clone();
    let binding = claim(&user, &mut next, pixel.program())?;
    let device = {
        let pool = crate::vk_device::lock_renderer_pool()?;
        pool.as_ref()
            .context("missing cascade renderer")?
            .device
            .clone()
    };
    // PS +260 reads only entry 82. An unpublished, unrelated slot must
    // not prevent this write. Dynamic array and count remain pipeline inputs.
    let writes =
        mesh_samplers::writes(packet.plan.image, &device, &[(binding, FIXED_SLOT, false)])?;
    *plan = next;
    Ok(writes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_shader::{DescKind, Descriptor, Lowered, ResourcePath, Stage, StageKey, WaveModel};

    #[test]
    fn remaps_only_fixed_sampler_and_checks_the_dynamic_count() -> Result<()> {
        let user = PassUserData {
            global: Some(0),
            ..Default::default()
        };
        let sampler = DescKind::Sampler { static_words: None };
        let descriptor = |binding, kind, detail, dynamic| Descriptor {
            binding,
            set: 0,
            kind,
            detail,
            source: ResourcePath {
                user_sgpr: 0,
                chain: vec![(0, true)],
                byte: if dynamic { 0 } else { 0x520 },
                dynamic,
            },
            writable: false,
        };
        let lowered = Lowered {
            stage: Stage::Pixel,
            key: StageKey {
                family: 1,
                ordinal: 1418,
            },
            spirv: vec![0x07230203, 0, 0, 0, 0],
            workgroup: None,
            wave: WaveModel::Subgroup,
            required_subgroup_size: None,
            descriptors: vec![
                descriptor(11, sampler.clone(), BindingDetail::Single, false),
                descriptor(
                    12,
                    sampler,
                    BindingDetail::RuntimeSamplerArray { entry_bytes: 16 },
                    true,
                ),
                descriptor(
                    15,
                    DescKind::StorageBuffer,
                    BindingDetail::RuntimeSamplerCount { array_binding: 12 },
                    true,
                ),
            ],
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
        };
        let pixel = || StageProgram {
            flags: PIXEL,
            lowered: &lowered,
            vertex_tables: vec![],
            user_end: 2,
        };
        let mut plan = binder::plan_with_inline(&user, &[], &[pixel()])?;
        let mut wrong = plan.clone();
        wrong.bindings[2].detail = BindingDetail::RuntimeSamplerCount { array_binding: 12 };
        assert!(claim(&user, &mut wrong, pixel()).is_err());
        assert_eq!(wrong.owner_claims, plan.owner_claims);
        assert_eq!(claim(&user, &mut plan, pixel())?, 0);
        assert!(plan.owner_claims.is_empty());
        assert_eq!(plan.bindings[1].source, Source::GlobalSamplers);
        assert_eq!(plan.bindings[2].source, Source::GlobalSamplerCount);
        Ok(())
    }
}
