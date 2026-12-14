//! VS5146 pass 23. Original mesh bindings identify the engine block fields.
//! Only the linked plan determines their Vulkan descriptor destinations.
use super::*;
use crate::startup_reader_draws::SlotTarget;
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim};

pub(in crate::native_geometry) fn destination(
    plan: &BindPlan,
    original: u32,
    semantic: impl Fn(u8, u32) -> u16,
) -> Result<(&PlannedBinding, SlotKey)> {
    // Engine stage, table, byte offset and semantic hash from the mounted pass.
    let (stage, table, byte, hash): (u8, Table, u16, u32) = match original {
        1 => (1, Table::F, 0x050, 0x0748_7391),
        5 => (1, Table::A, 0x040, 0x1d97_0b17),
        8 => (1, Table::A, 0x010, 0x5ca7_cb60),
        10 => (1, Table::A, 0x030, 0x314b_8c17),
        12 => (0, Table::A, 0x200, 0x0048_742c),
        13 => (2, Table::F, 0x008, 0x9dbd_8609),
        15 => (0, Table::B, 0x580, 0xbbd2_0f53),
        16 => (0, Table::A, 0x170, 0x291c_28ec),
        17 => (0, Table::B, 0x700, 0x92b1_b5ae),
        18 => (0, Table::B, 0x440, 0x7cc9_1648),
        19 => (0, Table::B, 0x6c0, 0x0d03_90fd),
        _ => bail!("unhandled VS5146 binding {original}"),
    };
    let (namespace, class, ty, kind) = match table {
        Table::F => (
            3,
            Class::Address8,
            vk::DescriptorType::STORAGE_BUFFER,
            DescKind::StorageBuffer,
        ),
        Table::A => (
            0,
            Class::Buffer16,
            vk::DescriptorType::STORAGE_BUFFER,
            DescKind::StorageBuffer,
        ),
        Table::B => (
            0,
            Class::Image32,
            vk::DescriptorType::SAMPLED_IMAGE,
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
        ),
        _ => bail!("unexpected VS5146 table {table:?}"),
    };
    let id = semantic(namespace, hash);
    ensure!(
        id != 0,
        "unpublished VS5146 b{original} semantic {hash:08x}"
    );
    let field = byte / 8;
    let key = SlotKey {
        stage,
        table,
        slot: id >> 2,
        dword: field,
    };
    let source = Source::Block {
        dword: 2 + 2 * u16::from(stage),
        field,
        class,
    };

    let mesh = vk::ShaderStageFlags::MESH_EXT;
    let mut stages = plan.stages.iter().filter(|s| s.flags == mesh);
    let stage = stages.next().context("missing VS5146 mesh stage")?;
    let mut remaps = stage.remap.iter().filter(|(src, _)| *src == original);
    let &(_, binding) = remaps
        .next()
        .with_context(|| format!("missing VS5146 b{original} remap"))?;
    let mut rows = plan.bindings.iter().filter(|row| row.binding == binding);
    let row = rows
        .next()
        .with_context(|| format!("missing VS5146 destination {binding}"))?;
    ensure!(
        stages.next().is_none()
            && remaps.next().is_none()
            && stage
                .remap
                .iter()
                .filter(|(_, dst)| *dst == binding)
                .count()
                == 1
            && rows.next().is_none(),
        "ambiguous VS5146 remap {original} -> {binding}"
    );
    ensure!(
        row.slot == Some(key)
            && row.source == source
            && row.stages == mesh
            && row.ty == ty
            && row.kind == kind
            && row.detail == BindingDetail::Single
            && row.immutable.is_none(),
        "VS5146 b{original} semantic {hash:08x} expected {key:?} {source:?}, got {row:?}"
    );
    let expected = SlotTarget::Descriptor {
        set: 0,
        binding,
        ty,
        sampler: vk::Sampler::null(),
        shader_offset_ok: false,
    };
    let mut targets = plan.slots.iter().filter(|(slot, _)| *slot == key);
    ensure!(
        targets.next().map(|(_, t)| *t) == Some(expected) && targets.next().is_none(),
        "ambiguous or stale VS5146 target {key:?} binding={binding}"
    );
    Ok((row, key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_sv_pixel_binding::binder::StagePlan;

    fn fixture() -> BindPlan {
        let key = SlotKey {
            stage: 2,
            table: Table::F,
            slot: 134,
            dword: 1,
        };
        let ty = vk::DescriptorType::STORAGE_BUFFER;
        let flags = vk::ShaderStageFlags::MESH_EXT;
        let row = PlannedBinding {
            binding: 27,
            ty,
            stages: flags,
            slot: Some(key),
            immutable: None,
            source: Source::Block {
                dword: 6,
                field: 1,
                class: Class::Address8,
            },
            detail: BindingDetail::Single,
            kind: DescKind::StorageBuffer,
        };
        let target = SlotTarget::Descriptor {
            set: 0,
            binding: 27,
            ty,
            sampler: vk::Sampler::null(),
            shader_offset_ok: false,
        };
        let stage = StagePlan {
            flags,
            remap: vec![(13, 27)],
            push_offset: 0,
            push_dwords: 0,
            user: vec![],
            user_at: 0,
            strides: vec![],
            meshlet_base: None,
        };
        BindPlan::fixture(vec![row], vec![(key, target)], vec![stage], vec![], vec![])
    }

    fn semantic(class: u8, hash: u32) -> u16 {
        assert_eq!((class, hash), (3, 0x9dbd_8609));
        134 << 2
    }

    #[test]
    fn relocated_stage_two_address_requires_the_exact_field_and_target() -> Result<()> {
        let mut plan = fixture();
        let (row, key) = destination(&plan, 13, semantic)?;
        assert_eq!(row.binding, 27);
        assert_eq!(key, plan.slots[0].0);
        assert!(destination(&plan, 13, |_, _| 0).is_err());
        assert!(destination(&plan, 13, |_, _| 135 << 2).is_err());
        plan.slots[0].1 = SlotTarget::Unused;
        assert!(destination(&plan, 13, semantic).is_err());
        let mut plan = fixture();
        plan.bindings[0].source = Source::Block {
            dword: 4,
            field: 1,
            class: Class::Address8,
        };
        assert!(destination(&plan, 13, semantic).is_err());
        Ok(())
    }

    #[test]
    fn duplicate_source_destination_or_slot_is_ambiguous() {
        for extra in [(13, 28), (14, 27)] {
            let mut plan = fixture();
            plan.stages[0].remap.push(extra);
            assert!(destination(&plan, 13, semantic).is_err());
        }
        let mut plan = fixture();
        plan.slots.push(plan.slots[0]);
        assert!(destination(&plan, 13, semantic).is_err());
    }
}
