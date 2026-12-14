//! 001AD5D0. Keep queue selection, instance streams and per-slice indices
//! separate from the direct model transform path.
#[path = "caster_wind.rs"]
mod caster_wind;
#[path = "caster_wind_map.rs"]
mod caster_wind_map;
use super::super::{
    caster_indices, caster_segment,
    caster_sources::{self, Source as Stream},
    depth_frame_rows,
};
use super::*;
use crate::{
    native_geometry::mesh_route::{caster_push, proxy_bank, proxy_contract, proxy_primary},
    native_mainview::services,
    sched::startup_instance_culling::{self, ProxyCommand},
    startup_reader_chokes as chokes,
    startup_sv_pixel_binding::binder,
};
use sv_frame::frame_graph::JobCtx;
use sv_prim::startup_ctx_inline_buffer::InlineBuffer;

fn cpu(image: usize, base: usize, count: u32, stride: u32) -> Result<NativeBinding> {
    let bytes = count.checked_mul(stride).context("caster byte count")?;
    ensure!(base != 0 && bytes != 0, "empty caster stream");
    base.checked_add(bytes as usize).context("caster address")?;
    chokes::resolve_inline(image, &InlineBuffer::from_engine(base, bytes, stride, 0)?)
}

fn view(image: usize, record: usize) -> Result<NativeBinding> {
    ensure!(record != 0, "null caster record");
    chokes::resolve_binding(image, record)?
        .with_context(|| format!("unresolved caster view {record:x}"))
}

fn optional(m: &dyn TitleMemory, image: usize, tls: usize) -> Result<NativeBinding> {
    // 06540230 uses the synthesized dword view only when no bitset exists.
    let bits = m.u64_at(tls - 0x1098)? as usize;
    if bits == 0 {
        let record = m.global_ptr(0xc08bb08)?;
        if record != 0 {
            return view(image, record);
        }
        let lease = crate::startup_row180_synthesized_buffers::acquire(
            image,
            sv_core::sym!("Row180SynthesizedBuffersCells40C08BB08"),
        )?
        .context("missing row180 bitset")?;
        let info = lease.storage();
        ensure!(
            info.range == 256 * 4,
            "unexpected fallback bitset range {}",
            info.range
        );
        return Ok(NativeBinding::Buffer {
            owner: "row180-synthesized",
            buffer: info.buffer,
            offset: info.offset,
            range: info.range,
            element_stride: Some(4),
            shader_offset: 0,
            format: None,
            lease,
        });
    }
    let n = m.u32_at(bits.checked_add(12).context("bitset")?)?;
    ensure!(n <= i32::MAX as u32, "negative caster bit count");
    cpu(image, m.u64_at(bits)? as usize, n.div_ceil(32), 4)
}

/// 06349CAE, 0634A044, 0634A0E9 and 0634A17D. Resolve the actual
/// storage before accepting a stride from the vertex program.
pub(in crate::native_geometry) fn billboard_stride(
    m: &dyn TitleMemory,
    image: usize,
    tls: usize,
    source: usize,
    slice: i32,
    b: &PlannedBinding,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<(DescriptorWrite, u32)> {
    let key = b.slot.context("missing billboard stream slot")?;
    ensure!(key.table == Table::A, "billboard stream {key:?}");
    let matches = |va| -> Result<bool> {
        let id = m.u16_at(m.global(va))?;
        Ok(id != 0 && id >> 2 == key.slot)
    };
    let record = m.u64_at(source)? as usize;
    ensure!(record != 0, "missing billboard source record");
    let (native, expected) = if matches(0x0bf2_b140)? {
        let base = m.u64_at(source + 0x48)? as usize;
        let count = m.u32_at(record + 8)?;
        if base != 0 {
            let table = m.u64_at(source + 0x80)? as usize;
            let memory = crate::vk_device::with_startup_device(|instance, physical, _| {
                // SAFETY: this is the live physical device of the recording pool.
                Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
            })?;
            let mut lanes = None;
            services::with_job_recording(&mut |rec| {
                lanes = Some(startup_instance_culling::billboard_lanes(
                    image,
                    rec,
                    table,
                    source,
                    u32::try_from(slice)?,
                    count,
                    limits.min_storage_buffer_offset_alignment,
                    &memory,
                )?);
                Ok(())
            })?;
            let write =
                cascade_inputs::buffer(b, lanes.context("missing billboard lanes")?, limits)?;
            return Ok((write, 4));
        }
        (view(image, m.global_ptr(0x0c08_baf8)?)?, Some(4))
    } else if matches(0x0bf2_b144)? {
        (optional(m, image, tls)?, Some(4))
    } else {
        let owner = if matches(0x0bf2_b142)? {
            m.u64_at(record + 0x68)? as usize
        } else if matches(0x0bf2_0ede)? {
            m.global_ptr(0x0bf2_b158)?
        } else {
            bail!("unknown billboard stream {key:?}")
        };
        ensure!(owner != 0, "missing billboard owner {key:?}");
        let at = owner.checked_add(0x28).context("billboard view overflow")?;
        (view(image, m.u64_at(at)? as usize)?, None)
    };
    let mut strides = BTreeMap::new();
    let write = cascade_inputs::native_write(b, native, &mut strides, limits)?;
    let actual = strides.get(&b.binding).copied();
    ensure!(
        actual.is_none() || expected.is_none() || actual == expected,
        "billboard stride {actual:?} expected {expected:?}"
    );
    Ok((
        write,
        actual.or(expected).context("untyped billboard stream")?,
    ))
}

fn stream(
    m: &dyn TitleMemory,
    image: usize,
    tls: usize,
    source: usize,
    lane: u32,
    slice: i32,
    slot: u16,
) -> Result<Option<(NativeBinding, u32)>> {
    let id = m.u16_at(m.global(0xbf6ec40))?;
    if id != 0 && slot == id >> 2 {
        let i =
            caster_indices::select(m, source, lane, slice)?.context("missing active index lane")?;
        ensure!(slot == i.slot, "caster slot changed");
        return Ok(Some((cpu(image, i.base, i.count, 4)?, 4)));
    }
    let id = m.u16_at(m.global(0xbf6ec42))?;
    if id != 0 && slot == id >> 2 {
        return Ok(Some((optional(m, image, tls)?, 4)));
    }
    for (id, s) in caster_sources::read(m, source)?.into_iter().flatten() {
        if id == slot {
            let buffer = match s {
                Stream::Cpu { base, count } => cpu(image, base, count, 64)?,
                Stream::View(v) => view(image, v)?,
            };
            return Ok(Some((buffer, 64)));
        }
    }
    Ok(None)
}

pub(in crate::native_geometry) fn billboard_inputs(
    ctx: &mut JobCtx<'_>,
    frame: sv_frame::FrameGeneration,
    m: &dyn TitleMemory,
    image: usize,
    wind_key: u64,
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
    writes: &mut Vec<DescriptorWrite>,
    limits: &vk::PhysicalDeviceLimits,
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut pair = None;
    let mut strides = BTreeMap::new();
    let mut rows = None;
    for b in &plan.bindings {
        if b.immutable.is_some() || writes.iter().any(|w| w.binding == b.binding) {
            continue;
        }
        let result = (|| -> Result<_> {
            let key = b.slot.context("missing billboard slot")?;
            if let Some(native) =
                caster_wind::billboard(m, image, wind_key, key, b, plan, programs)?
            {
                return cascade_inputs::native_write(b, native, &mut strides, limits);
            }
            if key.table == Table::A && matches!(key.slot, 283 | 286 | 144) {
                if rows.is_none() {
                    rows = Some(depth_frame_rows::Snapshot::capture(m)?.upload(ctx, frame)?);
                }
                let (_, row) = rows
                    .as_ref()
                    .context("frame rows")?
                    .iter()
                    .find(|(s, _)| *s == key.slot)
                    .context("frame row")?;
                return cascade_inputs::buffer(b, row.clone(), limits);
            }
            cascade_inputs::shared_bound(
                m,
                frame,
                ctx,
                image,
                b,
                key,
                &mut pair,
                &mut strides,
                limits,
                None,
                || Ok(binder::read_only_storage_buffer(plan, programs, key)),
            )
        })();
        match result {
            Ok(w) => writes.push(w),
            Err(e) => errors.push(format!("binding {} {e:#}", b.binding)),
        }
    }
    errors
}

pub(in crate::native_geometry::depth_lists) struct Prepared {
    pub(in crate::native_geometry::depth_lists) storage: Storage,
    pub(in crate::native_geometry::depth_lists) command: Result<ProxyCommand>,
}

pub(in crate::native_geometry::depth_lists) fn prepare(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    source: usize,
    lane: u32,
    slice: i32,
    base: u32,
    packet: &Packet,
    camera: &DepthProjection,
) -> Result<Prepared> {
    let image = packet.plan.image;
    let linked = packet.linked.as_ref().context("missing link")?;
    let program = packet.program.as_ref().context("missing shader")?;
    let mesh = packet.mesh.as_ref().context("missing caster mesh")?;
    ensure!(
        mesh.geometry == packet.item.source_geometry && linked.link.misses.is_empty(),
        "caster geometry or link mismatch"
    );
    let (table, segment, shift) =
        caster_segment::select(m, source, lane, slice, base, packet.item)?;
    let (args, word) =
        proxy_primary::arguments(m, source, segment, shift)?.context("absent private arguments")?;
    let lowered = &program.pass.mesh().lowered;
    let fragment = program
        .pass
        .stages
        .iter()
        .find(|s| s.flags == vk::ShaderStageFlags::FRAGMENT);
    let tree = super::caster_alpha::tree_pair(
        packet.plan.pass_ordinal,
        lowered.key.ordinal,
        fragment.map(|s| s.lowered.key.ordinal),
    );
    // VS6441 uses a compact ripple layout alongside the typed queue.
    // In particular b13 remains a live storage buffer.
    let tree_list = tree && lowered.key.ordinal == 6441;
    let tree_direct = tree && lowered.key.ordinal == 6442;
    let wind = (tree && !tree_list && !tree_direct) || caster_wind::selected(packet)?;
    let direct_list = wind || tree_direct;
    let wide = direct_list || tree_list;
    let nested = program.bank_offsets.is_some();
    let offsets = if let Some(offsets) = program.bank_offsets {
        offsets
    } else {
        // VS6471 and VS6682 PC0130/01E4..0208 index A150 directly by the
        // low 27 bits when bit 27 selects the list. No typed queue load.
        ensure!(
            word == 0 || (direct_list && word & 0x1800_0000 == 0x1800_0000),
            "list word {word:x} requires a queue variant"
        );
        let entry = packet
            .plan
            .readiness
            .effect(packet.plan.name)
            .context("caster effect")?;
        let pass = entry
            .pass(packet.selector as usize, packet.relative as usize)
            .context("caster pass")?;
        proxy_contract::offsets(&packet.plan.readiness, entry, pass)?
    };
    let programs: Vec<_> = program.pass.stages.iter().map(|s| s.program()).collect();
    let mut template = linked.plan.clone();
    let alpha_stage = match (
        packet.plan.name,
        packet.plan.pass_ordinal,
        lowered.key.ordinal,
    ) {
        ("prop_batch", 35, 1850) => Some(1984),
        ("prop_batch", 39, 1852) => Some(1986),
        ("trees_standard", 22, 6441) => Some(6390),
        ("trees_standard", 26, 6442) => Some(6391),
        _ if tree => Some(6423),
        _ => None,
    };
    let alpha = if let Some(expected) = alpha_stage {
        let pixel = fragment.context("missing alpha test")?;
        ensure!(
            pixel.lowered.key.ordinal == expected && offsets.0 == 0x3a0,
            "caster pixel or shared field changed"
        );
        Some(proxy_bank::split_lod_record(
            &mut template,
            lowered,
            &pixel.lowered,
        )?)
    } else {
        None
    };
    let (mut plan, private) = if nested {
        let (p, b) = proxy_bank::claim(&template, &programs, lowered, offsets)?;
        (p, b.to_vec())
    } else {
        let (p, b) = proxy_bank::claim_cleared(&template, lowered, offsets.0)?;
        (p, vec![b])
    };
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    let user = PassUserData::from_link_bytes(linked.link.user)?;
    let mut writes = inline(packet, &mut plan, &user, &limits)?;
    if let Some(record) = alpha {
        writes.extend(super::caster_alpha::prepare(
            m, packet, &mut plan, record, &limits,
        )?);
    }
    let mut errors = Vec::new();
    if wide {
        match caster_wind::samplers(image, &user, &mut plan, &programs) {
            Ok(w) => writes.extend(w),
            Err(e) => errors.push(format!("wind samplers {e:#}")),
        }
    }
    let mut strides = BTreeMap::new();
    let mut command = None;
    let (_, enabled) = super::super::depth_pipeline::renderer()?;
    let queue = services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(camera.frame), "caster frame changed");
        let rows = startup_instance_culling::proxy_rows(image, rec, table, args)?;
        if direct_list && !nested && word != 0 {
            let index = u64::from(word & 0x07ff_ffff);
            ensure!(
                (index + 1) * 4 <= rows.selection.range,
                "wind selection row {index} exceeds {} bytes",
                rows.selection.range
            );
        }
        let mut owner = template.clone();
        let extra = if nested {
            proxy_bank::bind(
                image, rec, &rows, &mut owner, &programs, lowered, enabled, offsets,
            )?
        } else {
            proxy_bank::bind_cleared(rec, &rows, &mut owner, lowered, offsets.0)?
        };
        ensure!(
            extra.iter().map(|w| w.binding).eq(private.iter().copied()),
            "queue binding mismatch"
        );
        writes.extend(extra);
        command = Some(rows.command);
        Ok(())
    });
    if let Err(e) = queue {
        errors.push(format!(
            "table={table:x} segment={segment} word={word:x} queue {e:#}"
        ));
    }
    let slots = Slots::new(linked.slot, camera.t_id, camera.p_id)?;
    let mut pair = None;
    for b in &plan.bindings {
        if b.immutable.is_some()
            || (wide && cascade_inputs::cascade_ripple::wind_private(packet, b.binding))
        {
            continue;
        }
        if private.contains(&b.binding) || writes.iter().any(|w| w.binding == b.binding) {
            continue;
        }
        let result = (|| -> Result<_> {
            let key = b.slot.context("missing slot")?;
            if let Ok(role) = slots.role(&user, &b.source, key) {
                if role != Role::Transform {
                    return common(packet, camera, role, b, &limits);
                }
            }
            if wind
                && let Some(native) = caster_wind::input(m, image, obj, key, b, &plan, &programs)?
            {
                return cascade_inputs::native_write(b, native, &mut strides, &limits);
            }
            if key.table == Table::A
                && let Some((native, expected)) =
                    match caster_indices::visibility(m, obj, key.slot)? {
                        Some(indices) => Some((cpu(image, indices.base, indices.count, 4)?, 4)),
                        None => stream(m, image, tls, source, lane, slice, key.slot)?,
                    }
            {
                binder::check_native(b, &native)?;
                let NativeBinding::Buffer {
                    buffer,
                    offset,
                    range,
                    lease,
                    element_stride,
                    shader_offset,
                    ..
                } = native
                else {
                    bail!("caster stream image")
                };
                ensure!(
                    shader_offset == 0
                        && range % u64::from(expected) == 0
                        && element_stride.is_none_or(|v| v == expected),
                    "stream size {range} stride {element_stride:?} bias {shader_offset}"
                );
                strides.insert(b.binding, expected);
                return cascade_inputs::buffer(
                    b,
                    BufferSlice {
                        buffer,
                        offset,
                        range,
                        lease,
                    },
                    &limits,
                );
            }
            if key.table == Table::A && matches!(key.slot, 283 | 286 | 144) {
                let rows = depth_frame_rows::Snapshot::capture(m)?.upload(ctx, camera.frame)?;
                let (_, row) = rows
                    .into_iter()
                    .find(|(s, _)| *s == key.slot)
                    .context("frame row")?;
                return cascade_inputs::buffer(b, row, &limits);
            }
            if key.table == Table::A && !matches!(key.slot, 143 | 284) {
                let mut row = None;
                services::with_job_recording(&mut |rec| {
                    ensure!(rec.key == Some(camera.frame), "caster geometry frame");
                    row = startup_instance_culling::caster_row(image, rec, key.slot)?;
                    Ok(())
                })?;
                if let Some((slice, stride)) = row {
                    strides.insert(b.binding, stride);
                    return cascade_inputs::buffer(b, slice, &limits);
                }
            }
            ensure!(
                matches!(key.table, Table::A | Table::B | Table::F),
                "unhandled caster slot {key:?}"
            );
            cascade_inputs::bound(
                m,
                camera.frame,
                ctx,
                packet,
                packet.item.proxy,
                0,
                b,
                key,
                &mut pair,
                &mut strides,
                &limits,
            )
        })();
        match result {
            Ok(w) => writes.push(w),
            Err(e) => errors.push(format!("binding {} {:?}: {e:#}", b.binding, b.slot)),
        }
    }
    if wide {
        if let Err(e) =
            cascade_inputs::cascade_ripple::wind(m, packet, &mut plan, &mut writes, &limits)
        {
            errors.push(format!("wind ripple {e:#}"));
        }
    }
    let push = if wide {
        caster_push::wind(&mut plan, word, &strides)
    } else {
        caster_push::pack(&mut plan, word, &strides)
    }
    .with_context(|| format!("strides={strides:?} inputs={errors:?}"))?;
    let command = (|| -> Result<_> {
        ensure!(errors.is_empty(), "caster inputs {errors:?}");
        for b in &plan.bindings {
            ensure!(
                writes
                    .iter()
                    .filter(|w| w.binding == b.binding && w.ty == b.ty && w.set == 0)
                    .count()
                    == usize::from(b.immutable.is_none()),
                "caster binding {}",
                b.binding
            );
        }
        command.context("missing caster command")
    })();
    Ok(Prepared {
        storage: Storage {
            frame: camera.frame,
            plan,
            writes,
            push,
            selector_dword: if wide { 10 } else { 8 },
        },
        command,
    })
}
