use crate::gpu::GpuContext;
use anyhow::{Result, anyhow, ensure};
use ash::{Device, util, vk};
use std::{collections::HashMap, io::Cursor, slice};

const CAPACITY: usize = 2112;
const BITMAP_WORDS: usize = CAPACITY / 32;
const INPUT_STRIDE: usize = 1 + BITMAP_WORDS + 3 * CAPACITY;
const GUARD: usize = 19;
const OUTPUT_STRIDE: usize = 2 * GUARD + 3 * CAPACITY;
const GROUP_SIZE: usize = 1024;
const RESULT_BYTES: usize = 8 + 4 * GROUP_SIZE;
const COUNTS: [usize; 9] = [0, 64, 64, 64, 37, 1024, 1025, 2093, 2112];

fn kept(case: usize, t: usize) -> bool {
    match case {
        0 | 1 => false,
        2 => t == 31 || t == 32,
        3 => t >= 32,
        4 => t >= 30,
        5 | 8 => true,
        6 => matches!(t, 0 | 31 | 32 | 1023 | 1024),
        _ => ((t * 101 + t / 7) % 17) < 5,
    }
}

fn indices(case: usize, t: usize) -> [u16; 3] {
    let id = (case * CAPACITY + t) as u16;
    [id, id ^ 0x9317, id.wrapping_mul(37)]
}

struct Fixture {
    bytes: Vec<u8>,
    output: usize,
    results: usize,
}

impl Fixture {
    fn new(alignment: usize) -> Self {
        let output = (4 * INPUT_STRIDE * COUNTS.len()).next_multiple_of(alignment);
        let results = (output + 2 * OUTPUT_STRIDE * COUNTS.len()).next_multiple_of(alignment);
        let mut bytes = vec![0xa5; results + RESULT_BYTES * COUNTS.len()];
        for (case, count) in COUNTS.into_iter().enumerate() {
            let batch = 4 * INPUT_STRIDE * case;
            bytes[batch..batch + 4].copy_from_slice(&(count as u32).to_ne_bytes());
            // Bits past count are deliberately set to exercise the final partial iteration.
            for w in 0..BITMAP_WORDS {
                let mut mask = 0u32;
                for bit in 0..32 {
                    let t = 32 * w + bit;
                    if t >= count || kept(case, t) {
                        mask |= 1 << bit;
                    }
                }
                let at = batch + 4 * (1 + w);
                bytes[at..at + 4].copy_from_slice(&mask.to_ne_bytes());
            }
            for t in 0..count {
                let at = batch + 4 * (1 + BITMAP_WORDS + 3 * t);
                for (i, index) in indices(case, t).into_iter().enumerate() {
                    bytes[at + 4 * i..at + 4 * i + 4]
                        .copy_from_slice(&u32::from(index).to_ne_bytes());
                }
            }
        }
        Self {
            bytes,
            output,
            results,
        }
    }

    fn check(&self, bytes: &[u8]) -> Result<()> {
        for (case, count) in COUNTS.into_iter().enumerate() {
            let mut expected: Vec<_> = (0..count)
                .filter(|&t| kept(case, t))
                .map(|t| indices(case, t))
                .collect();
            let at = self.results + RESULT_BYTES * case;
            let total = u32::from_ne_bytes(bytes[at..at + 4].try_into()?);
            let width = u32::from_ne_bytes(bytes[at + 4..at + 8].try_into()?);
            ensure!(
                width == 32,
                "collector batch {case} ran at subgroup size {width}"
            );
            ensure!(
                total as usize == expected.len(),
                "collector batch {case} returned {total} survivors, expected {}",
                expected.len()
            );

            let start = self.output + 2 * OUTPUT_STRIDE * case;
            let first = start + 2 * GUARD;
            let last = first + 6 * expected.len();
            let end = start + 2 * OUTPUT_STRIDE;
            ensure!(
                bytes[start..first]
                    .iter()
                    .chain(&bytes[last..end])
                    .all(|&b| b == 0xa5),
                "collector wrote outside the payload for batch {case}"
            );
            let mut actual: Vec<[u16; 3]> = bytes[first..last]
                .as_chunks::<6>()
                .0
                .iter()
                .map(|p| {
                    [
                        u16::from_ne_bytes([p[0], p[1]]),
                        u16::from_ne_bytes([p[2], p[3]]),
                        u16::from_ne_bytes([p[4], p[5]]),
                    ]
                })
                .collect();
            // Vulkan assigns local invocations to subgroups. Use that observed mapping
            // to check ballot ranks without assuming a particular subgroup scheduling order.
            let mut last_in_reservation = HashMap::new();
            for (slot, triple) in actual.iter().enumerate() {
                let id = usize::from(triple[0]);
                ensure!(
                    (case * CAPACITY..case * CAPACITY + count).contains(&id),
                    "collector returned foreign triangle {id} in batch {case}"
                );
                let triangle = id - case * CAPACITY;
                let location = at + 8 + 4 * (triangle % GROUP_SIZE);
                let subgroup_lane = u32::from_ne_bytes(bytes[location..location + 4].try_into()?);
                let key = (triangle / GROUP_SIZE, subgroup_lane / width);
                let lane = subgroup_lane % width;
                if let Some((prev_slot, prev_lane)) = last_in_reservation.insert(key, (slot, lane))
                {
                    ensure!(
                        slot == prev_slot + 1 && lane > prev_lane,
                        "collector reservation or exclusive prefix differs in batch {case}"
                    );
                }
            }
            actual.sort_unstable();
            expected.sort_unstable();
            ensure!(
                actual == expected,
                "collector index triples differ in batch {case}"
            );
        }
        Ok(())
    }
}

#[derive(Default)]
struct Handles {
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    pipeline_layout: vk::PipelineLayout,
    shader: vk::ShaderModule,
    pipeline: vk::Pipeline,
}

struct Resources<'a> {
    device: &'a Device,
    h: Handles,
}

impl Drop for Resources<'_> {
    fn drop(&mut self) {
        let d = self.device;
        let h = &self.h;
        unsafe {
            d.destroy_pipeline(h.pipeline, None);
            d.destroy_shader_module(h.shader, None);
            d.destroy_pipeline_layout(h.pipeline_layout, None);
            d.destroy_descriptor_pool(h.pool, None);
            d.destroy_descriptor_set_layout(h.layout, None);
        }
    }
}

pub fn verify(gpu: &GpuContext) -> Result<()> {
    let limits = gpu.properties.limits;
    ensure!(
        gpu.wave32 && gpu.storage16,
        "collector requires 32-lane subgroups and 16-bit SSBO storage"
    );
    ensure!(
        limits.max_compute_work_group_size[0] >= 1024
            && limits.max_compute_work_group_invocations >= 1024,
        "collector requires the title's 1024-invocation workgroup"
    );
    let d = &gpu.device;
    let mut res = Resources {
        device: d,
        h: Handles::default(),
    };
    let h = &mut res.h;
    let fixture = Fixture::new(limits.min_storage_buffer_offset_alignment.max(4) as usize);
    let buffer = gpu.buffer(
        fixture.bytes.len() as u64,
        vk::BufferUsageFlags::STORAGE_BUFFER,
        vk::MemoryPropertyFlags::HOST_VISIBLE,
    )?;
    buffer.write(&fixture.bytes)?;
    unsafe {
        let bindings: Vec<_> = (0..3)
            .map(|binding| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            })
            .collect();
        h.layout = d.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
            None,
        )?;
        let pool_sizes = [vk::DescriptorPoolSize {
            ty: vk::DescriptorType::STORAGE_BUFFER,
            descriptor_count: 3,
        }];
        h.pool = d.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&pool_sizes),
            None,
        )?;
        let layouts = [h.layout];
        let set = d.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(h.pool)
                .set_layouts(&layouts),
        )?[0];
        let regions = [
            (0, fixture.output),
            (fixture.output, fixture.results),
            (fixture.results, fixture.bytes.len()),
        ];
        let infos: Vec<_> = regions
            .into_iter()
            .map(|(begin, end)| {
                vk::DescriptorBufferInfo::default()
                    .buffer(buffer.handle)
                    .offset(begin as u64)
                    .range((end - begin) as u64)
            })
            .collect();
        let writes: Vec<_> = infos
            .iter()
            .enumerate()
            .map(|(i, info)| {
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(i as u32)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(slice::from_ref(info))
            })
            .collect();
        d.update_descriptor_sets(&writes, &[]);

        let push = [vk::PushConstantRange {
            stage_flags: vk::ShaderStageFlags::COMPUTE,
            offset: 0,
            size: 12,
        }];
        h.pipeline_layout = d.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default()
                .set_layouts(&layouts)
                .push_constant_ranges(&push),
            None,
        )?;
        let spirv = util::read_spv(&mut Cursor::new(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/collector.comp.spv"
        ))))?;
        h.shader =
            d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spirv), None)?;
        let mut width = vk::PipelineShaderStageRequiredSubgroupSizeCreateInfo::default()
            .required_subgroup_size(32);
        let mut stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(h.shader)
            .name(c"main");
        if gpu.require_wave32 {
            stage = stage.push_next(&mut width);
        }
        let pipeline = vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(h.pipeline_layout);
        h.pipeline = d
            .create_compute_pipelines(vk::PipelineCache::null(), &[pipeline], None)
            .map_err(|(partial, err)| {
                for handle in partial {
                    d.destroy_pipeline(handle, None);
                }
                anyhow!("collector compute pipeline creation failed: {err}")
            })?[0];

        gpu.submit(|cmd| {
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, h.pipeline);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                h.pipeline_layout,
                0,
                &[set],
                &[],
            );
            let constants: Vec<u8> = [INPUT_STRIDE as u32, OUTPUT_STRIDE as u32, 2 * GUARD as u32]
                .into_iter()
                .flat_map(u32::to_ne_bytes)
                .collect();
            d.cmd_push_constants(
                cmd,
                h.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                &constants,
            );
            d.cmd_dispatch(cmd, 1, 1, COUNTS.len() as u32);
            let barrier = [vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ)];
            d.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().memory_barriers(&barrier),
            );
            Ok(())
        })?;
    }
    let mut readback = vec![0u8; fixture.bytes.len()];
    buffer.read(&mut readback)?;
    fixture.check(&readback)?;
    Ok(())
}
