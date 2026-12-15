//! Raw-view adapter for the keyed target buffer owner. No second allocation
//! or guest descriptor is created here.

use crate::startup_prim_keyedtarget::{acquire_transient_buffer, transient_buffer_interval};
use crate::startup_prim_rawview::RootBacking;
use std::sync::Arc;

// A texel mark permits both sampled and storage descriptors. Tie it to the
// keyed allocation so the mark expires when the last backing lease retires.
#[cfg(not(c07c08_fixture))]
fn texel_owner(
    usage: ash::vk::BufferUsageFlags,
    lease: &Arc<dyn Send + Sync>,
) -> Option<std::sync::Weak<dyn Send + Sync>> {
    use ash::vk::BufferUsageFlags as Usage;
    usage
        .contains(Usage::UNIFORM_TEXEL_BUFFER | Usage::STORAGE_TEXEL_BUFFER)
        .then(|| Arc::downgrade(lease))
}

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
    // 06301225 creates B3F0410. Its raw alias B3F0418 (0630124D) feeds
    // CS2705 USER2+0x50 as an R32_UINT storage texel buffer.
    #[cfg(not(c07c08_fixture))]
    if let Some(owner) = texel_owner(root.usage(), &lease) {
        crate::startup_texel_views::mark_texel_capable(root.buffer, owner);
    }
    let generation = Arc::as_ptr(&lease).cast::<()>().addr() as u64;
    Some(RootBacking {
        buffer: root.buffer,
        base: 0,
        size: root.size,
        generation,
        lease,
    })
}

#[cfg(all(test, not(c07c08_fixture)))]
#[test]
fn keyed_texel_mark_requires_both_roles_and_expires_with_backing() {
    use ash::vk::BufferUsageFlags as Usage;
    let lease: Arc<dyn Send + Sync> = Arc::new(());
    let sampled = Usage::UNIFORM_TEXEL_BUFFER;
    let storage = Usage::STORAGE_TEXEL_BUFFER;
    for role in [Usage::empty(), sampled, storage] {
        assert!(texel_owner(Usage::STORAGE_BUFFER | role, &lease).is_none());
    }
    let mark = texel_owner(Usage::STORAGE_BUFFER | sampled | storage, &lease).unwrap();
    assert!(Arc::ptr_eq(&lease, &mark.upgrade().unwrap()));
    drop(lease);
    assert!(mark.upgrade().is_none());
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
        let address = image
            .checked_add(SHIFT + elf)
            .context("guest address overflow")?;
        let mut bytes = [0u8; N];
        ensure!(
            sv_core::startup_title_memory::copy_title_span(address, &mut bytes),
            "unreadable guest memory {address:#x}"
        );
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
        // Phase 2: the cell holds the real engine record (the native view is keyed by it).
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
