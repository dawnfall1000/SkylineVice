//! Geometry for the retail UI cache producer at ELF 0x02fe2440 and the
//! ordered primitive draw at 0x01a1ffa0. The title still owns cache identity,
//! preparation results and draw order. The caller supplies the live recipes
//! and material state for the selected pass.

use std::mem::size_of;
use std::num::NonZeroU32;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame, SubmittedFrame};

#[derive(Clone, Copy)]
pub(crate) struct UiMeshCounts {
    pub vertex_stride: NonZeroU32,
    pub vertex_count: u32,
    pub index_count: u32,
}

pub(crate) struct UiConvertedSpan<'a> {
    /// Produced by the selected vertex conversion at ELF 0x02fe28f3.
    pub vertices: &'a [u8],
    /// Original source words before adding the preceding vertex count.
    pub indices: &'a [u16],
}

struct UiMeshStorage {
    device: Device,
    buffer: OwnedBuffer,
    index_offset: vk::DeviceSize,
}

/// Attach one entry to the retained title cache identity after successful
/// preparation. Clone this lease on a hit. Replacement or eviction releases
/// the cache's lease while each outstanding recording keeps its own.
#[derive(Clone)]
pub(crate) struct UiMeshCacheEntry {
    counts: UiMeshCounts,
    storage: Option<Arc<UiMeshStorage>>,
}

impl UiMeshCacheEntry {
    /// Pack every span of a new cache entry in the original producer order.
    /// A skipped or unwritten title span must be resolved by the caller before
    /// admission. Propagate errors to the original preparation failure path
    /// and publish the entry only on success. A zero-index entry can be cached
    /// without GPU storage.
    ///
    /// # Safety
    /// `memory` must describe the physical device of `device`. The renderer
    /// keeps the logical device alive until all cache and frame leases are
    /// released. Host writes finish before the first queue submission.
    pub(crate) unsafe fn prepare(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        counts: UiMeshCounts,
        spans: &[UiConvertedSpan<'_>],
    ) -> Result<Self> {
        let stride = counts.vertex_stride.get() as usize;
        let (vertex_bytes, index_count) = spans.iter().try_fold(
            (0usize, 0usize),
            |(vertex_bytes, index_count), span| -> Result<_> {
                ensure!(span.vertices.len() % stride == 0, "partial UI vertex span");
                Ok((
                    vertex_bytes
                        .checked_add(span.vertices.len())
                        .context("UI vertex byte count overflow")?,
                    index_count
                        .checked_add(span.indices.len())
                        .context("UI index count overflow")?,
                ))
            },
        )?;
        ensure!(
            vertex_bytes / stride == counts.vertex_count as usize
                && index_count == counts.index_count as usize,
            "converted UI spans do not match title cache counts"
        );
        if index_count == 0 {
            return Ok(Self {
                counts,
                storage: None,
            });
        }
        ensure!(vertex_bytes != 0, "indexed UI mesh has no vertices");

        let index_offset = vertex_bytes
            .checked_next_multiple_of(size_of::<u16>())
            .context("UI index offset overflow")?;
        let index_bytes = index_count
            .checked_mul(size_of::<u16>())
            .context("UI index byte count overflow")?;
        let size = index_offset
            .checked_add(index_bytes)
            .context("UI mesh storage size overflow")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .context("reserve UI mesh bytes")?;
        for span in spans {
            bytes.extend_from_slice(span.vertices);
        }
        bytes.resize(index_offset, 0);
        let mut vertex_base = 0u16;
        for span in spans {
            for index in span.indices {
                // Stock adds R13W to each index at 0x02fe2956 and in the
                // unrolled loop. Preserve the word-sized arithmetic.
                bytes.extend_from_slice(&index.wrapping_add(vertex_base).to_le_bytes());
            }
            vertex_base = vertex_base.wrapping_add((span.vertices.len() / stride) as u16);
        }
        let usage = vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER;
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                size as vk::DeviceSize,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        };
        unsafe { buffer.write_full(&bytes)? };
        Ok(Self {
            counts,
            storage: Some(Arc::new(UiMeshStorage {
                device: device.clone(),
                buffer,
                index_offset: index_offset as vk::DeviceSize,
            })),
        })
    }
}

/// The caller uses the same descriptions to build the supplied VkPipeline.
pub(crate) struct UiVertexLayout<'a> {
    pub binding: vk::VertexInputBindingDescription,
    pub attributes: &'a [vk::VertexInputAttributeDescription],
}

pub(crate) enum UiDrawInstances {
    Single,
    /// Batch kind 2, using the count from batch +0x48.
    Instanced(u32),
}

pub(crate) struct UiIndexedDraw {
    /// Draw's first u16 index in the original index allocation.
    pub first_index_in_storage: u64,
    /// Cache entry +0x80, based at the start of that same allocation.
    pub cache_index_byte_offset: u64,
    pub index_count: u32,
    pub instances: UiDrawInstances,
}

/// Retains geometry through the active recording and its actual submitted
/// generation, including when WSI rejects a present after successful submit.
/// Drop after a successful frame abort, or call `retire` with the submission.
#[must_use = "keep the UI frame leases through abort or submission retirement"]
pub(crate) struct UiMeshFrame {
    frame: RecordingFrame,
    storage: Vec<Arc<UiMeshStorage>>,
}

impl UiMeshFrame {
    pub(crate) fn new(frame: RecordingFrame) -> Self {
        Self {
            frame,
            storage: Vec::new(),
        }
    }

    /// Record one admitted UI batch inside the caller's rendering scope.
    /// The caller orders this call with mask, transform, target and fill
    /// transitions. An invalid layout or range emits no commands.
    ///
    /// # Safety
    /// The active command buffer, pipeline and mesh must belong to the same
    /// live device. The graphics pipeline must match the layout and rendering
    /// scope. Bind any required descriptors, constants and dynamic state, and
    /// ensure the selected indices and attributes are valid for the mesh. Keep
    /// this frame owner and all other referenced resources until command reset
    /// or completion. Restore bindings needed by the next title draw.
    pub(crate) unsafe fn record_indexed(
        &mut self,
        commands: &FrameCommands,
        mesh: &UiMeshCacheEntry,
        layout: &UiVertexLayout<'_>,
        pipeline: vk::Pipeline,
        draw: UiIndexedDraw,
    ) -> Result<()> {
        unsafe { self.record_indexed_with(commands, mesh, layout, pipeline, draw, |_| {}) }
    }

    /// Run the pass's dynamic state and resource bindings only once all
    /// indexed draw validation and lifetime reservation have succeeded.
    /// The callback has the same command-buffer obligations as `record_indexed`.
    pub(crate) unsafe fn record_indexed_with(
        &mut self,
        commands: &FrameCommands,
        mesh: &UiMeshCacheEntry,
        layout: &UiVertexLayout<'_>,
        pipeline: vk::Pipeline,
        draw: UiIndexedDraw,
        bind_material: impl FnOnce(vk::CommandBuffer),
    ) -> Result<()> {
        ensure!(
            commands
                .active()
                .is_some_and(|active| active.key() == self.frame.key()),
            "UI mesh recording is not the active frame"
        );
        ensure!(
            draw.cache_index_byte_offset % 2 == 0,
            "misaligned UI cache index offset"
        );
        let first_index = draw
            .first_index_in_storage
            .checked_sub(draw.cache_index_byte_offset / 2)
            .and_then(|v| u32::try_from(v).ok())
            .context("UI draw starts outside its cached index span")?;
        ensure!(
            first_index <= mesh.counts.index_count
                && draw.index_count <= mesh.counts.index_count - first_index,
            "UI draw exceeds its cached index span"
        );
        let instance_count = match draw.instances {
            UiDrawInstances::Single => 1,
            UiDrawInstances::Instanced(count) => count,
        };
        if draw.index_count == 0 || instance_count == 0 {
            return Ok(());
        }
        ensure!(
            layout.binding.stride == mesh.counts.vertex_stride.get()
                && layout.binding.input_rate == vk::VertexInputRate::VERTEX
                && layout
                    .attributes
                    .iter()
                    .all(|attribute| attribute.binding == layout.binding.binding),
            "UI vertex layout does not match the cached packed stream"
        );
        ensure!(
            pipeline != vk::Pipeline::null(),
            "missing UI graphics pipeline"
        );
        let storage = mesh
            .storage
            .as_ref()
            .context("missing indexed UI storage")?;
        self.storage
            .try_reserve(1)
            .context("retain UI frame geometry")?;
        self.storage.push(Arc::clone(storage));

        let command = self.frame.command_buffer();
        let buffer = storage.buffer.handle();
        unsafe {
            storage
                .device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, pipeline);
            bind_material(command);
            storage.device.cmd_bind_vertex_buffers(
                command,
                layout.binding.binding,
                &[buffer],
                &[0],
            );
            storage.device.cmd_bind_index_buffer(
                command,
                buffer,
                storage.index_offset,
                vk::IndexType::UINT16,
            );
            // Both stock branches use zero draw-relative vertex and instance
            // base. The dedicated native allocation already starts at this mesh.
            storage.device.cmd_draw_indexed(
                command,
                draw.index_count,
                instance_count,
                first_index,
                0,
                0,
            );
        }
        Ok(())
    }

    pub(crate) fn retire(
        &mut self,
        commands: &mut FrameCommands,
        submitted: SubmittedFrame,
    ) -> Result<bool> {
        ensure!(
            submitted.key() == self.frame.key(),
            "foreign UI frame submission"
        );
        if !commands.is_complete(submitted)? {
            return Ok(false);
        }
        self.storage.clear();
        Ok(true)
    }
}
