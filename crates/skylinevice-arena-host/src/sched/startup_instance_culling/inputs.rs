//! Snapshot the CPU instance arrays before their producer can reuse them.
//! Uploaded records reference byte offsets or native resource indices only.

use super::batch::Prepared;
use crate::native_geometry::title_mem::TitleMemory;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use std::collections::HashMap;
use std::sync::Arc;
use sv_prim::startup_prim_misc::with_owner;

#[derive(Default)]
pub(crate) struct Inputs {
    pub(crate) words: Vec<u32>,
    pub(crate) data: Vec<u8>,
    /// Parallel to the eight-dword records. Offset zero is a valid first mask.
    pub(crate) mask_offsets: Vec<u32>,
    pub(crate) mask_data: Vec<u8>,
    pub(crate) item_constants: Vec<u8>,
    pub(crate) item_row_spans: Vec<u32>,
    pub(crate) item_row_data: Vec<u8>,
    pub(super) lane_outputs: Option<super::lane_outputs::Layout>,
    /// Engine identities stay CPU-side for the eventual descriptor owner.
    pub(crate) resources: Vec<usize>,
    pub(crate) leases: Vec<Option<Arc<OwnedBuffer>>>,
    pub(crate) first_unresolved: Option<String>,
    pub(crate) direct: usize,
    pub(crate) absent: usize,
}

#[derive(Clone, Copy)]
struct Request {
    index: usize,
    resource: usize,
    aux: usize,
    stride: u32,
    count: u32,
}

impl Request {
    fn fits(self, range: u64) -> bool {
        let bytes = u64::from(self.count) * u64::from(self.stride);
        bytes != 0 && bytes <= range
    }

    fn detail(self) -> String {
        format!(
            "resource={:#x} aux={:#x} stride={} count={}",
            self.resource, self.aux, self.stride, self.count
        )
    }
}

impl Inputs {
    fn requests(&self, mem: &dyn TitleMemory) -> Result<Vec<Request>> {
        ensure!(self.words.len() % 8 == 0, "incomplete instance input row");
        let mut requests = Vec::new();
        requests.try_reserve_exact(self.resources.len())?;
        let mut seen = Vec::new();
        seen.try_reserve_exact(self.resources.len())?;
        seen.resize(self.resources.len(), false);
        for row in self.words.chunks_exact(8).filter(|row| row[2] == 2) {
            let index = row[3] as usize;
            let resource = *self
                .resources
                .get(index)
                .context("invalid instance resource index")?;
            ensure!(!seen[index], "duplicate instance resource index {index}");
            seen[index] = true;
            // 024A16B4, 001A95AD and 001A9CF1: the primary view is the
            // engine alias at +28. Snapshot it before locking the native owner.
            let field = resource
                .checked_add(0x28)
                .context("instance alias address overflow")?;
            let aux = mem
                .u64_at(field)
                .with_context(|| format!("instance resource {resource:#x} alias read"))?
                as usize;
            requests.push(Request {
                index,
                resource,
                aux,
                stride: row[4],
                count: row[1],
            });
        }
        ensure!(
            requests.len() == self.resources.len(),
            "unreferenced instance resource"
        );
        Ok(requests)
    }

    pub(crate) fn acquire(&mut self, mem: &dyn TitleMemory, image: usize) -> Result<usize> {
        self.first_unresolved = None;
        self.leases.clear();
        self.leases.try_reserve_exact(self.resources.len())?;
        self.leases.resize_with(self.resources.len(), || None);
        let requests = self.requests(mem)?;
        let Some(&first) = requests.first() else {
            return Ok(0);
        };
        let acquired = with_owner(image, |owner| {
            let mut acquired = 0;
            for &request in &requests {
                let mut descriptor = None;
                let lease = (|| -> Result<_> {
                    let desc = owner.descriptor(request.aux)?;
                    descriptor = Some(desc);
                    ensure!(
                        request.fits(desc.range),
                        "empty or out-of-range instance array"
                    );
                    owner.structured_lane(
                        request.resource,
                        request.aux,
                        desc.generation,
                        request.stride,
                        desc.range,
                    )
                })();
                match lease {
                    Ok(buffer) => {
                        self.leases[request.index] = Some(buffer);
                        acquired += 1;
                    }
                    Err(err) if self.first_unresolved.is_none() => {
                        self.first_unresolved = Some(format!(
                            "{} descriptor={descriptor:?} error={err:#}",
                            request.detail()
                        ));
                    }
                    Err(_) => {}
                }
            }
            Ok(acquired)
        })?;
        if let Some(count) = acquired {
            return Ok(count);
        }
        self.first_unresolved = Some(format!(
            "{} no native instance view owner for image={image:#x}",
            first.detail()
        ));
        Ok(0)
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

pub(super) fn read_array(address: usize, output: &mut [u8]) -> Result<()> {
    let mut read = 0;
    // SAFETY: the OS checks the source range. output owns all destination bytes.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            output.as_mut_ptr(),
            output.len(),
            &mut read,
        )
    };
    ensure!(
        ok != 0 && read == output.len(),
        "instance array at {address:#x}: read {read} of {} bytes",
        output.len()
    );
    Ok(())
}

fn source_stride(stage: u32) -> Result<u32> {
    // v_lshl_add_u32 at 104/E0 scales by 2^6; B4/12C scales by 2^4.
    match stage {
        619 | 621 | 624 | 625 => Ok(64),
        629 | 634 | 639 => Ok(16),
        _ => bail!("unknown instance source stride for CS {stage}"),
    }
}

const NO_MASK: u32 = u32::MAX;

// 024A1706/170F/1717: owner+20h -> wrapper -> packed mask words.
// CS 619/621/624/625 PCs 1C0/19C/2E0/2E4 address one dword per 32 lanes.
fn mask_offset(
    mem: &dyn TitleMemory,
    owner: usize,
    count: u32,
    stride: u32,
    offsets: &mut HashMap<(usize, u32), u32>,
    data: &mut Vec<u8>,
    read: &mut impl FnMut(usize, &mut [u8]) -> Result<()>,
) -> Result<u32> {
    if stride != 64 || count == 0 {
        return Ok(NO_MASK);
    }
    let field = owner.checked_add(0x20).context("instance mask owner overflow")?;
    let wrapper = mem.u64_at(field)? as usize;
    if wrapper == 0 {
        return Ok(NO_MASK);
    }
    wrapper.checked_add(8).context("instance mask wrapper overflow")?;
    let address = mem.u64_at(wrapper)? as usize;
    if address == 0 {
        return Ok(NO_MASK);
    }
    let bytes = count.div_ceil(32) * 4;
    let key = (address, bytes);
    if let Some(&offset) = offsets.get(&key) {
        return Ok(offset);
    }
    address.checked_add(bytes as usize).context("instance mask address overflow")?;
    let start = data.len();
    let offset = u32::try_from(start)?;
    let end = offset.checked_add(bytes).context("instance mask offset overflow")?;
    offsets.try_reserve(1)?;
    data.try_reserve(bytes as usize)?;
    data.resize(end as usize, 0);
    read(address, &mut data[start..]).context("instance mask read")?;
    offsets.insert(key, offset);
    Ok(offset)
}

pub(crate) fn build(mem: &dyn TitleMemory, batch: &Prepared) -> Result<Inputs> {
    build_with(mem, batch, read_array)
}

fn build_with(
    mem: &dyn TitleMemory,
    batch: &Prepared,
    mut read: impl FnMut(usize, &mut [u8]) -> Result<()>,
) -> Result<Inputs> {
    let schedule = batch
        .schedule
        .as_ref()
        .context("missing instance schedule")?;
    let count = batch.records.len();
    let mut ordered = Vec::new();
    ordered.try_reserve_exact(count)?;
    ordered.resize(count, None);
    for (group_index, group) in batch.groups.iter().enumerate() {
        if group.items.is_empty() {
            continue;
        }
        let segment = schedule
            .segments
            .iter()
            .find(|s| s.group_index == group_index)
            .context("missing scheduled instance group")?;
        let stride = source_stride(segment.stage_ordinal)?;
        for item in &group.items {
            let slot = ordered
                .get_mut(item.record_index as usize)
                .context("instance record index outside batch")?;
            ensure!(
                slot.replace((item, stride)).is_none(),
                "duplicate instance record index"
            );
        }
    }

    let mut inputs = Inputs::default();
    inputs.words.try_reserve_exact(
        count
            .checked_mul(8)
            .context("instance record size overflow")?,
    )?;
    inputs.mask_offsets.try_reserve_exact(count)?;
    let mut masks = HashMap::new();
    let mut offsets = HashMap::new();
    for (record, entry) in batch.records.iter().zip(ordered) {
        let (item, stride) = entry.context("missing instance record item")?;
        let source_count = item.source_count;
        inputs.mask_offsets.push(mask_offset(
            mem, record.owner, source_count, stride, &mut masks, &mut inputs.mask_data, &mut read,
        )?);
        // 024A16AB: +68 takes precedence. Do not follow its console view fields.
        let resource = mem.u64_at(record.source + 0x68)? as usize;
        let (kind, offset) = if resource != 0 {
            let index = u32::try_from(inputs.resources.len())?;
            inputs.resources.try_reserve(1)?;
            inputs.resources.push(resource);
            (2, index)
        } else {
            // 001A9737 / 001A9ED9 publish direct CPU array storage at +78.
            let address = mem.u64_at(record.source + 0x78)? as usize;
            if address == 0 {
                inputs.absent += 1;
                (0, 0)
            } else {
                inputs.direct += 1;
                let key = (address, stride, source_count);
                let offset = if source_count == 0 {
                    0
                } else if let Some(&offset) = offsets.get(&key) {
                    offset
                } else {
                    let start = inputs.data.len();
                    let offset = u32::try_from(start)?;
                    let bytes = source_count
                        .checked_mul(stride)
                        .context("instance array size overflow")?;
                    let end = offset
                        .checked_add(bytes)
                        .context("instance data offset overflow")?;
                    address
                        .checked_add(bytes as usize)
                        .context("instance source address overflow")?;
                    offsets.try_reserve(1)?;
                    inputs.data.try_reserve(bytes as usize)?;
                    inputs.data.resize(end as usize, 0);
                    read(address, &mut inputs.data[start..])?;
                    offsets.insert(key, offset);
                    offset
                };
                (1, offset)
            }
        };
        inputs.words.extend_from_slice(&[
            record.first_lane,
            source_count,
            kind,
            offset,
            stride,
            item.range_start,
            item.range_len,
            mem.u32_at(record.owner + 0x98)?,
        ]);
    }
    inputs.leases.try_reserve_exact(inputs.resources.len())?;
    inputs.leases.resize_with(inputs.resources.len(), || None);
    Ok(inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use crate::sched::startup_instance_culling::{
        Item,
        batch::{Group, Record},
        schedule,
    };

    #[test]
    fn requests_use_record_resource_indices_and_wide_byte_ranges() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10028, 0x50000)?;
        mem.put_u64(0x20028, 0x60000)?;
        let mut inputs = Inputs {
            resources: vec![0x10000, 0x20000],
            words: vec![
                0,
                3,
                2,
                1,
                16,
                0,
                0,
                0,
                0,
                3,
                1,
                4096,
                16,
                0,
                0,
                0,
                0,
                u32::MAX,
                2,
                0,
                64,
                0,
                0,
                0,
            ],
            ..Default::default()
        };
        let requests = inputs.requests(&mem)?;
        assert_eq!(requests.len(), 2);
        let a = requests[0];
        assert_eq!((a.index, a.resource, a.aux), (1, 0x20000, 0x60000));
        assert!(a.fits(48));
        assert!(!a.fits(47));
        assert!(!Request { count: 0, ..a }.fits(48));
        let b = requests[1];
        assert_eq!((b.index, b.resource, b.aux), (0, 0x10000, 0x50000));
        assert!(!b.fits(u64::from(u32::MAX)));
        assert!(b.fits(u64::from(u32::MAX) * 64));
        inputs.words[3] = 2;
        assert!(inputs.requests(&mem).is_err());
        inputs.words[3] = 0;
        assert!(inputs.requests(&mem).is_err());
        Ok(())
    }

    fn fixture() -> Result<(FakeMemory, Prepared)> {
        let mut m = FakeMemory::default();
        let mut batch = Prepared {
            phase: 0,
            work: 0,
            table: 0,
            rows: vec![],
            records: vec![],
            capacity: 0,
            argument_rows: 0,
            map_bytes: 0,
            selection_clear_words: 0,
            dispatch_setup: false,
            schedule: None,
            inputs: None,
            phase_inputs: None,
            mesh_lists: None,
            mesh_views: Vec::new(),
            groups: vec![
                Group {
                    technique: 0,
                    pass: 0,
                    items: vec![],
                },
                Group {
                    technique: 3,
                    pass: 0,
                    items: vec![],
                },
            ],
        };
        for (index, (group, count)) in [(0, 2), (1, 2), (0, 2), (0, 1), (1, 1), (0, 0), (0, 1)]
            .into_iter()
            .enumerate()
        {
            let owner = 0x10000 + index * 0x1000;
            let source = owner + 0x100;
            m.put_u32(owner + 0x98, 100 + index as u32)?;
            if index != 4 {
                m.put_u64(source + 0x78, 0x1_0000_1234)?;
            }
            if index == 3 {
                m.put_u64(source + 0x68, 0x2_0000_4567)?;
            }
            batch.records.push(Record {
                owner,
                source,
                payload: 0,
                engine_record: 0,
                kind: 0,
                first_lane: index as u32 * 64,
            });
            batch.groups[group].items.push(Item {
                record_index: index as u32,
                source_count: count,
                capacity_charge: 0,
                range_start: 7,
                range_len: 9,
            });
        }
        batch.schedule = Some(schedule::build(&batch, |technique, _| {
            Ok(if technique == 0 {
                (619, 0xb1cb6dc5cf83a872)
            } else {
                (634, 0x1d63f69627d8044a)
            })
        })?);
        Ok((m, batch))
    }

    #[test]
    fn record_order_resource_precedence_and_distinct_array_shapes() -> Result<()> {
        let (m, batch) = fixture()?;
        let mut copies = vec![];
        let inputs = build_with(&m, &batch, |address, bytes| {
            assert_eq!(address, 0x1_0000_1234);
            copies.push(bytes.len());
            bytes.fill(copies.len() as u8);
            Ok(())
        })?;
        assert_eq!(copies, [128, 32, 64]);
        assert_eq!(
            inputs.data,
            [vec![1; 128], vec![2; 32], vec![3; 64]].concat()
        );
        assert_eq!(inputs.resources, [0x2_0000_4567]);
        assert_eq!((inputs.direct, inputs.absent), (5, 1));
        assert_eq!(inputs.words.len(), 7 * 8);
        for (i, (count, kind, offset, stride)) in [
            (2, 1, 0, 64),
            (2, 1, 128, 16),
            (2, 1, 0, 64),
            (1, 2, 0, 64),
            (1, 0, 0, 16),
            (0, 1, 0, 64),
            (1, 1, 160, 64),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                &inputs.words[i * 8..i * 8 + 8],
                &[
                    i as u32 * 64,
                    count,
                    kind,
                    offset,
                    stride,
                    7,
                    9,
                    100 + i as u32
                ]
            );
        }
        Ok(())
    }

    #[test]
    fn mask_offsets_keep_record_order_and_deduplicate_by_extent() -> Result<()> {
        let (mut mem, mut batch) = fixture()?;
        let mask = 0x3_0000_0000;
        for i in [0, 2, 3] {
            mem.put_u64(batch.records[i].owner + 0x20, 0x30000)?;
        }
        mem.put_u64(0x30000, mask)?;
        // Non-mask stage and zero-count record must not even follow the link.
        for i in [1, 5] {
            mem.put_u64(batch.records[i].owner + 0x20, u64::MAX)?;
        }
        mem.put_u64(batch.records[6].owner + 0x20, 0x40000)?;
        mem.put_u64(0x40000, 0)?;
        batch.groups[0].items[0].source_count = 33;
        batch.groups[0].items[1].source_count = 64;
        let mut reads = Vec::new();
        let inputs = build_with(&mem, &batch, |address, out| {
            if address == mask as usize {
                reads.push(out.len());
                out.copy_from_slice(&[0x80, 0, 0, 0, 1, 0, 0, 0][..out.len()]);
            }
            Ok(())
        })?;
        assert_eq!(reads, [8, 4]);
        assert_eq!(inputs.words.len(), 7 * 8);
        assert_eq!(inputs.mask_offsets, [0, NO_MASK, 0, 8, NO_MASK, NO_MASK, NO_MASK]);
        assert_eq!(inputs.mask_data, [0x80, 0, 0, 0, 1, 0, 0, 0, 0x80, 0, 0, 0]);
        Ok(())
    }

    #[test]
    fn mask_absence_overflow_and_failed_read_are_distinct() -> Result<()> {
        let (mut mem, batch) = fixture()?;
        let inputs = build_with(&mem, &batch, |_, _| Ok(()))?;
        assert_eq!(inputs.mask_offsets, [NO_MASK; 7]);
        assert!(inputs.mask_data.is_empty());
        mem.put_u64(batch.records[0].owner + 0x20, 0x30000)?;
        mem.put_u64(0x30000, u64::MAX - 2)?;
        assert!(build_with(&mem, &batch, |_, _| unreachable!()).is_err());
        mem.put_u64(0x30000, 0x40000)?;
        let result = build_with(&mem, &batch, |address, out| {
            assert_eq!((address, out.len()), (0x40000, 4));
            bail!("mask unreadable")
        });
        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn verified_source_strides_and_checked_sizes() -> Result<()> {
        for stage in [619, 621, 624, 625] {
            assert_eq!(source_stride(stage)?, 64);
        }
        for stage in [629, 634, 639] {
            assert_eq!(source_stride(stage)?, 16);
        }
        assert!(source_stride(620).is_err());
        let (m, mut batch) = fixture()?;
        batch.groups[0].items[0].source_count = u32::MAX;
        assert!(build_with(&m, &batch, |_, _| unreachable!()).is_err());
        Ok(())
    }
}
