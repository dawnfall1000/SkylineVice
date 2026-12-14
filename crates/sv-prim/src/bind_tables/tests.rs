//! S3 §7 GPU-free unit tests (groups 1-10; group 3 also lives in `startup_ctx_inline_buffer`,
//! group 10 also in the arena-host `startup_sf_null_texture`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Arc;

use anyhow::{Result, bail};
use ash::vk;

use super::constants::*;
use super::entries::*;
use super::resolve::{Resolution, SlotResolver, resolve};
use super::ring::fake;
use super::table::*;
use super::vertex::{VERTEX_PAGE_BYTES, VertexStreams};
use crate::startup_ctx_inline_buffer::InlineBuffer;
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_reader_draws::{SlotKey, SlotView, Table};

fn nz(v: usize) -> NonZeroUsize {
    NonZeroUsize::new(v).unwrap()
}

fn key(table: Table, slot: u16) -> SlotKey {
    SlotKey { stage: 0, table, slot, dword: 0 }
}

fn id(slot: u16, lane: u16) -> u16 {
    (slot << 2) | lane
}

fn buffer_binding(owner: &'static str, offset: u64) -> NativeBinding {
    NativeBinding::Buffer { owner, buffer: vk::Buffer::null(), offset, range: 16, element_stride: None, shader_offset: 0, format: None, lease: Arc::new(()) }
}

// ------------------------------------------------------------------ 1. bind_tables_idiom

#[test]
fn bind_change_filter_sets_the_dirty_bit_once() {
    let mut d = Domain::new();
    assert!(d.bind(SlotClass::C0, id(7, 2), Bound::Record(nz(0x1000))).unwrap());
    assert_eq!(d.dirty, 1 << 2);
    d.take_dirty();
    assert!(!d.bind(SlotClass::C0, id(7, 2), Bound::Record(nz(0x1000))).unwrap());
    assert_eq!(d.dirty, 0, "same V twice: no second dirty");
    assert!(d.bind(SlotClass::C0, id(7, 2), Bound::Record(nz(0x2000))).unwrap());
    assert_eq!(d.dirty, 1 << 2);
}

#[test]
fn dirty_bits_follow_class_and_lane() {
    for lane in 0..4u16 {
        let mut d = Domain::new();
        d.bind(SlotClass::C0, id(1, lane), Bound::Record(nz(1))).unwrap();
        d.bind(SlotClass::C12, id(1, lane), Bound::Record(nz(1))).unwrap();
        d.bind(SlotClass::C3, id(1, lane), Bound::Record(nz(1))).unwrap();
        assert_eq!(d.dirty, (1 << lane) | (0x10 << lane) | (0x1000 << lane));
    }
    assert_eq!(SlotClass::C0.dirty_bit(3), 8);
    assert_eq!(SlotClass::C12.dirty_bit(1), 0x20);
    assert_eq!(SlotClass::C3.dirty_bit(2), 0x4000);
}

#[test]
fn id_zero_is_absent_and_out_of_range_is_refused() {
    let mut d = Domain::new();
    assert!(!d.bind(SlotClass::C0, 0, Bound::Record(nz(1))).unwrap());
    assert_eq!(d.dirty, 0);
    assert!(d.get(SlotClass::C0, 0).unwrap().is_null());
    assert!(d.bind(SlotClass::C0, id(C0_SLOTS as u16, 0), Bound::Record(nz(1))).is_err());
    assert!(d.bind(SlotClass::C12, id(C12_SLOTS as u16, 0), Bound::Record(nz(1))).is_err());
    assert!(d.bind(SlotClass::C3, id(C3_SLOTS as u16, 0), Bound::Record(nz(1))).is_err());
    assert!(d.bind(SlotClass::C3, id(C3_SLOTS as u16 - 1, 3), Bound::Record(nz(1))).is_ok());
}

#[test]
fn null_bind_dirties_only_a_bound_slot() {
    let mut d = Domain::new();
    assert!(!d.bind_null(SlotClass::C3, id(5, 1)).unwrap());
    assert_eq!(d.dirty, 0);
    d.bind(SlotClass::C3, id(5, 1), Bound::Record(nz(0x40))).unwrap();
    d.take_dirty();
    assert!(d.bind_null(SlotClass::C3, id(5, 1)).unwrap());
    assert_eq!(d.dirty, 0x2000);
}

#[test]
fn bind_clears_the_pending_len_cell() {
    let mut d = Domain::new();
    d.bind_pending_cpu(SlotClass::C0, id(9, 0), 0xABC0, 64).unwrap();
    assert_eq!(d.pending_len(SlotClass::C0, 9), Some(64));
    d.bind(SlotClass::C0, id(9, 0), Bound::Record(nz(0x5000))).unwrap();
    assert_eq!(d.pending_len(SlotClass::C0, 9), Some(0));
    d.bind_pending_cpu(SlotClass::C3, id(9, 0), 0xABC0, 32).unwrap();
    d.bind_null(SlotClass::C3, id(9, 0)).unwrap();
    assert_eq!(d.pending_len(SlotClass::C3, 9), Some(0));
    assert!(d.bind_pending_cpu(SlotClass::C12, id(9, 0), 1, 1).is_err());
}

#[test]
fn graphics_route_writes_the_companion_only_when_it_exists() {
    let mut both = BindTables::new(true);
    both.bind(Route::Graphics, SlotClass::C0, id(3, 0), Bound::Record(nz(0x10))).unwrap();
    assert!(matches!(both.gfx.get(SlotClass::C0, 3), Some(Bound::Record(p)) if p.get() == 0x10));
    assert!(matches!(both.compute.as_ref().unwrap().get(SlotClass::C0, 3), Some(Bound::Record(p)) if p.get() == 0x10));
    both.bind(Route::GraphicsOnly, SlotClass::C0, id(4, 0), Bound::Record(nz(0x20))).unwrap();
    assert!(both.compute.as_ref().unwrap().get(SlotClass::C0, 4).unwrap().is_null());
    both.bind(Route::ComputeOnly, SlotClass::C0, id(5, 0), Bound::Record(nz(0x30))).unwrap();
    assert!(both.gfx.get(SlotClass::C0, 5).unwrap().is_null());

    let mut gfx = BindTables::new(false);
    gfx.bind(Route::Graphics, SlotClass::C0, id(3, 0), Bound::Record(nz(0x10))).unwrap();
    assert!(gfx.compute.is_none());
    assert!(gfx.bind(Route::ComputeOnly, SlotClass::C0, id(3, 0), Bound::Null).is_err());
}

#[test]
fn frame_and_worker_dirty_reach_both_domains() {
    let mut t = BindTables::new(true);
    t.mark_frame_dirty();
    for d in [&t.gfx, t.compute.as_ref().unwrap()] {
        assert_eq!(d.dirty, 0x1011);
        assert!(d.frame_dirty_worker);
    }
    let mut g = BindTables::new(false);
    g.mark_worker_dirty();
    assert!(g.gfx.frame_dirty_worker);
    assert_eq!(g.gfx.dirty, 0);
}

#[test]
fn token_bind_rewrites_when_the_pending_cell_is_set() {
    let mut d = Domain::new();
    assert!(d.bind_token(id(2, 1), nz(0x77)).unwrap());
    d.take_dirty();
    assert!(!d.bind_token(id(2, 1), nz(0x77)).unwrap());
    d.bind_pending_cpu(SlotClass::C0, id(2, 1), 0x77, 16).unwrap();
    d.take_dirty();
    assert!(d.bind_token(id(2, 1), nz(0x77)).unwrap());
    assert_eq!(d.pending_len(SlotClass::C0, 2), Some(0));
    assert_eq!(d.dirty, 2);
}

// ------------------------------------------------------------------ 2. view_resolution

#[derive(Default)]
struct FakeResolver {
    records: HashMap<usize, &'static str>,
    owners: HashMap<usize, &'static str>,
    calls: RefCell<Vec<String>>,
    reject_sampled_hook: bool,
}

impl SlotResolver for FakeResolver {
    fn sampled_hook(&self, _key: SlotKey, _word: usize) -> Result<Option<NativeBinding>> {
        assert!(!self.reject_sampled_hook, "deferred image reached the TXD hook");
        Ok(None)
    }
    fn owner_view(&self, _key: SlotKey, word: usize) -> Option<SlotView> {
        self.calls.borrow_mut().push(format!("owner {word:#x}"));
        self.owners.get(&word).map(|o| SlotView::Native(buffer_binding(o, 0)))
    }
    fn record(&self, _key: SlotKey, record: usize) -> Result<Option<NativeBinding>> {
        self.calls.borrow_mut().push(format!("record {record:#x}"));
        match self.records.get(&record) {
            Some(&"bad") => bail!("stale record"),
            Some(o) => Ok(Some(buffer_binding(o, 0))),
            None => Ok(None),
        }
    }
    fn inline(&self, _key: SlotKey, buffer: &InlineBuffer) -> Result<Option<NativeBinding>> {
        self.calls.borrow_mut().push(format!("inline {:#x}", buffer.ptr));
        Ok(Some(buffer_binding("inline", buffer.ptr as u64)))
    }
}

fn owner_of(r: &Resolution) -> Option<&'static str> {
    match r {
        Resolution::Native(NativeBinding::Buffer { owner, .. }) => Some(owner),
        _ => None,
    }
}

#[test]
fn native_buffer_resolves_each_generation_and_retains_its_lease() -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let bound = Bound::NativeBuffer(Arc::new({
        let calls = calls.clone();
        move || Ok(buffer_binding("instance array", calls.fetch_add(1, Ordering::SeqCst) as u64 * 16))
    }));
    assert_eq!(bound.word(), 0);
    assert_eq!(format!("{bound:?}"), "NativeBuffer");
    assert!(!bound.same(&Bound::NativeBuffer(Arc::new(|| unreachable!()))));
    let mut d = Domain::new();
    assert!(d.bind(SlotClass::C0, id(22, 0), bound.clone())?);
    assert!(!d.bind(SlotClass::C0, id(22, 0), bound)?);
    let r = FakeResolver::default();
    let k = key(Table::A, 22);
    let entry = d.entry(k);
    for table in [Table::B, Table::C, Table::D, Table::F] {
        assert!(matches!(resolve(&r, key(table, 22), entry.as_ref()), Resolution::Unresolved(_)));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let first = resolve(&r, k, entry.as_ref());
    let Resolution::Native(NativeBinding::Buffer { offset: 0, lease, .. }) = &first else {
        panic!("first buffer generation missing");
    };
    let old = Arc::downgrade(lease);
    let second = resolve(&r, k, entry.as_ref());
    assert!(matches!(second, Resolution::Native(NativeBinding::Buffer { offset: 16, .. })));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(old.upgrade().is_some());
    drop(first);
    assert!(old.upgrade().is_none());
    assert!(r.calls.borrow().is_empty());
    Ok(())
}

#[test]
fn geometry_storage_is_not_a_null_texture_or_an_unbounded_descriptor() -> Result<()> {
    let r = FakeResolver::default();
    let mut d = Domain::new();
    let view = |generation, writable| Bound::GeometryStorage {
        generation, prefix_bytes: 4096, banks: [8192, 16384], writable,
    };
    assert!(d.bind(SlotClass::C0, id(22, 0), view(1, false))?);
    assert!(!d.bind(SlotClass::C0, id(22, 0), view(1, false))?);
    assert!(d.bind(SlotClass::C0, id(22, 0), view(2, false))?);
    assert!(d.bind(SlotClass::C12, id(22, 0), view(2, true))?);
    for table in [Table::A, Table::B, Table::C, Table::D] {
        let k = key(table, 22);
        assert!(matches!(resolve(&r, k, d.entry(k).as_ref()), Resolution::Unresolved(w) if w.contains("pass-selected")));
    }
    assert!(r.calls.borrow().is_empty());
    Ok(())
}

#[test]
fn native_buffer_owner_failures_and_images_never_fall_back() -> Result<()> {
    let r = FakeResolver::default();
    let mut d = Domain::new();
    let k = key(Table::A, 22);
    d.bind(SlotClass::C0, id(22, 0), Bound::NativeBuffer(Arc::new(|| bail!("generation retired"))))?;
    assert!(matches!(resolve(&r, k, d.entry(k).as_ref()), Resolution::Unresolved(w) if w.contains("generation retired")));
    d.bind(SlotClass::C0, id(22, 0), Bound::NativeBuffer(Arc::new(|| Ok(NativeBinding::Image {
        owner: "wrong resource", role: crate::startup_reader_chokes::ImageRole::Sampled,
        image: vk::Image::null(), view: vk::ImageView::null(), format: vk::Format::UNDEFINED,
        extent: Default::default(), usage: vk::ImageUsageFlags::empty(), range: Default::default(),
        dimensions: (1, 1), clear: None, lease: Arc::new(()),
    }))))?;
    assert!(matches!(resolve(&r, k, d.entry(k).as_ref()), Resolution::Unresolved(w) if w.contains("image")));
    assert!(r.calls.borrow().is_empty());
    Ok(())
}

#[test]
fn native_storage_resolves_only_class_one_table_c() -> Result<()> {
    use ash::vk::Handle;
    let r = FakeResolver::default();
    let mut d = Domain::new();
    let consumer = (vk::PipelineStageFlags2::DRAW_INDIRECT, vk::AccessFlags2::INDIRECT_COMMAND_READ);
    let storage = Arc::new(NativeStorage::new(
        "horizon args", vk::Buffer::from_raw(7), 0x40, 16, Some(16), StorageAccess::ReadWrite, consumer, Arc::new(()),
    )?);
    let bound = Bound::NativeStorage(storage.clone());
    assert!(bound.same(&Bound::NativeStorage(storage.clone())));
    assert_eq!(bound.word(), 0);
    assert!(d.bind(SlotClass::C12, id(22, 1), bound.clone())?);
    assert!(!d.bind(SlotClass::C12, id(22, 1), bound)?, "same range: change filter");
    assert_eq!(d.dirty & SlotClass::C12.dirty_bit(id(22, 1)), 0x20);
    let k = key(Table::C, 22);
    let Resolution::Native(NativeBinding::Buffer { owner, buffer, offset, range, element_stride, .. }) = resolve(&r, k, d.entry(k).as_ref()) else {
        panic!("native storage must resolve to its buffer range");
    };
    assert_eq!((owner, buffer, offset, range, element_stride), ("horizon args", vk::Buffer::from_raw(7), 0x40, 16, Some(16)));
    // Table D shares the class-1 slots but holds T#s: never a buffer range.
    let k = key(Table::D, 22);
    assert!(matches!(resolve(&r, k, d.entry(k).as_ref()), Resolution::Unresolved(w) if w.contains("table C")));
    // A class-0 slot holding a storage range (wrong table) refuses too.
    d.bind(SlotClass::C0, id(22, 0), Bound::NativeStorage(storage))?;
    let k = key(Table::A, 22);
    assert!(matches!(resolve(&r, k, d.entry(k).as_ref()), Resolution::Unresolved(w) if w.contains("table C")));
    assert!(r.calls.borrow().is_empty());
    Ok(())
}

#[test]
fn native_sampled_image_resolves_only_table_b_and_retains_each_generation() -> Result<()> {
    use crate::startup_reader_chokes::ImageRole;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let bound = Bound::NativeSampledImage(Arc::new({
        let calls = calls.clone();
        move || {
            let generation = calls.fetch_add(1, Ordering::SeqCst);
            let role = match generation {
                0 | 1 => ImageRole::Sampled,
                2 => bail!("generation retired"),
                3 => return Ok(buffer_binding("wrong resource", 0)),
                4 => ImageRole::Color,
                _ => ImageRole::Depth,
            };
            Ok(NativeBinding::Image {
                owner: "scene target", role, image: vk::Image::null(), view: vk::ImageView::null(),
                format: vk::Format::R8G8B8A8_UNORM, extent: Default::default(),
                usage: vk::ImageUsageFlags::SAMPLED, range: Default::default(),
                dimensions: (1, 1), clear: None, lease: Arc::new(generation),
            })
        }
    }));
    assert_eq!(bound.word(), 0);
    assert_eq!(format!("{bound:?}"), "NativeSampledImage");
    assert!(!bound.same(&Bound::NativeSampledImage(Arc::new(|| unreachable!()))));
    let mut d = Domain::new();
    assert!(d.bind(SlotClass::C0, id(22, 0), bound.clone())?);
    assert!(!d.bind(SlotClass::C0, id(22, 0), bound)?);
    let r = FakeResolver { reject_sampled_hook: true, ..Default::default() };
    let k = key(Table::B, 22);
    let entry = d.entry(k);
    for table in [Table::A, Table::C, Table::D, Table::F] {
        assert!(matches!(resolve(&r, key(table, 22), entry.as_ref()), Resolution::Unresolved(_)));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let first = resolve(&r, k, entry.as_ref());
    let Resolution::Native(NativeBinding::Image { lease, .. }) = &first else {
        panic!("missing first sampled view");
    };
    let old = Arc::downgrade(lease);
    let second = resolve(&r, k, entry.as_ref());
    let Resolution::Native(NativeBinding::Image { lease: next, .. }) = &second else {
        panic!("missing second sampled view");
    };
    assert!(!Arc::ptr_eq(lease, next));
    for reason in ["generation retired", "buffer", "attachment", "attachment"] {
        assert!(matches!(resolve(&r, k, entry.as_ref()), Resolution::Unresolved(w) if w.contains(reason)));
    }
    assert!(old.upgrade().is_some());
    drop(first);
    assert!(old.upgrade().is_none());
    assert!(r.calls.borrow().is_empty());
    Ok(())
}

#[test]
fn view_maps_tables_to_classes() {
    let mut d = Domain::new();
    d.bind(SlotClass::C0, id(10, 0), Bound::Record(nz(0xA0))).unwrap();
    d.bind(SlotClass::C12, id(10, 0), Bound::Record(nz(0xC0))).unwrap();
    d.bind(SlotClass::C3, id(10, 0), Bound::Record(nz(0xF0))).unwrap();
    let r = FakeResolver { records: HashMap::from([(0xA0, "a"), (0xC0, "c"), (0xF0, "f")]), ..Default::default() };
    for (table, owner) in [(Table::A, "a"), (Table::B, "a"), (Table::C, "c"), (Table::D, "c"), (Table::F, "f")] {
        let k = key(table, 10);
        assert_eq!(owner_of(&resolve(&r, k, d.entry(k).as_ref())), Some(owner), "{table:?}");
    }
}

#[test]
fn unbound_slots_resolve_null_and_null_f_is_the_default_address() {
    let d = Domain::new();
    let r = FakeResolver::default();
    for table in [Table::A, Table::B, Table::C, Table::D] {
        assert!(matches!(resolve(&r, key(table, 4), d.entry(key(table, 4)).as_ref()), Resolution::Null));
    }
    assert!(matches!(resolve(&r, key(Table::F, 4), d.entry(key(Table::F, 4)).as_ref()), Resolution::DefaultAddress));
    assert!(r.calls.borrow().is_empty(), "no owner is asked for a null slot");
    // Out of the native table: a named refusal.
    let k = key(Table::F, C3_SLOTS as u16);
    assert!(matches!(resolve(&r, k, d.entry(k).as_ref()), Resolution::Unresolved(_)));
}

#[test]
fn pending_len_wins_for_tables_a_and_f_only() {
    let mut d = Domain::new();
    d.bind_pending_cpu(SlotClass::C0, id(6, 0), 0xBEEF0, 48).unwrap();
    d.bind_pending_cpu(SlotClass::C3, id(6, 0), 0, 16).unwrap();
    let r = FakeResolver::default();
    assert!(matches!(resolve(&r, key(Table::A, 6), d.entry(key(Table::A, 6)).as_ref()), Resolution::Cpu { ptr: 0xBEEF0, len: 48 }));
    match resolve(&r, key(Table::F, 6), d.entry(key(Table::F, 6)).as_ref()) {
        Resolution::Unresolved(why) => assert_eq!(why, "pending constants without a source"),
        other => panic!("{other:?}"),
    }
    // Table B shares the class-0 slot but never reads the pending cell: the word is a record.
    let _ = resolve(&r, key(Table::B, 6), d.entry(key(Table::B, 6)).as_ref());
    assert_eq!(r.calls.borrow().as_slice(), ["owner 0xbeef0"]);
}

/// t_47b44aa2 finding 1: an owned CPU copy resolves to its own bytes (no title word, no owner
/// lookup) and stays valid through any clone of the binding after the table entry is gone.
#[test]
fn owned_cpu_constants_resolve_to_their_own_bytes() {
    let mut d = Domain::new();
    let bytes: Arc<[u8]> = vec![7u8; 32].into();
    d.bind_owned_cpu(SlotClass::C3, id(5, 0), Arc::clone(&bytes), 32).unwrap();
    let r = FakeResolver::default();
    let entry = d.entry(key(Table::F, 5)).unwrap();
    assert_eq!((entry.bound.word(), entry.pending), (0, 32));
    match resolve(&r, key(Table::F, 5), Some(&entry)) {
        Resolution::Cpu { ptr, len } => assert_eq!((ptr, len), (bytes.as_ptr() as usize, 32)),
        other => panic!("{other:?}"),
    }
    assert!(r.calls.borrow().is_empty(), "no owner is asked for an owned copy");
    assert!(entry.bound.same(&d.entry(key(Table::F, 5)).unwrap().bound));
    // The slot is cleared; the clone still owns intact bytes.
    d.bind_null(SlotClass::C3, id(5, 0)).unwrap();
    drop(bytes);
    let Bound::OwnedCpu { bytes, .. } = &entry.bound else { panic!() };
    assert_eq!(&bytes[..], &[7u8; 32][..]);
    // Shape checks.
    assert!(d.bind_owned_cpu(SlotClass::C12, id(5, 0), Arc::clone(bytes), 16).is_err());
    assert!(d.bind_owned_cpu(SlotClass::C3, id(5, 0), Arc::clone(bytes), 0).is_err());
    assert!(d.bind_owned_cpu(SlotClass::C3, id(5, 0), Arc::clone(bytes), 48).is_err());
}

#[test]
fn owner_resolvers_come_before_the_identity_resolver() {
    let mut d = Domain::new();
    d.bind(SlotClass::C0, id(8, 0), Bound::NativeToken(nz(0x5150))).unwrap();
    d.bind(SlotClass::C0, id(9, 0), Bound::Record(nz(0x6000))).unwrap();
    d.bind(SlotClass::C0, id(11, 0), Bound::Record(nz(0x7000))).unwrap();
    let r = FakeResolver {
        owners: HashMap::from([(0x5150, "token-owner")]),
        records: HashMap::from([(0x6000, "texfamily"), (0x7000, "bad")]),
        ..Default::default()
    };
    assert_eq!(owner_of(&resolve(&r, key(Table::A, 8), d.entry(key(Table::A, 8)).as_ref())), Some("token-owner"));
    assert_eq!(owner_of(&resolve(&r, key(Table::A, 9), d.entry(key(Table::A, 9)).as_ref())), Some("texfamily"));
    assert!(matches!(resolve(&r, key(Table::A, 11), d.entry(key(Table::A, 11)).as_ref()), Resolution::Unresolved(w) if w.contains("stale")));
    d.bind(SlotClass::C0, id(12, 0), Bound::Record(nz(0x8000))).unwrap();
    assert!(matches!(resolve(&r, key(Table::A, 12), d.entry(key(Table::A, 12)).as_ref()), Resolution::Stock));
}

#[test]
fn inline_and_transient_resolve_without_a_title_word() {
    let mut d = Domain::new();
    let b = InlineBuffer::from_engine(0x4000, 64, 16, 0).unwrap();
    d.bind_inline(id(13, 0), Bound::Inline(b)).unwrap();
    let r = FakeResolver::default();
    assert_eq!(owner_of(&resolve(&r, key(Table::A, 13), d.entry(key(Table::A, 13)).as_ref())), Some("inline"));
    assert_eq!(r.calls.borrow().as_slice(), ["inline 0x4000"], "no owner resolver sees a CPU pointer");
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(false);
    publish_transient(&mut t, Route::GraphicsOnly, &mut ring, id(2, 0), &[1u8; 32]).unwrap();
    let e = t.gfx.entry(key(Table::F, 2));
    assert_eq!(owner_of(&resolve(&r, key(Table::F, 2), e.as_ref())), Some(super::resolve::TRANSIENT_OWNER));
}

#[test]
fn snapshot_is_immutable() {
    let mut d = Domain::new();
    d.bind(SlotClass::C0, id(1, 0), Bound::Record(nz(0x100))).unwrap();
    let keys = [key(Table::B, 1)];
    let snap = d.snapshot(&keys);
    d.bind(SlotClass::C0, id(1, 0), Bound::Record(nz(0x200))).unwrap();
    assert!(matches!(&snap.entries[0].1, Some(SlotEntry { bound: Bound::Record(p), .. }) if p.get() == 0x100));
}

// ------------------------------------------------------------------ 3. inline_cpu (BN-C)

#[test]
fn inline_cpu_bind_semantics() {
    let mut t = BindTables::new(true);
    assert_eq!(bind_inline_cpu(&mut t, Route::Graphics, 0, 0x1000, 16, 16, 0).unwrap(), InlineOutcome::Skipped);
    t.gfx.bind_pending_cpu(SlotClass::C0, id(20, 0), 0x99, 8).unwrap();
    assert_eq!(bind_inline_cpu(&mut t, Route::Graphics, id(20, 0), 0x1000, 176 * 5, 176, 0).unwrap(), InlineOutcome::Bound);
    assert_eq!(t.gfx.pending_len(SlotClass::C0, 20), Some(0));
    for d in [&t.gfx, t.compute.as_ref().unwrap()] {
        assert!(matches!(d.get(SlotClass::C0, 20), Some(Bound::Inline(b)) if b.ptr == 0x1000 && b.bytes == 880));
    }
    // Second bind of the same slot supersedes the first.
    bind_inline_cpu(&mut t, Route::Graphics, id(20, 0), 0x2000, 64, 0, 0x27).unwrap();
    assert!(matches!(t.gfx.get(SlotClass::C0, 20), Some(Bound::Inline(b)) if b.ptr == 0x2000));
    // Invalid (fmt, stride): the previous binding stays.
    assert!(matches!(bind_inline_cpu(&mut t, Route::Graphics, id(20, 0), 0x3000, 16, 0, 29).unwrap(), InlineOutcome::KeptPrevious(_)));
    assert!(matches!(t.gfx.get(SlotClass::C0, 20), Some(Bound::Inline(b)) if b.ptr == 0x2000));
    // A null pointer with bytes binds Null.
    assert_eq!(bind_inline_cpu(&mut t, Route::Graphics, id(20, 0), 0, 16, 16, 0).unwrap(), InlineOutcome::Null);
    assert!(t.gfx.get(SlotClass::C0, 20).unwrap().is_null());
}

// ------------------------------------------------------------------ 4. constants_publish (CN-A)

#[test]
fn publish_copies_at_call_time() {
    let (mut ring, _) = fake::ring(256, 1 << 16);
    let mut t = BindTables::new(false);
    let mut src = [7u8; 0xF0];
    publish_transient(&mut t, Route::Graphics, &mut ring, id(3, 1), &src).unwrap();
    src.fill(0xEE);
    let Some(Bound::Transient(c)) = t.gfx.get(SlotClass::C3, 3) else { panic!("not transient") };
    assert_eq!(unsafe { c.slice.ring_slice().bytes() }, &[7u8; 0xF0][..]);
    assert_eq!(c.vec4, 0xF);
    let rec = t.gfx.record(3).unwrap();
    assert_eq!((rec.vec4, rec.flags, rec.generation), (0xF, 0x10, c.generation));
}

#[test]
fn every_slice_respects_the_offset_alignment() {
    for align in [16u64, 64, 256] {
        let (mut ring, _) = fake::ring(align, 1 << 16);
        let mut t = BindTables::new(false);
        let mut bytes = 16;
        while bytes <= 4096 {
            let data: Vec<u8> = (0..bytes).map(|i| i as u8).collect();
            publish_transient(&mut t, Route::Graphics, &mut ring, id(1, 0), &data).unwrap();
            let Some(Bound::Transient(c)) = t.gfx.get(SlotClass::C3, 1) else { panic!() };
            assert_eq!(c.slice.ring_slice().offset % align.max(64), 0, "align {align} bytes {bytes}");
            assert_eq!(unsafe { c.slice.ring_slice().bytes() }, &data[..]);
            bytes += 16 * 7;
        }
    }
    // A 12-byte publish (seen at a call site): vec4 = 0 as stock, range padded to 16.
    let (mut ring, _) = fake::ring(16, 4096);
    let mut t = BindTables::new(false);
    publish_transient(&mut t, Route::Graphics, &mut ring, id(1, 0), &[1u8; 12]).unwrap();
    let Some(Bound::Transient(c)) = t.gfx.get(SlotClass::C3, 1) else { panic!() };
    assert_eq!((c.vec4, c.slice.ring_slice().range), (0, 16));
    assert_eq!(unsafe { c.slice.ring_slice().bytes() }, &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0]);
}

#[test]
fn empty_publish_clears_and_dirties_only_if_bound() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(true);
    assert_eq!(publish_transient(&mut t, Route::Graphics, &mut ring, id(4, 2), &[]).unwrap(), None);
    assert_eq!(t.gfx.dirty, 0);
    let tok = publish_transient(&mut t, Route::Graphics, &mut ring, id(4, 2), &[0u8; 16]).unwrap();
    assert!(tok.is_some());
    t.gfx.take_dirty();
    assert_eq!(publish_transient(&mut t, Route::Graphics, &mut ring, id(4, 2), &[]).unwrap(), None);
    assert_eq!(t.gfx.dirty, 0x4000);
    assert!(t.gfx.get(SlotClass::C3, 4).unwrap().is_null());
    assert!(t.compute.as_ref().unwrap().get(SlotClass::C3, 4).unwrap().is_null());
}

#[test]
fn last_publish_wins_and_both_slices_stay_alive_until_retirement() {
    let (mut ring, allocated) = fake::ring(64, 4096);
    let mut t = BindTables::new(false);
    let a = publish_transient(&mut t, Route::Graphics, &mut ring, id(5, 0), &[1u8; 32]).unwrap().unwrap();
    let Some(Bound::Transient(first)) = t.gfx.get(SlotClass::C3, 5).cloned() else { panic!() };
    let b = publish_transient(&mut t, Route::Graphics, &mut ring, id(5, 0), &[2u8; 32]).unwrap().unwrap();
    assert_ne!(a, b);
    let Some(Bound::Transient(last)) = t.gfx.get(SlotClass::C3, 5) else { panic!() };
    assert_eq!(unsafe { last.slice.ring_slice().bytes() }[0], 2);
    assert_eq!(unsafe { first.slice.ring_slice().bytes() }[0], 1, "the first slice is not reused within the frame");
    assert_eq!(t.gfx.record(5).unwrap().generation, b.generation());
    assert_eq!(allocated.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn tokens_are_opaque_odd_and_nonzero_iff_non_empty() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(false);
    let tok = publish_transient(&mut t, Route::Graphics, &mut ring, id(6, 3), &[0u8; 16]).unwrap().unwrap();
    assert_eq!(tok.raw() & 1, 1);
    assert_eq!(ConstToken::from_raw(tok.raw()), Some(tok));
    assert_eq!(ConstToken::from_raw(0), None);
    assert_eq!(t.gfx.dirty, 0x1000 << 3);
    // The callers' retain + len_b[slot] = 0.
    t.gfx.bind_pending_cpu(SlotClass::C3, id(7, 0), 0x10, 16).unwrap();
    retain_slot_token(&mut t, Route::Graphics, 7, Some(tok)).unwrap();
    assert_eq!(t.gfx.pending_len(SlotClass::C3, 7), Some(0));
}

// t_38861195: null-context slot-ref continuation (contract null-ctx-constants-and-release.md §2).

#[test]
fn slot_ref_finalize_clears_pending_metadata_and_keeps_the_new_binding() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(true);
    // A stale pending length from an earlier CPU publish of the same slot.
    t.gfx.bind_pending_cpu(SlotClass::C3, id(9, 1), 0x4000, 48).unwrap();
    let old = publish_transient(&mut t, Route::GraphicsOnly, &mut ring, id(9, 1), &[1u8; 32]).unwrap().unwrap();
    let Some(Bound::Transient(in_flight)) = t.gfx.get(SlotClass::C3, 9).cloned() else { panic!() };
    let new = publish_transient(&mut t, Route::GraphicsOnly, &mut ring, id(9, 1), &[2u8; 32]).unwrap().unwrap();
    assert_eq!(finalize_slot_ref(&mut t, Route::GraphicsOnly, SlotClass::C3, 9, Some(new.generation())).unwrap(), SlotRefFinal::Cleared);
    assert_eq!(t.gfx.pending_len(SlotClass::C3, 9), Some(0));
    let Some(Bound::Transient(now)) = t.gfx.get(SlotClass::C3, 9) else { panic!("the new binding survives the pending clear") };
    assert_eq!(now.generation, new.generation());
    // The replaced publish is still readable through the clone a recorded draw kept.
    assert_eq!(in_flight.generation, old.generation());
    assert_eq!(unsafe { in_flight.slice.ring_slice().bytes() }[0], 1);
    // A stale receipt (older generation) belongs to another publication: nothing is cleared.
    assert_eq!(finalize_slot_ref(&mut t, Route::GraphicsOnly, SlotClass::C3, 9, Some(old.generation())).unwrap(), SlotRefFinal::KeptOtherPublish);
    assert!(matches!(t.gfx.get(SlotClass::C3, 9), Some(Bound::Transient(t)) if t.generation == new.generation()));
}

#[test]
fn slot_ref_finalize_with_another_generation_keeps_binding_and_pending() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(true);
    let first = publish_transient(&mut t, Route::GraphicsOnly, &mut ring, id(6, 1), &[1u8; 32]).unwrap().unwrap();
    let second = publish_transient(&mut t, Route::GraphicsOnly, &mut ring, id(6, 1), &[2u8; 32]).unwrap().unwrap();
    // The slot now carries a pending length set after the second publish (the receipt of the
    // first publication must not erase it).
    t.gfx.bind_pending_cpu(SlotClass::C3, id(6, 1), 0x4400, 48).unwrap();
    let before = t.gfx.get(SlotClass::C3, 6).cloned();
    assert_eq!(finalize_slot_ref(&mut t, Route::GraphicsOnly, SlotClass::C3, 6, Some(first.generation())).unwrap(), SlotRefFinal::KeptOtherPublish);
    assert_eq!(t.gfx.pending_len(SlotClass::C3, 6), Some(48), "pending metadata kept");
    assert_eq!(t.gfx.get(SlotClass::C3, 6).cloned().map(|b| b.word()), before.map(|b| b.word()), "binding kept");
    assert_ne!(first.generation(), second.generation());
}

#[test]
fn slot_ref_finalize_touches_only_the_routed_bank() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(true);
    // Both banks seeded with the same numeric index.
    t.gfx.bind_pending_cpu(SlotClass::C0, id(12, 0), 0x5000, 64).unwrap();
    t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C0, id(12, 0), 0x6000, 64).unwrap();
    publish_typed_view(&mut t, Route::ComputeOnly, &mut ring, id(12, 0), &[3u8; 32], 16, ENGINE_FORMAT_RAW).unwrap();
    assert_eq!(finalize_slot_ref(&mut t, Route::ComputeOnly, SlotClass::C0, 12, None).unwrap(), SlotRefFinal::Cleared);
    assert!(matches!(t.compute.as_ref().unwrap().get(SlotClass::C0, 12), Some(Bound::Transient(_))));
    assert_eq!(t.compute.as_ref().unwrap().pending_len(SlotClass::C0, 12), Some(0));
    // The graphics bank of the same index is untouched.
    assert!(matches!(t.gfx.get(SlotClass::C0, 12), Some(Bound::PendingCpu { ptr: 0x5000, len: 64 })));
    assert_eq!(t.gfx.pending_len(SlotClass::C0, 12), Some(64));
}

#[test]
fn slot_ref_finalize_keeps_a_pending_cpu_binding_readable() {
    let mut t = BindTables::new(true);
    t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C3, id(4, 0), 0x7000, 32).unwrap();
    assert_eq!(finalize_slot_ref(&mut t, Route::ComputeOnly, SlotClass::C3, 4, None).unwrap(), SlotRefFinal::KeptPendingCpu);
    let c = t.compute.as_ref().unwrap();
    assert!(matches!(c.get(SlotClass::C3, 4), Some(Bound::PendingCpu { ptr: 0x7000, len: 32 })));
    assert_eq!(c.pending_len(SlotClass::C3, 4), Some(32), "the CN-A CPU bytes stay visible to the consumer");
    assert!(finalize_slot_ref(&mut t, Route::ComputeOnly, SlotClass::C12, 4, None).is_err());
    assert!(finalize_slot_ref(&mut t, Route::ComputeOnly, SlotClass::C3, C3_SLOTS, None).is_err());
}

#[test]
fn ring_never_reuses_a_page_before_its_fence() {
    let (mut ring, allocated) = fake::ring(64, 256);
    let frame = |ring: &mut super::ring::FrameRing| -> Vec<u64> {
        (0..8).map(|_| ring.write(&[0u8; 64], 64).unwrap()).map(|s| s.generation).collect()
    };
    let g1 = frame(&mut ring);
    let pages_frame_1 = allocated.load(std::sync::atomic::Ordering::SeqCst);
    ring.end_frame(1);
    let _ = frame(&mut ring);
    ring.end_frame(2);
    // Frame 1 not complete: frame 3 must allocate fresh pages.
    let before = allocated.load(std::sync::atomic::Ordering::SeqCst);
    let _ = frame(&mut ring);
    assert_eq!(allocated.load(std::sync::atomic::Ordering::SeqCst), before + pages_frame_1);
    ring.end_frame(3);
    ring.retire(1);
    assert_eq!(ring.free_pages(), pages_frame_1);
    let before = allocated.load(std::sync::atomic::Ordering::SeqCst);
    let g4 = frame(&mut ring);
    assert_eq!(allocated.load(std::sync::atomic::Ordering::SeqCst), before, "frame-1 pages reused after its fence");
    assert!(g4.iter().all(|g| !g1.contains(g)), "generations stay unique");
    ring.retire(3);
    assert_eq!(ring.in_flight_pages(), 0);
}

#[test]
fn ring_preserves_persistent_camera_slot_after_recording_retires() {
    // K can remain bound when the next frame's camera update returns Unchanged. Retiring the
    // original recording is not permission to overwrite the constant still in BindTables.
    let (mut ring, allocated) = fake::ring(64, 64);
    let mut tables = BindTables::new(false);
    let semantic = id(7, 1);
    let camera_k = [0x37u8; 16];
    publish_transient(&mut tables, Route::GraphicsOnly, &mut ring, semantic, &camera_k).unwrap();
    ring.end_frame(1);
    ring.retire(1);
    let next = ring.write(&[0xCDu8; 64], 64).unwrap();
    assert_eq!(allocated.load(std::sync::atomic::Ordering::SeqCst), 2);
    let Some(Bound::Transient(bound)) = tables.gfx.get(SlotClass::C3, 7) else { panic!("K missing") };
    assert_ne!(bound.slice.ring().expect("ring-backed transient").buffer, next.buffer, "persistent slot pins the entire retired page");
    // SAFETY: bound owns the slice lease, so its bytes must stay immutable after retirement.
    assert_eq!(unsafe { bound.slice.ring().expect("ring-backed transient").bytes() }, camera_k);
    let old_buffer = bound.slice.ring().expect("ring-backed transient").buffer;
    tables.bind(Route::GraphicsOnly, SlotClass::C3, semantic, Bound::Null).unwrap();
    // The next page is full, so a new allocation must look in the retired list. Once the slot
    // releases the lease the old page becomes reusable without another retirement call.
    let reused = ring.write(&[0xAAu8; 64], 64).unwrap();
    assert_eq!(reused.buffer, old_buffer);
    assert_eq!(allocated.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn ring_preserves_descriptor_lease_after_slot_release() {
    let (mut ring, allocated) = fake::ring(64, 64);
    let slice = ring.write(&[0x23u8; 64], 64).unwrap();
    let old_buffer = slice.buffer;
    let old_ptr = slice.cpu_ptr();
    let descriptor = slice.buffer_slice();
    drop(slice);
    ring.end_frame(1);
    ring.retire(1);
    let next = ring.write(&[0xEFu8; 64], 64).unwrap();
    assert_ne!(next.buffer, descriptor.buffer, "descriptor/recording leases pin bytes too");
    // SAFETY: descriptor owns the page lease; this slice has no concurrent writer.
    assert_eq!(unsafe { std::slice::from_raw_parts(old_ptr, 64) }, [0x23u8; 64]);
    drop(descriptor);
    let reused = ring.write(&[0xAAu8; 64], 64).unwrap();
    assert_eq!(reused.buffer, old_buffer);
    assert_eq!(allocated.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn ring_does_not_recycle_a_page_with_an_upgradeable_weak_lease() {
    let (mut ring, _) = fake::ring(64, 64);
    let slice = ring.write(&[0x12u8; 64], 64).unwrap();
    let old_buffer = slice.buffer;
    let weak = Arc::downgrade(&slice.lease);
    drop(slice);
    ring.end_frame(1);
    ring.retire(1);
    let next = ring.write(&[0xFEu8; 64], 64).unwrap();
    assert_ne!(next.buffer, old_buffer);
    assert!(weak.upgrade().is_some(), "page still belongs to the retired list");
    drop(weak);
    assert_eq!(ring.write(&[0x11u8; 64], 64).unwrap().buffer, old_buffer);
}

#[test]
fn non_coherent_pages_report_atom_aligned_flushes() {
    let allocated = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mem = fake::HeapMemory { allocated, coherent: false };
    let mut ring = super::ring::FrameRing::new(Box::new(mem), fake::limits(64), 4096);
    ring.write(&[1u8; 100], 0).unwrap();
    let ranges = ring.flush_ranges();
    assert_eq!(ranges.len(), 1);
    assert_eq!((ranges[0].offset, ranges[0].size), (0, 128));
    let (coherent, _) = fake::ring(64, 4096);
    assert!(coherent.flush_ranges().is_empty());
}

// ------------------------------------------------------------------ CN-G

#[test]
fn typed_view_formats_and_stride_derivation() {
    let identity = |m: ash::vk::ComponentMapping| {
        use ash::vk::ComponentSwizzle as S;
        [(m.r, S::R), (m.g, S::G), (m.b, S::B), (m.a, S::A)].iter().all(|&(c, own)| c == S::IDENTITY || c == own)
    };
    for &code in CN_G_FORMAT_CODES {
        let native = sv_vkcore::vk_formats::engine_format_to_vk(code, 0)
            .unwrap_or_else(|| panic!("code {code:#x} is a 00090C10 switch arm without a shared vk_formats row"));
        if !identity(native.swizzle) {
            // A texel buffer view cannot route lanes (e.g. 0x15, BGRA-ordered 10:10:10:2): named refusal.
            assert!(typed_view(code, 0).is_err(), "code {code:#x} needs a lane route");
            continue;
        }
        let view = typed_view(code, 0).unwrap_or_else(|e| panic!("code {code:#x}: {e:#}"));
        assert_eq!(view, TexelView { stride: native.bytes_per_block, format: Some(native.format) });
        assert_eq!(typed_view(code, 32).unwrap().stride, 32);
    }
    assert_eq!(typed_view(ENGINE_FORMAT_RAW, 0).unwrap(), TexelView { stride: 1, format: None });
    assert!(typed_view(0x0F, 0).is_err(), "not an arm of the switch");
    assert!(typed_view(0x01, 0).is_err());
}

#[test]
fn typed_view_publish_copies_and_binds_class_zero() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(false);
    let mut src = vec![3u8; 16 * 4];
    publish_typed_view(&mut t, Route::Graphics, &mut ring, id(30, 1), &src, 16, 0x02).unwrap();
    src.fill(0);
    let Some(Bound::Transient(c)) = t.gfx.get(SlotClass::C0, 30) else { panic!() };
    assert_eq!(unsafe { c.slice.ring_slice().bytes() }[0], 3);
    assert_eq!(c.view, Some(TexelView { stride: 16, format: None }), "stride != 0 takes the stock structured branch (00090C10 ignores fmt; contracts/t_6ed9425a.md)");
    assert_eq!(t.gfx.dirty, 2);
    assert!(publish_typed_view(&mut t, Route::Graphics, &mut ring, id(30, 1), &src, 0, 0x15).is_err());
}

#[test]
fn typed_view_publish_follows_the_stock_branch_order() {
    let (mut ring, _) = fake::ring(64, 4096);
    let mut t = BindTables::new(false);
    let src = vec![7u8; 0x68];
    // Every chunk caller passes fmt 0 with a nonzero stride: structured view, format ignored.
    publish_typed_view(&mut t, Route::Graphics, &mut ring, id(31, 0), &src, 0x68, 0).unwrap();
    let Some(Bound::Transient(c)) = t.gfx.get(SlotClass::C0, 31) else { panic!() };
    assert_eq!(c.view, Some(TexelView { stride: 0x68, format: None }));
    assert_eq!(c.bytes, 0x68);
    // Raw 0x27 ignores the stride arm.
    publish_typed_view(&mut t, Route::Graphics, &mut ring, id(32, 0), &src, 4, ENGINE_FORMAT_RAW).unwrap();
    let Some(Bound::Transient(c)) = t.gfx.get(SlotClass::C0, 32) else { panic!() };
    assert_eq!(c.view, Some(TexelView { stride: 4, format: None }));
    // fmt 0 with stride 0 reaches the format switch and is refused.
    assert!(publish_typed_view(&mut t, Route::Graphics, &mut ring, id(33, 0), &src, 0, 0).is_err());
    // bytes == 0 clears and never reads the format.
    publish_typed_view(&mut t, Route::Graphics, &mut ring, id(31, 0), &[], 0, 0xEE).unwrap();
    assert!(matches!(t.gfx.get(SlotClass::C0, 31), Some(Bound::Null) | None));
}

// ------------------------------------------------------------------ 5. vertex_stream (CN-B)

#[test]
fn vertex_reservations_are_adjacent_stable_and_roll_over() {
    let (mut ring, _) = fake::ring(64, 1 << 20);
    let mut v = VertexStreams::default();
    let a = v.reserve(&mut ring, 3, 0x18).unwrap();
    let b = v.reserve(&mut ring, 8, 0x18).unwrap();
    assert_eq!((a.first_vertex, b.first_vertex), (0, 3));
    assert_eq!(b.ptr as usize - a.ptr as usize, 3 * 0x18);
    assert_eq!(a.buffer, b.buffer);
    assert_eq!(a.base_offset % 64, 0);
    unsafe { std::ptr::write_bytes(a.ptr, 0xAB, 3 * 0x18) };
    // count == 0 returns the cursor without advancing.
    let z = v.reserve(&mut ring, 0, 0x18).unwrap();
    assert_eq!(z.first_vertex, 11);
    assert_eq!(v.reserve(&mut ring, 1, 0x18).unwrap().first_vertex, 11);
    // Stride change opens a new stream at vertex 0.
    let c = v.reserve(&mut ring, 4, 0x10).unwrap();
    assert_eq!(c.first_vertex, 0);
    assert_ne!(c.stream_serial, a.stream_serial);
    // Page rollover: earlier pointers keep their bytes.
    let per_page = (VERTEX_PAGE_BYTES / 0x10) as u32;
    let _ = v.reserve(&mut ring, per_page - 4, 0x10).unwrap();
    let d = v.reserve(&mut ring, 1, 0x10).unwrap();
    assert_eq!(d.first_vertex, 0);
    assert_ne!(d.stream_serial, c.stream_serial);
    assert!(unsafe { std::slice::from_raw_parts(a.ptr, 3 * 0x18) }.iter().all(|&x| x == 0xAB));
    assert!(v.reserve(&mut ring, 1, 0).is_err());
    v.end_frame();
    assert!(v.current().is_none());
}

#[test]
fn oversized_vertex_reservation_gets_its_own_stream() {
    let (mut ring, _) = fake::ring(64, 1 << 20);
    let mut v = VertexStreams::default();
    let big = (VERTEX_PAGE_BYTES / 4) as u32 + 10;
    let r = v.reserve(&mut ring, big, 4).unwrap();
    assert_eq!(r.first_vertex, 0);
    assert!(v.current().unwrap().capacity >= big);
}

// ------------------------------------------------------------------ 6. sh_user_data (CN-C)

#[test]
fn scalar_arguments_are_sticky_bounded_and_mapped_to_push_offsets() {
    let mut t = BindTables::new(true);
    set_scalars(&mut t, Route::Graphics, 2, &[0xA, 0xB, 0xC], 8).unwrap();
    assert!(set_scalars(&mut t, Route::Graphics, 6, &[1, 2, 3], 8).is_err(), "past the stage's user dwords");
    let push = t.gfx.user_data.push_block(&[(2, 0), (4, 8)], 16).unwrap();
    assert_eq!(&push[0..4], &0xAu32.to_le_bytes());
    assert_eq!(&push[8..12], &0xCu32.to_le_bytes());
    assert!(t.gfx.user_data.push_block(&[(5, 0)], 16).is_err(), "unwritten dword read by the pass");
    assert!(t.gfx.user_data.push_block(&[(2, 16)], 16).is_err());
    // Sticky across a pass switch; N singles == one range.
    let mut s = super::constants::UserDataShadow::default();
    for (i, v) in [0xAu32, 0xB, 0xC].iter().enumerate() {
        s.set_scalars(2 + i as u32, &[*v], 8).unwrap();
    }
    assert_eq!(s.push_block(&[(2, 0), (3, 4), (4, 8)], 12).unwrap(), t.gfx.user_data.push_block(&[(2, 0), (3, 4), (4, 8)], 12).unwrap());
    assert_eq!(t.compute.as_ref().unwrap().user_data.get(3), Some(0xB));
}

// ------------------------------------------------------------------ 7. frame_constant_rows (CN-D)

#[test]
fn frame_rows_copy_0x7fc_rotate_by_serial_and_skip_unchanged() {
    let (mut ring, _) = fake::ring(64, 1 << 16);
    let mut rows = FrameRows::default();
    let row = vec![5u8; FRAME_ROW_BYTES];
    let (s0, up0) = rows.publish_row(&mut ring, 1, 4, 30, &row).unwrap();
    assert!(up0);
    assert_eq!(unsafe { s0.bytes() }.len(), FRAME_ROW_BYTES.div_ceil(16) * 16);
    let (s0b, up) = rows.publish_row(&mut ring, 1, 4, 33, &row).unwrap();
    assert!(!up, "same lane (33 % 3 == 30 % 3), same bytes, same frame: no new slice");
    assert_eq!(s0b.generation, s0.generation);
    let (s1, up1) = rows.publish_row(&mut ring, 1, 4, 31, &row).unwrap();
    assert!(up1 && s1.generation != s0.generation, "another lane is another slice");
    let (_, up2) = rows.publish_row(&mut ring, 2, 4, 30, &row).unwrap();
    assert!(up2, "a new recording copies again (slices retire with their recording)");
    assert!(rows.publish_row(&mut ring, 2, 4, 30, &row[..100]).is_err());
    assert_eq!((rotating_lane(0), rotating_lane(4), rotating_lane(5)), (0, 1, 2));

    let mut t = BindTables::new(true);
    let changed = vec![6u8; FRAME_ROW_BYTES];
    publish_frame_row(&mut t, Route::Graphics, &mut ring, &mut rows, 3, 9, 1, id(12, 0), &changed).unwrap();
    assert_eq!(t.gfx.dirty, 0x1000);
    t.gfx.take_dirty();
    publish_frame_row(&mut t, Route::Graphics, &mut ring, &mut rows, 3, 9, 1, id(12, 0), &changed).unwrap();
    assert_eq!(t.gfx.dirty, 0, "unchanged row: no rebind");
}

// ------------------------------------------------------------------ 8. wrapper_vtable (BN-E)

#[test]
fn wrapper_slots_map_to_semantic_class_and_domain() {
    assert_eq!(wrapper_route(WRAPPER_TABLE_DCB), Some(Route::GraphicsOnly));
    assert_eq!(wrapper_route(WRAPPER_TABLE_ACB), Some(Route::ComputeOnly));
    assert_eq!(wrapper_route(0x1234), None);
    assert_eq!(wrapper_semantic(0xA0).unwrap().class(), SlotClass::C3);
    assert_eq!(wrapper_semantic(0xD8).unwrap().class(), SlotClass::C0);
    assert_eq!(wrapper_semantic(0x148).unwrap().class(), SlotClass::C0);
    assert!(wrapper_semantic(0x158).is_none());
    let offsets: Vec<u16> = WRAPPER_BIND_SLOTS.iter().map(|(o, _)| *o).collect();
    assert_eq!(offsets, (0x98..=0x150).step_by(8).collect::<Vec<u16>>(), "every slot +0x98..+0x150 has one adapter");
    let mut t = BindTables::new(true);
    wrapper_bind_pointer(&mut t, WRAPPER_TABLE_ACB, 0xA0, id(3, 2), 0x900).unwrap();
    assert!(t.gfx.get(SlotClass::C3, 3).unwrap().is_null());
    assert_eq!(t.compute.as_ref().unwrap().dirty, 0x4000);
    wrapper_bind_pointer(&mut t, WRAPPER_TABLE_DCB, 0xD8, id(3, 1), 0x900).unwrap();
    assert_eq!(t.gfx.dirty, 2);
    assert!(wrapper_bind_pointer(&mut t, WRAPPER_TABLE_DCB, 0x90, id(3, 1), 0x900).is_err());
}

// ------------------------------------------------------------------ 9. dictionary_bind (BN-A2) and BN-A

#[derive(Default)]
struct Mem(HashMap<usize, u8>);

impl Mem {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.0.insert(at + i, *b);
        }
    }
    fn read<const N: usize>(&self, at: usize) -> [u8; N] {
        std::array::from_fn(|i| *self.0.get(&(at + i)).unwrap_or(&0))
    }
}

impl TitleMem for Mem {
    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes(self.read(at))
    }
    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.read(at))
    }
    fn u64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.read(at))
    }
}

#[derive(Default)]
struct Declared(Vec<(usize, AccessMode)>);
impl AccessDeclare for Declared {
    fn declare(&mut self, backing: usize, mode: AccessMode) {
        self.0.push((backing, mode));
    }
}

const BUCKETS: usize = 0x10_0000;
const BACKING: usize = 0x20_0000;
const VIEW: usize = 0x30_0000;

/// Two-bucket dictionary: bucket 1 chains 0x8457cde9 (id 0x51) -> 0xe2184fed (id 0);
/// bucket 0 holds 0xf1c91ae2 (id 0x60).
fn dictionary() -> (Mem, TitleDictionary) {
    let mut m = Mem::default();
    let (e1, e2, e3) = (0x11_0000usize, 0x11_0100usize, 0x11_0200usize);
    m.put(BUCKETS, &(e3 as u64).to_le_bytes());
    m.put(BUCKETS + 8, &(e1 as u64).to_le_bytes());
    m.put(e1, &0x8457_cde9u32.to_le_bytes());
    m.put(e1 + 4, &0x51u16.to_le_bytes());
    m.put(e1 + 8, &(e2 as u64).to_le_bytes());
    m.put(e2, &0xe218_4fedu32.to_le_bytes());
    m.put(e3, &0xf1c9_1ae2u32.to_le_bytes());
    m.put(e3 + 4, &0x60u16.to_le_bytes());
    m.put(BACKING + BACKING_REGISTRY_ID, &3u16.to_le_bytes());
    m.put(BACKING + OBJECT_VIEW, &(VIEW as u64).to_le_bytes());
    (m, TitleDictionary { buckets: BUCKETS, bucket_count: 2 })
}

#[test]
fn dictionary_bind_hit_miss_mode_and_id_zero() {
    let (m, dict) = dictionary();
    assert_eq!(0x8457_cde9u32 % 2, 1);
    assert_eq!(dict.lookup(&m, 0x8457_cde9), 0x51);
    assert_eq!(dict.lookup(&m, 0xe218_4fed), 0);
    assert_eq!(dict.lookup(&m, 0xf1c9_1ae2), 0x60);
    assert_eq!(dict.lookup(&m, 0x1234_5679), 0);
    let mut cache = DictionaryCache::default();
    let mut t = BindTables::new(true);
    let mut access = Declared::default();
    // hit: graphics domain only, access declared (registry id 3 within capacity 8).
    assert_eq!(bind_dictionary(&mut t, &mut cache, &m, dict, 2, 0x8457_cde9, BACKING, 8, &mut access).unwrap(), BACKING);
    assert!(matches!(t.gfx.get(SlotClass::C0, 0x51 >> 2), Some(Bound::Record(p)) if p.get() == VIEW));
    assert!(t.compute.as_ref().unwrap().get(SlotClass::C0, 0x51 >> 2).unwrap().is_null());
    assert_eq!(t.gfx.dirty, 1 << 1);
    assert_eq!(access.0, vec![(BACKING, AccessMode::Dictionary)]);
    // id-0 entry, miss, mode != 2, null backing: no-ops returning the backing.
    t.gfx.take_dirty();
    for (mode, hash, backing) in [(2, 0xe218_4fed, BACKING), (2, 0x1234_5679, BACKING), (1, 0xf1c9_1ae2, BACKING), (2, 0xf1c9_1ae2, 0)] {
        assert_eq!(bind_dictionary(&mut t, &mut cache, &m, dict, mode, hash, backing, 8, &mut access).unwrap(), backing);
    }
    assert_eq!(t.gfx.dirty, 0);
    // Registry id outside capacity: bind without declaration.
    let mut quiet = Declared::default();
    bind_dictionary(&mut t, &mut cache, &m, dict, 2, 0xf1c9_1ae2, BACKING, 2, &mut quiet).unwrap();
    assert!(quiet.0.is_empty());
    assert!(matches!(t.gfx.get(SlotClass::C0, 0x60 >> 2), Some(Bound::Record(_))));
}

#[test]
fn wrapper_bind_reads_the_view_and_null_wrapper_binds_null() {
    let (m, _) = dictionary();
    let mut t = BindTables::new(true);
    assert!(bind_wrapper(&mut t, Route::Graphics, &m, id(40, 3), BACKING).unwrap());
    for d in [&t.gfx, t.compute.as_ref().unwrap()] {
        assert!(matches!(d.get(SlotClass::C0, 40), Some(Bound::Record(p)) if p.get() == VIEW));
        assert_eq!(d.dirty, 8);
    }
    assert!(bind_wrapper(&mut t, Route::Graphics, &m, id(40, 3), 0).unwrap());
    assert!(!bind_wrapper(&mut t, Route::Graphics, &m, id(40, 3), 0).unwrap(), "null twice: no change");
    let mut access = Declared::default();
    bind_backing(&mut t, Route::Graphics, &m, id(41, 0), BACKING, 8, AccessMode::SampledPlane, &mut access).unwrap();
    assert_eq!(access.0, vec![(BACKING, AccessMode::SampledPlane)]);
}

// ------------------------------------------------------------------ 10. sf_journal (BN-D)

#[test]
fn sf_sampler_index_formula_over_every_control_word() {
    for control in 0..=u16::MAX {
        let low = u32::from(control & 0xFF);
        let high = u32::from(control >> 8);
        let expect = ((low + 3 * high) % 256 % 6) as u8;
        assert_eq!(sf_sampler_index(control), expect);
        assert!(sf_sampler_index(control) < 6);
    }
    assert_eq!(sf_sampler_index(0x0102), (2 + 3) % 6);
}

#[test]
fn ui_plane_binds_keep_the_sampler_side_cell_and_clear_only_the_ui_domain() {
    let mut ui = Domain::new();
    let mut gfx = BindTables::new(false);
    gfx.bind(Route::Graphics, SlotClass::C0, id(319, 1), Bound::Record(nz(0x77))).unwrap();
    bind_ui_plane(&mut ui, id(319, 1), 0x1234, Some(sf_sampler_index(0x0203))).unwrap();
    let e = ui.entry(key(Table::B, 319)).unwrap();
    assert!(matches!(e.bound, Bound::Record(p) if p.get() == 0x1234));
    assert_eq!(e.sampler, sf_sampler_index(0x0203));
    // last wins
    bind_ui_plane(&mut ui, id(319, 1), 0x5678, None).unwrap();
    assert!(matches!(ui.get(SlotClass::C0, 319), Some(Bound::Record(p)) if p.get() == 0x5678));
    ui.clear();
    assert!(ui.get(SlotClass::C0, 319).unwrap().is_null());
    assert!(matches!(gfx.gfx.get(SlotClass::C0, 319), Some(Bound::Record(_))), "discard clears only the UI domain");
}

// ------------------------------------------------------------------ context identity

#[test]
fn context_keys_never_collide_and_registry_is_opt_in() {
    use super::context::*;
    let title = ContextKey::title(0x1234_5000).unwrap();
    assert!(title.is_title());
    assert_eq!(ContextKey::native(0x1234_5000).map(|k| k.is_title()), Some(false));
    assert_ne!(Some(title), ContextKey::native(0x1234_5000));
    assert!(ContextKey::title(0).is_none() && ContextKey::native(0).is_none());
    with_tables(title, false, |t| t.bind(Route::Graphics, SlotClass::C0, id(1, 0), Bound::Record(nz(9))).unwrap());
    let k = key(Table::A, 1);
    assert!(authoritative_entry(title, k, false).is_none(), "registered but not authoritative: readers keep the title words");
    set_authoritative(title, true);
    assert!(matches!(authoritative_entry(title, k, false), Some(Some(SlotEntry { bound: Bound::Record(_), .. }))));
    assert!(matches!(authoritative_entry(title, k, true), Some(None)), "no companion domain");
    retire(title);
    assert!(authoritative_entry(title, k, false).is_none());
}

#[test]
fn leased_graphics_c3_matches_companion_and_releases_storage() -> Result<()> {
    use ash::vk::Handle;
    use crate::startup_reader_draws::BufferSlice;
    let mut t = BindTables::new(true);
    let lease = Arc::new(());
    let slice = BufferSlice { buffer: vk::Buffer::from_raw(1), offset: 0, range: 80, lease: lease.clone() };
    let generation = next_recording_generation();
    publish_recording_c3_to(&mut t, Route::Graphics, 0x205, Some((slice, 80, generation)))?;
    for domain in [&t.gfx, t.compute.as_ref().unwrap()] {
        let Some(Bound::Transient(c)) = domain.get(SlotClass::C3, 0x81) else { panic!() };
        assert_eq!((c.vec4, c.bytes, c.generation), (5, 80, generation));
    }
    publish_recording_c3_to(&mut t, Route::Graphics, 0x205, None)?;
    assert_eq!(Arc::strong_count(&lease), 1);
    Ok(())
}
