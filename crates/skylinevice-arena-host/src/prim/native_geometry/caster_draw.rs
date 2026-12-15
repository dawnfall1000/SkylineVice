//! 001AE1E2 selects the proxy argument row for each caster draw.
//! Keep GPU-produced counts indirect and retain direct private counts, including zero.
use super::{depth_reads, depth_techniques::Packet};
use crate::native_geometry::{mesh_route, world_scissor::ScissorRect};
use crate::sched::startup_instance_culling::ProxyCommand;
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use crate::startup_reader_draws::{self as draws, DescriptorResource, DrawCall, NativeDraw};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

struct Rendering<'a>(&'a ash::Device, vk::CommandBuffer);
impl Drop for Rendering<'_> {
    fn drop(&mut self) {
        // SAFETY: created only after begin on the same live job segment.
        unsafe { self.0.cmd_end_rendering(self.1) };
    }
}

pub(super) fn record(
    image: usize,
    packets: &mut [Packet],
    views: &[(u64, NativeBinding)],
    raw: [f32; 6],
    commands: &[ProxyCommand],
) -> Result<usize> {
    ensure!(
        !packets.is_empty() && packets.len() == commands.len(),
        "caster packet/command count mismatch {}/{}",
        packets.len(),
        commands.len()
    );
    ensure!(views.len() == 1, "caster requires only the D16 depth atlas");
    let targets = mesh_route::cascade_targets(views)?;
    let size = mesh_route::cascade_extent(&targets)?;
    let [x, y, width, height] = [raw[0], raw[1], raw[2], raw[3]].map(|f| f as i32);
    let (viewport, scissor) =
        crate::startup_reader_pipelines::rectangles(raw, [x, y, width, height], size)?;
    ensure!(
        scissor.extent.width > 0 && scissor.extent.height > 0,
        "empty caster viewport"
    );
    let (device, enabled, instance, physical) = {
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("missing caster renderer")?;
        (
            pool.device.handle(),
            pool.enabled_shader_features,
            pool.owner.instance.clone(),
            pool.physical,
        )
    };
    let caps = enabled.mesh_shader()?;
    for &command in commands {
        match command {
            ProxyCommand::Direct(x) => ensure!(
                x <= caps.max_work_group_count[0] && x <= caps.max_work_group_total_count,
                "caster direct group count {x} exceeds device limits"
            ),
            ProxyCommand::Indirect { buffer, offset } => ensure!(
                buffer != vk::Buffer::null() && offset % 4 == 0 && offset.checked_add(12).is_some(),
                "invalid caster argument row {buffer:?}+{offset}"
            ),
        }
    }
    crate::native_mainview::services::with_job_recording(&mut |rec| {
        let command = rec.command;
        ensure!(
            rec.device.handle() == device
                && rec.dynamic_rendering
                && command != vk::CommandBuffer::null(),
            "caster segment changed"
        );
        let mut plans = Vec::with_capacity(packets.len());
        let mut wind_barriers = Vec::new();
        let mut pair = WindPair::default();
        let attached = |binding: &NativeBinding| {
            let NativeBinding::Image { image, .. } = binding else {
                return false;
            };
            views.iter().any(
                |(_, b)| matches!(b, NativeBinding::Image { image: other, .. } if image == other),
            )
        };
        for packet in packets.iter_mut() {
            packet.scissor = Some(ScissorRect {
                x,
                y,
                width,
                height,
            });
            let pipeline = packet
                .pipeline
                .as_ref()
                .context("incomplete caster pipeline")?;
            let storage = packet
                .storage
                .as_ref()
                .context("incomplete caster bindings")?;
            ensure!(
                packet.plan.image == image && rec.key == Some(storage.frame),
                "caster frame changed"
            );
            for w in &storage.writes {
                let conflict = match &w.resource {
                    DescriptorResource::Image { binding, .. } => attached(binding),
                    DescriptorResource::ImageArray(bank) => bank.iter().any(attached),
                    _ => false,
                };
                ensure!(!conflict, "caster attachment feedback at {}", w.binding);
            }
            let mesh = packet.mesh.as_ref().context("missing caster mesh")?;
            let mut draw = NativeDraw {
                pipeline: pipeline.pipeline,
                layout: pipeline.layouts.pipeline_layout,
                set_layouts: pipeline.set_layouts(),
                immutable_samplers: u32::try_from(pipeline.layouts.samplers.len())?,
                descriptors: storage.writes.clone(),
                vertex: vec![],
                index: None,
                call: DrawCall::Auto {
                    vertex_count: mesh.blocks,
                    first_vertex: 0,
                    instances: 1,
                },
                viewport,
                scissor,
                push: storage.push.clone(),
                leases: vec![pipeline.clone()],
            };
            if let Some(binding) = pipeline.wind_probe {
                let index = plans.len();
                // 0-6682 also serves top-down and vehicle clip variants.
                // Only the two pass-37 trunk packets share the City97 probe.
                let paired = commands.len() == 2 && packet.plan.name == "trunk_wind"
                    && packet.plan.pass_ordinal == 37 && packet.selector == 37
                    && packet.relative == 0;
                // Stride fields use pre-link binding numbers. Read the actual
                // push bytes by stage, then label them with relocated bindings.
                let mut strides = std::collections::BTreeMap::new();
                for stage in &storage.plan.stages {
                    if stage.flags != vk::ShaderStageFlags::MESH_EXT {
                        continue;
                    }
                    let Some((_, _, bytes)) = draw.push.iter().find(|(flags, off, _)| {
                        *flags == stage.flags && *off == stage.push_offset
                    }) else { continue };
                    for (field, at) in &stage.strides {
                        let Some(local) = field.strip_prefix("buffer_stride_").and_then(|s| s.parse::<u32>().ok()) else { continue };
                        let Some((_, linked)) = stage.remap.iter().find(|(from, _)| *from == local) else { continue };
                        if let Some(word) = bytes.chunks_exact(4).nth(*at as usize) {
                            strides.insert(*linked, u32::from_le_bytes(word.try_into().unwrap()));
                        }
                    }
                }
                let ranges: Vec<_> = storage.writes.iter().filter_map(|write| {
                    let DescriptorResource::Buffer(slice) = &write.resource else { return None };
                    strides.get(&write.binding).map(|stride| (write.binding, *stride, slice.range))
                }).collect();
                let detail = format!(
                    "stage=0-6682 draw={index} groups_cap={} sel={} rel={} drawable={:#x} model={:#x} material={:#x} pipeline={:?} key={:?} effect={} pass={} binding_stride_range={ranges:?}",
                    sv_shader::WIND_PROBE_GROUPS, packet.selector, packet.relative, packet.item.drawable, packet.item.model,
                    packet.item.material, draw.pipeline, rec.key, packet.plan.name, packet.plan.pass_ordinal
                );
                // SAFETY: this pipeline includes the diagnostic SSBO in its set layout.
                let slice = unsafe {
                    wind_destination(rec, &instance, physical, detail, paired.then_some(&mut pair))?
                };
                wind_barriers.push(vk::BufferMemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::MESH_SHADER_EXT)
                    .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(slice.buffer)
                    .offset(slice.offset)
                    .size(slice.range));
                draw.descriptors.push(draws::DescriptorWrite {
                    set: 0,
                    binding,
                    ty: vk::DescriptorType::STORAGE_BUFFER,
                    sampler: vk::Sampler::null(),
                    resource: DescriptorResource::Buffer(slice),
                });
            }
            // SAFETY: the set layout and every resource are from this pipeline
            // and active frame. The recording retains the pool and all leases.
            let sets = unsafe { draws::prepare_draw_sets(rec, &draw) }?;
            let [set] = sets.as_slice() else {
                bail!("caster requires one set")
            };
            plans.push((draw, *set));
        }
        depth_reads::prepare_roots(image, rec, packets, 0..packets.len())?;
        for (draw, _) in &plans {
            // SAFETY: execute barriers before opening dynamic rendering.
            unsafe { draws::prepare_mesh_reads(rec, image, draw)? };
        }
        // GPU breadcrumbs (AE): copy the GPU-produced indirect rows to host memory before the
        // draws so a device-lost report prints the task counts the hung draw read.
        let breadcrumbs = sv_vkcore::vk_diag::active();
        static SPLIT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let split = breadcrumbs && *SPLIT.get_or_init(|| {
            std::env::var("SKYLINEVICE_DIAG_TRUNK_MARKERS").as_deref() == Ok("1")
        });
        let mut issued_trunks = Vec::new();
        if breadcrumbs {
            let detail = packets
                .iter()
                .map(|p| format!(
                    "sel={} rel={} drawable={:#x} model={:#x} material={:#x} blocks={:?} program={}",
                    p.selector, p.relative, p.item.drawable, p.item.model, p.item.material,
                    p.mesh.as_ref().map(|m| m.blocks),
                    p.program.as_ref().map(|program| program.describe()).unwrap_or_default()
                ))
                .collect::<Vec<_>>()
                .join("; ");
            unsafe {
                readback_rows(rec, &instance, physical, commands, detail, &mut pair)?
            };
            // Read the option only with breadcrumbs active. Keep all copies before rendering.
            static ALL_PACKETS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            let all = *ALL_PACKETS.get_or_init(|| {
                std::env::var("SKYLINEVICE_DIAG_TREE_PACKETS").as_deref() == Ok("all")
            });
            let mut sampled = (false, false);
            for (index, packet) in packets.iter().enumerate() {
                let (trunk, pixel) = tree_stages(packet);
                if !select_tree_packet(all, sampled, (trunk, pixel)) {
                    continue;
                }
                let Some(storage) = packet.storage.as_ref() else { continue };
                let stage = if trunk && pixel { "0-6682,1-6423" } else if trunk { "0-6682" } else { "1-6423" };
                for w in &storage.writes {
                    let crate::startup_reader_draws::DescriptorResource::Buffer(slice) = &w.resource else { continue };
                    let source = storage.plan.bindings.iter().find(|b| b.binding == w.binding)
                        .map(|b| format!("{:?}", b.source)).unwrap_or_default();
                    let detail = format!("tree packet stage={stage} material={:#x} binding {} {:?} {source} range {:#x} draw={index}",
                        packet.item.material, w.binding, w.ty, slice.range);
                    unsafe { readback_buffer(rec, &instance, physical, slice, detail) }?;
                }
                sampled.0 |= trunk;
                sampled.1 |= pixel;
                if !all && sampled == (true, true) {
                    break;
                }
            }
        }
        let loader = ash::ext::mesh_shader::Device::new(&instance, rec.device);
        // SAFETY: the same targets supplied the pipeline formats and extent.
        // No other scope is open on this job segment.
        let extent = unsafe { chokes::begin_selected_mesh_rendering(rec, image, &targets)? };
        let mut scope = Rendering(rec.device, command);
        ensure!(extent == size, "caster extent changed");
        // SAFETY: all commands use the live proxy rows, retained descriptor
        // sets and compatible D16 pipelines validated before begin rendering.
        unsafe {
            rec.device.cmd_set_viewport(command, 0, &[viewport]);
            rec.device.cmd_set_scissor(command, 0, &[scissor]);
            for (index, ((draw, set), &row)) in plans.into_iter().zip(commands).enumerate() {
                // Diagnostic bisect only (`SKYLINEVICE_DIAG_SKIP_CASTER_STAGES`, comma list of
                // lowered stage keys such as `1-6423`): omit those caster draws, logged once.
                if diag_skipped(&packets[index]) {
                    continue;
                }
                // A fill is illegal inside dynamic rendering. Only split at an
                // actual following draw. The same D16 atlas uses STORE then
                // LOAD and prepare_attachment tracks the dependency on reopen.
                if split && !issued_trunks.is_empty() {
                    drop(scope);
                    let detail = format!(
                        "caster batch stage=0-6682 issued=1 materials={issued_trunks:#x?} before_draw={index} key={:?}",
                        rec.key
                    );
                    mark_trunk_batch(rec, &instance, physical, detail, true, &mut pair)?;
                    issued_trunks.clear();
                    let extent = chokes::begin_selected_mesh_rendering(rec, image, &targets)?;
                    scope = Rendering(rec.device, command);
                    ensure!(extent == size, "caster extent changed on diagnostic rejoin");
                    rec.device.cmd_set_viewport(command, 0, &[viewport]);
                    rec.device.cmd_set_scissor(command, 0, &[scissor]);
                }
                // GPU breadcrumbs (AE): one checkpoint per caster draw, naming its row source.
                if breadcrumbs {
                    let (label, word) = match row {
                        ProxyCommand::Indirect { offset, .. } => ("caster draw indirect row (va=index, invocation=offset)", offset),
                        ProxyCommand::Direct(groups) => ("caster draw direct groups (va=index, invocation=groups)", u64::from(groups)),
                    };
                    sv_vkcore::vk_diag::mark(
                        command,
                        sv_vkcore::vk_diag::Crumb {
                            label,
                            va: index as u32,
                            invocation: word,
                            frame_generation: rec.frame,
                            phase: sv_vkcore::vk_diag::Phase::Enter,
                        },
                    );
                    if let ProxyCommand::Indirect { buffer, offset } = row {
                        eprintln!(
                            "SkylineVice GPU breadcrumbs: caster draw {index} indirect buffer {buffer:?}+{offset} pipeline {:?} frame {}",
                            draw.pipeline, rec.frame
                        );
                    }
                }
                rec.device.cmd_bind_pipeline(
                    command,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw.pipeline,
                );
                rec.device.cmd_bind_descriptor_sets(
                    command,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw.layout,
                    0,
                    &[set],
                    &[],
                );
                for (flags, offset, bytes) in &draw.push {
                    rec.device
                        .cmd_push_constants(command, draw.layout, *flags, *offset, bytes);
                }
                match row {
                    ProxyCommand::Indirect { buffer, offset } => {
                        loader.cmd_draw_mesh_tasks_indirect(command, buffer, offset, 1, 12)
                    }
                    ProxyCommand::Direct(groups) => {
                        loader.cmd_draw_mesh_tasks(command, groups, 1, 1)
                    }
                }
                if breadcrumbs && tree_stages(&packets[index]).0 {
                    issued_trunks.push(packets[index].item.material);
                }
            }
        }
        drop(scope);
        if !wind_barriers.is_empty() {
            // SAFETY: rendering ended and each draw owns a separate retained SSBO.
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&wind_barriers),
                );
            }
        }
        if !issued_trunks.is_empty() {
            let detail = format!(
                "caster batch stage=0-6682 issued={} materials={issued_trunks:#x?} key={:?}",
                issued_trunks.len(), rec.key
            );
            // SAFETY: rendering ended and the recording retains the diagnostic buffer.
            unsafe { mark_trunk_batch(rec, &instance, physical, detail, split, &mut pair) }?;
        }
        if pair.ready() {
            (rec.retain)(Arc::new(RetiredPair(pair)))?;
        }
        Ok(())
    })?;
    Ok(packets.len())
}

// A packet with both stages needs a single copy even when both are new.
fn select_tree_packet(all: bool, sampled: (bool, bool), (trunk, pixel): (bool, bool)) -> bool {
    (trunk && (all || !sampled.0)) || (pixel && (all || !sampled.1))
}

fn tree_stages(packet: &Packet) -> (bool, bool) {
    let mut flags = (false, false);
    if let Some(program) = &packet.program {
        for stage in &program.pass.stages {
            let key = &stage.lowered.key;
            match (key.family, key.ordinal) {
                (0, 6682) => flags.0 = true,
                (1, 6423) => flags.1 = true,
                _ => {}
            }
        }
    }
    flags
}

/// Keep each diagnostic allocation alive through the recording's fence even if the bounded
/// device-loss report evicts the entry first.
unsafe fn readback_destination(
    rec: &mut crate::startup_reader_chokes::Recording<'_>,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    bytes: u64,
) -> Result<(Arc<sv_vkcore::vk_buffers::OwnedBuffer>, *mut u32)> {
    unsafe { mapped_destination(rec, instance, physical, bytes, vk::BufferUsageFlags::TRANSFER_DST) }
}

unsafe fn mapped_destination(
    rec: &mut crate::startup_reader_chokes::Recording<'_>,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    bytes: u64,
    usage: vk::BufferUsageFlags,
) -> Result<(Arc<sv_vkcore::vk_buffers::OwnedBuffer>, *mut u32)> {
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let mut buffer = unsafe {
        sv_vkcore::vk_buffers::OwnedBuffer::allocate(
            rec.device,
            &memory,
            bytes,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?
    };
    let mapped = unsafe { buffer.map_coherent()? } as *mut u32;
    let buffer = Arc::new(buffer);
    (rec.retain)(buffer.clone())?;
    Ok((buffer, mapped))
}

// The first four generic retirement samples can all come from single draws.
// Keep both draws and their exact indirect counts together until retirement,
// independently of the bounded device-loss readback list.
type ProbeBuffer = Arc<sv_vkcore::vk_buffers::OwnedBuffer>;

#[derive(Default)]
struct WindPair {
    lanes: Vec<(ProbeBuffer, usize, String)>,
    rows: Option<(ProbeBuffer, usize)>,
    markers: Vec<(ProbeBuffer, usize)>,
}

impl WindPair {
    fn ready(&self) -> bool {
        self.lanes.len() == 2 && self.rows.is_some() && self.markers.len() == 2
    }
}

struct RetiredPair(WindPair);

fn matching_pair(rows: [u32; 6], markers: [u32; 2]) -> bool {
    rows == [5, 1, 1, 6, 1, 1] && markers == [0xc057_6682; 2]
}

impl Drop for RetiredPair {
    fn drop(&mut self) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static REPORTED: AtomicBool = AtomicBool::new(false);
        if REPORTED.load(Ordering::Relaxed) {
            return;
        }
        let pair = &self.0;
        let Some((_, address)) = &pair.rows else { return };
        // SAFETY: only complete recording leases own this object. All buffers
        // remain mapped and coherent. A cancelled recording leaves sentinels.
        let rows = std::array::from_fn(|i| unsafe {
            std::ptr::with_exposed_provenance::<u32>(*address).add(i).read_volatile()
        });
        let markers = std::array::from_fn(|i| unsafe {
            std::ptr::with_exposed_provenance::<u32>(pair.markers[i].1).read_volatile()
        });
        if !matching_pair(rows, markers) || REPORTED.swap(true, Ordering::Relaxed) {
            return;
        }
        for (index, (_, address, detail)) in pair.lanes.iter().enumerate() {
            let words = std::ptr::with_exposed_provenance::<u32>(*address);
            let detail = format!("{detail} pair=5+6 markers=both groups_x={}", rows[index * 3]);
            unsafe {
                sv_vkcore::vk_diag::report_paired_wind(words, sv_shader::WIND_PROBE_WORDS, &detail);
            }
        }
    }
}

#[test]
fn retired_pair_requires_two_completed_indirect_draws_in_order() {
    let rows = [5, 1, 1, 6, 1, 1];
    let done = [0xc057_6682; 2];
    assert!(matching_pair(rows, done));
    for i in 0..rows.len() {
        let mut pending = rows;
        pending[i] = u32::MAX;
        assert!(!matching_pair(pending, done));
    }
    assert!(!matching_pair([6, 1, 1, 5, 1, 1], done));
    assert!(!matching_pair(rows, [done[0], u32::MAX]));
    assert!(!matching_pair(rows, [u32::MAX, done[1]]));
}

/// Match the shader's workgroup cap, each lane has [v73, v15, v71, progress].
/// A lost device can leave any subset of the words at the initial sentinel.
unsafe fn wind_destination(
    rec: &mut crate::startup_reader_chokes::Recording<'_>,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    detail: String,
    pair: Option<&mut WindPair>,
) -> Result<draws::BufferSlice> {
    const WORDS: usize = sv_shader::WIND_PROBE_WORDS;
    const BYTES: u64 = (WORDS * std::mem::size_of::<u32>()) as u64;
    let (buffer, mapped) = unsafe {
        mapped_destination(rec, instance, physical, BYTES, vk::BufferUsageFlags::STORAGE_BUFFER)?
    };
    // Only the recording owns this callback. The device-loss registry may keep
    // the buffer alive well past retirement, or evict it while work is pending.
    struct WindRetirement {
        _buffer: Arc<sv_vkcore::vk_buffers::OwnedBuffer>,
        address: usize,
        detail: String,
    }
    impl Drop for WindRetirement {
        fn drop(&mut self) {
            // SAFETY: the recording has retired or was abandoned before submit.
            // The coherent allocation stays mapped through the end of this call.
            let words = std::ptr::with_exposed_provenance::<u32>(self.address);
            unsafe { sv_vkcore::vk_diag::report_retired_wind(words, WORDS, &self.detail) };
        }
    }
    // SAFETY: the entire fresh allocation is mapped and no draw references it yet.
    unsafe { mapped.write_bytes(0xff, WORDS) };
    if let Some(pair) = pair {
        pair.lanes.push((buffer.clone(), mapped.expose_provenance(), format!("frame={} {detail}", rec.frame)));
    }
    (rec.retain)(Arc::new(WindRetirement {
        _buffer: buffer.clone(),
        address: mapped.expose_provenance(),
        detail: format!("frame={} {detail}", rec.frame),
    }))?;
    // SAFETY: the registry gets its own lease on the initialized mapping.
    unsafe {
        sv_vkcore::vk_diag::register_readback(
            "caster wind lanes [v73,v15,v71,progress]",
            rec.frame,
            mapped,
            WORDS,
            sv_vkcore::vk_diag::ReadbackKind::WindLanes,
            detail,
            Box::new(buffer.clone()),
        );
    }
    Ok(draws::BufferSlice { buffer: buffer.handle(), offset: 0, range: BYTES, lease: buffer })
}

/// The marker can execute only after all earlier commands in this batch have finished.
/// A pending marker alone does not identify a faulting draw.
unsafe fn mark_trunk_batch(
    rec: &mut crate::startup_reader_chokes::Recording<'_>,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    detail: String,
    serialize: bool,
    pair: &mut WindPair,
) -> Result<()> {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let (buffer, mapped) = unsafe { readback_destination(rec, instance, physical, 4)? };
    let before = [vk::MemoryBarrier2::default()
        .src_stage_mask(S::ALL_COMMANDS)
        .dst_stage_mask(S::CLEAR)
        .dst_access_mask(A::TRANSFER_WRITE)];
    let after = [vk::MemoryBarrier2::default()
        .src_stage_mask(S::CLEAR)
        .src_access_mask(A::TRANSFER_WRITE)
        // In split mode the next draw must not start ahead of the fill.
        .dst_stage_mask(if serialize { S::HOST | S::ALL_COMMANDS } else { S::HOST })
        .dst_access_mask(A::HOST_READ)];
    unsafe {
        mapped.write(u32::MAX);
        if serialize && pair.lanes.len() == 2 {
            pair.markers.push((buffer.clone(), mapped.expose_provenance()));
        }
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&before));
        rec.device.cmd_fill_buffer(rec.command, buffer.handle(), 0, 4, 0xC057_6682);
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&after));
        sv_vkcore::vk_diag::register_readback(
            "caster batch completion marker 0xc0576682",
            rec.frame,
            mapped,
            1,
            sv_vkcore::vk_diag::ReadbackKind::CasterCompletion,
            detail,
            Box::new(buffer),
        );
    }
    Ok(())
}

/// Diagnostic only (`SKYLINEVICE_GPU_BREADCRUMBS`): one 12-byte row per indirect caster draw,
/// copied after the producers' writes and before the draws; direct draws record their CPU count.
unsafe fn readback_rows(
    rec: &mut crate::startup_reader_chokes::Recording<'_>,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    commands: &[ProxyCommand],
    detail: String,
    pair: &mut WindPair,
) -> Result<()> {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let bytes = (commands.len().max(1) * 12) as u64;
    let (buffer, mapped) = unsafe { readback_destination(rec, instance, physical, bytes)? };
    if pair.lanes.len() == 2 && commands.len() == 2 {
        pair.rows = Some((buffer.clone(), mapped.expose_provenance()));
    }
    for (i, command) in commands.iter().enumerate() {
        let (a, b) = match command {
            ProxyCommand::Indirect { .. } => (0xFFFF_FFFFu32, 0xFFFF_FFFF),
            ProxyCommand::Direct(groups) => (*groups, 0xD1EC_7000),
        };
        unsafe {
            mapped.add(i * 3).write(a);
            mapped.add(i * 3 + 1).write(b);
            mapped.add(i * 3 + 2).write(0xFFFF_FFFF);
        }
    }
    let barrier = [vk::MemoryBarrier2::default()
        .src_stage_mask(S::ALL_COMMANDS)
        .src_access_mask(A::MEMORY_WRITE)
        .dst_stage_mask(S::COPY)
        .dst_access_mask(A::TRANSFER_READ)];
    unsafe {
        rec.device
            .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&barrier));
    }
    for (i, command) in commands.iter().enumerate() {
        if let ProxyCommand::Indirect { buffer: source, offset } = *command {
            unsafe {
                rec.device.cmd_copy_buffer(
                    rec.command,
                    source,
                    buffer.handle(),
                    &[vk::BufferCopy { src_offset: offset, dst_offset: (i * 12) as u64, size: 12 }],
                );
            }
        }
    }
    let after = [vk::MemoryBarrier2::default()
        .src_stage_mask(S::COPY)
        .src_access_mask(A::TRANSFER_WRITE)
        .dst_stage_mask(S::ALL_COMMANDS)
        .dst_access_mask(A::MEMORY_READ | A::HOST_READ)];
    unsafe {
        rec.device
            .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&after));
        sv_vkcore::vk_diag::register_readback(
            "caster indirect rows [x,y,z] (direct: [groups,0xd1ec7000,-1])",
            rec.frame,
            mapped,
            commands.len() * 3,
            sv_vkcore::vk_diag::ReadbackKind::CasterGroups,
            detail,
            Box::new(buffer),
        );
    }
    Ok(())
}

fn diag_skipped(packet: &Packet) -> bool {
    static KEYS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let keys = KEYS.get_or_init(|| {
        std::env::var("SKYLINEVICE_DIAG_SKIP_CASTER_STAGES")
            .map(|v| v.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect())
            .unwrap_or_default()
    });
    if keys.is_empty() {
        return false;
    }
    let Some(program) = packet.program.as_ref() else { return false };
    let hit = program.pass.stages.iter().any(|s| keys.iter().any(|k| *k == s.lowered.key.to_string()));
    if hit {
        sv_core::startup_guard_log::observe_once("diag skipped caster draw", packet.item.material as u64, || {
            format!("SKYLINEVICE_DIAG_SKIP_CASTER_STAGES omitted {}", program.describe())
        });
    }
    hit
}

fn packet_readback_bytes(range: u64) -> u64 {
    range.min(0x200) & !3
}

/// Diagnostic only: copy up to 0x200 bytes of complete words before the draws.
unsafe fn readback_buffer(
    rec: &mut crate::startup_reader_chokes::Recording<'_>,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    slice: &crate::startup_reader_draws::BufferSlice,
    detail: String,
) -> Result<()> {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let size = packet_readback_bytes(slice.range);
    if size == 0 {
        return Ok(());
    }
    let (buffer, mapped) = unsafe { readback_destination(rec, instance, physical, size)? };
    for i in 0..(size / 4) as usize {
        unsafe { mapped.add(i).write(u32::MAX) };
    }
    let barrier = [vk::MemoryBarrier2::default()
        .src_stage_mask(S::ALL_COMMANDS)
        .src_access_mask(A::MEMORY_WRITE)
        .dst_stage_mask(S::COPY)
        .dst_access_mask(A::TRANSFER_READ)];
    unsafe {
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&barrier));
        rec.device.cmd_copy_buffer(
            rec.command,
            slice.buffer,
            buffer.handle(),
            &[vk::BufferCopy { src_offset: slice.offset, dst_offset: 0, size }],
        );
        let after = [vk::MemoryBarrier2::default()
            .src_stage_mask(S::COPY)
            .src_access_mask(A::TRANSFER_WRITE)
            .dst_stage_mask(S::ALL_COMMANDS)
            .dst_access_mask(A::MEMORY_READ | A::HOST_READ)];
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&after));
        sv_vkcore::vk_diag::register_readback(
            "tree packet buffer words [4/row]",
            rec.frame,
            mapped,
            (size / 4) as usize,
            sv_vkcore::vk_diag::ReadbackKind::TreePacket,
            detail,
            Box::new(buffer),
        );
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn tree_packet_selector_only_repeats_suspect_stages_in_all_mode() {
    let neither = (false, false);
    let trunk = (true, false);
    let pixel = (false, true);
    let both = (true, true);
    for sampled in [neither, trunk, pixel, both] {
        assert!(!select_tree_packet(false, sampled, neither));
        assert!(!select_tree_packet(true, sampled, neither));
        for stages in [trunk, pixel, both] {
            assert!(select_tree_packet(true, sampled, stages));
        }
        assert_eq!(select_tree_packet(false, sampled, trunk), !sampled.0);
        assert_eq!(select_tree_packet(false, sampled, pixel), !sampled.1);
        assert_eq!(select_tree_packet(false, sampled, both), sampled != both);
    }
}

#[cfg(test)]
#[test]
fn packet_readback_never_extends_the_bound_range() {
    for (range, expected) in [(0, 0), (3, 0), (4, 4), (15, 12), (20, 20), (0x201, 0x200)] {
        assert_eq!(packet_readback_bytes(range), expected);
    }
}
