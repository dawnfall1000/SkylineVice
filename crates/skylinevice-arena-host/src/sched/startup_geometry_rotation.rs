use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::startup_geometry_arena::{
    CpuGeometryAccess, GeometryArena, GeometryGpuUse, GeometrySlice, GeometrySlot,
    GeometrySlotGeneration, RangeBank, SlotBlocker,
};
use crate::startup_frame_commands::{FrameCommands, FrameGeneration, SubmissionState};
use crate::startup_mode2_geometry::mode2_geometry_rotation;
use crate::startup_guard_log::effect_bridge_result;
use sv_stream_bridge::startup_stream_nodes::startup_class_zero::verify_class_zero;

const PE: usize = 0x10000;
static SLOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassSlots"));
static CAPACITY: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RetailModeTwoGeometryClassCapacities")
});
static REPLICAS: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RetailModeTwoGeometryClassReplicaCounts")
});
static SELECTED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("GeometryRotationSelected"));
static ACTIVE: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RetailModeTwoGeometryActiveClassPointers")
});
static CURSOR: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RetailModeTwoGeometryClassCapacityAndCursor")
});
static EPOCH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("GeometryRotationEpoch"));
const BANKS: [RangeBank; 5] = [
    RangeBank::Second,
    RangeBank::Second,
    RangeBank::Second,
    RangeBank::First,
    RangeBank::First,
];

/// Bound on the CPU wait for a submitted holder (Z2 decision 4).
const HOLDER_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// The completion-ledger primitives the rotation waits through.
pub(crate) trait CompletionWait {
    /// Release every handed-off owner whose stamp completed (any thread).
    fn refresh(&self) -> Result<()>;
    /// Wait for `stamp` (the native `sub_255CC0` equivalent); false on timeout.
    fn wait(&self, stamp: u64, timeout: std::time::Duration) -> Result<bool>;
}

struct LedgerWait;

impl CompletionWait for LedgerWait {
    fn refresh(&self) -> Result<()> {
        sv_frame::startup_frame_completion::refresh_completion()
    }
    fn wait(&self, stamp: u64, timeout: std::time::Duration) -> Result<bool> {
        sv_frame::startup_frame_completion::wait_for_stamp(stamp, timeout)
    }
}

/// Z2 decision 4. Stock rotates without a CPU wait because the replica count
/// bounds the GPU lag; natively a target replica's lease lives until the
/// completion stamp of the submission that retained it. Refresh, and if a
/// target is still leased by submitted work wait (bounded) for its holder
/// stamps, refresh and retry once. A holder that is still recording on the
/// worker is a real replica-count violation and is refused by name.
fn acquire_after_holders<T>(
    waiter: &dyn CompletionWait,
    next: [usize; 6],
    mut attempt: impl FnMut() -> Result<Option<T>>,
    mut blockers: impl FnMut() -> Result<Vec<SlotBlocker>>,
) -> Result<T> {
    waiter.refresh()?;
    if let Some(acquired) = attempt()? {
        return Ok(acquired);
    }
    let mut blocked = blockers()?;
    // An engine-lane submission names its stamp under the ledger lock; a
    // refresh serializes behind that hand-off before the holders are reread.
    if blocked.iter().flat_map(|b| &b.holders).any(|h| h.state == SubmissionState::Submitted(None)) {
        waiter.refresh()?;
        if let Some(acquired) = attempt()? {
            return Ok(acquired);
        }
        blocked = blockers()?;
    }
    if let Some(cpu) = blocked.iter().find(|b| b.cpu_active) {
        anyhow::bail!(
            "geometry rotation {next:?}: target replica {:#x} is still in a CPU write phase",
            cpu.base
        );
    }
    for blocker in &blocked {
        if let Some(holder) = blocker.holders.iter().find(|h| h.state == SubmissionState::Recording) {
            anyhow::bail!(
                "geometry rotation {next:?}: target replica {:#x} is leased by recording {:?} \
                 (frame generation {}, epoch {}) that is not submitted: the frame lags the replica count",
                blocker.base, holder.frame, holder.frame.generation(), holder.frame.epoch()
            );
        }
    }
    let mut stamps: Vec<(u64, FrameGeneration)> = blocked
        .iter()
        .flat_map(|b| &b.holders)
        .filter_map(|h| match h.state {
            SubmissionState::Submitted(Some(stamp)) => Some((stamp, h.frame)),
            _ => None,
        })
        .collect();
    stamps.sort_unstable_by_key(|&(stamp, frame)| (stamp, frame.generation()));
    stamps.dedup_by_key(|&mut (stamp, _)| stamp);
    if stamps.is_empty() {
        anyhow::bail!(
            "geometry rotation {next:?}: target replicas are leased with no completion stamp to wait for: {blocked:x?}"
        );
    }
    let started = std::time::Instant::now();
    for &(stamp, frame) in &stamps {
        let left = HOLDER_WAIT.saturating_sub(started.elapsed());
        if !waiter.wait(stamp, left)? {
            anyhow::bail!(
                "geometry rotation {next:?}: holder stamp {stamp:#x} of frame {frame:?} (generation {}) \
                 did not complete within {HOLDER_WAIT:?}",
                frame.generation()
            );
        }
    }
    waiter.refresh()?;
    let waited = started.elapsed();
    match attempt()? {
        Some(acquired) => {
            sv_core::startup_guard_log::observe_once("geometry rotation holder wait", 0, || {
                format!(
                    "SkylineVice geometry rotation {next:?} waited {:.3} ms for holder stamps {:x?}",
                    waited.as_secs_f64() * 1e3,
                    stamps.iter().map(|&(stamp, _)| stamp).collect::<Vec<_>>()
                )
            });
            Ok(acquired)
        }
        None => anyhow::bail!(
            "geometry rotation {next:?}: replicas still leased after their holder stamps {:x?} completed: {:x?}",
            stamps.iter().map(|&(stamp, _)| stamp).collect::<Vec<_>>(),
            blockers()?
        ),
    }
}

unsafe fn title<T: Copy>(image: usize, elf: usize) -> T {
    unsafe {
        (image as *const u8)
            .add(elf + PE)
            .cast::<T>()
            .read_unaligned()
    }
}

struct Replica {
    base: usize,
    slot: Option<Arc<GeometrySlot>>,
    generation: Option<GeometrySlotGeneration>,
}

struct Class {
    bytes: u32,
    replicas: Vec<Replica>,
    selected: usize,
}

struct Pending {
    increment: u32,
    epoch_after: u32,
    next: [usize; 6],
    writes: Vec<CpuGeometryAccess>,
}

struct RotationState {
    classes: [Class; 6],
    pending: Option<Pending>,
    rotated: bool,
    retired: bool,
}

pub(crate) struct GeometryRotation {
    arena: Arc<GeometryArena>,
    state: Mutex<RotationState>,
}

impl GeometryRotation {
    /// Register the retail table after the layout owner validates its stock publication.
    pub(crate) unsafe fn register(image: usize, arena: &Arc<GeometryArena>) -> Result<Arc<Self>> {
        ensure!(image != 0, "missing geometry rotation image");
        let zero = unsafe { verify_class_zero(image as *const u8)? };
        let build_class = |class| -> Result<Class> {
            let count = unsafe { title::<u32>(image, *REPLICAS + class * 4) } as usize;
            let bytes = unsafe { title::<u32>(image, *CAPACITY + class * 4) };
            let selected = unsafe { title::<u8>(image, *SELECTED + class) } as usize;
            ensure!(
                (1..=3).contains(&count) && selected < count && bytes != 0,
                "invalid geometry rotation class {class}"
            );
            let mut replicas = Vec::with_capacity(count);
            for index in 0..count {
                let base = unsafe { title::<usize>(image, *SLOTS + class * 24 + index * 8) };
                let slot = if class == 0 {
                    ensure!(
                        count == 1 && zero.base == base && zero.bytes == bytes as usize,
                        "class-zero rotation does not match its CPU producer"
                    );
                    None
                } else {
                    let bank = BANKS[class - 1];
                    let offset = base
                        .checked_sub(arena.base(bank))
                        .context("geometry slot below its bank")?;
                    let span = arena.slice(bank, offset as u64, u64::from(bytes))?;
                    let slot = arena.slot(&span)?;
                    ensure!(
                        !replicas.iter().any(|entry: &Replica| entry.base == base),
                        "duplicate geometry replica base in class {class}"
                    );
                    Some(slot)
                };
                let generation = match &slot {
                    Some(slot) if selected == index => Some(
                        slot.try_begin_cpu_access()?
                            .context("fresh geometry slot is already recording")?
                            .finish()?,
                    ),
                    _ => None,
                };
                replicas.push(Replica {
                    base,
                    slot,
                    generation,
                });
            }
            Ok(Class {
                bytes,
                replicas,
                selected,
            })
        };
        let classes: [Class; 6] = (0..6)
            .map(build_class)
            .collect::<Result<Vec<_>>>()?
            .try_into()
            .ok()
            .context("missing geometry rotation classes")?;
        let initial = std::array::from_fn(|class| classes[class].selected);
        unsafe { Self::check_stock(image, &classes, initial, true, false)? };
        Ok(Arc::new(Self {
            arena: arena.clone(),
            state: Mutex::new(RotationState {
                classes,
                pending: None,
                rotated: false,
                retired: false,
            }),
        }))
    }

    /// Check both stock publications and the original packed u32 capacity/cursor.
    /// Preflight allows previously allocated bytes. Postflight requires a reset.
    unsafe fn check_stock(
        image: usize,
        classes: &[Class; 6],
        selected: [usize; 6],
        reset: bool,
        rotated: bool,
    ) -> Result<()> {
        for (index, class) in classes.iter().enumerate() {
            let current = selected[index];
            let packed = unsafe { &*((image + PE + *CURSOR + index * 8) as *const AtomicU64) }
                .load(Ordering::Acquire);
            let cursor = packed as u32;
            let active = unsafe { title::<usize>(image, *ACTIVE + index * 8) };
            ensure!(
                unsafe { title::<u32>(image, *CAPACITY + index * 4) } == class.bytes
                    && unsafe { title::<u32>(image, *REPLICAS + index * 4) } as usize
                        == class.replicas.len()
                    && unsafe { title::<u8>(image, *SELECTED + index) } as usize == current
                    && (active == class.replicas[current].base
                        || !rotated && index == 0 && active == 0)
                    // The high dword is the allocation limit. The title lowers it when it
                    // reserves bytes from the top of a class (0x1200000 -> 0x11F4000 observed for
                    // class 1, boot r235a); the reservation stays inside the slot.
                    && (packed >> 32) as u32 <= class.bytes
                    && cursor <= class.bytes
                    && (!reset || cursor == 0),
                "geometry class {index} stock rotation state changed (reset {reset} rotated {rotated}: capacity {:#x}/{:#x}, replicas {}/{}, selected {}/{current}, active {active:#x} expected {:#x}, packed {packed:#x})",
                unsafe { title::<u32>(image, *CAPACITY + index * 4) }, class.bytes,
                unsafe { title::<u32>(image, *REPLICAS + index * 4) }, class.replicas.len(),
                unsafe { title::<u8>(image, *SELECTED + index) }, class.replicas[current].base,
            );
            for (replica, expected) in class.replicas.iter().enumerate() {
                ensure!(
                    unsafe { title::<usize>(image, *SLOTS + index * 24 + replica * 8) }
                        == expected.base,
                    "geometry class {index} replica {replica} no longer owns its slot",
                );
            }
        }
        Ok(())
    }

    unsafe fn before(&self, image: usize, increment: u32) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry rotation lock poisoned"))?;
        ensure!(
            !state.retired && state.pending.is_none(),
            "geometry rotation is retired or overlaps a stock rotation"
        );
        let old = std::array::from_fn(|index| state.classes[index].selected);
        unsafe { Self::check_stock(image, &state.classes, old, false, state.rotated)? };
        let zero = unsafe { verify_class_zero(image as *const u8)? };
        ensure!(
            zero.base == state.classes[0].replicas[0].base,
            "class-zero rotation backing changed"
        );
        // Both retail paths move one replica ahead. Their other epoch side
        // effects differ and stay in the original code.
        let next =
            std::array::from_fn(|index| (old[index] + 1) % state.classes[index].replicas.len());
        let targets: Vec<_> = state
            .classes
            .iter()
            .zip(next)
            .skip(1)
            .filter_map(|(class, index)| class.replicas[index].slot.clone())
            .collect();
        // The rotation lock stays held across the bounded wait: the holder's
        // GPU work is already queued and depends on no CPU progress, and the
        // worker's binding captures must not interleave with the rotation.
        let writes = acquire_after_holders(
            &LedgerWait,
            next,
            || GeometrySlot::try_begin_cpu_batch(&targets),
            || targets.iter().filter_map(|slot| slot.blocker().transpose()).collect(),
        )?;
        state.pending = Some(Pending {
            increment,
            epoch_after: unsafe { title::<u32>(image, *EPOCH) }.wrapping_add(increment),
            next,
            writes,
        });
        Ok(())
    }

    unsafe fn after(&self, image: usize, increment: u32) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry rotation lock poisoned"))?;
        let pending = state
            .pending
            .as_ref()
            .context("missing prepared geometry rotation")?;
        ensure!(
            pending.increment == increment
                && pending.epoch_after == unsafe { title::<u32>(image, *EPOCH) },
            "geometry rotation epoch changed"
        );
        unsafe { Self::check_stock(image, &state.classes, pending.next, true, true)? };
        let pending = state.pending.take().unwrap();
        let mut writes = pending.writes.into_iter();
        for (class, next) in state.classes.iter_mut().zip(pending.next).skip(1) {
            let write = writes.next().context("missing prepared geometry replica")?;
            ensure!(
                write.span().address() == class.replicas[next].base,
                "geometry replica write lease changed"
            );
            class.replicas[next].generation = Some(write.finish()?);
        }
        for (class, index) in state.classes.iter_mut().zip(pending.next) {
            class.selected = index;
        }
        state.rotated = true;
        Ok(())
    }

    pub(crate) fn retire(&self) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry rotation lock poisoned"))?;
        ensure!(
            state.pending.is_none(),
            "geometry retirement overlaps stock rotation"
        );
        state.retired = true;
        Ok(())
    }

    /// The indirect mesh list indexes the aggregate from replica zero. Pin
    /// every published class-three generation in a single rotation epoch.
    pub(crate) fn instance_uses(&self) -> Result<Vec<Arc<GeometryGpuUse>>> {
        let state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry rotation lock poisoned"))?;
        ensure!(
            !state.retired && state.pending.is_none(),
            "instance recording races geometry rotation or retirement"
        );
        let class = &state.classes[3];
        ensure!(
            class.replicas[class.selected].generation.is_some(),
            "unpublished active instance replica"
        );
        class.replicas.iter()
            .filter_map(|replica| replica.generation.as_ref())
            .map(GeometrySlotGeneration::gpu_use)
            .collect()
    }

    /// Capture the exact slot generation at the mapped-data producer. A
    /// stock address can recur after rotation, so a later consumer must use
    /// this ticket rather than looking the address up again.
    pub(crate) fn capture_binding(
        self: &Arc<Self>,
        address: usize,
        length: u64,
    ) -> Result<GeometryRotationBinding> {
        let span = self.arena.resolve(address, length)?;
        let state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry rotation lock poisoned"))?;
        ensure!(
            !state.retired && state.pending.is_none(),
            "geometry binding races stock rotation or retirement"
        );
        let end = address
            .checked_add(usize::try_from(length)?)
            .context("geometry binding extent overflow")?;
        for (index, class) in state.classes.iter().enumerate().skip(1) {
            for replica in &class.replicas {
                if address >= replica.base && end <= replica.base + class.bytes as usize {
                    let generation = replica
                        .generation
                        .clone()
                        .context("unpublished geometry replica")?;
                    return Ok(GeometryRotationBinding {
                        owner: Arc::downgrade(self),
                        class: index,
                        span,
                        generation,
                    });
                }
            }
        }
        anyhow::bail!("geometry binding does not name a rotating replica")
    }
}

pub(crate) struct GeometryRotationBinding {
    owner: Weak<GeometryRotation>,
    class: usize,
    span: GeometrySlice,
    generation: GeometrySlotGeneration,
}

impl GeometryRotationBinding {
    /// Retain the selected native allocation until real submission retirement.
    /// The caller attests that the stock CPU producer has finished writing the
    /// captured span and records any proven GPU predecessor dependency.
    pub(crate) fn retain_storage_binding(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<vk::DescriptorBufferInfo> {
        let owner = self
            .owner
            .upgrade()
            .context("geometry binding owner retired")?;
        let state = owner
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry rotation lock poisoned"))?;
        ensure!(
            !state.retired && state.pending.is_none(),
            "geometry recording races stock rotation or retirement"
        );
        self.generation
            .retain_storage_binding(&self.span, commands, frame)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_geometry_rotation(image: usize, site: u32) -> bool {
    effect_bridge_result("mode-two geometry rotation", || {
        let Some(rotation) = mode2_geometry_rotation(image) else {
            return Ok(());
        };
        unsafe {
            match site as usize {
                candidate
                    if candidate == sv_core::sym!("GeometryRotationGeometryRotationAnchor3") =>
                {
                    rotation.before(image, 3)
                }
                candidate
                    if candidate == sv_core::sym!("GeometryRotationGeometryRotationAnchor4") =>
                {
                    rotation.after(image, 3)
                }
                candidate
                    if candidate == sv_core::sym!("GeometryRotationGeometryRotationAnchor5") =>
                {
                    rotation.before(image, 1)
                }
                candidate
                    if candidate == sv_core::sym!("GeometryRotationGeometryRotationAnchor6") =>
                {
                    rotation.after(image, 1)
                }
                _ => anyhow::bail!("unknown geometry rotation hook {site:#x}"),
            }
        }
    })
    .is_some()
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_geometry_visibility(
    image: usize,
    context: usize,
    selected_row: usize,
    index: usize,
) -> bool {
    effect_bridge_result("mode-two geometry visibility", || {
        let Some(rotation) = mode2_geometry_rotation(image) else { return Ok(()); };
        anyhow::bail!(
            "aggregate visibility has no selected native binding or dependency: arena {}, context {context:#x}, occupied row {selected_row:#x}, index {index}",
            rotation.arena.generation(),
        )
    }).is_some()
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_geometry_row_producer(
    image: usize,
    address: usize,
) -> bool {
    effect_bridge_result("mode-two geometry visibility row", || {
        let Some(rotation) = mode2_geometry_rotation(image) else {
            return Ok(());
        };
        // This is the 0x800-byte class-one reservation feeding the occupied
        // BF00F10 row. The original low dword encodes it against the AGC
        // aggregate origin. The native shader binding for that field is cold.
        let binding = rotation.capture_binding(address, 0x800)?;
        ensure!(
            binding.class == 1,
            "visibility reservation no longer selects class one"
        );
        anyhow::bail!(
            "class-one visibility row {address:#x}+0x800 requires its native shader binding",
        )
    })
    .is_some()
}

#[cfg(test)]
mod geometry_rotation_tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct FakeWait {
        complete: bool,
        waits: RefCell<Vec<u64>>,
        refreshes: Cell<u32>,
        released: Cell<bool>,
    }

    impl CompletionWait for FakeWait {
        fn refresh(&self) -> Result<()> {
            self.refreshes.set(self.refreshes.get() + 1);
            if self.complete && !self.waits.borrow().is_empty() {
                self.released.set(true);
            }
            Ok(())
        }
        fn wait(&self, stamp: u64, timeout: std::time::Duration) -> Result<bool> {
            assert!(timeout <= HOLDER_WAIT);
            self.waits.borrow_mut().push(stamp);
            Ok(self.complete)
        }
    }

    fn fake(complete: bool) -> FakeWait {
        FakeWait { complete, waits: RefCell::default(), refreshes: Cell::new(0), released: Cell::new(false) }
    }

    fn leased(state: SubmissionState) -> Vec<SlotBlocker> {
        vec![SlotBlocker {
            base: 0x1_2000_0000,
            cpu_active: false,
            holders: vec![crate::startup_geometry_arena::LeaseHolder {
                frame: FrameGeneration::synthetic(4, 77),
                state,
            }],
        }]
    }

    const NEXT: [usize; 6] = [0, 0, 2, 2, 0, 0];
    const STAMP: u64 = 0x0d00_0000_0000_0005;

    #[test]
    fn geometry_rotation_waits_on_a_submitted_holder_then_proceeds() {
        let waiter = fake(true);
        let acquired = acquire_after_holders(
            &waiter,
            NEXT,
            || Ok(waiter.released.get().then_some("writes")),
            || Ok(leased(SubmissionState::Submitted(Some(STAMP)))),
        )
        .unwrap();
        assert_eq!(acquired, "writes");
        assert_eq!(*waiter.waits.borrow(), vec![STAMP]);
        assert_eq!(waiter.refreshes.get(), 2, "refresh before the attempt and after the wait");
    }

    #[test]
    fn geometry_rotation_free_targets_never_wait() {
        let waiter = fake(true);
        let acquired = acquire_after_holders(&waiter, NEXT, || Ok(Some(1u8)), || panic!("no blockers")).unwrap();
        assert_eq!(acquired, 1);
        assert!(waiter.waits.borrow().is_empty());
    }

    #[test]
    fn geometry_rotation_refuses_a_holder_that_never_completes() {
        let waiter = fake(false);
        let error = acquire_after_holders(
            &waiter,
            NEXT,
            || Ok(None::<()>),
            || Ok(leased(SubmissionState::Submitted(Some(STAMP)))),
        )
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("holder stamp 0xd00000000000005") && text.contains("generation 77"), "{text}");
        assert_eq!(*waiter.waits.borrow(), vec![STAMP]);
    }

    #[test]
    fn geometry_rotation_refuses_an_unsubmitted_holder_by_name() {
        let waiter = fake(true);
        let error = acquire_after_holders(
            &waiter,
            NEXT,
            || Ok(None::<()>),
            || Ok(leased(SubmissionState::Recording)),
        )
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("not submitted") && text.contains("frame generation 77"), "{text}");
        assert!(waiter.waits.borrow().is_empty(), "an unsubmitted holder is never waited on");
    }

    #[test]
    fn geometry_rotation_rereads_a_submission_whose_stamp_is_being_named() {
        let waiter = fake(true);
        let reads = Cell::new(0);
        let acquired = acquire_after_holders(
            &waiter,
            NEXT,
            || Ok(waiter.released.get().then_some(())),
            || {
                reads.set(reads.get() + 1);
                Ok(leased(if reads.get() == 1 {
                    SubmissionState::Submitted(None)
                } else {
                    SubmissionState::Submitted(Some(STAMP))
                }))
            },
        );
        assert!(acquired.is_ok());
        assert_eq!(reads.get(), 2);
        assert_eq!(*waiter.waits.borrow(), vec![STAMP]);
    }
}
