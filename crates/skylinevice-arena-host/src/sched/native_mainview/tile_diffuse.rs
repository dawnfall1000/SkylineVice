//! MV-08 CS2705. At 036A6EB8 and 036A6E36 the engine binds two indirect
//! diffuse views. CS2706 later reuses the argument semantic for BF6DFB0.
use crate::startup_row180_ph_g3::{G3View, view};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{fmt, sync::Arc};

const ARGUMENTS: usize = 0x0B3F_0400;
const LIST: usize = 0x0B3F_0410;

pub(super) struct Diffuse {
    /// USER2 + 0x40, atomic add at shader offset 0x19DC.
    pub(super) arguments: G3View,
    /// USER2 + 0x50, indexed store at 0x1A20.
    pub(super) list: G3View,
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
}
