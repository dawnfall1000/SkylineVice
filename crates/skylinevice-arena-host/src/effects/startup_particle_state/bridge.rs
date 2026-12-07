use super::{
    PARTICLE_STATE_COUNT, PARTICLE_STATE_STRIDE, ParticleStateBanks, ParticleStateRoot,
    ParticleStateView,
};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::skylinevice_startup_particle_effects_native;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x1_0000;
static CALLER_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row188189Row188189Anchor15") + PE_SHIFT);
static ROOT_SITES: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row188189StateRoot"), sv_core::sym!("Row188189StateRoot2")]);
static VIEW_SITES: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row188189StateView"), sv_core::sym!("Row188189StateView2")]);
static ROOT_SLOTS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("ParticleStateBridgeRootSlot0"), sv_core::sym!("ParticleStateBridgeRootSlot1")]);
static VIEW_SLOTS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("ParticleStateBridgeViewSlot0"), sv_core::sym!("ParticleStateBridgeViewSlot1")]);
static CLEANUP_SITES: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row188189Row188189Anchor44"), sv_core::sym!("Row188189Row188189Anchor45")]);

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const GUARD: u32 = 2;
const NATIVE_NULL: u32 = 3;
const STOCK_NULL_ROOT_TRAP: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Cold,
    Root,
    RootNull,
    View,
    ViewNull,
}

struct Owner {
    image: usize,
    resources: ParticleStateBanks,
    phases: [Phase; 2],
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

/// Bits 0 and 1 mark the claimed banks, including a failed native attempt.
/// Stock slots remain null and cannot be passed to a legacy consumer.
#[unsafe(no_mangle)]
pub static skylinevice_startup_particle_state_native: AtomicU8 = AtomicU8::new(0);

/// Register spill supplied by the fragment's `_SAVE`. Its original RSP is
/// 0xd0 bytes above the spill, after ten saved qwords and the guest red zone.
struct CallSpill(*const u64);

impl CallSpill {
    unsafe fn slot(&self, byte_offset: usize) -> u64 {
        unsafe { self.0.byte_add(byte_offset).read_unaligned() }
    }

    unsafe fn root_matches(&self) -> bool {
        unsafe {
            self.slot(0x20) as u32 == PARTICLE_STATE_COUNT // EDI
                && self.slot(0x28) as u32 == PARTICLE_STATE_STRIDE // ESI
                && self.slot(0x30) as u32 == 1 // EDX
                && self.slot(0x38) == 0 // RCX: source
                && self.slot(0x18) as u32 == 0x88 // R8D
                && self.slot(0x10) as u32 == 0 // R9D
                && self.slot(0xd0) == 0x2d // memory class
                && self.slot(0xd8) == 0
                && self.slot(0xe0) == 0 // existing root
        }
    }

    unsafe fn view_matches(&self) -> bool {
        unsafe {
            let descriptor = self.slot(0x28) as *const u32; // RSI
            self.slot(0x20) == 0 // native root leaves the legacy RDI null
                && self.slot(0x30) == 0 // RDX: existing view
                && !descriptor.is_null()
                && descriptor.read_unaligned() == 0
                && descriptor.add(1).read_unaligned() == u32::MAX
                && descriptor.add(2).read_unaligned() == 0
        }
    }
}

fn bank_for(sites: [usize; 2], site: usize) -> Result<usize> {
    sites
        .into_iter()
        .position(|candidate| candidate == site)
        .context("unknown particle state bank site")
}

fn native_caller(image: *const u8, caller: usize) -> bool {
    !image.is_null()
        && image.addr().checked_add((*CALLER_RETURN)) == Some(caller)
        && skylinevice_startup_particle_effects_native.load(Ordering::Acquire) != 0
}

unsafe fn slots_are_empty(image: *const u8, bank: usize) -> bool {
    unsafe {
        [ROOT_SLOTS[bank], VIEW_SLOTS[bank]]
            .into_iter()
            .all(|slot| image.add(slot + PE_SHIFT).cast::<usize>().read_unaligned() == 0)
    }
}

/// 0 replays the original root factory. 1 and 3 resume after it with a
/// null legacy RAX. 3 records the original allocation-null outcome separately
/// so the following view call can reach the original null-root diagnostic.
/// 2 is a bridge guard.
///
/// # Safety
/// Only the byte-checked allocator call-site hook supplies the arguments.
/// The title image, verified parent return, and original register and stack
/// spill must be live. The hook restores all original state for stock replay.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_particle_state_root(
    image: *const u8,
    caller: usize,
    site: usize,
    spill: *const u64,
) -> u32 {
    effect_bridge_result("startup particle state root", || {
        if !native_caller(image, caller) {
            return Ok(STOCK);
        }
        let bank = bank_for(*ROOT_SITES, site)?;
        ensure!(
            !spill.is_null() && unsafe { CallSpill(spill).root_matches() },
            "unexpected particle state factory inputs at ELF {site:#x}"
        );
        ensure!(
            unsafe { slots_are_empty(image, bank) },
            "particle state stock slots already occupied"
        );
        let mut active = OWNER.lock().ok().context("particle state lock poisoned")?;
        if active.is_none() {
            ensure!(bank == 0, "missing first particle state bank");
            *active = Some(Owner {
                image: image.addr(),
                resources: ParticleStateBanks::default(),
                phases: [Phase::Cold; 2],
            });
        }
        let owner = active.as_mut().unwrap();
        ensure!(
            owner.image == image.addr()
                && owner.phases[bank] == Phase::Cold
                && (bank == 0 || matches!(owner.phases[0], Phase::View | Phase::ViewNull)),
            "unexpected particle state root owner or ordering"
        );
        let (phase, result) = match owner.resources.allocate_root(bank) {
            Ok(()) => (Phase::Root, NATIVE),
            Err(error)
                if matches!(
                    error.downcast_ref::<vk::Result>(),
                    Some(
                        &vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | &vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | &vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                eprintln!("SkylineVice particle state root {bank} returned null: {error:#}");
                (Phase::RootNull, NATIVE_NULL)
            }
            Err(error) => return Err(error),
        };
        owner.phases[bank] = phase;
        skylinevice_startup_particle_state_native.fetch_or(1 << bank, Ordering::Release);
        Ok(result)
    })
    .unwrap_or(GUARD)
}

/// Same return codes as the root hook, with 4 replaying the stock view call
/// with its null legacy root to preserve ELF 0x0135E038. 3 is a null view
/// with a live native root. The root stays owned through title cleanup.
///
/// # Safety
/// The checked hook passes the original spill. RSI points to the live
/// twelve-byte range descriptor when this exact full-view call is reached.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_particle_state_view(
    image: *const u8,
    caller: usize,
    site: usize,
    spill: *const u64,
) -> u32 {
    effect_bridge_result("startup particle state view", || {
        if !native_caller(image, caller) {
            return Ok(STOCK);
        }
        let bank = bank_for(*VIEW_SITES, site)?;
        ensure!(
            !spill.is_null() && unsafe { CallSpill(spill).view_matches() },
            "unexpected particle state view inputs at ELF {site:#x}"
        );
        ensure!(
            unsafe { slots_are_empty(image, bank) },
            "particle state stock slots already occupied"
        );
        let mut active = OWNER.lock().ok().context("particle state lock poisoned")?;
        let owner = active
            .as_mut()
            .filter(|owner| owner.image == image.addr())
            .context("missing particle state view owner")?;
        match owner.phases[bank] {
            Phase::RootNull => Ok(STOCK_NULL_ROOT_TRAP),
            Phase::Root => match owner.resources.create_full_view(bank) {
                Ok(()) => {
                    owner.phases[bank] = Phase::View;
                    Ok(NATIVE)
                }
                Err(error) => {
                    eprintln!("SkylineVice particle state view {bank} returned null: {error:#}");
                    owner.phases[bank] = Phase::ViewNull;
                    Ok(NATIVE_NULL)
                }
            },
            _ => anyhow::bail!("unexpected particle state view ordering"),
        }
    })
    .unwrap_or(GUARD)
}

/// 0 permits the legacy read, 2 guards it. Slot is the verified, unshifted
/// ELF root or view address, selected before loading the legacy pointer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_startup_particle_state_reader(
    image: usize,
    slot: usize,
) -> u32 {
    effect_bridge_result("particle state legacy reader", || {
        let bank = bank_for(*ROOT_SLOTS, slot).or_else(|_| bank_for(*VIEW_SLOTS, slot))?;
        let active = OWNER.lock().ok().context("particle state lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(STOCK);
        };
        ensure!(
            owner.image == image,
            "unexpected particle state reader image"
        );
        Ok(if owner.phases[bank] == Phase::Cold {
            STOCK
        } else {
            GUARD
        })
    })
    .unwrap_or(GUARD)
}

/// The native consumer keeps its Arc through command recording and the last
/// accepted GPU use. Stock or uninitialized slots cannot return a lease.
pub(crate) fn startup_particle_state_root(
    image: usize,
    slot: usize,
) -> Result<Arc<ParticleStateRoot>> {
    let bank = bank_for(*ROOT_SLOTS, slot)?;
    OWNER
        .lock()
        .ok()
        .context("particle state lock poisoned")?
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.resources.banks[bank].root.clone())
        .context("missing native particle state root")
}

pub(crate) fn startup_particle_state_view(
    image: usize,
    slot: usize,
) -> Result<Arc<ParticleStateView>> {
    let bank = bank_for(*VIEW_SLOTS, slot)?;
    OWNER
        .lock()
        .ok()
        .context("particle state lock poisoned")?
        .as_ref()
        .filter(|owner| owner.image == image)
        .context("missing native particle state owner")?
        .resources
        .view(bank)
}

/// 0 continues the stock null-safe teardown. 2 guards a changed owner or
/// publication. The title cleanup detaches the bank. Accepted recordings
/// retain their own allocations until GPU retirement.
///
/// # Safety
/// The checked hook calls the exact teardown cut, after title submissions for
/// this bank have been stopped. The title image and slots remain live.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_particle_state(
    image: *const u8,
    site: usize,
) -> u32 {
    effect_bridge_result("retire startup particle state", || {
        let bank = bank_for(*CLEANUP_SITES, site)?;
        let mut active = OWNER.lock().ok().context("particle state lock poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(STOCK);
        };
        ensure!(
            owner.image == image.addr(),
            "unexpected particle state teardown owner"
        );
        if owner.phases[bank] != Phase::Cold {
            ensure!(
                unsafe { slots_are_empty(image, bank) },
                "particle state stock slots changed"
            );
            owner.resources.retire(bank)?;
            owner.phases[bank] = Phase::Cold;
            skylinevice_startup_particle_state_native.fetch_and(!(1 << bank), Ordering::Release);
        }
        if owner.phases == [Phase::Cold; 2] {
            *active = None;
        }
        Ok(STOCK)
    })
    .unwrap_or(GUARD)
}
