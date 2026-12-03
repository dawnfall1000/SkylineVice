//! Mode-two particle draw storage and deferred renderer completion labels.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_lod_resources::LodMarkerRecipe as CompletionRecipe;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const BANK_RVA: usize = 0x0cdf_5c88;
const PAIR_RVAS: [usize; 2] = [0x0cdd_79d0, 0x0cdd_79d8];
const COUNT: u32 = 0x200;
const STRIDE: u32 = 0x10;
const BYTES: vk::DeviceSize = (COUNT * STRIDE) as vk::DeviceSize;
const MARKERS: [(u32, u32, u32); 4] = [
    (0x749a_dac4, 1, 2),
    (0xd91c_3cb8, 2, 1),
    (0xf8dc_d913, 1, 2),
    (0x510b_174e, 2, 1),
];

pub(crate) struct ParticleBankSlot(OwnedBuffer);

impl ParticleBankSlot {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.0.handle())
            .range(BYTES)
    }
}

struct Bank {
    shell: usize,
    slots: Option<[Arc<ParticleBankSlot>; 2]>,
}

struct Particles {
    image: usize,
    bank: Option<Bank>,
    pairs: [Option<usize>; 2],
    markers: [Option<Arc<CompletionRecipe>>; MARKERS.len()],
}

impl Particles {
    fn new(image: usize) -> Self {
        Self {
            image,
            bank: None,
            pairs: [None, None],
            markers: std::array::from_fn(|_| None),
        }
    }
}

static PARTICLES: Mutex<Option<Particles>> = Mutex::new(None);

/// One bit for admission at the stock bank producer, including an admitted
/// allocation failure. A failed bank has no slot lease.
#[unsafe(no_mangle)]
pub static skylinevice_startup_mode_two_particle_bank_native: AtomicU8 = AtomicU8::new(0);

/// Bits 0 through 3 identify the four independently registered labels.
#[unsafe(no_mangle)]
pub static skylinevice_startup_mode_two_particle_marker_mask: AtomicU8 = AtomicU8::new(0);

/// 1 succeeds, 0 preserves the original factory false, 2 rejects the inputs.
/// The caller retains its 0x40 shell and the original mode-zero slot selector.
///
/// # Safety
/// Only ELF 02F38ACA may pass the mapped image and published shell. Check
/// stock R9D=8 at the cut. For this bank, original mode=0 and source=null.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mode_two_particle_bank(
    image: *const u8,
    shell: *const u8,
    mode: u32,
    count: u32,
    stride: u32,
    source: *const u8,
) -> u32 {
    effect_bridge_result("startup particle bank", || {
        ensure!(
            mode == 0 && count == COUNT && stride == STRIDE && source.is_null(),
            "unexpected mode-two particle bank arguments"
        );
        ensure!(
            !image.is_null() && !shell.is_null(),
            "missing particle bank owner"
        );
        let root = unsafe { image.add(BANK_RVA).cast::<*const u8>().read_unaligned() };
        ensure!(root == shell, "particle bank shell changed");
        let children = unsafe { std::slice::from_raw_parts(shell, 0x40) };
        ensure!(
            children.iter().all(|&value| value == 0),
            "particle bank shell is not cold"
        );
        let mut active = PARTICLES
            .lock()
            .ok()
            .context("particle resource lock poisoned")?;
        let owner = active.get_or_insert_with(|| Particles::new(image.addr()));
        ensure!(
            owner.image == image.addr() && owner.bank.is_none(),
            "particle bank already belongs to an active owner"
        );

        let slots = with_startup_device(|instance, physical, device| {
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(
                BYTES <= u64::from(limits.max_storage_buffer_range),
                "particle bank exceeds Vulkan storage buffer range"
            );
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let allocate = || -> anyhow::Result<_> {
                let slot = unsafe {
                    OwnedBuffer::allocate(
                        device,
                        &memory,
                        BYTES,
                        vk::BufferUsageFlags::STORAGE_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
                }?;
                Ok(Arc::new(ParticleBankSlot(slot)))
            };
            let bank: anyhow::Result<_> = (|| Ok([allocate()?, allocate()?]))();
            match bank {
                Ok(slots) => Ok(Some(slots)),
                Err(error)
                    if matches!(
                        error.downcast_ref::<vk::Result>().copied(),
                        Some(
                            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                                | vk::Result::ERROR_TOO_MANY_OBJECTS
                        )
                    ) =>
                {
                    eprintln!("SkylineVice particle bank allocation refused: {error:#}");
                    Ok(None)
                }
                Err(error) => Err(error),
            }
        })?;
        let success = slots.is_some();
        owner.bank = Some(Bank {
            shell: shell.addr(),
            slots,
        });
        skylinevice_startup_mode_two_particle_bank_native.store(1, Ordering::Release);
        Ok(u32::from(success))
    })
    .unwrap_or(2)
}

/// Resolve the two-slot bank after the engine has chosen its write/read epoch.
/// The producer and draw must retain the lease through any queued access.
pub(crate) fn particle_bank_slot(image: usize, slot: usize) -> Option<Arc<ParticleBankSlot>> {
    let active = PARTICLES.lock().ok()?;
    let owner = active.as_ref().filter(|owner| owner.image == image)?;
    owner.bank.as_ref()?.slots.as_ref()?.get(slot).cloned()
}

/// Returns 1 on publication or 2 for an invalid producer. The original CPU
/// allocation owns each pair. A label's actual GPU completion state is
/// created by the recording producer when that label is finally used.
///
/// # Safety
/// Only the four opcode-checked callers 02F38B63/B7E/B9C/BB7 may invoke this
/// with the mapped image and the original readable RDI pair cell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mode_two_particle_marker(
    image: *const u8,
    cell: *const *const u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    effect_bridge_result("startup particle completion label", || {
        ensure!(
            !image.is_null() && !cell.is_null(),
            "missing particle completion label owner"
        );
        let index = MARKERS
            .iter()
            .position(|&recipe| recipe == (hash, kind, policy))
            .context("unexpected particle completion label recipe")?;
        let pair_index = index / 2;
        let pair = unsafe {
            image
                .add(PAIR_RVAS[pair_index])
                .cast::<*const *const u8>()
                .read_unaligned()
        };
        ensure!(
            !pair.is_null(),
            "original particle completion label pair is missing"
        );
        ensure!(
            unsafe { pair.add(index % 2) } == cell,
            "particle completion label cell lacks original ownership"
        );
        ensure!(
            unsafe { pair.read_unaligned().is_null() && pair.add(1).read_unaligned().is_null() },
            "particle completion label pair has legacy children"
        );

        let mut active = PARTICLES
            .lock()
            .ok()
            .context("particle resource lock poisoned")?;
        let owner = active.get_or_insert_with(|| Particles::new(image.addr()));
        ensure!(
            owner.image == image.addr()
                && owner.markers[index].is_none()
                && (index == 0 || owner.markers[index - 1].is_some()),
            "particle completion labels arrived out of order or with a different image"
        );
        ensure!(
            owner.pairs[pair_index].is_none_or(|address| address == pair.addr())
                && owner.pairs[1 - pair_index] != Some(pair.addr()),
            "particle completion label pair identity changed"
        );
        owner.pairs[pair_index] = Some(pair.addr());
        owner.markers[index] = Some(Arc::new(CompletionRecipe {
            name_hash: hash,
            kind: kind as u8,
            policy: policy as u8,
        }));
        skylinevice_startup_mode_two_particle_marker_mask.fetch_or(1 << index, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

pub(crate) fn particle_completion_recipe(
    image: usize,
    index: usize,
) -> Option<Arc<CompletionRecipe>> {
    let active = PARTICLES.lock().ok()?;
    let owner = active.as_ref().filter(|owner| owner.image == image)?;
    owner.markers.get(index)?.clone()
}

/// At 081E3C1B, before stock bank and pair cleanup. Returns 0 (stock), 1
/// (retired), or 2 (identity mismatch). Outstanding work retains its leases.
///
/// # Safety
/// The owner's mapped image and its original pointer cells must remain valid.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_mode_two_particles(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup particle resource retirement", || {
        let mut active = PARTICLES
            .lock()
            .ok()
            .context("particle resource lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(
            image.addr() == owner.image,
            "particle retirement image changed"
        );
        let read_root = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            owner
                .bank
                .as_ref()
                .is_none_or(|bank| read_root(BANK_RVA) == bank.shell)
                && owner
                    .pairs
                    .iter()
                    .zip(PAIR_RVAS)
                    .all(|(pair, rva)| pair.is_none_or(|address| read_root(rva) == address)),
            "particle retirement shell identity changed"
        );
        skylinevice_startup_mode_two_particle_bank_native.store(0, Ordering::Release);
        skylinevice_startup_mode_two_particle_marker_mask.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
