//! VS1631 and VS1228 have identical ripple loops. PC12F0 reads the constants,
//! PC1868 the records. PC19CC..1A38 selects the 90h row, loads +8C and
//! indexes its T32 image. VS6682 repeats this at PC1434..14A8 and
//! PC2C44..2CB8. Keep the engine rows private to the draw.
use super::*;
use crate::native_geometry::mesh_route::{model_material, proxy_bank};
use sv_shader::{BindingDetail, ImageDim};

#[derive(Clone, Copy)]
struct Layout {
    constants: u32,
    records: u32,
    plane: u32,
    array: u32,
    count: u32,
}

// VS878 and VS879 place the array length one binding earlier.
const ANIMAL: Layout = Layout {
    count: 30,
    ..COMPONENT
};

const COMPONENT: Layout = Layout {
    constants: 12,
    records: 21,
    plane: 20,
    array: 22,
    count: 31,
};

// Trees_standard pass 22, VS6441. PC07D4 loads the plane,
// PC07F4 and PC0870 load the shared constants and records. PC0A64
// selects a 90h row and PC0A84 reads its image index at +8Ch.
const TREE_LIST: Layout = Layout {
    constants: 6,
    records: 10,
    plane: 8,
    array: 11,
    count: 19,
};

// VS6442 PC08B4..0ABC uses the same ripple rows with a direct list.
const TREE_DIRECT: Layout = Layout {
    constants: 10,
    records: 11,
    plane: 8,
    array: 12,
    count: 19,
};

const GRASS: Layout = Layout {
    constants: 14,
    records: 25,
    plane: 24,
    array: 26,
    count: 39,
};

// VS2076 PC0A3C and PC0F70 read USER[2]+110h and +370h. PC10D4
// selects a 90h row and PC10F4 reads its image index at +8Ch.
const PROP_DIRT_WIND: Layout = Layout {
    constants: 9,
    records: 17,
    plane: 16,
    array: 18,
    count: 25,
};

const WIND_LIST: Layout = Layout {
    constants: 16,
    records: 28,
    plane: 27,
    array: 12,
    count: 38,
};

// Ordinary trunk_wind pass 33 (VS6680) omits the indirect queue bindings.
const WIND_DIRECT: Layout = Layout {
    constants: 14,
    records: 26,
    plane: 25,
    array: 9,
    count: 35,
};

const WIND: Layout = Layout {
    constants: 18,
    records: 30,
    plane: 29,
    array: 13,
    count: 39,
};

impl Layout {
    fn bank(self) -> [(u32, vk::DescriptorType, BindingDetail); 2] {
        [
            (
                self.array,
                vk::DescriptorType::SAMPLED_IMAGE,
                BindingDetail::RuntimeSampledImageArray {
                    entry_bytes: 32,
                    dim: ImageDim::D2,
                },
            ),
            (
                self.count,
                vk::DescriptorType::STORAGE_BUFFER,
                BindingDetail::RuntimeSampledImageCount {
                    array_binding: self.array,
                },
            ),
        ]
    }
}

pub(super) fn prepare(
    mem: &dyn TitleMemory,
    packet: &Packet,
    out: &mut Inputs,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    bind(
        mem,
        packet,
        &mut out.plan,
        &mut out.writes,
        limits,
        match (packet.plan.name, packet.plan.pass_ordinal) {
            ("ped_standard_animal", 73 | 76) => ANIMAL,
            _ => COMPONENT,
        },
    )
}

fn wind_layout(packet: &Packet) -> Layout {
    match (packet.plan.name, packet.plan.pass_ordinal) {
        ("trees_standard", 22) => TREE_LIST,
        ("trees_standard", 26)
            if packet
                .mesh
                .as_ref()
                .is_some_and(|mesh| mesh.vertex_stage.ordinal == 6442) =>
        {
            TREE_DIRECT
        }
        ("grass_batch_wind", 9) => GRASS,
        ("prop_batch_dirt_um_wind", 39) => PROP_DIRT_WIND,
        ("trunk_wind", 33) => WIND_LIST,
        _ => WIND,
    }
}

// The shared plane is resolved by the normal image owner before bind().
pub(in crate::native_geometry::depth_lists) fn wind_private(packet: &Packet, binding: u32) -> bool {
    let l = wind_layout(packet);
    [l.constants, l.records, l.array, l.count].contains(&binding)
}

pub(in crate::native_geometry::depth_lists) fn wind(
    mem: &dyn TitleMemory,
    packet: &Packet,
    plan: &mut BindPlan,
    writes: &mut Vec<DescriptorWrite>,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    let layout = wind_layout(packet);
    bind(mem, packet, plan, writes, limits, layout)
}

pub(in crate::native_geometry::depth_lists) fn direct_wind_private(binding: u32) -> bool {
    let l = WIND_DIRECT;
    [l.constants, l.records, l.array, l.count].contains(&binding)
}

pub(in crate::native_geometry::depth_lists) fn direct_wind(
    mem: &dyn TitleMemory,
    packet: &Packet,
    plan: &mut BindPlan,
    writes: &mut Vec<DescriptorWrite>,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    bind(mem, packet, plan, writes, limits, WIND_DIRECT)
}

fn bind(
    mem: &dyn TitleMemory,
    packet: &Packet,
    plan: &mut BindPlan,
    output: &mut Vec<DescriptorWrite>,
    limits: &vk::PhysicalDeviceLimits,
    layout: Layout,
) -> Result<()> {
    let image = packet.plan.image;
    let flags = vk::ShaderStageFlags::MESH_EXT;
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
        .context("cascade ripple program")?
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
    let fields = [row(layout.constants, 34)?, row(layout.records, 110)?];
    let mut claims = Vec::new();
    for (i, ty, detail) in layout.bank() {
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
    let plane = binding(layout.plane)?
        .slot
        .context("missing ripple plane")?;
    ensure!(
        plane.table == Table::B
            && plane.stage == 0
            && plane.dword == 256
            && mem.u16_at(mem.global(0x0D06_865C))? >> 2 == plane.slot,
        "ripple plane changed"
    );
    let mut bank = vec![
        output
            .iter()
            .find_map(|w| match &w.resource {
                DescriptorResource::Image { binding, .. } if w.binding == layout.plane => {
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
        (layout.array, DescriptorResource::ImageArray(bank.into())),
        (layout.count, DescriptorResource::Buffer(size)),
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
    plan.bindings[layout.array as usize].source = Source::CascadeRippleImages(count);
    output.extend(writes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_wind_leaves_the_shared_plane_and_list_bindings_to_their_owners() {
        for binding in 0..=38 {
            assert_eq!(
                direct_wind_private(binding),
                matches!(binding, 9 | 14 | 26 | 35)
            );
        }
    }

    #[test]
    fn cascade_ripple_count_tracks_the_stage_local_image_array() {
        for (layout, rows, plane, array, count) in [
            (COMPONENT, [12, 21], 20, 22, 31),
            (ANIMAL, [12, 21], 20, 22, 30),
            (WIND, [18, 30], 29, 13, 39),
            (GRASS, [14, 25], 24, 26, 39),
            (PROP_DIRT_WIND, [9, 17], 16, 18, 25),
            (WIND_LIST, [16, 28], 27, 12, 38),
            (WIND_DIRECT, [14, 26], 25, 9, 35),
            (TREE_DIRECT, [10, 11], 8, 12, 19),
            (TREE_LIST, [6, 10], 8, 11, 19),
        ] {
            assert_eq!([layout.constants, layout.records], rows);
            assert_eq!(layout.plane, plane);
            let [images, size] = layout.bank();
            assert_eq!(images.0, array);
            assert_eq!(images.1, vk::DescriptorType::SAMPLED_IMAGE);
            assert_eq!(
                images.2,
                BindingDetail::RuntimeSampledImageArray {
                    entry_bytes: 32,
                    dim: ImageDim::D2,
                }
            );
            assert_eq!(size.0, count);
            assert_eq!(size.1, vk::DescriptorType::STORAGE_BUFFER);
            assert_eq!(
                size.2,
                BindingDetail::RuntimeSampledImageCount {
                    array_binding: array
                }
            );
        }
    }
}
