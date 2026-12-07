// Immutable five-vector constant at retail ELF 029945E4. No guest backing,
// buffer view, descriptor, or cache publication is manufactured.

use crate::sched::renderer_banks::with_startup_row180_semantic_fallback;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const BYTES: usize = 0x50;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;

// Keep guard identity independent of renderer availability. Renderer shutdown
// cannot reopen the title's legacy bind route to a still-published shell.
#[unsafe(no_mangle)]
pub static skylinevice_row180_semantic_fallback_owner: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
pub(crate) struct Resources(Option<(usize, usize, Arc<SemanticFallback>)>);

impl Resources {
    /// Call after draining frame leases, before destroying the renderer device.
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }
}

pub(crate) struct SemanticFallback(OwnedBuffer);

impl SemanticFallback {
    pub(crate) fn uniform(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.0.handle())
            .offset(0)
            .range(BYTES as u64)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        frame: FrameGeneration,
        commands: &mut FrameCommands,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

/// Lookup for a translated semantic consumer. It must still match the
/// reflected shader binding and retain the lease through GPU completion.
pub(crate) fn acquire(image: usize, shell: usize) -> Result<Option<Arc<SemanticFallback>>> {
    let candidate = with_startup_row180_semantic_fallback(|_, _, _, state| {
        Ok(state.0.as_ref().and_then(|(img, owner, resource)| {
            (*img == image && *owner == shell).then(|| resource.clone())
        }))
    })?;
    Ok(candidate.flatten())
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut core::ffi::c_void;
    fn ReadProcessMemory(
        process: *mut core::ffi::c_void,
        address: *const u8,
        buffer: *mut u8,
        size: usize,
        read: *mut usize,
    ) -> i32;
}

fn read<const N: usize>(address: usize) -> Result<[u8; N]> {
    let mut result = [0; N];
    let mut length = 0;
    // The title owns the pointer; use the OS readability check rather than
    // forming a Rust reference to a foreign span.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            result.as_mut_ptr(),
            N,
            &mut length,
        )
    };
    ensure!(
        ok != 0 && length == N,
        "unreadable title span {address:#x} ({N:#x} bytes)"
    );
    Ok(result)
}

fn owner_cell(image: usize) -> Result<usize> {
    ensure!(image != 0, "missing title image");
    image
        .checked_add(sv_core::sym!("Row180SemanticFallbackOwner") + 0x10000)
        .context("title owner cell overflow")
}

fn check_seed(seed: &[u8; BYTES]) -> Result<()> {
    ensure!(
        seed[..0x10] == [0xff; 0x10]
            && seed[0x10..0x48] == [0; 0x38]
            && seed[0x48..0x4c] == 1.0_f32.to_le_bytes()
            && seed[0x4c..] == [0; 4],
        "unexpected row 180 semantic seed"
    );
    Ok(())
}

fn seed_from(descriptor: usize) -> Result<[u8; BYTES]> {
    let desc = read::<0x25>(descriptor)?;
    ensure!(
        u64::from_le_bytes(desc[8..16].try_into()?) == BYTES as u64 && desc[16..] == [0; 21],
        "unexpected row 180 semantic source descriptor"
    );
    let source = usize::from_le_bytes(desc[..8].try_into()?);
    let seed = read::<BYTES>(source)?;
    check_seed(&seed)?;
    Ok(seed)
}

fn status(operation: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice row 180 semantic fallback {operation}: {error:#}");
            REJECT
        }
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_row180_semantic_fallback(
    image: usize,
    shell: usize,
    count: u32,
    stride: u32,
    mode: u32,
    descriptor: usize,
    flags: u32,
    tail: u32,
) -> u32 {
    status("prepare", || {
        ensure!(
            shell != 0 && usize::from_le_bytes(read(owner_cell(image)?)?) == shell,
            "factory did not receive the published owner shell"
        );
        let guest = read::<0x40>(shell)?;
        let native = skylinevice_row180_semantic_fallback_owner.load(Ordering::Acquire);
        ensure!(
            native == 0,
            "fallback already native; repeated producer would replace its shell"
        );
        if guest[8..12] != [0; 4] {
            // Exactly the preinitialized no-op branch in 02C1F392; do not
            // parse the descriptor or force its result on this branch.
            return Ok(STOCK);
        }
        ensure!(
            guest[8..] == [0; 0x38] && (count, stride, mode, flags, tail) == (5, 0x10, 0, 4, 0),
            "not the cold five-vector fallback contract"
        );
        let seed = seed_from(descriptor)?;
        with_startup_row180_semantic_fallback(|instance, physical, device, state| {
            ensure!(
                state.0.is_none(),
                "fallback renderer state already published"
            );
            // SAFETY: this is the active renderer's physical/logical device.
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BYTES as u64,
                    vk::BufferUsageFlags::UNIFORM_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            // Not yet shared or used by the GPU; flush if non-coherent.
            unsafe { buffer.write_full(&seed) }?;
            state.0 = Some((image, shell, Arc::new(SemanticFallback(buffer))));
            skylinevice_row180_semantic_fallback_owner.store(shell, Ordering::Release);
            eprintln!("SkylineVice row 180 seeded semantic fallback {BYTES:#x} bytes");
            Ok(NATIVE)
        })?
        .context("renderer unavailable")
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row180_semantic_fallback(
    image: usize,
    shell: usize,
) -> u32 {
    status("retire", || {
        let native = skylinevice_row180_semantic_fallback_owner.load(Ordering::Acquire);
        if native == 0 {
            return Ok(STOCK);
        }
        ensure!(
            native == shell && usize::from_le_bytes(read(owner_cell(image)?)?) == shell,
            "fallback retirement owner mismatch"
        );
        ensure!(
            read::<0x40>(shell)?[8..] == [0; 0x38],
            "native shell is no longer cold"
        );
        with_startup_row180_semantic_fallback(|_, _, _, state| {
            ensure!(
                state
                    .0
                    .as_ref()
                    .is_some_and(|(img, owner, _)| *img == image && *owner == shell),
                "fallback retirement renderer state mismatch"
            );
            state.clear(); // outstanding frame leases retain the allocation
            skylinevice_row180_semantic_fallback_owner.store(0, Ordering::Release);
            Ok(NATIVE)
        })?
        .context("renderer unavailable during fallback retirement")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_any_changed_seed_byte() {
        let mut seed = [0; BYTES];
        seed[..16].fill(0xff);
        seed[72..76].copy_from_slice(&0x3f800000_u32.to_le_bytes());
        assert!(check_seed(&seed).is_ok());
        for i in 0..BYTES {
            let mut changed = seed;
            changed[i] ^= 0x80;
            assert!(check_seed(&changed).is_err(), "byte {i}");
        }
        let mut descriptor = [0_u8; 0x25];
        descriptor[..8].copy_from_slice(&(seed.as_ptr() as usize).to_le_bytes());
        descriptor[8] = 0x50;
        let pointer = descriptor.as_ptr() as usize;
        assert_eq!(seed_from(pointer).unwrap(), seed);
        descriptor[0x24] = 1;
        assert!(seed_from(pointer).is_err());
        descriptor[0x24] = 0;
        descriptor[8] = 0x51;
        assert!(seed_from(pointer).is_err());
        assert!(seed_from(1).is_err());
        assert_eq!(descriptor[8], 0x51);
    }
}
