//! Native sidecar for the row-180 post-depth mode-7 owner.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

const LANE_COUNT: usize = 3;
pub(crate) const ELEMENTS: u32 = 0x28000;
const STRIDE: u64 = 0x10;
pub(crate) const LANE_BYTES: u64 = ELEMENTS as u64 * STRIDE;
const MAP_ALIGNMENT: usize = 0x80; // ELF 014C9BFD–014C9C42, mapped backing arm.
const PE_SHIFT: usize = 0x10000;
static OWNER_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PostDepthMode7PrepareSite48"));
static ROW_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PostDepthMode7RowReturn"));
static TITLE_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PostDepthMode7Owner"));
static TITLE_WRITE_PTR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PostDepthMode7Mapped"));
static MAP_RETURNS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row180PostDepthMode7AnchorsAnchor34"), sv_core::sym!("Row180PostDepthMode7AnchorsAnchor36")]);
static CLOSE_RETURNS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row180PostDepthMode7Address0622141A"), sv_core::sym!("Row180PostDepthMode7Address08B7F93B")]);
const SHELL_BYTES: usize = 0x40;
const MODE_OFFSET: usize = 0x18;
const CURSOR_OFFSET: usize = 0x20;
const MODE: u32 = 7;
const ARGS: [u64; 8] = [MODE as u64, ELEMENTS as u64, STRIDE, 1, 0, 8, 0x2d, 0];

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const GUARD: u32 = 2;
const NATIVE_FALSE: u32 = 3;

// Lock order: registry -> lane state. No lane/lease operation takes the
// registry, and this lock never spans renderer registry/device acquisition.
static OWNER: Mutex<Registration> = Mutex::new(Registration::Empty);

enum Registration {
    Empty,
    Nullable {
        image: usize,
        shell: usize,
    },
    Live {
        owner: Arc<Mode7Owner>,
        write: Option<Mode7Write>,
    },
    // Reject the retiring shell before stock frees it and clears e63efc8,
    // without retaining any backing or dereferencing potentially freed data.
    Retired {
        image: usize,
        shell: usize,
    },
}

impl Registration {
    fn identity(&self) -> Option<(usize, usize)> {
        match self {
            Self::Empty => None,
            Self::Nullable { image, shell } | Self::Retired { image, shell } => {
                Some((*image, *shell))
            }
            Self::Live { owner, .. } => Some((owner.image, owner.shell)),
        }
    }
}

fn lock_owner() -> Result<MutexGuard<'static, Registration>> {
    OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("mode-7 owner poisoned"))
}
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

struct Backing {
    buffer: OwnedBuffer,
    mapped: usize,
}

// A strong reference in FrameCommands pins only the used lane, including after
// shell teardown. While any recording/submission holds it, CPU reuse is denied.
struct GpuUse {
    _backing: Arc<Backing>,
}

#[derive(Default)]
struct LaneState {
    generation: u64,
    published_frame: Option<u32>,
    gpu: Weak<GpuUse>,
}

#[derive(Default)]
struct State {
    packed: u64,
    writer: Option<usize>,
    retired: bool,
    lanes: [LaneState; LANE_COUNT],
}

pub(crate) struct Mode7Owner {
    image: usize,
    shell: usize,
    generation: u64,
    lanes: [Arc<Backing>; LANE_COUNT],
    state: Mutex<State>,
}

impl Mode7Owner {
    fn lock(&self) -> Result<MutexGuard<'_, State>> {
        self.state
            .lock()
            .map_err(|_| anyhow::anyhow!("mode-7 lane state poisoned"))
    }

    /// Use the original TLS frame and the title's shell+0x20 snapshot. Callers
    /// serialize access to the title fields and hold the returned lease until
    /// all external writers stop and the original map publication is closed.
    /// A busy lane does not advance either cursor or invalidate its generation.
    pub(crate) fn begin_write(
        self: &Arc<Self>,
        packed: u64,
        frame: u32,
    ) -> Result<Option<Mode7Write>> {
        let mut state = self.lock()?;
        ensure!(
            !state.retired && state.packed == packed,
            "retired mode-7 owner or stale cursor"
        );
        let (next, index) = advance(packed, frame);
        if state.writer.is_some() || state.lanes[index].gpu.strong_count() != 0 {
            return Ok(None);
        }
        let lane = &mut state.lanes[index];
        lane.generation = lane
            .generation
            .checked_add(1)
            .context("mode-7 lane generation exhausted")?;
        lane.published_frame = None;
        state.writer = Some(index);
        state.packed = next;
        Ok(Some(Mode7Write {
            owner: self.clone(),
            index,
            packed: next,
            finished: false,
        }))
    }

    /// Select a written generation without advancing the stock cursor. Keep this
    /// token, not a raw Vulkan handle, in a translated binding cache.
    pub(crate) fn select(
        self: &Arc<Self>,
        packed: u64,
        frame: u32,
        selection: Selection,
    ) -> Result<Mode7Lane> {
        let state = self.lock()?;
        ensure!(
            !state.retired && state.packed == packed,
            "retired mode-7 owner or stale cursor"
        );
        let index = select_index(packed, frame, selection);
        self.published_lane(&state, index)
    }

    fn published_lane(self: &Arc<Self>, state: &State, index: usize) -> Result<Mode7Lane> {
        let lane = &state.lanes[index];
        let frame = lane
            .published_frame
            .context("mode-7 lane has no finished CPU generation")?;
        Ok(Mode7Lane {
            owner: Arc::downgrade(self),
            id: LaneId {
                owner: self.generation,
                index,
                generation: lane.generation,
                frame,
            },
        })
    }
}

#[must_use = "keep the mode-7 CPU lease until the title map publication is closed"]
pub(crate) struct Mode7Write {
    owner: Arc<Mode7Owner>,
    index: usize,
    packed: u64,
    finished: bool,
}

impl Mode7Write {
    pub(crate) fn packed_cursor(&self) -> u64 {
        self.packed
    }

    /// Range is in 16-byte title records (ELF 08B48B25–B70), end exclusive.
    /// The returned raw address may be written only with this lease held and
    /// external writers serialized. The allocation has not been seeded.
    pub(crate) fn address(&self, first: u32, end: u32) -> Result<usize> {
        ensure!(
            first <= end && end <= ELEMENTS,
            "mode-7 write escapes native lane"
        );
        self.owner.lanes[self.index]
            .mapped
            .checked_add((u64::from(first) * STRIDE) as usize)
            .context("mode-7 mapped address overflow")
    }

    /// Close after clearing e63efd0 and joining all CPU writes. Coherent memory
    /// needs no flush; subsequent submission and GPU dependencies are the
    /// responsibility of the admitted Vulkan consumer.
    pub(crate) fn finish(mut self) -> Result<Mode7Lane> {
        let mut state = self.owner.lock()?;
        ensure!(
            state.writer == Some(self.index),
            "mode-7 CPU lease no longer active"
        );
        state.lanes[self.index].published_frame = Some((self.packed >> 32) as u32);
        state.writer = None;
        self.finished = true;
        self.owner.published_lane(&state, self.index)
    }
}

impl Drop for Mode7Write {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let Ok(mut state) = self.owner.lock() else {
            return;
        };
        // Cancelled content was never published. The cursor took effect
        // when the map opened and is not rolled back on cancellation.
        state.writer = None;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LaneId {
    pub(crate) owner: u64,
    pub(crate) index: usize,
    pub(crate) generation: u64,
    pub(crate) frame: u32,
}

#[derive(Clone)]
pub(crate) struct Mode7Lane {
    owner: Weak<Mode7Owner>,
    id: LaneId,
}

impl Mode7Lane {
    pub(crate) fn identity(&self) -> LaneId {
        self.id
    }

    /// Pin the exact published generation before returning the same-backing
    /// full range to the native command recorder. Never pass it to guest ABI.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<vk::DescriptorBufferInfo> {
        let owner = self.owner.upgrade().context("mode-7 owner has retired")?;
        let mut state = owner.lock()?;
        ensure!(!state.retired, "mode-7 owner has retired");
        let lane = &mut state.lanes[self.id.index];
        ensure!(
            lane.generation == self.id.generation && lane.published_frame == Some(self.id.frame),
            "stale mode-7 lane generation"
        );
        let backing = &owner.lanes[self.id.index];
        let lease = lane.gpu.upgrade().unwrap_or_else(|| {
            let lease = Arc::new(GpuUse {
                _backing: backing.clone(),
            });
            lane.gpu = Arc::downgrade(&lease);
            lease
        });
        commands.retain(frame, lease)?;
        Ok(vk::DescriptorBufferInfo::default()
            .buffer(backing.buffer.handle())
            .range(LANE_BYTES))
    }
}

/// Shared mapper admission: unrelated shells continue stock; a matching shell
/// must also match its image. Retaining this owner does not grant mapping or
/// binding after retirement.
pub(crate) fn acquire(image: usize, shell: usize) -> Result<Option<Arc<Mode7Owner>>> {
    let registry = lock_owner()?;
    let Registration::Live { owner, .. } = &*registry else {
        return Ok(None);
    };
    if owner.shell != shell {
        return Ok(None);
    }
    ensure!(owner.image == image, "mode-7 owner image mismatch");
    Ok(Some(owner.clone()))
}

fn allocate_three<T, E>(mut allocate: impl FnMut() -> Result<T, E>) -> Result<[T; LANE_COUNT], E> {
    Ok([allocate()?, allocate()?, allocate()?])
}

fn allocate_lanes(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
) -> Result<[Arc<Backing>; LANE_COUNT]> {
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    ensure!(
        LANE_BYTES <= u64::from(limits.max_storage_buffer_range),
        "mode-7 lane exceeds storage range"
    );
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    allocate_three(|| {
        // Independent, coherent, persistently mapped storage; no fill or seed.
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                LANE_BYTES,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?
        };
        let mapped = unsafe { buffer.map_coherent()? }.expose_provenance();
        ensure!(
            mapped != 0
                && mapped.is_multiple_of(MAP_ALIGNMENT)
                && mapped.checked_add(LANE_BYTES as usize).is_some(),
            "invalid mode-7 mapping alignment"
        );
        Ok(Arc::new(Backing { buffer, mapped }))
    })
}

fn title_va(image: usize, elf: usize) -> Result<usize> {
    ensure!(image != 0, "missing mode-7 title image");
    image
        .checked_add(PE_SHIFT + elf)
        .context("mode-7 title address overflow")
}

unsafe fn classify(registry: &Registration, image: usize, shell: usize) -> Result<u32> {
    let Some((registered_image, registered_shell)) = registry.identity() else {
        return Ok(STOCK);
    };
    if shell != registered_shell {
        return Ok(STOCK);
    }
    ensure!(registered_image == image, "mode-7 owner image mismatch");
    ensure!(
        !matches!(registry, Registration::Retired { .. }),
        "mode-7 shell has retired"
    );
    let published = unsafe { (title_va(image, *TITLE_OWNER)? as *const usize).read_unaligned() };
    let nullable = matches!(registry, Registration::Nullable { .. });
    if nullable && published == 0 {
        // The constructor false arm need not publish the shell. Its exact
        // identity is known, but its storage may already have been freed.
        return Ok(NATIVE_FALSE);
    }
    ensure!(published == shell, "mode-7 title publication changed");
    ensure!(
        unsafe { ((shell + MODE_OFFSET) as *const u32).read_unaligned() } == MODE,
        "mode-7 title shell mode changed"
    );
    ensure!(
        unsafe { (shell as *const [u64; LANE_COUNT]).read_unaligned() } == [0; LANE_COUNT],
        "mode-7 guest children unexpectedly populated"
    );
    Ok(if nullable { NATIVE_FALSE } else { NATIVE })
}

fn validate_return(image: usize, return_pc: usize, allowed: [usize; 2]) -> Result<()> {
    ensure!(
        return_pc == title_va(image, allowed[0])? || return_pc == title_va(image, allowed[1])?,
        "mode-7 caller return mismatch"
    );
    Ok(())
}

fn bridge_status(operation: &str, result: Result<u32>) -> u32 {
    match result {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice mode-7 {operation} refused: {error:#}");
            GUARD
        }
    }
}

/// Classify the exact sidecar shell; mode bits alone never establish ownership.
/// # Safety
/// The byte-checked hook supplies the PE base and a candidate shell. A
/// published native shell must remain live for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_post_depth_mode7_owner(
    image: usize,
    shell: usize,
) -> u32 {
    let result = lock_owner().and_then(|registry| unsafe { classify(&registry, image, shell) });
    bridge_status("classification", result)
}

unsafe fn map(image: usize, shell: usize, out: usize, return_pc: usize, frame: u32) -> Result<u32> {
    let mut registry = lock_owner()?;
    if unsafe { classify(&registry, image, shell)? } == STOCK {
        return Ok(STOCK);
    }
    validate_return(image, return_pc, *MAP_RETURNS)?;
    ensure!(
        out == title_va(image, *TITLE_WRITE_PTR)?,
        "mode-7 map output mismatch"
    );
    let out = out as *mut usize;
    let Registration::Live { owner, write } = &mut *registry else {
        ensure!(
            unsafe { (title_va(image, *TITLE_OWNER)? as *const usize).read_unaligned() } == shell,
            "mode-7 nullable map shell is not published"
        );
        return Ok(NATIVE_FALSE);
    };
    let current = unsafe { out.read_unaligned() };
    if let Some(active) = write {
        // Stock may already have cleared the pointer but not yet closed the lease.
        ensure!(
            current == 0 || current == active.address(0, ELEMENTS)?,
            "mode-7 map publication changed"
        );
        return Ok(NATIVE_FALSE);
    }
    ensure!(current == 0, "mode-7 map output already populated");
    let cursor = (shell + CURSOR_OFFSET) as *mut u64;
    let Some(active) = owner.begin_write(unsafe { cursor.read_unaligned() }, frame)? else {
        return Ok(NATIVE_FALSE);
    };
    let mapped = active.address(0, ELEMENTS)?;
    let next = active.packed_cursor();
    *write = Some(active);
    unsafe {
        cursor.write_unaligned(next);
        out.write_unaligned(mapped);
    }
    // The attacher publishes the mode byte, +0x18 lane size and both +8/+12
    // capacities on status 1 before rejoining beyond the native-null child loads.
    Ok(NATIVE)
}

/// # Safety
/// The hook supplies the original shell/output/call return and TLS-selected
/// frame. The title must serialize its cursor, publication and CPU writers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_map_row180_post_depth_mode7(
    image: usize,
    shell: usize,
    out: usize,
    return_pc: usize,
    frame: u32,
) -> u32 {
    bridge_status("map", unsafe { map(image, shell, out, return_pc, frame) })
}

unsafe fn validate_range(
    image: usize,
    shell: usize,
    mapped: usize,
    first: u32,
    end: u32,
) -> Result<u32> {
    let registry = lock_owner()?;
    if unsafe { classify(&registry, image, shell)? } == STOCK {
        return Ok(STOCK);
    }
    let Registration::Live {
        write: Some(write), ..
    } = &*registry
    else {
        anyhow::bail!("mode-7 range has no CPU write lease");
    };
    let published = unsafe { (title_va(image, *TITLE_WRITE_PTR)? as *const usize).read_unaligned() };
    ensure!(
        mapped == published && mapped == write.address(0, ELEMENTS)?,
        "mode-7 range map base mismatch"
    );
    write.address(first, end)?;
    Ok(NATIVE)
}

/// # Safety
/// The hook supplies the original map-base and range snapshots. The title
/// must keep the publication and lease live through the following CPU write.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_validate_row180_post_depth_mode7_range(
    image: usize,
    shell: usize,
    mapped: usize,
    first: u32,
    end: u32,
) -> u32 {
    bridge_status("range", unsafe {
        validate_range(image, shell, mapped, first, end)
    })
}

unsafe fn close(image: usize, shell: usize, return_pc: usize) -> Result<u32> {
    let mut registry = lock_owner()?;
    if unsafe { classify(&registry, image, shell)? } == STOCK {
        return Ok(STOCK);
    }
    validate_return(image, return_pc, *CLOSE_RETURNS)?;
    let published = unsafe { (title_va(image, *TITLE_WRITE_PTR)? as *const usize).read_unaligned() };
    ensure!(published == 0, "mode-7 close preceded stock clear");
    let Registration::Live { write, .. } = &mut *registry else {
        anyhow::bail!("mode-7 close has no live owner");
    };
    write
        .take()
        .context("mode-7 close has no CPU write lease")?
        .finish()?;
    Ok(NATIVE)
}

/// # Safety
/// The exact close cut runs after stock clears the pointer and after the
/// title's external writers have stopped. The PE and shell remain live.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_close_row180_post_depth_mode7(
    image: usize,
    shell: usize,
    return_pc: usize,
) -> u32 {
    bridge_status("close", unsafe { close(image, shell, return_pc) })
}

fn nullable(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
                | vk::Result::ERROR_MEMORY_MAP_FAILED
        )
    )
}

unsafe fn prepare(
    image: usize,
    shell: usize,
    args: *const u64,
    owner_return: usize,
    row_return: usize,
    allocate: impl FnOnce() -> Result<[Arc<Backing>; LANE_COUNT]>,
) -> Result<u32> {
    if owner_return != title_va(image, *OWNER_RETURN)? || row_return != title_va(image, *ROW_RETURN)?
    {
        return Ok(0);
    }
    ensure!(
        shell != 0 && !args.is_null(),
        "missing mode-7 constructor input"
    );
    ensure!(
        unsafe { args.cast::<[u64; ARGS.len()]>().read_unaligned() } == ARGS,
        "mode-7 constructor shape changed"
    );
    let owner_slot = title_va(image, *TITLE_OWNER)? as *const usize;
    ensure!(
        unsafe { owner_slot.read_unaligned() } == 0,
        "mode-7 title owner is already published"
    );
    ensure!(
        unsafe { (shell as *const [u8; SHELL_BYTES]).read_unaligned() } == [0; SHELL_BYTES],
        "mode-7 shell is not cold"
    );
    ensure!(
        !matches!(*lock_owner()?, Registration::Live { .. }),
        "mode-7 native owner is already published"
    );
    // Keep the registry lock out of device work, including any renderer-pool
    // lock. A native consumer may already hold that pool while acquiring us.
    let allocation = allocate();
    let mut registry = lock_owner()?;
    ensure!(
        !matches!(*registry, Registration::Live { .. }),
        "mode-7 native owner appeared during allocation"
    );
    let mode = (shell + MODE_OFFSET) as *mut u32;
    let lanes = match allocation {
        Ok(lanes) => lanes,
        Err(error) if nullable(&error) => {
            // 08541E8E writes the mode before stock tries any lane. Native
            // allocation already rolled back; the title caller still sees AL=0.
            unsafe { mode.write_unaligned(MODE) };
            *registry = Registration::Nullable { image, shell };
            eprintln!("SkylineVice mode-7 lane allocation returned false: {error:#}");
            return Ok(3);
        }
        Err(error) => return Err(error),
    };
    let generation = NEXT_OWNER
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| anyhow::anyhow!("mode-7 owner generation exhausted"))?;
    unsafe { mode.write_unaligned(MODE) };
    *registry = Registration::Live {
        owner: Arc::new(Mode7Owner {
            image,
            shell,
            generation,
            lanes,
            state: Mutex::default(),
        }),
        write: None,
    };
    Ok(1)
}

/// Dedicated ELF 025CEE5D cut; 0 stock, 1 native AL=1, 2 guard, 3 native AL=0.
/// The original return at 025CEE62 still owns the public shell and CPU state.
/// # Safety
/// The byte-checked hook supplies the title PE base, exclusive cold 0x40-byte
/// shell, eight original argument words, and both actual parent return PCs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_post_depth_mode7(
    image: usize,
    shell: usize,
    args: *const u64,
    owner_return: usize,
    row_return: usize,
) -> u32 {
    match unsafe {
        prepare(image, shell, args, owner_return, row_return, || {
            with_startup_device(allocate_lanes)
        })
    } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice mode-7 owner refused: {error:#}");
            2
        }
    }
}

unsafe fn retire(image: usize, shell: usize) -> Result<u32> {
    let mut registry = lock_owner()?;
    let status = unsafe { classify(&registry, image, shell)? };
    if status == STOCK {
        ensure!(
            !matches!(*registry, Registration::Live { .. }),
            "mode-7 retirement owner mismatch"
        );
        return Ok(STOCK);
    }
    if status == NATIVE_FALSE {
        // No backing to release. The original nullable cleanup remains stock.
        return Ok(STOCK);
    }
    let mapped_slot = title_va(image, *TITLE_WRITE_PTR)? as *const usize;
    let Registration::Live { owner, write } = &*registry else {
        anyhow::bail!("mode-7 retirement has no live owner");
    };
    ensure!(
        write.is_none() && unsafe { mapped_slot.read_unaligned() } == 0,
        "mode-7 CPU map still active"
    );
    let mut state = owner.lock()?;
    ensure!(state.writer.is_none(), "mode-7 CPU map still active");
    state.retired = true;
    drop(state);
    let retired = std::mem::replace(&mut *registry, Registration::Retired { image, shell });
    drop(registry);
    drop(retired);
    Ok(NATIVE)
}

/// ELF 064DE81D owner retirement: 0 stock, 1 native retired, 2 guard.
/// Run original CPU shell destruction/free and publication clear afterward.
/// # Safety
/// The title owner teardown is exclusive and supplies its live PE and shell
/// addresses before the original shell free.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_post_depth_mode7(
    image: usize,
    shell: usize,
) -> u32 {
    match unsafe { retire(image, shell) } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice mode-7 retirement refused: {error:#}");
            2
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Selection {
    Current,
    Previous,
}

// ELF 0133E939: advance exactly once when the original TLS frame tag changes.
fn advance(packed: u64, frame: u32) -> (u64, usize) {
    let cursor = packed as u32;
    let next = if (packed >> 32) as u32 == frame {
        cursor
    } else {
        cursor.wrapping_add(1)
    };
    (
        (u64::from(frame) << 32) | u64::from(next),
        next as usize % LANE_COUNT,
    )
}

// ELF 0021EC58 and 0005235C. Neither advances the title cursor.
fn select_index(packed: u64, frame: u32, selection: Selection) -> usize {
    let cursor = packed as u32;
    let future = if (packed >> 32) as u32 > frame { 2 } else { 0 };
    let previous = match selection {
        Selection::Current => 0,
        Selection::Previous => 2,
    };
    cursor.wrapping_add(previous).wrapping_add(future) as usize % LANE_COUNT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_allocation_releases_every_prior_lane() {
        for fail_at in 0..LANE_COUNT {
            let witness = std::sync::Arc::new(());
            let mut attempted = 0;
            let result = allocate_three(|| {
                let index = attempted;
                attempted += 1;
                if index == fail_at {
                    Err(index)
                } else {
                    Ok(witness.clone())
                }
            });
            assert_eq!(result.unwrap_err(), fail_at);
            assert_eq!(attempted, fail_at + 1);
            assert_eq!(std::sync::Arc::strong_count(&witness), 1);
        }
    }

    #[test]
    fn qualified_owner_leases_real_lanes_through_abort_and_fence() -> Result<()> {
        struct TestDevice {
            _entry: ash::Entry,
            instance: Instance,
            device: Option<Device>,
        }
        impl Drop for TestDevice {
            fn drop(&mut self) {
                // The fixture is the only test publishing to the registry.
                // Drop its owner before destroying the device even on failure.
                let old = OWNER
                    .lock()
                    .ok()
                    .map(|mut registry| std::mem::replace(&mut *registry, Registration::Empty));
                drop(old);
                unsafe {
                    if let Some(device) = &self.device {
                        device.destroy_device(None);
                    }
                    self.instance.destroy_instance(None);
                }
            }
        }
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let mut gpu = TestDevice {
            _entry: entry,
            instance,
            device: None,
        };
        let (physical, family) = unsafe { gpu.instance.enumerate_physical_devices()? }
            .into_iter()
            .find_map(|physical| {
                unsafe {
                    gpu.instance
                        .get_physical_device_queue_family_properties(physical)
                }
                .iter()
                .position(|queue| {
                    queue.queue_count != 0 && queue.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                })
                .map(|family| (physical, family as u32))
            })
            .context("mode-7 Vulkan test requires graphics queue")?;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = gpu.device.insert(unsafe {
            gpu.instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?
        });
        let queue = unsafe { device.get_device_queue(family, 0) };
        let mut frames = unsafe { FrameCommands::new(device, queue, family)? };

        // Stock relative addresses, with distinct sentinels in the mode/size
        // region owned by the attacher rather than any Rust export.
        let mut title_slots = [
            0,
            0,
            0x1122_3344_5566_7788usize,
            0,
            0xaabb_ccdd,
            0,
            0,
            0,
            0x1234_5678,
        ];
        let image = title_slots.as_mut_ptr().expose_provenance() - (PE_SHIFT + *TITLE_OWNER);
        let mut shell = [0u64; SHELL_BYTES / 8];
        let shell_ptr = shell.as_mut_ptr().expose_provenance();
        let owner_pc = title_va(image, *OWNER_RETURN)?;
        let row_pc = title_va(image, *ROW_RETURN)?;
        let out = title_va(image, *TITLE_WRITE_PTR)?;
        let owner_slot = title_va(image, *TITLE_OWNER)? as *mut usize;
        let out_slot = out as *mut usize;
        let cursor = (shell_ptr + 0x20) as *mut u64;
        let map_a = image + 0x10000 + sv_core::sym!("Row180PostDepthMode7AnchorsAnchor34");
        let map_b = image + 0x10000 + sv_core::sym!("Row180PostDepthMode7AnchorsAnchor36");
        let close_a = image + 0x10000 + sv_core::sym!("Row180PostDepthMode7Address0622141A");
        let close_b = image + 0x10000 + sv_core::sym!("Row180PostDepthMode7Address08B7F93B");
        let classify =
            |image, shell| unsafe { skylinevice_row180_post_depth_mode7_owner(image, shell) };
        let map = |shell, out, pc, frame| unsafe {
            skylinevice_map_row180_post_depth_mode7(image, shell, out, pc, frame)
        };
        let range = |shell, base, first, end| unsafe {
            skylinevice_validate_row180_post_depth_mode7_range(image, shell, base, first, end)
        };
        let close =
            |shell, pc| unsafe { skylinevice_close_row180_post_depth_mode7(image, shell, pc) };
        let retire = || unsafe { skylinevice_retire_row180_post_depth_mode7(image, shell_ptr) };
        assert_eq!(classify(image, shell_ptr), 0);
        let never = || panic!("unqualified constructor tried to allocate");
        assert_eq!(
            unsafe { prepare(image, shell_ptr, ARGS.as_ptr(), owner_pc, row_pc + 1, never)? },
            0
        );
        let mut bad = ARGS;
        bad[6] ^= 1;
        assert!(
            unsafe { prepare(image, shell_ptr, bad.as_ptr(), owner_pc, row_pc, never) }.is_err()
        );
        let oom = || Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into());
        assert_eq!(
            unsafe { prepare(image, shell_ptr, ARGS.as_ptr(), owner_pc, row_pc, oom)? },
            3
        );
        assert_eq!(shell[3], 7);
        assert!(acquire(image, shell_ptr)?.is_none() && title_slots[0] == 0);
        assert_eq!(classify(image, shell_ptr), 3);
        assert_eq!(map(shell_ptr, out, map_a, 13), 2);
        unsafe { owner_slot.write(shell_ptr) };
        assert_eq!(classify(image, shell_ptr), 3);
        assert_eq!(map(shell_ptr, out, map_a, 13), 3);
        assert_eq!(map(shell_ptr, out, map_a + 1, 13), 2);
        assert_eq!(range(shell_ptr, 0, 0, 1), 2);
        assert_eq!(close(shell_ptr, close_a), 2);
        assert_eq!(unsafe { (cursor.read(), out_slot.read()) }, (0, 0));
        unsafe { owner_slot.write(0) };

        shell[3] = 0;
        assert_eq!(
            unsafe {
                prepare(image, shell_ptr, ARGS.as_ptr(), owner_pc, row_pc, || {
                    allocate_lanes(&gpu.instance, physical, device)
                })?
            },
            1
        );
        assert_eq!(shell, [0, 0, 0, 7, 0, 0, 0, 0]);
        assert_eq!(title_slots[0], 0);
        assert_eq!(classify(image, shell_ptr), 2);
        // Simulate the stock 025CEE94 store through the same address as the seam.
        unsafe { owner_slot.write(shell_ptr) };
        let owner = acquire(image, shell_ptr)?.context("native owner")?;
        assert!(acquire(image, shell_ptr + 8)?.is_none() && acquire(image + 1, shell_ptr).is_err());
        assert!(owner.select(0, 0, Selection::Current).is_err());
        let handles = owner.lanes.each_ref().map(|lane| lane.buffer.handle());
        assert!(handles[0] != handles[1] && handles[0] != handles[2] && handles[1] != handles[2]);
        assert_eq!(classify(image, shell_ptr), 1);
        assert_eq!(classify(image + 1, shell_ptr), 2);
        let mut stock_shell = [1u64, 2, 3, 7, 0, 0, 0, 0];
        let stock = stock_shell.as_mut_ptr().expose_provenance();
        assert_eq!(classify(image, stock), 0);
        assert_eq!(map(stock, 0, 0, 13), 0);
        assert_eq!(range(stock, 0, 100, 1), 0);
        assert_eq!(close(stock, 0), 0);
        assert_eq!(map(shell_ptr, out + 8, map_a, 13), 2);
        assert_eq!(map(shell_ptr, out, map_a - 0x10000, 13), 2);
        assert_eq!(map(shell_ptr, out, close_a, 13), 2);
        assert_eq!(range(shell_ptr, 0, 0, 1), 2);
        assert_eq!(close(shell_ptr, close_a), 2);
        unsafe { cursor.write(99) };
        assert_eq!(map(shell_ptr, out, map_a, 13), 2);
        assert_eq!(unsafe { (cursor.read(), out_slot.read()) }, (99, 0));
        unsafe { cursor.write(0) };
        assert_eq!(unsafe { (cursor.read(), out_slot.read()) }, (0, 0));

        // Seed both copies as if the stock 32-bit cursor and TLS tag were
        // saturated. The next frame opens lane zero, not (2^32 % 3).
        owner.lock()?.packed = u64::MAX;
        unsafe { cursor.write(u64::MAX) };
        assert_eq!(map(shell_ptr, out, map_a, 0), 1);
        let base = unsafe { out_slot.read() };
        assert_eq!((unsafe { cursor.read() }, base), (0, owner.lanes[0].mapped));
        assert_eq!(map(shell_ptr, out, map_b, 9), 3);
        assert_eq!(unsafe { (cursor.read(), out_slot.read()) }, (0, base));
        assert_eq!(range(shell_ptr, base, 1, 2), 1);
        assert_eq!(range(shell_ptr, base, ELEMENTS, ELEMENTS), 1);
        assert_eq!(range(shell_ptr, base, 2, 1), 2);
        assert_eq!(range(shell_ptr, base, 0, ELEMENTS + 1), 2);
        assert_eq!(range(shell_ptr, base + 16, 1, 2), 2);
        unsafe { out_slot.write(base + 16) };
        assert_eq!(range(shell_ptr, base + 16, 1, 2), 2);
        assert_eq!(map(shell_ptr, out, map_b, 9), 2);
        unsafe { out_slot.write(base) };
        unsafe { ((base + 16) as *mut u32).write(0x0123_4567) };
        assert_eq!(close(shell_ptr, close_a), 2);
        assert_eq!(retire(), 2);
        assert!(owner.select(0, 0, Selection::Current).is_err());
        unsafe { out_slot.write(0) }; // original 0622140A / 08B7F92B
        assert_eq!(retire(), 2);
        assert_eq!(close(shell_ptr, close_a + 1), 2);
        assert_eq!(range(shell_ptr, base, 1, 2), 2);
        assert_eq!(map(shell_ptr, out, map_b, 9), 3);
        assert_eq!(close(shell_ptr, close_a), 1);
        assert_eq!(close(shell_ptr, close_a), 2);
        assert_eq!(unsafe { ((base + 16) as *const u32).read() }, 0x0123_4567);
        let first = owner.select(0, 0, Selection::Current)?;
        let recording = frames.begin(0)?.context("first recording")?;
        let info = first.retain_for_recording(&mut frames, recording.key())?;
        assert_eq!(
            (info.buffer, info.offset, info.range),
            (handles[0], 0, 0x280000)
        );
        assert!(owner.begin_write(0, 0)?.is_none());
        assert_eq!(map(shell_ptr, out, map_b, 0), 3);
        unsafe { frames.abort(recording.key())? };
        assert_eq!(map(shell_ptr, out, map_b, 0), 1);
        let recording = frames.begin(0)?.context("replacement recording")?;
        assert!(
            first
                .retain_for_recording(&mut frames, recording.key())
                .is_err()
        );
        unsafe { out_slot.write(0) };
        assert_eq!(close(shell_ptr, close_b), 1);
        assert_eq!(
            &title_slots[2..],
            &[0x1122_3344_5566_7788, 0, 0xaabb_ccdd, 0, 0, 0, 0x1234_5678]
        );
        let latest = owner.select(0, 0, Selection::Current)?;
        assert_eq!(
            latest
                .retain_for_recording(&mut frames, recording.key())?
                .buffer,
            handles[0]
        );
        let submitted = unsafe { frames.submit(recording.key(), vk::SubmitInfo::default())? };
        assert!(owner.begin_write(0, 0)?.is_none());
        assert_eq!(map(shell_ptr, out, map_a, 1), 1); // different lane still writable
        let packed = unsafe { cursor.read() };
        assert_eq!(packed, (1 << 32) | 1);
        assert_eq!(unsafe { out_slot.read() }, owner.lanes[1].mapped);
        assert!(owner.select(packed, 1, Selection::Current).is_err());
        assert_eq!(
            owner.select(packed, 1, Selection::Previous)?.identity(),
            latest.identity()
        );
        unsafe { out_slot.write(0) };
        assert_eq!(close(shell_ptr, close_b), 1);
        assert_eq!(
            owner
                .select(packed, 1, Selection::Current)?
                .identity()
                .frame,
            1
        );
        drop(
            owner
                .begin_write(packed, 1)?
                .context("abortable lane-one write")?,
        );
        assert!(owner.select(packed, 1, Selection::Current).is_err());

        let pinned = Arc::downgrade(&owner.lanes[0]);
        let unused = Arc::downgrade(&owner.lanes[1]);
        assert_eq!(retire(), 1);
        assert_eq!(classify(image, shell_ptr), 2);
        assert_eq!(map(shell_ptr, out, map_a, 0), 2);
        assert_eq!(range(shell_ptr, base, 0, 1), 2);
        assert_eq!(close(shell_ptr, close_a), 2);
        assert_eq!(retire(), 2);
        unsafe { owner_slot.write(0) }; // stock teardown owns the clear
        assert!(owner.begin_write(packed, 1).is_err());
        drop(owner);
        assert!(unused.upgrade().is_none() && pinned.upgrade().is_some());
        assert!(frames.wait_complete(submitted, 5_000_000_000)?);
        assert!(pinned.upgrade().is_none() && acquire(image, shell_ptr)?.is_none());
        Ok(())
    }

    #[test]
    fn mode7_selection_wraps_before_modulo_and_compares_unsigned() {
        let packed = (u64::from(u32::MAX) << 32) | u64::from(u32::MAX);
        assert_eq!(advance(packed, u32::MAX), (packed, 0));
        assert_eq!(advance(packed, 0), (0, 0));
        assert_eq!(advance(0, 123), ((123 << 32) | 1, 1));
        assert_eq!(select_index(packed, 0, Selection::Current), 1);
        assert_eq!(select_index(packed, 0, Selection::Previous), 0);
        assert_eq!(select_index(packed, u32::MAX, Selection::Current), 0);
        assert_eq!(select_index(packed, u32::MAX, Selection::Previous), 1);
    }
}
