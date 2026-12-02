//! Row 252 device-local placement planning. No guest records or Vulkan handles.
//!
//! The stock planner uses inclusive pass intervals (ELF 08530D54/74), but
//! those intervals alone do not prove GPU ordering or discard-on-first-use.
//! This path suballocates disjoint ranges and leaves existing bound resources
//! alone. Supply requirements of *new*, ordinary unbound resources only;
//! CPU-backed or initialized resources need a separate producer contract.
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

#[cfg(test)]
mod tests {
    use super::*;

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
