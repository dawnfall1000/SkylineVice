//! VS1631 and VS1228 have identical ripple loops. PC12F0 reads the constants,
//! PC1868 the records. PC19CC..1A38 selects the 90h row, loads +8C and
//! indexes its T32 image. Keep the engine rows private to the draw.
use super::*;
use crate::native_geometry::mesh_route::{model_material, proxy_bank};
use sv_shader::{BindingDetail, ImageDim};

pub(super) fn prepare(
    mem: &dyn TitleMemory,
    packet: &Packet,
    out: &mut Inputs,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    let image = packet.plan.image;
    let flags = vk::ShaderStageFlags::MESH_EXT;
    let plan = &mut out.plan;
    let stage = plan.stage(flags)?;
    let binding = |i: u32| -> Result<&PlannedBinding> {
        plan.bindings
            .get(i as usize)
            .filter(|b| {
                b.binding == i
                    && b.stages == flags
                    && b.immutable.is_none()
                    && stage.remap.contains(&(i, i))
            })
            .context("ripple mesh relocation")
    };
    let programs: Vec<_> = packet
        .program
        .as_ref()
        .context("component program")?
        .pass
        .stages
        .iter()
        .map(|s| s.program())
        .collect();
    let row = |i, field| -> Result<_> {
        let key = binding(i)?.slot.context("missing ripple field")?;
        ensure!(
            key.table == Table::A
                && key.stage == 0
                && key.dword == field
                && binder::read_only_storage_buffer(plan, &programs, key),
            "invalid ripple row {key:?}"
        );
        Ok((i, key))
    };
    let fields = [row(12, 34)?, row(21, 110)?];
    let mut claims = Vec::new();
    for (i, ty, detail) in [
        (
            22,
            vk::DescriptorType::SAMPLED_IMAGE,
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            },
        ),
        (
            31,
            vk::DescriptorType::STORAGE_BUFFER,
            BindingDetail::RuntimeSampledImageCount { array_binding: 22 },
        ),
    ] {
        let b = binding(i)?;
        ensure!(
            b.ty == ty && b.detail == detail && b.slot.is_none(),
            "ripple descriptor {i}"
        );
        let Source::Owner(what) = &b.source else {
            bail!("ripple already claimed")
        };
        let claim = (flags, format!("binding {i}: {what}"));
        ensure!(
            plan.owner_claims.iter().filter(|v| **v == claim).count() == 1,
            "ripple claim {i}"
        );
        claims.push(claim);
    }
    // Keep the shared ripple plane first, as in the material bank. Even
    // when the current count is zero the Vulkan descriptor remains valid.
    let plane = binding(20)?.slot.context("missing ripple plane")?;
    ensure!(
        plane.table == Table::B
            && plane.stage == 0
            && plane.dword == 256
            && mem.u16_at(mem.global(0x0D06_865C))? >> 2 == plane.slot,
        "ripple plane changed"
    );
    let mut bank = vec![
        out.writes
            .iter()
            .find_map(|w| match &w.resource {
                DescriptorResource::Image { binding, .. } if w.binding == 20 => {
                    Some(binding.clone())
                }
                _ => None,
            })
            .context("missing shared ripple plane view")?,
    ];
    let mut writes = model_material::bind_ripples(image, mem, limits, &fields, &mut bank)?;
    let count = u32::try_from(bank.len())?;
    let size = proxy_bank::metadata(image, &count.to_le_bytes(), limits)?;
    for (i, resource) in [
        (22, DescriptorResource::ImageArray(bank.into())),
        (31, DescriptorResource::Buffer(size)),
    ] {
        writes.push(DescriptorWrite {
            set: 0,
            binding: i,
            ty: binding(i)?.ty,
            sampler: vk::Sampler::null(),
            resource,
        });
    }
    plan.owner_claims.retain(|v| !claims.contains(v));
    plan.bindings[22].source = Source::CascadeRippleImages(count);
    out.writes.extend(writes);
    Ok(())
}
