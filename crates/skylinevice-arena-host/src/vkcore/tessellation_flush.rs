//! 00313427..00313792 dispatches meshlet_tessellation CS674 after bin 15.
use super::*;
use crate::startup_reader_draws::{BufferSlice, SlotTarget, Table, TexelBinding};
use sv_shader::{Comp, DescKind};

fn scalars(cursor: u32) -> Result<[u32; 4]> {
    ensure!(cursor & 15 == 15, "CS674 flush before bin 15 at cursor {cursor:#x}");
    // USER[2..6]. The second word is the first bin in this group.
    Ok([0x0010_0010, cursor & !15, 0x0001_134f, 32])
}

pub(super) fn prepare(image: usize, plan: &BindPlan, cursor: u32) -> Result<(ComputeBinds, [u32; 4])> {
    let values = scalars(cursor)?;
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
        assert_eq!(scalars(15)?, [0x100010, 0, 0x1134f, 32]);
        assert_eq!(scalars(31)?, [0x100010, 16, 0x1134f, 32]);
        assert_eq!(scalars(0x12ff)?, [0x100010, 0x12f0, 0x1134f, 32]);
        Ok(())
    }

    #[test]
    fn flush_requires_the_last_bin() {
        for cursor in [0, 1, 14, 16, 30, 32, 0x12fe] {
            assert!(scalars(cursor).is_err());
        }
    }
}
