//! Proven CPU lifecycle at callback FD6B9B27 and the two independent feedback banks.
//! No submission-driven rotation, no guest renderer context, no address-keyed cache.
#![allow(dead_code)]
use super::frame_contract::{BufferRef, ConstantPublication, PostTuple, PublicationKey, TargetRef};
use crate::startup_reader_chokes::{Lease, Recording};
use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TemporalLifecycleKey {
    pub publication: PublicationKey,
    pub view_identity: u64,
    pub engine_owner: usize,
}

/// The sampled and storage aliases belong to exactly the same allocation/range.
#[derive(Clone)]
pub(crate) struct HistoryImage {
    pub sampled: TargetRef,
    pub storage: TargetRef,
}
impl HistoryImage {
    pub fn validate(&self, key: PublicationKey) -> Result<()> {
        self.sampled.validate(key.device_epoch)?;
        self.storage.validate(key.device_epoch)?;
        ensure!(
            self.sampled.publication == key && self.storage.publication == key,
            "GenerationChanged: temporal bank alias publication"
        );
        ensure!(
            self.sampled.same_range(&self.storage),
            "GenerationChanged: temporal bank alias backing/range"
        );
        ensure!(
            self.sampled
                .facts
                .fact()
                .view_usage
                .contains(ash::vk::ImageUsageFlags::SAMPLED)
                && self
                    .storage
                    .facts
                    .fact()
                    .view_usage
                    .contains(ash::vk::ImageUsageFlags::STORAGE),
            "MissingPublication: temporal sampled/storage effective view usage"
        );
        Ok(())
    }
}

pub(crate) struct TemporalBank {
    pub key: TemporalLifecycleKey,
    pub published: AtomicBool,
    /// Actual owner+1C8/native CPU sequence at this publication. A resize is not proof of0.
    pub sequence_at_publication: u64,
    pub render_extent: [u32; 2],
    pub output_extent: [u32; 2],
    pub scratch: HistoryImage,
    pub render_pair: [HistoryImage; 2],
    pub optional_pair: Option<[HistoryImage; 2]>,
    pub output_pair: [HistoryImage; 2],
    /// Existing first-init/producer owner keeps the initialized ranges and command dependencies.
    /// Allocation alone cannot supply this service.
    pub initialized_owner: Lease,
}
impl TemporalBank {
    pub fn require_published(&self) -> Result<()> {
        ensure!(
            self.published.load(Ordering::Acquire),
            "MissingPublication: temporal bank withdrawn"
        );
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        self.require_published()?;
        ensure!(
            self.key.engine_owner != 0,
            "MissingPublication: temporal owner"
        );
        ensure!(
            self.render_extent
                .into_iter()
                .chain(self.output_extent)
                .all(|n| n != 0),
            "MissingPublication: temporal extent"
        );
        for image in self.images() {
            image.validate(self.key.publication)?;
            for target in [&image.sampled, &image.storage] {
                let f = target.facts.fact();
                let r = f.view_range;
                ensure!(
                    f.mips == 1
                        && f.layers == 1
                        && r.aspect_mask == ash::vk::ImageAspectFlags::COLOR
                        && r.base_mip_level == 0
                        && r.level_count == 1
                        && r.base_array_layer == 0
                        && r.layer_count == 1,
                    "GenerationChanged: temporal factory single-mip/layer whole-resource contract"
                );
            }
        }
        let check =
            |image: &HistoryImage, wh: [u32; 2], format: Option<ash::vk::Format>| -> Result<()> {
                let f = image.sampled.facts.fact();
                ensure!(
                    [f.extent.width, f.extent.height] == wh && f.extent.depth == 1,
                    "GenerationChanged: temporal allocation extent"
                );
                if let Some(format) = format {
                    ensure!(f.view_format == format, "temporal bank format mismatch");
                }
                Ok(())
            };
        check(
            &self.scratch,
            self.render_extent,
            Some(ash::vk::Format::R8G8B8A8_UNORM),
        )?;
        for t in &self.render_pair {
            check(t, self.render_extent, Some(ash::vk::Format::R8_UNORM))?;
        }
        if let Some(pair) = &self.optional_pair {
            for t in pair {
                check(t, self.output_extent, Some(ash::vk::Format::R8_UNORM))?;
            }
        }
        for t in &self.output_pair {
            check(t, self.output_extent, None)?;
        }
        // Two independent history slots must never be aliases of the same native allocation.
        for pair in [&self.render_pair, &self.output_pair]
            .into_iter()
            .chain(self.optional_pair.iter())
        {
            ensure!(
                pair[0].sampled.facts.fact().image != pair[1].sampled.facts.fact().image,
                "temporal history pair aliases the same native image"
            );
        }
        Ok(())
    }
    pub fn images(&self) -> impl Iterator<Item = &HistoryImage> {
        std::iter::once(&self.scratch)
            .chain(self.render_pair.iter())
            .chain(self.optional_pair.iter().flatten())
            .chain(self.output_pair.iter())
    }
    pub fn retain(&self, rec: &mut Recording<'_>) -> Result<()> {
        for image in self.images() {
            (rec.retain)(image.sampled.lease.clone())?;
            (rec.retain)(image.storage.lease.clone())?;
        }
        (rec.retain)(self.initialized_owner.clone())
    }
}

#[derive(Clone)]
pub(crate) struct TemporalFrameState {
    pub bank: Arc<TemporalBank>,
    pub read_index: usize,
    pub write_index: usize,
    pub tuple: PostTuple,
    pub constants_a: ConstantPublication<208>,
    /// Different producer, different immutable slice; never overwrites constants A.
    pub constants_b: Option<ConstantPublication<208>>,
    pub input: TemporalInput176,
    pub normal_sequence_before: u64,
}
impl TemporalFrameState {
    pub fn validate(&self) -> Result<()> {
        self.bank.validate()?;
        self.constants_a.validate()?;
        if let Some(b) = &self.constants_b {
            b.validate()?;
        }
        ensure!(
            self.read_index < 2 && self.write_index < 2 && self.read_index != self.write_index,
            "GenerationChanged: invalid native temporal roles"
        );
        if let Some(b) = &self.constants_b {
            let a = &self.constants_a.slice;
            ensure!(
                a.buffer != b.slice.buffer
                    || a.offset
                        .checked_add(a.range)
                        .is_some_and(|end| end <= b.slice.offset)
                    || b.slice
                        .offset
                        .checked_add(b.slice.range)
                        .is_some_and(|end| end <= a.offset),
                "temporal constants A and B overlap"
            );
        }
        Ok(())
    }
}

/// CPU callback inputs, captured by the version-bound parent hook at the actual event.
/// `exposure_before` is the coherent whole dword; the operation changes only its low byte.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EngineBankEvent {
    pub serial: u64,
    pub exposure_before: u32,
    pub selected_native_owner: Option<TemporalLifecycleKey>,
    pub active_engine_owner: usize,
    pub raw_b3d2140: u8,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BankEventPublication {
    pub rotated: bool,
    pub write_index: usize,
    pub read_index: usize,
}

pub(crate) struct TemporalProducer {
    pub bank: Option<Arc<TemporalBank>>,
    write_index: usize,
    read_index: usize,
    sequence: u64,
    last_event: Option<u64>,
    last_publication: Option<PublicationKey>,
}
impl Default for TemporalProducer {
    fn default() -> Self {
        Self {
            bank: None,
            write_index: 0,
            read_index: 1,
            sequence: 0,
            last_event: None,
            last_publication: None,
        }
    }
}
impl Drop for TemporalProducer {
    fn drop(&mut self) {
        self.withdraw();
    }
}
impl TemporalProducer {
    /// Publish only after the actual root/view factory and initialization owner succeeded.
    /// Failed replacement withdraws old publication; escaped/recorded Arcs retain the old bank.
    pub fn rebuild(&mut self, candidate: Result<Arc<TemporalBank>>) -> Result<()> {
        self.withdraw();
        let bank = candidate?;
        bank.validate()?;
        if let Some(old) = self.last_publication {
            ensure!(
                newer_publication(bank.key.publication, old),
                "GenerationChanged: temporal rebuild reused/stale publication"
            );
        }
        self.last_publication = Some(bank.key.publication);
        self.sequence = bank.sequence_at_publication;
        self.bank = Some(bank);
        self.write_index = 0;
        self.read_index = 1;
        Ok(())
    }
    pub fn withdraw(&mut self) {
        if let Some(bank) = self.bank.take() {
            bank.published.store(false, Ordering::Release);
        }
    }
    pub fn snapshot(&self) -> Result<(Arc<TemporalBank>, usize, usize, u64)> {
        Ok((
            self.bank
                .clone()
                .context("MissingPublication: temporal bank withdrawn")?,
            self.write_index,
            self.read_index,
            self.sequence,
        ))
    }
    /// Gated 0626ABD4 only. Parent MUST apply exposure_index_event first, independently
    /// of any native-history refusal here. Never called by record/submit/retire.
    pub fn engine_event(&mut self, event: EngineBankEvent) -> Result<BankEventPublication> {
        ensure!(
            self.last_event.is_none_or(|old| event.serial > old),
            "GenerationChanged: duplicate/reordered temporal callback event"
        );
        // Consume an actual callback once even if its native owner is inconsistent. Replaying a
        // failed callback later must not invent an extra engine event.
        self.last_event = Some(event.serial);
        if self
            .bank
            .as_ref()
            .is_some_and(|b| b.key.engine_owner == event.active_engine_owner)
            && event.raw_b3d2140 == 0
        {
            ensure!(
                event.selected_native_owner.is_some(),
                "MissingPublication: active native owner callback classification"
            );
        }
        let rotates = event.active_engine_owner != 0
            && event.raw_b3d2140 == 0
            && event.selected_native_owner.is_some();
        if rotates {
            let bank = self
                .bank
                .as_ref()
                .context("MissingPublication: selected native temporal owner bank")?;
            ensure!(
                event.selected_native_owner == Some(bank.key)
                    && event.active_engine_owner == bank.key.engine_owner,
                "GenerationChanged: selected temporal callback owner"
            );
            let old = self.write_index;
            self.write_index = 1 - old;
            self.read_index = old;
        }
        self.last_event = Some(event.serial);
        Ok(BankEventPublication {
            rotated: rotates,
            write_index: self.write_index,
            read_index: self.read_index,
        })
    }
    /// Normal-tail CPU publication after ALL selected normal operations were encoded.
    /// This does not rotate, retire or imply completion. Copy-only never calls this method.
    pub fn normal_tail(
        &mut self,
        key: TemporalLifecycleKey,
        sequence_before: u64,
        modulus: u32,
    ) -> Result<(u32, u64)> {
        ensure!(
            self.bank.as_ref().is_some_and(|b| b.key == key) && self.sequence == sequence_before,
            "GenerationChanged: normal temporal CPU sequence publication"
        );
        self.bank
            .as_ref()
            .context("temporal owner withdrawn")?
            .require_published()?;
        ensure!(
            modulus != 0,
            "MissingPublication: temporal sequence modulus"
        );
        let next = self
            .sequence
            .checked_add(1)
            .context("temporal sequence exhausted")?;
        let value = (self.sequence % u64::from(modulus)) as u32;
        self.sequence = next;
        Ok((value, next))
    }
}

/// Unconditional byte XOR at 0626AB94. Preserve the upper three bytes exactly, even when
/// native history is absent, skipped, generation-mismatched or reports an error.
pub(crate) fn exposure_index_event(before: u32) -> u32 {
    before ^ 1
}
/// Installer uses this byte operation at BF03ABC, not a dword RMW touching its neighbours.
pub(crate) fn exposure_index_byte_event(before: u8) -> u8 {
    before ^ 1
}

fn newer_publication(new: PublicationKey, old: PublicationKey) -> bool {
    new.device_epoch > old.device_epoch
        || (new.device_epoch == old.device_epoch && new.generation > old.generation)
}

/// Exposure persistent feedback bank is independent of TAA and scheduler-indexed 2x2 history.
pub(crate) struct ExposureBank {
    pub key: PublicationKey,
    pub published: AtomicBool,
    pub pair: [BufferRef; 2],
    pub override_one: BufferRef,
    /// Real luminance/histogram/mode5 owner; holds aliases BEFORE roots on CPU destruction.
    pub luminance_owner: Lease,
}
impl ExposureBank {
    pub fn require_published(&self) -> Result<()> {
        ensure!(
            self.published.load(Ordering::Acquire),
            "MissingPublication: exposure bank withdrawn"
        );
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        self.require_published()?;
        for b in self.pair.iter().chain(std::iter::once(&self.override_one)) {
            b.validate(self.key.device_epoch)?;
            ensure!(
                b.publication == self.key && b.length == 16 && b.stride == 16,
                "GenerationChanged: exposure count1 stride16 publication"
            );
        }
        ensure!(
            self.pair[0].facts.fact().buffer != self.pair[1].facts.fact().buffer,
            "exposure feedback pair aliases native buffer"
        );
        Ok(())
    }
    pub fn retain(&self, rec: &mut Recording<'_>) -> Result<()> {
        for b in self.pair.iter().chain(std::iter::once(&self.override_one)) {
            (rec.retain)(b.lease.clone())?;
        }
        (rec.retain)(self.luminance_owner.clone())
    }
}
#[derive(Clone)]
pub(crate) struct ExposureFrameState {
    pub bank: Arc<ExposureBank>,
    pub index_j: u8,
    pub constants: ConstantPublication<240>,
    /// Actual bank+28 summary publication, not an arbitrary initialized image/default.
    pub summary: Option<TargetRef>,
}
impl ExposureFrameState {
    pub fn current(&self) -> Result<&BufferRef> {
        self.bank
            .pair
            .get(usize::from(self.index_j))
            .context("MissingPublication: exposure index is not a bank slot")
    }
    pub fn opposite(&self) -> Result<&BufferRef> {
        self.bank
            .pair
            .get(usize::from(self.index_j ^ 1))
            .context("MissingPublication: exposure complement index")
    }
}
#[derive(Default)]
pub(crate) struct ExposureProducer {
    pub bank: Option<Arc<ExposureBank>>,
    last_publication: Option<PublicationKey>,
}
impl Drop for ExposureProducer {
    fn drop(&mut self) {
        self.shutdown();
    }
}
impl ExposureProducer {
    pub fn rebuild(
        &mut self,
        preserve_persistent: bool,
        candidate: impl FnOnce() -> Result<Arc<ExposureBank>>,
    ) -> Result<()> {
        // E3BDD41!=0 destroys pyramid levels outside this owner but preserves this tail.
        if preserve_persistent {
            return self
                .bank
                .as_ref()
                .context("MissingPublication: exposure preserve after shutdown")?
                .require_published();
        }
        self.shutdown();
        let bank = candidate()?;
        bank.validate()?;
        ensure!(
            self.last_publication
                .is_none_or(|old| newer_publication(bank.key, old)),
            "GenerationChanged: exposure rebuild reused/stale publication"
        );
        self.last_publication = Some(bank.key);
        self.bank = Some(bank);
        Ok(())
    }
    /// Immediate shutdown callback 064B0930 -> 03865290(0): unconditional tail withdrawal.
    pub fn shutdown(&mut self) {
        if let Some(bank) = self.bank.take() {
            bank.published.store(false, Ordering::Release);
        }
    }
}

/// 176-byte copied record, plus the exact source generation of every non-padding field.
/// Native state never dereferences these guest integers as Vulkan handles.
#[derive(Clone)]
pub(crate) struct TemporalInput176 {
    bytes: [u8; 176],
    pub provenance: Vec<InputOrigin>,
    pub retained: Vec<Lease>,
    /// Original copied-field origins remain intact; known native mutations are separate evidence.
    pub mutations: Vec<InputMutation>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InputMutation {
    /// Proven ordered delta/reset region062EAEC5..062EAF43, byte+3D only.
    EffectiveHistoryReset { before: u8, after: u8 },
}
#[derive(Clone, Debug)]
pub(crate) struct InputOrigin {
    pub offset: usize,
    pub length: usize,
    pub source_site: u32,
    pub generation: PublicationKey,
}
impl TemporalInput176 {
    pub const FIELD_RANGES: [(usize, usize); 22] = [
        (0, 8),
        (8, 8),
        (16, 8),
        (24, 8),
        (32, 8),
        (40, 8),
        (48, 8),
        (56, 4),
        (60, 1),
        (61, 1),
        (62, 1),
        (64, 8),
        (72, 4),
        (80, 16),
        (96, 1),
        (104, 8),
        (112, 8),
        (120, 8),
        (128, 8),
        (136, 8),
        (144, 8),
        (152, 8),
    ];
    /// Use the original caller's exact copy span, not size_of of a padded Rust struct.
    /// A4..AF/3F/4C..4F/61..67 remain the recovered zero padding.
    pub fn capture(
        bytes: [u8; 176],
        provenance: Vec<InputOrigin>,
        retained: Vec<Lease>,
    ) -> Result<Self> {
        let mut required = Self::FIELD_RANGES.to_vec();
        required.push((160, 4));
        ensure!(
            provenance.len() == required.len(),
            "MissingPublication: temporal input field provenance"
        );
        for (off, len) in required {
            ensure!(
                provenance
                    .iter()
                    .filter(|p| p.offset == off && p.length == len && p.source_site != 0)
                    .count()
                    == 1,
                "MissingPublication: temporal input+{off:x} provenance"
            );
        }
        for r in [63..64, 76..80, 97..104, 164..176] {
            ensure!(
                bytes[r].iter().all(|b| *b == 0),
                "temporal copied input padding changed"
            );
        }
        Ok(Self {
            bytes,
            provenance,
            retained,
            mutations: Vec::new(),
        })
    }
    pub fn bytes(&self) -> &[u8; 176] {
        &self.bytes
    }
    pub fn byte(&self, offset: usize) -> u8 {
        self.bytes[offset]
    }
    pub fn f32(&self, offset: usize) -> f32 {
        f32::from_le_bytes(
            self.bytes[offset..offset + 4]
                .try_into()
                .expect("fixed temporal input field"),
        )
    }
    /// Only the proven reset lane of block A. Other record-time constant producers still must
    /// supply their real values; preserving bytes is not a replacement for those producers.
    /// Returns the owner+A0 publication; offset68 (+120 integer-history flag) is untouched.
    pub fn apply_history_reset_to_a(
        &mut self,
        a: &mut [u8; 208],
        previous_scale: f32,
        threshold: f32,
    ) -> f32 {
        let reset = self.effective_history_reset(previous_scale, threshold);
        if reset != self.bytes[0x3d] {
            self.mutations.push(InputMutation::EffectiveHistoryReset {
                before: self.bytes[0x3d],
                after: reset,
            });
        }
        self.bytes[0x3d] = reset;
        a[0x64..0x68].copy_from_slice(&u32::from(reset).to_le_bytes());
        self.f32(0x48)
    }

    pub fn effective_history_reset(&self, previous_scale: f32, threshold: f32) -> u8 {
        let raw = self.byte(0x3d);
        let x = self.f32(0x48);
        let previous = if raw != 0 { x } else { previous_scale };
        // Ordered comparison: NaN must not become a reset by rewriting this as <= / negation.
        if (previous - x).abs() > threshold {
            1
        } else {
            raw
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExposureBranch {
    Automatic { recipe: usize },
    ExplicitLate,
    ExplicitPhase36,
}
pub(crate) fn exposure_branch(view_210: f32, native_mode: u32, phase36: bool) -> ExposureBranch {
    if view_210 > 0.0 {
        if phase36 {
            ExposureBranch::ExplicitPhase36
        } else {
            ExposureBranch::ExplicitLate
        }
    } else {
        ExposureBranch::Automatic {
            recipe: if native_mode < 2 || native_mode == 6 {
                15
            } else {
                16
            },
        }
    }
}
