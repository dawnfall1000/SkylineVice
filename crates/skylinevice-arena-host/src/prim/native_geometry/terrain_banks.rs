//! Direct tessellated mesh reads at 0093F23C..0093F255 and 0093F2A6..0093F2C3.
//! Keep the CS setup bank leases on the two mesh descriptors.
use super::{mesh_draw::MeshPass, terrain_pair};
use crate::startup_meshlet_resources::tessellation_buffers;
use crate::startup_native_pass_slots::engine_semantic_id;
use crate::startup_reader_draws::{
    DescriptorResource, DescriptorWrite, SlotTarget, Table, TexelBinding,
};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor, ResourcePath, Stage};

const MESH: vk::ShaderStageFlags = vk::ShaderStageFlags::MESH_EXT;
const TEXEL: vk::DescriptorType = vk::DescriptorType::UNIFORM_TEXEL_BUFFER;
const UINT: DescKind = DescKind::TexelBuffer {
    storage: false,
    comp: Comp::Uint,
};

struct Bank {
    original: u32,
    byte: u32,
    table: Table,
    class: u8,
    hash: u32,
}

const BANKS: [Bank; 2] = [
    Bank {
        original: 0,
        byte: 0x1A0,
        table: Table::A,
        class: 0,
        hash: 0x4DC1_BCCC,
    },
    Bank {
        original: 2,
        byte: 0x1160,
        table: Table::C,
        class: 1,
        hash: 0xE75C_234D,
    },
];

// Pass 23 has no pixel stage. The two bank semantics and descriptor
// numbers are shared with the paired path, but the SRT offsets differ.
const SHADOW_BANKS: [Bank; 2] = [
    Bank { byte: 0x100, ..BANKS[0] },
    Bank { byte: 0xB20, ..BANKS[1] },
];

pub(super) struct Destination {
    pub(super) binding: u32,
    row: usize,
    slot: usize,
}

fn destination(
    plan: &BindPlan,
    descriptors: &[Descriptor],
    bank: &Bank,
    id: u16,
) -> Result<Destination> {
    let original = bank.original;
    let mut desc = descriptors.iter().filter(|d| d.binding == original);
    let d = desc
        .next()
        .with_context(|| format!("missing terrain mesh binding {original}"))?;
    ensure!(
        desc.next().is_none()
            && d.set == 0
            && !d.writable
            && d.kind == UINT
            && d.detail == BindingDetail::Single
            && d.source == ResourcePath::user(2, bank.byte),
        "invalid terrain mesh texel input {d:?}"
    );
    let mut remaps = plan
        .stage(MESH)?
        .remap
        .iter()
        .filter(|(src, _)| *src == original);
    let &(_, binding) = remaps.next().context("missing terrain mesh remap")?;
    ensure!(
        remaps.next().is_none()
            && plan
                .stages
                .iter()
                .flat_map(|stage| &stage.remap)
                .filter(|(_, dst)| *dst == binding)
                .count()
                == 1,
        "ambiguous terrain mesh remap {original} -> {binding}"
    );
    let mut rows = plan
        .bindings
        .iter()
        .enumerate()
        .filter(|(_, b)| b.binding == binding);
    let (row, b) = rows.next().context("missing terrain mesh destination")?;
    let key = b.slot.context("missing terrain mesh semantic")?;
    ensure!(
        rows.next().is_none()
            && b.stages == MESH
            && b.ty == TEXEL
            && b.kind == UINT
            && b.detail == BindingDetail::Single
            && b.immutable.is_none()
            && b.source == binder::classify(d).map_err(anyhow::Error::msg)?
            && key.stage == 0
            && key.table == bank.table
            && u32::from(key.dword) == bank.byte / 8
            && id != 0
            && key.slot == id >> 2
            && plan.bindings.iter().filter(|b| b.slot == Some(key)).count() == 1,
        "terrain mesh binding {binding} expected semantic {:#x} id {id:#x}, got {b:?}",
        bank.hash
    );
    let mut slots = plan
        .slots
        .iter()
        .enumerate()
        .filter(|(_, (k, _))| *k == key);
    let (slot, (_, target)) = slots.next().context("missing terrain mesh slot target")?;
    let expected = SlotTarget::Descriptor {
        set: 0,
        binding,
        ty: TEXEL,
        sampler: vk::Sampler::null(),
        shader_offset_ok: false,
    };
    ensure!(
        slots.next().is_none() && *target == expected,
        "unexpected terrain mesh slot {key:?} target {target:?}"
    );
    Ok(Destination { binding, row, slot })
}

fn attach(
    plan: &mut BindPlan,
    destinations: [Destination; 2],
    views: [TexelBinding; 2],
) -> Result<Vec<DescriptorWrite>> {
    ensure!(
        views.iter().all(|v| v.view != vk::BufferView::null()),
        "null terrain UINT view"
    );
    // Both destinations and leases are resolved before detaching either slot.
    Ok(destinations
        .into_iter()
        .zip(views)
        .map(|(dst, view)| {
            plan.bindings[dst.row].slot = None;
            plan.slots[dst.slot].1 = SlotTarget::Unused;
            DescriptorWrite {
                set: 0,
                binding: dst.binding,
                ty: TEXEL,
                sampler: vk::Sampler::null(),
                resource: DescriptorResource::Texel(view),
            }
        })
        .collect())
}

pub(super) fn claim(
    image: usize,
    plan: &mut BindPlan,
    pass: &MeshPass,
) -> Result<Vec<DescriptorWrite>> {
    let mesh = &pass.mesh().lowered;
    let pixel = pass
        .stages
        .iter()
        .find(|s| s.flags == vk::ShaderStageFlags::FRAGMENT)
        .context("missing terrain pixel stage")?;
    ensure!(
        mesh.stage == Stage::Mesh
            && mesh.key.family == 0
            && pixel.lowered.key.family == 1
            && terrain_pair::shared_record(mesh.key.ordinal, pixel.lowered.key.ordinal),
        "unsupported terrain mesh pair {:?} {:?}",
        mesh.key,
        pixel.lowered.key
    );
    let resolve = |bank: &Bank| {
        destination(
            plan,
            &mesh.descriptors,
            bank,
            engine_semantic_id(image, bank.class, bank.hash),
        )
    };
    let destinations = [resolve(&BANKS[0])?, resolve(&BANKS[1])?];
    attach_live(image, plan, destinations)
}

pub(super) fn shadow_destinations(
    plan: &BindPlan,
    pass: &MeshPass,
    semantic: impl Fn(u8, u32) -> u16,
) -> Result<[Destination; 2]> {
    let [stage] = pass.stages.as_slice() else {
        anyhow::bail!("shadow tessellation requires a mesh-only pass");
    };
    let mesh = &stage.lowered;
    ensure!(
        pass.shadow_banks && stage.flags == MESH && mesh.stage == Stage::Mesh
            && (mesh.key.family, mesh.key.ordinal) == (0, 5146),
        "unsupported shadow tessellation mesh {:?}", mesh.key
    );
    let resolve = |bank: &Bank| {
        destination(plan, &mesh.descriptors, bank, semantic(bank.class, bank.hash))
    };
    Ok([resolve(&SHADOW_BANKS[0])?, resolve(&SHADOW_BANKS[1])?])
}

pub(crate) fn claim_shadow(
    image: usize,
    plan: &mut BindPlan,
    pass: &MeshPass,
) -> Result<Vec<DescriptorWrite>> {
    let destinations = shadow_destinations(plan, pass, |class, hash| {
        engine_semantic_id(image, class, hash)
    })?;
    attach_live(image, plan, destinations)
}

fn attach_live(
    image: usize,
    plan: &mut BindPlan,
    destinations: [Destination; 2],
) -> Result<Vec<DescriptorWrite>> {
    let [_, metadata, pool, _] = tessellation_buffers(image)?;
    let [metadata, pool] = [metadata, pool].map(|buffer| -> Result<TexelBinding> {
        let view = buffer
            .uint_view()
            .context("missing full-range terrain R32_UINT view")?;
        Ok(TexelBinding {
            view,
            lease: buffer,
        })
    });
    attach(plan, destinations, [metadata?, pool?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_reader_draws::SlotKey;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn fixture() -> (BindPlan, Vec<Descriptor>) {
        let mut descriptors = vec![];
        let mut bindings = vec![];
        let mut slots = vec![];
        let mut remap = vec![];
        for (bank, binding, slot) in [(&BANKS[0], 7, 30), (&BANKS[1], 3, 45)] {
            let d = Descriptor {
                set: 0,
                binding: bank.original,
                source: ResourcePath::user(2, bank.byte),
                kind: UINT,
                detail: BindingDetail::Single,
                writable: false,
            };
            let key = SlotKey {
                stage: 0,
                table: bank.table,
                slot,
                dword: (bank.byte / 8) as u16,
            };
            bindings.push(binder::PlannedBinding {
                binding,
                ty: TEXEL,
                stages: MESH,
                slot: Some(key),
                immutable: None,
                source: binder::classify(&d).unwrap(),
                detail: BindingDetail::Single,
                kind: UINT,
            });
            slots.push((
                key,
                SlotTarget::Descriptor {
                    set: 0,
                    binding,
                    ty: TEXEL,
                    sampler: vk::Sampler::null(),
                    shader_offset_ok: false,
                },
            ));
            remap.push((d.binding, binding));
            descriptors.push(d);
        }
        let stage = binder::StagePlan {
            flags: MESH,
            remap,
            push_offset: 0,
            push_dwords: 0,
            user: vec![],
            user_at: 0,
            strides: vec![],
            meshlet_base: None,
        };
        (
            BindPlan::fixture(bindings, slots, vec![stage], vec![], vec![]),
            descriptors,
        )
    }

    #[test]
    fn remapped_banks_keep_leases_and_detach_only_their_slots() -> Result<()> {
        let (mut plan, d) = fixture();
        let other = (
            SlotKey {
                slot: 27,
                ..plan.slots[0].0
            },
            SlotTarget::Vertex { binding: 11 },
        );
        plan.slots.push(other);
        let destinations = [
            destination(&plan, &d, &BANKS[0], 120)?,
            destination(&plan, &d, &BANKS[1], 180)?,
        ];
        let lease = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let views = [1, 2].map(|v| TexelBinding {
            view: vk::BufferView::from_raw(v),
            lease: lease.clone(),
        });
        let writes = attach(&mut plan, destinations, views)?;
        drop(lease);
        assert!(weak.upgrade().is_some());
        assert_eq!([writes[0].binding, writes[1].binding], [7, 3]);
        assert!(plan.bindings.iter().all(|b| b.slot.is_none()));
        assert!(
            plan.slots[..2]
                .iter()
                .all(|(_, t)| *t == SlotTarget::Unused)
        );
        assert_eq!(plan.slots[2], other);
        drop(writes);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn reject_unproven_bank_inputs_before_detaching() -> Result<()> {
        let (mut plan, mut d) = fixture();
        let destinations = [
            destination(&plan, &d, &BANKS[0], 120)?,
            destination(&plan, &d, &BANKS[1], 180)?,
        ];
        let views = [1, 0].map(|v| TexelBinding {
            view: vk::BufferView::from_raw(v),
            lease: Arc::new(()),
        });
        assert!(attach(&mut plan, destinations, views).is_err());
        assert!(plan.bindings.iter().all(|b| b.slot.is_some()));
        assert!(plan.slots.iter().all(|(_, t)| *t != SlotTarget::Unused));
        assert!(destination(&plan, &d, &BANKS[1], 120).is_err());
        d[1].writable = true;
        assert!(destination(&plan, &d, &BANKS[1], 180).is_err());
        d[1].writable = false;
        plan.stages[0].remap.push((4, 3));
        assert!(destination(&plan, &d, &BANKS[1], 180).is_err());
        Ok(())
    }
}
