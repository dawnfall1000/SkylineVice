//! Native refresh of a CPU-backed structured child after a stock rotating copy.
//!
//! The engine startup slot table (shell cell ELF `0B10CAD8`, built by stock
//! `02F3FB60` mode 3 with the structured lane closure `05326140 -> 014C9990`)
//! keeps each lane's `+0x18` as plain title CPU memory: the `014C9BB4` cut
//! snapshots it into a separate native root, it is not a persistent mapping of
//! that root. The refresh function `05C74AD0` maps a lane through the generic
//! rotating lock `0133E600` (map cell `[rbp-0x50]`: `+0x00` = lane `+0x18`,
//! `+0x30` = lane) and copies the canonical source with `memcpy` at
//! `05C74B2A`. The cut after that copy re-uploads the whole lane backing into
//! the lane's native root, so the native buffer holds what stock just wrote.
use super::*;

enum Refresh {
    /// No native root for this lane (stock view, or the bind fell back).
    Stock,
    Copied,
    /// A recording still pins the current root allocation.
    Retained,
}

/// # Safety
/// `object` is the lane `0133E600` selected and `written` the destination stock
/// just filled (`[mapcell+0]`); the lane object and its backing are live.
unsafe fn lane_backing(object: usize, written: usize, size: u64) -> Result<&'static [u8]> {
    // SAFETY: caller contract (live lane object, 0x40+ bytes).
    let backing = unsafe { ((object + 0x18) as *const usize).read() };
    ensure!(
        backing != 0 && backing == written,
        "refresh copy at {written:#x} is not the lane backing {backing:#x}"
    );
    // SAFETY: the engine owns the backing for the object's logical size (= root size).
    Ok(unsafe { std::slice::from_raw_parts(backing as *const u8, size as usize) })
}

fn plain_root(root: &Root) -> Result<()> {
    ensure!(
        root.count_store.is_none() && root.rotating_prefix.is_none(),
        "lane root is a mapped count-store or rotating-prefix root"
    );
    Ok(())
}

/// Cut at ELF `05C74B2A` (after the stock `memcpy(lane+0x18, source, count << 9)`).
/// 0: the lane has no native root (stock continues). 1: the native root now
/// holds the lane backing. 2: the copy could not be mirrored (trap: the native
/// view would otherwise read stale content).
///
/// # Safety
/// Called on the title thread right after the stock copy with the live map cell
/// values; no other thread writes the lane backing during the call.
pub unsafe extern "sysv64" fn skylinevice_prim_misc_refresh_backing(
    image: usize,
    object: usize,
    written: usize,
) -> u32 {
    bridge("backing refresh", || {
        ensure!(image != 0 && object != 0 && object & 7 == 0, "refresh without image or lane object");
        let first = with_owner(image, |owner| {
            let Some(root) = owner.roots.get_mut(&object) else {
                return Ok(Refresh::Stock);
            };
            plain_root(root)?;
            // SAFETY: function contract.
            let bytes = unsafe { lane_backing(object, written, root.size) }?;
            match Arc::get_mut(&mut root.buffer) {
                // SAFETY: no recording holds this allocation (Arc unique).
                Some(buffer) => {
                    unsafe { buffer.write_prefix(bytes) }?;
                    root.initialized_bytes = bytes.len() as u64;
                    root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                    Ok(Refresh::Copied)
                },
                None => Ok(Refresh::Retained),
            }
        })?;
        match first {
            None | Some(Refresh::Stock) => Ok(STOCK),
            Some(Refresh::Copied) => Ok(NATIVE),
            // Lock order is renderer pool, then owner (as in the bind path).
            Some(Refresh::Retained) => with_startup_device(|instance, physical, device| {
                let done = with_owner(image, |owner| {
                    let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER
                        | vk::BufferUsageFlags::TRANSFER_SRC
                        | vk::BufferUsageFlags::TRANSFER_DST;
                    for view in owner.views.values().filter(|view| view.obj == object) {
                        ensure!(view.buffer_view.is_none(), "lane texel view binds the retained allocation");
                        if let Some(format) = view.format {
                            // SAFETY: valid instance/physical device of the renderer.
                            let features = unsafe {
                                instance.get_physical_device_format_properties(physical, format)
                            }
                            .buffer_features;
                            if features.contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER) {
                                usage |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
                            }
                        }
                    }
                    let Some(root) = owner.roots.get_mut(&object) else {
                        return Ok(STOCK); // retired between the two locks
                    };
                    plain_root(root)?;
                    // SAFETY: function contract.
                    let bytes = unsafe { lane_backing(object, written, root.size) }?;
                    if let Some(buffer) = Arc::get_mut(&mut root.buffer) {
                        // SAFETY: unique again; no recording holds it.
                        unsafe { buffer.write_prefix(bytes) }?;
                        root.initialized_bytes = bytes.len() as u64;
                        root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                        return Ok(NATIVE);
                    }
                    // Recordings keep the old allocation alive through their Arc;
                    // later resolves see the new handle (descriptor() reads it live).
                    // SAFETY: renderer device; same usage/memory contract as `bind`.
                    let mut buffer = unsafe {
                        let memory = instance.get_physical_device_memory_properties(physical);
                        OwnedBuffer::allocate(device, &memory, root.size.max(4), usage, vk::MemoryPropertyFlags::HOST_VISIBLE)
                    }?;
                    // SAFETY: fresh, unshared allocation.
                    unsafe { buffer.write_prefix(bytes) }?;
                    root.buffer = Arc::new(buffer);
                    root.generation = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                    root.initialized_bytes = bytes.len() as u64;
                    root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                    Ok(NATIVE)
                })?;
                Ok(done.unwrap_or(STOCK))
            }),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lane_without_native_root_replays_stock() {
        // A distinct image: no owner of it exists, so the cut never touches a root.
        let lane = vec![0u64; 8];
        let status = unsafe { skylinevice_prim_misc_refresh_backing(0x7ff0_0000_0000, lane.as_ptr() as usize, 0) };
        assert_eq!(status, STOCK);
    }

    #[test]
    fn missing_lane_is_refused() {
        assert_eq!(unsafe { skylinevice_prim_misc_refresh_backing(0x7ff0_0000_0000, 0, 0) }, STOP);
    }

    #[test]
    fn copy_must_target_the_lane_backing() {
        let backing = vec![0u8; 0x40];
        let mut lane = vec![0u64; 8];
        lane[3] = backing.as_ptr() as u64;
        let object = lane.as_ptr() as usize;
        assert!(unsafe { lane_backing(object, backing.as_ptr() as usize, 0x40) }.is_ok_and(|b| b.len() == 0x40));
        assert!(unsafe { lane_backing(object, backing.as_ptr() as usize + 8, 0x40) }.is_err());
        lane[3] = 0;
        assert!(unsafe { lane_backing(lane.as_ptr() as usize, 0, 0x40) }.is_err());
    }
}
