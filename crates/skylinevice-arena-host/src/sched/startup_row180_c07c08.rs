//! Raw-view adapter for the keyed target buffer owner. No second allocation
//! or guest descriptor is created here.

use crate::startup_prim_keyedtarget::{acquire_transient_buffer, transient_buffer_interval};
use crate::startup_prim_rawview::RootBacking;
use std::sync::Arc;

/// Consult before row-252 placement in the existing raw-view root resolver.
/// View construction is pass-independent; recorders still have to admit the
/// actual pass through the keyed owner. The lease identity changes on every
/// replacement and cannot be recycled while an older view still owns it.
pub(crate) fn keyed_buffer_root(image: usize, backing: usize) -> Option<RootBacking> {
    let (id, first, last) = transient_buffer_interval(image, backing)?;
    let root = acquire_transient_buffer(image, backing, first).ok()?;
    if (root.id, root.first_pass, root.last_pass) != (id, first, last) {
        return None;
    }
    let lease = root.lease();
    let generation = Arc::as_ptr(&lease).cast::<()>().addr() as u64;
    Some(RootBacking {
        buffer: root.buffer,
        base: 0,
        size: root.size,
        generation,
        lease,
    })
}

/// The C09 binding reader needs the G3 registry; the standalone keyed fixture (`--cfg c07c08_fixture`)
/// compiles this file alone and does not link it.
#[cfg(not(c07c08_fixture))]
mod c09_bind {
    // ---------------------------------------------------------------------------
    // C09 sampled binding at 0633CB02
    // ---------------------------------------------------------------------------

    const SHIFT: usize = 0x10000;
    /// `mov rax,[0B3F53D0]` (the C09 typed-grid alias, guest cell null for a native owner) followed by
    /// `mov rax,[rax+28h]` and the slot-table store at `0633CB6E..0633CBAB`.
    pub(crate) static C09_BIND_SITE: std::sync::LazyLock<u32> =
        std::sync::LazyLock::new(|| sv_core::sym!("Row180C07c08C09BindAnchor21") as u32);
    pub(crate) static C09_BIND_CELL: sv_core::startup_symbols::Address =
        sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C07c08C09BindGlobal22"));
    /// `movzx ecx, word [..]` at `0633CB6E`: the sampled slot id the stock code binds `[cell]+28h` to.
    static C09_BIND_SLOT_WORD: sv_core::startup_symbols::Address =
        sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C07c08C09BindSlotWord"));

    static SELECTED: std::sync::Mutex<std::collections::BTreeMap<(usize, u16), usize>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());

    /// The native cell a sampled slot was last bound to by the C09 reader, for the native recorder.
    /// The stock slot table keeps a null descriptor for it; consumers resolve the cell through
    /// `startup_row180_ph_g3::view(image, cell).buffer.retain_for_recording(...)`.
    #[allow(dead_code)]
    pub(crate) fn selected_bind(image: usize, slot: u16) -> Option<usize> {
        SELECTED.lock().ok()?.get(&(image, slot)).copied()
    }

    fn guest<const N: usize>(image: usize, elf: usize) -> anyhow::Result<[u8; N]> {
        use anyhow::{Context, ensure};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn ReadProcessMemory(
                process: *mut std::ffi::c_void,
                address: *const u8,
                buffer: *mut u8,
                len: usize,
                read: *mut usize,
            ) -> i32;
        }
        let address = image
            .checked_add(SHIFT + elf)
            .context("guest address overflow")?;
        let mut bytes = [0u8; N];
        let mut read = 0;
        let ok = unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                address as *const u8,
                bytes.as_mut_ptr(),
                N,
                &mut read,
            )
        };
        ensure!(ok != 0 && read == N, "unreadable guest memory {address:#x}");
        Ok(bytes)
    }

    fn c09_bind(image: usize, site: u32, cell: u32) -> anyhow::Result<u32> {
        use anyhow::ensure;
        ensure!(image != 0, "missing title image");
        ensure!(
            site == *C09_BIND_SITE && cell as usize == *C09_BIND_CELL,
            "unknown C09 binding reader {site:08X}/{cell:08X}"
        );
        // Not a native-owned cell: the stock load and bookkeeping run unchanged.
        let Some(native) = crate::startup_row180_ph_g3::view(image, *C09_BIND_CELL)? else {
            return Ok(0);
        };
        ensure!(
            guest::<8>(image, *C09_BIND_CELL)? == [0; 8],
            "C09 view cell {C09_BIND_CELL:08X} has a conflicting guest handle"
        );
        let slot = u16::from_le_bytes(guest::<2>(image, *C09_BIND_SLOT_WORD)?);
        let _ = native;
        SELECTED
            .lock()
            .map_err(|_| anyhow::anyhow!("C09 selection lock poisoned"))?
            .insert((image, slot), *C09_BIND_CELL);
        Ok(1)
    }

    /// Thunk status at `0633CB02`: 0 stock replay, 1 native bind (the thunk supplies a null descriptor
    /// and rejoins the stock slot-table update at `0633CB6E`), 2 focused stop.
    #[unsafe(no_mangle)]
    pub unsafe extern "sysv64" fn skylinevice_row180_c09_bind(image: usize, site: u32, cell: u32) -> u32 {
        match c09_bind(image, site, cell) {
            Ok(status) => status,
            Err(error) => {
                eprintln!("SkylineVice C09 bind reader {site:08X}: {error:#}");
                2
            }
        }
    }

    #[cfg(test)]
    mod c09_tests {
        use super::*;

        #[test]
        fn selection_registry_is_keyed_by_image_and_slot() {
            SELECTED.lock().unwrap().insert((1, 7), *C09_BIND_CELL);
            assert_eq!(selected_bind(1, 7), Some(*C09_BIND_CELL));
            assert_eq!(selected_bind(2, 7), None);
            SELECTED.lock().unwrap().clear();
        }
    }
}
