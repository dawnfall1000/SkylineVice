//! Device-local state banks created by retail particle startup at ELF 0x025D47A0.
//!
//! Root calls 0x025D47EF and 0x025D4868 pass count 0xC800, stride 0x60,
//! kind 1, null source and flags 0x88. The full-view calls at 0x025D4824
//! and 0x025D488C use start 0, count -1 and inherited stride. The constructor
//! clears neighboring CPU bookkeeping at 0x0E77CC60/0x0E77CCA0. There are no
//! source bytes for these buffers and no constructor clearing of their backing.
//! The separate reflection-produced upload belongs to the preceding call.
//!
//! Consumers index 0x0E774AF8/0x0E774B00 by the state selector at 0x0E77CDB8.
//! ELF 0x0021F0B4 and 0x0021F11D enumerate both view/backing ranges.
//! ELF 0x08D2DF2A and 0x08D2E61F select the opposite bank for context +0x98
//! binding. ELF 0x08D336FF binds the current bank. ELF 0x08D2E20F and
//! 0x08D333AB also refer to the backing roots for resource tracking. These
//! are static use sites. Command scheduling and content initialization follow
//! the native particle passes that use them.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

#[path = "startup_particle_state/bridge.rs"]
mod bridge;
pub(crate) use bridge::{startup_particle_state_root, startup_particle_state_view};

pub(crate) const PARTICLE_STATE_COUNT: u32 = 0xc800;
pub(crate) const PARTICLE_STATE_STRIDE: u32 = 0x60;
const BYTES: vk::DeviceSize = PARTICLE_STATE_COUNT as u64 * PARTICLE_STATE_STRIDE as u64;

pub(crate) struct ParticleStateRoot {
    buffer: OwnedBuffer,
    storage_range_limit: u32,
}

impl ParticleStateRoot {
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.buffer.handle()
    }
}

pub(crate) struct ParticleStateView {
    root: Arc<ParticleStateRoot>,
}

impl ParticleStateView {
    /// The consumer uses a structured storage buffer with the shader's 0x60
    /// record stride. Keep this owner in the recording until GPU last use.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.buffer())
            .offset(0)
            .range(BYTES)
    }
}

#[derive(Default)]
struct Bank {
    root: Option<Arc<ParticleStateRoot>>,
    view: Option<Arc<ParticleStateView>>,
}

#[derive(Default)]
pub(crate) struct ParticleStateBanks {
    banks: [Bank; 2],
}

impl ParticleStateBanks {
    /// Called separately for the two retail allocation sites. Allocation
    /// failure leaves the other bank and all published views alone.
    pub(crate) fn allocate_root(&mut self, bank: usize) -> Result<()> {
        let bank = self
            .banks
            .get_mut(bank)
            .context("invalid particle state bank")?;
        ensure!(
            bank.root.is_none(),
            "particle state root is already allocated"
        );

        let root = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            let buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BYTES,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }
            .context("allocate device-local particle state backing")?;
            Ok(ParticleStateRoot {
                buffer,
                storage_range_limit: limits.max_storage_buffer_range,
            })
        })?;
        bank.root = Some(Arc::new(root));
        Ok(())
    }

    /// The per-bank full-view failure is distinct from backing allocation.
    /// The root remains owned if the view cannot be published.
    pub(crate) fn create_full_view(&mut self, bank: usize) -> Result<()> {
        let bank = self
            .banks
            .get_mut(bank)
            .context("invalid particle state bank")?;
        ensure!(
            bank.view.is_none(),
            "particle state view is already published"
        );
        let root = bank.root.as_ref().context("missing particle state root")?;
        ensure!(
            BYTES <= u64::from(root.storage_range_limit),
            "full particle state view exceeds Vulkan storage buffer range"
        );
        bank.view = Some(Arc::new(ParticleStateView { root: root.clone() }));
        Ok(())
    }

    pub(crate) fn view(&self, bank: usize) -> Result<Arc<ParticleStateView>> {
        self.banks
            .get(bank)
            .and_then(|bank| bank.view.as_ref())
            .cloned()
            .context("missing particle state view")
    }

    /// Corresponds to 0x081E46F1 (bank 0) and 0x081E47FD (bank 1). Remove
    /// publication before releasing the root. Views already captured by GPU
    /// recordings continue to own their original backing through retirement.
    /// Keep the renderer device live until those recording owners drop.
    pub(crate) fn retire(&mut self, bank: usize) -> Result<()> {
        let bank = self
            .banks
            .get_mut(bank)
            .context("invalid particle state bank")?;
        drop(bank.view.take());
        drop(bank.root.take());
        Ok(())
    }
}
