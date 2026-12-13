//! CS2904/6 direct patch generator. All transient views and count bytes are
//! held by the prepared dispatch, including the private remapped row bank.
use super::{services, water_patch_bank::Inputs, water_patch_texels::Endpoint};
use crate::{
    startup_deferred_tiled_vk::{
        Binding, Resource, SampledArrayProof, StageBindings, TiledPipeline,
    },
    startup_reader_chokes::{self as chokes, Lease, NativeBinding},
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_prim::bind_tables::{Bound, FrameRing};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, ResourcePath};

pub(super) type Slots = BTreeMap<String, Bound>;

pub(super) fn bound(image: usize, slot: &Bound) -> Result<NativeBinding> {
    match slot {
        Bound::Transient(t) => Ok(sv_prim::bind_tables::resolve::transient_binding(t)),
        Bound::Record(p) => chokes::resolve_binding(image, p.get())?
            .with_context(|| format!("unowned patch record {:#x}", p.get())),
        _ => bail!("unsupported patch slot {:?}", std::mem::discriminant(slot)),
    }
}

pub(super) fn sampled(
    binding: &NativeBinding,
    expected: Option<vk::Format>,
) -> Result<(Resource, Lease, vk::ImageView)> {
    let NativeBinding::Image {
        view,
        role,
        usage,
        range,
        format,
        lease,
        ..
    } = binding
    else {
        bail!("sampled buffer")
    };
    ensure!(
        *role == chokes::ImageRole::Sampled
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && range.layer_count == 1
            && range.level_count > 0
            && range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "invalid sample {binding:?}"
    );
    let comp = match expected {
        Some(f) => {
            ensure!(*format == f, "expected {f:?} got {format:?}");
            if f == vk::Format::R32_UINT {
                Comp::Uint
            } else {
                Comp::Float
            }
        }
        None => {
            ensure!(
                matches!(
                    *format,
                    vk::Format::R32_SFLOAT
                        | vk::Format::R16_SFLOAT
                        | vk::Format::R8_UNORM
                        | vk::Format::R16_UNORM
                        | vk::Format::R8G8B8A8_UNORM
                ),
                "unverified patch texture bank format {format:?}"
            );
            Comp::Float
        }
    };
    Ok((
        Resource::Image {
            info: vk::DescriptorImageInfo::default()
                .image_view(*view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            format: *format,
            dim: ImageDim::D2,
            arrayed: false,
            multisampled: false,
            storage: false,
            comp,
            mip_count: range.level_count,
        },
        lease.clone(),
        *view,
    ))
}

fn push(shader: &Lowered) -> Result<Vec<u32>> {
    let mut words = vec![0; shader.push.dwords as usize];
    for field in &shader.push.fields {
        if field.name == "user" {
            continue;
        }
        let id: u32 = field
            .name
            .strip_prefix("buffer_stride_")
            .with_context(|| format!("unknown patch scalar {field:?}"))?
            .parse()?;
        let source = &shader
            .descriptors
            .iter()
            .find(|d| d.binding == id)
            .context("stride without binding")?
            .source;
        ensure!(field.dwords == 1, "unexpected patch stride width");
        words[field.at as usize] = match source.key().as_str() {
            "USER[4]+0x10" => 4,
            "USER[4]+0xb0" => 8,
            "USER[4]+0xc0" => 20,
            _ => bail!("unknown patch stride {source:?}"),
        };
    }
    Ok(words)
}

pub(super) fn buffer(
    binding: NativeBinding,
    expected: u64,
    exact: bool,
) -> Result<(Resource, Lease)> {
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        lease,
        ..
    } = binding
    else {
        bail!("expected patch buffer")
    };
    ensure!(
        shader_offset == 0 && range >= expected && (!exact || range == expected),
        "invalid patch span {range} bias {shader_offset} expected {expected}"
    );
    Ok((
        Resource::Buffer(
            vk::DescriptorBufferInfo::default()
                .buffer(buffer)
                .offset(offset)
                .range(range),
        ),
        lease,
    ))
}

pub(super) struct Written {
    pub arguments: vk::Buffer,
    pub jobs: vk::Buffer,
}

// 0008EB20..49 loads record+18h as an address (not a view identity)
// for a non-pending F slot. Both mounted direct stages load exactly
// three dwords at +10h/+14h/+18h, PCs 578h and 58Ch.
pub(super) fn address_prefix<const N: usize>(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    record: usize,
) -> Result<[u8; N]> {
    let at = record
        .checked_add(0x18)
        .context("water F address overflow")?;
    let mut addr = [0; 8];
    m.read_gpu_input(at, &mut addr)?;
    let address = usize::from_le_bytes(addr);
    ensure!(
        address != 0 && address.checked_add(N).is_some(),
        "invalid patch F backing {address:x}"
    );
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)
        .with_context(|| format!("water F record={record:x} backing={address:x}"))?;
    Ok(bytes)
}

#[test]
fn patch_f_slot_reads_backing_instead_of_inline_record() -> Result<()> {
    use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};
    let mut m = FakeMemory::default();
    m.put_u64(0x20018, 0x31000)?;
    m.write(0x31000, &[0x5a; 28])?;
    assert_eq!(address_prefix::<28>(&m, 0x20000)?, [0x5a; 28]);
    m.put_u64(0x20018, 0)?;
    assert!(address_prefix::<28>(&m, 0x20000).is_err());
    Ok(())
}

pub(super) fn record(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    image: usize,
    frame: sv_frame::FrameGeneration,
    command: vk::CommandBuffer,
    ring: &mut FrameRing,
    shader: Lowered,
    slots: &Slots,
    bank: Inputs,
    work: Endpoint,
    out: &Endpoint,
    count: u32,
    cap: [u32; 2],
) -> Result<Written> {
    let groups = [count, 1, 1];
    let (device, enabled) = vk_device::try_shader_device().context("missing water patch device")?;
    let array = shader
        .descriptors
        .iter()
        .find(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }))
        .context("patch heap not reflected")?;
    ensure!(
        array.source.key() == "USER[0]{0x10}+0x0[]"
            && bank.samples.len() == bank.bank.indices.len(),
        "unexpected patch texture heap"
    );
    let capacity = u32::try_from(bank.samples.len())?
        .checked_add(1)
        .context("patch heap overflow")?;
    let counter = ring.write(&capacity.to_le_bytes(), 4)?;
    let mut proof = SampledArrayProof {
        stage: 0,
        binding: array.binding,
        ordered_views: vec![vk::ImageView::null()],
        count: counter.clone(),
    };
    let mut inputs = Vec::new();
    let mut images = Vec::new();
    let mut errors = Vec::new();
    let values = push(&shader)?;
    for d in &shader.descriptors {
        let path = d.source.key();
        let mut add = |resource, lease| {
            inputs.push(Binding {
                resource,
                lease,
                binding: d.binding,
                source: d.source.clone(),
            })
        };
        let entry = || {
            slots
                .get(&path)
                .with_context(|| format!("missing slot {path}"))
        };
        let result = (|| -> Result<()> {
            if matches!(
                d.kind,
                DescKind::Sampler {
                    static_words: Some(_)
                }
            ) {
                return Ok(());
            }
            match d.detail {
                BindingDetail::RuntimeSampledImageArray { .. } => {
                    ensure!(
                        enabled.null_descriptor(),
                        "native null T32 descriptor unavailable"
                    );
                    // Index zero is the engine no-texture sentinel. The SPIR-V
                    // bounds check uses the one-based dense index unchanged.
                    add(Resource::NullSampledSlot, counter.lease.clone());
                    for item in &bank.samples {
                        let (resource, lease, view) = sampled(item, None)?;
                        proof.ordered_views.push(view);
                        add(resource, lease);
                        images.push(item.clone());
                    }
                    return Ok(());
                }
                BindingDetail::RuntimeSampledImageCount { array_binding } => {
                    ensure!(array_binding == array.binding, "wrong patch array counter");
                    add(
                        Resource::Buffer(
                            vk::DescriptorBufferInfo::default()
                                .buffer(counter.buffer)
                                .offset(counter.offset)
                                .range(4),
                        ),
                        counter.lease.clone(),
                    );
                    return Ok(());
                }
                _ => {}
            }
            let (resource, lease) = match path.as_str() {
                "USER[4]+0x0" => super::water_ocean_resources::constants(&bank.bank.records)?,
                "USER[2][0x10b8]+0x0" => match entry()? {
                    Bound::Record(p) => {
                        super::water_ocean_resources::constants(&address_prefix::<28>(m, p.get())?)?
                    }
                    other => buffer(bound(image, other)?, 28, false)?,
                },
                "USER[4]+0x10" => (work.resource, work.lease.clone()),
                "USER[4]+0xb0" => (out.resource, out.lease.clone()),
                "USER[4]+0x30" | "USER[4]+0x50" | "USER[4]+0x70" => {
                    let view = bound(image, entry()?)?;
                    let fmt = if d.source == ResourcePath::user(4, 0x70) {
                        vk::Format::R32_SFLOAT
                    } else {
                        vk::Format::R32_UINT
                    };
                    let (res, lease, _) = sampled(&view, Some(fmt))?;
                    images.push(view);
                    (res, lease)
                }
                _ => {
                    let (bytes, exact) = match path.as_str() {
                        "USER[4][0xd0]+0x0" => (480, true),
                        "USER[4][0xd8]+0x0" => (256, true),
                        "USER[4]+0x20" => (288, true),
                        "USER[4]+0x90" => (96, true),
                        "USER[4]+0xa0" => (64, true),
                        "USER[4]+0xc0" => (u64::from(cap[1]) * 20, true),
                        _ => bail!("unexpected patch binding {d:?}"),
                    };
                    buffer(bound(image, entry()?)?, bytes, exact)?
                }
            };
            add(resource, lease);
            Ok(())
        })();
        if let Err(e) = result {
            errors.push(format!("{path}: {e:#}"));
        }
    }
    ensure!(errors.is_empty(), "patch input failures {errors:?}");
    let output = |offset| -> Result<vk::Buffer> {
        let binding = inputs
            .iter()
            .find(|i| i.source == ResourcePath::user(4, offset))
            .context("missing generation output")?;
        let Resource::Buffer(info) = binding.resource else {
            bail!("non-buffer patch output")
        };
        Ok(info.buffer)
    };
    let written = Written {
        arguments: output(0x90)?,
        jobs: output(0xc0)?,
    };
    let handles = [
        written.arguments,
        written.jobs,
        output(0xa0)?,
        out.range.buffer,
        work.range.buffer,
    ];
    ensure!(
        handles
            .iter()
            .enumerate()
            .all(|(i, h)| !handles[..i].contains(h)),
        "aliased patch targets {handles:?}"
    );
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("patch device retired")?;
        ensure!(pool.device.handle() == device, "patch device changed");
        TiledPipeline::build_with_arrays(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[shader],
            None,
            &BTreeMap::from([((0, proof.binding), capacity)]),
        )?
    };
    // SAFETY: count and row bytes are private, immutable snapshots. The
    // order proof came from the same dense remap as the shader's row data.
    let prepared = unsafe {
        pipeline.prepare_array_bindings(
            &[StageBindings {
                bindings: &inputs,
                push: &values,
            }],
            &[proof],
        )?
    };
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(frame) && rec.command == command,
            "water dispatch recording changed"
        );
        prepared.validate_dispatch(rec, groups)?;
        for item in &images {
            let NativeBinding::Image { image: handle, .. } = item else {
                unreachable!()
            };
            if !chokes::image_tracked(image, *handle)? {
                ensure!(
                    chokes::drain_first_init_of(rec, image, *handle)?,
                    "patch sampled image needs producer {item:?}"
                );
            }
            chokes::use_image(rec, image, item, chokes::ImageUse::ComputeSampled)?;
        }
        let memory = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST)
            .src_access_mask(
                vk::AccessFlags2::MEMORY_WRITE
                    | vk::AccessFlags2::MEMORY_READ
                    | vk::AccessFlags2::HOST_WRITE,
            )
            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_READ | vk::AccessFlags2::SHADER_WRITE)];
        // SAFETY: the owner has ended rendering on this job primary. Reset,
        // work-list and host writes precede all shader accesses.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&memory),
            );
            prepared.dispatch(rec, groups)
        }
    })?;
    Ok(written)
}
