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

/// What `verify` admitted from the pass link: the program identities and
/// the start of the two-dword private scalar window.
struct Admitted {
    user: PassUserData,
    scalar: u8,
    mesh: (u8, u32, u64),
    pixel: (u8, u32, u64),
}

// Every alpha caster pair seen so far shares one structure: a two-dword
// private scalar window owned by block 0, one D2 image bank with its count in
// the pixel stage, the fixed +430h sampler and one id-1 scalar whose first
// dword is the T32 heap index. Admit pairs by that structure, not by program
// hash, and refuse anything else by name.
fn scalar_window(window: Option<(u8, u8)>, owner: Option<u8>) -> Result<u8> {
    let (start, width) = window.context("alpha caster has no private scalar window")?;
    ensure!(
        width == 2,
        "alpha caster scalar window at {start} is {width} dwords wide, expected 2"
    );
    ensure!(
        owner == Some(0),
        "alpha caster scalar window block 2 owner is {owner:?}, expected block 0"
    );
    Ok(start)
}

fn verify(packet: &Packet) -> Result<Admitted> {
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
    ensure!(
        entry.ordinal == plan.effect_ordinal
            && pass.ordinal == plan.pass_ordinal
            && linked.effect == plan.name
            && linked.ordinal == plan.pass_ordinal,
        "unexpected alpha caster {} pass {}",
        plan.name,
        plan.pass_ordinal
    );
    let mut keys = [(0, 0, 0); 2];
    for (key, stage) in keys.iter_mut().zip([*vertex, *pixel]) {
        let input = sv_shader::fxdb::pass_stage_input(&plan.readiness, &pass.stages, stage)?;
        *key = (stage.family, stage.ordinal, sv_shader::fnv1a64(input.code));
    }
    let user = PassUserData::from_link_bytes(linked.user)?;
    let scalar = scalar_window(linked_scalar_window(&linked.user), user.block_owner(2))?;
    Ok(Admitted {
        user,
        scalar,
        mesh: keys[0],
        pixel: keys[1],
    })
}

/// The pixel stage's runtime image bank: the original (pre-remap) bindings of
/// the one `RuntimeSampledImageArray` and its `RuntimeSampledImageCount`.
fn image_bank(descriptors: &[sv_shader::Descriptor]) -> Result<(u32, u32)> {
    use sv_shader::{BindingDetail, ImageDim};
    let arrays: Vec<_> = descriptors
        .iter()
        .filter(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }))
        .collect();
    let array = match arrays.as_slice() {
        [] => bail!("alpha caster pixel has no runtime image bank"),
        [one] => *one,
        many => bail!(
            "alpha caster pixel has {} runtime image banks at bindings {:?}",
            many.len(),
            many.iter().map(|d| d.binding).collect::<Vec<_>>()
        ),
    };
    ensure!(
        array.detail
            == (BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            }),
        "alpha caster image bank binding {} is {:?}, expected 32-byte D2 entries",
        array.binding,
        array.detail
    );
    let counts: Vec<_> = descriptors
        .iter()
        .filter(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageCount { .. }))
        .collect();
    let count = match counts.as_slice() {
        [] => bail!("alpha caster image bank {} has no count", array.binding),
        [one] => *one,
        many => bail!(
            "alpha caster pixel has {} image bank counts at bindings {:?}",
            many.len(),
            many.iter().map(|d| d.binding).collect::<Vec<_>>()
        ),
    };
    ensure!(
        count.detail
            == (BindingDetail::RuntimeSampledImageCount {
                array_binding: array.binding,
            }),
        "alpha caster image bank count binding {} names {:?}, expected array {}",
        count.binding,
        count.detail,
        array.binding
    );
    Ok((array.binding, count.binding))
}

/// PC30 selects the fixed 16-byte sampler at +430h; nothing else may remain.
fn fixed_sampler(claims: &[(u32, u32, bool)]) -> Result<()> {
    ensure!(
        matches!(claims, [(_, 67, false)]),
        "alpha caster sampler claims {claims:?}, expected only the +430h sampler"
    );
    Ok(())
}

fn private_record(ops: &[MaterialOp]) -> Result<(u32, Vec<u8>)> {
    let mut scalars = ops.iter().filter_map(|op| match op {
        MaterialOp::PendingScalar { id, bytes, .. } => Some((*id, bytes)),
        _ => None,
    });
    let (id, bytes) = scalars.next().context("alpha caster material has no private scalar")?;
    ensure!(id == 1, "alpha caster private scalar has id {id}, expected 1");
    ensure!(
        scalars.next().is_none(),
        "alpha caster material has more than one private scalar"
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
    let admitted = verify(packet)?;
    let user = &admitted.user;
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

    let pixel = packet
        .program
        .as_ref()
        .context("missing alpha caster program")?
        .pass
        .stages
        .iter()
        .find(|s| s.flags == PIXEL)
        .context("missing alpha pixel program")?;
    // The bank's local bindings come from the pixel reflection: PS2971
    // places it after an extra F84 read, so the program's own numbering is used.
    let (first, last) = image_bank(&pixel.lowered.descriptors)?;
    let mut next = plan.clone();
    let (array, count) =
        model_material::claim_bank(&mut next, PIXEL, first, last, sv_shader::ImageDim::D2, false)?;
    next.bindings
        .iter_mut()
        .find(|b| b.binding == array)
        .context("missing alpha image bank")?
        .source = Source::CascadePixelImages(1);
    let claims = mesh_samplers::claim(user, &mut next, &[pixel.program()])?;
    fixed_sampler(&claims)?;
    let p = &packet.plan;
    let key = sv_shader::fnv1a64(
        format!("{}:{}:{:?}:{:?}", p.name, p.pass_ordinal, admitted.mesh, admitted.pixel).as_bytes(),
    );
    sv_core::startup_guard_log::observe_once("alpha caster pair admitted", key, || {
        format!(
            "effect={} ordinal={} pass={} mesh={}-{} {:016x} pixel={}-{} {:016x} scalar={} bank={first}/{last}",
            p.name,
            p.effect_ordinal,
            p.pass_ordinal,
            admitted.mesh.0,
            admitted.mesh.1,
            admitted.mesh.2,
            admitted.pixel.0,
            admitted.pixel.1,
            admitted.pixel.2,
            admitted.scalar,
        )
    });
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

    fn bank_descriptors() -> Vec<sv_shader::Descriptor> {
        use sv_shader::{BindingDetail, DescKind, Descriptor, ImageDim, ResourcePath};
        let bank = ResourcePath {
            user_sgpr: 0,
            chain: vec![(16, true)],
            byte: 0,
            dynamic: true,
        };
        // PS4246 (standard_vehicle_2lyr_cutout pass 90): bindings 3/4/5.
        vec![
            Descriptor {
                set: 0,
                binding: 3,
                writable: false,
                kind: DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: sv_shader::Comp::Float,
                },
                detail: BindingDetail::RuntimeSampledImageArray {
                    entry_bytes: 32,
                    dim: ImageDim::D2,
                },
                source: bank.clone(),
            },
            Descriptor {
                set: 0,
                binding: 4,
                writable: false,
                kind: DescKind::Sampler { static_words: None },
                detail: BindingDetail::Single,
                source: ResourcePath {
                    user_sgpr: 0,
                    chain: vec![(0, false)],
                    byte: 0x430,
                    dynamic: false,
                },
            },
            Descriptor {
                set: 0,
                binding: 5,
                writable: false,
                kind: DescKind::StorageBuffer,
                detail: BindingDetail::RuntimeSampledImageCount { array_binding: 3 },
                source: bank,
            },
        ]
    }

    #[test]
    fn image_bank_follows_reflection() -> Result<()> {
        let mut d = bank_descriptors();
        assert_eq!(image_bank(&d)?, (3, 5));
        // A program that numbers the bank differently derives its own bindings.
        d[0].binding = 4;
        d[1].binding = 3;
        d[2].binding = 6;
        d[2].detail = sv_shader::BindingDetail::RuntimeSampledImageCount { array_binding: 4 };
        assert_eq!(image_bank(&d)?, (4, 6));
        Ok(())
    }

    fn refusal<T: std::fmt::Debug>(r: Result<T>) -> String {
        format!("{:#}", r.expect_err("expected a named refusal"))
    }

    #[test]
    fn image_bank_refuses_by_name() {
        use sv_shader::{BindingDetail, ImageDim};
        let base = bank_descriptors();
        let mut d = base.clone();
        d.remove(0);
        assert!(refusal(image_bank(&d)).contains("no runtime image bank"));
        let mut d = base.clone();
        let mut extra = d[0].clone();
        extra.binding = 9;
        d.push(extra);
        assert!(refusal(image_bank(&d)).contains("2 runtime image banks at bindings [3, 9]"));
        let mut d = base.clone();
        d[0].detail = BindingDetail::RuntimeSampledImageArray {
            entry_bytes: 32,
            dim: ImageDim::D1,
        };
        assert!(refusal(image_bank(&d)).contains("expected 32-byte D2 entries"));
        let mut d = base.clone();
        d[0].detail = BindingDetail::RuntimeSampledImageArray {
            entry_bytes: 16,
            dim: ImageDim::D2,
        };
        assert!(refusal(image_bank(&d)).contains("expected 32-byte D2 entries"));
        let mut d = base.clone();
        d.remove(2);
        assert!(refusal(image_bank(&d)).contains("image bank 3 has no count"));
        let mut d = base.clone();
        let mut extra = d[2].clone();
        extra.binding = 7;
        d.push(extra);
        assert!(refusal(image_bank(&d)).contains("2 image bank counts"));
        let mut d = base;
        d[2].detail = BindingDetail::RuntimeSampledImageCount { array_binding: 2 };
        assert!(refusal(image_bank(&d)).contains("expected array 3"));
    }

    #[test]
    fn scalar_window_is_structural() -> Result<()> {
        // Table rows used both starts; the structure supplies either.
        assert_eq!(scalar_window(Some((8, 2)), Some(0))?, 8);
        assert_eq!(scalar_window(Some((10, 2)), Some(0))?, 10);
        assert!(refusal(scalar_window(None, Some(0))).contains("no private scalar window"));
        assert!(refusal(scalar_window(Some((10, 3)), Some(0))).contains("3 dwords wide, expected 2"));
        assert!(refusal(scalar_window(Some((10, 2)), None)).contains("expected block 0"));
        assert!(refusal(scalar_window(Some((10, 2)), Some(1))).contains("expected block 0"));
        Ok(())
    }

    #[test]
    fn sampler_requires_only_the_fixed_430h_entry() {
        assert!(fixed_sampler(&[(4, 67, false)]).is_ok());
        for claims in [&[][..], &[(4, 67, true)], &[(4, 66, false)], &[(4, 67, false), (5, 67, false)]] {
            assert!(refusal(fixed_sampler(claims)).contains("expected only the +430h sampler"));
        }
    }

    #[test]
    fn private_scalar_refuses_by_name() {
        assert!(refusal(private_record(&[])).contains("no private scalar"));
        assert!(refusal(private_record(&[scalar(2, &[0; 4])])).contains("has id 2, expected 1"));
        assert!(
            refusal(private_record(&[scalar(1, &[0; 4]), scalar(1, &[0; 4])]))
                .contains("more than one private scalar")
        );
    }

    /// Every pair the former hash table admitted, plus the live1c vehicle
    /// cutout, derives the bank its row encoded (`first`, `first + 2`).
    #[test]
    #[ignore = "requires local retail shader archive"]
    fn mounted_alpha_banks_match_former_table() -> Result<()> {
        use crate::startup_effect_readiness::EffectReadiness;
        use std::io::{Read, Seek, SeekFrom};
        use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

        let mut file = sv_core::dump::open_shaders_rpf()?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = std::sync::Arc::new(
            decode_mode_one(
                MountedMember {
                    expected_path: path,
                    opened_path: path,
                    logical_len: bytes.len(),
                    extended_stages: false,
                },
                bytes,
            )
            .map_err(|e| anyhow::anyhow!("decode: {e:?}"))?,
        );
        let ready = EffectReadiness::build(db, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        // (effect, pass, pixel ordinal, first local bank binding)
        let rows: &[(&str, usize, u32, u32)] = &[
            ("standard_inst_dynamictint", 19, 203, 3),
            ("grass_batch_wind", 9, 490, 2),
            ("standard_fur_ground", 33, 177, 3),
            ("standard", 35, 2971, 4),
            ("prop_batch", 39, 1986, 3),
            ("prop_batch_dirt_cutout", 39, 2313, 4),
            ("prop_batch_dirt_um_wind", 39, 2240, 3),
            ("trees_standard", 26, 6391, 3),
            ("trees_standard", 22, 6390, 3),
            ("prop_batch", 35, 1984, 3),
            ("standard_vehicle_2lyr_cutout", 90, 4246, 3),
        ];
        let mut seen = Vec::new();
        for &(name, ordinal, pixel_ordinal, first) in rows {
            let effect = ready.effect(name).with_context(|| format!("missing {name}"))?;
            for pass in effect.passes.iter().filter(|p| p.ordinal == ordinal) {
                let PassStages::Graphics { fragment: Some(pixel), .. } = &pass.stages else { continue };
                if pixel.ordinal != pixel_ordinal {
                    continue;
                }
                let lowered = crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
                    &ready,
                    &pass.stages,
                    *pixel,
                    Default::default(),
                )?;
                let bank = image_bank(&lowered.descriptors)
                    .with_context(|| format!("{name} pass {ordinal} PS{pixel_ordinal}"))?;
                assert_eq!(bank, (first, first + 2), "{name} pass {ordinal} PS{pixel_ordinal}");
                seen.push((name, ordinal, pixel_ordinal));
            }
        }
        for &(name, ordinal, pixel_ordinal, _) in rows {
            ensure!(
                seen.contains(&(name, ordinal, pixel_ordinal)),
                "{name} pass {ordinal} PS{pixel_ordinal} not found in the archive"
            );
        }
        Ok(())
    }
}
