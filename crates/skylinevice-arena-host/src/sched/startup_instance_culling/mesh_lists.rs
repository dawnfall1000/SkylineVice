//! Rebuild the mesh inputs of 028C6E80 from engine lists. Addresses are
//! CPU-only. Each detailed triple uses a one-based native resource ID.

use super::batch::{Prepared, Record};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct MeshLists {
    /// [kind, element offset, element count, scaled count] per input record.
    pub(crate) spans: Vec<u32>,
    pub(crate) counts: Vec<u32>,
    pub(crate) triples: Vec<u32>,
    pub(crate) resources: Vec<usize>,
    pub(crate) overflows: usize,
}

struct Element {
    count: u32,
    resource: usize,
    detail: Option<u32>,
}

#[derive(Default)]
struct Builder {
    output: MeshLists,
    ids: HashMap<usize, u32>,
    staged: Vec<Element>,
}

pub(crate) fn build(mem: &dyn TitleMemory, batch: &Prepared) -> Result<MeshLists> {
    let mut builder = Builder::default();
    builder.output.spans.try_reserve_exact(
        batch
            .records
            .len()
            .checked_mul(4)
            .context("mesh span size overflow")?,
    )?;
    for record in &batch.records {
        builder
            .append(mem, record, batch.capacity)
            .with_context(|| {
                format!(
                    "mesh lists owner={:#x} payload={:#x}",
                    record.owner, record.payload
                )
            })?;
    }
    Ok(builder.output)
}

impl Builder {
    fn append(&mut self, mem: &dyn TitleMemory, record: &Record, capacity: u32) -> Result<()> {
        let owner = record.owner;
        let scaled = mem.u32_at(record.engine_record + 0x20)?;
        let triples = mem.u64_at(owner + 0x88)? != 0;
        let (kind, first, len) = if triples {
            (
                2,
                self.output.triples.len() / 3,
                mem.u32_at(owner + 0x90)? / 12,
            )
        } else if mem.u64_at(owner + 0x68)? != 0 {
            (1, self.output.counts.len(), mem.u32_at(owner + 0x70)? >> 2)
        } else {
            self.output.spans.extend_from_slice(&[0, 0, 0, scaled]);
            return Ok(());
        };
        let first = u32::try_from(first)?;
        first
            .checked_add(len)
            .context("mesh list element offset overflow")?;
        self.staged.clear();
        self.staged.try_reserve(len as usize)?;
        // 028C6F37 stores the builder's table at owner+80.
        let flags = if triples {
            let table = mem.u64_at(owner + 0x80)? as usize;
            mem.u32_at(table)?
        } else {
            0
        };
        let mut previous = 0u32;
        let mut maximum = 0u32;
        let payload = record.payload;
        // The pair already supplies context+8. Visit each of the four lists
        // once, without the row map's phase repetitions or trailing padding.
        for offset in [0x50, 0x58, 0x60, 0x68] {
            let list = mem.u64_at(payload + offset)? as usize;
            if list == 0 {
                continue;
            }
            let groups = mem.u64_at(list)? as usize;
            let mut current = 0u32;
            for i in 0..usize::from(mem.u16_at(list + 8)?) {
                let group = mem.u64_at(groups + 8 * i)? as usize;
                if group == 0 {
                    continue;
                }
                let detailed = flags & 1 != 0
                    && mem.u16_at(group + 0x14)? == 0
                    && mem.u8_at(group + 0x35)? & 1 == 0;
                let elements = mem.u64_at(group + 8)? as usize;
                let n = usize::from(mem.u16_at(group + 0x36)?);
                ensure!(
                    n <= len as usize - self.staged.len(),
                    "mesh group exceeds {len} reserved elements"
                );
                for j in 0..n {
                    let element = mem.u64_at(elements + 8 * j)? as usize;
                    let mesh = mem.u64_at(element + 0x40)? as usize;
                    let count = if mesh == 0 {
                        0
                    } else {
                        mem.u32_at(mesh + 8)? & 0x7fff
                    };
                    let mut entry = Element {
                        count,
                        resource: 0,
                        detail: None,
                    };
                    if detailed && mesh != 0 {
                        // 028C7910..7963: recover the material class and engine
                        // resource before stock translates it to a heap index.
                        let indices = mem.u64_at(group + 0x20)? as usize;
                        let index = usize::from(mem.u16_at(indices + 2 * j)?);
                        let materials = mem.u64_at(payload + 0x10)? as usize;
                        let slots = mem.u64_at(materials + 0x10)? as usize;
                        let material = mem.u64_at(slots + 8 * index)? as usize;
                        let mut mode = 0x0300_0000 | ((flags & 2) << 25);
                        if mem.u8_at(material + 0x39)? & 0x7f == 3 {
                            mode &= 0x0600_0000;
                        }
                        let groups = count.div_ceil(64);
                        current = current.wrapping_add(groups.wrapping_mul(scaled));
                        entry.resource = mem.u64_at(mesh)? as usize;
                        entry.detail = Some(mode | groups);
                    }
                    self.staged.push(entry);
                }
            }
            // A present but empty list breaks the adjacency chain.
            maximum = maximum.max(previous.wrapping_add(current));
            previous = current;
        }
        ensure!(
            self.staged.len() == len as usize,
            "mesh lists supplied {} of {len} elements",
            self.staged.len()
        );

        // 028C7D48: decide for the whole item before assigning any IDs.
        if triples {
            let fallback = maximum > capacity;
            self.output.overflows += usize::from(fallback);
            self.output.triples.try_reserve(
                self.staged
                    .len()
                    .checked_mul(3)
                    .context("mesh triple size overflow")?,
            )?;
            let details = if fallback {
                0
            } else {
                self.staged.iter().filter(|e| e.resource != 0).count()
            };
            self.ids.try_reserve(details)?;
            self.output.resources.try_reserve(details)?;
            for e in &self.staged {
                let triple = if let Some(detail) = e.detail.filter(|_| !fallback) {
                    let id = if e.resource == 0 {
                        0
                    } else if let Some(&id) = self.ids.get(&e.resource) {
                        id
                    } else {
                        self.output.resources.push(e.resource);
                        let id = u32::try_from(self.output.resources.len())?;
                        self.ids.insert(e.resource, id);
                        id
                    };
                    [id, detail, e.count]
                } else {
                    [0, e.count, 0]
                };
                self.output.triples.extend_from_slice(&triple);
            }
        } else {
            self.output.counts.try_reserve(self.staged.len())?;
            self.output
                .counts
                .extend(self.staged.iter().map(|e| e.count));
        }
        self.output
            .spans
            .extend_from_slice(&[kind, first, len, scaled]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OWNER: usize = 0x10000;
    const PAYLOAD: usize = 0x20000;
    const TABLE: usize = 0x30000;
    const ENGINE: usize = 0x40000;

    fn fixture() -> Result<(FakeMemory, Record)> {
        let mut mem = FakeMemory::default();
        mem.put_u64(OWNER + 0x60, ENGINE as u64)?;
        mem.put_u32(ENGINE + 0x20, 3)?;
        mem.put_u64(OWNER + 0x80, TABLE as u64)?;
        mem.put_u32(TABLE, 3)?;
        mem.put_u64(OWNER + 0x88, 1)?;
        mem.put_u32(OWNER + 0x90, 24)?;
        mem.put_u64(PAYLOAD + 0x10, 0x50000)?;
        mem.put_u64(0x50010, 0x51000)?;
        mem.put_u64(0x51000, 0x52000)?;
        mem.put_u64(0x51008, 0x53000)?;
        mem.put_u8(0x53039, 0x83)?;
        for (i, count) in [(0usize, 65u32), (3, 1)] {
            let list = 0x60000 + 0x1000 * i;
            let group = list + 0x200;
            let mesh = list + 0x500;
            mem.put_u64(PAYLOAD + 0x50 + 8 * i, list as u64)?;
            mem.put_u64(list, (list + 0x100) as u64)?;
            mem.put_u32(list + 8, 1)?;
            mem.put_u64(list + 0x100, group as u64)?;
            mem.put_u64(group + 8, (list + 0x300) as u64)?;
            mem.put_u32(group + 0x36, 1)?;
            mem.put_u64(group + 0x20, (list + 0x600) as u64)?;
            mem.put_u32(list + 0x600, u32::from(i == 0))?;
            mem.put_u64(list + 0x300, (list + 0x400) as u64)?;
            mem.put_u64(list + 0x440, mesh as u64)?;
            mem.put_u64(mesh, 0x1_0000_0001)?;
            mem.put_u32(mesh + 8, count | 0x8000)?;
        }
        Ok((
            mem,
            Record {
                owner: OWNER,
                source: 0,
                payload: PAYLOAD,
                engine_record: ENGINE,
                kind: 0,
                first_lane: 0,
            },
        ))
    }

    #[test]
    fn material_mask_and_ids_survive_multiple_spans() -> Result<()> {
        let (mut mem, r) = fixture()?;
        let mut builder = Builder::default();
        builder.append(&mem, &r, 9)?;
        mem.put_u8(0x60235, 1)?;
        mem.put_u8(0x63214, 1)?;
        builder.append(&mem, &r, 0)?;
        assert_eq!(builder.output.resources, [0x1_0000_0001]);
        assert_eq!(builder.output.spans, [2, 0, 2, 3, 2, 2, 2, 3]);
        assert_eq!(
            builder.output.triples,
            [1, 0x0600_0002, 65, 1, 0x0700_0001, 1, 0, 65, 0, 0, 1, 0]
        );
        assert_eq!(builder.output.overflows, 0);
        Ok(())
    }

    #[test]
    fn null_lists_preserve_charge_but_empty_list_breaks_it() -> Result<()> {
        let (mut mem, r) = fixture()?;
        let mut builder = Builder::default();
        builder.append(&mem, &r, 8)?;
        assert_eq!(builder.output.triples, [0, 65, 0, 0, 1, 0]);
        assert_eq!(builder.output.overflows, 1);
        assert!(builder.output.resources.is_empty());
        mem.put_u64(PAYLOAD + 0x58, 0x70000)?;
        builder.append(&mem, &r, 6)?;
        assert_eq!(builder.output.overflows, 1);
        assert_eq!(builder.output.resources, [0x1_0000_0001]);
        assert_eq!(
            &builder.output.triples[6..],
            &[1, 0x0600_0002, 65, 1, 0x0700_0001, 1]
        );
        Ok(())
    }

    #[test]
    fn counts_keep_null_mesh_slots_and_none_has_no_elements() -> Result<()> {
        let (mut mem, r) = fixture()?;
        let mut builder = Builder::default();
        mem.put_u64(OWNER + 0x88, 0)?;
        builder.append(&mem, &r, 0)?;
        mem.put_u64(OWNER + 0x68, 1)?;
        mem.put_u32(OWNER + 0x70, 8)?;
        mem.put_u64(0x63440, 0)?;
        builder.append(&mem, &r, 0)?;
        assert_eq!(builder.output.spans, [0, 0, 0, 3, 1, 0, 2, 3]);
        assert_eq!(builder.output.counts, [65, 0]);
        assert!(builder.output.resources.is_empty());
        Ok(())
    }
}
