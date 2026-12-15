//! Pass 57 publications shared with the engine graphics table at context +40h.
use super::*;
use sv_prim::startup_reader_draws::copy_transfer::buffer_root;

fn source(mem: &dyn TitleMemory, key: SlotKey) -> Result<Option<(usize, usize)>> {
    let (semantic, cell) = match (key.table, key.slot) {
        (Table::A, 49) => (0x0B9A_D9D8, 0x0B9A_D9E0), // 0093422F
        (Table::A, 35) => (0x0B9A_D750, 0x0B9A_D758), // 00934323
        (Table::B, 66) => (0x0BF6_E8A4, 0x0BF6_E8B0), // 0093439D
        _ => return Ok(None),
    };
    let id = mem.u16_at(mem.global(semantic))?;
    if id == 0 || id >> 2 != key.slot {
        return Ok(None);
    }
    let object = mem.global_ptr(cell)?;
    if object == 0 {
        return Ok(None);
    }
    object
        .checked_add(0x2f)
        .context("cascade view address overflow")?;
    Ok(Some((object, mem.u64_at(object + 0x28)? as usize)))
}

pub(super) fn resolve(
    mem: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
    carried: Option<&Packet>,
) -> Result<Option<NativeBinding>> {
    if key.table == Table::A && key.slot == 609 && key.stage == 1 {
        return rotating_geometry(mem, image, key, carried).map(Some);
    }
    let Some((object, record)) = source(mem, key)? else {
        return Ok(None);
    };
    // startup_prim_grid_roots::root_record can publish an inline auxiliary
    // with an empty descriptor. Use the same lease and window as the skin
    // flush. A separate view owns its own range and must resolve as written.
    if key.table == Table::A
        && (record == 0 || object.checked_add(0x40) == Some(record))
        && let Some(root) = buffer_root(image, object)?
    {
        return Ok(Some(NativeBinding::Buffer {
            owner: "cascade skin workspace",
            buffer: root.buffer,
            offset: root.base,
            range: root.size,
            shader_offset: 0,
            element_stride: None,
            format: None,
            lease: root.lease,
        }));
    }
    if key.table == Table::B {
        return fixed_sampled_as(mem, image, object, record, vk::ImageViewType::TYPE_2D)
            .map(Some)
            .with_context(|| format!("B66 object {object:#x} view {record:#x}"));
    }
    if record == 0 {
        return Ok(None);
    }
    crate::startup_reader_chokes::resolve_binding(image, record)
}

// VS30 PCs 4F8..5A4 set the lane mask before either A609 read.
// The inline vertex descriptor is exactly the leased root in depth_storage.
fn excludes_rotation(packet: &Packet) -> Result<bool> {
    let plan = &packet.plan;
    let mesh = packet.mesh.as_ref().context("missing carried mesh")?;
    let id = mesh.vertex_stage;
    if plan.name != "cascadeshadows" || plan.pass_ordinal != 2
        || (id.family, id.ordinal) != (0, 30) || mesh.fragment_stage.is_some()
    {
        return Ok(false);
    }
    let effect = plan.readiness.effect(plan.name).context("missing carried effect")?;
    let pass = effect.passes.get(2).context("missing carried pass")?;
    let input = sv_shader::fxdb::pass_stage_input(&plan.readiness, &pass.stages, id)?;
    if sv_shader::fnv1a64(input.code) != 0xf2f3_6754_076a_c8dc {
        return Ok(false);
    }
    sv_prim::startup_rawview_pool::vertex_excludes_rotation(
        plan.image, mesh.vertex_root, &mesh.vertex, mesh.vertex_bytes,
    )
}

// 0299452B resolves A1F59E16 into E67604A. 02604691..4783 and
// 063F45EC..4699 publish the current child, not the companion view.
fn rotating_geometry(
    mem: &dyn TitleMemory, image: usize, key: SlotKey, carried: Option<&Packet>,
) -> Result<NativeBinding> {
    let id = crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0xa1f5_9e16);
    ensure!(id >> 2 == key.slot, "rotating geometry semantic {id:#x}");
    let tls = crate::native_geometry::title_mem::guest_tls().context("missing rotation TLS")?;
    let (object, record) = crate::native_mainview::current_rotation_view(mem, tls)?;
    ensure!(record != 0, "A609 child {object:#x} has no primary view");
    // 025CEE44..5D creates 0x28000 structured elements per child.
    // Resolve generation and pin the initialized allocation under one lock.
    const STRIDE: u32 = 16;
    const RANGE: u64 = 0x28000 * STRIDE as u64;
    let unused = match carried {
        Some(packet) if key.dword == 4 => excludes_rotation(packet)?,
        _ => false,
    };
    let lease = sv_prim::startup_prim_misc::with_owner(image, |owner| {
        let desc = owner.descriptor(record)?;
        if unused {
            // The shader declares the descriptor but cannot execute an indexed
            // read for this vertex allocation. Pin the real selected alias
            // without promoting any unwritten bytes to initialized state.
            let (buffer, bytes) = owner.root_buffer(object).context("A609 root retired")?;
            ensure!(desc.buffer == Some(buffer.handle()) && bytes == RANGE
                && desc.element_stride == Some(STRIDE) && desc.range == RANGE
                && desc.offset == 0, "A609 unused alias mismatch");
            return Ok(buffer);
        }
        owner.structured_lane(object, record, desc.generation, STRIDE, RANGE)
    })
    .with_context(|| format!("A609 child {object:#x} view {record:#x}"))?
    .context("A609 rotating owner retired")?;
    Ok(NativeBinding::Buffer {
        owner: "cascade rotating geometry",
        buffer: lease.handle(),
        offset: 0,
        range: RANGE,
        shader_offset: 0,
        element_stride: Some(STRIDE),
        format: None,
        lease,
    })
}

// Resolve the same graphics publications as the water pass without replaying
// its writes or advancing the surface selector from inside a shadow callback.
pub(super) fn shadow(
    mem: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
    b: &PlannedBinding,
    pair: &mut Option<crate::native_geometry::mesh_route::ShadowPair>,
) -> Result<Option<NativeBinding>> {
    if key.table == Table::B
        && let Some(SlotView::Native(view)) =
            crate::native_geometry::mesh_route::shared_sampled_image(
                mem, image, key, &b.kind, pair,
            )?
    {
        return Ok(Some(view));
    }
    let Some(object) = crate::native_mainview::shadow_source(mem, key.table, key.slot)? else {
        return Ok(None);
    };
    ensure!(object != 0, "missing ripple object");
    let field = object.checked_add(0x28).context("ripple object overflow")?;
    let record = mem.u64_at(field)? as usize;
    ensure!(record != 0, "ripple object {object:#x} has no view");
    if key.table == Table::A {
        return crate::startup_reader_chokes::resolve_binding(image, record)
            .with_context(|| format!("ripple buffer {object:#x} view {record:#x}"));
    }
    ripple_image(mem, image, b, object, record).map(Some)
}

pub(super) fn ripple_image(
    mem: &dyn TitleMemory,
    image: usize,
    b: &PlannedBinding,
    object: usize,
    record: usize,
) -> Result<NativeBinding> {
    use sv_shader::{DescKind, ImageDim};
    let expected = match b.kind {
        DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            ..
        } => vk::ImageViewType::TYPE_2D,
        DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: true,
            ms: false,
            ..
        } => vk::ImageViewType::TYPE_2D_ARRAY,
        DescKind::SampledImage {
            dim: ImageDim::D3,
            arrayed: false,
            ms: false,
            ..
        } => vk::ImageViewType::TYPE_3D,
        _ => bail!("unsupported ripple image {:?}", b.kind),
    };
    fixed_sampled_as(mem, image, object, record, expected)
        .with_context(|| format!("ripple {object:#x} view {record:#x} {expected:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn cascade_views_follow_live_semantics_and_table() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (table, slot, semantic, cell) in [
            (Table::A, 49u16, 0x0B9A_D9D8, 0x0B9A_D9E0),
            (Table::A, 35, 0x0B9A_D750, 0x0B9A_D758),
            (Table::B, 66, 0x0BF6_E8A4, 0x0BF6_E8B0),
        ] {
            let key = SlotKey {
                stage: 1,
                table,
                slot,
                dword: 0,
            };
            let object = usize::from(slot) << 12;
            mem.put_u64(mem.g(cell), object as u64)?;
            mem.put_u64(object + 0x28, 0x0910)?;
            mem.write(mem.g(semantic), &((slot + 1) << 2).to_le_bytes())?;
            assert_eq!(source(&mem, key)?, None);
            mem.write(mem.g(semantic), &((slot << 2) | 3).to_le_bytes())?;
            assert_eq!(source(&mem, key)?, Some((object, 0x0910)));
            let other = if table == Table::A {
                Table::B
            } else {
                Table::A
            };
            assert_eq!(
                source(
                    &mem,
                    SlotKey {
                        table: other,
                        ..key
                    }
                )?,
                None
            );
        }
        Ok(())
    }
}
