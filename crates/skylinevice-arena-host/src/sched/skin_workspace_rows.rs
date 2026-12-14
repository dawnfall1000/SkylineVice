//! CPU inputs for PS 1-1418. F249+1Ch supplies a byte offset in A49.
//! A snapshot proves the copy was recorded. The draw still needs the
//! matching Vulkan root, its lease, and transfer-to-shader ordering.
use anyhow::{Context, Result};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
use sv_prim::startup_prim_rawview::RootBacking;

pub(super) const ROW_BYTES: usize = 0xf00;
type Row = Arc<[u8; ROW_BYTES]>;

struct Workspace {
    image: usize,
    buffer: vk::Buffer,
    base: u64,
    size: u64,
    generation: u64,
    lease: Weak<dyn Send + Sync>,
    rows: BTreeMap<u64, Row>,
}

impl Workspace {
    fn matches(&self, image: usize, root: &RootBacking) -> bool {
        self.image == image
            && self.buffer == root.buffer
            && self.base == root.base
            && self.size == root.size
            && self.generation == root.generation
            && self.lease.ptr_eq(&Arc::downgrade(&root.lease))
    }
}

#[derive(Default)]
struct Rows(Vec<Workspace>);

impl Rows {
    // The queue checked the end of each write against the root before
    // recording it. Discard changed owners and any partially overwritten
    // row, including a row starting before this write.
    fn record(&mut self, image: usize, root: &RootBacking, offset: u64, bytes: &[u8]) {
        let end = offset + bytes.len() as u64;
        self.0.retain_mut(|w| {
            if w.lease.strong_count() == 0 {
                return false;
            }
            if w.image != image || w.buffer != root.buffer {
                return true;
            }
            if w.base == root.base && !w.matches(image, root) {
                return false;
            }
            // Compare physical ranges so aliases with different root bases
            // invalidate each other without sharing logical row identities.
            let start = (root.base + offset).saturating_sub(w.base);
            let limit = (root.base + end).saturating_sub(w.base);
            if start < w.size && limit > start {
                let first = start.saturating_sub(ROW_BYTES as u64 - 1);
                while let Some((&at, _)) = w.rows.range(first..limit).next() {
                    w.rows.remove(&at);
                }
            }
            !w.rows.is_empty()
        });
        let Ok(payload) = <&[u8; ROW_BYTES]>::try_from(bytes) else {
            return;
        };
        let row = Arc::new(*payload);
        if let Some(w) = self.0.iter_mut().find(|w| w.matches(image, root)) {
            w.rows.insert(offset, row);
        } else {
            self.0.push(Workspace {
                image,
                buffer: root.buffer,
                base: root.base,
                size: root.size,
                generation: root.generation,
                lease: Arc::downgrade(&root.lease),
                rows: BTreeMap::from([(offset, row)]),
            });
        }
    }

    fn get(&self, image: usize, root: &RootBacking, offset: u64) -> Option<Row> {
        self.0
            .iter()
            .find(|w| w.matches(image, root))?
            .rows
            .get(&offset)
            .cloned()
    }
}

static ROWS: Mutex<Rows> = Mutex::new(Rows(Vec::new()));

pub(super) fn recorded(image: usize, root: &RootBacking, offset: u64, bytes: &[u8]) {
    if let Ok(mut rows) = ROWS.lock() {
        rows.record(image, root, offset, bytes);
    }
}

pub(crate) fn skin_row(image: usize, root: &RootBacking, offset: u64) -> Result<Row> {
    ROWS.lock()
        .ok()
        .context("skin workspace rows poisoned")?
        .get(image, root, offset)
        .with_context(|| {
            format!(
                "no recorded A49 row at {offset:#x} in {:?} base {:#x} size {:#x} generation {}",
                root.buffer, root.base, root.size, root.generation
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn root() -> RootBacking {
        RootBacking {
            buffer: vk::Buffer::from_raw(1),
            base: 0x4000,
            size: 0x8000,
            generation: 42,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn skin_row_uses_exact_logical_offset_and_keeps_captured_bytes() {
        let root = root();
        let mut rows = Rows::default();
        rows.record(1, &root, 4, &[1; ROW_BYTES]);
        rows.record(1, &root, 4 + ROW_BYTES as u64, &[2; ROW_BYTES]);
        let prev = rows.get(1, &root, 4).unwrap();
        rows.record(1, &root, 4, &[3; ROW_BYTES]);
        assert_eq!(prev[0], 1);
        assert_eq!(rows.get(1, &root, 4).unwrap()[0], 3);
        assert!(rows.get(1, &root, root.base + 4).is_none());
        assert!(rows.get(2, &root, 4).is_none());
        let alias = RootBacking {
            base: root.base + 4,
            ..root.clone()
        };
        rows.record(1, &alias, ROW_BYTES as u64 - 1, &[0]);
        assert!(rows.get(1, &root, 4).is_none());
        assert_eq!(rows.get(1, &root, 4 + ROW_BYTES as u64).unwrap()[0], 2);
    }

    #[test]
    fn skin_row_follows_lease_and_generation_without_pinning_owner() {
        let mut owner = root();
        let mut rows = Rows::default();
        rows.record(1, &owner, 0, &[1; ROW_BYTES]);
        assert!(rows.get(1, &root(), 0).is_none());
        owner.generation += 1;
        assert!(rows.get(1, &owner, 0).is_none());
        rows.record(1, &owner, 0, &[2; ROW_BYTES]);
        assert_eq!(rows.0.len(), 1);
        assert_eq!(Arc::strong_count(&owner.lease), 1);
        drop(owner);
        rows.record(2, &root(), 0, &[0; 8]);
        assert!(rows.0.is_empty());
    }
}
