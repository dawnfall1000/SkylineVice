//! 062F82C4..8953. Nonempty shade and transition clear are mutually exclusive.
use super::record::uploads::LightUploads;
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::{camera, services},
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_effect_readiness::PassStages,
    startup_native_pass_slots as slots,
    startup_reader_chokes::{self, Lease, NativeBinding},
    startup_reader_draws::BufferSlice,
    startup_sv_pixel_binding, vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Bound, RingSlice, SlotClass};
use sv_shader::DescKind;

fn constants(m: &dyn TitleMemory, count: u32) -> Result<[u8; 32]> {
    let mut bytes = [0; 32];
    m.read(m.global(0xcc56930), &mut bytes[..12])?;
    bytes[12..16].copy_from_slice(&count.to_le_bytes());
    for i in 0..3 {
        bytes[16 + 4 * i..20 + 4 * i]
            .copy_from_slice(&(1.0 / m.f32_at(m.global(0xcc568b4) + 4 * i)?).to_le_bytes());
    }
    Ok(bytes)
}
fn slice(s: &RingSlice) -> (vk::DescriptorBufferInfo, Lease) {
    (
        vk::DescriptorBufferInfo {
            buffer: s.buffer,
            offset: s.offset,
            range: s.range,
        },
        s.lease.clone(),
    )
}

/// 031140A6 creates the one-element root, 031140D7 its full alias.
/// 036B612F consumes the root. Native seeded ownership can leave both
/// guest cells zero, so retain the exact descriptor selected for the write.
pub(super) struct Output {
    pub(super) slice: BufferSlice,
    pub(super) root: usize,
    pub(super) alias: usize,
}

fn capture_output(
    output: &mut Option<Output>,
    info: vk::DescriptorBufferInfo,
    lease: &Lease,
    root: usize,
    alias: usize,
) -> Result<()> {
    ensure!(output.is_none(), "multiple infiniteRR USER[4]+0 writers");
    ensure!(
        info.buffer != vk::Buffer::null()
            && info.range == 16
            && info.offset.checked_add(info.range).is_some(),
        "invalid infiniteRR USER[4]+0 output {info:?}"
    );
    *output = Some(Output {
        slice: BufferSlice {
            buffer: info.buffer,
            offset: info.offset,
            range: info.range,
            lease: lease.clone(),
        },
        root,
        alias,
    });
    Ok(())
}

pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    image: usize,
    active: usize,
    count: u32,
    previous: u32,
    upload: &LightUploads,
) -> Result<Option<Output>> {
    if count == 0 && previous == 0 {
        return Ok(None);
    }
    let shade = count != 0;
    let selector = usize::from(m.u8_at(m.global(0xaaa23c2))?);
    let db = crate::startup_post_services::effect_readiness("deferred_lighting")?;
    let effect = db
        .effect("deferred_lighting")
        .context("missing lighting effect")?;
    let pass = effect
        .pass(selector, usize::from(shade))
        .context("missing infiniteRR variation")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("unavailable infiniteRR")
    };
    ensure!(
        selector == 11 && (id.family, id.ordinal) == (5, 272 + u32::from(shade)),
        "infiniteRR selector={selector} {id:?}"
    );
    if shade {
        super::stage_transform::checked_stage(&db, id)?;
    }
    let link =
        slots::link_compute_stage(&db, effect, "deferred_lighting", id, &mut |class, hash| {
            slots::engine_semantic_id(image, class, hash)
        })?;
    let (_, enabled) = vk_device::required_shader_device().context("missing infiniteRR device")?;
    let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
    let shader = startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &Default::default(),
        &Default::default(),
        enabled,
    )?;
    let (tables, ring) = crate::native_mainview::job::services(ctx).context("infiniteRR ring")?;
    let mut errors = Vec::new();
    let mut bindings = Vec::new();
    let mut output = None;
    let mut strides = std::collections::BTreeMap::new();
    for d in &shader.descriptors {
        let path = &d.source;
        let result = (|| -> Result<_> {
            ensure!(
                d.kind == DescKind::StorageBuffer && !path.dynamic,
                "unexpected infiniteRR descriptor"
            );
            let at = path.chain.first().map_or(path.byte, |p| p.0);
            let k = link
                .keys()
                .into_iter()
                .find(|k| {
                    u32::from(k.dword) * 8 == at
                        && u16::from(link.user[usize::from(k.stage)]) == path.user_sgpr
                })
                .context("unlinked infiniteRR")?;
            let slot = usize::from(k.slot);
            let check = |semantic: u32| -> Result<()> {
                let id = m.u16_at(m.global(semantic))?;
                ensure!(
                    id != 0 && usize::from(id >> 2) == slot,
                    "semantic {semantic:x} id={id:x} slot={slot}"
                );
                Ok(())
            };
            let (info, lease) = match (path.user_sgpr, path.chain.as_slice(), path.byte, d.writable)
            {
                (4, [(0x18, false)], 0, false) => {
                    check(0xcc56944)?;
                    slice(&ring.ring.write(&constants(m, count)?, 32)?)
                }
                (4, [(0x10, false)], 0, false) => {
                    let id = slots::engine_semantic_id(image, 3, camera::P_KEY);
                    ensure!(
                        id != 0 && usize::from(id >> 2) == slot,
                        "camera slot {slot} P={id:x}"
                    );
                    let mut raw = [0; camera::SNAPSHOT_BYTES];
                    m.read(active, &mut raw)?;
                    let (_, p) = camera::transform_and_projection(
                        &camera::CameraSnapshot::from_bytes(&raw)?,
                    );
                    slice(&ring.ring.write(&p, p.len() as u64)?)
                }
                (2, [], 0x1b0, false) => {
                    let id = slots::engine_semantic_id(image, 0, 0x738c9838);
                    ensure!(
                        id != 0 && usize::from(id >> 2) == slot,
                        "numeric slot {slot} N1={id:x}"
                    );
                    strides.insert(d.binding, 512);
                    slice(upload.numeric.as_ref().context("missing N1")?)
                }
                (2, [], 0x1e0, false) => {
                    let selected = tables
                        .tables
                        .gfx
                        .get(SlotClass::C0, slot)
                        .context("no light row")?;
                    let n = match selected {
                        Bound::NativeBuffer(get) => get()?,
                        Bound::Record(r) => startup_reader_chokes::resolve_binding(image, r.get())?
                            .context("missing inherited light row")?,
                        _ => bail!("unsupported light row {slot} {selected:?}"),
                    };
                    let NativeBinding::Buffer {
                        buffer,
                        offset,
                        range,
                        element_stride: Some(stride),
                        shader_offset: 0,
                        lease,
                        ..
                    } = n
                    else {
                        bail!("light row {slot} {n:?}")
                    };
                    ensure!(stride >= 16, "infiniteRR light row stride={stride}");
                    strides.insert(d.binding, stride);
                    (
                        vk::DescriptorBufferInfo {
                            buffer,
                            offset,
                            range,
                        },
                        lease,
                    )
                }
                (4, [], 0, true) => {
                    check(0xcc56950)?;
                    strides.insert(d.binding, 16);
                    let root = m.global_ptr(0xcc56960)?;
                    let alias = m.global_ptr(0xcc56948)?;
                    let (info, lease) = if let Some(owner) =
                        crate::startup_postgroup_sites::seeded_binding(image, false)
                    {
                        (owner.descriptor(), std::sync::Arc::new(owner) as Lease)
                    } else {
                        ensure!(alias != 0, "missing seeded output");
                        let n = startup_reader_chokes::resolve_binding(image, alias)?
                            .context("missing seeded alias")?;
                        let NativeBinding::Buffer {
                            buffer,
                            offset,
                            range: 16,
                            shader_offset: 0,
                            lease,
                            ..
                        } = n
                        else {
                            bail!("seeded output {n:?}")
                        };
                        (
                            vk::DescriptorBufferInfo {
                                buffer,
                                offset,
                                range: 16,
                            },
                            lease,
                        )
                    };
                    capture_output(&mut output, info, &lease, root, alias)?;
                    (info, lease)
                }
                _ => bail!("unknown infiniteRR path"),
            };
            Ok(Binding {
                source: path.clone(),
                binding: d.binding,
                resource: Resource::Buffer(info),
                lease,
            })
        })();
        match result {
            Ok(b) => bindings.push(b),
            Err(e) => errors.push(format!("{} {e:#}", path.key())),
        }
    }
    ring.flush()?;
    ensure!(errors.is_empty(), "CS{} inputs {errors:?}", id.ordinal);
    let output = output.context("missing infiniteRR USER[4]+0 writer")?;
    let mut push = vec![0; shader.push.dwords as usize];
    for field in &shader.push.fields {
        if field.name == "user" {
            continue;
        }
        let stride = field
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|i| strides.get(&i))
            .context("unknown infiniteRR push")?;
        ensure!(field.dwords == 1, "unexpected infiniteRR stride");
        push[field.at as usize] = *stride;
    }
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing renderer")?;
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[shader],
            None,
        )?
    };
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
        let groups = [1, 1, 1];
        prepared.validate_dispatch(rec, groups)?;
        (rec.retain)(prepared.clone())?;
        let before = [vk::MemoryBarrier2::default()
            .src_stage_mask(S::ALL_COMMANDS | S::HOST)
            .src_access_mask(A::MEMORY_WRITE | A::HOST_WRITE)
            .dst_stage_mask(S::COMPUTE_SHADER)
            .dst_access_mask(A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE)];
        let after = [vk::MemoryBarrier2::default()
            .src_stage_mask(S::COMPUTE_SHADER)
            .src_access_mask(A::SHADER_STORAGE_WRITE)
            .dst_stage_mask(S::ALL_COMMANDS)
            .dst_access_mask(A::MEMORY_READ | A::MEMORY_WRITE)];
        // All bindings are retained on the same primary as the producer.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().memory_barriers(&before),
            );
            prepared.dispatch(rec, groups)?;
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().memory_barriers(&after),
            );
        }
        Ok(())
    })?;
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 infiniteRR CS{} recorded count={count}",
        id.ordinal
    ));
    Ok(Some(output))
}

#[test]
fn infinite_output_retains_the_selected_native_or_guest_alias() -> Result<()> {
    use ash::vk::Handle;
    use std::sync::Arc;
    let lease: Lease = Arc::new(1u8);
    let info = vk::DescriptorBufferInfo::default()
        .buffer(vk::Buffer::from_raw(17))
        .offset(256)
        .range(16);
    for (root, alias) in [(0, 0), (0x12300, 0x45600)] {
        let mut output = None;
        capture_output(&mut output, info, &lease, root, alias)?;
        assert!(capture_output(&mut output, info, &lease, root, alias).is_err());
        let out = output.unwrap();
        assert_eq!((out.root, out.alias), (root, alias));
        assert_eq!(out.slice.buffer, info.buffer);
        assert_eq!((out.slice.offset, out.slice.range), (256, 16));
        assert!(Arc::ptr_eq(&out.slice.lease, &lease));
    }
    Ok(())
}

#[test]
fn infinite_output_requires_one_bounded_sixteen_byte_element() {
    use ash::vk::Handle;
    let lease: Lease = std::sync::Arc::new(1u8);
    let info = vk::DescriptorBufferInfo::default()
        .buffer(vk::Buffer::from_raw(17))
        .range(16);
    for invalid in [
        info.buffer(vk::Buffer::null()),
        info.range(15),
        info.range(17),
        info.offset(u64::MAX - 15),
    ] {
        let mut output = None;
        assert!(capture_output(&mut output, invalid, &lease, 0, 0).is_err());
        assert!(output.is_none());
    }
}

#[test]
fn infinite_constants_keep_the_count_at_byte_twelve() -> Result<()> {
    use crate::native_geometry::title_mem::FakeMemory;
    let mut m = FakeMemory::default();
    for i in 0..3 {
        m.put_u32(m.g(0xcc56930) + i * 4, i as u32 + 10)?;
        m.put_f32(m.g(0xcc568b4) + i * 4, (2 << i) as f32)?;
    }
    let bytes = constants(&m, 71)?;
    let words: Vec<_> = bytes
        .chunks_exact(4)
        .map(|p| u32::from_le_bytes(p.try_into().unwrap()))
        .collect();
    assert_eq!(
        words,
        [
            10,
            11,
            12,
            71,
            0.5f32.to_bits(),
            0.25f32.to_bits(),
            0.125f32.to_bits(),
            0
        ]
    );
    Ok(())
}
