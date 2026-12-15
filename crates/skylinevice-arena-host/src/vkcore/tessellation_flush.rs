//! 00313427..00313792 dispatches meshlet_tessellation CS674 after bin 15.
use super::*;
use crate::startup_meshlet_resources::{StartupMeshletBuffer, tessellation_buffers};
use crate::startup_reader_draws::{BufferSlice, SlotTarget, Table, TexelBinding};
use std::sync::Weak;
use sv_shader::{Comp, DescKind};

type Bank = [Arc<StartupMeshletBuffer>; 4];
const RECORD_BYTES: u64 = 32;
const MAX_BINS: u32 = 4096;

fn checked_bins(first: u32, count: u32, bytes: u64) -> Result<std::ops::Range<u32>> {
    let end = first.checked_add(count).context("CS674 bin range overflow")?;
    // The projected XYZ starts at +16. Require the complete final record.
    ensure!(count > 0 && end <= MAX_BINS && u64::from(end) * RECORD_BYTES <= bytes,
        "CS674 bins {first}+{count} exceed indirect bank ({bytes} bytes) or empty");
    Ok(first..end)
}

// One live startup bank. Weak identities prevent handle reuse from implicitly
// promoting a replacement allocation or extending any allocation's lifetime.
struct Receipt<T> {
    image: usize,
    frame: FrameGeneration,
    command: vk::CommandBuffer,
    bank: [Weak<T>; 4],
    bins: [u64; MAX_BINS as usize / 64],
}

impl<T> Receipt<T> {
    fn new(image: usize, frame: FrameGeneration, command: vk::CommandBuffer, bank: &[Arc<T>; 4]) -> Self {
        Self { image, frame, command, bank: bank.each_ref().map(Arc::downgrade), bins: [0; MAX_BINS as usize / 64] }
    }

    fn matches(&self, image: usize, frame: FrameGeneration, command: vk::CommandBuffer, bank: &[Arc<T>; 4]) -> bool {
        self.image == image && self.frame == frame && self.command == command
            && self.bank.iter().zip(bank).all(|(original, current)| original.as_ptr() == Arc::as_ptr(current))
    }

    fn write(&mut self, bins: std::ops::Range<u32>, work: impl FnOnce() -> Result<()>) -> Result<()> {
        work()?;
        for i in bins {
            self.bins[(i / 64) as usize] |= 1u64 << (i % 64);
        }
        Ok(())
    }

    fn covers(&self, mut bins: std::ops::Range<u32>) -> bool {
        bins.all(|i| self.bins[(i / 64) as usize] & (1u64 << (i % 64)) != 0)
    }
}

static RECEIPT: Mutex<Option<Receipt<StartupMeshletBuffer>>> = Mutex::new(None);

pub(crate) fn reset_tessellation_indirect(
    image: usize, frame: FrameGeneration, command: vk::CommandBuffer, bank: &Bank,
) -> Result<()> {
    ensure!(command != vk::CommandBuffer::null(), "missing CS673 command");
    let mut slot = RECEIPT.lock().map_err(|_| anyhow::anyhow!("CS674 receipt lock poisoned"))?;
    *slot = Some(Receipt::new(image, frame, command, bank));
    Ok(())
}

pub(super) fn record_flush(
    image: usize, rec: &mut Recording<'_>, bank: &Bank, values: [u32; 4],
    work: &mut RecordWork<'_>,
) -> Result<()> {
    let frame = rec.key.context("missing CS674 recording generation")?;
    let bins = checked_bins(values[1], values[0] & 0xffff, bank[3].binding().range)?;
    let current = tessellation_buffers(image)?;
    ensure!(bank.iter().zip(&current).all(|(a, b)| Arc::ptr_eq(a, b)), "CS674 bank replaced after preparation");
    let mut slot = RECEIPT.lock().map_err(|_| anyhow::anyhow!("CS674 receipt lock poisoned"))?;
    let receipt = slot.as_mut().context("missing CS673 setup")?;
    ensure!(receipt.matches(image, frame, rec.command, bank), "CS674 setup bank or command changed");
    receipt.write(bins, || work(rec))
}

/// Recording evidence only. The caller retains the returned indirect bank and
/// consumes XYZ at binding.offset + bin * 32 + 16 on this same primary.
pub(crate) fn tessellation_indirect(
    image: usize, frame: FrameGeneration, command: vk::CommandBuffer, first: u32, count: u32,
) -> Result<Arc<StartupMeshletBuffer>> {
    let bank = tessellation_buffers(image)?;
    let bins = checked_bins(first, count, bank[3].binding().range)?;
    let slot = RECEIPT.lock().map_err(|_| anyhow::anyhow!("CS674 receipt lock poisoned"))?;
    let receipt = slot.as_ref().context("missing CS673 setup")?;
    ensure!(receipt.matches(image, frame, command, &bank), "CS674 indirect bank or command changed");
    ensure!(receipt.covers(bins), "CS674 indirect range {first}+{count} has unrecorded bins");
    Ok(Arc::clone(&bank[3]))
}

// Full groups arrive before 0031384E increments the cursor. The
// 000AF8B3 list tail receives the next free index after all increments.
pub(super) fn scalars(first: u32, count: u32) -> Result<[u32; 4]> {
    ensure!(first & 15 == 0 && (1..=16).contains(&count), "invalid CS674 range {first}+{count}");
    Ok([0x0010_0000 | count, first, 0x0001_134f, 32])
}

pub(super) fn prepare(image: usize, plan: &BindPlan, first: u32, count: u32) -> Result<(ComputeBinds, [u32; 4], Bank)> {
    let values = scalars(first, count)?;
    ensure!(plan.bindings.len() == 3, "CS674 requires three output descriptors");
    let buffers = tessellation_buffers(image)?;
    checked_bins(first, count, buffers[3].binding().range)?;
    let mut binds = ComputeBinds::default();
    let mut seen = [false; 3];
    for &(key, target) in &plan.slots {
        let SlotTarget::Descriptor { set: 0, binding, ty, .. } = target else {
            ensure!(target == SlotTarget::Unused, "unexpected CS674 target {target:?}");
            continue;
        };
        ensure!(key.table == Table::C && key.stage == 1, "unexpected CS674 output {key:?}");
        let (index, hash, bank) = match key.dword {
            0 => (0, 0xdd0b_fca7, 0),
            2 => (1, 0x75d5_81c9, 1),
            4 => (2, 0xe34f_247d, 3),
            _ => bail!("unexpected CS674 USER[0] field {key:?}"),
        };
        let id = engine_semantic_id(image, 1, hash);
        ensure!(id != 0 && id >> 2 == key.slot && !seen[index],
            "CS674 missing or duplicate semantic {hash:08X} at {key:?}");
        let planned = plan.bindings.iter().find(|b| b.binding == binding)
            .with_context(|| format!("CS674 binding {binding} missing"))?;
        ensure!(planned.slot == Some(key) && planned.ty == ty
            && planned.stages == vk::ShaderStageFlags::COMPUTE
            && matches!(planned.source, Source::Block { dword: 0, field, .. } if field == key.dword),
            "CS674 binding {binding} does not match USER[0] slot {key:?}");
        let lease = Arc::clone(&buffers[bank]);
        let resource = if bank == 3 {
            ensure!(ty == vk::DescriptorType::STORAGE_BUFFER && planned.kind == DescKind::StorageBuffer,
                "CS674 indirect output needs a storage buffer");
            let info = lease.binding();
            DescriptorResource::Buffer(BufferSlice {
                buffer: info.buffer, offset: info.offset, range: info.range, lease,
            })
        } else {
            ensure!(ty == vk::DescriptorType::STORAGE_TEXEL_BUFFER
                && planned.kind == (DescKind::TexelBuffer { storage: true, comp: Comp::Uint }),
                "CS674 output {hash:08X} needs a UINT storage texel buffer");
            binds.strides.push((binding, lease.uint_stride()?));
            DescriptorResource::Texel(TexelBinding {
                view: lease.uint_view().context("missing CS674 UINT view")?,
                format: vk::Format::R32_UINT, lease,
            })
        };
        binds.writes.push(DescriptorWrite { set: 0, binding, ty, resource, sampler: vk::Sampler::null() });
        seen[index] = true;
    }
    ensure!(seen == [true; 3], "incomplete CS674 output set {seen:?}");
    Ok((binds, values, buffers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn receipt_tracks_only_successful_bins_until_next_setup() -> Result<()> {
        let bank = std::array::from_fn(|i| Arc::new(i));
        let frame = FrameGeneration::synthetic(1, 3);
        let command = vk::CommandBuffer::from_raw(1);
        let mut receipt = Receipt::new(1, frame, command, &bank);
        receipt.write(48..64, || Ok(()))?;
        assert!(receipt.write(64..67, || bail!("recording failed")).is_err());
        assert!(receipt.covers(48..64));
        assert!(!receipt.covers(63..65));
        receipt.write(64..67, || Ok(()))?;
        assert!(receipt.covers(63..67));
        assert!(!receipt.covers(63..68));
        receipt = Receipt::new(1, frame, command, &bank);
        assert!(!receipt.covers(48..49));
        Ok(())
    }

    #[test]
    fn receipt_requires_the_same_bank_and_recording() {
        let mut bank = std::array::from_fn(|i| Arc::new(i));
        let frame = FrameGeneration::synthetic(1, 3);
        let command = vk::CommandBuffer::from_raw(1);
        let receipt = Receipt::new(1, frame, command, &bank);
        assert!(receipt.matches(1, frame, command, &bank));
        assert!(!receipt.matches(2, frame, command, &bank));
        assert!(!receipt.matches(1, frame, vk::CommandBuffer::from_raw(2), &bank));
        assert!(!receipt.matches(1, FrameGeneration::synthetic(2, 3), command, &bank));
        assert!(!receipt.matches(1, FrameGeneration::synthetic(1, 4), command, &bank));
        bank[3] = Arc::new(3);
        assert!(!receipt.matches(1, frame, command, &bank));
        assert!(receipt.bank[3].upgrade().is_none());
    }

    #[test]
    fn indirect_range_requires_whole_records() -> Result<()> {
        let bytes = 4096 * 32;
        assert_eq!(checked_bins(4095, 1, bytes)?, 4095..4096);
        assert!(checked_bins(4095, 1, bytes - 1).is_err());
        assert!(checked_bins(4095, 2, bytes + 32).is_err());
        assert!(checked_bins(0, 0, bytes).is_err());
        assert!(checked_bins(u32::MAX, 1, bytes).is_err());
        Ok(())
    }

    #[test]
    fn flush_scalar_block_starts_at_the_first_bin_of_each_group() -> Result<()> {
        assert_eq!(scalars(0, 16)?, [0x100010, 0, 0x1134f, 32]);
        assert_eq!(scalars(16, 16)?, [0x100010, 16, 0x1134f, 32]);
        assert_eq!(scalars(0x12f0, 16)?, [0x100010, 0x12f0, 0x1134f, 32]);
        Ok(())
    }

    #[test]
    fn tail_uses_only_remaining_bins() {
        for count in 1..16 {
            assert_eq!(scalars(32, count).unwrap(), [0x100000 | count, 32, 0x1134f, 32]);
        }
        assert!(scalars(0, 0).is_err());
        assert!(scalars(16, 17).is_err());
        assert!(scalars(15, 1).is_err());
    }
}
