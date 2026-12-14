//! 0637A2EF -> 05C4DC41 -> 06037580. A null graphics slot alone
//! cannot establish absence when the component selects its own views.
use super::*;
#[path = "cascade_aux_index.rs"]
mod index;

#[derive(Debug, PartialEq)]
enum Selection {
    Inherit,
    Active(usize),
    Fallback(usize),
}

fn active(m: &dyn TitleMemory, owner: usize, slot: u8) -> Result<Option<usize>> {
    if owner == 0 {
        return Ok(None);
    }
    owner
        .checked_add(0x99)
        .context("component owner overflow")?;
    if m.u32_at(owner + 0x10)? != 1 {
        return Ok(None);
    }
    let vt = m.u64_at(owner)? as usize;
    ensure!(
        vt >= 0x14 && vt.checked_add(0x28).is_some(),
        "invalid component vtable"
    );
    if m.u64_at(vt + 0x20)? as usize != m.global(0x11550) && m.u32_at(vt - 0x14)? != 0 {
        return Ok(None);
    }
    let constants = m.u64_at(owner + 0x48)? as usize;
    Ok((constants != 0
        && m.u64_at(owner + 0x38)? != 0
        && (slot == 255 || m.u8_at(owner + 0x98)? == slot))
        .then_some(constants))
}

fn select(m: &dyn TitleMemory, proxy: usize, item: u32, lod: u8) -> Result<Selection> {
    let source = m.u64_at(proxy + 0x158)? as usize;
    ensure!(source != 0, "missing auxiliary source");
    source
        .checked_add(0x384)
        .context("auxiliary source overflow")?;
    ensure!(item < 64, "auxiliary mask index {item}");
    if m.u32_at(source + 0x378 + 4 * (item as usize / 32))? & (1 << (item & 31)) == 0 {
        // No per-component override. Caller verified the current graphics slot.
        return Ok(Selection::Inherit);
    }
    let slot = index::slot(m, source, lod)?;
    let id = u32::from(m.u16_at(source + 0xd8)?);
    if m.u32_at(source + 0x380)? != u32::MAX && id < m.u32_at(m.global(0x0e63_da04))? {
        let table = m.global_ptr(0x0e63_da08)?;
        ensure!(table != 0, "missing auxiliary table");
        let row = table
            .checked_add(16 * id as usize)
            .context("auxiliary row overflow")?;
        row.checked_add(16).context("auxiliary row span")?;
        if m.u16_at(row)? != 0 {
            let owner = m.u64_at(row + 8)? as usize;
            if let Some(constants) = active(m, owner, slot)? {
                return Ok(Selection::Active(constants));
            }
        }
    }
    Ok(Selection::Fallback(index::resolve_slot(m, source, slot)?))
}

fn view(m: &dyn TitleMemory, owner: usize) -> Result<usize> {
    ensure!(owner != 0, "missing auxiliary buffer");
    let at = owner.checked_add(0x28).context("auxiliary view overflow")?;
    Ok(m.u64_at(at)? as usize)
}

pub(super) fn write(
    ctx: &mut JobCtx<'_>,
    frame: sv_frame::FrameGeneration,
    strides: &mut BTreeMap<u32, u32>,
    limits: &vk::PhysicalDeviceLimits,
    inherited_null: bool,
    m: &dyn TitleMemory,
    proxy: usize,
    item: u32,
    lod: u8,
    packet: &Packet,
    b: &PlannedBinding,
    key: SlotKey,
) -> Result<Option<DescriptorWrite>> {
    let plan = &packet.plan;
    let pass = plan
        .readiness
        .effect(plan.name)
        .and_then(|e| e.pass(packet.selector as usize, packet.relative as usize))
        .context("missing auxiliary pass")?;
    // verify() already checked the mounted code hash for this ordinal.
    if !matches!(&pass.stages, PassStages::Graphics { vertex, fragment:None, .. } if vertex.ordinal==1423)
    {
        return Ok(None);
    }
    ensure!(
        b.ty == vk::DescriptorType::STORAGE_BUFFER
            && b.stages == vk::ShaderStageFlags::MESH_EXT
            && matches!((key.slot, b.binding), (833, 3) | (832, 5) | (130, 2)),
        "unexpected auxiliary shader"
    );
    let selected = select(m, proxy, item, lod)?;
    let record = match (&selected, key.slot) {
        (Selection::Active(address), 130) => {
            let mut bytes = [0u8; 16];
            m.read_gpu_input(*address, &mut bytes)?;
            let uploads = job::upload_depth_material_rows(ctx, frame, &[bytes])?;
            let [receipt] = uploads.as_slice() else {
                bail!("missing component constants")
            };
            ensure!(
                receipt.generation != 0 && receipt.range >= 16,
                "invalid component constants"
            );
            return buffer(b, receipt.buffer_slice(), limits).map(Some);
        }
        (Selection::Active(_), 833) => {
            let bank = m.u32_at(m.global(0x0e63_d94c))?;
            let owner = m.u64_at(m.global(0x0e63_d928) + 8 * bank as usize)? as usize;
            let record = view(m, owner)?;
            ensure!(
                record != 0,
                "missing active auxiliary bank {bank} owner={owner:x}"
            );
            record
        }
        (Selection::Fallback(f), 832) if *f != 0 => {
            let at = f.checked_add(0x10).context("fallback address")?;
            view(m, m.u64_at(at)? as usize)?
        }
        (Selection::Fallback(_), 832) => 0,
        (_, 130) => return Ok(None),
        _ if !inherited_null => return Ok(None),
        _ => 0,
    };
    if record != 0 {
        let native = crate::startup_reader_chokes::resolve_binding(plan.image, record)?
            .with_context(|| format!("unresolved auxiliary {selected:x?} view={record:x}"))?;
        return native_write(b, native, strides, limits).map(Some);
    }
    let pool = crate::vk_device::lock_renderer_pool()?;
    ensure!(
        pool.as_ref()
            .context("missing auxiliary renderer")?
            .enabled_shader_features
            .null_descriptor(),
        "component requires nullDescriptor"
    );
    Ok(Some(DescriptorWrite {
        set: 0,
        binding: b.binding,
        ty: b.ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Buffer(BufferSlice {
            buffer: vk::Buffer::null(),
            offset: 0,
            range: vk::WHOLE_SIZE,
            lease: std::sync::Arc::new(()),
        }),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn cascade_aux_distinguishes_inherited_null_from_local_resources() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x1158, 0x2000)?;
        m.put_u32(0x237c, 4)?;
        assert_eq!(select(&m, 0x1000, 2, 1)?, Selection::Inherit);
        m.put_u32(0x2380, u32::MAX)?;
        m.put_u32(0x20c8, u32::MAX)?;
        assert_eq!(select(&m, 0x1000, 34, 1)?, Selection::Fallback(0));
        m.put_u32(0x20c8, 1)?;
        m.put_u64(m.g(0x0e63_dc10), 0x3000)?;
        m.put_u32(m.g(0x0e63_dc18), 16)?;
        m.put_u64(0x3010, 0x4000)?;
        assert_eq!(select(&m, 0x1000, 34, 1)?, Selection::Fallback(0x4000));
        m.put_u32(0x5010, 1)?;
        m.put_u64(0x5000, 0x6000)?;
        m.put_u64(0x5048, 0x7000)?;
        m.put_u64(0x5038, 1)?;
        assert_eq!(active(&m, 0x5000, 0)?, Some(0x7000));
        assert_eq!(active(&m, 0x5000, 1)?, None);
        m.put_u32(0x5fec, 1)?;
        assert_eq!(active(&m, 0x5000, 0)?, None);
        Ok(())
    }
}
