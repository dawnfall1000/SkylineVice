//! Runtime sv-shader lowering of the mounted `CS_Reduction` compute variation
//! (`ColorPicker` pass 0 variation 0, FXDB `5-168`, `737dfdaabb0e8cd8`).
//!
//! Replaces the console half of `013182FD..01318766` in `01317B80` (map/copy of
//! the `+34BC` records, binds at `013183F4/01318469`, stage compare, `920B80`
//! dispatch of `count x 1 x 1` groups). The SRT layout comes from the ISA and
//! the transformer's reflection, not from the effect name:
//! * `USER[0]+0x10` T#: `image_load` at ISA `+0x28`, one channel compared
//!   `0 < v5` at `+0x40` (the depth weight) -> binding 0, the D16 sampled view;
//! * `USER[0]+0x30` T#: `image_load` at `+0x30`, RGB multiplied by the weight
//!   -> binding 1, the sRGB colour sampled view (hardware sRGB decode, same as
//!   the stock T# format 0x1d);
//! * `USER[0]+0x0` V#: scalar `s_buffer_load` of the 36-byte records
//!   (`+0x2CC`, `+0x5C0`, `+0x5DC`, `+0x5F0`, `+0x7BC`) -> binding 2;
//! * `USER[0]+0x50` V#: the only store (`buffer_store_dword` at `+0x7F0`) ->
//!   binding 3, the C17 picked-colour table with request stride 4.
//!
//! The lowered module uses workgroup barriers only (no subgroup operations),
//! so it does not depend on Wave64 lockstep or a required subgroup size.
use super::{EffectReadiness, MAX_TILES, PassStages, RECORD_DWORDS, TABLE_DWORDS};
use crate::startup_reader_chokes::Recording;
use crate::startup_texture_compression::dispatch::{Dispatch, Pipeline, create_pipeline};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, DescKind, ResourcePath};

const CS: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const SSBO: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const SAMPLED: vk::DescriptorType = vk::DescriptorType::SAMPLED_IMAGE;
/// Binding types in the transformer's binding order (see the module docs).
pub(super) const TYPES: [vk::DescriptorType; 4] = [SAMPLED, SAMPLED, SSBO, SSBO];
/// Byte stride of the table V# (`dest` is a dword index; ISA `+0x7BC/+0x7F0`).
pub(super) const TABLE_STRIDE: u32 = 4;
static CACHE: Mutex<Option<Arc<Pipeline>>> = Mutex::new(None);

pub(super) fn retire_device() -> bool {
    CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some()
}

/// `(source offset in USER[0], kind, writable)` per binding.
pub(super) fn expected_abi() -> [(ResourcePath, DescKind, bool); 4] {
    let image = DescKind::SampledImage {
        dim: sv_shader::ImageDim::D2,
        arrayed: false,
        ms: false,
        comp: sv_shader::Comp::Float,
    };
    [
        (ResourcePath::user(0, 0x10), image.clone(), false),
        (ResourcePath::user(0, 0x30), image, false),
        (ResourcePath::user(0, 0x0), DescKind::StorageBuffer, false),
        (ResourcePath::user(0, 0x50), DescKind::StorageBuffer, true),
    ]
}

/// Validates the lowered ABI against the ISA-derived contract above. Kept
/// separate from pipeline creation so it can be checked without a device.
pub(super) fn check_abi(lowered: &sv_shader::Lowered) -> Result<()> {
    let expected = expected_abi();
    ensure!(
        lowered.required_subgroup_size.is_none()
            && lowered.workgroup == Some([16, 16, 1])
            && lowered.descriptors.len() == expected.len()
            && lowered.descriptors.iter().zip(expected).enumerate().all(
                |(i, (desc, (source, kind, writable)))| desc.set == 0
                    && desc.binding == i as u32
                    && desc.detail == BindingDetail::Single
                    && desc.kind == kind
                    && desc.source == source
                    && desc.writable == writable
            ),
        "CS_Reduction descriptor, subgroup or workgroup ABI changed: {:?} wg={:?} subgroup={:?}",
        lowered.descriptors,
        lowered.workgroup,
        lowered.required_subgroup_size
    );
    ensure!(
        lowered.push.dwords == 3
            && [("user", 0, 2), ("buffer_stride_3", 2, 1)]
                .into_iter()
                .all(|(name, at, words)| lowered
                    .push
                    .field(name)
                    .is_some_and(|field| field.at == at && field.dwords == words)),
        "CS_Reduction push ABI changed: {:?}",
        lowered.push
    );
    Ok(())
}

pub(super) fn pipeline(ready: &EffectReadiness) -> Result<Arc<Pipeline>> {
    let cache = || {
        CACHE
            .lock()
            .ok()
            .context("ColorPicker reduction pipeline cache poisoned")
    };
    if let Some(p) = cache()?.clone() {
        return Ok(p);
    }
    let effect = ready
        .effect("ColorPicker")
        .context("ColorPicker effect missing")?;
    let pass = effect
        .pass(0, 0)
        .context("ColorPicker reduction variation missing")?;
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("ColorPicker reduction variation is not compute");
    };
    let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, id)?;
    let lowered = sv_shader::lower(&input, &Default::default())
        .context("lowering mounted CS_Reduction")?;
    check_abi(&lowered)?;
    // Never hold the cache lock across the device helper (see fixed.rs).
    let pipe = create_pipeline(&lowered, &TYPES, false)?;
    Ok(cache()?.get_or_insert(pipe).clone())
}

struct Keep {
    _dispatch: Dispatch,
    _records: OwnedBuffer,
}

pub(super) struct Targets {
    pub depth: vk::ImageView,
    pub color: vk::ImageView,
}

/// Push words: `USER[0:1]` (the SRT base; every path is a Vulkan binding, so
/// no guest pointer is published) and the table request stride.
pub(super) fn push_words() -> [u32; 3] {
    [0, 0, TABLE_STRIDE]
}

pub(super) fn record(
    rec: &mut Recording<'_>,
    program: &Arc<Pipeline>,
    targets: Targets,
    records: OwnedBuffer,
    table: vk::DescriptorBufferInfo,
    count: u32,
) -> Result<()> {
    ensure!(count > 0 && count <= MAX_TILES, "invalid ColorPicker tile count {count}");
    ensure!(
        table.range == u64::from(TABLE_DWORDS) * 4,
        "invalid ColorPicker reduction table range"
    );
    ensure!(
        program.device.handle() == rec.device.handle(),
        "foreign ColorPicker reduction pipeline device"
    );
    let sizes = [
        vk::DescriptorPoolSize::default().ty(SAMPLED).descriptor_count(2),
        vk::DescriptorPoolSize::default().ty(SSBO).descriptor_count(2),
    ];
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
    let images = [targets.depth, targets.color].map(|view| {
        vk::DescriptorImageInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
    });
    let buffers = [
        vk::DescriptorBufferInfo::default()
            .buffer(records.handle())
            .range(u64::from(count) * RECORD_DWORDS as u64 * 4),
        table,
    ];
    let mut writes = Vec::with_capacity(4);
    for (i, info) in images.iter().enumerate() {
        writes.push(
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i as u32)
                .descriptor_type(SAMPLED)
                .image_info(std::slice::from_ref(info)),
        );
    }
    for (i, info) in buffers.iter().enumerate() {
        writes.push(
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(2 + i as u32)
                .descriptor_type(SSBO)
                .buffer_info(std::slice::from_ref(info)),
        );
    }
    unsafe { rec.device.update_descriptor_sets(&writes, &[]) };
    (rec.retain)(Arc::new(Keep {
        _dispatch: dispatch,
        _records: records,
    }))?;
    let push = push_words().map(u32::to_le_bytes).concat();
    skylinevice_color_picker::owner::table_barrier(rec.device, rec.command, &table, true);
    unsafe {
        rec.device
            .cmd_bind_pipeline(rec.command, vk::PipelineBindPoint::COMPUTE, program.pipeline);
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
        // 0131872F..0131874C: 920B80(ctx, u8 +39A8, 1, 1); one group per tile.
        rec.device.cmd_dispatch(rec.command, count, 1, 1);
    }
    skylinevice_color_picker::owner::table_barrier(rec.device, rec.command, &table, false);
    Ok(())
}
