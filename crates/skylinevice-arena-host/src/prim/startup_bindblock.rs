//! PR3 engine bind block and exact normalized deferred acquire arm.
//! No AGC SRT/register/packet input is accepted by the Vulkan builder.
#![allow(dead_code)] // Typed ingress is wired only by a proven pass owner.

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, OnceLock};

use crate::startup_reader_chokes::{Lease, Recording, startup_reader_deferred::DeferredRecorder};

const DCB_OFFSET: usize = 0x12610;
const STRIDE: usize = 0x18;
const TYPED: u32 = 0x2000_0000;
const PAYLOAD_MASK: u32 = 0x1fff_ffff;
const MAX_NORMALIZED: usize = 2 * 0x800 - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeferredOp {
    Range {
        flags: u32,
        length: u32,
        address_or_key: u64,
    },
    Typed {
        id: u8,
        selectors: u64,
        object: u64,
    },
}

/// The second dword and high selector word are kept opaque. Do not equate
/// the packed selector or a stock range address with a native view identity.
fn decode(row: &[u8; STRIDE]) -> (u32, DeferredOp) {
    let header = u32::from_le_bytes([row[0], row[1], row[2], row[3]]);
    let size = u32::from_le_bytes([row[8], row[9], row[10], row[11]]);
    let selectors = u64::from_le_bytes(row[8..16].try_into().expect("fixed field"));
    let object = u64::from_le_bytes(row[16..24].try_into().expect("fixed field"));
    (
        header,
        if header & TYPED == 0 {
            DeferredOp::Range {
                flags: header & PAYLOAD_MASK,
                length: size,
                address_or_key: object,
            }
        } else {
            DeferredOp::Typed {
                id: header as u8,
                selectors,
                object,
            }
        },
    )
}

fn acquire_group(rows: &[[u8; STRIDE]]) -> Result<bool> {
    let mut acquire = false;
    for (i, row) in rows.iter().enumerate() {
        let (header, op) = decode(row);
        match op {
            DeferredOp::Range { flags: 0, .. } => (),
            // 22EE5..22EF8 counts any record with bits 5/6 (even when
            // length=0); 230E7 maps these to the GLOBAL acquire at 23127.
            // 23133 then removes both from the per-range acquire mask. No
            // other flags, typed work, events, releases or labels admitted.
            DeferredOp::Range {
                flags: 0x20 | 0x40 | 0x60,
                ..
            } => acquire = true,
            _ => anyhow::bail!(
                "unlowered deferred op {i}/{}: header {header:#010x}, {op:?}",
                rows.len()
            ),
        }
    }
    Ok(acquire)
}

static RECORDER: OnceLock<DeferredRecorder> = OnceLock::new();

/// Same contract as the incumbent deferred recorder: trust only an explicitly
/// captured engine context and generation. Ok(false) means unclaimed and no
/// callback was entered; exact native owners return an error if no longer live.
pub(crate) fn register_recorder(recorder: DeferredRecorder) -> Result<()> {
    RECORDER
        .set(recorder)
        .map_err(|_| anyhow::anyhow!("bind-block recorder already installed"))
}

/// # Safety
/// Installed only at 22DF0. The decoder owns the live normalized array for
/// `count` records. Holds no guest pointer across the synchronous callback.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bindblock_deferred(
    image: usize,
    dcb: usize,
    records: usize,
    count: u32,
) -> u32 {
    let Some(recorder) = RECORDER.get() else {
        return 0;
    };
    let run = || -> Result<bool> {
        let ctx = dcb
            .checked_sub(DCB_OFFSET)
            .filter(|p| *p != 0)
            .context("invalid DCB owner")?;
        let mut entered = false;
        let mut work = |rec: &mut Recording<'_>| -> Result<()> {
            ensure!(!entered, "deferred callback replay");
            entered = true;
            let count = count as usize;
            ensure!(
                (1..=MAX_NORMALIZED).contains(&count)
                    && records != 0
                    && records.checked_add(count * STRIDE).is_some(),
                "invalid normalized span"
            );
            let rows = unsafe { std::slice::from_raw_parts(records as *const [u8; STRIDE], count) };
            let acquire = acquire_group(rows)?;
            ensure!(!rec.dynamic_rendering, "deferred acquire inside rendering");
            if acquire {
                let barrier = vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .dst_access_mask(
                        vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
                    );
                unsafe {
                    rec.device.cmd_pipeline_barrier2(
                        rec.command,
                        &vk::DependencyInfo::default().memory_barriers(&[barrier]),
                    );
                }
            }
            Ok(())
        };
        let claimed = recorder(image, ctx, &mut work)?;
        ensure!(
            claimed == entered,
            "deferred renderer owner/callback mismatch"
        );
        Ok(claimed)
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(false)) => 0,
        Ok(Ok(true)) => 1,
        Ok(Err(e)) => {
            eprintln!("SkylineVice PR3 deferred: {e:#}");
            2
        }
        Err(_) => 2,
    }
}

/// One caller-supplied native storage/uniform binding. The declared usage and
/// allocation limit must come from the backing's typed owner, not a guest V#.
#[derive(Clone)]
pub(crate) struct BufferBind {
    pub binding: u32,
    pub ty: vk::DescriptorType,
    pub usage: vk::BufferUsageFlags,
    pub buffer: vk::Buffer,
    pub allocation: u64,
    pub offset: u64,
    pub size: u64,
    pub lease: Lease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BindKey {
    pub image: usize,
    pub context: usize,
    pub pass: usize,
    /// A frame owner generation, not a recycled command slot.
    pub generation: crate::startup_frame_commands::FrameGeneration,
}

/// `bindings` is the authoritative lowered shader's set-zero contract; no
/// arrays, extra sets, dynamic offsets, or PS5 user-data word mapping.
pub(crate) struct ComputeLayout<'a> {
    pub pipeline: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    pub set_zero: vk::DescriptorSetLayout,
    pub bindings: &'a [(u32, vk::DescriptorType)],
    pub push_size: u32,
    pub lease: Lease,
}

struct OwnedSet {
    device: Device,
    pool: vk::DescriptorPool,
}
impl Drop for OwnedSet {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) }
    }
}

/// Immutable per-generation bind block. No console slot publication and no
/// descriptor rewrites after recording; GPU last use is the frame fence.
pub(crate) struct BindBlock {
    key: BindKey,
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    set: vk::DescriptorSet,
    push: Vec<u8>,
    group_limits: [u32; 3],
    owners: Vec<Lease>,
}

impl BindBlock {
    /// # Safety
    /// Layout/pipeline/set and buffer metadata are from the same live device;
    /// the provider guarantees the actual layout matches its declaration,
    /// including the byte-exact COMPUTE push interval [0,push_size).
    pub(crate) unsafe fn build(
        device: &Device,
        limits: &vk::PhysicalDeviceLimits,
        key: BindKey,
        layout: ComputeLayout<'_>,
        buffers: &[BufferBind],
        push: &[u8],
    ) -> Result<Self> {
        ensure!(
            key.image != 0 && key.context != 0 && key.pass != 0,
            "null bind owner key"
        );
        ensure!(
            layout.pipeline != vk::Pipeline::null()
                && layout.layout != vk::PipelineLayout::null()
                && layout.set_zero != vk::DescriptorSetLayout::null(),
            "missing native compute layout"
        );
        ensure!(
            push.len() == layout.push_size as usize
                && layout.push_size % 4 == 0
                && layout.push_size <= limits.max_push_constants_size,
            "invalid push-constant span"
        );
        ensure!(
            buffers.len() == layout.bindings.len(),
            "descriptor schema not completely bound"
        );
        let mut sizes: Vec<vk::DescriptorPoolSize> = Vec::new();
        for (i, b) in buffers.iter().enumerate() {
            ensure!(
                !buffers[..i].iter().any(|other| other.binding == b.binding)
                    && layout.bindings.contains(&(b.binding, b.ty)),
                "unknown or duplicate binding {}",
                b.binding
            );
            let (usage, alignment, max_range) = match b.ty {
                vk::DescriptorType::STORAGE_BUFFER => (
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    limits.min_storage_buffer_offset_alignment,
                    limits.max_storage_buffer_range,
                ),
                vk::DescriptorType::UNIFORM_BUFFER => (
                    vk::BufferUsageFlags::UNIFORM_BUFFER,
                    limits.min_uniform_buffer_offset_alignment,
                    limits.max_uniform_buffer_range,
                ),
                _ => anyhow::bail!("unsupported buffer descriptor type {:?}", b.ty),
            };
            ensure!(
                b.buffer != vk::Buffer::null()
                    && b.usage.contains(usage)
                    && b.size != 0
                    && b.size <= max_range.into()
                    && alignment != 0
                    && b.offset % alignment == 0
                    && b.offset
                        .checked_add(b.size)
                        .is_some_and(|end| end <= b.allocation),
                "invalid buffer bound at {}",
                b.binding
            );
            if let Some(size) = sizes.iter_mut().find(|size| size.ty == b.ty) {
                size.descriptor_count += 1;
            } else {
                sizes.push(vk::DescriptorPoolSize {
                    ty: b.ty,
                    descriptor_count: 1,
                });
            }
        }
        let own = Arc::new(OwnedSet {
            device: device.clone(),
            pool: unsafe {
                device.create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )?
            },
        });
        let set = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(own.pool)
                    .set_layouts(&[layout.set_zero]),
            )?
        }[0];
        let infos: Vec<_> = buffers
            .iter()
            .map(|b| {
                vk::DescriptorBufferInfo::default()
                    .buffer(b.buffer)
                    .offset(b.offset)
                    .range(b.size)
            })
            .collect();
        let writes: Vec<_> = buffers
            .iter()
            .zip(&infos)
            .map(|(b, info)| {
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(b.binding)
                    .descriptor_type(b.ty)
                    .buffer_info(std::slice::from_ref(info))
            })
            .collect();
        unsafe { device.update_descriptor_sets(&writes, &[]) };
        let mut owners: Vec<Lease> = vec![own, layout.lease];
        owners.extend(buffers.iter().map(|b| b.lease.clone()));
        Ok(Self {
            key,
            device: device.clone(),
            pipeline: layout.pipeline,
            layout: layout.layout,
            set,
            push: push.to_vec(),
            group_limits: limits.max_compute_work_group_count,
            owners,
        })
    }

    /// # Safety
    /// Caller supplies the exact active frame identity and a compute-capable
    /// exclusive recording with prior resource dependencies already satisfied.
    /// This performs no independent submission and adds no guessed barriers.
    pub(crate) unsafe fn dispatch(
        &self,
        device: &Device,
        commands: &mut crate::startup_frame_commands::FrameCommands,
        key: BindKey,
        groups: [u32; 3],
    ) -> Result<()> {
        ensure!(
            key == self.key && device.handle() == self.device.handle(),
            "foreign bind-block owner or device"
        );
        let active = commands
            .active()
            .filter(|frame| frame.key() == key.generation)
            .context("inactive or stale bind-block generation")?;
        let command = active.command_buffer();
        ensure!(
            groups
                .into_iter()
                .zip(self.group_limits)
                .all(|(value, max)| value <= max),
            "dispatch group count exceeds limits"
        );
        for owner in &self.owners {
            commands.retain(key.generation, owner.clone())?;
        }
        unsafe {
            device.cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            device.cmd_bind_descriptor_sets(
                command,
                vk::PipelineBindPoint::COMPUTE,
                self.layout,
                0,
                &[self.set],
                &[],
            );
            if !self.push.is_empty() {
                device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    &self.push,
                );
            }
            let [x, y, z] = groups;
            device.cmd_dispatch(command, x, y, z);
        }
        Ok(())
    }
}
