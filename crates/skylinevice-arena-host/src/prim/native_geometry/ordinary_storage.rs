//! Direct model shadows share the meshlet, transform and projection slots
//! with job 65. PS2971 additionally reads the material row and alpha atlas.
use super::*;
use crate::native_geometry::mesh_route::caster_push;
use sv_frame::frame_graph::JobCtx;

pub(in crate::native_geometry::depth_lists) fn prepare(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    camera: &DepthProjection,
    packet: &Packet,
) -> Result<Storage> {
    let program = packet.program.as_ref().context("missing shadow program")?;
    let mesh = packet.mesh.as_ref().context("missing model mesh")?;
    ensure!(mesh.visibility == 0, "model needs indirect visibility");
    let linked = packet.linked.as_ref().context("missing model link")?;
    let user = PassUserData::from_link_bytes(linked.link.user)?;
    let mut plan = linked.plan.clone();
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: limits belong to this live physical device.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    let mut writes = inline(packet, &mut plan, &user, &limits)?;
    let alpha = mesh.fragment_stage.is_some();
    if alpha {
        let b = plan
            .bindings
            .iter()
            .find(|b| {
                b.stages == vk::ShaderStageFlags::FRAGMENT
                    && b.slot.is_some_and(|k| {
                        k.table == Table::A && k.slot == 150 && k.stage == 0 && k.dword == 116
                    })
            })
            .context("missing pixel material scalar")?;
        ensure!(
            b.ty == vk::DescriptorType::STORAGE_BUFFER,
            "alpha record type"
        );
        let record = b.binding;
        writes.extend(caster_alpha::prepare(
            m, packet, &mut plan, record, &limits,
        )?);
    } else {
        ensure!(
            !packet.plan.ops.iter().any(|op| matches!(
                op,
                crate::native_geometry::world_material::MaterialOp::PendingScalar { .. }
            )),
            "unclaimed model scalar"
        );
    }
    let slots = Slots::new(linked.slot, camera.t_id, camera.p_id)?;
    let mut strides = BTreeMap::new();
    let mut pair = None;
    let mut errors = Vec::new();
    for b in &plan.bindings {
        if b.immutable.is_some() || writes.iter().any(|v| v.binding == b.binding) {
            continue;
        }
        let result = (|| -> Result<_> {
            let key = b.slot.context("missing model slot")?;
            if let Ok(role) = slots.role(&user, &b.source, key) {
                return common(packet, camera, role, b, &limits);
            }
            if key.table == Table::A && key.slot == 283 {
                let rows = super::super::depth_frame_rows::Snapshot::capture(m)?
                    .upload(ctx, camera.frame)?;
                let (_, row) = rows
                    .into_iter()
                    .find(|(slot, _)| *slot == key.slot)
                    .context("frame row")?;
                return cascade_inputs::buffer(b, row, &limits);
            }
            let programs: Vec<_> = program.pass.stages.iter().map(|s| s.program()).collect();
            cascade_inputs::shared_bound(
                m,
                camera.frame,
                ctx,
                packet.plan.image,
                b,
                key,
                &mut pair,
                &mut strides,
                &limits,
                None,
                || {
                    Ok(
                        crate::startup_sv_pixel_binding::binder::read_only_storage_buffer(
                            &plan, &programs, key,
                        ),
                    )
                },
            )
        })();
        match result {
            Ok(write) => writes.push(write),
            Err(e) => errors.push(format!("binding {} {:?} {e:#}", b.binding, b.slot)),
        }
    }
    ensure!(errors.is_empty(), "ordinary resources {errors:?}");
    ensure!(
        plan.owner_claims.is_empty() && linked.link.misses.is_empty(),
        "unclaimed model resources {:?}",
        plan.owner_claims
    );
    for b in &plan.bindings {
        ensure!(
            writes
                .iter()
                .filter(|v| v.set == 0 && v.binding == b.binding && v.ty == b.ty)
                .count()
                == usize::from(b.immutable.is_none()),
            "model binding {}",
            b.binding
        );
    }
    let required = &program.pass.required_zero_user_bits;
    let (push, selector_dword) = if plan.value_dwords.is_empty() && required.is_empty() {
        (caster_push::component(&mut plan, &strides)?, 0)
    } else if !alpha && required.as_slice() == [(8, 1 << 28)] {
        // The prebound cascadeshadows VS28 reads USER[8] bit 28.
        // Each 002E2040 invocation supplies one geometry with no list.
        (caster_push::pack(&mut plan, 0, &strides)?, 8)
    } else {
        ensure!(
            required.iter().all(|&(i, b)| i == 10 && b == (1 << 28)),
            "ordinary selector {required:?}"
        );
        (caster_push::wind(&mut plan, 0, &strides)?, 10)
    };
    Ok(Storage {
        plan,
        frame: camera.frame,
        writes,
        push,
        selector_dword,
    })
}
