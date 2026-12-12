use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::startup_geometry_arena::{
    CpuGeometryAccess, GeometryArena, GeometryGpuUse, GeometrySlice, GeometrySlot,
    GeometrySlotGeneration, RangeBank,
};
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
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
        let writes = GeometrySlot::try_begin_cpu_batch(&targets)?.with_context(|| {
            format!("geometry rotation needs native recording retirement before reuse {next:?}")
        })?;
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
