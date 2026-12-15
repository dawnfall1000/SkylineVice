//! MV-08 CS2705. At 036A6EB8 and 036A6E36 the engine binds two indirect
//! diffuse views. CS2706 later reuses the argument semantic for BF6DFB0.
use crate::startup_row180_ph_g3::{G3View, view};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{
    collections::VecDeque,
    fmt,
    sync::{Arc, Mutex},
};
use sv_frame::FrameGeneration;

const ARGUMENTS: usize = 0x0B3F_0400;
const LIST: usize = 0x0B3F_0410;

pub(super) struct Diffuse {
    /// USER2 + 0x40, atomic add at shader offset 0x19DC.
    pub(super) arguments: G3View,
    /// USER2 + 0x50, indexed store at 0x1A20.
    pub(super) list: G3View,
}

// Keep only recording evidence. The command recorder retains the actual
// allocation, and its fence independently establishes GPU completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reset {
    image: usize,
    frame: FrameGeneration,
    buffer: vk::Buffer,
    offset: u64,
    range: u64,
    root_generation: u64,
    alias_generation: u64,
}

impl Reset {
    fn for_view(image: usize, frame: FrameGeneration, view: &G3View) -> Self {
        let b = view.descriptor();
        Self {
            image,
            frame,
            buffer: b.buffer,
            offset: b.offset,
            range: b.range,
            root_generation: view.buffer.generation,
            alias_generation: view.generation,
        }
    }
}

struct Resets(VecDeque<Reset>);

impl Resets {
    // At most one pending consumer per title image and command slot.
    // Bound abandoned entries even if the title reloads at a new base.
    const LIMIT: usize = 16;

    fn begin(&mut self, image: usize, frame: FrameGeneration) {
        self.0
            .retain(|r| r.image != image || r.frame.slot() != frame.slot());
    }

    fn publish(&mut self, reset: Reset) {
        self.begin(reset.image, reset.frame);
        if self.0.len() == Self::LIMIT {
            self.0.pop_front();
        }
        self.0.push_back(reset);
    }

    fn consume(&mut self, expected: Reset) -> Result<()> {
        let recorded = self
            .0
            .iter()
            .position(|r| r.image == expected.image && r.frame == expected.frame)
            .and_then(|i| self.0.remove(i))
            .with_context(|| {
                format!("CS2705 requires an unconsumed CS518 reset for {expected:?}")
            })?;
        // A replaced binding invalidates this reset even if a later request
        // returns to the earlier view in the same frame.
        ensure!(
            recorded == expected,
            "CS2705 arguments changed after CS518: {recorded:?} -> {expected:?}"
        );
        Ok(())
    }
}

static RESETS: Mutex<Resets> = Mutex::new(Resets(VecDeque::new()));

fn resets() -> Result<std::sync::MutexGuard<'static, Resets>> {
    RESETS.lock().ok().context("CS518 reset ledger poisoned")
}

/// Consume once immediately before recording CS2705's atomic add at 0x19DC.
pub(super) fn require_reset(image: usize, frame: FrameGeneration, diffuse: &Diffuse) -> Result<()> {
    resets()?.consume(Reset::for_view(image, frame, &diffuse.arguments))
}

fn summary(v: &G3View) -> impl fmt::Debug {
    (v.descriptor(), v.buffer.generation, v.generation)
}

impl fmt::Debug for Diffuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Diffuse")
            .field("arguments", &summary(&self.arguments))
            .field("list", &summary(&self.list))
            .finish()
    }
}

fn full_range(
    binding: vk::DescriptorBufferInfo,
    words: u64,
    root_generation: u64,
    backing_generation: u64,
    alias_offset: u64,
    alias_range: u64,
) -> Result<()> {
    ensure!(
        root_generation == backing_generation,
        "root generation {root_generation} changed to {backing_generation}"
    );
    ensure!(
        binding.buffer != vk::Buffer::null()
            && binding.offset % 4 == 0
            && binding.offset.checked_add(binding.range).is_some()
            && binding.range == words * 4
            && alias_offset == 0
            && alias_range == binding.range,
        "expected full {words}-word buffer, got {binding:?}, alias {alias_offset}+{alias_range}"
    );
    Ok(())
}

fn pair(image: usize, cell: usize, words: u64) -> Result<G3View> {
    let root = view(image, cell)?.context("missing native root")?;
    let alias = view(image, cell + 8)?.context("missing native alias")?;
    let binding = root.buffer.binding();
    ensure!(
        !root.alias && root.offset == 0 && root.range == binding.range && root.stride == 4,
        "expected a whole u32 root, got offset {} range {} stride {} alias {}",
        root.offset,
        root.range,
        root.stride,
        root.alias
    );
    ensure!(
        alias.alias && Arc::ptr_eq(&root.buffer, &alias.buffer),
        "view does not share the root lease"
    );
    // rawview::acquire validates the backing generation. The alias's own
    // generation counts view publications independently of the allocation.
    full_range(
        binding,
        words,
        root.generation,
        alias.buffer.generation,
        alias.offset,
        alias.range,
    )?;
    Ok(alias)
}

fn disjoint(a: vk::DescriptorBufferInfo, b: vk::DescriptorBufferInfo) -> bool {
    a.buffer != b.buffer
        || a.offset
            .checked_add(a.range)
            .is_some_and(|end| end <= b.offset)
        || b.offset
            .checked_add(b.range)
            .is_some_and(|end| end <= a.offset)
}

pub(super) fn acquire(image: usize) -> Result<Diffuse> {
    // Probe both publications even when the first is absent.
    let arguments = pair(image, ARGUMENTS, 16);
    let list = pair(image, LIST, 28_800);
    let (arguments, list) = match (arguments, list) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => bail!(
            "CS2705 indirect diffuse [{ARGUMENTS:08X}/+8] {:?}, [{LIST:08X}/+8] {:?}",
            a.as_ref().map(summary),
            b.as_ref().map(summary)
        ),
    };
    let diffuse = Diffuse { arguments, list };
    ensure!(
        disjoint(diffuse.arguments.descriptor(), diffuse.list.descriptor()),
        "CS2705 overlapping writes {diffuse:?}"
    );
    Ok(diffuse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn binding(offset: u64, range: u64) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(vk::Buffer::from_raw(1))
            .offset(offset)
            .range(range)
    }

    #[test]
    fn requires_exact_diffuse_ranges_and_matching_backing_generation() {
        for words in [16, 28_800] {
            let bytes = words * 4;
            let b = binding(256, bytes);
            assert!(full_range(b, words, 3, 3, 0, bytes).is_ok());
            assert!(full_range(b, words, 3, 4, 0, bytes).is_err());
            assert!(full_range(b, words, 3, 3, 4, bytes).is_err());
            assert!(full_range(b, words, 3, 3, 0, bytes - 4).is_err());
            assert!(full_range(b.offset(u64::MAX - 3), words, 3, 3, 0, bytes).is_err());
            assert!(full_range(b.buffer(vk::Buffer::null()), words, 3, 3, 0, bytes).is_err());
        }
        assert!(full_range(binding(0, 1920), 16, 3, 3, 0, 1920).is_err());
    }

    #[test]
    fn permits_adjacent_allocations_but_rejects_shared_words() {
        let a = binding(256, 64);
        let b = binding(320, 115_200);
        assert!(disjoint(a, b) && disjoint(b, a));
        assert!(!disjoint(a, b.offset(316)));
        assert!(!disjoint(b.offset(316), a));
        assert!(disjoint(a, b.offset(256).buffer(vk::Buffer::from_raw(2))));
    }

    fn reset() -> Reset {
        Reset {
            image: 1,
            frame: FrameGeneration::synthetic(2, 3),
            buffer: vk::Buffer::from_raw(4),
            offset: 256,
            range: 64,
            root_generation: 5,
            alias_generation: 6,
        }
    }

    #[test]
    fn reset_is_local_to_image_and_full_frame_and_consumed_once() -> Result<()> {
        let mut receipts = Resets(VecDeque::new());
        let r = reset();
        receipts.publish(r);
        assert!(receipts.consume(Reset { image: 2, ..r }).is_err());
        assert!(
            receipts
                .consume(Reset {
                    frame: FrameGeneration::synthetic(7, 3),
                    ..r
                })
                .is_err()
        );
        assert!(
            receipts
                .consume(Reset {
                    frame: FrameGeneration::synthetic(2, 4),
                    ..r
                })
                .is_err()
        );
        receipts.consume(r)?;
        assert!(receipts.consume(r).is_err());
        Ok(())
    }

    #[test]
    fn changed_arguments_invalidate_the_recorded_reset() {
        let mut receipts = Resets(VecDeque::new());
        let r = reset();
        for changed in [
            Reset {
                buffer: vk::Buffer::from_raw(8),
                ..r
            },
            Reset { offset: 512, ..r },
            Reset { range: 32, ..r },
            Reset {
                root_generation: 6,
                ..r
            },
            Reset {
                alias_generation: 7,
                ..r
            },
        ] {
            receipts.publish(r);
            assert!(receipts.consume(changed).is_err());
            assert!(receipts.consume(r).is_err());
        }
    }

    #[test]
    fn abandoned_and_reused_slots_cannot_accumulate() -> Result<()> {
        let mut receipts = Resets(VecDeque::new());
        let r = reset();
        receipts.publish(r);
        receipts.begin(r.image, FrameGeneration::synthetic(2, 4));
        assert!(receipts.consume(r).is_err());
        for image in 1..=Resets::LIMIT + 1 {
            receipts.publish(Reset { image, ..r });
        }
        assert_eq!(receipts.0.len(), Resets::LIMIT);
        assert!(receipts.consume(r).is_err());
        receipts.consume(Reset {
            image: Resets::LIMIT + 1,
            ..r
        })?;
        Ok(())
    }
}

// 06304072/7F. Both profiling arms in MainView call the same producer.
fn enabled(m: &dyn crate::native_geometry::title_mem::TitleMemory) -> Result<bool> {
    Ok(m.u8_at(m.global(0x0b3e_fe0c))? == 1 && m.u8_at(m.global(0x0b3e_fec0))? == 1)
}

/// Only the final compute operation of 06304050. The constant construction
/// earlier in the function is still required by subsequent lighting passes.
pub(super) fn record_reset(image: usize, frame: sv_frame::FrameGeneration) -> Result<()> {
    use crate::{
        native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
        startup_effect_readiness::PassStages,
    };
    // A gated or failed recording cannot leave an earlier attempt eligible.
    resets()?.begin(image, frame);
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "wrong diffuse title image");
    if !enabled(&m)? {
        super::job::log_once("diffuse-reset-gated", || {
            format!("CS518 inactive {frame:?}")
        });
        return Ok(());
    }
    let name = if m.u8_at(m.global(sv_core::sym!("RetailFxdbExtendedStageGate") as u32))? == 0 {
        "indirect_diffuse_lighting"
    } else {
        "indirect_diffuse_lighting_bvh8"
    };
    let selector = usize::from(m.u8_at(m.global(0x0b3f_0438))?);
    let db = crate::startup_post_services::effect_readiness(name)?;
    let effect = db.effect(name).context("missing diffuse setup effect")?;
    let pass = effect
        .pass(selector, 52)
        .context("missing diffuse argument setup")?;
    ensure!(
        matches!(pass.stages,PassStages::Compute(id) if (id.family,id.ordinal)==(5,518)),
        "unsupported diffuse setup {name} selector {selector}"
    );
    let alias = pair(image, ARGUMENTS, 16)?;
    let b = alias.descriptor();
    let (flags, origin) = sv_vkcore::vk_buffers::created_usage(b.buffer)
        .context("unknown diffuse argument allocation")?;
    ensure!(
        flags.contains(
            vk::BufferUsageFlags::TRANSFER_DST
                | vk::BufferUsageFlags::STORAGE_BUFFER
                | vk::BufferUsageFlags::INDIRECT_BUFFER
        ),
        "diffuse arguments {flags:?} at {origin}"
    );
    super::services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(frame), "diffuse reset frame changed");
        (rec.retain)(alias.buffer.clone())?;
        // SAFETY: the validated view retains the whole 16-word grid root.
        unsafe { update(rec.device, rec.command, b) };
        Ok(())
    })?;
    resets()?.publish(Reset::for_view(image, frame, &alias));
    super::job::log_once("diffuse-reset", || {
        format!("MV-02 CS518 recorded {frame:?} selector={selector} args={b:?}")
    });
    Ok(())
}

// The two active lanes write dwordx3. Clearing all 64 bytes would clobber
// the unused tail of each record. No memory read or readback on the CPU.
pub(super) unsafe fn update(
    device: &ash::Device,
    command: vk::CommandBuffer,
    b: vk::DescriptorBufferInfo,
) {
    const WORDS: [u8; 12] = [0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
    for start in [0, 32] {
        let range = b.offset(b.offset + start).range(12);
        unsafe { super::tile_reset::update(device, command, range, &WORDS) }
    }
}

#[cfg(test)]
#[test]
fn reset_requires_both_original_flags() -> Result<()> {
    use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};
    let mut m = FakeMemory::default();
    for a in 0..=2 {
        for b in 0..=2 {
            m.write(m.g(0x0b3e_fe0c), &[a])?;
            m.write(m.g(0x0b3e_fec0), &[b])?;
            assert_eq!(enabled(&m)?, a == 1 && b == 1);
        }
    }
    Ok(())
}
