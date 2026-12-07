//! Row 189 BE44DB8 structured ring: stock CPU lane selection and upload,
//! native snapshots for all binders of each embedded view.
use super::*;

const CELL: usize = 0x0be4_4db8;
const STRIDE: usize = 20;
pub(super) const BYTES: usize = 256 * STRIDE;

unsafe fn word(base: usize, off: usize) -> usize {
    unsafe { ((base + off) as *const usize).read_unaligned() }
}

// The detour at 02F3FC79 relocates the call to 08541E80, so its return PC
// is not stable. The wrapper's own caller PC and the two callback PCs are.
pub(super) unsafe fn matches_frame(image: usize, frame: usize) -> bool {
    let elf = |pc: usize| pc.checked_sub(image + PE_SHIFT);
    unsafe {
        if frame == 0 || elf(word(frame, 8)) != Some(0x0532_618e) {
            return false;
        }
        let closure = word(frame, 0);
        if !matches!(elf(word(closure, 8)), Some(0x0854_1eaf | 0x0854_1ecf)) {
            return false;
        }
        let builder = word(word(closure, 0), 0);
        elf(word(builder, 8)) == Some(0x03c5_8e59)
    }
}

/// Keep the stock CPU copy, publishing the same lane's native snapshot before
/// the original unlock. Never write into a buffer retained by a recording.
/// # Safety
/// Live 01972560 registers after 0133E600 filled the stock write lock.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_row189_shell_write(
    image: usize,
    lock: usize,
    dst: usize,
    src: usize,
    len: usize,
) -> u32 {
    bridge("BE44DB8 writer", || unsafe {
        let object = word(lock, 0x30);
        let owned = with_owner(image, |owner| {
            Ok(owner
                .roots
                .get(&object)
                .is_some_and(|r| r.rotating_prefix.is_some()))
        })?;
        if owned != Some(true) {
            return Ok(STOCK);
        }
        let shell = word(image + PE_SHIFT, CELL);
        ensure!(
            shell != 0
                && (object == word(shell, 0) || object == word(shell, 8))
                && word(lock, 0) == dst
                && word(object, 0x18) == dst
                && dst != 0
                && src != 0
                && len != 0
                && len <= BYTES
                && len % STRIDE == 0
                && (dst.checked_add(len).is_some_and(|end| end <= src)
                    || src.checked_add(len).is_some_and(|end| end <= dst)),
            "BE44DB8 write does not match the selected lane and prefix"
        );
        with_startup_device(|instance, physical, device| {
            with_owner(image, |owner| {
                let root = owner
                    .roots
                    .get_mut(&object)
                    .context("BE44DB8 root retired during upload")?;
                let (previous, previous_mapping) = root
                    .rotating_prefix
                    .context("BE44DB8 uploader lost the lane")?;
                let prefix = previous.max(len);
                let mut replacement = if previous == 0 || Arc::get_mut(&mut root.buffer).is_none() {
                    let memory = instance.get_physical_device_memory_properties(physical);
                    Some(OwnedBuffer::allocate(
                        device,
                        &memory,
                        root.size,
                        vk::BufferUsageFlags::STORAGE_BUFFER
                            | vk::BufferUsageFlags::TRANSFER_SRC
                            | vk::BufferUsageFlags::TRANSFER_DST,
                        vk::MemoryPropertyFlags::HOST_VISIBLE
                            | vk::MemoryPropertyFlags::HOST_COHERENT,
                    )?)
                } else {
                    None
                };
                let mapped = match &mut replacement {
                    Some(buffer) => buffer.map_coherent()?,
                    None => previous_mapping as *mut u8,
                };
                // Copy raw bytes: caller-authored element padding need not be initialized.
                std::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, len);
                std::ptr::copy_nonoverlapping(dst as *const u8, mapped, prefix);
                if let Some(buffer) = replacement {
                    root.buffer = Arc::new(buffer);
                }
                root.rotating_prefix = Some((prefix, mapped.expose_provenance()));
                Ok(NATIVE)
            })?
            .context("BE44DB8 owner retired during upload")
        })
    })
}

/// Resolve the descriptor and resource lease under one owner lock. The stock
/// destroy can retire the embedded view independently of outstanding GPU work.
pub(crate) fn rotating_shell_binding(
    image: usize,
    aux: usize,
) -> Result<Option<(Descriptor, Arc<OwnedBuffer>)>> {
    let lease = with_owner(image, |owner| {
        let Some(view) = owner.views.get(&aux) else {
            return Ok(None);
        };
        let Some(root) = owner.roots.get(&view.obj) else {
            return Ok(None);
        };
        if root.rotating_prefix.is_none() {
            return Ok(None);
        }
        Ok(Some((owner.descriptor(aux)?, Arc::clone(&root.buffer))))
    })?;
    Ok(lease.flatten())
}
