//! PS1984 and PS6423 read A150 at USER[9] and USER[11] respectively. The caller has separated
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

// The same pass is shared by standard, vehicle-clip and camera-facing
// effects. Their material publication and fixed state remain effect-local.
pub(super) fn tree_pair(pass: usize, mesh: u32, pixel: Option<u32>) -> bool {
    matches!((pass, mesh, pixel), (26, 6401 | 6471, Some(6423)) | (22, 6441, Some(6390)) | (26, 6442, Some(6391)))
}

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
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = &pass.stages
    else {
        bail!("missing caster alpha mesh or pixel stage")
    };
    let (mesh_key, pixel_key, scalar) = match (plan.name, plan.pass_ordinal) {
        // PS203 PC10 reads USER[9]. PC30 selects the +430h sampler.
        ("standard_inst_dynamictint", 19) => (
            (0, 112, 0x9777_d55c_899a_8548u64),
            (1, 203, 0xf414_238a_fad0_fc79u64),
            8,
        ),
        ("grass_batch_wind", 9) => (
            (0, 484, 0x4ab8_a4fe_7fee_753eu64),
            (1, 490, 0x8d48_a7c0_3915_b965u64),
            10,
        ),
        ("standard_fur_ground", 33) => (
            (0, 4643, 0xfb30_22de_6329_608au64),
            (1, 177, 0xd2b3_1409_b953_7fe8u64),
            8,
        ),
        ("standard", 35) => (
            (0, 2679, 0x718c_64d0_e8ec_d9b3u64),
            (1, 2971, 0x98e3_25c3_d0d0_50aeu64),
            10,
        ),
        ("prop_batch", 39) => (
            (0, 1852, 0xa318_95d4_7815_6bfbu64),
            (1, 1986, 0xea4f_44a7_e67f_76cau64),
            8,
        ),
        ("trees_standard", 26) if vertex.ordinal == 6442 => (
            (0, 6442, 0xe75e_86e8_2edf_2a76u64),
            (1, 6391, 0x5cc0_c16e_4a9a_a6dcu64),
            10,
        ),
        ("trees_standard", 22) => (
            (0, 6441, 0x2fd6_8b68_42dc_074bu64),
            (1, 6390, 0xe915_4eb7_a8df_258fu64),
            10,
        ),
        ("prop_batch", 35) => (
            (0, 1850, 0x758f_5572_d4d6_10e1u64),
            (1, 1984, 0x6548_1def_4090_dcf1u64),
            8,
        ),
        (_, pass) if tree_pair(pass, vertex.ordinal, Some(pixel.ordinal)) => (
            (0, vertex.ordinal, 0x44de_197f_8e4e_c60c),
            (1, 6423, 0xbf92_e745_4832_86c0),
            10,
        ),
        _ => bail!("unknown alpha pair"),
    };
    ensure!(
        entry.ordinal == plan.effect_ordinal
            && pass.ordinal == plan.pass_ordinal
            && linked.effect == plan.name
            && linked.ordinal == plan.pass_ordinal,
        "unexpected alpha caster {} pass {}",
        plan.name,
        plan.pass_ordinal
    );
    for (stage, expected) in [(*vertex, mesh_key), (*pixel, pixel_key)] {
        let input = sv_shader::fxdb::pass_stage_input(&plan.readiness, &pass.stages, stage)?;
        let actual = (stage.family, stage.ordinal, sv_shader::fnv1a64(input.code));
        ensure!(
            actual == expected,
            "unserved alpha caster program {actual:x?}"
        );
    }
    let user = PassUserData::from_link_bytes(linked.user)?;
    ensure!(
        linked_scalar_window(&linked.user) == Some((scalar, 2)) && user.block_owner(2) == Some(0),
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
    // PS2971 uses local bindings 4..6 after the extra F84 read.
    let first = match (packet.plan.name, packet.plan.pass_ordinal) {
        ("standard", 35) => 4,
        ("grass_batch_wind", 9) => 2,
        _ => 3,
    };
    let (array, count) =
        model_material::claim_bank(&mut next, PIXEL, first, first + 2, sv_shader::ImageDim::D2, false)?;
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

    #[test]
    fn tree_aliases_require_pass_and_paired_pixel() {
        assert!(tree_pair(22, 6441, Some(6390)));
        assert!(!tree_pair(22, 6441, Some(6423)));
        assert!(!tree_pair(26, 6441, Some(6390)));
        assert!(tree_pair(26, 6401, Some(6423)));
        assert!(tree_pair(26, 6442, Some(6391)));
        assert!(!tree_pair(26, 6442, Some(6423)));
        assert!(tree_pair(26, 6471, Some(6423)));
        assert!(!tree_pair(25, 6401, Some(6423)));
        assert!(!tree_pair(26, 6471, None));
        assert!(!tree_pair(26, 6471, Some(1984)));
        assert!(!tree_pair(26, 6682, Some(6423)));
    }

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
