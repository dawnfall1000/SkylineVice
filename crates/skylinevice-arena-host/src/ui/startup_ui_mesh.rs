//! Geometry for the retail UI cache producer at ELF 0x02fe2440 and the
//! ordered primitive draw at 0x01a1ffa0. The title still owns cache identity,
//! preparation results and draw order. The caller supplies the live recipes
//! and material state for the selected pass.

use std::mem::{align_of, size_of};
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame, SubmittedFrame};
use crate::startup_ui_ingress::{UiBatchKey, UiGuestRead, UiPreparedBatch};

pub(super) fn guest_word<const N: usize>(
    guest: &impl UiGuestRead,
    base: usize,
    offset: usize,
) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    let address = base
        .checked_add(offset)
        .context("UI record address overflow")?;
    guest.copy(address, &mut bytes)?;
    Ok(bytes)
}

/// The stock cache owner retains this ticket, not the guest +0x20 cell.
/// Drop on eviction/replacement/destruction; frame recording retains its own
/// Vulkan lease. Never publish a substitute guest cache entry.
pub(crate) struct UiCacheTicket {
    pub(super) key: UiBatchKey,
    entry: NonZeroUsize,
    pub(super) prepared: Arc<UiPreparedBatch>,
}

impl UiCacheTicket {
    /// Call after the original cache publication (or a hit on the same
    /// generation), not merely after a successful conversion.
    pub(crate) fn retain(
        guest: &impl UiGuestRead,
        key: UiBatchKey,
        entry: NonZeroUsize,
        prepared: Arc<UiPreparedBatch>,
    ) -> Result<Self> {
        let ticket = Self {
            key,
            entry,
            prepared,
        };
        ensure!(
            ticket.prepared.key() == key,
            "UI geometry belongs to another batch generation"
        );
        ticket.check_linked_publication(guest, key)?;
        let indices = ticket.direct_indices(guest)?;
        ensure!(
            ticket.prepared.index_count() == indices.index_count
                && ticket.prepared.geometry().indexed_lease(&indices)?.is_some(),
            "published UI count is not the prepared mesh payload"
        );
        Ok(ticket)
    }

    pub(super) fn check_publication(
        &self,
        guest: &impl UiGuestRead,
        current: UiBatchKey,
    ) -> Result<()> {
        ensure!(current == self.key, "foreign or retired UI cache ticket");
        ensure!(
            usize::from_le_bytes(guest_word(guest, current.batch.get(), 0x20)?) == self.entry.get(),
            "UI cache publication changed"
        );
        Ok(())
    }

    /// Require completed stock publication, not just the +20 store. Both
    /// cache hit (5169C3) and successful miss (2FE2714) insert batch+10
    /// between the entry's association sentinel and its previous tail.
    /// A later hit can move the tail; the node must still have reciprocal links.
    pub(super) fn check_linked_publication(
        &self,
        guest: &impl UiGuestRead,
        current: UiBatchKey,
    ) -> Result<()> {
        self.check_publication(guest, current)?;
        check_association(guest, current.batch, self.entry)
    }

    /// Resolve the selected ordinary draw's stock allocation-relative range
    /// from the retained entry (01A21239..47), not a PS5 packet/address.
    pub(super) fn direct_indices(&self, guest: &impl UiGuestRead) -> Result<UiIndexedDraw> {
        let offset = u64::from_le_bytes(guest_word(guest, self.entry.get(), 0x80)?);
        let count = u32::from_le_bytes(guest_word(guest, self.entry.get(), 0x5c)?);
        ensure!(
            offset % 2 == 0 && count != 0,
            "empty or misaligned UI cache range"
        );
        Ok(UiIndexedDraw {
            first_index_in_storage: offset / 2,
            cache_index_byte_offset: offset,
            index_count: count,
            instances: UiDrawInstances::Single,
        })
    }
}

// Do not accept an unrelated but locally reciprocal list. Bound the walk so
// malformed or overly shared associations refuse instead of looping. The
// reader's verified spans must cover any traversed neighbor nodes.
fn check_association(
    guest: &impl UiGuestRead,
    batch: NonZeroUsize,
    entry: NonZeroUsize,
) -> Result<()> {
    let word = |p, o| guest_word(guest, p, o).map(usize::from_le_bytes);
    let node = batch.get().checked_add(0x10).context("UI cache node overflow")?;
    let sentinel = entry.get().checked_add(0x20).context("UI cache list overflow")?;
    let valid = |p: usize| p != 0 && p != usize::MAX && p % align_of::<usize>() == 0;
    ensure!(node != sentinel, "UI cache association aliases its sentinel");
    let prev = word(node, 0)?;
    ensure!(
        valid(prev) && prev != node && word(prev, 8)? == node,
        "UI cache association previous link is not published"
    );
    let mut current = node;
    for _ in 0..256 {
        let next = word(current, 8)?;
        ensure!(
            valid(next) && next != current && next != node && word(next, 0)? == current,
            "UI cache association next link is not published"
        );
        if next == sentinel {
            return Ok(());
        }
        current = next;
    }
    anyhow::bail!("UI cache association never reaches its entry sentinel")
}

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
    /// Extract the Vulkan vertex/index lease for the generic indexed recorder.
    /// Both offsets are relative to the compact native allocation, not the
    /// PS5 cache. `None` is only the stock zero-count or zero-instance path.
    pub(crate) fn indexed_lease(&self, draw: &UiIndexedDraw) -> Result<Option<UiIndexedLease>> {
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
            first_index <= self.counts.index_count
                && draw.index_count <= self.counts.index_count - first_index,
            "UI draw exceeds its cached index span"
        );
        let instance_count = match draw.instances {
            UiDrawInstances::Single => 1,
            UiDrawInstances::Instanced(count) => count,
        };
        if draw.index_count == 0 || instance_count == 0 {
            return Ok(None);
        }
        let storage = self
            .storage
            .as_ref()
            .context("missing indexed UI storage")?
            .clone();
        Ok(Some(UiIndexedLease {
            storage,
            first_index,
            index_count: draw.index_count,
            instance_count,
            vertex_stride: self.counts.vertex_stride,
        }))
    }
}

/// The generic reader must retain `keep_alive()` on the matching recording
/// and use UINT16, vertex/base-instance zero, vertex buffer offset zero.
pub(crate) struct UiIndexedLease {
    storage: Arc<UiMeshStorage>,
    pub first_index: u32,
    pub index_count: u32,
    pub instance_count: u32,
    pub vertex_stride: NonZeroU32,
}

impl UiIndexedLease {
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.storage.buffer.handle()
    }
    pub(crate) fn index_offset(&self) -> vk::DeviceSize {
        self.storage.index_offset
    }
    pub(crate) fn keep_alive(&self) -> Arc<dyn Send + Sync> {
        self.storage.clone()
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
        let Some(lease) = mesh.indexed_lease(&draw)? else {
            return Ok(());
        };
        ensure!(
            layout.binding.stride == lease.vertex_stride.get()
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
        self.storage
            .try_reserve(1)
            .context("retain UI frame geometry")?;
        self.storage.push(Arc::clone(&lease.storage));

        let storage = &lease.storage;
        let command = self.frame.command_buffer();
        let buffer = lease.buffer();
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
                lease.index_offset(),
                vk::IndexType::UINT16,
            );
            // Both stock branches use zero draw-relative vertex and instance
            // base. The dedicated native allocation already starts at this mesh.
            storage.device.cmd_draw_indexed(
                command,
                lease.index_count,
                lease.instance_count,
                lease.first_index,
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

#[cfg(test)]
mod batch_tests {
    use super::*;

    #[test]
    fn ui_cache_association_reaches_the_entry_not_a_foreign_sentinel() -> Result<()> {
        use crate::startup_ui_ingress::{UiGuestSpan, UiGuestSpans};
        let at = 0x1000usize;
        let batch = NonZeroUsize::new(at).unwrap();
        let node = at + 0x10;
        let second = at + 0x40;
        let entry = NonZeroUsize::new(at + 0x80).unwrap();
        let sentinel = entry.get() + 0x20;
        let mut bytes = [0; 0x100];
        let list = |bytes: &mut [u8], fields: [(usize, usize); 6]| {
            for (addr, value) in fields {
                bytes[addr - at..addr - at + 8].copy_from_slice(&value.to_le_bytes());
            }
        };
        let check = |bytes: &[u8]| {
            check_association(
                &UiGuestSpans(&[UiGuestSpan { address: at, bytes }]),
                batch,
                entry,
            )
        };
        list(&mut bytes, [
            (node, sentinel), (node + 8, second), (second, node),
            (second + 8, sentinel), (sentinel, second), (sentinel + 8, node),
        ]);
        check(&bytes)?;
        let foreign = sentinel + 0x20;
        list(&mut bytes, [
            (node, foreign), (node + 8, second), (second, node),
            (second + 8, foreign), (foreign, second), (foreign + 8, node),
        ]);
        assert!(check(&bytes).is_err());
        Ok(())
    }

    #[test]
    fn live_index_range_cannot_wrap_or_escape_compact_mesh() -> Result<()> {
        let mesh = UiMeshCacheEntry {
            counts: UiMeshCounts {
                vertex_stride: NonZeroU32::new(8).unwrap(),
                vertex_count: 3,
                index_count: 3,
            },
            storage: None,
        };
        let mut draw = UiIndexedDraw {
            first_index_in_storage: 0x401,
            cache_index_byte_offset: 0x800,
            index_count: 0,
            instances: UiDrawInstances::Single,
        };
        assert!(mesh.indexed_lease(&draw)?.is_none());
        draw.index_count = 3;
        assert!(mesh.indexed_lease(&draw).is_err());
        draw.first_index_in_storage = 0x3ff;
        draw.index_count = 1;
        assert!(mesh.indexed_lease(&draw).is_err());
        draw.first_index_in_storage = 0x400;
        draw.cache_index_byte_offset = 0x801;
        assert!(mesh.indexed_lease(&draw).is_err());
        Ok(())
    }
}
