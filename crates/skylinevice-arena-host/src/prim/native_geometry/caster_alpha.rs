//! PS1984 reads its material at USER[9] from A150. The caller has separated
//! this pixel record from the mesh queue that shares the original slot.
use super::{
    BindPlan, DescriptorResource, DescriptorWrite, NativeBinding, Packet, PassUserData, Source,
    TitleMemory, material_image,
};
use crate::native_geometry::{
    mesh_route::{mesh_samplers, model_material, proxy_bank},
    world_material::MaterialOp,
};
use crate::startup_effect_readiness::PassStages;
use crate::startup_native_pass_slots::linked_scalar_window;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

const PIXEL: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;

fn verify(packet: &Packet) -> Result<PassUserData> {
    let plan = &packet.plan;
    let linked = &packet
        .linked
        .as_ref()
        .context("missing alpha pass link")?
        .link;
    let entry = plan
        .readiness
        .effect(plan.name)
        .context("missing mounted alpha effect")?;
    let pass = entry
        .pass(packet.selector as usize, packet.relative as usize)
        .context("missing mounted alpha pass")?;
    ensure!(
        plan.name == "prop_batch"
            && plan.pass_ordinal == 35
            && entry.ordinal == plan.effect_ordinal
            && pass.ordinal == plan.pass_ordinal
            && linked.effect == plan.name
            && linked.ordinal == plan.pass_ordinal,
        "unexpected alpha caster {} pass {}",
        plan.name,
        plan.pass_ordinal
    );
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = &pass.stages
    else {
        bail!("missing prop alpha mesh or pixel stage")
    };
    for (stage, expected) in [
        (*vertex, (0, 1850, 0x758f_5572_d4d6_10e1u64)),
        (*pixel, (1, 1984, 0x6548_1def_4090_dcf1)),
    ] {
        let input = sv_shader::fxdb::pass_stage_input(&plan.readiness, &pass.stages, stage)?;
        let actual = (stage.family, stage.ordinal, sv_shader::fnv1a64(input.code));
        ensure!(
            actual == expected,
            "unserved alpha caster program {actual:x?}"
        );
    }
    let user = PassUserData::from_link_bytes(linked.user)?;
    ensure!(
        linked_scalar_window(&linked.user) == Some((8, 2)) && user.block_owner(2) == Some(0),
        "unexpected alpha caster scalar window {:?}",
        linked.user
    );
    Ok(user)
}

fn private_record(ops: &[MaterialOp]) -> Result<(u32, Vec<u8>)> {
    let mut scalars = ops.iter().filter_map(|op| match op {
        MaterialOp::PendingScalar { id, bytes, .. } => Some((*id, bytes)),
        _ => None,
    });
    let (id, bytes) = scalars.next().context("missing alpha scalar")?;
    ensure!(
        id == 1 && scalars.next().is_none(),
        "expected one alpha scalar with id 1"
    );
    // PC10 reads only the first dword. PC1C and PC38 use it as a T32 index.
    let mut row = bytes.clone();
    let first = row.get_mut(..4).context("short alpha scalar")?;
    let heap = u32::from_le_bytes((&*first).try_into()?);
    first.fill(0);
    Ok((heap, row))
}

pub(in crate::native_geometry::depth_lists) fn prepare(
    m: &dyn TitleMemory,
    packet: &Packet,
    plan: &mut BindPlan,
    record: u32,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<Vec<DescriptorWrite>> {
    let user = verify(packet)?;
    let (heap, row) = private_record(&packet.plan.ops)?;
    let image = packet.plan.image;
    let texture = material_image(
        m,
        image,
        packet.item.material,
        packet.plan.effect,
        0,
        heap,
        vk::ImageViewType::TYPE_2D,
    )
    .with_context(|| format!("alpha caster T32 {heap:#x}"))?;
    ensure!(
        matches!(texture, NativeBinding::Image { .. }),
        "alpha T32 is not an image"
    );

    let mut next = plan.clone();
    let (array, count) =
        model_material::claim_bank(&mut next, PIXEL, 3, 5, sv_shader::ImageDim::D2, false)?;
    next.bindings
        .iter_mut()
        .find(|b| b.binding == array)
        .context("missing alpha image bank")?
        .source = Source::CascadePixelImages(1);
    let pixel = packet
        .program
        .as_ref()
        .context("missing alpha caster program")?
        .pass
        .stages
        .iter()
        .find(|s| s.flags == PIXEL)
        .context("missing alpha pixel program")?;
    let claims = mesh_samplers::claim(&user, &mut next, &[pixel.program()])?;
    // PC30 selects the fixed 16-byte sampler at +430h.
    ensure!(
        matches!(claims.as_slice(), [(_, 67, false)]),
        "alpha caster sampler {claims:?}"
    );
    let device = {
        let pool = crate::vk_device::lock_renderer_pool()?;
        pool.as_ref()
            .context("missing alpha caster renderer")?
            .device
            .clone()
    };
    let mut writes = mesh_samplers::writes(image, &device, &claims)?;
    for (binding, bytes) in [(record, row.as_slice()), (count, &1u32.to_le_bytes()[..])] {
        writes.push(DescriptorWrite {
            set: 0,
            binding,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(proxy_bank::metadata(image, bytes, limits)?),
        });
    }
    writes.push(DescriptorWrite {
        set: 0,
        binding: array,
        ty: vk::DescriptorType::SAMPLED_IMAGE,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::ImageArray(vec![texture].into()),
    });
    *plan = next;
    Ok(writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(id: u8, bytes: &[u8]) -> MaterialOp {
        MaterialOp::PendingScalar {
            id,
            record: 1,
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn remap_preserves_material_and_every_trailing_byte() -> Result<()> {
        let bytes = [0x34, 0x12, 0x56, 0x78, 5, 6, 7, 8];
        let ops = [scalar(1, &bytes)];
        let (heap, row) = private_record(&ops)?;
        assert_eq!(heap, 0x78561234);
        assert_eq!(row, [0, 0, 0, 0, 5, 6, 7, 8]);
        assert_eq!(ops[0], scalar(1, &bytes));
        Ok(())
    }

    #[test]
    fn remap_rejects_missing_ambiguous_or_short_records() {
        assert!(private_record(&[]).is_err());
        assert!(private_record(&[scalar(0, &[0; 4])]).is_err());
        assert!(private_record(&[scalar(1, &[0; 3])]).is_err());
        assert!(private_record(&[scalar(1, &[0; 4]), scalar(1, &[0; 4])]).is_err());
    }
}
