//! Pass 57 uses A150 as a shared parameter block. Mesh +DAC and pixel
//! +170C read at USER[11]+4 and USER[11]+0 respectively.
use super::{
    Class, DescriptorResource, DescriptorWrite, NativeBinding, Packet, PassUserData,
    PlannedBinding, SlotKey, Source, Table, TitleMemory, check, material_image,
};
use crate::native_geometry::world_material::MaterialOp;
use crate::native_mainview::job;
use crate::startup_native_pass_slots::linked_scalar_window;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::{FrameGeneration, frame_graph::JobCtx};
use sv_shader::{BindingDetail, DescKind};

pub(super) struct Scalar {
    pub(super) write: DescriptorWrite,
    pub(super) mesh_bank: Result<[DescriptorWrite; 2]>,
    pub(super) user: (u16, u32),
    pub(super) images: [Result<NativeBinding>; 2],
}

fn validate(user: [u8; 12], binding: &PlannedBinding) -> Result<()> {
    ensure!(
        linked_scalar_window(&user) == Some((10, 2))
            && PassUserData::from_link_bytes(user)?.block_owner(2) == Some(0),
        "cascade parameter block or scalar window changed {user:?}"
    );
    ensure!(
        binding.binding == 10
            && binding.ty == vk::DescriptorType::STORAGE_BUFFER
            && binding.kind == DescKind::StorageBuffer
            && binding.detail == BindingDetail::Single
            && binding.stages == (vk::ShaderStageFlags::FRAGMENT | vk::ShaderStageFlags::MESH_EXT)
            && matches!(
                binding.source,
                Source::Block {
                    dword: 2,
                    field: 116,
                    class: Class::Buffer16
                }
            )
            && matches!(
                binding.slot,
                Some(SlotKey {
                    table: Table::A,
                    slot: 150,
                    stage: 0,
                    dword: 116
                })
            ),
        "cascade binding 10 does not match shared A150 at USER[2]+3A0h"
    );
    Ok(())
}

pub(super) fn parameters(ops: &[MaterialOp]) -> Result<&[u8; 16]> {
    let mut records = ops.iter().filter_map(|op| match op {
        MaterialOp::PendingScalar { id, record, bytes } => Some((*id, *record, bytes.as_slice())),
        _ => None,
    });
    let (id, index, bytes) = records.next().context("missing cascade scalar")?;
    ensure!(
        id == 1 && index == 1 && records.next().is_none(),
        "expected one cascade scalar 1 at prebuilt[1]"
    );
    bytes
        .try_into()
        .context("cascade scalar must contain 16 bytes")
}

fn textures<T>(
    bytes: &[u8; 16],
    mut lookup: impl FnMut(usize, u32) -> Result<T>,
) -> [Result<T>; 2] {
    // Both stages use the global heap. Preserve the IDs in the uploaded row.
    std::array::from_fn(|dest| {
        let id = u32::from_le_bytes(bytes[dest * 4..dest * 4 + 4].try_into().unwrap());
        lookup(dest, id).with_context(|| format!("cascade A150 dword {dest} heap index {id:#x}"))
    })
}

// Only mesh +DEC and +DF4 use this T32. Both fetch through the same
// descriptor from A150+4. PS +170C independently reads A150+0.
fn mesh_row(bytes: &[u8; 16]) -> [u8; 16] {
    let mut local = *bytes;
    local[4..8].copy_from_slice(&0u32.to_le_bytes());
    local
}

fn mesh_bank(
    ctx: &mut JobCtx<'_>,
    frame: FrameGeneration,
    plan: &mut super::BindPlan,
    limits: &vk::PhysicalDeviceLimits,
    image: &NativeBinding,
) -> Result<[DescriptorWrite; 2]> {
    use sv_shader::ImageDim;
    let flags = vk::ShaderStageFlags::MESH_EXT;
    let stage = plan.stage(flags)?;
    let mut claims = Vec::new();
    for (number, ty, detail) in [
        (
            11,
            vk::DescriptorType::SAMPLED_IMAGE,
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            },
        ),
        (
            16,
            vk::DescriptorType::STORAGE_BUFFER,
            BindingDetail::RuntimeSampledImageCount { array_binding: 11 },
        ),
    ] {
        let b = plan
            .bindings
            .get(number as usize)
            .context("missing mesh bank binding")?;
        ensure!(
            stage.remap.contains(&(number, number))
                && b.binding == number
                && b.stages == flags
                && b.slot.is_none()
                && b.ty == ty
                && b.detail == detail,
            "mesh image bank layout mismatch {number}"
        );
        let Source::Owner(what) = &b.source else {
            anyhow::bail!("mesh bank already owned")
        };
        let claim = (flags, format!("binding {number}: {what}"));
        ensure!(
            plan.owner_claims.iter().filter(|v| **v == claim).count() == 1,
            "missing mesh bank claim"
        );
        claims.push(claim);
    }
    ensure!(
        matches!(image, NativeBinding::Image { .. }),
        "T32 is not an image"
    );
    let uploaded = job::upload_depth_material_rows(ctx, frame, &[1u32.to_le_bytes()])?;
    let [count] = uploaded.as_slice() else {
        anyhow::bail!("missing image bank count")
    };
    ensure!(
        count.generation != 0 && count.range == 4,
        "invalid mesh image count"
    );
    let slice = count.buffer_slice();
    check(&slice, limits)?;
    plan.owner_claims.retain(|v| !claims.contains(v));
    plan.bindings[11].source = Source::CascadeMeshImage;
    Ok([
        DescriptorWrite {
            set: 0,
            binding: 11,
            ty: vk::DescriptorType::SAMPLED_IMAGE,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::ImageArray(vec![image.clone()].into()),
        },
        DescriptorWrite {
            set: 0,
            binding: 16,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(slice),
        },
    ])
}

pub(super) fn prepare(
    ctx: &mut JobCtx<'_>,
    frame: FrameGeneration,
    packet: &Packet,
    bindings: &mut super::BindPlan,
    limits: &vk::PhysicalDeviceLimits,
    m: &dyn TitleMemory,
) -> Result<Scalar> {
    let plan = &packet.plan;
    let linked = packet
        .linked
        .as_ref()
        .context("missing cascade pass link")?;
    ensure!(
        plan.name == "ped_standard_lod_muv_alpha"
            && plan.pass_ordinal == 57
            && packet.selector == 43
            && packet.relative == 0
            && linked.link.effect == plan.name
            && linked.link.ordinal == plan.pass_ordinal,
        "unexpected cascade scalar consumer {} pass {}",
        plan.name,
        plan.pass_ordinal
    );
    let binding = linked
        .plan
        .bindings
        .iter()
        .find(|b| b.binding == 10)
        .context("missing cascade binding 10")?;
    validate(linked.link.user, binding)?;
    let bytes = parameters(&plan.ops)?;
    let images = textures(bytes, |dest, id| {
        material_image(
            m,
            plan.image,
            packet.item.material,
            plan.effect,
            dest,
            id,
            vk::ImageViewType::TYPE_2D,
        )
    });
    let mut next = bindings.clone();
    let bank = images[1]
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e:#}"))
        .and_then(|image| mesh_bank(ctx, frame, &mut next, limits, image));
    let local = if bank.is_ok() {
        mesh_row(bytes)
    } else {
        *bytes
    };
    let slices = job::upload_depth_material_rows(ctx, frame, std::slice::from_ref(&local))?;
    let [row] = slices.as_slice() else {
        anyhow::bail!("cascade scalar upload returned {} slices", slices.len())
    };
    ensure!(
        row.generation != 0 && row.range == 16,
        "invalid cascade scalar receipt {row:?}"
    );
    let slice = row.buffer_slice();
    check(&slice, limits)?;
    *bindings = next;
    Ok(Scalar {
        mesh_bank: bank,
        write: DescriptorWrite {
            set: 0,
            binding: binding.binding,
            ty: binding.ty,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(slice),
        },
        // The descriptor starts at the uploaded row, so its relative byte offset is zero.
        user: (11, 0),
        images,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascade_validates_the_shared_parameter_field_and_window() -> Result<()> {
        let mut user = [2, 4, 6, 255, 0, 255, 10, 2, 8, 1, 255, 0];
        let mut b = PlannedBinding {
            binding: 10,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            stages: vk::ShaderStageFlags::MESH_EXT | vk::ShaderStageFlags::FRAGMENT,
            slot: Some(SlotKey {
                table: Table::A,
                slot: 150,
                stage: 0,
                dword: 116,
            }),
            immutable: None,
            source: Source::Block {
                dword: 2,
                field: 116,
                class: Class::Buffer16,
            },
            detail: BindingDetail::Single,
            kind: DescKind::StorageBuffer,
        };
        validate(user, &b)?;
        user[7] = 1;
        assert!(validate(user, &b).is_err());
        user[7] = 2;
        b.slot.as_mut().unwrap().dword = 172;
        assert!(validate(user, &b).is_err());
        b.slot.as_mut().unwrap().dword = 116;
        b.stages = vk::ShaderStageFlags::MESH_EXT;
        assert!(validate(user, &b).is_err());
        Ok(())
    }

    #[test]
    fn cascade_keeps_heap_indices_and_checks_both_texture_inputs() -> Result<()> {
        let mut bytes = vec![0x55; 16];
        bytes[..4].copy_from_slice(&0x3456u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&0x8765u32.to_le_bytes());
        let op = MaterialOp::PendingScalar {
            id: 1,
            record: 1,
            bytes: bytes.clone(),
        };
        let row = parameters(std::slice::from_ref(&op))?;
        let [pixel, mesh] = textures(row, |dest, id| {
            ensure!(dest == 1, "pixel missing");
            Ok(id)
        });
        assert!(pixel.unwrap_err().to_string().contains("0x3456"));
        assert_eq!(mesh?, 0x8765);
        let local = mesh_row(row);
        assert_eq!(&local[4..8], &[0; 4]);
        assert_eq!(&local[..4], &bytes[..4]);
        assert_eq!(&local[8..], &bytes[8..]);
        assert_eq!(row.as_slice(), bytes);
        assert!(parameters(&[op.clone(), op]).is_err());
        bytes.pop();
        assert!(
            parameters(&[MaterialOp::PendingScalar {
                id: 1,
                record: 1,
                bytes
            }])
            .is_err()
        );
        Ok(())
    }
}
