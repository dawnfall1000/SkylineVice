//! Shadow classifier storage ABI. CPU planes, lists, counters and indirect XYZ
//! are distinct allocations (02996430); no label/address can initialize XYZ.
#![allow(dead_code)]

use std::ops::Range;

pub const ARGUMENT_SLOTS: u32 = 25;
pub const REVEAL_SLOTS: u32 = 18;
pub const ARGUMENT_STRIDE: u64 = 32;
pub const ARGUMENT_BYTES: u64 = 800;
pub const COUNTER_BYTES: u64 = 25 * 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct DispatchDimensions {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

/// The padding is *not* part of the clear's write set. Never upload this struct
/// as an all-zero replacement for the real CS121/122 + CS127 producers.
#[repr(C)]
pub struct ArgumentSlot {
    pub dispatch: DispatchDimensions,
    pub untouched: [u8; 20],
}
const _: () = assert!(size_of::<ArgumentSlot>() == 32);
const _: () = assert!(size_of::<DispatchDimensions>() == 12);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShadowError {
    Overflow,
    EmptyExtent,
    InvalidAlignment,
    InvalidRange,
    MissingUsage,
    AliasMismatch,
    AllocationOverlap,
    SlotOutOfBounds,
    MissingInitialization,
    MissingClassification,
    MissingReduction,
    MissingList,
    StalePublication,
    WrongProgram,
    WrongLocalSize,
    WrongOrder,
    InvalidQuadCount,
}
impl std::fmt::Display for ShadowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "shadow contract: {self:?}")
    }
}
impl std::error::Error for ShadowError {}
pub type Checked<T> = Result<T, ShadowError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevealSlot(u32);
impl RevealSlot {
    pub fn new(slot: u32) -> Checked<Self> {
        if slot >= REVEAL_SLOTS {
            return Err(ShadowError::SlotOutOfBounds);
        }
        Ok(Self(slot))
    }
    pub fn index(self) -> u32 {
        self.0
    }
    pub fn offset(self) -> u64 {
        u64::from(self.0) * ARGUMENT_STRIDE
    }
    pub fn read_range(self) -> Range<u64> {
        self.offset()..self.offset() + 12
    }
    pub fn variation_constant(self, quad_count: u32) -> Checked<u32> {
        if quad_count > 350 {
            return Err(ShadowError::InvalidQuadCount);
        }
        Ok(self.0 + 32 * quad_count)
    }
}

/// Native buffer identity and *content* publication, not guest address parity.
/// The provider acquires these facts atomically with its retained allocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BufferSpan {
    pub allocation: u64,
    pub publication: u64,
    pub offset: u64,
    pub bytes: u64,
    pub capacity: u64,
    pub storage: bool,
    pub indirect: bool,
}
impl BufferSpan {
    pub fn validate(self, storage_alignment: u64, min_bytes: u64, indirect: bool) -> Checked<()> {
        if storage_alignment == 0 || !storage_alignment.is_power_of_two() {
            return Err(ShadowError::InvalidAlignment);
        }
        if self.allocation == 0
            || self.publication == 0
            || self.bytes < min_bytes
            || self.bytes == 0
            || self
                .offset
                .checked_add(self.bytes)
                .is_none_or(|end| end > self.capacity)
        {
            return Err(ShadowError::InvalidRange);
        }
        if !self.offset.is_multiple_of(storage_alignment)
            || (indirect && !self.offset.is_multiple_of(4))
        {
            return Err(ShadowError::InvalidAlignment);
        }
        if !self.storage || (indirect && !self.indirect) {
            return Err(ShadowError::MissingUsage);
        }
        Ok(())
    }
    pub fn aliases(self, other: Self) -> bool {
        self.allocation == other.allocation
            && self.publication == other.publication
            && self.offset == other.offset
            && self.bytes == other.bytes
            && self.capacity == other.capacity
    }
    pub fn overlaps(self, other: Self) -> bool {
        self.allocation == other.allocation
            && self.offset < other.offset.saturating_add(other.bytes)
            && other.offset < self.offset.saturating_add(self.bytes)
    }
    pub fn indirect_offset(self, slot: RevealSlot) -> Checked<u64> {
        self.validate(4, ARGUMENT_BYTES, true)?;
        let end = slot.read_range().end;
        if end > self.bytes {
            return Err(ShadowError::InvalidRange);
        }
        self.offset
            .checked_add(slot.offset())
            .ok_or(ShadowError::Overflow)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StorageLayout {
    pub tiles: [u32; 2],
    pub tile_count: u64,
    pub list_bytes: u64,
    pub intermediate_bytes: u64,
    pub counter_bytes: u64,
    pub argument_bytes: u64,
}
impl StorageLayout {
    pub fn for_extent(extent: [u32; 2]) -> Checked<Self> {
        if extent.contains(&0) {
            return Err(ShadowError::EmptyExtent);
        }
        let tiles = extent.map(|v| v.div_ceil(16));
        let tile_count = u64::from(tiles[0])
            .checked_mul(u64::from(tiles[1]))
            .ok_or(ShadowError::Overflow)?;
        // 02996430: 256 four-byte list elements per 64 input tiles;
        // 100-byte classification row per 1024 tiles. Never conflate these.
        if tile_count > u64::from(u32::MAX) {
            return Err(ShadowError::Overflow);
        }
        let list_bytes = tile_count
            .div_ceil(64)
            .checked_mul(1024)
            .ok_or(ShadowError::Overflow)?;
        let intermediate_bytes = tile_count
            .div_ceil(1024)
            .checked_mul(100)
            .ok_or(ShadowError::Overflow)?;
        Ok(Self {
            tiles,
            tile_count,
            list_bytes,
            intermediate_bytes,
            counter_bytes: COUNTER_BYTES,
            argument_bytes: ARGUMENT_BYTES,
        })
    }
}

/// Aliases share a publication; distinct logical allocations may be disjoint
/// slices in one native allocation. Overlapping slices are never admitted.
#[derive(Clone, Copy, Debug)]
pub struct ClassifierStorage {
    pub arguments: BufferSpan,             // +10
    pub arguments_writable: BufferSpan,    // +18
    pub list: BufferSpan,                  // +20
    pub list_writable: BufferSpan,         // +28
    pub list_sampled: BufferSpan,          // +30
    pub counters: BufferSpan,              // +38
    pub counters_writable: BufferSpan,     // +40
    pub counters_sampled: BufferSpan,      // +48
    pub intermediate: BufferSpan,          // +50
    pub intermediate_writable: BufferSpan, // +58
    pub intermediate_sampled: BufferSpan,  // +60
}
impl ClassifierStorage {
    pub fn validate(self, layout: StorageLayout, storage_alignment: u64) -> Checked<()> {
        for (root, alias) in [
            (self.arguments, self.arguments_writable),
            (self.list, self.list_writable),
            (self.list, self.list_sampled),
            (self.counters, self.counters_writable),
            (self.counters, self.counters_sampled),
            (self.intermediate, self.intermediate_writable),
            (self.intermediate, self.intermediate_sampled),
        ] {
            if !root.aliases(alias) {
                return Err(ShadowError::AliasMismatch);
            }
        }
        for (span, bytes, indirect) in [
            (self.arguments, layout.argument_bytes, true),
            (self.list, layout.list_bytes, false),
            (self.counters, layout.counter_bytes, false),
            (self.intermediate, layout.intermediate_bytes, false),
        ] {
            span.validate(storage_alignment, bytes, indirect)?;
        }
        let spans = [self.arguments, self.list, self.counters, self.intermediate];
        for (i, a) in spans.iter().enumerate() {
            for b in &spans[i + 1..] {
                if a.overlaps(*b) {
                    return Err(ShadowError::AllocationOverlap);
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClassifierKernel {
    UnifiedClearRaster,
    UnifiedClearRay,
    ClassifyTiles,
    BalanceCost,
    ReduceRaster,
    ReduceRay,
    CopyCounts,
    WriteRasterList,
    WriteRayList,
    SetDirectionalVisible,
}
impl ClassifierKernel {
    pub fn stage(self) -> u32 {
        match self {
            Self::UnifiedClearRaster => 121,
            Self::UnifiedClearRay => 122,
            Self::ClassifyTiles => 123,
            Self::BalanceCost => 124,
            Self::ReduceRaster => 125,
            Self::ReduceRay => 126,
            Self::CopyCounts => 127,
            Self::WriteRasterList => 128,
            Self::WriteRayList => 129,
            Self::SetDirectionalVisible => 130,
        }
    }
    pub fn local(self) -> [u32; 3] {
        match self {
            Self::UnifiedClearRaster | Self::UnifiedClearRay => [16, 16, 1],
            Self::ClassifyTiles | Self::BalanceCost => [8, 6, 1],
            Self::ReduceRaster | Self::ReduceRay | Self::WriteRasterList | Self::WriteRayList => {
                [1024, 1, 1]
            }
            Self::CopyCounts => [25, 1, 1],
            Self::SetDirectionalVisible => [1, 1, 1],
        }
    }
}

/// This ledger is private to the actual recorder. Preparing a pipeline, a ready
/// label, or acquiring an old buffer never advances it. The recorder calls
/// `emitted` only after a successful actual dispatch. Reinitialization invalidates
/// every previous list/count; it does not deduplicate calls by frame number.
#[derive(Default, Debug)]
pub(crate) struct ArgumentWrites {
    initialized: bool,
    clear_ray: Option<bool>,
    classified: bool,
    balanced: bool,
    reduced: bool,
    copied: bool,
    listed: bool,
    ray_counts: Option<bool>,
    directional: bool,
}
impl ArgumentWrites {
    pub(crate) fn require(&self, kernel: ClassifierKernel) -> Checked<()> {
        use ClassifierKernel::*;
        match kernel {
            UnifiedClearRaster | UnifiedClearRay => Ok(()),
            _ if !self.initialized => Err(ShadowError::MissingInitialization),
            ClassifyTiles if !self.classified => Ok(()),
            BalanceCost if self.classified && !self.balanced => Ok(()),
            _ if !self.classified => Err(ShadowError::MissingClassification),
            _ if !self.balanced => Err(ShadowError::WrongOrder),
            ReduceRaster if !self.reduced && self.clear_ray == Some(false) => Ok(()),
            ReduceRay if !self.reduced && self.clear_ray == Some(true) => Ok(()),
            ReduceRaster | ReduceRay => Err(ShadowError::WrongOrder),
            _ if !self.reduced => Err(ShadowError::MissingReduction),
            CopyCounts if !self.copied => Ok(()),
            WriteRasterList if self.copied && !self.listed && self.ray_counts == Some(false) => {
                Ok(())
            }
            WriteRayList if self.copied && !self.listed && self.ray_counts == Some(true) => Ok(()),
            SetDirectionalVisible if self.listed && !self.directional => Ok(()),
            _ => Err(ShadowError::WrongOrder),
        }
    }
    pub(crate) fn emitted(&mut self, kernel: ClassifierKernel) -> Checked<()> {
        self.require(kernel)?;
        use ClassifierKernel::*;
        match kernel {
            UnifiedClearRaster | UnifiedClearRay => {
                *self = Self {
                    initialized: true,
                    clear_ray: Some(kernel == UnifiedClearRay),
                    ..Self::default()
                }
            }
            ClassifyTiles => self.classified = true,
            BalanceCost => self.balanced = true,
            ReduceRaster | ReduceRay => {
                self.reduced = true;
                self.ray_counts = Some(kernel == ReduceRay);
            }
            CopyCounts => self.copied = true,
            WriteRasterList | WriteRayList => self.listed = true,
            SetDirectionalVisible => self.directional = true,
        }
        Ok(())
    }
    pub(crate) fn reveal(&self) -> Checked<()> {
        if !self.initialized {
            return Err(ShadowError::MissingInitialization);
        }
        if !self.balanced {
            return Err(ShadowError::MissingClassification);
        }
        if !self.copied {
            return Err(ShadowError::MissingReduction);
        }
        if !self.listed {
            return Err(ShadowError::MissingList);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "shadow_arguments_tests.rs"]
mod tests;
