//! Native 029936B0 exposure-buffer subset. Shared OwnedBuffer owns Vulkan storage;
//! no guest descriptor indices, private final-target registry, or host overwrites in flight.
#![allow(dead_code)]
use super::compute::{
    BufferFacts, BufferHistory, BufferOrdering, ComputeAccess, PriorAccess, ResourceOwner,
    ResourceSnapshot,
};
use super::frame_contract::{BufferRef, PublicationKey};
use super::producer_state::ExposureBank;
use crate::startup_reader_chokes::{Lease, Recording};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, atomic::AtomicBool};
use sv_frame::resource_access::AccessState;
use sv_frame::startup_frame_commands::GenerationStatus;
use sv_frame::{FrameCommands, FrameGeneration};

struct OwnedExposureBuffers {
    pair: [sv_vkcore::vk_buffers::OwnedBuffer; 2],
    one: sv_vkcore::vk_buffers::OwnedBuffer,
    // Last: all buffers and their allocations are destroyed before the device owner.
    _device: Lease,
}

/// One serialized owner for all bindings/declarations and writes of the 16B pair.
/// Same graphics queue only: cross-queue users need the native owner's semaphore service and
/// cannot enter this aggregate path. Parent routes EVERY pair bind/direct declaration here.
pub(crate) struct ExposureOwner {
    pub bank: Arc<ExposureBank>,
    device: vk::Device,
    histories: [BufferHistory; 2],
    initialization_frame: FrameGeneration,
    initialization_accepted: bool,
}
impl Drop for ExposureOwner {
    fn drop(&mut self) {
        self.bank
            .published
            .store(false, std::sync::atomic::Ordering::Release);
    }
}
impl ExposureOwner {
    /// Original buffers are count1, stride16, initial zero; structured override is four ones.
    /// Fresh DEVICE_LOCAL allocation even when the engine reuses a root address. Initial fills
    /// are real transfer commands, never host-visible feedback memory or a pretend upload.
    ///
    /// # Safety
    /// memory is the actual physical device's memory properties, device/owner match and the
    /// native callback serializes this owner with all queue users. Engine identities are the
    /// actual creator's CPU roots, not host allocation addresses.
    pub unsafe fn create(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        device_owner: Lease,
        key: PublicationKey,
        engine_roots: [usize; 3],
        luminance_owner: Lease,
        rec: &mut Recording<'_>,
    ) -> Result<Self> {
        let frame = rec
            .key
            .context("MissingPublication: exposure initialization recording")?;
        ensure!(
            !rec.dynamic_rendering && rec.command != vk::CommandBuffer::null(),
            "exposure initialization requires an open non-rendering command segment"
        );
        ensure!(
            device.handle() == rec.device.handle(),
            "GenerationChanged: exposure initialization device"
        );
        ensure!(
            engine_roots.iter().all(|r| *r != 0),
            "MissingPublication: exposure creator root identities"
        );
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::UNIFORM_BUFFER
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST;
        let allocate = || -> Result<sv_vkcore::vk_buffers::OwnedBuffer> {
            // SAFETY: fresh private buffer, not yet published or submitted.
            unsafe {
                sv_vkcore::vk_buffers::OwnedBuffer::allocate(
                    device,
                    memory,
                    16,
                    usage,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }
        };
        let mut ones = [0; 16];
        for chunk in ones.chunks_exact_mut(4) {
            chunk.copy_from_slice(&1.0f32.to_le_bytes());
        }
        let storage = Arc::new(OwnedExposureBuffers {
            pair: [allocate()?, allocate()?],
            one: allocate()?,
            _device: device_owner,
        });
        let reference = |root, buffer: vk::Buffer| BufferRef {
            engine_root_identity: root,
            publication: key,
            // SAFETY: these are exact parameters of the fresh OwnedBuffer above; storage pins it.
            facts: unsafe {
                BufferFacts {
                    buffer,
                    size: 16,
                    usage,
                    allocation_generation: key.generation,
                }
                .attest()
            },
            offset: 0,
            length: 16,
            stride: 16,
            lease: storage.clone(),
        };
        let bank = Arc::new(ExposureBank {
            key,
            pair: [
                reference(engine_roots[0], storage.pair[0].handle()),
                reference(engine_roots[1], storage.pair[1].handle()),
            ],
            override_one: reference(engine_roots[2], storage.one.handle()),
            luminance_owner,
            published: AtomicBool::new(true),
        });
        bank.validate()?;
        // Retain BEFORE encoding. The existing command owner pins all storage through accepted
        // prefixes and real fence completion. No GPU/driver calls were executed on this worker.
        (rec.retain)(storage.clone())?;
        // SAFETY: exclusive live recorder outside rendering, aligned16B TRANSFER_DST ranges.
        unsafe {
            for b in &storage.pair {
                device.cmd_fill_buffer(rec.command, b.handle(), 0, 16, 0);
            }
            device.cmd_update_buffer(rec.command, storage.one.handle(), 0, &ones);
        }
        let histories = std::array::from_fn(|i| BufferHistory {
            buffer: bank.pair[i].facts.fact().buffer,
            allocation_generation: key.generation,
            offset: 0,
            size: 16,
            writers: Some(PriorAccess {
                stage: vk::PipelineStageFlags2::CLEAR,
                access: vk::AccessFlags2::TRANSFER_WRITE,
            }),
            readers: PriorAccess::NONE,
        });
        Ok(Self {
            bank,
            device: device.handle(),
            histories,
            initialization_frame: frame,
            initialization_accepted: false,
        })
    }

    /// Pending suffices on the SAME ordered queue. Aborted/unknown is never completion.
    /// Keep initialization in a finally submitted generation; do not infer accepted-prefix
    /// initialization from FrameGeneration alone after a suffix abort.
    pub fn recognize_initialization_submission(
        &mut self,
        commands: &mut FrameCommands,
    ) -> Result<()> {
        ensure!(
            matches!(
                commands.generation_status(self.initialization_frame)?,
                GenerationStatus::Pending | GenerationStatus::Retired
            ),
            "UninitializedRead: exposure fill has no accepted final-generation dependency"
        );
        self.initialization_accepted = true;
        Ok(())
    }
    fn require_recording(&self, frame: FrameGeneration) -> Result<()> {
        self.bank.require_published()?;
        ensure!(
            frame == self.initialization_frame || self.initialization_accepted,
            "UninitializedRead: exposure initialization not accepted for this recording"
        );
        Ok(())
    }

    /// An actual common-SRT bind, direct bypass or 0023F890 read declaration pins the FULL pair
    /// slot range conservatively. This is separate from stage-specific data-load liveness.
    pub fn bound_read(
        &mut self,
        rec: &mut Recording<'_>,
        index: u8,
        stage: vk::PipelineStageFlags2,
    ) -> Result<()> {
        ensure!(
            rec.device.handle() == self.device,
            "GenerationChanged: exposure bind device"
        );
        self.require_recording(
            rec.key
                .context("MissingPublication: exposure bind recording owner")?,
        )?;
        ensure!(
            !rec.dynamic_rendering,
            "exposure read dependency must precede dynamic rendering"
        );
        let slot = usize::from(index);
        let buffer = self
            .bank
            .pair
            .get(slot)
            .context("MissingPublication: exposure bind index")?;
        ensure!(
            rec.key.is_some(),
            "MissingPublication: exposure bind recording owner"
        );
        ensure!(
            !stage.is_empty(),
            "MissingPublication: exposure bind shader stage"
        );
        // Retain first. On failure no command/reader publication is made.
        (rec.retain)(buffer.lease.clone())?;
        if let Some(writer) = self.histories[slot].writers {
            let barriers = [vk::MemoryBarrier2::default()
                .src_stage_mask(writer.stage)
                .src_access_mask(writer.access)
                .dst_stage_mask(stage)
                .dst_access_mask(
                    vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::UNIFORM_READ,
                )];
            // SAFETY: outside rendering, exclusive recorder on the owner's serialized queue.
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().memory_barriers(&barriers),
                );
            }
        }
        self.histories[slot].readers.stage |= stage;
        self.histories[slot].readers.access |=
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::UNIFORM_READ;
        Ok(())
    }

    /// Snapshot for the actual selected dispatch. No historical last-reader guess: the aggregate
    /// includes host initialization, ALL earlier writers and conservative/actual readers.
    pub fn snapshot(
        &self,
        frame: FrameGeneration,
        index: u8,
        batch: u64,
        access: ComputeAccess,
    ) -> Result<ResourceSnapshot> {
        self.require_recording(frame)?;
        let slot = usize::from(index);
        let b = self
            .bank
            .pair
            .get(slot)
            .context("MissingPublication: exposure dispatch index")?;
        let facts = b.facts;
        Ok(ResourceSnapshot {
            binding: b.binding(),
            batch,
            access,
            owner: ResourceOwner::Buffer {
                facts,
                // SAFETY: exclusive owner serializes all same-queue uses; histories never reset
                // at frame/submission boundaries and bound_read accounts conservative readers.
                ordering: Some(BufferOrdering::Aggregate(unsafe {
                    self.histories[slot].attest()
                })),
            },
        })
    }

    /// Accumulate an ENCODED dispatch's scopes immediately for subsequent ordered commands.
    /// Keeping extra scopes after a discarded suffix is conservative (never used as initialization
    /// or completion). They must not be reset just because an accepted prefix retained the frame key.
    pub fn encoded_access(&mut self, index: u8, state: AccessState) -> Result<()> {
        let h = self
            .histories
            .get_mut(usize::from(index))
            .context("MissingPublication: exposure access index")?;
        if state.is_write() {
            let w = h.writers.get_or_insert(PriorAccess::NONE);
            w.stage |= state.stage;
            w.access |= state.access;
            // Do not discard earlier reads. Unioning them remains safe after suffix abort too.
        } else {
            h.readers.stage |= state.stage;
            h.readers.access |= state.access;
        }
        Ok(())
    }
    pub fn require_current(&self, key: PublicationKey) -> Result<()> {
        self.bank.require_published()?;
        ensure!(self.bank.key == key, "GenerationChanged: exposure owner");
        Ok(())
    }
}
