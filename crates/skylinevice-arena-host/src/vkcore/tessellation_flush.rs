//! 00313427..00313792 dispatches meshlet_tessellation CS674 after bin 15.
use super::*;
use crate::startup_reader_draws::{BufferSlice, SlotTarget, Table, TexelBinding};
use sv_shader::{Comp, DescKind};

// Full groups arrive before 0031384E increments the cursor. The
// 000AF8B3 list tail receives the next free index after all increments.
pub(super) fn scalars(first: u32, count: u32) -> Result<[u32; 4]> {
    ensure!(first & 15 == 0 && (1..=16).contains(&count), "invalid CS674 range {first}+{count}");
    Ok([0x0010_0000 | count, first, 0x0001_134f, 32])
}

pub(super) fn prepare(image: usize, plan: &BindPlan, first: u32, count: u32) -> Result<(ComputeBinds, [u32; 4])> {
    let values = scalars(first, count)?;
    ensure!(plan.bindings.len() == 3, "CS674 requires three output descriptors");
    let buffers = crate::startup_meshlet_resources::tessellation_buffers(image)?;
    let mut binds = ComputeBinds::default();
    let mut seen = [false; 3];
    for &(key, target) in &plan.slots {
        let SlotTarget::Descriptor { set: 0, binding, ty, .. } = target else {
            ensure!(target == SlotTarget::Unused, "unexpected CS674 target {target:?}");
            continue;
        };
        ensure!(key.table == Table::C && key.stage == 1, "unexpected CS674 output {key:?}");
        let (index, hash, bank) = match key.dword {
            0 => (0, 0xdd0b_fca7, 0),
            2 => (1, 0x75d5_81c9, 1),
            4 => (2, 0xe34f_247d, 3),
            _ => bail!("unexpected CS674 USER[0] field {key:?}"),
        };
        let id = engine_semantic_id(image, 1, hash);
        ensure!(id != 0 && id >> 2 == key.slot && !seen[index],
            "CS674 missing or duplicate semantic {hash:08X} at {key:?}");
        let planned = plan.bindings.iter().find(|b| b.binding == binding)
            .with_context(|| format!("CS674 binding {binding} missing"))?;
        ensure!(planned.slot == Some(key) && planned.ty == ty
            && planned.stages == vk::ShaderStageFlags::COMPUTE
            && matches!(planned.source, Source::Block { dword: 0, field, .. } if field == key.dword),
            "CS674 binding {binding} does not match USER[0] slot {key:?}");
        let lease = Arc::clone(&buffers[bank]);
        let resource = if bank == 3 {
            ensure!(ty == vk::DescriptorType::STORAGE_BUFFER && planned.kind == DescKind::StorageBuffer,
                "CS674 indirect output needs a storage buffer");
            let info = lease.binding();
            DescriptorResource::Buffer(BufferSlice {
                buffer: info.buffer, offset: info.offset, range: info.range, lease,
            })
        } else {
            ensure!(ty == vk::DescriptorType::STORAGE_TEXEL_BUFFER
                && planned.kind == (DescKind::TexelBuffer { storage: true, comp: Comp::Uint }),
                "CS674 output {hash:08X} needs a UINT storage texel buffer");
            binds.strides.push((binding, lease.uint_stride()?));
            DescriptorResource::Texel(TexelBinding {
                view: lease.uint_view().context("missing CS674 UINT view")?, lease,
            })
        };
        binds.writes.push(DescriptorWrite { set: 0, binding, ty, resource, sampler: vk::Sampler::null() });
        seen[index] = true;
    }
    ensure!(seen == [true; 3], "incomplete CS674 output set {seen:?}");
    Ok((binds, values))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flush_scalar_block_starts_at_the_first_bin_of_each_group() -> Result<()> {
        assert_eq!(scalars(0, 16)?, [0x100010, 0, 0x1134f, 32]);
        assert_eq!(scalars(16, 16)?, [0x100010, 16, 0x1134f, 32]);
        assert_eq!(scalars(0x12f0, 16)?, [0x100010, 0x12f0, 0x1134f, 32]);
        Ok(())
    }

    #[test]
    fn tail_uses_only_remaining_bins() {
        for count in 1..16 {
            assert_eq!(scalars(32, count).unwrap(), [0x100000 | count, 32, 0x1134f, 32]);
        }
        assert!(scalars(0, 0).is_err());
        assert!(scalars(16, 17).is_err());
        assert!(scalars(15, 1).is_err());
    }
}
