//! Copy-at-publish into the existing frame-owned S3 ring. No registry and no
//! title descriptor/heap data. BindTables publication is explicit and atomic.
use super::super::interface::{FrameIdentity, NumericLightN1, PreparedLightBatch, SelectedPass};
use super::super::stage_transform::{NumericVisibility, preflight_numeric_readers};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::bind_tables::table::{TexelView, TransientConst};
use sv_prim::bind_tables::{BindTables, Bound, FrameRing, RingSlice, Route, SlotClass};

/// Real retained native numeric allocation, not an empty-source substitute.
/// The acquisition boundary proves its exposed prefix is initialized and immutable.
pub(crate) struct ExistingNumeric {
    frame: FrameIdentity,
    slice: RingSlice,
}
impl ExistingNumeric {
    /// # Safety
    /// `slice` is the actual existing numerical producer allocation; its entire
    /// exposed range is initialized N1 content and remains immutable through the
    /// consumer completion. No allocation, zero-fill or fabricated record here.
    pub(crate) unsafe fn acquire(frame: FrameIdentity, slice: RingSlice, initialized_bytes: u64) -> Result<Self> {
        ensure!(frame.publication != 0 && frame.selected_scene_row != 0, "missing numeric source frame");
        ensure!(slice.buffer != vk::Buffer::null() && slice.range >= 512
            && slice.range <= 384 * 512 && slice.range % 512 == 0
            && initialized_bytes >= slice.range && slice.offset.checked_add(slice.range).is_some(),
            "existing numerical binding exceeds actual initialized N1 prefix");
        Ok(Self { frame, slice })
    }
}

pub(crate) struct LightUploads {
    pub frame: FrameIdentity,
    readers: Vec<(
        String,
        u64,
        u16,
        u16,
        Vec<super::super::interface::StageIdentity>,
    )>,
    pub numeric: Option<RingSlice>,
    /// The copied source prefix is0x1002. Native typed R16G16_UINT view needs a
    /// full last texel: two private zero padding bytes complete0x1004; neither
    /// selected footer reader consumes its Y lane.
    pub bins: RingSlice,
    pub flags_a: RingSlice,
    pub flags_b: RingSlice,
    pub proxies: [Option<RingSlice>; 4],
}
fn numeric_bytes(records: &[NumericLightN1]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(records.len() * 512);
    for r in records {
        for word in r
            .words_00_2f
            .iter()
            .copied()
            .chain([r.scalar_30_u8])
            .chain(r.words_34_4b)
            .chain([r.scalar_4c_u8])
            .chain(r.words_50_5f)
            .chain([r.scalar_60_u8])
            .chain(r.words_64_1ff)
        {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
    }
    bytes
}
fn selected_equal(a: &SelectedPass, b: &SelectedPass) -> bool {
    a.effect == b.effect
        && a.mounted_publication == b.mounted_publication
        && a.selector == b.selector
        && a.variation == b.variation
        && a.stages == b.stages
}
/// Must run after complete selected pipeline/resource admission. Ring pages
/// already referenced by commands must never be rewound on a later error.
pub(crate) fn upload<R, T>(
    ring: &mut FrameRing,
    batch: &PreparedLightBatch<R, T>,
    actual_bound_readers: &[SelectedPass],
    visibility: NumericVisibility,
) -> Result<LightUploads> {
    ensure!(
        batch.numeric.len() == batch.resources.len()
            && batch.numeric.len() == batch.title_light_ids.len(),
        "numeric/resources/sorted-light namespace lengths differ"
    );
    ensure!(
        batch.consumer_manifest.len() == actual_bound_readers.len()
            && batch
                .consumer_manifest
                .iter()
                .zip(actual_bound_readers)
                .all(|(a, b)| selected_equal(a, b)),
        "CPU batch reader manifest is not the frozen complete frame reader set"
    );
    preflight_numeric_readers(visibility, actual_bound_readers)?;
    super::validate_upload_contract(
        batch.numeric.len(),
        (batch.numeric.len() * 512) as u64,
        0x1002,
        0x30,
        0x30,
    )?;
    let bytes = numeric_bytes(&batch.numeric);
    let numeric = if bytes.is_empty() {
        None
    } else {
        Some(ring.write(&bytes, bytes.len() as u64)?)
    };
    let bins = ring.write(batch.depth_bins_and_footer.as_ref(), 0x1004)?;
    let words = |flags: &[u32]| {
        flags
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<_>>()
    };
    let flags_a = ring.write(&words(&batch.flags_a), 0x30)?;
    let flags_b = ring.write(&words(&batch.flags_b), 0x30)?;
    let mut proxies = [None, None, None, None];
    for (source, destination) in batch.proxies.iter().zip(&mut proxies) {
        if !source.is_empty() {
            let bytes = source
                .iter()
                .flat_map(|r| r.words.iter().flat_map(|x| x.to_le_bytes()))
                .collect::<Vec<_>>();
            ensure!(
                bytes.len() == source.len() * 136,
                "proxy ABI stride changed"
            );
            *destination = Some(ring.write(&bytes, bytes.len() as u64)?);
        }
    }
    Ok(LightUploads {
        frame: batch.frame,
        readers: actual_bound_readers
            .iter()
            .map(|r| {
                (
                    r.effect.clone(),
                    r.mounted_publication,
                    r.selector,
                    r.variation,
                    r.stages.clone(),
                )
            })
            .collect(),
        numeric,
        bins,
        flags_a,
        flags_b,
        proxies,
    })
}

/// IDs/classes/routes are taken from the frame's actual semantic registration,
/// including C036AA8/C036AAC, not invented constant slot numbers.
#[derive(Clone, Copy)]
pub(crate) struct PublishSlot {
    pub route: Route,
    pub class: SlotClass,
    pub id: u16,
}
pub(crate) struct LightPublishSlots {
    pub numeric: PublishSlot,
    pub bins: PublishSlot,
    pub flags_a: PublishSlot,
    pub flags_b: PublishSlot,
}
fn bound(slice: &RingSlice, stride: u32, format: Option<vk::Format>) -> Bound {
    Bound::Transient(Arc::new(TransientConst {
        slice: sv_prim::bind_tables::table::TransientSlice::Ring(slice.clone()),
        vec4: (slice.range / 16) as u32,
        bytes: slice.range as u32,
        generation: slice.generation,
        view: Some(TexelView { stride, format }),
    }))
}
impl LightUploads {
    pub(crate) fn retain_empty_numeric(&mut self, source_count: usize, existing: ExistingNumeric) -> Result<()> {
        ensure!(source_count == 0 && self.numeric.is_none(), "existing numeric owner is only for empty source");
        ensure!(existing.frame == self.frame, "foreign existing numeric source frame");
        self.numeric = Some(existing.slice);
        Ok(())
    }

    /// Shared publication requires the ACTUAL complete bound-reader set again;
    /// a private upload does not grant permission to replace a common slot.
    pub(crate) fn publish_shared(
        &self,
        tables: &mut BindTables,
        slots: LightPublishSlots,
        actual_bound_readers: &[SelectedPass],
        actual_footer_readers: &[SelectedPass],
    ) -> Result<()> {
        ensure!(
            self.numeric.is_none() || !actual_bound_readers.is_empty(),
            "shared N1 publication needs a nonempty closed bound-reader manifest"
        );
        preflight_numeric_readers(NumericVisibility::SharedRoot, actual_bound_readers)?;
        super::super::stage_transform::preflight_footer_readers(actual_footer_readers)?;
        ensure!(
            self.readers.len() == actual_bound_readers.len()
                && self
                    .readers
                    .iter()
                    .zip(actual_bound_readers)
                    .all(|(a, b)| a.0 == b.effect
                        && a.1 == b.mounted_publication
                        && a.2 == b.selector
                        && a.3 == b.variation
                        && a.4 == b.stages),
            "bound reader set changed since N1 preparation"
        );
        let values = [
            (
                slots.numeric,
                self.numeric.as_ref().map(|s| bound(s, 512, None)),
            ),
            (
                slots.bins,
                Some(bound(&self.bins, 4, Some(vk::Format::R16G16_UINT))),
            ),
            (
                slots.flags_a,
                Some(bound(&self.flags_a, 4, Some(vk::Format::R32_UINT))),
            ),
            (
                slots.flags_b,
                Some(bound(&self.flags_b, 4, Some(vk::Format::R32_UINT))),
            ),
        ];
        // Preflight every target domain and id first. `bind` can then only fail
        // for the same bounds; it has no allocation or external callbacks.
        for (index, (slot, _)) in values.iter().enumerate() {
            ensure!(
                slot.id != 0 && usize::from(slot.id >> 2) < slot.class.slots(),
                "semantic bind id out of native table bounds"
            );
            ensure!(
                values[..index]
                    .iter()
                    .all(|(other, _)| other.route != slot.route
                        || other.class != slot.class
                        || (other.id >> 2) != (slot.id >> 2)),
                "lighting publications alias one bind-table cell"
            );
            tables
                .domains_mut(slot.route)
                .context("source-selected bind domain absent")?;
        }
        for (slot, value) in values {
            if let Some(value) = value {
                tables.bind(slot.route, slot.class, slot.id, value)?;
            } // Empty source leaves the existing numeric binding intact; never Null.

        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn serialize_n1_keeps_numeric34_and_independent_scalar30() {
        let mut r = NumericLightN1 {
            words_00_2f: [0; 12],
            scalar_30_u8: 219,
            words_34_4b: [0; 6],
            scalar_4c_u8: 37,
            words_50_5f: [0; 4],
            scalar_60_u8: 91,
            words_64_1ff: [0; 103],
        };
        r.words_34_4b[0] = 0x1234abcd;
        let bytes = numeric_bytes(&[r]);
        assert_eq!(bytes.len(), 512);
        assert_eq!(&bytes[0x30..0x34], &219u32.to_le_bytes());
        assert_eq!(&bytes[0x34..0x38], &0x1234abcdu32.to_le_bytes());
        assert_eq!(&bytes[0x4c..0x50], &37u32.to_le_bytes());
        assert_eq!(&bytes[0x60..0x64], &91u32.to_le_bytes());
    }
}