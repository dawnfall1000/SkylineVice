//! Row 180's cold `+0x98` subsurface parameter bank at ELF `0386EE38`.
//!
//! `05C7E740 → 08541E80 → 05C7E880 → 02C16D50` makes two private
//! `8 × 16` roots. No source copy or internal alias on this recipe. The
//! shell selector is zero (`0386EE26`, `05C7E7EC`), so `08541EA6` builds two
//! lanes. The stock CPU path selects the title epoch modulo two (`0133E660..72`),
//! obtains the backing at `0133E907` and writes all 128 bytes by `0133E264`.
//! `064AB179..BC` selects by the same modulo rule (`0021EC00`) and caches
//! the selected root in the constant-buffer table. No GPU use observed yet.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_targets::startup_row180_nested_subsurface::skylinevice_row180_nested_subsurface_active;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const SLOT_COUNT: usize = 2;
const SHELL_BYTES: usize = 0x40;
const SHELL_FLAGS: usize = 0x18;
const OWNER_CHILD: usize = 0x98;
const ELEMENTS: usize = 8;
const STRIDE: usize = 16;
pub(crate) const BACKING_BYTES: usize = ELEMENTS * STRIDE;

const FAILED: u32 = 0;
const READY: u32 = 1;
const TRAP: u32 = 2;

/// Title-visible count/stride object from 02C1F370. The stock writer follows
/// +0x18. Keep the staging bytes in this stable allocation, independent of
/// any GPU lease, with no console view, registry entry or ownership bit.
#[repr(C, align(16))]
struct CpuLane {
    vtable: usize,
    count: u32,
    stride: u16,
    flags: u16,
    kind: u16,
    registry: u16,
    reserved: u32,
    cpu: usize,
    console: [usize; 4],
    staging: UnsafeCell<[u8; BACKING_BYTES]>,
}

impl CpuLane {
    fn new() -> Box<Self> {
        let mut lane = Box::new(Self {
            vtable: 0,
            count: ELEMENTS as u32,
            stride: STRIDE as u16,
            flags: 4,
            kind: 0x1609, // structured | kind 1 | (mode 1 << 3), borrowed storage
            registry: 0,
            reserved: 0,
            cpu: 0,
            console: [0; 4],
            staging: UnsafeCell::new([0; BACKING_BYTES]),
        });
        lane.cpu = lane.staging.get().expose_provenance();
        lane
    }

    fn address(&self) -> usize {
        std::ptr::from_ref(self).expose_provenance()
    }

    /// # Safety
    /// The caller orders this read after the stock writer completes and
    /// before the next write to this lane. The registry lock alone cannot
    /// synchronize CPU stores performed by the title.
    unsafe fn completed_bytes(&self) -> [u8; BACKING_BYTES] {
        unsafe { self.staging.get().read() }
    }
}

struct Root {
    buffer: OwnedBuffer,
    written: Option<(u32, FrameGeneration)>,
}

struct Bank {
    owner: usize,
    shell: usize,
    records: [Box<CpuLane>; SLOT_COUNT],
    slots: [Arc<Root>; SLOT_COUNT],
}

// Kept for boot lifetime. Native teardown must quiesce the stock writers
// before releasing their CPU records.
static BANK: Mutex<Option<Bank>> = Mutex::new(None);

fn validate_recipe(args: [u32; 5]) -> Result<()> {
    ensure!(
        args == [0, ELEMENTS as u32, STRIDE as u32, 1, 4],
        "unexpected cold subsurface bank args: {args:?}"
    );
    Ok(())
}

fn allocate_slots<T>(mut allocate: impl FnMut() -> Result<T>) -> Result<[T; SLOT_COUNT]> {
    // 08541EA6 selects two lanes when ESI is zero. Drop the first on
    // second-lane failure before publishing either address.
    Ok([allocate()?, allocate()?])
}

fn allocate() -> Result<[Arc<Root>; SLOT_COUNT]> {
    with_startup_device(|instance, physical, device| {
        // SAFETY: the renderer pool owns and pins this physical/logical device.
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        allocate_slots(|| {
            // SAFETY: the memory properties correspond to this device. The title
            // populates its uniform data later; leave these bytes undefined now.
            let buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BACKING_BYTES as u64,
                    vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            Ok(Arc::new(Root {
                buffer,
                written: None,
            }))
        })
    })
}

fn allocation_refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

unsafe fn prepare(
    registry: &Mutex<Option<Bank>>,
    guard: &AtomicU8,
    owner: *const u8,
    shell: *mut u8,
    args: [u32; 5],
    allocate: impl FnOnce() -> Result<[Arc<Root>; SLOT_COUNT]>,
) -> Result<u32> {
    validate_recipe(args)?;
    ensure!(
        !owner.is_null() && !shell.is_null() && shell.addr() % 16 == 0,
        "bad cold subsurface bank address"
    );
    let mut registry = registry
        .lock()
        .map_err(|_| anyhow::anyhow!("cold subsurface bank lock poisoned"))?;
    ensure!(
        registry.is_none(),
        "cold subsurface bank reload requires native retirement"
    );
    // SAFETY: the checked detour supplies the live owner and exclusive shell.
    unsafe {
        ensure!(
            owner.add(OWNER_CHILD).cast::<*mut u8>().read_unaligned() == shell,
            "cold subsurface shell not published by this owner"
        );
        ensure!(
            shell.cast::<[u8; SHELL_BYTES]>().read() == [0; SHELL_BYTES],
            "cold subsurface shell is not zeroed"
        );
        // `08541E8E` writes the full flags word even on callback failure.
        shell
            .add(SHELL_FLAGS)
            .cast::<u32>()
            .write_unaligned(args[0]);
    }
    let slots = match allocate() {
        Ok(slots) => slots,
        Err(error) if allocation_refused(&error) => {
            eprintln!("SkylineVice: row 180 nested subsurface bank allocation refused: {error:#}");
            return Ok(FAILED);
        }
        Err(error) => return Err(error),
    };
    let records = std::array::from_fn(|_| CpuLane::new());
    let tokens = records.each_ref().map(|record| record.address());
    *registry = Some(Bank {
        owner: owner.addr(),
        shell: shell.addr(),
        records,
        slots,
    });
    // Activate all existing row 180 reader/teardown guards before publishing
    // the two CPU records. The zeroed third qword and owner+98 stay intact.
    guard.store(1, Ordering::Release);
    // SAFETY: this is the same exclusively writable 64-byte title shell.
    unsafe { shell.cast::<[usize; SLOT_COUNT]>().write_unaligned(tokens) };
    Ok(READY)
}

/// `0`/`1`: resume ELF `0386EE3D` with the returned AL; `2`: trap.
/// Stock TLS admission at `0386ED93..B9` has already initialized the TLS
/// handle, so the wrapper's AL=false check still enforces the stock failure.
///
/// # Safety
/// Call only after checking owner ELF `0BF1FDB0` and ancestry `0386E859`,
/// `0299784A` at the stock site. The owner must be readable through `+0x9F`;
/// `shell` must be its newly published, exclusive writable 64-byte child.
/// Args 1–6 are unchanged stock SysV registers; argument 7 is stock RBX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_nested_geometry(
    shell: *mut u8,
    selector: u32,
    count: u32,
    stride: u32,
    mode: u32,
    flags: u32,
    owner: *const u8,
) -> u32 {
    // SAFETY: the caller contract is exactly the one required by prepare.
    let result = std::panic::catch_unwind(|| unsafe {
        prepare(
            &BANK,
            &skylinevice_row180_nested_subsurface_active,
            owner,
            shell,
            [selector, count, stride, mode, flags],
            allocate,
        )
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice: row 180 nested subsurface bank rejected: {error:#}");
            TRAP
        }
        Err(_) => TRAP,
    }
}

fn slot(title_epoch: u32) -> usize {
    title_epoch as usize % SLOT_COUNT
}

impl Bank {
    fn validate_owner(&self, owner: usize, shell: usize) -> Result<()> {
        ensure!(
            self.owner == owner && self.shell == shell,
            "cold subsurface bank owner changed"
        );
        Ok(())
    }

    fn write(
        &mut self,
        title_epoch: u32,
        frame: FrameGeneration,
        bytes: &[u8; BACKING_BYTES],
    ) -> Result<()> {
        let root = Arc::get_mut(&mut self.slots[slot(title_epoch)])
            .context("cold subsurface uniform slot still recording or in flight")?;
        root.written = None;
        // SAFETY: the only path that exposes a buffer binding retains its Arc
        // through completion; uniqueness proves no recording or submit can use it.
        unsafe { root.buffer.write_full(bytes)? };
        root.written = Some((title_epoch, frame));
        Ok(())
    }

    /// # Safety
    /// The selected title writer has completed and cannot race this snapshot.
    unsafe fn snapshot(&mut self, title_epoch: u32, frame: FrameGeneration) -> Result<()> {
        let bytes = unsafe { self.records[slot(title_epoch)].completed_bytes() };
        self.write(title_epoch, frame, &bytes)
    }

    fn retain(
        &self,
        title_epoch: u32,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<vk::DescriptorBufferInfo> {
        let root = &self.slots[slot(title_epoch)];
        ensure!(
            root.written == Some((title_epoch, frame)),
            "cold subsurface uniform slot not written for this generation"
        );
        commands.retain(frame, root.clone())?;
        Ok(vk::DescriptorBufferInfo::default()
            .buffer(root.buffer.handle())
            .range(BACKING_BYTES as u64))
    }
}

/// Future native writer passes the complete stock payload and the exact
/// title epoch used by `0133E633..655`, independent of the host frame slot.
pub(crate) fn write_row180_nested_parameters(
    owner: usize,
    shell: usize,
    title_epoch: u32,
    frame: FrameGeneration,
    bytes: &[u8; BACKING_BYTES],
) -> Result<()> {
    let mut registry = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("cold subsurface bank lock poisoned"))?;
    let bank = registry.as_mut().context("missing cold subsurface bank")?;
    bank.validate_owner(owner, shell)?;
    bank.write(title_epoch, frame, bytes)
}

/// Snapshot the CPU record into the matching GPU slot before a native bind.
/// Publication alone never initializes a GPU slot.
///
/// # Safety
/// Caller must observe the end of 0133E1B0..0133E264 for this exact title
/// epoch and exclude the next stock write until this call returns.
#[allow(dead_code)] // 064AB179 is still guarded.
pub(crate) unsafe fn snapshot_row180_nested_parameters(
    owner: usize,
    shell: usize,
    title_epoch: u32,
    frame: FrameGeneration,
) -> Result<()> {
    let mut registry = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("cold subsurface bank lock poisoned"))?;
    let bank = owned(&mut registry, owner, shell)?;
    unsafe { bank.snapshot(title_epoch, frame) }
}

/// Only bind to the exact recording passed here. This pins the selected
/// slot through abort or queue retirement. Does not remove any title guards.
pub(crate) fn retain_row180_nested_parameters(
    owner: usize,
    shell: usize,
    title_epoch: u32,
    commands: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<vk::DescriptorBufferInfo> {
    let registry = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("cold subsurface bank lock poisoned"))?;
    let bank = registry.as_ref().context("missing cold subsurface bank")?;
    bank.validate_owner(owner, shell)?;
    bank.retain(title_epoch, commands, frame)
}

// ---- Row 181 mirror ancestry (`064AEA58`, `0699C0E3`) of the same cut ----
//
// The mirror owner is the heap `0xA0` object published at ELF `0BF6DD98` by
// `064AEA2D`. It gets its own registry so both banks can coexist; nothing
// here reads or writes row 180's `BANK` or its active flag. The mirror's own
// selected consumer is unresolved: `036A1281 -> 0133DEE0` is a static edge
// only, so the title-side owner loads stay fenced by
// `skylinevice_mirror_nested_bank_active`.
static MIRROR_BANK: Mutex<Option<Bank>> = Mutex::new(None);

/// Mirror sibling of [`skylinevice_prepare_row180_nested_geometry`], same
/// status contract: `0`/`1` resume ELF `0386EE3D` with that AL, `2` traps.
///
/// # Safety
/// Call only after the stock site checked ancestry `064AEA58`, `0699C0E3`
/// and `RBX == [image:0BF6DD98]`. The owner must be readable through `+0x9F`;
/// `shell` must be its newly published, exclusive writable 64-byte child.
/// Args 1–6 are unchanged stock SysV registers; argument 7 is stock RBX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_mirror_nested_geometry(
    shell: *mut u8,
    selector: u32,
    count: u32,
    stride: u32,
    mode: u32,
    flags: u32,
    owner: *const u8,
) -> u32 {
    use crate::startup_targets::startup_mirror_targets::{
        mirror_nested_owner_published, skylinevice_mirror_nested_bank_active,
    };
    let result = std::panic::catch_unwind(|| {
        mirror_nested_owner_published(owner.addr())?;
        // SAFETY: the caller contract is exactly the one required by prepare.
        unsafe {
            prepare(
                &MIRROR_BANK,
                &skylinevice_mirror_nested_bank_active,
                owner,
                shell,
                [selector, count, stride, mode, flags],
                allocate,
            )
        }
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice: mirror nested geometry bank rejected: {error:#}");
            TRAP
        }
        Err(_) => TRAP,
    }
}

fn owned<'a>(
    registry: &'a mut Option<Bank>,
    owner: usize,
    shell: usize,
) -> Result<&'a mut Bank> {
    let bank = registry.as_mut().context("missing cold geometry bank")?;
    bank.validate_owner(owner, shell)?;
    Ok(bank)
}

/// Owner-qualified writer for the mirror bank; see the row 180 sibling.
#[allow(dead_code)] // The mirror's selected CPU writer is still fenced.
pub(crate) fn write_mirror_nested_parameters(
    owner: usize,
    shell: usize,
    title_epoch: u32,
    frame: FrameGeneration,
    bytes: &[u8; BACKING_BYTES],
) -> Result<()> {
    let mut registry = MIRROR_BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("mirror cold geometry bank lock poisoned"))?;
    owned(&mut registry, owner, shell)?.write(title_epoch, frame, bytes)
}

/// Owner-qualified reader for the mirror bank; pins the slot to `commands`.
#[allow(dead_code)] // The mirror's selected GPU consumer is still fenced.
pub(crate) fn retain_mirror_nested_parameters(
    owner: usize,
    shell: usize,
    title_epoch: u32,
    commands: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<vk::DescriptorBufferInfo> {
    let mut registry = MIRROR_BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("mirror cold geometry bank lock poisoned"))?;
    owned(&mut registry, owner, shell)?.retain(title_epoch, commands, frame)
}

fn retire_from(
    registry: &Mutex<Option<Bank>>,
    owner: usize,
    shell: usize,
    title_slots: [usize; SLOT_COUNT],
) -> Result<Bank> {
    let mut registry = registry
        .lock()
        .map_err(|_| anyhow::anyhow!("cold geometry bank lock poisoned"))?;
    let bank = owned(&mut registry, owner, shell)?;
    ensure!(
        title_slots == bank.records.each_ref().map(|record| record.address()),
        "cold geometry shell no longer holds this bank's tokens"
    );
    ensure!(
        bank.slots.iter().all(|root| Arc::strong_count(root) == 1),
        "cold geometry slot still recording or in flight"
    );
    registry.take().context("missing cold geometry bank")
}

/// Owner-qualified retirement for a future native `064AECB0` replacement.
/// Refuses a foreign owner/shell, changed tokens, or any slot still pinned by
/// a recording or submit. On success the two shell slots are cleared before
/// the CPU records and roots drop. The shell and owner stay title-owned. The active flag is
/// left set because the sibling nested children remain native.
///
/// # Safety
/// `shell` must be the live, exclusively writable 64-byte title child.
/// All title reads and writes to its records must have completed.
#[allow(dead_code)] // No native mirror teardown is wired; `0699E602` stays fenced.
pub(crate) unsafe fn retire_mirror_nested_parameters(owner: usize, shell: *mut u8) -> Result<()> {
    ensure!(!shell.is_null(), "null mirror cold geometry shell");
    let slots = shell.cast::<[usize; SLOT_COUNT]>();
    // SAFETY: guaranteed readable and writable by the caller.
    let bank = retire_from(&MIRROR_BANK, owner, shell.addr(), unsafe {
        slots.read_unaligned()
    })?;
    // SAFETY: as above; no token outlives its root.
    unsafe { slots.write_unaligned([0; SLOT_COUNT]) };
    drop(bank);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_nested_geometry_is_separate_and_owner_qualified() -> Result<()> {
        #[repr(align(16))]
        struct Shell([u8; SHELL_BYTES]);
        let mut shell = Shell([0; SHELL_BYTES]);
        let child = shell.0.as_mut_ptr();
        let mut owner_mem = [0u8; OWNER_CHILD + 8];
        let owner = owner_mem.as_mut_ptr();
        unsafe {
            owner
                .add(OWNER_CHILD)
                .cast::<*mut u8>()
                .write_unaligned(child);
            // The export refuses an owner the mirror nested bank never keyed,
            // before touching the shell or either registry.
            assert_eq!(
                skylinevice_prepare_mirror_nested_geometry(child, 0, 8, 16, 1, 4, owner),
                TRAP
            );
            assert_eq!(child.cast::<[u8; SHELL_BYTES]>().read(), [0; SHELL_BYTES]);
        }
        assert!(MIRROR_BANK.lock().unwrap().is_none());
        // Refusal through a private registry reports stock AL=false and
        // leaves no bank; neither global registry nor guard is involved.
        let registry = Mutex::new(None);
        let guard = AtomicU8::new(0);
        let refuse = || Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into());
        assert_eq!(
            unsafe { prepare(&registry, &guard, owner, child, [0, 8, 16, 1, 4], refuse)? },
            FAILED
        );
        assert_eq!(guard.load(Ordering::Acquire), 0);
        let (own, shell) = (owner.addr(), child.addr());
        assert!(retire_from(&registry, own, shell, [0; SLOT_COUNT]).is_err());
        assert!(owned(&mut registry.lock().unwrap(), own, shell).is_err());
        assert!(unsafe { retire_mirror_nested_parameters(own, child) }.is_err());
        assert!(unsafe { retire_mirror_nested_parameters(own, std::ptr::null_mut()) }.is_err());
        Ok(())
    }

    #[test]
    #[ignore = "needs a Vulkan device and the process-global renderer pool"]
    fn mirror_nested_geometry_vulkan() -> Result<()> {
        use crate::renderer_resources::{
            create_startup_frame_commands, skylinevice_initialize_renderer_pool,
        };
        use crate::startup_targets::startup_mirror_targets::{
            skylinevice_create_mirror_nested_buffer, skylinevice_mirror_nested_bank_active,
        };
        assert!(skylinevice_initialize_renderer_pool(256));
        #[repr(align(16))]
        struct Shell([u8; SHELL_BYTES]);
        let mut child_mem = Shell([0; SHELL_BYTES]);
        let child = child_mem.0.as_mut_ptr();
        let mut owner_mem = [0u8; OWNER_CHILD + 8];
        let owner = owner_mem.as_mut_ptr();
        let (own, shell) = (owner.addr(), child.addr());
        let row180_before = BANK.lock().unwrap().is_some();
        let row180_flag = skylinevice_row180_nested_subsurface_active.load(Ordering::Acquire);
        let tokens = unsafe {
            owner
                .add(OWNER_CHILD)
                .cast::<*mut u8>()
                .write_unaligned(child);
            let prepare = |flags| {
                skylinevice_prepare_mirror_nested_geometry(child, 0, 8, 16, 1, flags, owner)
            };
            // Not yet the keyed nested owner.
            assert_eq!(prepare(4), TRAP);
            assert_eq!(skylinevice_mirror_nested_bank_active.load(Ordering::Acquire), 0);
            // A zero-sized stock request keys the owner without a resource.
            assert_eq!(skylinevice_create_mirror_nested_buffer(sv_core::sym!("Row181MirrorBuffersAnchor48"), own, 0, 8, 0), 0);
            assert_eq!(skylinevice_mirror_nested_bank_active.load(Ordering::Acquire), 1);
            assert_eq!(prepare(5), TRAP);
            assert_eq!(child.cast::<[u8; SHELL_BYTES]>().read(), [0; SHELL_BYTES]);
            assert_eq!(prepare(4), READY);
            assert_eq!(prepare(4), TRAP);
            assert_eq!(
                child
                    .add(SHELL_FLAGS)
                    .cast::<[u8; SHELL_BYTES - SHELL_FLAGS]>()
                    .read(),
                [0; SHELL_BYTES - SHELL_FLAGS]
            );
            assert_eq!(child.add(0x10).cast::<usize>().read_unaligned(), 0);
            child.cast::<[usize; SLOT_COUNT]>().read_unaligned()
        };
        for (i, &token) in tokens.iter().enumerate() {
            assert_ne!(token, 0);
            assert!(!tokens[..i].contains(&token));
        }
        // Row 180's singleton and flag are untouched, and its accessors do
        // not resolve the mirror owner.
        assert_eq!(BANK.lock().unwrap().is_some(), row180_before);
        assert_eq!(
            skylinevice_row180_nested_subsurface_active.load(Ordering::Acquire),
            row180_flag
        );
        let mut commands = create_startup_frame_commands()?;
        let frame = commands.begin(1)?.context("fixture frame busy")?.key();
        let payload = [0xA5; BACKING_BYTES];
        assert!(write_row180_nested_parameters(own, shell, 0, frame, &payload).is_err());
        assert!(write_mirror_nested_parameters(own + 1, shell, 0, frame, &payload).is_err());
        assert!(write_mirror_nested_parameters(own, shell + 16, 0, frame, &payload).is_err());
        assert!(retain_mirror_nested_parameters(own, shell, 0, &mut commands, frame).is_err());
        write_mirror_nested_parameters(own, shell, 0, frame, &payload)?;
        assert!(retain_mirror_nested_parameters(own + 1, shell, 0, &mut commands, frame).is_err());
        let binding = retain_mirror_nested_parameters(own, shell, 0, &mut commands, frame)?;
        assert_eq!(binding.range, 128);
        assert_ne!(binding.buffer, vk::Buffer::null());
        // Leased: neither rewrite nor retirement may proceed.
        assert!(write_mirror_nested_parameters(own, shell, 2, frame, &payload).is_err());
        unsafe {
            assert!(retire_mirror_nested_parameters(own, child).is_err());
            assert_eq!(child.cast::<[usize; SLOT_COUNT]>().read_unaligned(), tokens);
            commands.abort(frame)?;
            assert!(retire_mirror_nested_parameters(own + 1, child).is_err());
            // Changed title tokens are refused without dropping the roots.
            child.cast::<usize>().write_unaligned(tokens[0] ^ 8);
            assert!(retire_mirror_nested_parameters(own, child).is_err());
            child.cast::<usize>().write_unaligned(tokens[0]);
            retire_mirror_nested_parameters(own, child)?;
            assert_eq!(child.cast::<[u8; SHELL_BYTES]>().read(), [0; SHELL_BYTES]);
            assert!(retire_mirror_nested_parameters(own, child).is_err());
        }
        assert!(MIRROR_BANK.lock().unwrap().is_none());
        assert_eq!(skylinevice_mirror_nested_bank_active.load(Ordering::Acquire), 1);
        Ok(())
    }

    // 0133E907 maps child+18. Emulate the eight 16-byte stores without a
    // mutable reference to the record or access to the GPU allocation.
    unsafe fn stock_write(token: usize, payload: &[u8; BACKING_BYTES]) {
        let destination = unsafe { ((token + 0x18) as *const usize).read() };
        assert_ne!(destination, 0);
        assert_eq!(destination & 15, 0);
        for (i, chunk) in payload.chunks_exact(16).enumerate() {
            unsafe {
                std::ptr::copy_nonoverlapping(chunk.as_ptr(), (destination + i * 16) as *mut u8, 16);
            }
        }
    }

    #[test]
    fn row180_nested_geometry_stock_cpu_lanes() {
        let records = [CpuLane::new(), CpuLane::new()];
        let tokens = records.each_ref().map(|record| record.address());
        assert_ne!(tokens[0], tokens[1]);
        for (i, &token) in tokens.iter().enumerate() {
            assert_eq!(token & 15, 0);
            unsafe {
                assert_eq!(((token + 8) as *const u32).read(), 8);
                assert_eq!(((token + 0xc) as *const u16).read(), 16);
                assert_eq!(((token + 0xe) as *const u16).read(), 4);
                assert_eq!(((token + 0x10) as *const u16).read(), 0x1609);
                assert_eq!(((token + 0x12) as *const u16).read(), 0);
                assert_eq!(records[i].completed_bytes(), [0; BACKING_BYTES]);
            }
        }
        let payload = std::array::from_fn(|i| i as u8);
        unsafe {
            stock_write(tokens[slot(u32::MAX)], &payload);
            assert_eq!(records[1].completed_bytes(), payload);
            assert_eq!(records[0].completed_bytes(), [0; BACKING_BYTES]);
            stock_write(tokens[slot(2)], &[0x55; BACKING_BYTES]);
            assert_eq!(records[0].completed_bytes(), [0x55; BACKING_BYTES]);
            assert_eq!(records[1].completed_bytes(), payload);
        }
    }

    #[test]
    fn row180_nested_geometry_admission() {
        assert_eq!(SLOT_COUNT, 2);
        assert_eq!(BACKING_BYTES, 128);
        assert!(validate_recipe([0, 8, 16, 1, 4]).is_ok());
        for (index, _) in [0, 8, 16, 1, 4].iter().enumerate() {
            let mut changed = [0, 8, 16, 1, 4];
            changed[index] ^= 1;
            assert!(validate_recipe(changed).is_err());
        }
        assert_eq!([0, 1, 2, 3, 4, u32::MAX].map(slot), [0, 1, 0, 1, 0, 1]);
    }

    #[test]
    fn row180_nested_geometry_rolls_back_every_failed_root() {
        use std::cell::RefCell;
        struct Root<'a>(usize, &'a RefCell<Vec<usize>>);
        impl Drop for Root<'_> {
            fn drop(&mut self) {
                self.1.borrow_mut().push(self.0);
            }
        }
        for fail in 0..SLOT_COUNT {
            let dropped = RefCell::new(Vec::new());
            let mut attempts = 0;
            assert!(
                allocate_slots(|| {
                    let index = attempts;
                    attempts += 1;
                    ensure!(index != fail, "injected refusal");
                    Ok(Root(index, &dropped))
                })
                .is_err()
            );
            assert_eq!(attempts, fail + 1);
            assert_eq!(dropped.into_inner(), (0..fail).collect::<Vec<_>>());
        }
    }

    #[test]
    fn row180_nested_geometry_error_outcomes_keep_cpu_publication() -> Result<()> {
        #[repr(align(16))]
        struct Shell([u8; SHELL_BYTES]);
        let mut shell = Shell([0; SHELL_BYTES]);
        let child = shell.0.as_mut_ptr();
        let mut owner = [0u8; OWNER_CHILD + 8];
        let owner = owner.as_mut_ptr();
        let args = [0, 8, 16, 1, 4];
        let registry = Mutex::new(None);
        let guard = AtomicU8::new(0);
        let publish = unsafe { owner.add(OWNER_CHILD).cast::<*mut u8>() };
        let refuse = || Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into());
        unsafe {
            assert!(prepare(&registry, &guard, owner, child, args, refuse).is_err());
            publish.write_unaligned(child);
            child.add(0x3f).write(1);
            assert!(prepare(&registry, &guard, owner, child, args, refuse).is_err());
            assert_eq!(child.add(0x3f).read(), 1);
            child.add(0x3f).write(0);
            assert_eq!(
                prepare(&registry, &guard, owner, child, args, refuse)?,
                FAILED
            );
            assert!(
                prepare(&registry, &guard, owner, child, args, || {
                    Err(vk::Result::ERROR_DEVICE_LOST.into())
                })
                .is_err()
            );
            assert_eq!(publish.read_unaligned(), child);
            assert_eq!(child.cast::<[u8; SHELL_BYTES]>().read(), [0; SHELL_BYTES]);
        }
        assert!(registry.lock().unwrap().is_none());
        assert_eq!(guard.load(Ordering::Acquire), 0);
        Ok(())
    }

    #[test]
    #[ignore = "needs a Vulkan device and the process-global renderer pool"]
    fn row180_nested_geometry_vulkan() -> Result<()> {
        use crate::renderer_resources::{
            create_startup_frame_commands, skylinevice_initialize_renderer_pool,
        };
        assert!(skylinevice_initialize_renderer_pool(256));
        with_startup_device(|instance, physical, _| {
            let properties = unsafe { instance.get_physical_device_properties(physical) };
            eprintln!(
                "cold nested geometry fixture on {}",
                properties.device_name_as_c_str()?.to_string_lossy()
            );
            Ok(())
        })?;
        #[repr(align(16))]
        struct Shell([u8; SHELL_BYTES]);
        let mut child_mem = Shell([0; SHELL_BYTES]);
        let child = child_mem.0.as_mut_ptr();
        let mut owner_mem = [0u8; OWNER_CHILD + 8];
        let owner = owner_mem.as_mut_ptr();
        let tokens = unsafe {
            owner
                .add(OWNER_CHILD)
                .cast::<*mut u8>()
                .write_unaligned(child);
            assert_eq!(
                skylinevice_prepare_row180_nested_geometry(child, 0, 8, 16, 1, 5, owner),
                TRAP
            );
            assert_eq!(
                skylinevice_prepare_row180_nested_geometry(child, 0, 8, 16, 1, 4, owner),
                READY
            );
            assert_eq!(
                skylinevice_prepare_row180_nested_geometry(child, 0, 8, 16, 1, 4, owner),
                TRAP
            );
            assert_eq!(
                owner.add(OWNER_CHILD).cast::<*mut u8>().read_unaligned(),
                child
            );
            assert_eq!(
                child
                    .add(SHELL_FLAGS)
                    .cast::<[u8; SHELL_BYTES - SHELL_FLAGS]>()
                    .read(),
                [0; SHELL_BYTES - SHELL_FLAGS]
            );
            assert_eq!(child.add(0x10).cast::<usize>().read_unaligned(), 0);
            child.cast::<[usize; SLOT_COUNT]>().read_unaligned()
        };
        assert_eq!(
            skylinevice_row180_nested_subsurface_active.load(Ordering::Acquire),
            1
        );
        let mut commands = create_startup_frame_commands()?;
        let mut buffers = Vec::new();
        for title_epoch in 0..SLOT_COUNT as u32 {
            // Deliberately use a different host frame slot than the title epoch.
            let frame = commands
                .begin(title_epoch + 1)?
                .context("fixture frame busy")?
                .key();
            let write = |owner, shell, epoch| {
                write_row180_nested_parameters(owner, shell, epoch, frame, &[0xA5; BACKING_BYTES])
            };
            let own = owner.addr();
            let shell = child.addr();
            assert!(write(own + 1, shell, title_epoch).is_err());
            assert!(
                retain_row180_nested_parameters(own, shell, title_epoch, &mut commands, frame)
                    .is_err()
            );
            let payload = [0xA5 + title_epoch as u8; BACKING_BYTES];
            unsafe {
                stock_write(tokens[slot(title_epoch)], &payload);
                snapshot_row180_nested_parameters(own, shell, title_epoch, frame)?;
            }
            let check_readback = |expected: &[u8]| -> Result<()> {
                let registry = BANK.lock().unwrap();
                let root = &registry.as_ref().unwrap().slots[slot(title_epoch)];
                // No GPU writes to this uniform, no pending submit at call sites.
                assert!(unsafe { root.buffer.readback_matches(expected) }?);
                Ok(())
            };
            check_readback(&payload)?;
            assert!(
                retain_row180_nested_parameters(own, shell, title_epoch + 2, &mut commands, frame)
                    .is_err()
            );
            let binding =
                retain_row180_nested_parameters(own, shell, title_epoch, &mut commands, frame)?;
            assert_eq!(binding.range, 128);
            assert_ne!(binding.buffer, vk::Buffer::null());
            assert!(!buffers.contains(&binding.buffer));
            buffers.push(binding.buffer);
            // Stock may fill the CPU slot again while a recording pins its
            // previous GPU snapshot. The snapshot itself must still refuse.
            unsafe {
                stock_write(tokens[slot(title_epoch + 2)], &[0x5A; BACKING_BYTES]);
                assert!(snapshot_row180_nested_parameters(own, shell, title_epoch + 2, frame).is_err());
            }
            check_readback(&payload)?;
            assert!(write(own, shell, title_epoch + 2).is_err());
            if title_epoch == 0 {
                unsafe { commands.abort(frame)? };
            } else {
                let submitted = unsafe { commands.submit(frame, vk::SubmitInfo::default())? };
                assert!(write(own, shell, title_epoch + 2).is_err());
                assert!(unsafe {
                    snapshot_row180_nested_parameters(own, shell, title_epoch + 2, frame)
                }.is_err());
                assert!(commands.wait_complete(submitted, u64::MAX)?);
            }
            let next = commands
                .begin(title_epoch + 1)?
                .context("retired fixture frame busy")?
                .key();
            assert_ne!(frame, next);
            assert!(
                retain_row180_nested_parameters(own, shell, title_epoch, &mut commands, next)
                    .is_err()
            );
            unsafe { snapshot_row180_nested_parameters(own, shell, title_epoch + 2, next)? };
            check_readback(&[0x5A; BACKING_BYTES])?;
            unsafe { commands.abort(next)? };
        }
        let mut registry = BANK.lock().unwrap();
        let bank = registry.take().context("missing published fixture bank")?;
        assert_eq!(
            tokens,
            bank.records.each_ref().map(|record| record.address())
        );
        for (i, &token) in tokens.iter().enumerate() {
            assert_ne!(token, 0);
            assert!(!tokens[..i].contains(&token));
        }
        // Test-only cleanup once all fixture recordings have retired.
        unsafe {
            child
                .cast::<[usize; SLOT_COUNT]>()
                .write_unaligned([0; SLOT_COUNT])
        };
        skylinevice_row180_nested_subsurface_active.store(0, Ordering::Release);
        Ok(())
    }
}
