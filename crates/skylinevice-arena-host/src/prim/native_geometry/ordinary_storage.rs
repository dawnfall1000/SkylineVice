//! Direct model shadows share the meshlet, transform and projection slots
//! with job 65. PS2971 additionally reads the material row and alpha atlas.
use super::*;
use super::{caster_storage::caster_wind, cascade_inputs::cascade_ripple};
use crate::{native_mainview::services, sched::startup_instance_culling};
use crate::native_geometry::mesh_route::{caster_push, proxy_bank};
use sv_frame::frame_graph::JobCtx;

pub(in crate::native_geometry::depth_lists) fn prepare(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    camera: &DepthProjection,
    packet: &Packet,
    instances: Option<(u16, &[[u8; 128]])>,
    carried: bool,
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
    let instanced = packet.plan.name == "standard_inst_dynamictint" && packet.plan.pass_ordinal == 19;
    ensure!(
        instances.is_some() == instanced && (!instanced || alpha),
        "particle instance input mismatch for {} pass {}",
        packet.plan.name,
        packet.plan.pass_ordinal
    );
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
    if let Some((semantic, records)) = instances {
        // VS112 PC3C8 reads USER[4]+30h. PC414 consumes the instance
        // range in one descriptor, so upload all rows without page gaps.
        ensure!(semantic != 0 && !records.is_empty(), "missing particle rows");
        let key = SlotKey {
            stage: 1,
            table: Table::A,
            slot: semantic >> 2,
            dword: 6,
        };
        let mut matches = plan.bindings.iter().filter(|b| b.slot == Some(key));
        let b = matches.next().with_context(|| format!("missing particle slot {key:?}"))?;
        ensure!(
            matches.next().is_none()
                && b.stages == vk::ShaderStageFlags::MESH_EXT
                && b.ty == vk::DescriptorType::STORAGE_BUFFER
                && b.immutable.is_none()
                && matches!(b.source, Source::Block { dword: 4, field: 6, class: Class::Buffer16 })
                && user.block_owner(4) == Some(1)
                && !writes.iter().any(|w| w.binding == b.binding),
            "unexpected particle instance binding {b:?}"
        );
        let rows = proxy_bank::metadata(packet.plan.image, records.as_flattened(), &limits)?;
        writes.push(cascade_inputs::buffer(b, rows, &limits)?);
    }
    let slots = Slots::new(linked.slot, camera.t_id, camera.p_id)?;
    let mut strides = BTreeMap::new();
    let mut pair = None;
    // The carried path issues direct draws. VS6680 PC128 tests USER[10]
    // bit 28. With the selector clear there are no queue bindings, so the
    // ripple and sampler relocations differ from the array variant.
    let direct_tree = carried && caster_wind::direct_tree(packet)?;
    let wind = direct_tree || (carried && packet.plan.pass_ordinal == 33 && caster_wind::selected(packet)?);
    let programs: Vec<_> = program.pass.stages.iter().map(|s| s.program()).collect();
    let mut errors = Vec::new();
    if wind {
        ensure!(program.bank_offsets.is_none() && alpha == direct_tree, "carried wind shader shape");
        match caster_wind::direct_samplers(packet.plan.image, &user, &mut plan, &programs) {
            Ok(w) => writes.extend(w),
            Err(e) => errors.push(format!("direct wind samplers {e:#}")),
        }
    }
    for b in &plan.bindings {
        if b.immutable.is_some() || writes.iter().any(|v| v.binding == b.binding)
            || (wind && cascade_ripple::direct_wind_private(b.binding))
        {
            continue;
        }
        let result = (|| -> Result<_> {
            let key = b.slot.context("missing model slot")?;
            if let Ok(role) = slots.role(&user, &b.source, key) {
                return common(packet, camera, role, b, &limits);
            }
            if carried && key.table == Table::A && key.stage == 1
                && let Some(stream) = caster_storage::carried_stream(
                    m, packet.plan.image, packet.item.proxy, key.slot,
                )?
            {
                return cascade_inputs::native_write(b, stream, &mut strides, &limits);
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
            if wind {
                let image = packet.plan.image;
                if let Some(native) = caster_wind::input(
                    m, image, packet.item.proxy, key, b, &plan, &programs,
                )? {
                    return cascade_inputs::native_write(b, native, &mut strides, &limits);
                }
                if key.table == Table::A && key.stage == 0 && matches!(key.dword, 118 | 30) {
                    let mut row = None;
                    services::with_job_recording(&mut |rec| {
                        ensure!(rec.key == Some(camera.frame), "carried wind frame changed");
                        row = startup_instance_culling::caster_row(image, rec, key.slot)?;
                        Ok(())
                    })?;
                    if let Some((slice, stride)) = row {
                        ensure!(crate::startup_sv_pixel_binding::binder::read_only_storage_buffer(
                            &plan, &programs, key,
                        ), "carried wind geometry access {key:?}");
                        strides.insert(b.binding, stride);
                        return cascade_inputs::buffer(b, slice, &limits);
                    }
                }
            }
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
                carried.then_some(packet),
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
    if wind && let Err(e) = cascade_ripple::direct_wind(m, packet, &mut plan, &mut writes, &limits) {
        errors.push(format!("direct wind ripple {e:#}"));
    }
    ensure!(errors.is_empty(), "ordinary resources {errors:?}");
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
    let (push, selector_dword) = if instanced || (packet.plan.name == "standard_fur_ground" && packet.plan.pass_ordinal == 33) {
        // VS112 uses the direct meshlet/instance division when USER[8] bit 28 is clear.
        ensure!(
            required.iter().all(|&(i, bits)| i == 8 && bits == 1 << 28),
            "direct USER8 selector {required:?}"
        );
        (caster_push::pack(&mut plan, 0, &strides)?, 8)
    } else if plan.value_dwords.is_empty() && required.is_empty() {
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
    // The push owner consumes each stride claim after validating the
    // relocated binding against the native buffer supplied above.
    ensure!(
        plan.owner_claims.is_empty() && linked.link.misses.is_empty(),
        "unclaimed model resources {:?}",
        plan.owner_claims
    );
    Ok(Storage {
        plan,
        frame: camera.frame,
        writes,
        push,
        selector_dword,
    })
}
