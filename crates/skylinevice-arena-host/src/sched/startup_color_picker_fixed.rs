//! Runtime sv-shader lowering of the mounted `CS_SetPickedColors` compute variation.
use super::{EffectReadiness, MAX_REQUESTS, PassStages, TABLE_DWORDS, request_buffer};
use crate::startup_reader_chokes::Recording;
use crate::startup_texture_compression::dispatch::{Dispatch, Pipeline, create_pipeline};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, DescKind, ResourcePath};

const CS: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const SSBO: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
static CACHE: Mutex<Option<Arc<Pipeline>>> = Mutex::new(None);

pub(super) fn retire_device() -> bool {
    CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some()
}

pub(super) fn pipeline(ready: &EffectReadiness) -> Result<Arc<Pipeline>> {
    let cache = || {
        CACHE
            .lock()
            .ok()
            .context("ColorPicker fixed pipeline cache poisoned")
    };
    if let Some(p) = cache()?.clone() {
        return Ok(p);
    }
    let effect = ready
        .effect("ColorPicker")
        .context("ColorPicker effect missing")?;
    let pass = effect
        .pass(0, 1)
        .context("ColorPicker fixed variation missing")?;
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("ColorPicker fixed variation is not compute");
    };
    let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, id)?;
    let lowered = sv_shader::lower(&input, &Default::default())
        .context("lowering mounted CS_SetPickedColors")?;
    let mut params = ResourcePath::user(0, 0);
    params.chain.push((0x20, false));
    let expected = [
        (params, false),
        (ResourcePath::user(0, 0), false),
        (ResourcePath::user(0, 0x10), true),
    ];
    ensure!(
        lowered.required_subgroup_size.is_none()
            && lowered.workgroup == Some([64, 1, 1])
            && lowered.descriptors.len() == expected.len()
            && lowered.descriptors.iter().zip(expected).enumerate().all(
                |(i, (desc, (source, writable)))| desc.set == 0
                    && desc.binding == i as u32
                    && desc.detail == BindingDetail::Single
                    && desc.kind == DescKind::StorageBuffer
                    && desc.source == source
                    && desc.writable == writable
            ),
        "CS_SetPickedColors descriptor or workgroup ABI changed: {:?}",
        lowered.descriptors
    );
    ensure!(
        lowered.push.dwords == 4
            && [
                ("user", 0, 2),
                ("buffer_stride_1", 2, 1),
                ("buffer_stride_2", 3, 1)
            ]
            .into_iter()
            .all(|(name, at, words)| lowered
                .push
                .field(name)
                .is_some_and(|field| field.at == at && field.dwords == words)),
        "CS_SetPickedColors push ABI changed: {:?}",
        lowered.push
    );
    // The device helper locks the renderer pool. Never hold the cache lock
    // across it (device shutdown locks the pool before retiring this cache).
    let pipe = create_pipeline(&lowered, &[SSBO; 3], false)?;
    Ok(cache()?.get_or_insert(pipe).clone())
}

pub(super) fn params(count: u32) -> Result<OwnedBuffer> {
    // Matches 01317628/30 and the 16-byte source used at 01317669. The ISA
    // scalar load at +0x18 reads count at byte 8 of the SRT's nested cbuffer.
    let mut bytes = [0; 16];
    bytes[8..12].copy_from_slice(&count.to_le_bytes());
    request_buffer(&bytes)
}

struct Keep {
    _dispatch: Dispatch,
    _requests: OwnedBuffer,
    _params: OwnedBuffer,
}

pub(super) fn record(
    rec: &mut Recording<'_>,
    program: &Arc<Pipeline>,
    requests: OwnedBuffer,
    params: OwnedBuffer,
    table: vk::DescriptorBufferInfo,
    count: u32,
) -> Result<()> {
    ensure!(
        count > 0 && count <= MAX_REQUESTS,
        "invalid fixed-colour request count"
    );
    ensure!(
        table.range == u64::from(TABLE_DWORDS) * 4,
        "invalid fixed-colour table range"
    );
    ensure!(
        program.device.handle() == rec.device.handle(),
        "foreign ColorPicker pipeline device"
    );
    let sizes = [vk::DescriptorPoolSize::default()
        .ty(SSBO)
        .descriptor_count(3)];
    let pool = unsafe {
        rec.device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )?
    };
    let dispatch = Dispatch {
        program: program.clone(),
        pool,
    };
    let layouts = [program.descriptors];
    let set = unsafe {
        rec.device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&layouts),
        )?
    }[0];
    let infos = [
        vk::DescriptorBufferInfo::default()
            .buffer(params.handle())
            .range(16),
        vk::DescriptorBufferInfo::default()
            .buffer(requests.handle())
            .range(u64::from(count) * 8),
        table,
    ];
    let writes: Vec<_> = infos
        .iter()
        .enumerate()
        .map(|(i, info)| {
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i as u32)
                .descriptor_type(SSBO)
                .buffer_info(std::slice::from_ref(info))
        })
        .collect();
    unsafe { rec.device.update_descriptor_sets(&writes, &[]) };
    (rec.retain)(Arc::new(Keep {
        _dispatch: dispatch,
        _requests: requests,
        _params: params,
    }))?;
    // USER[0:1] is the SRT base. The transformer resolves both descriptor
    // paths to Vulkan bindings, so there is no guest pointer to publish.
    // Binding 1 is eight-byte pairs, binding 2 is four-byte packed colours.
    let push = [0_u32, 0, 8, 4].map(u32::to_le_bytes).concat();
    skylinevice_color_picker::owner::table_barrier(rec.device, rec.command, &table, true);
    unsafe {
        rec.device.cmd_bind_pipeline(
            rec.command,
            vk::PipelineBindPoint::COMPUTE,
            program.pipeline,
        );
        rec.device.cmd_bind_descriptor_sets(
            rec.command,
            vk::PipelineBindPoint::COMPUTE,
            program.layout,
            0,
            &[set],
            &[],
        );
        rec.device
            .cmd_push_constants(rec.command, program.layout, CS, 0, &push);
        rec.device
            .cmd_dispatch(rec.command, count.div_ceil(64), 1, 1);
    }
    skylinevice_color_picker::owner::table_barrier(rec.device, rec.command, &table, false);
    Ok(())
}
