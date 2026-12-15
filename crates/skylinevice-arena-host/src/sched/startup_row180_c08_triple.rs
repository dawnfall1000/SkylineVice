//! Row 180 C08 dynamic typed-buffer triple (`0B3F4630` shell): native roots and raw views.
//!
//! Evidence: `target/handoff-row180-c08-triple.md` (ELF disassembly + Hex-Rays on a private copy of the
//! canonical `retail.i64`, re-derived by `test_ps5_row180_c08_triple.py`). ELF VAs; PE RVA = VA + 0x10000.
//!
//! What the triple is (static):
//! * `063294F8 call 025D3360(shell, 2, 0x2000, 8, 2, &{span,0x10000,0}; 2, 0x2d, 0, 0)` builds a 0x78-byte
//!   shell `{roots +0/+8/+10h, ring dwords +40h/+44h/+48h, read cursor +4Ch (=2), cursor +50h, flags +54h (=2: bit 3
//!   clear = 3 slots), raw views +58h/+60h/+68h}`. Each root is a `CreateRetailTypedDisplayGridBuffer` (`025D58D0`)
//!   record of 0x2000 elements x 8 bytes (kind 0x2D structured, flags word `0x1692`), CPU backing at root+18h, seeded
//!   with the builder's zero span. Each view is `0135DB40(root, {first 0, count 0xFFFFFFFF, sel 0}, prior 0)`.
//! * It is a **GPU-written, CPU-read ring** of `{u32 id, u32 epoch}` records. `632F110` (SR tracer recorder) records a
//!   *write* access (`RecordResourceAccessBookkeeping(.., 1, root, id, 0x85)`) on the view of the current slot and
//!   pointer-copies it into the bind slot `word 0B3F470E` (`ctx+39C0h`). `3256CB0` advances the cursor per
//!   `RendererFrameEpoch`, locks a slot through `133CA50 -> 133D230` (CPU pointer = root+18h), scans the 0x2000 records
//!   for `epoch == RendererFrameEpoch - 2` and appends the ids to the growable list `0B3F4638`.
//! * The stock root record (0x60 bytes: options 0x88 have bit 3 set, so `025D58D0` embeds the auxiliary view object at
//!   `root+40h` and points `root+28h` at it) is only dereferenced by the C08 consumers for: `[root+8]`,
//!   `[root+0Ch]&FFF`, `[root+10h]`, `[root+18h]`, `[root+30h]` (tag list), `[root+12h]` (resource id for the bookkeeping
//!   guard, 0 = skipped) and the vtable (`C95770`/`330C590` destroy). Nothing on the C08 paths reads the embedded
//!   auxiliary view; the stock constructor fills it through `014CA270` (legacy descriptor pool pop at `025D5AED`).
//!
//! Native service (this module): after the stock `025D3360` has returned (G5 admitted the three roots, which leaves
//! `[shell+0/8/10h]` and the views null) the C08 call-site return word `063294FD` publishes, per slot,
//! 1. an engine-owned **native root record** (0x60 bytes from the engine allocator `005D0100`, typed-grid vtable,
//!    count/stride/flags exactly as `025D58D0` stores them, id 0, non-owning flag 4 clear, `+18h` = the persistent host
//!    mapping of the G5 native buffer, the embedded auxiliary view object with its descriptor slot `aux+18h` null, i.e.
//!    no pool pop) into `[shell+8*slot]`; the stock lock, the size read and the destroy path then run unchanged on it;
//! 2. a raw view created by the stock engine primitive `0135DB40`, which the raw-view owner claims through the root
//!    resolver registered here (the root maps to the native buffer; `view+18h` stays null), into `[shell+58h+8*slot]`.
//!
//! No console pool slot, descriptor word or registry id is fabricated: the stock `1BCB3A0` registration is skipped
//! (id 0 makes `[root+12h]-1 >= [0E7BBC50]` true, so the bookkeeping guard skips) and `ReleaseRetailInlineImageDescriptor`
//! sees `view+18h == 0`. Anything that is not exactly the just-built C08 shell (other cell, flags, non-fresh ring, non-null
//! roots/views, missing native slots) is **skipped** and left to stock plus the null guards of
//! `attach_ps5_row180_c08_readers`; a view failure rolls the publication back.
//!
//! Not done (next cuts): GPU completion gating for the CPU read (`epoch - 2` is the engine's own latency, the native
//! tracer recorder must retire its submission before the third frame), binding the view in the native tracer dispatch.

#![allow(unexpected_cfgs)] // `c08_standalone` is set only by the fixture harness

use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::Arc;

pub(crate) const ELF_TO_PE: usize = 0x10000;
/// Global shell pointer stored by the builder at `063294CA` before the call.
pub(crate) static SHELL_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C08TripleShellCell"));
/// Enclosing return word of the C08 call `063294F8 call 025D3360` (publication site).
#[allow(dead_code)]
pub(crate) const BUILDER_RET: u32 = 0x0632_94FD;
pub(crate) const SLOTS: usize = 3;
pub(crate) const ROOT_COUNT: u32 = 0x2000;
pub(crate) const ROOT_STRIDE: u32 = 8;
pub(crate) const ROOT_BYTES: u64 = 0x1_0000;
pub(crate) const ROOT_RECORD: usize = 0x60;
const ROOT_ALIGN: usize = 8;
/// `025D5982 lea rax,[rip+7E05967h]` -> typed-grid root vtable (slot 1 = `002F0BE0`, the default destroy).
pub(crate) const ROOT_VTABLE_ELF: usize = 0x0A3D_B2F0;
/// `025D59BA lea rcx,[rip+7DC341Fh]` -> vtable of the embedded auxiliary view object (`root+40h`).
pub(crate) const AUX_VTABLE_ELF: usize = 0x0A39_8DE0;
/// `word [rbx+10h]` stored by `025D5A5C` for (stack 0x2D, kind 2, r9 2): `0x2D<<7 | (2<<3)&18h | 2`.
pub(crate) const ROOT_FLAGS: u16 = 0x1692;
/// `word [rbx+0Eh]` = options `0x88 | 0x80`.
pub(crate) const ROOT_OPTS: u16 = 0x0088;
pub(crate) const ALLOC_ENTRY: u32 = 0x005D_0100;
pub(crate) const FREE_SIZED: u32 = 0x003A_4CA0;
pub(crate) static RAW_VIEW_ENTRY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimRawviewRaw"));
pub(crate) const VIEW_DESTROY: u32 = 0x01BC_9F00;

// shell fields (025D3360)
pub(crate) const SH_ROOT: usize = 0;
pub(crate) const SH_RING: usize = 0x40;
pub(crate) const SH_READ_CURSOR: usize = 0x4c;
pub(crate) const SH_CURSOR: usize = 0x50;
pub(crate) const SH_FLAGS: usize = 0x54;
pub(crate) const SH_VIEW: usize = 0x58;
pub(crate) const SHELL_FLAGS: u32 = 2;

/// One native slot of the G5 triple (G5 owns allocation and lifetime; this is a lease).
#[derive(Clone)]
pub(crate) struct TripleSlot {
    pub(crate) buffer: vk::Buffer,
    pub(crate) base: vk::DeviceSize,
    /// Persistent coherent host address of this slot, not the slab mapping base.
    pub(crate) host: usize,
    pub(crate) size: u64,
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) lease: Arc<dyn Send + Sync>,
}

/// Source of the native slots (production: the G5 bank).
pub(crate) trait Source {
    fn slot(&self, image: usize, shell: usize, slot: u32) -> Result<Option<TripleSlot>>;
    /// Release pending producer ownership after the cold slots were read.
    /// `true` identifies an actual native allocation failure, not an unknown caller.
    fn finish(&self, _image: usize, _shell: usize) -> Result<bool> { Ok(false) }
}

/// Guest memory and engine primitives (production: the live process; tests: a model).
pub(crate) trait Guest {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()>;
    /// `005D0100(size, align)`, the allocator `025D58D0` uses for the root record; 0 on failure.
    fn alloc(&mut self, image: usize, size: usize, align: usize) -> Result<usize>;
    /// `003A4CA0(ptr, size)`, the sized free of the same record.
    fn free(&mut self, image: usize, ptr: usize, size: usize) -> Result<()>;
    /// `0135DB40(root, recipe, prior)`; the recipe array is readable by the stock constructor. 0 on failure.
    fn raw_view(
        &mut self,
        image: usize,
        root: usize,
        recipe: &mut [u32; 3],
        prior: usize,
    ) -> Result<usize>;
    /// `01BC9F00(view)`, the stock view destroy (rollback only).
    fn view_destroy(&mut self, image: usize, view: usize) -> Result<()>;
    /// A root was just inserted into the registry under construction. The stock raw-view primitive re-enters the
    /// raw-view owner, which resolves the root while the caller still holds the registry guard; the production guest
    /// stages the root so that re-entrant resolution on this thread never takes the (non-reentrant) registry lock.
    fn root_staged(&mut self, _image: usize, _root: usize, _slot: &TripleSlot, _generation: u64) {}
}

fn u64_at<G: Guest + ?Sized>(g: &G, a: usize) -> Result<u64> {
    let mut b = [0; 8];
    g.read(a, &mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn u32_at<G: Guest + ?Sized>(g: &G, a: usize) -> Result<u32> {
    let mut b = [0; 4];
    g.read(a, &mut b)?;
    Ok(u32::from_le_bytes(b))
}

/// Fresh engine record of one native root, exactly the fields `025D58D0` leaves for kind 0x2D / typed, flag 4 clear.
pub(crate) fn root_record(
    rec: usize,
    vtable: usize,
    aux_vtable: usize,
    host: usize,
) -> [u8; ROOT_RECORD] {
    let mut r = [0u8; ROOT_RECORD];
    r[0..8].copy_from_slice(&(vtable as u64).to_le_bytes());
    r[8..12].copy_from_slice(&ROOT_COUNT.to_le_bytes());
    r[0xc..0xe].copy_from_slice(&(ROOT_STRIDE as u16).to_le_bytes());
    r[0xe..0x10].copy_from_slice(&ROOT_OPTS.to_le_bytes());
    r[0x10..0x12].copy_from_slice(&ROOT_FLAGS.to_le_bytes());
    // +12h id word stays 0: no registry entry, the bookkeeping guard skips it.
    r[0x18..0x20].copy_from_slice(&(host as u64).to_le_bytes());
    // flag 8: `[root+28h] = root+40h`, the embedded auxiliary view object (025D59B7..025D59E4, 025D5A9E..025D5AB0).
    r[0x28..0x30].copy_from_slice(&((rec + 0x40) as u64).to_le_bytes());
    r[0x40..0x48].copy_from_slice(&(aux_vtable as u64).to_le_bytes());
    r[0x48..0x50].copy_from_slice(&(rec as u64).to_le_bytes()); // aux+8 = root
    r[0x50..0x52].copy_from_slice(&0x14u16.to_le_bytes()); // aux+10h type 0x14
    r[0x52..0x56].copy_from_slice(&u32::MAX.to_le_bytes()); // aux+12h id -1
    r[0x56..0x58].copy_from_slice(&u16::MAX.to_le_bytes()); // aux+16h -1
    // aux+18h (descriptor slot, +58h) stays null: the pool pop is the console half
    r
}

#[derive(Clone)]
struct Entry {
    shell: usize,
    slot: usize,
    data: TripleSlot,
    generation: u64,
}

/// `(image, root record) -> native slot`.
#[derive(Default)]
pub(crate) struct Registry {
    roots: BTreeMap<(usize, usize), Entry>,
    next_generation: u64,
}

impl Registry {
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    fn forget_shell(&mut self, image: usize, shell: usize) {
        self.roots
            .retain(|(i, _), e| !(*i == image && e.shell == shell));
    }

    /// The native slot behind `root` while the guest still holds that root at `[shell+8*slot]`.
    pub(crate) fn lookup<G: Guest + ?Sized>(
        &self,
        g: &G,
        image: usize,
        root: usize,
    ) -> Option<(TripleSlot, u64)> {
        let e = self.roots.get(&(image, root))?;
        let live = u64_at(g, e.shell + SH_ROOT + 8 * e.slot).ok()? as usize;
        (live == root).then(|| (e.data.clone(), e.generation))
    }

    pub(crate) fn clear(&mut self) -> bool {
        let live = !self.roots.is_empty();
        self.roots.clear();
        live
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Not this publication: stock (and the null guards) continue unchanged.
    Skipped(&'static str),
    Published,
}

/// Publication at the return word of the C08 `025D3360` call (`rax` = shell).
pub(crate) fn publish<G: Guest, S: Source>(
    reg: &mut Registry,
    guest: &mut G,
    src: &S,
    image: usize,
    shell: usize,
) -> Result<Outcome> {
    ensure!(
        image != 0 && shell != 0,
        "C08 triple: missing image or shell"
    );
    let cell = u64_at(guest, image + ELF_TO_PE + (*SHELL_CELL) as usize)? as usize;
    if cell != shell {
        return Ok(Outcome::Skipped("shell is not the C08 global"));
    }
    if u32_at(guest, shell + SH_FLAGS)? != SHELL_FLAGS
        || u32_at(guest, shell + SH_READ_CURSOR)? != 2
        || u32_at(guest, shell + SH_CURSOR)? != 0
    {
        return Ok(Outcome::Skipped("shell ring is not freshly initialised"));
    }
    for i in 0..SLOTS {
        if u32_at(guest, shell + SH_RING + 4 * i)? != 0 {
            return Ok(Outcome::Skipped("ring word not zero"));
        }
        if u64_at(guest, shell + SH_ROOT + 8 * i)? != 0
            || u64_at(guest, shell + SH_VIEW + 8 * i)? != 0
        {
            return Ok(Outcome::Skipped("stock owns a root or view"));
        }
    }
    let mut slots = Vec::with_capacity(SLOTS);
    for i in 0..SLOTS {
        slots.push(src.slot(image, shell, i as u32)?);
    }
    if src.finish(image, shell)? {
        return Ok(Outcome::Skipped("native slot allocation failed"));
    }
    if slots.iter().all(Option::is_none) {
        // G5 declined or its native allocation failed: stock null roots and the original failure path.
        return Ok(Outcome::Skipped("no native slots"));
    }
    ensure!(
        slots.iter().all(Option::is_some),
        "C08 triple: mixed native and missing slots"
    );
    let slots: Vec<TripleSlot> = slots.into_iter().flatten().collect();
    for s in &slots {
        ensure!(
            s.host != 0 && s.size == ROOT_BYTES && s.count == ROOT_COUNT && s.stride == ROOT_STRIDE,
            "C08 triple: native slot geometry {}x{} ({:#x} bytes, host {:#x})",
            s.count,
            s.stride,
            s.size,
            s.host
        );
    }
    let vtable = image + ELF_TO_PE + ROOT_VTABLE_ELF;
    let aux_vtable = image + ELF_TO_PE + AUX_VTABLE_ELF;

    reg.forget_shell(image, shell);
    let mut roots = [0usize; SLOTS];
    let mut views = [0usize; SLOTS];
    let result = (|| -> Result<bool> {
        for i in 0..SLOTS {
            let rec = guest.alloc(image, ROOT_RECORD, ROOT_ALIGN)?;
            if rec == 0 {
                return Ok(false);
            }
            roots[i] = rec;
            guest.write(rec, &root_record(rec, vtable, aux_vtable, slots[i].host))?;
            reg.next_generation += 1;
            reg.roots.insert(
                (image, rec),
                Entry {
                    shell,
                    slot: i,
                    data: slots[i].clone(),
                    generation: reg.next_generation,
                },
            );
            guest.root_staged(image, rec, &slots[i], reg.next_generation);
        }
        // Publish the roots first: the raw-view owner resolves the root through this registry.
        for i in 0..SLOTS {
            guest.write(shell + SH_ROOT + 8 * i, &(roots[i] as u64).to_le_bytes())?;
        }
        for i in 0..SLOTS {
            let mut recipe = [0u32, u32::MAX, 0];
            let view = guest.raw_view(image, roots[i], &mut recipe, 0)?;
            if view == 0 {
                return Ok(false);
            }
            views[i] = view;
        }
        for i in 0..SLOTS {
            guest.write(shell + SH_VIEW + 8 * i, &(views[i] as u64).to_le_bytes())?;
        }
        Ok(true)
    })();
    match result {
        Ok(true) => Ok(Outcome::Published),
        other => {
            // Roll back to the stock failure shape: null cells, nothing registered, nothing leaked.
            for i in 0..SLOTS {
                guest.write(shell + SH_VIEW + 8 * i, &0u64.to_le_bytes())?;
                guest.write(shell + SH_ROOT + 8 * i, &0u64.to_le_bytes())?;
            }
            reg.forget_shell(image, shell);
            for i in 0..SLOTS {
                if views[i] != 0 {
                    guest.view_destroy(image, views[i])?;
                }
                if roots[i] != 0 {
                    guest.free(image, roots[i], ROOT_RECORD)?;
                }
            }
            match other {
                Ok(_) => Ok(Outcome::Skipped("allocation or view failed; rolled back")),
                Err(error) => Err(error).context("C08 triple publication rolled back"),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Production adapters (live process, G5 bank, raw-view owner). Compiled out of the standalone fixtures.
// ---------------------------------------------------------------------------
#[cfg(not(c08_standalone))]
mod production {
    use super::*;
    use crate::startup_prim_rawview::{RootBacking, register_root_resolver};
    use std::sync::Mutex;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn ReadProcessMemory(p: isize, a: *const u8, b: *mut u8, n: usize, r: *mut usize) -> i32;
        fn WriteProcessMemory(p: isize, a: *mut u8, b: *const u8, n: usize, r: *mut usize) -> i32;
    }

    thread_local! {
        /// Roots of the publication in progress on this thread (see [`Guest::root_staged`]).
        static STAGED: std::cell::RefCell<Vec<((usize, usize), TripleSlot, u64)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Clears the staged roots when the publication ends, including on unwind.
    struct StagedScope;

    impl Drop for StagedScope {
        fn drop(&mut self) {
            STAGED.with_borrow_mut(Vec::clear);
        }
    }

    pub(super) struct Live;

    impl Guest for Live {
        fn root_staged(&mut self, image: usize, root: usize, slot: &TripleSlot, generation: u64) {
            STAGED.with_borrow_mut(|s| s.push(((image, root), slot.clone(), generation)));
        }

        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            let mut n = 0;
            // SAFETY: ReadProcessMemory validates the source; `out` is writable for its length.
            let ok = unsafe {
                ReadProcessMemory(
                    GetCurrentProcess(),
                    address as *const u8,
                    out.as_mut_ptr(),
                    out.len(),
                    &mut n,
                )
            };
            ensure!(
                ok != 0 && n == out.len(),
                "unreadable C08 title span at {address:#x}"
            );
            Ok(())
        }

        fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
            let mut n = 0;
            // SAFETY: WriteProcessMemory validates the destination; `bytes` is readable.
            let ok = unsafe {
                WriteProcessMemory(
                    GetCurrentProcess(),
                    address as *mut u8,
                    bytes.as_ptr(),
                    bytes.len(),
                    &mut n,
                )
            };
            ensure!(
                ok != 0 && n == bytes.len(),
                "unwritable C08 title span at {address:#x}"
            );
            Ok(())
        }

        fn alloc(&mut self, image: usize, size: usize, align: usize) -> Result<usize> {
            // SAFETY: the pinned retail allocator entry, SysV `(size, align) -> ptr`.
            let f: unsafe extern "sysv64" fn(usize, usize) -> usize =
                unsafe { std::mem::transmute(image + ELF_TO_PE + ALLOC_ENTRY as usize) };
            Ok(unsafe { f(size, align) })
        }

        fn free(&mut self, image: usize, ptr: usize, size: usize) -> Result<()> {
            // SAFETY: the pinned sized free of the same allocator.
            let f: unsafe extern "sysv64" fn(usize, usize) =
                unsafe { std::mem::transmute(image + ELF_TO_PE + FREE_SIZED as usize) };
            unsafe { f(ptr, size) };
            Ok(())
        }

        fn raw_view(
            &mut self,
            image: usize,
            root: usize,
            recipe: &mut [u32; 3],
            prior: usize,
        ) -> Result<usize> {
            // SAFETY: the (hooked) engine entry `0135DB40(root, recipe, prior)`; the recipe is live for the call.
            let f: unsafe extern "sysv64" fn(usize, *mut u32, usize) -> usize =
                unsafe { std::mem::transmute(image + ELF_TO_PE + (*RAW_VIEW_ENTRY) as usize) };
            Ok(unsafe { f(root, recipe.as_mut_ptr(), prior) })
        }

        fn view_destroy(&mut self, image: usize, view: usize) -> Result<()> {
            // SAFETY: the pinned stock view destroy.
            let f: unsafe extern "sysv64" fn(usize) =
                unsafe { std::mem::transmute(image + ELF_TO_PE + VIEW_DESTROY as usize) };
            unsafe { f(view) };
            Ok(())
        }
    }

    pub(super) struct G5Source;

    impl Source for G5Source {
        fn slot(&self, image: usize, shell: usize, slot: u32) -> Result<Option<TripleSlot>> {
            crate::startup_row180_ph_g5::acquire_triple_slot(image, shell, slot)
        }
        fn finish(&self, image: usize, shell: usize) -> Result<bool> {
            crate::startup_row180_ph_g5::finish_c08_slots(image, shell)
        }
    }

    pub(super) static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
        roots: BTreeMap::new(),
        next_generation: 0,
    });

    /// Root owner for the raw-view primitive: the native buffer behind a published C08 root record.
    pub(crate) fn resolve_root(image: usize, root: usize) -> Option<RootBacking> {
        // `run` holds the registry guard across the stock raw-view primitive, which re-enters here on the same
        // thread: answer from the roots staged by that publication instead of re-locking (self-deadlock).
        let staged = STAGED.with_borrow(|s| {
            s.iter()
                .find(|(key, _, _)| *key == (image, root))
                .map(|(_, slot, generation)| (slot.clone(), *generation))
        });
        let (slot, generation) = match staged {
            Some(found) => found,
            None => REGISTRY.lock().ok()?.lookup(&Live, image, root)?,
        };
        Some(RootBacking {
            buffer: slot.buffer,
            base: slot.base,
            size: slot.size,
            generation,
            lease: slot.lease,
        })
    }

    pub(super) fn run(image: usize, shell: usize) -> Result<Outcome> {
        register_root_resolver(resolve_root)?;
        run_with(&mut Live, &G5Source, image, shell)
    }

    /// Publication under the registry guard. The guest's raw-view primitive re-enters [`resolve_root`] on this
    /// thread while the guard is held, so the roots are staged thread-locally first (see [`Guest::root_staged`]).
    pub(super) fn run_with<G: Guest, S: Source>(
        guest: &mut G,
        src: &S,
        image: usize,
        shell: usize,
    ) -> Result<Outcome> {
        let _staged = StagedScope;
        let mut reg = REGISTRY
            .lock()
            .map_err(|_| anyhow::anyhow!("C08 triple registry poisoned"))?;
        publish(&mut reg, guest, src, image, shell)
    }
}

/// Resolve the borrowed root for the shared native copy producer.
#[cfg(not(c08_standalone))]
pub(crate) use production::resolve_root;

/// The real root destructor releases the borrowed C08 slot. Raw views and
/// frame recordings keep their independent leases until their own retirement.
#[cfg(not(c08_standalone))]
pub(crate) fn retire_root(image: usize, root: usize) {
    let removed = production::REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
        .roots.remove(&(image, root));
    drop(removed);
}

/// Device teardown: drop the root registry (the raw views of these roots are retired first by the raw-view owner).
#[cfg(not(c08_standalone))]
pub(crate) fn retire_device() -> bool {
    production::REGISTRY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear()
}

/// 0 skipped (stock continues), 1 published, 2 stop (focused UD2).
/// # Safety
/// `image` is the live PE base and `shell` the value the stock `025D3360` returned in RAX.
#[cfg(not(c08_standalone))]
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c08_triple_publish(
    image: usize,
    shell: usize,
) -> u32 {
    match production::run(image, shell) {
        Ok(Outcome::Published) => {
            eprintln!(
                "SkylineVice row 180 C08 triple: published 3 native root records and raw views on shell {shell:#x}"
            );
            1
        }
        Ok(Outcome::Skipped(why)) => {
            eprintln!("SkylineVice row 180 C08 triple: skipped ({why})");
            0
        }
        Err(error) => {
            eprintln!("SkylineVice row 180 C08 triple: {error:#}");
            2
        }
    }
}

// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const IMAGE: usize = 0x1000_0000;
    const SHELL: usize = 0x4000_0000;

    struct Mem {
        bytes: HashMap<usize, u8>,
        next: usize,
        allocs: Vec<(usize, usize)>,
        frees: Vec<(usize, usize)>,
        views: Vec<(usize, [u32; 3], usize)>,
        destroyed: Vec<usize>,
        fail_alloc_at: Option<usize>,
        fail_view_at: Option<usize>,
    }

    impl Mem {
        fn new() -> Self {
            Self {
                bytes: HashMap::new(),
                next: 0x5000_0000,
                allocs: vec![],
                frees: vec![],
                views: vec![],
                destroyed: vec![],
                fail_alloc_at: None,
                fail_view_at: None,
            }
        }
        fn put(&mut self, a: usize, b: &[u8]) {
            for (i, v) in b.iter().enumerate() {
                self.bytes.insert(a + i, *v);
            }
        }
        fn get(&self, a: usize, n: usize) -> Vec<u8> {
            (0..n)
                .map(|i| *self.bytes.get(&(a + i)).unwrap_or(&0))
                .collect()
        }
    }

    impl Guest for Mem {
        fn read(&self, a: usize, out: &mut [u8]) -> Result<()> {
            out.copy_from_slice(&self.get(a, out.len()));
            Ok(())
        }
        fn write(&mut self, a: usize, b: &[u8]) -> Result<()> {
            self.put(a, b);
            Ok(())
        }
        fn alloc(&mut self, _: usize, size: usize, align: usize) -> Result<usize> {
            if self.fail_alloc_at == Some(self.allocs.len()) {
                return Ok(0);
            }
            let p = self.next;
            self.next += 0x100;
            self.allocs.push((size, align));
            Ok(p)
        }
        fn free(&mut self, _: usize, ptr: usize, size: usize) -> Result<()> {
            self.frees.push((ptr, size));
            Ok(())
        }
        fn raw_view(
            &mut self,
            _: usize,
            root: usize,
            recipe: &mut [u32; 3],
            prior: usize,
        ) -> Result<usize> {
            if self.fail_view_at == Some(self.views.len()) {
                self.views.push((root, *recipe, prior));
                return Ok(0);
            }
            self.views.push((root, *recipe, prior));
            let v = self.next;
            self.next += 0x100;
            Ok(v)
        }
        fn view_destroy(&mut self, _: usize, view: usize) -> Result<()> {
            self.destroyed.push(view);
            Ok(())
        }
    }

    struct Src(Vec<Option<TripleSlot>>);
    impl Source for Src {
        fn slot(&self, _: usize, _: usize, slot: u32) -> Result<Option<TripleSlot>> {
            Ok(self.0[slot as usize].clone())
        }
    }

    fn slot(host: usize) -> TripleSlot {
        TripleSlot {
            base: 0,
            buffer: vk::Buffer::null(),
            host,
            size: ROOT_BYTES,
            count: ROOT_COUNT,
            stride: ROOT_STRIDE,
            lease: Arc::new(()),
        }
    }

    fn fresh() -> Mem {
        let mut m = Mem::new();
        m.put(
            IMAGE + ELF_TO_PE + (*SHELL_CELL) as usize,
            &(SHELL as u64).to_le_bytes(),
        );
        m.put(SHELL + SH_FLAGS, &2u32.to_le_bytes());
        m.put(SHELL + SH_READ_CURSOR, &2u32.to_le_bytes());
        m
    }

    fn src3() -> Src {
        Src(vec![
            Some(slot(0x7000_0000)),
            Some(slot(0x7001_0000)),
            Some(slot(0x7002_0000)),
        ])
    }

    /// Guest whose raw-view primitive behaves like the hooked engine entry `0135DB40`: it re-enters the raw-view
    /// owner's root resolver ([`production::resolve_root`]) on the publishing thread.
    #[cfg(not(c08_standalone))]
    struct ReentrantMem(Mem);

    #[cfg(not(c08_standalone))]
    impl Guest for ReentrantMem {
        fn read(&self, a: usize, out: &mut [u8]) -> Result<()> {
            self.0.read(a, out)
        }
        fn write(&mut self, a: usize, b: &[u8]) -> Result<()> {
            self.0.write(a, b)
        }
        fn alloc(&mut self, i: usize, size: usize, align: usize) -> Result<usize> {
            self.0.alloc(i, size, align)
        }
        fn free(&mut self, i: usize, ptr: usize, size: usize) -> Result<()> {
            self.0.free(i, ptr, size)
        }
        fn raw_view(&mut self, i: usize, root: usize, r: &mut [u32; 3], prior: usize) -> Result<usize> {
            if production::resolve_root(i, root).is_none() {
                return Ok(0);
            }
            self.0.raw_view(i, root, r, prior)
        }
        fn view_destroy(&mut self, i: usize, view: usize) -> Result<()> {
            self.0.view_destroy(i, view)
        }
        fn root_staged(&mut self, i: usize, root: usize, slot: &TripleSlot, generation: u64) {
            production::Live.root_staged(i, root, slot, generation);
        }
    }

    /// r12-1a: the production publication holds the registry mutex while the raw-view primitive resolves the root
    /// through the same mutex. A non-reentrant lock made that a self-deadlock (row 180 worker parked in
    /// `Mutex::lock_contended`). Run on a worker with a watchdog so a regression fails instead of hanging.
    #[cfg(not(c08_standalone))]
    #[test]
    fn publication_does_not_self_deadlock_on_the_registry_lock() {
        use std::sync::mpsc;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut g = ReentrantMem(fresh());
            let out = production::run_with(&mut g, &src3(), IMAGE, SHELL).unwrap();
            let roots: Vec<usize> = (0..3)
                .map(|i| u64::from_le_bytes(g.0.get(SHELL + 8 * i, 8).try_into().unwrap()) as usize)
                .collect();
            let _ = tx.send((out, g.0.views.len(), roots.iter().all(|r| *r != 0)));
            super::retire_device();
        });
        let (out, views, rooted) = rx
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect("C08 triple publication deadlocked on the registry lock");
        assert_eq!(out, Outcome::Published);
        assert_eq!(views, 3);
        assert!(rooted);
    }

    #[test]
    fn root_record_matches_the_stock_constructor_fields() {
        let r = root_record(0x9000, 0xAABB_CCDD, 0x5566_7788, 0x1122_3344);
        assert_eq!(&r[0..8], &0xAABB_CCDDu64.to_le_bytes());
        assert_eq!(u32::from_le_bytes(r[8..12].try_into().unwrap()), 0x2000);
        assert_eq!(
            u16::from_le_bytes(r[0xc..0xe].try_into().unwrap()) & 0xfff,
            8
        );
        assert_eq!(
            u16::from_le_bytes(r[0x10..0x12].try_into().unwrap()),
            (0x2d << 7) | 0x10 | 2
        );
        assert_eq!(
            r[0x10] & 4,
            0,
            "non-owning: the stock destroy must not free the backing"
        );
        assert_eq!(&r[0x12..0x14], &[0, 0], "id 0: the bookkeeping guard skips");
        assert_eq!(
            u64::from_le_bytes(r[0x18..0x20].try_into().unwrap()),
            0x1122_3344
        );
        // +20h/+30h..+3Fh stay zero (tag list +30h null: the raw-view owner reads the immediate arm);
        // +28h = root+40h, the embedded auxiliary view object with its descriptor slot (+58h) null
        assert!(r[0x20..0x28].iter().all(|b| *b == 0) && r[0x30..0x40].iter().all(|b| *b == 0));
        assert_eq!(
            u64::from_le_bytes(r[0x28..0x30].try_into().unwrap()),
            0x9040
        );
        assert_eq!(
            u64::from_le_bytes(r[0x40..0x48].try_into().unwrap()),
            0x5566_7788
        );
        assert_eq!(
            u64::from_le_bytes(r[0x48..0x50].try_into().unwrap()),
            0x9000,
            "aux+8 = root"
        );
        assert_eq!((r[0x50], r[0x51]), (0x14, 0));
        assert_eq!(
            u32::from_le_bytes(r[0x52..0x56].try_into().unwrap()),
            u32::MAX
        );
        assert_eq!(
            u16::from_le_bytes(r[0x56..0x58].try_into().unwrap()),
            u16::MAX
        );
        assert!(
            r[0x58..].iter().all(|b| *b == 0),
            "aux descriptor slot null: no pool pop"
        );
        // the structured-kind test of the raw-view owner (flags & 0x1f00 == 0x1600) and its width
        assert_eq!(ROOT_FLAGS & 0x1f00, 0x1600);
    }

    #[test]
    fn publishes_three_roots_then_views_and_registers_them() {
        let mut m = fresh();
        let mut reg = Registry::default();
        assert_eq!(
            publish(&mut reg, &mut m, &src3(), IMAGE, SHELL).unwrap(),
            Outcome::Published
        );
        assert_eq!(m.allocs, vec![(0x60, 8); 3]);
        for i in 0..3 {
            let root = u64::from_le_bytes(m.get(SHELL + 8 * i, 8).try_into().unwrap()) as usize;
            assert_ne!(root, 0);
            let rec = m.get(root, ROOT_RECORD);
            assert_eq!(
                &rec[..],
                &root_record(
                    root,
                    IMAGE + ELF_TO_PE + ROOT_VTABLE_ELF,
                    IMAGE + ELF_TO_PE + AUX_VTABLE_ELF,
                    0x7000_0000 + 0x1_0000 * i
                )[..]
            );
            let view = u64::from_le_bytes(m.get(SHELL + SH_VIEW + 8 * i, 8).try_into().unwrap());
            assert_ne!(view, 0);
            assert_eq!(
                m.views[i],
                (root, [0, u32::MAX, 0], 0),
                "full-range recipe, prior view null"
            );
            let (s, g) = reg.lookup(&m, IMAGE, root).unwrap();
            assert_eq!(s.host, 0x7000_0000 + 0x1_0000 * i);
            assert_eq!(g, i as u64 + 1);
        }
        // nothing else of the shell was touched (ring, cursor, flags)
        assert_eq!(
            u32::from_le_bytes(m.get(SHELL + SH_FLAGS, 4).try_into().unwrap()),
            2
        );
        assert_eq!(
            u32::from_le_bytes(m.get(SHELL + SH_READ_CURSOR, 4).try_into().unwrap()),
            2
        );
        assert!(m.frees.is_empty() && m.destroyed.is_empty());
    }

    #[test]
    fn liveness_follows_the_guest_root_cell() {
        let mut m = fresh();
        let mut reg = Registry::default();
        publish(&mut reg, &mut m, &src3(), IMAGE, SHELL).unwrap();
        let root1 = u64::from_le_bytes(m.get(SHELL + 8, 8).try_into().unwrap()) as usize;
        assert!(reg.lookup(&m, IMAGE, root1).is_some());
        // the stock teardown (53B9DD0) zeroes the cell and frees the record
        m.put(SHELL + 8, &0u64.to_le_bytes());
        assert!(
            reg.lookup(&m, IMAGE, root1).is_none(),
            "destroyed root no longer resolves"
        );
        // another image or an unknown root never resolves
        assert!(reg.lookup(&m, IMAGE + 1, root1).is_none());
        assert!(reg.lookup(&m, IMAGE, 0x1234).is_none());
    }

    #[test]
    fn republication_replaces_the_previous_roots_of_the_shell() {
        let mut m = fresh();
        let mut reg = Registry::default();
        publish(&mut reg, &mut m, &src3(), IMAGE, SHELL).unwrap();
        let old: Vec<usize> = (0..3)
            .map(|i| u64::from_le_bytes(m.get(SHELL + 8 * i, 8).try_into().unwrap()) as usize)
            .collect();
        // stock teardown + recreation
        for i in 0..3 {
            m.put(SHELL + 8 * i, &0u64.to_le_bytes());
            m.put(SHELL + SH_VIEW + 8 * i, &0u64.to_le_bytes());
        }
        publish(&mut reg, &mut m, &src3(), IMAGE, SHELL).unwrap();
        assert_eq!(reg.roots.len(), 3);
        for r in old {
            assert!(reg.lookup(&m, IMAGE, r).is_none());
        }
    }

    #[test]
    fn unclaimed_shapes_are_skipped_and_touch_nothing() {
        let cases: Vec<(&str, Box<dyn Fn(&mut Mem)>)> = vec![
            (
                "other shell",
                Box::new(|m: &mut Mem| {
                    m.put(IMAGE + ELF_TO_PE + (*SHELL_CELL) as usize, &1u64.to_le_bytes())
                }),
            ),
            (
                "flags",
                Box::new(|m: &mut Mem| m.put(SHELL + SH_FLAGS, &0xau32.to_le_bytes())),
            ),
            (
                "read cursor",
                Box::new(|m: &mut Mem| m.put(SHELL + SH_READ_CURSOR, &0u32.to_le_bytes())),
            ),
            (
                "cursor",
                Box::new(|m: &mut Mem| m.put(SHELL + SH_CURSOR, &1u32.to_le_bytes())),
            ),
            (
                "ring",
                Box::new(|m: &mut Mem| m.put(SHELL + SH_RING + 8, &1u32.to_le_bytes())),
            ),
            (
                "stock root",
                Box::new(|m: &mut Mem| m.put(SHELL + 0x10, &0x1234u64.to_le_bytes())),
            ),
            (
                "stock view",
                Box::new(|m: &mut Mem| m.put(SHELL + SH_VIEW + 0x10, &0x1234u64.to_le_bytes())),
            ),
        ];
        for (name, mutate) in cases {
            let mut m = fresh();
            mutate(&mut m);
            let before = m.bytes.clone();
            let mut reg = Registry::default();
            assert!(
                matches!(
                    publish(&mut reg, &mut m, &src3(), IMAGE, SHELL).unwrap(),
                    Outcome::Skipped(_)
                ),
                "{name}"
            );
            assert_eq!(m.bytes, before, "{name}");
            assert!(m.allocs.is_empty() && reg.is_empty(), "{name}");
        }
        // G5 did not admit (stock pool arm / failed native allocation): nothing to publish
        let mut m = fresh();
        let mut reg = Registry::default();
        assert!(matches!(
            publish(&mut reg, &mut m, &Src(vec![None, None, None]), IMAGE, SHELL).unwrap(),
            Outcome::Skipped("no native slots")
        ));
        // mixed ownership is an error (focused UD2), never a partial publication
        assert!(
            publish(
                &mut reg,
                &mut m,
                &Src(vec![Some(slot(1)), None, Some(slot(3))]),
                IMAGE,
                SHELL
            )
            .is_err()
        );
        // a slot of the wrong geometry is refused
        let mut bad = slot(5);
        bad.count = 0x2001;
        assert!(
            publish(
                &mut reg,
                &mut m,
                &Src(vec![Some(bad), Some(slot(6)), Some(slot(7))]),
                IMAGE,
                SHELL
            )
            .is_err()
        );
        let mut nohost = slot(0);
        nohost.host = 0;
        assert!(
            publish(
                &mut reg,
                &mut m,
                &Src(vec![Some(nohost), Some(slot(6)), Some(slot(7))]),
                IMAGE,
                SHELL
            )
            .is_err()
        );
        assert!(m.allocs.is_empty());
    }

    #[test]
    fn allocation_and_view_failures_roll_back_to_the_stock_null_shape() {
        for (alloc_at, view_at) in [
            (Some(1), None),
            (Some(0), None),
            (None, Some(0)),
            (None, Some(2)),
        ] {
            let mut m = fresh();
            m.fail_alloc_at = alloc_at;
            m.fail_view_at = view_at;
            let mut reg = Registry::default();
            assert!(matches!(
                publish(&mut reg, &mut m, &src3(), IMAGE, SHELL).unwrap(),
                Outcome::Skipped(_)
            ));
            for i in 0..3 {
                assert_eq!(m.get(SHELL + 8 * i, 8), vec![0; 8]);
                assert_eq!(m.get(SHELL + SH_VIEW + 8 * i, 8), vec![0; 8]);
            }
            assert!(reg.is_empty());
            assert_eq!(
                m.frees.len(),
                m.allocs.len(),
                "every allocated record is freed with its size"
            );
            assert!(m.frees.iter().all(|(_, s)| *s == 0x60));
            let created = m.views.len() - usize::from(view_at.is_some());
            assert_eq!(
                m.destroyed.len(),
                created,
                "views built before the failure are destroyed"
            );
        }
    }

    /// CPU consumer model of `3256CB0` (`0325DF30..0325DFAE`): ids of records whose epoch is `epoch - 2`.
    fn scan(host: *const u8, count: usize, epoch: u32) -> Vec<u32> {
        (0..count)
            .filter_map(|i| unsafe {
                let w = std::slice::from_raw_parts(host.add(8 * i), 8);
                let key = u32::from_le_bytes(w[4..8].try_into().unwrap());
                (key == epoch.wrapping_sub(2))
                    .then(|| u32::from_le_bytes(w[0..4].try_into().unwrap()))
            })
            .collect()
    }

    /// Real device: a coherent persistently-mapped slot written by the GPU is read by the CPU scan.
    #[test]
    #[ignore = "needs a Vulkan device"]
    fn vulkan_gpu_written_ring_is_visible_through_the_host_mapping() {
        use crate::vk_buffers::OwnedBuffer;
        unsafe {
            let entry = ash::Entry::load().unwrap();
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )
                .unwrap();
            let physical = instance.enumerate_physical_devices().unwrap()[0];
            eprintln!(
                "device {:?}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()
                    .unwrap()
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let prio = [1.0];
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&prio)];
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info),
                    None,
                )
                .unwrap();
            let memory = instance.get_physical_device_memory_properties(physical);
            let usage = vk::BufferUsageFlags::STORAGE_BUFFER
                | vk::BufferUsageFlags::TRANSFER_SRC
                | vk::BufferUsageFlags::TRANSFER_DST;
            let flags =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            // Three seeded slots of one mapping, so the GPU update must use the resolver base.
            let mut buffer = OwnedBuffer::allocate(&device, &memory, 3 * ROOT_BYTES, usage, flags).unwrap();
            buffer.zero().unwrap();
            let host = buffer.map_coherent().unwrap() as usize;
            let owned = Arc::new(buffer);
            let mut slots = Vec::new();
            for i in 0..3 {
                let base = i * ROOT_BYTES;
                slots.push(TripleSlot {
                    base,
                    buffer: owned.handle(),
                    host: host + base as usize,
                    size: ROOT_BYTES,
                    count: ROOT_COUNT,
                    stride: ROOT_STRIDE,
                    lease: owned.clone(),
                });
            }
            let mut m = fresh();
            let mut reg = Registry::default();
            assert_eq!(
                publish(
                    &mut reg,
                    &mut m,
                    &Src(slots.iter().cloned().map(Some).collect()),
                    IMAGE,
                    SHELL
                )
                .unwrap(),
                Outcome::Published
            );
            // the resolver payload for the raw-view owner: the same VkBuffer the GPU writes
            let root2 = u64::from_le_bytes(m.get(SHELL + 16, 8).try_into().unwrap()) as usize;
            let (s, _) = reg.lookup(&m, IMAGE, root2).unwrap();
            assert_eq!(s.buffer, slots[2].buffer);
            assert_eq!(s.base, 2 * ROOT_BYTES);
            // seed visible: no record carries epoch 0 - 2
            assert!(scan(slots[2].host as *const u8, 0x2000, 5).is_empty());
            assert_eq!(
                scan(slots[2].host as *const u8, 0x2000, 2).len(),
                0x2000,
                "zero seed: key 0 == epoch 2 - 2"
            );
            // GPU write: fill record words {id 7 (id = 7), epoch 5} over the first 16 records
            let pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                    None,
                )
                .unwrap();
            let cb = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .command_buffer_count(1),
                )
                .unwrap()[0];
            device
                .begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default())
                .unwrap(); #[allow(unused_unsafe)] unsafe { sv_vkcore::vk_diag::mark_begin(cb) };
            // 16 records x 8 bytes: fill ids = 7, then epoch words through an update (id/epoch interleaved)
            let mut data = Vec::new();
            for i in 0..16u32 {
                data.extend_from_slice(&(100 + i).to_le_bytes());
                data.extend_from_slice(&5u32.to_le_bytes());
            }
            device.cmd_update_buffer(cb, s.buffer, s.base, &data);
            let barrier = [vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)];
            device.cmd_pipeline_barrier(
                cb,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &barrier,
                &[],
                &[],
            );
            device.end_command_buffer(cb).unwrap();
            let queue = device.get_device_queue(family, 0);
            let fence = device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .unwrap();
            let cbs = [cb];
            device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&cbs)],
                    fence,
                )
                .unwrap();
            device.wait_for_fences(&[fence], true, u64::MAX).unwrap();
            // epoch 7: the engine collects records written at epoch 5 = 7 - 2, ids 100..116
            let got = scan(slots[2].host as *const u8, 0x2000, 7);
            assert_eq!(got, (100..116).collect::<Vec<u32>>());
            // Adjacent slots on the same buffer must stay untouched.
            assert!(scan(slots[0].host as *const u8, 0x2000, 7).is_empty());
            assert!(scan(slots[1].host as *const u8, 0x2000, 7).is_empty());
            device.destroy_fence(fence, None);
            device.destroy_command_pool(pool, None);
            drop(reg);
            drop(s);
            drop(slots);
            drop(owned);
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
    }
}
