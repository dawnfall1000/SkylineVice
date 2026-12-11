//! Native publication of the FXDB constant-buffer record registry
//! `xmmword_E3F5100` ("FxdbCbRecordRegistry", r417 report).
//!
//! Stock `LoadMountedEffectDatabase` (08547EE0) builds it from the SGD side
//! records (08548EC8..08548FB4) and, under `RetailFxdbEffectPublicationLock`,
//! from each effect's constant-buffer items in `DeserializeFxdbEffect`
//! (0851F08D..0851F41A). Both native FXDB bridges return before that parse, so
//! the bridge thunks call [`skylinevice_publish_fxdb_cbuffer_registry`] on the
//! same title thread right after the native catalog of that mount is decoded. The replay
//! (`sv_effects::startup_cbuffer_registry::publish`) only calls stock code:
//! `RetailTlsAllocatorAllocate(size, 8)` (005D0100, the calling thread's
//! `[fs:-0x140]` allocator), `RetailTlsAllocatorFree` (003A4CA0), the stock
//! insert/grow `040407A0`, and the title lock 00001050/00001000. Records
//! therefore live in the title heap and the table's u32 offsets are relative
//! to `EffectRegistryRelativeBase` exactly as stock.
//!
//! `PrepareRetailFullReadyRotatingConstantBuffer` (0394F6A0, called at
//! 0654D070 after `LoadMountedEffectDatabase(.., 1)` returned on the same
//! thread) then builds the 124 rotating frame constant rows (0BF049B0) stock.
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use anyhow::{Context, Result, ensure};
use std::sync::Mutex;
use sv_effects::startup_cbuffer_registry::{
    self as registry, Published, ROW_KEY_COUNT, TitleRegistry,
};
use sv_effects::startup_effect_db::EffectCatalog;

const PE_BIAS: usize = 0x10000;

/// Init (mode 0) publication, kept for the summary after the full mount.
static INIT: Mutex<Option<Published>> = Mutex::new(None);

type Allocate = unsafe extern "sysv64" fn(usize, usize) -> usize;
type Free = unsafe extern "sysv64" fn(usize, usize);
/// `040407A0(out, key)`: out = `{table*, cap | idx << 32, inserted byte}`.
type Insert = unsafe extern "sysv64" fn(*mut [u64; 3], u32);
type Lock = unsafe extern "sysv64" fn(*mut u8);

struct Title {
    image: *mut u8,
    allocate: Allocate,
    free: Free,
    insert: Insert,
    lock: Lock,
    unlock: Lock,
    map: *mut u8,
    base: *const u64,
    publication_lock: *mut u8,
    out_of_range: bool,
}

unsafe fn stock<T: Copy>(image: *mut u8, va: usize, prologue: &[u8]) -> Result<T> {
    let at = unsafe { image.add(va + PE_BIAS) };
    ensure!(
        unsafe { std::slice::from_raw_parts(at, prologue.len()) } == prologue,
        "unexpected stock helper bytes at ELF {va:#010x}"
    );
    Ok(unsafe { std::mem::transmute_copy::<*mut u8, T>(&at) })
}

impl Title {
    unsafe fn bind(image: *mut u8) -> Result<Self> {
        let at = |va: usize| unsafe { image.add(va + PE_BIAS) };
        Ok(Self {
            image,
            // Prologues from the retail ELF (005D0100, 003A4CA0, 040407A0, 00001050, 00001000).
            allocate: unsafe {
                stock(image, sv_core::sym!("RetailTitleAlignedAlloc"), b"\x55\x48\x89\xe5\x41\x57\x41\x56")
            }?,
            free: unsafe { stock(image, sv_core::sym!("RetailTitleFree"), b"\x55\x48\x89\xe5\x41\x57\x41\x56") }?,
            insert: unsafe {
                stock(
                    image,
                    sv_core::sym!("InsertFxdbCbRecordRegistryKey"),
                    b"\x55\x48\x89\xe5\x41\x57\x41\x56\x53\x50\x89\xf0\xc1\xe8\x10\x31",
                )
            }?,
            lock: unsafe {
                stock(image, sv_core::sym!("PedSamplerStockReplayCall"), b"\x55\x48\x89\xe5\x41\x57\x41\x56")
            }?,
            unlock: unsafe {
                stock(image, sv_core::sym!("FrameEndDeferredMutationUnlock"), b"\x48\x8b\x07\x4c\x8b\x47\x08\xff")
            }?,
            map: at(sv_core::sym!("FxdbCbRecordRegistry")),
            base: at(sv_core::sym!("EffectRegistryRelativeBase")).cast(),
            publication_lock: at(sv_core::sym!("RetailFxdbEffectPublicationLock")),
            out_of_range: false,
        })
    }

    fn capacity(&self) -> u32 {
        unsafe { self.map.cast::<u32>().read() }
    }

    fn table(&self) -> *const [u32; 2] {
        unsafe { self.map.add(8).cast::<*const [u32; 2]>().read() }
    }

    fn base(&self) -> u64 {
        unsafe { self.base.read() }
    }

    fn row_keys(&self) -> [u32; ROW_KEY_COUNT] {
        unsafe {
            self.image
                .add(sv_core::sym!("RetailFullRotatingFrameConstantRowKeys") + PE_BIAS)
                .cast::<[u32; ROW_KEY_COUNT]>()
                .read_unaligned()
        }
    }
}

impl TitleRegistry for Title {
    fn allocate(&mut self, size: u32) -> usize {
        // 08548EE3 / 0851F29E: the calling thread's title allocator, align 8.
        unsafe { (self.allocate)(size as usize, 8) }
    }

    fn free(&mut self, record: usize, key: u32) {
        // 08548FD7: rdi = record, rsi = key (left over from the probe).
        unsafe { (self.free)(record, key as usize) }
    }

    fn find(&self, key: u32) -> Option<usize> {
        let table = self.table();
        registry::probe(self.capacity(), |index| {
            let [key, offset] = unsafe { table.add(index as usize).read() };
            (key, offset)
        }, key)
            .map(|offset| self.base().wrapping_add(u64::from(offset)) as usize)
    }

    fn insert(&mut self, key: u32, record: usize) {
        let mut out = [0u64; 3];
        unsafe { (self.insert)(&mut out, key) };
        // 08548F87..08548FA6: offset = (u32)record - (u32)base, 0 for null.
        let base = self.base();
        let offset = if record == 0 {
            0
        } else {
            if (record as u64).wrapping_sub(base) > u64::from(u32::MAX) && !self.out_of_range {
                self.out_of_range = true;
                eprintln!(
                    "SkylineVice FXDB cbuffer registry: record {record:#x} is not within 4 GiB above EffectRegistryRelativeBase {base:#x}"
                );
            }
            (record as u32).wrapping_sub(base as u32)
        };
        let index = (out[1] >> 32) as usize;
        unsafe { (out[0] as *mut u32).add(2 * index + 1).write(offset) };
    }

    fn first_qword(&self, record: usize) -> u64 {
        unsafe { (record as *const u64).read_unaligned() }
    }

    fn store(&mut self, record: usize, bytes: &[u8]) {
        let target = unsafe { std::slice::from_raw_parts_mut(record as *mut u8, bytes.len()) };
        target.copy_from_slice(bytes);
        registry::take_record_key(target);
    }

    fn lock_effects(&mut self) {
        unsafe { (self.lock)(self.publication_lock) }
    }

    fn unlock_effects(&mut self) {
        unsafe { (self.unlock)(self.publication_lock) }
    }
}

fn mounted_catalog(mode: u32) -> Result<std::sync::Arc<EffectCatalog>> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    let archive = archive.as_ref().context("missing native archive bank")?;
    Ok(match mode {
        0 => archive
            .composition
            .catalog
            .as_ref()
            .map(|(catalog, _)| std::sync::Arc::clone(catalog))
            .context("missing mounted init FXDB catalog")?,
        1 => archive
            .composition
            .full_effects
            .as_ref()
            .map(|full| std::sync::Arc::clone(&full.catalog))
            .context("missing mounted full FXDB catalog")?,
        _ => anyhow::bail!("unexpected FXDB mode {mode}"),
    })
}

/// Called by the FXDB bridge thunks on the loader's title thread, after the
/// native catalog of that mount is decoded (mode 0: after
/// `skylinevice_decode_startup_effect_stream`, before
/// `skylinevice_publish_effect_semantics` publishes the init owner the full
/// load requires; mode 1: after `skylinevice_load_full_effect_member`). `false` is a named refusal: the
/// thunk executes the stock `INT 41`.
///
/// # Safety
/// `image` is the live PE base; the caller is the title thread running the
/// mount, so `[fs:-0x140]` is its title allocator.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_fxdb_cbuffer_registry(
    image: *mut u8,
    mode: u32,
) -> bool {
    let result = std::panic::catch_unwind(|| -> Result<()> {
        let catalog = mounted_catalog(mode)?;
        let mut title = unsafe { Title::bind(image) }?;
        ensure!(title.base() != 0, "EffectRegistryRelativeBase is not initialized");
        let published = registry::publish(&catalog, &mut title)
            .map_err(|refusal| anyhow::anyhow!("{} {refusal}", catalog.logical_path))?;
        eprintln!(
            "SkylineVice FXDB cbuffer registry mode {mode} {}: {} records ({} side, {} inline), {} duplicate side, {} duplicate inline, {} unkeyed inline, {} references; registry {}/{}",
            catalog.logical_path,
            published.records(),
            published.side_inserted,
            published.inline_inserted,
            published.side_duplicates,
            published.inline_duplicates,
            published.inline_unkeyed,
            published.references,
            unsafe { title.map.add(4).cast::<u32>().read() },
            title.capacity(),
        );
        if mode == 0 {
            *INIT.lock().ok().context("cbuffer registry summary poisoned")? = Some(published);
            return Ok(());
        }
        let init = INIT
            .lock()
            .ok()
            .context("cbuffer registry summary poisoned")?
            .map_or(0, |init| init.records());
        let unresolved = registry::unresolved_row_keys(&title.row_keys(), &title);
        let count = unsafe { title.map.add(4).cast::<u32>().read() };
        eprintln!(
            "SkylineVice FXDB cbuffer registry: {count} records (init {init}, full {}), {ROW_KEY_COUNT} row keys resolved {}/{ROW_KEY_COUNT}{}",
            published.records(),
            ROW_KEY_COUNT - unresolved.len(),
            if unresolved.is_empty() {
                String::new()
            } else {
                format!(
                    "; unresolved {}",
                    unresolved
                        .iter()
                        .map(|(row, key)| format!("{row}:{key:#010x}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            },
        );
        Ok(())
    });
    match result {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice FXDB cbuffer registry refused: {error:#}");
            false
        }
        Err(_) => {
            eprintln!("SkylineVice FXDB cbuffer registry refused: panic");
            false
        }
    }
}
