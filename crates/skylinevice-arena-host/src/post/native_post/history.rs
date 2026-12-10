//! Persistent TAA2 banks. CPU roles, recording and GPU visibility are independent.
//!
//! The installer must serialize access to one `TemporalHistory` and keep work
//! leases in the native command/submission owner through last GPU use. No stock
//! fence is implied by owner teardown, frame-bank rotation or a successful submit.

use std::fmt;
use std::marker::PhantomData;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(1);

/// Opaque replacement identity, scoped to one `TemporalHistory` instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HistoryGeneration {
    instance: u64,
    sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HistoryConfig {
    /// Guest owner identity, compared to the loaded `ActiveReconstructionOwner`.
    pub(crate) owner: NonZeroUsize,
    pub(crate) device_epoch: u64,
    pub(crate) render_extent: [u32; 2],
    pub(crate) output_extent: [u32; 2],
    /// Owner dword `+15C != 0`.
    pub(crate) optional_output_r8: bool,
}

/// Each `T` owns the backing and all views/descriptor leases used for its role.
/// The caller supplies correctly formatted, non-aliasing allocations; in particular
/// replacement must not reuse backing still leased by any previous generation.
pub(crate) struct HistoryResources<T> {
    pub(crate) render_r8: [T; 2],
    pub(crate) optional_output_r8: Option<[T; 2]>,
    /// Separately formatted output history, including its sampled view.
    pub(crate) main_output: [T; 2],
}

pub(crate) struct HistorySlotRef<'a, T> {
    pub(crate) render_r8: &'a T,
    pub(crate) optional_output_r8: Option<&'a T>,
    pub(crate) main_output: &'a T,
}

struct HistorySlot<T> {
    render_r8: T,
    optional_output_r8: Option<T>,
    main_output: T,
    pin: Arc<()>,
}

impl<T> HistorySlot<T> {
    fn resources(&self) -> HistorySlotRef<'_, T> {
        HistorySlotRef {
            render_r8: &self.render_r8,
            optional_output_r8: self.optional_output_r8.as_ref(),
            main_output: &self.main_output,
        }
    }
}

struct HistoryBank<T> {
    generation: HistoryGeneration,
    config: HistoryConfig,
    slots: [HistorySlot<T>; 2],
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Content {
    Invalid,
    Writing,
    Visible,
}

struct Current<T> {
    bank: Arc<HistoryBank<T>>,
    write: usize,
    read: usize,
    content: [Content; 2],
    sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HistoryError {
    NotCurrent,
    OptionalPairMismatch,
    GenerationExhausted,
    PreviousNotVisible,
    WriteSlotBusy,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotCurrent => "TAA2 history owner generation is not current",
            Self::OptionalPairMismatch => {
                "TAA2 history optional output pair does not match owner +15C"
            }
            Self::GenerationExhausted => "TAA2 history owner generation exhausted",
            Self::PreviousNotVisible => "TAA2 previous history is not GPU-visible",
            Self::WriteSlotBusy => "TAA2 write slot is still in use",
        })
    }
}

impl std::error::Error for HistoryError {}

/// Inputs observed at the frame-bank update, not at post recording or queue submit.
#[derive(Clone, Copy)]
pub(crate) struct FrameBankUpdate0626Ab70 {
    /// The generation bound to the selected native TAA2 recorder, if any.
    pub(crate) selected_native_taa2: Option<HistoryGeneration>,
    /// `B3D2138`, loaded at `0626ABA2` and null-tested at `0626ABC3`.
    pub(crate) active_owner: Option<NonZeroUsize>,
    /// Raw byte tested against zero at `0626ABC8`.
    pub(crate) copy_flag_b3d2140: u8,
}

#[derive(Clone, Copy)]
pub(crate) enum PreviousHistory {
    Sample,
    /// The selected producer branch must replace **every** previous-slot read
    /// with a proved alternative, including the render R8 read in recipe 6.
    /// This is not a request for the bank to invent a fallback.
    ProvedFallback,
}

/// Normal-tail CPU publication: `value` to `+1B4+4*idx`, then `next_sequence`
/// to `+1C8` if the integration mirrors the owner qword to guest memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SequencePublication {
    pub(crate) scheduler_index: usize,
    pub(crate) value: u32,
    pub(crate) next_sequence: u64,
}

/// Caller attestation from the native work owner, not a synthetic fence value.
#[derive(Clone, Copy)]
pub(crate) enum NativeHistoryCompletion {
    /// The submitted work no longer uses either slot; all history destinations
    /// were written and made visible to subsequent native consumers.
    WritesVisible,
    /// The work no longer uses either slot, but produced no usable history.
    QuiescedWithoutValidWrites,
}

/// Coherent sampled-main-output lease: vslot 6, or the source of the vslot 16
/// (`062ED320`) previous-history -> output operation. The output destination
/// is owned separately, not by the history bank. Retain the lease through GPU use.
#[must_use]
pub(crate) struct PreviousOutput<T> {
    bank: Arc<HistoryBank<T>>,
    read: usize,
    _pin: Arc<()>,
}

impl<T> PreviousOutput<T> {
    pub(crate) fn config(&self) -> HistoryConfig {
        self.bank.config
    }

    pub(crate) fn generation(&self) -> HistoryGeneration {
        self.bank.generation
    }

    pub(crate) fn source(&self) -> &T {
        &self.bank.slots[self.read].main_output
    }
}

pub(crate) struct Recording;
pub(crate) struct Recorded;
pub(crate) struct Submitted;

/// Capture of a normal recorder's bank and both roles. Retain the whole token
/// (not just raw handles or copies of `T`) through record, submit and retirement.
/// Dropping an unfinished token never makes the active destination reusable.
#[must_use]
pub(crate) struct HistoryWrite<T, Stage> {
    bank: Arc<HistoryBank<T>>,
    write: usize,
    read: Option<usize>,
    _write_pin: Arc<()>,
    _read_pin: Option<Arc<()>>,
    stage: PhantomData<Stage>,
}

impl<T, Stage> HistoryWrite<T, Stage> {
    fn into_stage<Next>(self) -> HistoryWrite<T, Next> {
        HistoryWrite {
            bank: self.bank,
            write: self.write,
            read: self.read,
            _write_pin: self._write_pin,
            _read_pin: self._read_pin,
            stage: PhantomData,
        }
    }
}

impl<T, Stage> fmt::Debug for HistoryWrite<T, Stage> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HistoryWrite")
            .field("generation", &self.bank.generation)
            .field("write", &self.write)
            .field("read", &self.read)
            .finish_non_exhaustive()
    }
}

impl<T> HistoryWrite<T, Recording> {
    pub(crate) fn config(&self) -> HistoryConfig {
        self.bank.config
    }

    pub(crate) fn destination(&self) -> HistorySlotRef<'_, T> {
        self.bank.slots[self.write].resources()
    }

    pub(crate) fn previous(&self) -> Option<HistorySlotRef<'_, T>> {
        self.read.map(|slot| self.bank.slots[slot].resources())
    }
}

impl<T> HistoryWrite<T, Recorded> {
    /// Call only after native submission accepts the recorded work, then retain
    /// this token in the submission owner until actual GPU completion. This
    /// changes neither the CPU roles nor the contents' visibility.
    pub(crate) fn submission_accepted(self) -> HistoryWrite<T, Submitted> {
        self.into_stage()
    }
}

pub(crate) struct TemporalHistory<T> {
    instance: u64,
    generation: u64,
    current: Option<Current<T>>,
}

impl<T> Default for TemporalHistory<T> {
    fn default() -> Self {
        Self {
            // Exhaustion creates an inert owner; replace returns GenerationExhausted.
            instance: NEXT_INSTANCE
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                .unwrap_or(0),
            generation: 0,
            current: None,
        }
    }
}

impl<T> TemporalHistory<T> {
    /// Install a complete fresh bank at init/reconfigure/resize/reload. Old
    /// snapshots remain valid leases, but cannot resolve or publish to the new owner.
    pub(crate) fn replace(
        &mut self,
        config: HistoryConfig,
        resources: HistoryResources<T>,
        initial_sequence: u64,
    ) -> Result<HistoryGeneration, HistoryError> {
        if self.instance == 0 {
            return Err(HistoryError::GenerationExhausted);
        }
        if config.optional_output_r8 != resources.optional_output_r8.is_some() {
            return Err(HistoryError::OptionalPairMismatch);
        }
        let next = self
            .generation
            .checked_add(1)
            .ok_or(HistoryError::GenerationExhausted)?;
        let generation = HistoryGeneration {
            instance: self.instance,
            sequence: next,
        };
        let [r0, r1] = resources.render_r8;
        let [o0, o1] = resources
            .optional_output_r8
            .map_or([None, None], |[a, b]| [Some(a), Some(b)]);
        let [m0, m1] = resources.main_output;
        let slots =
            [(r0, o0, m0), (r1, o1, m1)].map(|(render_r8, optional_output_r8, main_output)| {
                HistorySlot {
                    render_r8,
                    optional_output_r8,
                    main_output,
                    pin: Arc::new(()),
                }
            });
        self.current = Some(Current {
            bank: Arc::new(HistoryBank {
                generation,
                config,
                slots,
            }),
            // Init writes word 0x0100 at +1D0.
            write: 0,
            read: 1,
            content: [Content::Invalid; 2],
            sequence: initial_sequence,
        });
        self.generation = next;
        Ok(generation)
    }

    /// Withdraw lookup at the engine's release/removal boundary, not a GPU fence.
    pub(crate) fn retire(&mut self, generation: HistoryGeneration) -> bool {
        if self.current(generation).is_err() {
            return false;
        }
        self.current = None;
        true
    }

    /// The `0626ABD4` dispatch of vtable `+88`, specialized to the selected
    /// native TAA2 slot 17 (`062ED4E0`). Repeat on every eligible engine call.
    pub(crate) fn on_frame_bank_update_0626ab70(&mut self, event: FrameBankUpdate0626Ab70) -> bool {
        let Some(current) = self.current.as_mut() else {
            return false;
        };
        if event.copy_flag_b3d2140 != 0
            || event.active_owner != Some(current.bank.config.owner)
            || event.selected_native_taa2 != Some(current.bank.generation)
        {
            return false;
        }
        let old_write = current.write;
        current.write = 1 - old_write;
        current.read = old_write;
        true
    }

    /// CPU role indices (write, read); not a resource lookup or visibility proof.
    pub(crate) fn roles(
        &self,
        generation: HistoryGeneration,
    ) -> Result<(usize, usize), HistoryError> {
        let current = self.current(generation)?;
        Ok((current.write, current.read))
    }

    /// A read-only lease. Copying out never changes roles, history or sequence.
    pub(crate) fn previous_output(
        &self,
        generation: HistoryGeneration,
    ) -> Result<PreviousOutput<T>, HistoryError> {
        let current = self.current(generation)?;
        let read = current.read;
        if current.content[read] != Content::Visible {
            return Err(HistoryError::PreviousNotVisible);
        }
        Ok(PreviousOutput {
            bank: Arc::clone(&current.bank),
            read,
            _pin: Arc::clone(&current.bank.slots[read].pin),
        })
    }

    pub(crate) fn begin_normal(
        &mut self,
        generation: HistoryGeneration,
        previous: PreviousHistory,
    ) -> Result<HistoryWrite<T, Recording>, HistoryError> {
        let current = self
            .current
            .as_mut()
            .filter(|c| c.bank.generation == generation)
            .ok_or(HistoryError::NotCurrent)?;
        let write = current.write;
        let write_pin = &current.bank.slots[write].pin;
        // Pins can only be acquired through serialized lookup. A retained read
        // blocks overwrite even after its source write has completed.
        if current.content[write] == Content::Writing || Arc::strong_count(write_pin) != 1 {
            return Err(HistoryError::WriteSlotBusy);
        }
        let read = match previous {
            PreviousHistory::Sample if current.content[current.read] == Content::Visible => {
                Some(current.read)
            }
            PreviousHistory::Sample => return Err(HistoryError::PreviousNotVisible),
            PreviousHistory::ProvedFallback => None,
        };
        current.content[write] = Content::Writing;
        Ok(HistoryWrite {
            bank: Arc::clone(&current.bank),
            write,
            read,
            _write_pin: Arc::clone(write_pin),
            _read_pin: read.map(|slot| Arc::clone(&current.bank.slots[slot].pin)),
            stage: PhantomData,
        })
    }

    /// Call at the successful normal recorder tail (not after copy or submit).
    /// Use the scheduler index selected from +58/+5C and actual divisor +1C0.
    /// A withdrawn bank returns the original lease. Discard its command
    /// recording before dropping that lease; never submit it.
    pub(crate) fn recorded_normal(
        &mut self,
        work: HistoryWrite<T, Recording>,
        scheduler_index: usize,
        sequence_modulus: NonZeroU32,
    ) -> Result<(HistoryWrite<T, Recorded>, SequencePublication), HistoryWrite<T, Recording>> {
        let Some(current) = self.current_for(&work) else {
            return Err(work);
        };
        let value = (current.sequence % u64::from(sequence_modulus.get())) as u32;
        current.sequence = current.sequence.wrapping_add(1);
        Ok((
            work.into_stage(),
            SequencePublication {
                scheduler_index,
                value,
                next_sequence: current.sequence,
            },
        ))
    }

    /// Abort a failed recording only after its commands have been discarded.
    pub(crate) fn discard_recording(&mut self, work: HistoryWrite<T, Recording>) -> bool {
        self.finish(work, Content::Invalid)
    }

    /// Discard a recorded job known not to be submitted, e.g. a rejected submit.
    /// The earlier CPU recorder-tail sequence publication is not rolled back.
    pub(crate) fn discard_unsubmitted(&mut self, work: HistoryWrite<T, Recorded>) -> bool {
        self.finish(work, Content::Invalid)
    }

    /// Release a submission's read/write pins after real native completion.
    /// Returns false for a withdrawn bank; the token is still consumed. An
    /// accepted or ordered submit alone is not a completion receipt. This API
    /// conservatively waits rather than admitting consumer-specific queue proofs.
    pub(crate) fn finish_submission(
        &mut self,
        work: HistoryWrite<T, Submitted>,
        completion: NativeHistoryCompletion,
    ) -> bool {
        self.finish(
            work,
            match completion {
                NativeHistoryCompletion::WritesVisible => Content::Visible,
                NativeHistoryCompletion::QuiescedWithoutValidWrites => Content::Invalid,
            },
        )
    }

    fn current(&self, generation: HistoryGeneration) -> Result<&Current<T>, HistoryError> {
        self.current
            .as_ref()
            .filter(|c| c.bank.generation == generation)
            .ok_or(HistoryError::NotCurrent)
    }

    fn current_for<Stage>(&mut self, work: &HistoryWrite<T, Stage>) -> Option<&mut Current<T>> {
        self.current
            .as_mut()
            .filter(|current| Arc::ptr_eq(&current.bank, &work.bank))
    }

    fn finish<Stage>(&mut self, work: HistoryWrite<T, Stage>, content: Content) -> bool {
        let Some(current) = self.current_for(&work) else {
            return false;
        };
        current.content[work.write] = content;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(width: u32, device_epoch: u64, optional: bool) -> HistoryConfig {
        HistoryConfig {
            owner: NonZeroUsize::new(0x1234).unwrap(),
            device_epoch,
            render_extent: [width, 720],
            output_extent: [1920, 1080],
            optional_output_r8: optional,
        }
    }

    fn bank<T>(make: impl Fn(u8) -> T, optional: bool) -> HistoryResources<T> {
        HistoryResources {
            render_r8: [make(10), make(11)],
            optional_output_r8: optional.then(|| [make(20), make(21)]),
            main_output: [make(30), make(31)],
        }
    }

    fn event(generation: HistoryGeneration) -> FrameBankUpdate0626Ab70 {
        FrameBankUpdate0626Ab70 {
            selected_native_taa2: Some(generation),
            active_owner: Some(config(1280, 1, false).owner),
            copy_flag_b3d2140: 0,
        }
    }

    fn record<T>(
        state: &mut TemporalHistory<T>,
        generation: HistoryGeneration,
        previous: PreviousHistory,
    ) -> HistoryWrite<T, Recorded> {
        let write = state.begin_normal(generation, previous).unwrap();
        state
            .recorded_normal(write, 2, NonZeroU32::new(3).unwrap())
            .unwrap()
            .0
    }

    #[test]
    fn reconstructed_owner_cannot_accept_a_previous_instances_identity() {
        let mut old = TemporalHistory::default();
        let old_generation = old
            .replace(config(1280, 1, false), bank(|n| n, false), 0)
            .unwrap();
        let mut replacement = TemporalHistory::default();
        let new_generation = replacement
            .replace(config(1280, 1, false), bank(|n| n, false), 0)
            .unwrap();
        assert_ne!(old_generation, new_generation);
        assert!(!replacement.retire(old_generation));
        assert!(!replacement.on_frame_bank_update_0626ab70(event(old_generation)));
        assert_eq!(replacement.roles(new_generation).unwrap(), (0, 1));
        assert!(matches!(
            replacement.begin_normal(old_generation, PreviousHistory::ProvedFallback),
            Err(HistoryError::NotCurrent)
        ));
    }

    #[test]
    fn frame_bank_call_is_gated_and_rotates_on_every_eligible_invocation() {
        let mut state = TemporalHistory::default();
        let generation = state
            .replace(config(1280, 1, false), bank(|n| n, false), 0)
            .unwrap();
        let eligible = event(generation);
        assert_eq!(state.roles(generation).unwrap(), (0, 1));
        for skipped in [
            FrameBankUpdate0626Ab70 {
                selected_native_taa2: None,
                ..eligible
            },
            FrameBankUpdate0626Ab70 {
                active_owner: None,
                ..eligible
            },
            FrameBankUpdate0626Ab70 {
                active_owner: NonZeroUsize::new(0x5678),
                ..eligible
            },
            FrameBankUpdate0626Ab70 {
                copy_flag_b3d2140: 2,
                ..eligible
            },
        ] {
            assert!(!state.on_frame_bank_update_0626ab70(skipped));
            assert_eq!(state.roles(generation).unwrap(), (0, 1));
        }
        assert!(state.on_frame_bank_update_0626ab70(eligible));
        assert_eq!(state.roles(generation).unwrap(), (1, 0));
        assert!(state.on_frame_bank_update_0626ab70(eligible));
        assert_eq!(state.roles(generation).unwrap(), (0, 1));
    }

    #[test]
    fn submission_does_not_rotate_and_only_visibility_exposes_the_new_read() {
        let mut state = TemporalHistory::default();
        let generation = state
            .replace(config(1280, 1, true), bank(|n| n, true), 8)
            .unwrap();
        assert!(matches!(
            state.begin_normal(generation, PreviousHistory::Sample),
            Err(HistoryError::PreviousNotVisible)
        ));
        let write = state
            .begin_normal(generation, PreviousHistory::ProvedFallback)
            .unwrap();
        assert!(write.previous().is_none());
        assert_eq!(*write.destination().render_r8, 10);
        assert_eq!(write.destination().optional_output_r8, Some(&20));
        assert_eq!(*write.destination().main_output, 30);
        let (recorded, publication) = state
            .recorded_normal(write, 2, NonZeroU32::new(3).unwrap())
            .unwrap();
        assert_eq!(
            publication,
            SequencePublication {
                scheduler_index: 2,
                value: 2,
                next_sequence: 9
            }
        );
        let submitted = recorded.submission_accepted();
        assert_eq!(state.roles(generation).unwrap(), (0, 1));
        assert!(matches!(
            state.begin_normal(generation, PreviousHistory::ProvedFallback),
            Err(HistoryError::WriteSlotBusy)
        ));
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        assert!(matches!(
            state.previous_output(generation),
            Err(HistoryError::PreviousNotVisible)
        ));
        assert!(state.finish_submission(submitted, NativeHistoryCompletion::WritesVisible));
        assert_eq!(*state.previous_output(generation).unwrap().source(), 30);
        let next = state
            .begin_normal(generation, PreviousHistory::Sample)
            .unwrap();
        assert_eq!(*next.previous().unwrap().render_r8, 10);
        assert_eq!(next.previous().unwrap().optional_output_r8, Some(&20));
        assert_eq!(*next.destination().main_output, 31);
        assert!(state.discard_recording(next));
    }

    #[test]
    fn previous_to_output_copy_does_not_feed_back_and_leases_block_reuse() {
        let mut state = TemporalHistory::default();
        let generation = state
            .replace(config(1280, 1, false), bank(|n| n, false), 0)
            .unwrap();
        let submitted =
            record(&mut state, generation, PreviousHistory::ProvedFallback).submission_accepted();
        assert!(state.finish_submission(submitted, NativeHistoryCompletion::WritesVisible));
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        // 062ED320 records this source -> the separately owned destination.
        let copy = state.previous_output(generation).unwrap();
        assert_eq!(*copy.source(), 30);
        assert_eq!(state.roles(generation).unwrap(), (1, 0));
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        assert_eq!(*copy.source(), 30);
        assert!(matches!(
            state.begin_normal(generation, PreviousHistory::ProvedFallback),
            Err(HistoryError::WriteSlotBusy)
        ));
        drop(copy);
        let write = state
            .begin_normal(generation, PreviousHistory::ProvedFallback)
            .unwrap();
        let (next, publication) = state
            .recorded_normal(write, 3, NonZeroU32::new(3).unwrap())
            .unwrap();
        assert_eq!(
            publication,
            SequencePublication {
                scheduler_index: 3,
                value: 1,
                next_sequence: 2
            }
        );
        assert!(state.discard_unsubmitted(next));
    }

    #[test]
    fn normal_consumer_pins_previous_slot_until_its_own_gpu_completion() {
        let mut state = TemporalHistory::default();
        let generation = state
            .replace(config(1280, 1, false), bank(|n| n, false), 0)
            .unwrap();
        let first =
            record(&mut state, generation, PreviousHistory::ProvedFallback).submission_accepted();
        assert!(state.finish_submission(first, NativeHistoryCompletion::WritesVisible));
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        let second = record(&mut state, generation, PreviousHistory::Sample).submission_accepted();
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        assert!(matches!(
            state.begin_normal(generation, PreviousHistory::ProvedFallback),
            Err(HistoryError::WriteSlotBusy)
        ));
        assert!(state.finish_submission(second, NativeHistoryCompletion::WritesVisible));
        let next = state
            .begin_normal(generation, PreviousHistory::Sample)
            .unwrap();
        assert!(state.discard_recording(next));
    }

    #[test]
    fn replacements_and_retire_withdraw_lookup_but_not_escaped_banks() {
        let mut state = TemporalHistory::default();
        let mut witnesses = Vec::new();
        let mut previous = None;
        for (width, epoch) in [(1280, 1), (1600, 1), (1600, 2)] {
            let config = config(width, epoch, false);
            let resources = bank(Arc::new, false);
            let weak = Arc::downgrade(&resources.main_output[0]);
            let generation = state.replace(config, resources, 0).unwrap();
            if let Some(old) = previous {
                assert!(!state.retire(old));
                assert!(!state.on_frame_bank_update_0626ab70(event(old)));
                assert!(matches!(
                    state.previous_output(old),
                    Err(HistoryError::NotCurrent)
                ));
                assert!(matches!(
                    state.begin_normal(old, PreviousHistory::ProvedFallback),
                    Err(HistoryError::NotCurrent)
                ));
            }
            assert_eq!(state.roles(generation).unwrap(), (0, 1));
            let submitted = record(&mut state, generation, PreviousHistory::ProvedFallback)
                .submission_accepted();
            assert!(state.finish_submission(submitted, NativeHistoryCompletion::WritesVisible));
            assert!(state.on_frame_bank_update_0626ab70(event(generation)));
            let snapshot = state.previous_output(generation).unwrap();
            assert_eq!(snapshot.config(), config);
            assert_eq!(snapshot.generation(), generation);
            assert!(Arc::ptr_eq(snapshot.source(), &weak.upgrade().unwrap()));
            witnesses.push((snapshot, weak));
            previous = Some(generation);
        }
        let generation = previous.unwrap();
        assert!(state.retire(generation));
        assert!(matches!(
            state.previous_output(generation),
            Err(HistoryError::NotCurrent)
        ));
        for (snapshot, weak) in witnesses {
            assert!(weak.upgrade().is_some());
            drop(snapshot);
            assert!(weak.upgrade().is_none());
        }
    }

    #[test]
    fn late_completion_cannot_initialize_new_generation() {
        let mut state = TemporalHistory::default();
        let resources = bank(Arc::new, false);
        let weak = Arc::downgrade(&resources.main_output[0]);
        let old = state.replace(config(1280, 1, false), resources, 0).unwrap();
        let pending =
            record(&mut state, old, PreviousHistory::ProvedFallback).submission_accepted();
        let new = state
            .replace(config(1280, 2, false), bank(Arc::new, false), 0)
            .unwrap();
        assert!(weak.upgrade().is_some());
        assert!(!state.finish_submission(pending, NativeHistoryCompletion::WritesVisible));
        assert!(weak.upgrade().is_none());
        assert!(state.on_frame_bank_update_0626ab70(event(new)));
        assert!(matches!(
            state.previous_output(new),
            Err(HistoryError::PreviousNotVisible)
        ));
    }

    #[test]
    fn optional_pair_must_match_owner_flag_and_rejection_keeps_current_bank() {
        let mut state = TemporalHistory::default();
        let generation = state
            .replace(config(1280, 1, false), bank(|n| n, false), 0)
            .unwrap();
        for optional in [false, true] {
            assert_eq!(
                state.replace(config(1280, 1, optional), bank(|n| n, !optional), 0),
                Err(HistoryError::OptionalPairMismatch)
            );
        }
        let write = state
            .begin_normal(generation, PreviousHistory::ProvedFallback)
            .unwrap();
        assert_eq!(write.config(), config(1280, 1, false));
        assert!(write.destination().optional_output_r8.is_none());
        assert!(state.discard_recording(write));
    }

    #[test]
    fn stale_record_tail_returns_lease_without_publishing_new_sequence() {
        let mut state = TemporalHistory::default();
        let resources = bank(Arc::new, false);
        let weak = Arc::downgrade(&resources.main_output[0]);
        let old = state.replace(config(1280, 1, false), resources, 0).unwrap();
        let pending = state
            .begin_normal(old, PreviousHistory::ProvedFallback)
            .unwrap();
        let new = state
            .replace(config(1600, 1, false), bank(Arc::new, false), 0)
            .unwrap();
        let modulus = NonZeroU32::new(3).unwrap();
        let stale = state.recorded_normal(pending, 0, modulus).unwrap_err();
        assert!(weak.upgrade().is_some());
        assert!(!state.discard_recording(stale));
        assert!(weak.upgrade().is_none());

        let fresh = state
            .begin_normal(new, PreviousHistory::ProvedFallback)
            .unwrap();
        let (recorded, publication) = state.recorded_normal(fresh, 0, modulus).unwrap();
        assert_eq!(publication.next_sequence, 1);
        assert!(state.discard_unsubmitted(recorded));
    }

    #[test]
    fn failed_record_and_failed_submissions_never_publish_readable_history() {
        let mut state = TemporalHistory::default();
        let generation = state
            .replace(config(1280, 1, false), bank(|n| n, false), 7)
            .unwrap();
        let write = state
            .begin_normal(generation, PreviousHistory::ProvedFallback)
            .unwrap();
        assert!(state.discard_recording(write));
        let write = state
            .begin_normal(generation, PreviousHistory::ProvedFallback)
            .unwrap();
        let (recorded, publication) = state
            .recorded_normal(write, 0, NonZeroU32::new(3).unwrap())
            .unwrap();
        assert_eq!(publication.value, 1);
        assert!(state.discard_unsubmitted(recorded));
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        assert!(matches!(
            state.previous_output(generation),
            Err(HistoryError::PreviousNotVisible)
        ));
        let submitted =
            record(&mut state, generation, PreviousHistory::ProvedFallback).submission_accepted();
        assert!(state.finish_submission(
            submitted,
            NativeHistoryCompletion::QuiescedWithoutValidWrites
        ));
        assert!(state.on_frame_bank_update_0626ab70(event(generation)));
        assert!(matches!(
            state.previous_output(generation),
            Err(HistoryError::PreviousNotVisible)
        ));
    }
}
