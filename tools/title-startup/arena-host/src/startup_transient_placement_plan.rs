//! Row 252 device-local placement planning. No guest records or Vulkan handles.
//!
//! The stock planner uses inclusive pass intervals (ELF 08530D54/74) and
//! remaps the same physical pages between rows whose intervals are disjoint
//! (08531101..1D page map, 08531452..9E release after the last pass), so the
//! engine treats those rows as discardable. Intervals alone still do not
//! order GPU work: `plan_aliasing` returns alias sets, and each consumer
//! must discard (UNDEFINED) and take a memory dependency at first use.
//! `plan_non_aliasing` remains for CPU-backed or initialized resources that
//! need a separate producer contract. Leave existing bound resources alone.
//!
//! Integration boundary: prepare new resources and their native view recipes
//! without publishing them. Bind each resource once, build its views and
//! descriptors, then publish the whole generation under the renderer owner.
//! Keep views, resources, and backing together in submission leases; destroy
//! them in that order. Existing bound resources need no bind call: only
//! resolve their views into the new descriptor generation. Do not edit
//! descriptor sets referenced by old recordings or pending submissions.

#[derive(Clone, Copy, Debug)]
pub(crate) struct Request {
    pub(crate) size: u64,
    pub(crate) alignment: u64,
    pub(crate) memory_type_bits: u32,
    pub(crate) dedicated: bool,
    pub(crate) first_pass: u32,
    pub(crate) last_pass: u32,
}

impl Request {
    pub(crate) fn contains_pass(self, pass: u32) -> bool {
        (self.first_pass..=self.last_pass).contains(&pass)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PlanError {
    InvalidGranularity,
    InvalidRequest(usize),
    NoMemoryType(usize),
    Overflow(usize),
    BudgetExceeded(usize),
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "transient storage plan: {self:?}")
    }
}

impl std::error::Error for PlanError {}

#[derive(Debug)]
pub(crate) struct Block {
    pub(crate) memory_type_index: u32,
    pub(crate) size: u64,
    /// Resource ordinal to put in VkMemoryDedicatedAllocateInfo, if required.
    pub(crate) dedicated_row: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Binding {
    pub(crate) block: usize,
    pub(crate) offset: u64,
}

#[derive(Debug)]
pub(crate) struct Plan {
    pub(crate) blocks: Vec<Block>,
    /// One binding per request, in original input order.
    pub(crate) bindings: Vec<Binding>,
    pub(crate) total_size: u64,
}

/// First compatible device-local type, one pooled block per chosen type and
/// one exact-size block per dedicated row. The eligible mask is supplied by
/// the native device owner, excluding nonstandard memory types inappropriate
/// for the whole batch. The budget limits these new allocations only; the
/// caller must account for other live allocations and per-device limits.
/// All non-dedicated offsets are conservatively separated at
/// `bufferImageGranularity`, including mixed linear/optimal resources.
pub(crate) fn plan_non_aliasing(
    requests: &[Request],
    eligible_memory_types: u32,
    granularity: u64,
    budget: u64,
) -> Result<Plan, PlanError> {
    if !granularity.is_power_of_two() {
        return Err(PlanError::InvalidGranularity);
    }
    let mut plan = Plan {
        blocks: Vec::new(),
        bindings: Vec::with_capacity(requests.len()),
        total_size: 0,
    };
    let mut pooled = [None; u32::BITS as usize];
    for (row, req) in requests.iter().copied().enumerate() {
        if req.size == 0 || !req.alignment.is_power_of_two() || !req.contains_pass(req.first_pass) {
            return Err(PlanError::InvalidRequest(row));
        }
        let compatible = req.memory_type_bits & eligible_memory_types;
        if compatible == 0 {
            return Err(PlanError::NoMemoryType(row));
        }
        let memory_type_index = compatible.trailing_zeros();
        let pool = &mut pooled[memory_type_index as usize];
        let block = if let Some(block) = pool.filter(|_| !req.dedicated) {
            block
        } else {
            let block = plan.blocks.len();
            plan.blocks.push(Block {
                memory_type_index,
                size: 0,
                dedicated_row: req.dedicated.then_some(row),
            });
            if !req.dedicated {
                *pool = Some(block);
            }
            block
        };
        let old_end = plan.blocks[block].size;
        let mask = req.alignment.max(granularity) - 1;
        let offset = if old_end & mask == 0 {
            old_end
        } else {
            (old_end | mask)
                .checked_add(1)
                .ok_or(PlanError::Overflow(row))?
        };
        let end = offset
            .checked_add(req.size)
            .ok_or(PlanError::Overflow(row))?;
        plan.total_size = plan
            .total_size
            .checked_add(end - old_end)
            .ok_or(PlanError::Overflow(row))?;
        if plan.total_size > budget {
            return Err(PlanError::BudgetExceeded(row));
        }
        plan.blocks[block].size = end;
        plan.bindings.push(Binding { block, offset });
    }
    Ok(plan)
}

/// One row of the aliasing planner. `may_alias` is false for resources whose
/// contents must survive outside their pass interval; those never share bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AliasRequest {
    pub(crate) request: Request,
    pub(crate) may_alias: bool,
}

#[derive(Debug)]
pub(crate) struct AliasPlan {
    pub(crate) blocks: Vec<Block>,
    /// One binding per request, in original input order.
    pub(crate) bindings: Vec<Binding>,
    pub(crate) total_size: u64,
    /// For each request, every other request bound to an overlapping padded
    /// range of the same block. Their pass intervals are disjoint by
    /// construction. Aliasing is symmetric across frames: a row placed after
    /// another in pass order still follows that row's previous-frame use in
    /// submission order, so both must discard and wait at first use.
    pub(crate) aliases: Vec<Vec<usize>>,
}

fn align_up(value: u64, mask: u64) -> Option<u64> {
    if value & mask == 0 {
        Some(value)
    } else {
        (value | mask).checked_add(1)
    }
}

/// Lifetime-aware placement, the native counterpart of the engine's page
/// aliasing at ELF 08530C20: the stock planner reuses physical 64 KiB pages
/// between rows whose inclusive pass intervals (node+0x20/+0x24) are
/// disjoint, so the engine already treats such rows as discardable.
///
/// Rows share bytes of one `VkDeviceMemory` only if their inclusive pass
/// intervals do not overlap and both allow aliasing. Every range is padded
/// to `bufferImageGranularity` in both directions, which satisfies the
/// linear/non-linear padding rule of the "Memory Aliasing" section
/// (resources.md 11800–11808) for any mix of buffers and optimal images.
/// Dedicated rows get an exact block. Placement is first fit by increasing
/// offset, rows ordered by size (descending), then first pass, then index.
pub(crate) fn plan_aliasing(
    requests: &[AliasRequest],
    eligible_memory_types: u32,
    granularity: u64,
    budget: u64,
) -> Result<AliasPlan, PlanError> {
    if !granularity.is_power_of_two() {
        return Err(PlanError::InvalidGranularity);
    }
    let pad = granularity - 1;
    let mut blocks: Vec<Block> = Vec::new();
    let mut bindings: Vec<Option<Binding>> = (0..requests.len()).map(|_| None).collect();
    let mut padded = vec![(0u64, 0u64); requests.len()];
    let mut types = vec![0u32; requests.len()];
    for (row, alias) in requests.iter().enumerate() {
        let req = alias.request;
        if req.size == 0 || !req.alignment.is_power_of_two() || req.first_pass > req.last_pass {
            return Err(PlanError::InvalidRequest(row));
        }
        let compatible = req.memory_type_bits & eligible_memory_types;
        if compatible == 0 {
            return Err(PlanError::NoMemoryType(row));
        }
        types[row] = compatible.trailing_zeros();
    }
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by_key(|&row| {
        let req = requests[row].request;
        (types[row], std::cmp::Reverse(req.size), req.first_pass, row)
    });
    let mut pooled = [None; u32::BITS as usize];
    // Rows already placed in each block, for conflict and alias tests.
    let mut placed: Vec<Vec<usize>> = Vec::new();
    let lifetime = |row: usize| {
        let req = requests[row].request;
        if requests[row].may_alias {
            (req.first_pass, req.last_pass)
        } else {
            (0, u32::MAX)
        }
    };
    for &row in &order {
        let req = requests[row].request;
        let memory_type_index = types[row];
        let block = match pooled[memory_type_index as usize].filter(|_| !req.dedicated) {
            Some(block) => block,
            None => {
                let block = blocks.len();
                blocks.push(Block {
                    memory_type_index,
                    size: 0,
                    dedicated_row: req.dedicated.then_some(row),
                });
                placed.push(Vec::new());
                if !req.dedicated {
                    pooled[memory_type_index as usize] = Some(block);
                }
                block
            }
        };
        let mask = req.alignment.max(granularity) - 1;
        let span = align_up(req.size, pad).ok_or(PlanError::Overflow(row))?;
        let (first, last) = lifetime(row);
        let conflicts: Vec<(u64, u64)> = placed[block]
            .iter()
            .filter(|&&other| {
                let (a, b) = lifetime(other);
                a <= last && first <= b
            })
            .map(|&other| padded[other])
            .collect();
        let mut offset = 0u64;
        loop {
            let end = offset.checked_add(span).ok_or(PlanError::Overflow(row))?;
            match conflicts
                .iter()
                .find(|&&(start, stop)| start < end && offset < stop)
            {
                Some(&(_, stop)) => {
                    offset = align_up(stop, mask).ok_or(PlanError::Overflow(row))?
                }
                None => break,
            }
        }
        let end = offset
            .checked_add(req.size)
            .ok_or(PlanError::Overflow(row))?;
        padded[row] = (offset, offset + span);
        blocks[block].size =
            blocks[block]
                .size
                .max(if req.dedicated { end } else { offset + span });
        bindings[row] = Some(Binding { block, offset });
        placed[block].push(row);
    }
    let mut total_size = 0u64;
    for (index, block) in blocks.iter().enumerate() {
        total_size = total_size
            .checked_add(block.size)
            .ok_or(PlanError::Overflow(block.dedicated_row.unwrap_or(index)))?;
    }
    if total_size > budget {
        return Err(PlanError::BudgetExceeded(*order.last().unwrap_or(&0)));
    }
    let bindings: Vec<Binding> = bindings.into_iter().map(Option::unwrap).collect();
    let mut aliases = vec![Vec::new(); requests.len()];
    for rows in &placed {
        for (i, &a) in rows.iter().enumerate() {
            for &b in &rows[i + 1..] {
                let (sa, ea) = padded[a];
                let (sb, eb) = padded[b];
                if sa < eb && sb < ea {
                    aliases[a].push(b);
                    aliases[b].push(a);
                }
            }
        }
    }
    for list in &mut aliases {
        list.sort_unstable();
    }
    Ok(AliasPlan {
        blocks,
        bindings,
        total_size,
        aliases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alias(size: u64, first_pass: u32, last_pass: u32) -> AliasRequest {
        AliasRequest {
            request: Request {
                size,
                alignment: 256,
                memory_type_bits: 0b10,
                dedicated: false,
                first_pass,
                last_pass,
            },
            may_alias: true,
        }
    }

    fn overlaps(plan: &AliasPlan, rows: &[AliasRequest], a: usize, b: usize) -> bool {
        let (x, y) = (&plan.bindings[a], &plan.bindings[b]);
        x.block == y.block
            && x.offset < y.offset + rows[b].request.size
            && y.offset < x.offset + rows[a].request.size
    }

    #[test]
    fn disjoint_lifetimes_share_and_overlapping_lifetimes_do_not() {
        // Stock-shaped intervals: A 10..12, B 14..16 (disjoint), C 10..16.
        let rows = [
            alias(4096, 0x10, 0x12),
            alias(8192, 0x14, 0x16),
            alias(1024, 0x10, 0x16),
        ];
        let plan = plan_aliasing(&rows, 0b10, 1024, 1 << 20).unwrap();
        assert_eq!(plan.blocks.len(), 1);
        assert!(overlaps(&plan, &rows, 0, 1));
        assert!(!overlaps(&plan, &rows, 0, 2) && !overlaps(&plan, &rows, 1, 2));
        assert_eq!(plan.aliases, [vec![1], vec![0], vec![]]);
        assert_eq!(plan.total_size, 8192 + 1024);
    }

    #[test]
    fn inclusive_endpoints_conflict() {
        // Sharing pass 0x12 is an overlap (the stock sweep frees after last).
        let rows = [alias(4096, 0x10, 0x12), alias(4096, 0x12, 0x13)];
        let plan = plan_aliasing(&rows, 0b10, 1024, 1 << 20).unwrap();
        assert!(!overlaps(&plan, &rows, 0, 1));
        assert_eq!(plan.total_size, 8192);
    }

    #[test]
    fn granularity_padding_and_non_aliasable_rows() {
        let mut pinned = alias(100, 0x20, 0x20);
        pinned.may_alias = false;
        let rows = [alias(100, 0x10, 0x10), pinned, alias(100, 0x30, 0x30)];
        let plan = plan_aliasing(&rows, 0b10, 4096, 1 << 20).unwrap();
        // Rows 0 and 2 alias; the pinned row is separated by a padded page.
        assert!(overlaps(&plan, &rows, 0, 2));
        assert!(!overlaps(&plan, &rows, 0, 1) && !overlaps(&plan, &rows, 1, 2));
        assert_eq!(plan.bindings[1].offset % 4096, 0);
        assert_eq!(plan.total_size, 8192);
    }

    #[test]
    fn dedicated_types_budget_and_validation() {
        let mut dedicated = alias(5000, 0, 0);
        dedicated.request.dedicated = true;
        let mut other = alias(64, 0, 0);
        other.request.memory_type_bits = 0b100;
        let rows = [alias(64, 0, 0), dedicated, other];
        let plan = plan_aliasing(&rows, 0b110, 256, 1 << 20).unwrap();
        assert_eq!(
            plan.blocks
                .iter()
                .map(|b| (b.memory_type_index, b.dedicated_row, b.size))
                .collect::<Vec<_>>(),
            [(1, Some(1), 5000), (1, None, 256), (2, None, 256)]
        );
        assert!(plan.aliases.iter().all(Vec::is_empty));
        assert_eq!(
            plan_aliasing(&rows, 0b110, 256, 5511).unwrap_err(),
            PlanError::BudgetExceeded(2)
        );
        assert_eq!(
            plan_aliasing(&[alias(1, 2, 1)], 0b10, 256, 9).unwrap_err(),
            PlanError::InvalidRequest(0)
        );
        assert_eq!(
            plan_aliasing(&[alias(1, 1, 1)], 0b01, 256, 9).unwrap_err(),
            PlanError::NoMemoryType(0)
        );
        assert_eq!(
            plan_aliasing(&[], 0, 3, 0).unwrap_err(),
            PlanError::InvalidGranularity
        );
        let mut huge = alias(u64::MAX - 10, 1, 1);
        huge.request.alignment = 1;
        assert_eq!(
            plan_aliasing(&[huge], 0b10, 256, u64::MAX).unwrap_err(),
            PlanError::Overflow(0)
        );
    }

    #[test]
    fn many_rows_never_overlap_while_live() {
        let rows: Vec<_> = (0..40u32)
            .map(|i| alias(4096 * u64::from(1 + i % 5), i % 9, i % 9 + i % 4))
            .collect();
        let plan = plan_aliasing(&rows, 0b10, 1024, u64::MAX).unwrap();
        for a in 0..rows.len() {
            for b in a + 1..rows.len() {
                let (ra, rb) = (rows[a].request, rows[b].request);
                let live = ra.first_pass <= rb.last_pass && rb.first_pass <= ra.last_pass;
                assert!(!(live && overlaps(&plan, &rows, a, b)), "rows {a} and {b}");
                assert_eq!(overlaps(&plan, &rows, a, b), plan.aliases[a].contains(&b));
            }
        }
        let sum: u64 = rows.iter().map(|r| r.request.size).sum();
        assert!(plan.total_size < sum);
    }

    fn row(first_pass: u32, last_pass: u32) -> Request {
        Request {
            size: 96,
            alignment: 16,
            memory_type_bits: 0b110,
            dedicated: false,
            first_pass,
            last_pass,
        }
    }

    #[test]
    fn inclusive_passes_do_not_enable_gpu_aliasing() {
        // Historical stock lifetimes of IDs 0x25, 0x21, and 0x22, in list
        // order. The size/alignment values are synthetic native requirements.
        let rows = [row(0x91, 0xa4), row(0x9c, 0xa4), row(0xae, 0xae)];
        let plan = plan_non_aliasing(&rows, 0b110, 64, 352).unwrap();
        assert_eq!(plan.total_size, 352);
        assert_eq!(plan.blocks.len(), 1);
        assert_eq!(
            plan.bindings.iter().map(|b| b.offset).collect::<Vec<_>>(),
            [0, 128, 256]
        );
        assert!(rows[0].contains_pass(0xa4));
        assert!(!rows[0].contains_pass(0xa5));
        assert!(rows[2].contains_pass(0xae));
    }

    #[test]
    fn isolates_dedicated_requirements_and_incompatible_memory_types() {
        let mut dedicated = row(0, 0);
        dedicated.dedicated = true;
        let mut other_type = row(0, 0);
        other_type.memory_type_bits = 0b101;
        let plan = plan_non_aliasing(&[row(0, 0), dedicated, other_type], 0b110, 64, 288).unwrap();
        assert_eq!(plan.total_size, 288);
        assert_eq!(
            plan.blocks
                .iter()
                .map(|b| (b.memory_type_index, b.dedicated_row))
                .collect::<Vec<_>>(),
            [(1, None), (1, Some(1)), (2, None)]
        );
        assert_eq!(
            plan.bindings
                .iter()
                .map(|b| (b.block, b.offset))
                .collect::<Vec<_>>(),
            [(0, 0), (1, 0), (2, 0)]
        );
    }

    #[test]
    fn checks_alignment_budget_and_overflow() {
        let mut aligned = row(0, 0);
        aligned.alignment = 256;
        let plan = plan_non_aliasing(&[row(0, 0), aligned], 0b010, 64, 352).unwrap();
        assert_eq!(plan.bindings[1].offset, 256);
        assert_eq!(
            plan_non_aliasing(&[row(0, 0), aligned], 0b010, 64, 351).unwrap_err(),
            PlanError::BudgetExceeded(1)
        );
        let mut huge = row(0, 0);
        huge.size = u64::MAX;
        assert_eq!(
            plan_non_aliasing(&[huge, row(0, 0)], 0b010, 64, u64::MAX).unwrap_err(),
            PlanError::Overflow(1)
        );
    }

    #[test]
    fn rejects_invalid_rows_and_allows_empty_input() {
        assert_eq!(
            plan_non_aliasing(&[row(2, 1)], 0b010, 64, 1024).unwrap_err(),
            PlanError::InvalidRequest(0)
        );
        assert_eq!(
            plan_non_aliasing(&[row(0, 0)], 0b001, 64, 1024).unwrap_err(),
            PlanError::NoMemoryType(0)
        );
        assert_eq!(
            plan_non_aliasing(&[], 0b010, 3, 0).unwrap_err(),
            PlanError::InvalidGranularity
        );
        assert_eq!(plan_non_aliasing(&[], 0, 1, 0).unwrap().total_size, 0);
    }
}
