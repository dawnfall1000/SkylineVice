//! 0091E8E0 inlines three structured CPU binds on the selected terrain item.
//! Keep the original data pointers live until the native reader snapshots them.
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use anyhow::{Context, Result, ensure};
use sv_core::startup_guard_log::{effect_bridge_result, observe_once};
use sv_prim::bind_tables::table::C0_SLOTS;
use sv_prim::startup_ctx_inline_buffer::{
    InlineBuffer, publish_structured, publish_structured_with_owner, structured_owner, structured_source,
};

const SEMANTICS: [u32; 3] = [0x0C36_C29A, 0x0C36_C29C, 0x0C36_C29E];
const PAGE_CONSTANTS: usize = 0xD08;

struct CasterPage {
    ctx: usize,
    slot: u16,
    obj: usize,
    key: u32,
    item: usize,
    bytes: [u8; 0x174],
}

impl CasterPage {
    fn observe(&self, event: &'static str) {
        observe_once(event, u64::from(self.item != 0), || {
            format!("{} key={:#x} obj={:#x} item={:#x} ctx={:#x} A{}",
                if self.item == 0 { "miss" } else { "hit" },
                self.key, self.obj, self.item, self.ctx, self.slot)
        });
    }
}

thread_local! {
    static CASTER_PAGE: std::cell::RefCell<Option<Box<CasterPage>>> = const { std::cell::RefCell::new(None) };
}

struct CasterScope {
    previous: Option<Box<CasterPage>>,
    // The previous page belongs to this thread even across a nested draw.
    _thread: std::marker::PhantomData<*mut ()>,
}

impl Drop for CasterScope {
    fn drop(&mut self) {
        CASTER_PAGE.set(self.previous.take());
    }
}

/// The native caster loop bypasses the proxy's +80h callback at 0634FD8B,
/// 0634FFE0 and 063540D3. Keep its page local to this proxy's draws.
pub(super) fn caster_page(
    mem: &dyn TitleMemory, obj: usize, bits: u64, job: u32,
) -> Result<impl Drop> {
    caster_page_with(mem, obj, bits, job, sv_frame::thread_render_state::current, |key| {
        // SAFETY: the live caster worker owns title TLS. 00920CA0 is the
        // original SysV CPU lookup, including its item-selection side effects.
        let lookup: extern "sysv64" fn(u32) -> usize = unsafe {
            std::mem::transmute(mem.global(0x0092_0CA0))
        };
        lookup(key)
    })
}

fn caster_page_with(
    mem: &dyn TitleMemory, obj: usize, bits: u64, job: u32,
    current: impl FnOnce() -> Option<usize>, lookup: impl FnOnce(u32) -> usize,
) -> Result<CasterScope> {
    // Mask any enclosing proxy even when this invocation inherits ordinary
    // worker bindings. An early error or unwind restores the enclosing scope.
    let scope = CasterScope {
        previous: CASTER_PAGE.take(),
        _thread: std::marker::PhantomData,
    };
    if !(23..=26).contains(&job) || bits & (1 << 48) == 0 {
        return Ok(scope);
    }
    let vptr = mem.u64_at(obj)? as usize;
    if mem.u64_at(vptr.checked_add(0x80).context("caster vtable overflow")?)? as usize
        != mem.global(0x028A_C9A0)
    {
        return Ok(scope);
    }
    // 028ACE00..3E chooses the lookup key before testing the section handle.
    obj.checked_add(0x139).context("terrain proxy overflow")?;
    let key = if mem.u8_at(obj + 0x138)? == 0x14 { 0 } else { mem.u32_at(obj + 0x104)? };
    let item = lookup(key);
    let handle = mem.u16_at(mem.global(SEMANTICS[1]))?;
    if handle == 0 {
        return Ok(scope);
    }
    let slot = handle >> 2;
    ensure!(usize::from(slot) < C0_SLOTS, "caster terrain A{slot} outside C0");
    let ctx = current().filter(|&ctx| ctx != 0).context("missing caster terrain worker")?;
    let ptr = if item == 0 {
        // 0091F31F selects the engine's actual miss buffer.
        mem.global_ptr(0x0C36_F588)?
    } else {
        let mut raw = [0; 8];
        mem.read_gpu_input(item.checked_add(PAGE_CONSTANTS).context("terrain item overflow")?, &mut raw)?;
        u64::from_le_bytes(raw) as usize
    };
    let mut page = Box::new(CasterPage { ctx, slot, obj, key, item, bytes: [0; 0x174] });
    page.observe("caster terrain selection");
    ensure!(ptr != 0 && ptr.checked_add(page.bytes.len()).is_some(),
        "invalid caster terrain page {ptr:#x} key={key:#x} obj={obj:#x} item={item:#x} ctx={ctx:#x}");
    mem.read_gpu_input(ptr, &mut page.bytes).with_context(|| format!(
        "caster terrain A{slot} key={key:#x} obj={obj:#x} item={item:#x} ctx={ctx:#x} ptr={ptr:#x}"
    ))?;
    CASTER_PAGE.set(Some(page));
    Ok(scope)
}

fn section_word(mem: &dyn TitleMemory, ctx: usize, section: usize, slot: u16) -> Result<usize> {
    ensure!(ctx != 0, "missing terrain page context");
    let id = mem.u16_at(mem.global(SEMANTICS[section]))?;
    ensure!(id != 0 && id >> 2 == slot && usize::from(slot) < C0_SLOTS,
        "terrain section {section} id={id:#x} requested A{slot}");
    let at = ctx.checked_add(0x40 + 8 * usize::from(slot))
        .filter(|addr| addr.checked_add(8).is_some()).context("terrain slot overflow")?;
    Ok(mem.u64_at(at)? as usize)
}

/// Recover the item that supplied this worker's section 1. Its constants
/// pointer can change while the native slot word remains stable.
pub(super) fn page_owner(mem: &dyn TitleMemory, ctx: usize, slot: u16) -> Result<usize> {
    let word = section_word(mem, ctx, 1, slot)?;
    let item = structured_owner(ctx, slot, word)
        .with_context(|| format!("terrain A{slot} has no current item for {word:#x}"))?;
    let source = structured_source(ctx, slot, word).context("missing terrain constants source")?;
    validate_owner(mem, item, source)
}

fn validate_owner(mem: &dyn TitleMemory, item: usize, source: InlineBuffer) -> Result<usize> {
    ensure!(item != 0 && item.checked_add(PAGE_CONSTANTS + 8).is_some(),
        "invalid terrain item {item:#x}");
    ensure!(source.ptr != 0 && source.bytes == 0x174 && source.stride == 0x174,
        "invalid terrain constants {source:?}");
    let mut bytes = [0; 8];
    mem.read_gpu_input(item + PAGE_CONSTANTS, &mut bytes)?;
    let current = u64::from_le_bytes(bytes) as usize;
    ensure!(current == source.ptr,
        "terrain item {item:#x} constants changed from {:#x} to {current:#x}", source.ptr);
    Ok(item)
}

/// 0091EAA4..0091EB6A publishes section 1 independently of the tile rows.
/// CS2319 and VS5146 use the current caster selection first. An inherited
/// default still requires the actual 0091F338 publication on this worker.
pub(super) fn shadow_constants(
    mem: &dyn TitleMemory, image: usize, ctx: usize, slot: u16,
) -> Result<[u8; 0x174]> {
    if let Some(bytes) = CASTER_PAGE.with_borrow(|active| {
        let page = active.as_ref().filter(|page| page.ctx == ctx && page.slot == slot)?;
        page.observe("caster terrain consumption");
        Some(page.bytes)
    }) {
        return Ok(bytes);
    }
    let word = section_word(mem, ctx, 1, slot)?;
    let ptr = if let Some(item) = structured_owner(ctx, slot, word) {
        let source = structured_source(ctx, slot, word).context("missing shadow page constants")?;
        validate_owner(mem, item, source)?;
        source.ptr
    } else {
        let handle = mem.u16_at(mem.global(SEMANTICS[1]))?;
        let default_ptr = mem.global_ptr(0x0C36_F588)?;
        let ptr = crate::startup_terrain_raster::pass::default_shadow_constants(
            image, ctx, handle, word, default_ptr,
        ).with_context(|| format!(
            "missing shadow terrain item or default A{slot} ctx={ctx:#x} word={word:#x} default={default_ptr:#x}"
        ))?;
        observe_once("shadow terrain default", u64::from(slot), || {
            format!("0091F338 A{slot} ctx={ctx:#x} word={word:#x} ptr={ptr:#x}")
        });
        ptr
    };
    let mut row = [0; 0x174];
    ptr.checked_add(row.len()).context("shadow page range overflow")?;
    mem.read_gpu_input(ptr, &mut row)?;
    Ok(row)
}

/// PS5197/5198 consume section 1 constants at USER4+10h, section 0 rows
/// at +70h and section 2 indices at +40h. Resolve all on the current worker.
pub(super) fn page_blocks(mem: &dyn TitleMemory, ctx: usize, slots: [u16; 3]) -> Result<[Vec<u8>; 3]> {
    capture_pages(mem, ctx, slots, structured_source)
}

fn capture_pages(
    mem: &dyn TitleMemory,
    ctx: usize,
    slots: [u16; 3],
    source: impl Fn(usize, u16, usize) -> Option<InlineBuffer>,
) -> Result<[Vec<u8>; 3]> {
    let copy = |section: usize, slot: u16, stride: u32, count: Option<u32>| -> Result<Vec<u8>> {
        let word = section_word(mem, ctx, section, slot)?;
        let buffer = source(ctx, slot, word)
            .with_context(|| format!("terrain section {section} A{slot} stale structured word {word:#x}"))?;
        ensure!(buffer.stride == stride && buffer.bytes != 0 && buffer.bytes % stride == 0
            && count.is_none_or(|n| buffer.bytes == n * stride),
            "terrain section {section} A{slot} bytes={:#x} stride={:#x}", buffer.bytes, buffer.stride);
        let len = buffer.bytes as usize;
        ensure!(buffer.ptr != 0 && buffer.ptr.checked_add(len).is_some(), "invalid terrain A{slot} range");
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(len)?;
        bytes.resize(len, 0);
        mem.read_gpu_input(buffer.ptr, &mut bytes)
            .with_context(|| format!("terrain A{slot} source {:#x}+{len:#x}", buffer.ptr))?;
        Ok(bytes)
    };
    // Collect independent failures in one draw, retaining the original
    // first error and identifying any sections that did resolve.
    let sections = [(1, 0x174, Some(1)), (0, 0x80, None), (2, 4, Some(64))];
    let mut pages = [Vec::new(), Vec::new(), Vec::new()];
    let mut first = None;
    let mut status = Vec::new();
    for (i, (section, stride, count)) in sections.into_iter().enumerate() {
        let slot = slots[i];
        match copy(section, slot, stride, count) {
            Ok(bytes) => pages[i] = bytes,
            Err(error) => {
                status.push(format!("section {section} A{slot}: {error:#}"));
                first.get_or_insert(error);
            }
        }
    }
    if let Some(error) = first {
        for (i, bytes) in pages.iter().enumerate().filter(|(_, bytes)| !bytes.is_empty()) {
            status.push(format!("section {} A{} resolved {:#x} bytes", sections[i].0, slots[i], bytes.len()));
        }
        return Err(error.context(status.join("; ")));
    }
    Ok(pages)
}

fn bind(
    mem: &mut dyn TitleMemory,
    ctx: usize,
    item: usize,
    section: u32,
    publish: impl FnOnce(u32, usize, u32, u32) -> Result<bool>,
) -> Result<()> {
    let va = *SEMANTICS.get(section as usize).context("unknown terrain item section")?;
    let id = mem.u16_at(mem.global(va))?;
    if id == 0 {
        observe_once("terrain item structured bind", section.into(), || format!("section={section} id=0"));
        return Ok(());
    }

    let slot = usize::from(id >> 2);
    ensure!(slot < C0_SLOTS, "terrain section {section} slot {slot:#x} outside C0");
    let old = mem.u64_at(ctx + 0xe780 + 8 * slot)?;
    ensure!(old == 0, "terrain section {section} slot {slot:#x} requires legacy release {old:#x}");
    ensure!(item != 0, "missing terrain item for section {section}");
    let (field, count, stride) = match section {
        0 => (0xd10, mem.u32_at(item + 0xcdc)? & 0x01ff_ffff, 128),
        1 => (PAGE_CONSTANTS, 1, 0x174),
        2 => (0xd18, 64, 4),
        _ => unreachable!(),
    };
    let ptr = mem.u64_at(item + field)? as usize;
    ensure!(publish(slot as u32, ptr, count, stride)?, "terrain item lost native context");
    mem.or_u64(ctx + 0x20, 1u64 << (id & 3))?;
    mem.write(ctx + 0x6200 + 2 * slot, &0u16.to_le_bytes())?;
    observe_once("terrain item structured bind", section.into(), || {
        format!("section={section} item={item:#x} id={id:#x} slot={slot:#x} ptr={ptr:#x} count={count} stride={stride}")
    });
    Ok(())
}

/// Return 0 to replay stock, 1 for a handled section, 2 on native refusal.
///
/// # Safety
/// The installer supplies the live image and selected item on the owning
/// thread. Its CPU arrays must remain readable through the last consumer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_item_bind(
    image: usize,
    item: usize,
    section: u32,
) -> u32 {
    effect_bridge_result("0091E8E0 terrain item", || {
        let Some(ctx) = sv_frame::thread_render_state::current() else {
            return Ok(0);
        };
        let mut mem = ImageMemory::live()?;
        bind(&mut mem, ctx, item, section, |slot, ptr, count, stride| {
            // SAFETY: the installed block belongs to this worker and the
            // original producer owns the CPU range through consumption.
            if section == 1 {
                unsafe { publish_structured_with_owner(ctx, slot, ptr, count, stride, item) }
            } else {
                unsafe { publish_structured(ctx, slot, ptr, count, stride) }
            }
        }).with_context(|| format!("image={image:#x} item={item:#x} section={section}"))?;
        Ok(1)
    }).unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CTX: usize = 0x1_0000;
    const ITEM: usize = 0x4_0000;
    const SLOT: usize = 0x530;
    const PENDING: usize = CTX + 0x6200 + 2 * SLOT;

    const OBJ: usize = 0x5_0000;
    const VTABLE: usize = 0x6_0000;
    const TERRAIN: u64 = 1 << 48;

    #[test]
    fn caster_page_checks_job_flag_and_method_before_lookup() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(OBJ, VTABLE as u64)?;
        for (job, bits, method) in [
            (22, TERRAIN, 0x028A_C9A0), (27, TERRAIN, 0x028A_C9A0),
            (23, 1 << 47, 0x028A_C9A0), (26, TERRAIN, 0x028A_C9B0),
        ] {
            mem.put_u64(VTABLE + 0x80, mem.g(method) as u64)?;
            let _guard = caster_page_with(&mem, OBJ, bits, job,
                || panic!("unexpected worker"), |_| panic!("unexpected lookup"))?;
            assert!(CASTER_PAGE.with_borrow(Option::is_none));
        }
        mem.put_u64(VTABLE + 0x80, mem.g(0x028A_C9A0) as u64)?;
        let mut called = false;
        let _guard = caster_page_with(&mem, OBJ, TERRAIN, 25, || panic!("zero semantic"), |_| {
            called = true;
            ITEM
        })?;
        assert!(called);
        assert!(CASTER_PAGE.with_borrow(Option::is_none));
        Ok(())
    }

    #[test]
    fn caster_page_snapshots_hit_and_nested_miss_only_for_matching_worker_slot() -> Result<()> {
        let mut mem = FakeMemory::default();
        let slot = 1028u16;
        mem.put_u64(OBJ, VTABLE as u64)?;
        mem.put_u64(VTABLE + 0x80, mem.g(0x028A_C9A0) as u64)?;
        mem.put_u32(OBJ + 0x104, 0xABC0_1234)?;
        mem.write(mem.g(SEMANTICS[1]), &((slot << 2) | 3).to_le_bytes())?;
        mem.put_u64(ITEM + PAGE_CONSTANTS, 0x7_0000)?;
        mem.write(0x7_0000, &[7; 0x174])?;
        let outer = caster_page_with(&mem, OBJ, TERRAIN, 23, || Some(CTX), |key| {
            assert_eq!(key, 0xABC0_1234);
            ITEM
        })?;
        mem.write(0x7_0000, &[8; 0x174])?;
        assert_eq!(shadow_constants(&mem, 0, CTX, slot)?, [7; 0x174]);
        assert!(shadow_constants(&mem, 0, CTX + 0x1000, slot).is_err());
        assert!(shadow_constants(&mem, 0, CTX, slot + 1).is_err());
        mem.put_u8(OBJ + 0x138, 0x14)?;
        let miss = |key| {
            assert_eq!(key, 0);
            0
        };
        // A missing engine default cannot silently borrow the outer selection.
        assert!(caster_page_with(&mem, OBJ, TERRAIN, 26, || Some(CTX), miss).is_err());
        assert_eq!(shadow_constants(&mem, 0, CTX, slot)?, [7; 0x174]);
        mem.put_u64(mem.g(0x0C36_F588), 0x8_0000)?;
        mem.write(0x8_0000, &[9; 0x174])?;
        {
            let _nested = caster_page_with(&mem, OBJ, TERRAIN, 26, || Some(CTX), miss)?;
            assert_eq!(shadow_constants(&mem, 0, CTX, slot)?, [9; 0x174]);
        }
        assert_eq!(shadow_constants(&mem, 0, CTX, slot)?, [7; 0x174]);
        drop(outer);
        assert!(CASTER_PAGE.with_borrow(Option::is_none));
        Ok(())
    }

    #[test]
    fn terrain_page_owner_requires_current_item_constants_and_slot() -> Result<()> {
        let mut mem = FakeMemory::default();
        let source = InlineBuffer::from_engine(0x1_0000_0120, 0x174, 0x174, 0)?;
        mem.put_u64(ITEM + 0xD08, source.ptr as u64)?;
        assert_eq!(validate_owner(&mem, ITEM, source)?, ITEM);
        assert!(validate_owner(&mem, 0, source).is_err());
        assert!(validate_owner(&mem, usize::MAX, source).is_err());
        assert!(validate_owner(&mem, ITEM, InlineBuffer { stride: 4, ..source }).is_err());
        mem.put_u64(ITEM + 0xD08, 0x2_0000_0120)?;
        assert!(validate_owner(&mem, ITEM, source).is_err());
        let slot = SLOT as u16;
        mem.write(mem.g(SEMANTICS[1]), &((slot << 2) | 2).to_le_bytes())?;
        mem.put_u64(CTX + 0x40 + 8 * SLOT, 0x1234)?;
        assert_eq!(section_word(&mem, CTX, 1, slot)?, 0x1234);
        assert!(section_word(&mem, CTX, 1, slot + 1).is_err());
        assert!(page_owner(&mem, CTX, slot).is_err());
        Ok(())
    }

    #[test]
    fn terrain_pages_require_live_slots_and_whole_ranges() -> Result<()> {
        let mut mem = FakeMemory::default();
        let slots = [1028u16, 1328, 1329];
        let at = |slot: u16| CTX + 0x40 + 8 * usize::from(slot);
        for (i, slot) in slots.into_iter().enumerate() {
            mem.write(mem.g(SEMANTICS[[1, 0, 2][i]]), &((slot << 2) | 3).to_le_bytes())?;
            mem.put_u64(at(slot), 0x9000 + i as u64)?;
        }
        let blocks = [
            InlineBuffer::from_engine(ITEM, 0x174, 0x174, 0)?,
            InlineBuffer::from_engine(ITEM + 0x200, 0x100, 0x80, 0)?,
            InlineBuffer::from_engine(ITEM + 0x400, 0x100, 4, 0)?,
        ];
        let capture = |mem: &FakeMemory, requested, data: [InlineBuffer; 3]| {
            capture_pages(mem, CTX, requested, |ctx, slot, word| {
                let i = slots.iter().position(|&s| s == slot)?;
                (ctx == CTX && word == 0x9000 + i).then_some(data[i])
            })
        };
        mem.write(ITEM, &[7; 0x174])?;
        mem.write(ITEM + 0x200, &[9; 0x100])?;
        mem.write(ITEM + 0x400, &[11; 0x100])?;
        assert_eq!(capture(&mem, slots, blocks)?, [vec![7; 0x174], vec![9; 0x100], vec![11; 0x100]]);
        assert!(capture(&mem, [slots[1], slots[0], slots[2]], blocks).is_err());
        for (i, bytes, stride) in [
            (0, 0x2e8, 0x174), (0, 0x174, 4), (1, 0, 0x80),
            (1, 0xff, 0x80), (1, 0x100, 0x40),
            (2, 0xfc, 4), (2, 0x104, 4), (2, 0x100, 8),
        ] {
            let mut bad = blocks;
            bad[i].bytes = bytes;
            bad[i].stride = stride;
            assert!(capture(&mem, slots, bad).is_err());
        }
        mem.put_u64(at(slots[1]), 0x9000)?;
        mem.put_u64(at(slots[2]), 0x9001)?;
        let err = capture(&mem, slots, blocks).unwrap_err();
        let status = err.to_string();
        assert!(status.contains("section 0 A1328 stale structured word"));
        assert!(status.contains("section 2 A1329 stale structured word"));
        assert!(status.contains("section 1 A1028 resolved"));
        assert!(err.root_cause().to_string().contains("section 0 A1328 stale structured word"));
        assert!(page_blocks(&mem, CTX, slots).is_err());
        Ok(())
    }

    #[test]
    fn publishes_all_three_cpu_arrays_and_only_the_selected_pending_word() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(ITEM + 0xcdc, 0xfe00_002a)?;
        mem.put_u64(ITEM + 0xd10, 0x1_0000_0010)?;
        mem.put_u64(ITEM + 0xd08, 0x1_0000_0008)?;
        mem.put_u64(ITEM + 0xd18, 0x1_0000_0018)?;
        mem.put_u64(CTX + 0x20, 1 << 60)?;
        for (section, ptr, count, stride) in [
            (0u32, 0x1_0000_0010usize, 42u32, 128u32),
            (1, 0x1_0000_0008, 1, 0x174),
            (2, 0x1_0000_0018, 64, 4),
        ] {
            let id = ((SLOT as u16) << 2) | (section as u16 + 1);
            mem.write(mem.g(0x0C36_C29A + section * 2), &id.to_le_bytes())?;
            mem.put_u64(PENDING - 2, u64::MAX)?;
            let mut observed = None;
            bind(&mut mem, CTX, ITEM, section, |s, p, n, stride| {
                observed = Some((s, p, n, stride));
                Ok(true)
            })?;
            assert_eq!(observed, Some((SLOT as u32, ptr, count, stride)));
            assert_eq!(mem.u64_at(PENDING - 2)?, 0xffff_ffff_0000_ffff);
            assert_eq!(mem.u64_at(CTX + 0x20)?, (1u64 << 60) | ((4u64 << section) - 2));
        }
        Ok(())
    }

    #[test]
    fn zero_semantic_does_not_require_item_or_publish() -> Result<()> {
        let mut mem = FakeMemory::default();
        bind(&mut mem, CTX, 0, 0, |_, _, _, _| panic!("absent semantic"))?;
        assert!(mem.bytes.is_empty());
        Ok(())
    }

    #[test]
    fn invalid_slot_old_reference_and_failed_publish_leave_state_unchanged() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(PENDING, 0xffff)?;
        mem.write(mem.g(SEMANTICS[0]), &((C0_SLOTS as u16) << 2).to_le_bytes())?;
        assert!(bind(&mut mem, CTX, ITEM, 0, |_, _, _, _| panic!("invalid slot")).is_err());
        mem.write(mem.g(SEMANTICS[0]), &((SLOT as u16) << 2).to_le_bytes())?;
        let old = CTX + 0xe780 + 8 * SLOT;
        mem.put_u64(old, 0x8_0000)?;
        assert!(bind(&mut mem, CTX, ITEM, 0, |_, _, _, _| panic!("lost reference")).is_err());
        assert_eq!(mem.u64_at(old)?, 0x8_0000);
        mem.put_u64(old, 0)?;
        assert!(bind(&mut mem, CTX, ITEM, 0, |_, _, _, _| Ok(false)).is_err());
        assert_eq!(mem.u16_at(PENDING)?, 0xffff);
        assert_eq!(mem.u64_at(CTX + 0x20)?, 0);
        Ok(())
    }
}
