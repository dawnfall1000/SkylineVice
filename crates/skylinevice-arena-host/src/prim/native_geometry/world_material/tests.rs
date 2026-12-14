//! GPU-free tests of the native world material planner and publisher (fake title memory, heap
//! ring pages). Every test runs over [`Guard`], which panics if the opaque pass handle range is
//! read or written: the planner and publisher must never dereference a native `PassHandle`.

use std::ops::Range;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Result, bail};
use ash::vk;
use sv_prim::bind_tables::ring::{RingMemory, RingPage};
use sv_prim::bind_tables::{
    BindTables, Bound, FrameRing, RingLimits, SlotClass, publish_transient, retain_slot_token,
};
use sv_prim::startup_reader_draws::{SlotKey, Table};

use super::*;
use crate::native_geometry::title_mem::FakeMemory;

const E: usize = 0x10_0000;
const L: usize = 0x20_0000;
const SIZES: usize = 0x21_0000;
const CONST_SLOTS: usize = 0x22_0000;
const TEX_SLOTS: usize = 0x23_0000;
const STARTS: usize = 0x24_0000;
const LISTS: usize = 0x25_0000;
const SET: usize = 0x30_0000;
const HANDLES: usize = 0x31_0000;
const SOURCES: usize = 0x32_0000;
const PREBUILT: usize = 0x33_0000;
const DATA: usize = 0x40_0000;
/// Opaque native pass handle: nothing may touch memory here.
const PASS: usize = 0xDEAD_0000;
const IMAGE: usize = 0x1234_0000;
const EPOCH: u32 = 77;
const TRAILING: u16 = 0x0105;

// ------------------------------------------------------------------------------ fixtures

/// Title memory that forbids the pass handle range and counts writes.
struct Guard {
    inner: FakeMemory,
    writes: Vec<(usize, usize)>,
    /// `(address, persistent)`: a write there stores its first 4 bytes, then fails; a
    /// non-persistent failure happens once (the rollback store then succeeds).
    fail: Option<(usize, bool)>,
}

impl TitleMemory for Guard {
    fn global(&self, va: u32) -> usize {
        self.inner.global(va)
    }
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        assert!(
            !overlaps(address, out.len()),
            "native pass handle read at {address:#x}"
        );
        self.inner.read(address, out)
    }
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
        assert!(
            !overlaps(address, bytes.len()),
            "native pass handle written at {address:#x}"
        );
        self.writes.push((address, bytes.len()));
        if let Some((at, persistent)) = self.fail {
            if at == address {
                if !persistent {
                    self.fail = None;
                }
                self.inner.write(address, &bytes[..4])?;
                bail!("injected partial write at {address:#x}");
            }
        }
        self.inner.write(address, bytes)
    }
}

fn overlaps(address: usize, len: usize) -> bool {
    let forbidden: Range<usize> = PASS..PASS + 0x1000;
    address < forbidden.end && address + len > forbidden.start
}

impl Guard {
    fn poke(&mut self, address: usize, bytes: &[u8]) {
        self.inner.write(address, bytes).unwrap();
    }
    fn p16(&mut self, address: usize, v: u16) {
        self.poke(address, &v.to_le_bytes());
    }
    fn p64(&mut self, address: usize, v: u64) {
        self.poke(address, &v.to_le_bytes());
    }
    fn peek64(&self, address: usize) -> u64 {
        self.inner.u64_at(address).unwrap()
    }
}

/// Fake native effect tables (readiness is `()`: no catalogue is needed).
struct Fake {
    row: [u8; 24],
    param_dwords: u8,
    techniques: Vec<usize>,
    inactive_id: Option<u8>,
}

impl EffectCatalogue for Fake {
    type Readiness = ();

    fn inactive_graphics_scalar(&self, image: usize, pass: usize, id: u8) -> bool {
        image == IMAGE && pass == PASS && self.inactive_id == Some(id)
    }

    fn resolve(
        &self,
        _mem: &dyn TitleMemory,
        _image: usize,
        effect: usize,
        selector: u8,
        pass_index: u32,
    ) -> std::result::Result<ResolvedPass<()>, Skip> {
        if effect != E {
            return skip(Refusal::EffectNotNative, "fake: other effect");
        }
        let Some(&count) = self.techniques.get(usize::from(selector)) else {
            return skip(Refusal::SelectorOutOfRange, "fake selector");
        };
        if pass_index as usize >= count {
            return skip(Refusal::PassOutsideTechnique, "fake pass");
        }
        Ok(ResolvedPass {
            name: "fake_effect",
            readiness: (),
            effect_ordinal: 3,
            pass_ordinal: 0,
            pass: PASS,
            row: self.row,
            layout: L,
            param_dwords: self.param_dwords,
        })
    }
}

struct World {
    mem: Guard,
    fake: Fake,
}

impl World {
    /// `slots`: `(constant slot, size)` per constant index; `tex_slots` per texture index.
    fn new(consts: &[(u16, u16)], tex_slots: &[u16], list: &[u8], param_dwords: u8) -> Self {
        let mut mem = Guard {
            inner: FakeMemory::default(),
            writes: Vec::new(),
            fail: None,
        };
        mem.p64(SET, E as u64);
        mem.p64(SET + 8, SOURCES as u64);
        mem.p64(SET + 16, HANDLES as u64);
        mem.p64(E, L as u64);
        mem.poke(L, &[consts.len() as u8, tex_slots.len() as u8]);
        mem.p64(L + 0x18, SIZES as u64);
        mem.p64(L + 0x28, CONST_SLOTS as u64);
        mem.p64(L + 0x30, TEX_SLOTS as u64);
        mem.p64(L + 0x58, STARTS as u64);
        mem.p64(L + 0x60, LISTS as u64);
        mem.p16(L + 0x68, 1);
        mem.p16(L + 0x6A, list.len() as u16);
        mem.p16(STARTS, 0);
        mem.poke(LISTS, list);
        for (i, &(slot, size)) in consts.iter().enumerate() {
            mem.p16(CONST_SLOTS + 2 * i, slot);
            mem.p16(SIZES + 2 * i, size);
        }
        for (i, &slot) in tex_slots.iter().enumerate() {
            mem.p16(TEX_SLOTS + 2 * i, slot);
        }
        let g = mem.global(TRAILING_SLOT_VA);
        mem.p16(g, TRAILING);
        let g = mem.global(FRAME_EPOCH_VA);
        mem.poke(g, &EPOCH.to_le_bytes());
        World {
            mem,
            fake: Fake {
                row: [0; 24],
                param_dwords,
                techniques: vec![1],
                inactive_id: None,
            },
        }
    }

    fn data(&mut self, index: usize, bytes: &[u8]) -> usize {
        let at = DATA + 0x100 * index;
        self.mem.poke(at, bytes);
        at
    }

    fn source(&mut self, index: usize, address: usize) {
        self.mem.p64(SOURCES + 8 * index, address as u64);
    }

    fn handle(&mut self, index: usize, value: u64) {
        self.mem.p64(HANDLES + 8 * index, value);
    }

    fn prebuilt(&mut self, index: usize, ptr: usize) {
        self.mem.p64(SET + 48, PREBUILT as u64);
        self.mem.p64(PREBUILT + 16 * index, ptr as u64);
    }

    fn plan(&self) -> std::result::Result<MaterialPlan<()>, Skip> {
        plan_material(&self.mem, &self.fake, IMAGE, SET, 0, 0)
    }
}

struct HeapPage(#[allow(dead_code)] Box<[u128]>);

/// Heap pages; `fail_after` allocations succeed, the next fails.
struct Heap {
    allocated: Arc<AtomicUsize>,
    fail_after: usize,
}

impl RingMemory for Heap {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        if self.allocated.fetch_add(1, Ordering::SeqCst) >= self.fail_after {
            bail!("heap ring exhausted");
        }
        let mut block = vec![0u128; size.div_ceil(16) as usize].into_boxed_slice();
        // The writable pointer is taken before the allocation is shared; the lease only keeps it alive.
        let mapped = NonNull::new(block.as_mut_ptr().cast::<u8>()).unwrap();
        Ok(RingPage {
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: true,
            lease: Arc::new(HeapPage(block)),
        })
    }
}

fn ring(page: u64, fail_after: usize) -> (FrameRing, Arc<AtomicUsize>) {
    let limits = RingLimits {
        min_storage_buffer_offset_alignment: 16,
        min_uniform_buffer_offset_alignment: 16,
        min_texel_buffer_offset_alignment: 16,
        non_coherent_atom_size: 16,
    };
    let allocated = Arc::new(AtomicUsize::new(0));
    (
        FrameRing::new(
            Box::new(Heap {
                allocated: allocated.clone(),
                fail_after,
            }),
            limits,
            page,
        ),
        allocated,
    )
}

fn transient(tables: &BindTables, id: u16) -> Option<Vec<u8>> {
    match tables.gfx.get(SlotClass::C3, usize::from(id >> 2))? {
        // SAFETY: the test owns the heap page; nothing writes it concurrently.
        Bound::Transient(t) => Some(unsafe { t.slice.ring().expect("ring-backed transient").bytes() }.to_vec()),
        _ => None,
    }
}

fn texture(tables: &BindTables, id: u16) -> Option<Bound> {
    tables.gfx.get(SlotClass::C0, usize::from(id >> 2)).cloned()
}

fn seeded_state() -> MaterialState {
    let mut state = MaterialState::default();
    state.pass = Some(AppliedPass {
        pass: 0x1,
        effect_ordinal: 9,
        pass_ordinal: 9,
    });
    state.fixed.raster = Some(9);
    state
}

const TAG: u64 = 1 << 63;

// ------------------------------------------------------------------------------ tests

#[test]
fn path_a_trailing_zero_textures_constants_and_tagged_handles() {
    // list: id 0, flag 1, textures {0, 1}, constants {0, 1}
    let mut w = World::new(
        &[(0x0049, 16), (0, 16)],
        &[0x0005, 0x0009],
        &[0, 1, 2, 0, 1, 2, 0, 1],
        2,
    );
    let pattern: Vec<u8> = (1..=16).collect();
    let src0 = w.data(0, &pattern);
    w.source(0, src0);
    w.source(1, 0); // slot 0: never read, so a null source is not refused
    w.handle(0, 0x5000);
    // Tagged live handle: object 0x6000 index 3, table entry {owner, live 2/1}.
    w.handle(1, TAG | 0x6000);
    w.mem.p16(0x6000 + 6, 3);
    w.mem.p64(w.mem.global(TAG_TABLE_VA), 0x7000);
    w.mem.poke(0x7000 + 48 + 12, &[2]);
    w.mem.poke(0x7000 + 48 + 14, &[1]);
    w.mem.p64(0x7000 + 48, 0x8000);
    w.mem.p64(0x8000 + 40, 0x9000);
    w.fake.row = [0; 24];
    w.fake.row[6] = 3;
    w.fake.row[7] = 4;
    w.fake.row[8] = 5;
    w.fake.row[9] = 6;
    w.fake.row[10] = 0x0F | 0x40 | 0x80;

    let plan = w.plan().expect("plan");
    assert_eq!(plan.pass, PASS);
    assert_eq!((plan.effect_ordinal, plan.pass_ordinal), (3, 0));
    assert_eq!(plan.epoch, EPOCH);
    assert_eq!(
        plan.fixed,
        FixedChanges {
            raster: Some(3),
            depth: Some(4 + 0x100),
            color: Some(5 + 0x100),
            stencil: Some(6)
        }
    );
    assert_eq!(
        plan.ops.len(),
        4,
        "trailing zero block, two textures, one constant: {:?}",
        plan.ops
    );
    assert_eq!(
        plan.ops[0],
        MaterialOp::Constant {
            slot: TRAILING,
            bytes: vec![0; 8]
        }
    );
    assert_eq!(
        plan.ops[1],
        MaterialOp::Texture {
            slot: 5,
            texture: TextureRecord {
                handle: 0x5000,
                record: 0x5000
            }
        }
    );
    assert_eq!(
        plan.ops[2],
        MaterialOp::Texture {
            slot: 9,
            texture: TextureRecord {
                handle: TAG | 0x6000,
                record: 0x9000
            }
        }
    );
    assert_eq!(
        plan.ops[3],
        MaterialOp::Constant {
            slot: 0x49,
            bytes: pattern.clone()
        }
    );
    assert!(w.mem.writes.is_empty(), "planning wrote title memory");

    // The plan owns copies: later source changes do not reach the publish.
    w.mem.poke(src0, &[0xEE; 16]);
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let mut state = MaterialState::default();
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).expect("apply");

    assert_eq!(&transient(&tables, TRAILING).unwrap()[..8], &[0u8; 8]);
    assert_eq!(transient(&tables, 0x49).unwrap(), pattern);
    assert!(matches!(texture(&tables, 5), Some(Bound::Record(p)) if p.get() == 0x5000));
    assert!(matches!(texture(&tables, 9), Some(Bound::Record(p)) if p.get() == 0x9000));
    assert_ne!(tables.gfx.dirty & SlotClass::C0.dirty_bit(5), 0);
    assert_ne!(tables.gfx.dirty & SlotClass::C3.dirty_bit(TRAILING), 0);
    // retain_slot_token cleared the pending cells.
    assert_eq!(
        tables
            .gfx
            .pending_len(SlotClass::C3, usize::from(0x49u16 >> 2)),
        Some(0)
    );
    assert_eq!(
        state.pass,
        Some(AppliedPass {
            pass: PASS,
            effect_ordinal: 3,
            pass_ordinal: 0
        })
    );
    assert!(state.pass_changed);
    assert_eq!(
        state.fixed,
        FixedState {
            raster: Some(3),
            depth: Some(260),
            color: Some(261),
            stencil: Some(6)
        }
    );
    assert!(w.mem.writes.is_empty(), "path A has no title stores");
}

#[test]
fn path_a_default_block_needs_flag_param_bytes_and_slot() {
    for (flag, dwords, trailing, expect) in [
        (1u8, 2u8, TRAILING, true),
        (0, 2, TRAILING, false),
        (1, 0, TRAILING, false),
        (1, 2, 0, false),
    ] {
        let mut w = World::new(&[], &[], &[0, flag, 0, 0], dwords);
        let g = w.mem.global(TRAILING_SLOT_VA);
        w.mem.p16(g, trailing);
        let plan = w.plan().unwrap();
        assert_eq!(
            !plan.ops.is_empty(),
            expect,
            "flag {flag} dwords {dwords} trailing {trailing:#x}"
        );
    }
}

#[test]
fn path_b_prebuilt_constants_trailing_record_and_epoch_stamps() {
    // id 0xFF, flag 1, no textures, constants {0, 1}; constant 1 has a null slot.
    let mut w = World::new(&[(0x0049, 16), (0, 16)], &[], &[0xFF, 1, 0, 2, 0, 1], 1);
    let c0: Vec<u8> = (0x10..0x20).collect();
    let trailing = w.data(1, &[0xAA, 0xBB, 0xCC, 0xDD]);
    let a = w.data(0, &c0);
    w.prebuilt(0, a);
    w.mem.p64(PREBUILT + 16 * 1, 0); // null slot: pointer never needed
    w.mem.p64(PREBUILT + 16 * 2, trailing as u64); // trailing record k3 = 2
    let plan = w.plan().expect("plan");
    assert_eq!(
        plan.ops,
        vec![
            MaterialOp::Constant {
                slot: TRAILING,
                bytes: vec![0xAA, 0xBB, 0xCC, 0xDD]
            },
            MaterialOp::Stamp {
                address: PREBUILT + 32 + 8,
                previous: 0
            },
            MaterialOp::Constant {
                slot: 0x49,
                bytes: c0.clone()
            },
            MaterialOp::Stamp {
                address: PREBUILT + 8,
                previous: 0
            },
            MaterialOp::Stamp {
                address: PREBUILT + 16 + 8,
                previous: 0
            },
        ]
    );
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let mut state = MaterialState::default();
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).unwrap();
    assert_eq!(transient(&tables, 0x49).unwrap(), c0);
    assert_eq!(
        &transient(&tables, TRAILING).unwrap()[..4],
        &[0xAA, 0xBB, 0xCC, 0xDD]
    );
    for stamp in [PREBUILT + 8, PREBUILT + 24, PREBUILT + 40] {
        assert_eq!(w.mem.peek64(stamp), u64::from(EPOCH), "stamp at {stamp:#x}");
    }
    assert_eq!(
        w.mem.writes.len(),
        3,
        "stamps are the only title writes: {:?}",
        w.mem.writes
    );
}

#[test]
fn path_b_flag_zero_stamps_only_the_listed_constants() {
    let mut w = World::new(&[(0x0049, 16)], &[], &[0xFF, 0, 0, 1, 0], 1);
    let c0 = w.data(0, &[7; 16]);
    w.prebuilt(0, c0);
    let plan = w.plan().unwrap();
    assert_eq!(
        plan.ops,
        vec![
            MaterialOp::Constant {
                slot: 0x49,
                bytes: vec![7; 16]
            },
            MaterialOp::Stamp {
                address: PREBUILT + 8,
                previous: 0
            }
        ]
    );
}

#[test]
fn depth_payload_copies_all_bytes_and_requires_a_depth_consumer() {
    for flag in [0, 1] {
        let mut w = World::new(&[(0, 0), (0, 0)], &[], &[1, flag, 0, 1, 0], 20);
        let source: [u8; 80] = std::array::from_fn(|i| (i + 1) as u8);
        let ptr = w.data(0, &source);
        w.prebuilt(2, ptr);
        w.mem.p64(PREBUILT + 40, 13);
        assert_eq!(w.plan().unwrap_err().reason, Refusal::PrebuiltScalarStorageRelative);
        let (plan, payload) = plan_with_scalar(&w.mem, &w.fake, IMAGE, SET, 0, 0, |pass, id, k3| {
            if (pass.param_dwords, id, k3) == (20, 1, 2) { ScalarAction::Depth } else { ScalarAction::Reject }
        }).unwrap();
        w.mem.poke(ptr, &[0; 80]);
        assert_eq!(payload, Some(source));
        assert_eq!(plan.ops, vec![
            MaterialOp::DepthPayloadRequired,
            MaterialOp::Stamp { address: PREBUILT + 40, previous: 13 },
            MaterialOp::Stamp { address: PREBUILT + 8, previous: 0 },
        ]);
        let mut state = seeded_state();
        let mut tables = BindTables::new(false);
        let (mut fr, _) = ring(1 << 16, usize::MAX);
        assert!(apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).is_err());
        assert!(state.pass.is_none());
        assert!(w.mem.writes.is_empty());
        assert_eq!(w.mem.peek64(PREBUILT + 40), 13);
    }
}

#[test]
fn cascade_scalar_retains_exact_size_without_publishing_a_legacy_offset() {
    let mut w = World::new(&[(0, 0)], &[], &[1, 0, 0, 0], 32);
    let source = [0x5a; 128];
    let ptr = w.data(0, &source);
    w.prebuilt(1, ptr);
    let (plan, payload) = plan_with_scalar(&w.mem, &w.fake, IMAGE, SET, 0, 0, |_, _, _| ScalarAction::Capture).unwrap();
    w.mem.poke(ptr, &[0; 128]);
    assert!(payload.is_none());
    assert_eq!(plan.ops[0], MaterialOp::PendingScalar { id: 1, record: 1, bytes: source.to_vec() });
    let mut state = seeded_state();
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    assert!(apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).is_err());
    assert!(state.pass.is_none());
    assert!(w.mem.writes.is_empty());
}

#[test]
fn depth_payload_rejects_missing_or_overflowing_record() {
    let mut w = World::new(&[(0, 0), (0, 0)], &[], &[1, 0, 0, 0], 20);
    for (ptr, reason) in [(0, Refusal::NullPrebuiltRecord), (usize::MAX - 78, Refusal::UnreadableInput)] {
        w.prebuilt(2, ptr);
        let err = plan_with_scalar(&w.mem, &w.fake, IMAGE, SET, 0, 0, |_, _, _| ScalarAction::Depth).unwrap_err();
        assert_eq!(err.reason, reason);
        assert!(w.mem.writes.is_empty());
    }
}

#[test]
fn depth_payload_mounted_vs5136_only() -> Result<()> {
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use crate::startup_effect_readiness::PassStages;
    use crate::startup_native_pass_slots::{link_graphics_pass, linked_scalar_window};
    use std::io::{Read, Seek, SeekFrom};

    let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
        return Ok(());
    };
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = Arc::new(decode_mode_one(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )?);
    for (name, vs) in [(DEPTH_EFFECT, 5136), ("standard", 552)] {
        let ready = Arc::new(EffectReadiness::build_for_effect(Arc::clone(&db), false, name)?);
        let effect = ready.effect(name).unwrap();
        let PassStages::Graphics { vertex, .. } = &effect.passes[0].stages else {
            panic!("expected graphics");
        };
        assert_eq!((vertex.family, vertex.ordinal), (0, vs));
        let mut ids = std::collections::HashMap::new();
        let link = link_graphics_pass(&ready, effect, name, 0, &mut |class, hash| {
            let next = (ids.len() as u16 + 1) << 2;
            *ids.entry((class, hash)).or_insert(next)
        })?;
        let window = linked_scalar_window(&link.user);
        assert_eq!(window, Some((10, 2)));
        let mut resolved = ResolvedPass {
            name,
            readiness: Arc::clone(&ready),
            effect_ordinal: effect.ordinal,
            pass_ordinal: 0,
            pass: PASS,
            row: [0; 24],
            layout: L,
            param_dwords: 20,
        };
        assert_eq!(depth_payload_proven(&resolved, 1, 2, window), vs == 5136);
        for (id, k3, wrong_window) in [
            (0, 2, window), (1, 1, window), (1, 2, None), (1, 2, Some((9, 2))),
        ] {
            assert!(!depth_payload_proven(&resolved, id, k3, wrong_window));
        }
        resolved.name = DEPTH_EFFECT;
        assert_eq!(depth_payload_proven(&resolved, 1, 2, window), vs == 5136);
        for wrong in [19, 21] {
            resolved.param_dwords = wrong;
            assert!(!depth_payload_proven(&resolved, 1, 2, window));
        }
        resolved.param_dwords = 20;
        resolved.pass_ordinal = 1;
        assert!(!depth_payload_proven(&resolved, 1, 2, window));
    }
    Ok(())
}

#[test]
fn path_b_inactive_scalar_stamps_trailing_epoch_without_publishing() {
    for flag in [0, 1] {
        let mut w = World::new(&[(0x49, 16)], &[], &[1, flag, 0, 0], 1);
        w.fake.inactive_id = Some(1);
        // k3=1. A null trailing source would fail if handled as an FF constant.
        w.prebuilt(1, 0);
        let epoch = PREBUILT + 16 + 8;
        w.mem.p64(epoch, 99);
        let plan = w.plan().unwrap();
        assert_eq!(plan.ops, vec![MaterialOp::Stamp { address: epoch, previous: 99 }]);
        assert_eq!(w.mem.peek64(epoch), 99);
        let mut tables = BindTables::new(false);
        let (mut fr, _) = ring(1 << 16, usize::MAX);
        let mut state = seeded_state();
        serve_material(&mut w.mem, &w.fake, &mut tables, &mut fr, &mut state, IMAGE, SET, 0, 0)
            .unwrap();
        assert_eq!(w.mem.peek64(epoch), u64::from(EPOCH));
        assert!(transient(&tables, TRAILING).is_none());
    }
}

#[test]
fn path_b_active_or_unproven_scalar_still_refuses() {
    for inactive_id in [Some(1), None] {
        for flag in [0, 1] {
            let mut w = World::new(&[], &[], &[0, flag, 0, 0], 1);
            w.fake.inactive_id = inactive_id;
            w.prebuilt(0, 0);
            assert_eq!(w.plan().unwrap_err().reason, Refusal::PrebuiltScalarStorageRelative);
            assert!(w.mem.writes.is_empty());
        }
    }
}

#[test]
fn path_b_storage_relative_scalar_is_a_named_refusal_with_no_effect() {
    let mut w = World::new(&[(0x0049, 16)], &[], &[0x12, 1, 0, 1, 0], 1);
    let c0 = w.data(0, &[1; 16]);
    w.prebuilt(0, c0);
    let skip = w.plan().unwrap_err();
    assert_eq!(skip.reason, Refusal::PrebuiltScalarStorageRelative);

    let mut tables = BindTables::new(false);
    let (mut fr, allocated) = ring(1 << 16, usize::MAX);
    let mut state = seeded_state();
    let served = serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut fr,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    );
    assert_eq!(
        served.unwrap_err().reason,
        Refusal::PrebuiltScalarStorageRelative
    );
    assert!(state.pass.is_none(), "stale pass survived a refusal");
    assert_eq!(
        state.fixed.raster,
        Some(9),
        "committed fixed state is retained across a refusal"
    );
    assert!(w.mem.writes.is_empty());
    assert!(transient(&tables, 0x49).is_none());
    assert_eq!(
        allocated.load(Ordering::SeqCst),
        0,
        "no ring use on a refusal"
    );
}

#[test]
fn fixed_state_flags_are_exact() {
    let row = |f: u8| {
        let mut r = [0u8; 24];
        r[6..11].copy_from_slice(&[0x11, 0x22, 0x33, 0x44, f]);
        r
    };
    let none = FixedChanges::default();
    assert_eq!(FixedChanges::of_row(&row(0)), none);
    assert_eq!(
        FixedChanges::of_row(&row(0x40)),
        none,
        "bit 6 alone selects nothing"
    );
    assert_eq!(
        FixedChanges::of_row(&row(0x80)),
        none,
        "bit 7 alone selects nothing"
    );
    assert_eq!(FixedChanges::of_row(&row(0x30)), none);
    assert_eq!(
        FixedChanges::of_row(&row(1)),
        FixedChanges {
            raster: Some(0x11),
            ..none
        }
    );
    assert_eq!(
        FixedChanges::of_row(&row(2)),
        FixedChanges {
            depth: Some(0x22),
            ..none
        }
    );
    assert_eq!(
        FixedChanges::of_row(&row(2 | 0x40)),
        FixedChanges {
            depth: Some(0x122),
            ..none
        }
    );
    assert_eq!(
        FixedChanges::of_row(&row(4)),
        FixedChanges {
            color: Some(0x33),
            ..none
        }
    );
    assert_eq!(
        FixedChanges::of_row(&row(4 | 0x80)),
        FixedChanges {
            color: Some(0x133),
            ..none
        }
    );
    assert_eq!(
        FixedChanges::of_row(&row(8)),
        FixedChanges {
            stencil: Some(0x44),
            ..none
        }
    );
    assert_eq!(
        FixedChanges::of_row(&row(0x40 | 0x80 | 3)).depth,
        Some(0x122)
    );
    assert_eq!(FixedChanges::of_row(&row(0x40 | 0x80 | 3)).color, None);
}

#[test]
fn fixed_state_keeps_unselected_fields_and_records_previous() {
    let mut w = World::new(&[], &[], &[0, 0, 0, 0], 0);
    w.fake.row[6] = 0x21;
    w.fake.row[10] = 1;
    let plan = w.plan().unwrap();
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let mut state = MaterialState::default();
    state.fixed = FixedState {
        raster: Some(1),
        depth: Some(2),
        color: Some(3),
        stencil: Some(4),
    };
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).unwrap();
    assert_eq!(
        state.fixed,
        FixedState {
            raster: Some(0x21),
            depth: Some(2),
            color: Some(3),
            stencil: Some(4)
        }
    );
    assert_eq!(state.previous_fixed.raster, Some(1));
    // Same pass again: identity unchanged.
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).unwrap();
    assert!(!state.pass_changed);
    assert_eq!(state.applied, 2);
}

#[test]
fn dead_tagged_texture_binds_null_and_bad_tags_are_refused() {
    let mut w = World::new(&[], &[0x0005], &[0, 0, 1, 0, 0], 0);
    w.handle(0, TAG | 0x6000);
    w.mem.p16(0x6000 + 6, 1);
    w.mem.p64(w.mem.global(TAG_TABLE_VA), 0x7000);
    w.mem.poke(0x7000 + 16 + 12, &[0]); // min(0, 5) == 0 -> dead
    w.mem.poke(0x7000 + 16 + 14, &[5]);
    let plan = w.plan().unwrap();
    assert_eq!(
        plan.ops,
        vec![MaterialOp::Texture {
            slot: 5,
            texture: TextureRecord {
                handle: TAG | 0x6000,
                record: 0
            }
        }]
    );
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    tables
        .bind(Route::GraphicsOnly, SlotClass::C0, 5, Bound::record(0x1111))
        .unwrap();
    let mut state = MaterialState::default();
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).unwrap();
    assert!(matches!(texture(&tables, 5), Some(Bound::Null)));

    // Live entry without an object.
    w.mem.poke(0x7000 + 16 + 12, &[1]);
    w.mem.poke(0x7000 + 16 + 14, &[1]);
    assert_eq!(
        w.plan().unwrap_err().reason,
        Refusal::TaggedTextureNullEntry
    );
    // No table.
    w.mem.p64(w.mem.global(TAG_TABLE_VA), 0);
    assert_eq!(w.plan().unwrap_err().reason, Refusal::TaggedTextureNoTable);
    // Null index object.
    w.handle(0, TAG);
    assert_eq!(
        w.plan().unwrap_err().reason,
        Refusal::TaggedTextureNullHandle
    );
}

#[test]
fn plan_refusal_reads_everything_first_and_writes_nothing() {
    // A valid texture and constant 0 precede constant index 3 (outside k3 = 1): refused whole.
    let mut w = World::new(&[(0x0049, 16)], &[0x0005], &[0, 0, 1, 0, 2, 0, 3], 0);
    let c0 = w.data(0, &[3; 16]);
    w.source(0, c0);
    w.handle(0, 0x5000);
    let mut tables = BindTables::new(false);
    let (mut fr, allocated) = ring(1 << 16, usize::MAX);
    let mut state = seeded_state();
    let err = serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut fr,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap_err();
    assert_eq!(err.reason, Refusal::ConstantIndexOutOfRange);
    assert!(w.mem.writes.is_empty());
    assert!(transient(&tables, 0x49).is_none());
    assert!(
        matches!(texture(&tables, 5), Some(Bound::Null)),
        "texture bound by a refused plan"
    );
    assert_eq!(allocated.load(Ordering::SeqCst), 0);
    assert!(state.pass.is_none());
}

#[test]
fn bad_inputs_are_named_refusals() {
    // Null constant source.
    let w = World::new(&[(0x0049, 16)], &[], &[0, 0, 0, 1, 0], 0);
    assert_eq!(w.plan().unwrap_err().reason, Refusal::NullConstantSource);
    // Constant slot outside the class-3 table (slot 408 << 2).
    let mut w = World::new(&[(408 << 2, 16)], &[], &[0, 0, 0, 1, 0], 0);
    let c0 = w.data(0, &[1; 16]);
    w.source(0, c0);
    assert_eq!(
        w.plan().unwrap_err().reason,
        Refusal::ConstantSlotOutOfRange
    );
    // Texture slot outside the class-0 table.
    let w = World::new(&[], &[1840 << 2], &[0, 0, 1, 0, 0], 0);
    assert_eq!(w.plan().unwrap_err().reason, Refusal::TextureSlotOutOfRange);
    // Bind list truncated.
    let w = World::new(&[], &[], &[0, 0], 0);
    assert_eq!(w.plan().unwrap_err().reason, Refusal::BindListOutOfRange);
    // Selector and pass index come from the catalogue.
    let w = World::new(&[], &[], &[0, 0, 0, 0], 0);
    assert_eq!(
        plan_material(&w.mem, &w.fake, IMAGE, SET, 1, 0)
            .unwrap_err()
            .reason,
        Refusal::SelectorOutOfRange
    );
    assert_eq!(
        plan_material(&w.mem, &w.fake, IMAGE, SET, 0, 1)
            .unwrap_err()
            .reason,
        Refusal::PassOutsideTechnique
    );
}

#[test]
fn ring_failure_rolls_back_touched_slots_and_never_rewinds() {
    // Path B: two 16-byte constants + a texture + stamps. Ring pages hold exactly one slice and
    // the second page allocation fails.
    let mut w = World::new(
        &[(0x0049, 16), (0x004D, 16)],
        &[0x0005],
        &[0xFF, 0, 1, 0, 2, 0, 1],
        0,
    );
    let a = w.data(0, &[1; 16]);
    let b = w.data(1, &[2; 16]);
    w.prebuilt(0, a);
    w.mem.p64(PREBUILT + 16, b as u64);
    w.handle(0, 0x5000);
    w.fake.row[6] = 7;
    w.fake.row[10] = 1;

    let mut tables = BindTables::new(false);
    let (mut fr, allocated) = ring(16, 1);
    let mut state = seeded_state();
    let err = serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut fr,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap_err();
    assert_eq!(err.reason, Refusal::ApplyFailed);
    assert_eq!(
        allocated.load(Ordering::SeqCst),
        2,
        "second page was attempted"
    );
    // The checkpoint restores every touched slot; the ring itself is not rewound.
    assert!(transient(&tables, 0x49).is_none());
    assert!(transient(&tables, 0x4D).is_none());
    // Nothing after the failing step was applied.
    assert!(matches!(texture(&tables, 5), Some(Bound::Null)));
    assert_eq!(tables.gfx.dirty, 0, "dirty bits restored");
    assert!(
        w.mem.writes.is_empty(),
        "stamps must not be stored for a failed material"
    );
    assert!(state.pass.is_none());
    assert_eq!(
        state.fixed,
        seeded_state().fixed,
        "failed apply keeps the committed fixed state"
    );
    assert_eq!(state.applied, 0);

    // A later material on a working ring revalidates the state completely.
    let (mut fr2, _) = ring(1 << 16, usize::MAX);
    serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut fr2,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap();
    assert_eq!(
        state.pass,
        Some(AppliedPass {
            pass: PASS,
            effect_ordinal: 3,
            pass_ordinal: 0
        })
    );
    assert_eq!(state.fixed.raster, Some(7));
    assert_eq!(transient(&tables, 0x4D).unwrap(), vec![2; 16]);
    assert!(matches!(texture(&tables, 5), Some(Bound::Record(p)) if p.get() == 0x5000));
    assert_eq!(w.mem.writes.len(), 2, "one stamp per listed constant");
    let (served, _) = counts();
    assert!(served >= 1);
}

#[test]
fn constants_publish_only_to_the_graphics_domain() {
    let mut w = World::new(&[(0x0049, 16)], &[0x0005], &[0, 0, 1, 0, 1, 0], 0);
    let c0 = w.data(0, &[5; 16]);
    w.source(0, c0);
    w.handle(0, 0x5000);
    let plan = w.plan().unwrap();
    let mut tables = BindTables::new(true);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let mut state = MaterialState::default();
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).unwrap();
    let compute = tables.compute.as_ref().unwrap();
    assert!(matches!(
        compute.get(SlotClass::C3, 0x49 >> 2),
        Some(Bound::Null)
    ));
    assert!(matches!(
        compute.get(SlotClass::C0, 5 >> 2),
        Some(Bound::Null)
    ));
    assert!(transient(&tables, 0x49).is_some());
}

// ------------------------------------------------------------------------------ rollback

/// Everything observable of one slot: value, pending, sampler, record cell.
fn fingerprint(tables: &BindTables, class: SlotClass, id: u16) -> String {
    let table = if class == SlotClass::C0 {
        Table::B
    } else {
        Table::F
    };
    let entry = tables.gfx.entry(SlotKey {
        stage: 0,
        table,
        slot: id >> 2,
        dword: 0,
    });
    format!(
        "{entry:?} record {:?}",
        (class == SlotClass::C3).then(|| tables.gfx.record(usize::from(id >> 2)))
    )
}

/// Tables with class-3 slot 0x49 (transient) and 0x4D (pending CPU) and class-0 slot 5 (record
/// with sampler 3) in a known non-null state, dirty bits drained.
fn seeded_tables() -> BindTables {
    let mut tables = BindTables::new(false);
    let (mut seed, _) = ring(1 << 16, usize::MAX);
    let token = publish_transient(&mut tables, ROUTE, &mut seed, 0x49, &[9; 16]).unwrap();
    retain_slot_token(&mut tables, ROUTE, usize::from(0x49u16 >> 2), token).unwrap();
    tables
        .gfx
        .bind_pending_cpu(SlotClass::C3, 0x4D, 0x9000, 7)
        .unwrap();
    tables
        .gfx
        .bind_with_sampler(SlotClass::C0, 5, Bound::record(0x1111), 3)
        .unwrap();
    tables.gfx.take_dirty();
    tables
}

/// Path B world: constants 0x49 and 0x4D, texture slot 5, stamps for both constants.
fn stamping_world() -> World {
    let mut w = World::new(
        &[(0x0049, 16), (0x004D, 16)],
        &[0x0005],
        &[0xFF, 0, 1, 0, 2, 0, 1],
        0,
    );
    let a = w.data(0, &[1; 16]);
    let b = w.data(1, &[2; 16]);
    w.prebuilt(0, a);
    w.mem.p64(PREBUILT + 16, b as u64);
    w.mem.p64(PREBUILT + 8, 0x1111);
    w.mem.p64(PREBUILT + 24, 0x2222);
    w.handle(0, 0x5000);
    w.fake.row[6] = 7;
    w.fake.row[10] = 1;
    w
}

#[test]
fn failed_material_then_different_success_leaves_omitted_slots_exactly_as_before() {
    let mut w = stamping_world();
    let mut tables = seeded_tables();
    let before = (
        fingerprint(&tables, SlotClass::C3, 0x49),
        fingerprint(&tables, SlotClass::C3, 0x4D),
        fingerprint(&tables, SlotClass::C0, 5),
    );
    assert!(
        before.1.contains("PendingCpu") && before.1.contains("pending: 7"),
        "{}",
        before.1
    );
    assert!(before.2.contains("sampler: 3"), "{}", before.2);
    let mut state = seeded_state();

    // First constant publishes (page 1), the second needs page 2 and fails.
    let (mut failing, allocated) = ring(16, 1);
    let err = serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut failing,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap_err();
    assert_eq!(err.reason, Refusal::ApplyFailed);
    assert_eq!(allocated.load(Ordering::SeqCst), 2);
    assert_eq!(fingerprint(&tables, SlotClass::C3, 0x49), before.0);
    assert_eq!(fingerprint(&tables, SlotClass::C3, 0x4D), before.1);
    assert_eq!(fingerprint(&tables, SlotClass::C0, 5), before.2);
    assert_eq!(tables.gfx.dirty, 0, "dirty bits restored");
    assert!(w.mem.writes.is_empty());
    assert!(state.pass.is_none());

    // A different material: only constant 0x49, no texture. It must not see any partial state of
    // the failed one in the slots it omits.
    let mut next = World::new(&[(0x0049, 16)], &[], &[0, 0, 0, 1, 0], 0);
    let src = next.data(0, &[5; 16]);
    next.source(0, src);
    let (mut good, _) = ring(1 << 16, usize::MAX);
    serve_material(
        &mut next.mem,
        &next.fake,
        &mut tables,
        &mut good,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap();
    assert_eq!(transient(&tables, 0x49).unwrap(), vec![5; 16]);
    assert_eq!(
        fingerprint(&tables, SlotClass::C3, 0x4D),
        before.1,
        "omitted constant slot"
    );
    assert_eq!(
        fingerprint(&tables, SlotClass::C0, 5),
        before.2,
        "omitted texture slot"
    );
    assert_eq!(
        tables.gfx.dirty,
        SlotClass::C3.dirty_bit(0x49),
        "only the published slot is dirty"
    );
    assert!(state.pass.is_some());
}

#[test]
fn stamp_failure_restores_the_attempted_stamp_prefix_and_the_tables() {
    for (fail_at, restored) in [
        (PREBUILT + 8, vec![PREBUILT + 8]),
        (PREBUILT + 24, vec![PREBUILT + 8, PREBUILT + 24]),
    ] {
        let mut w = stamping_world();
        let mut tables = seeded_tables();
        let before = (
            fingerprint(&tables, SlotClass::C3, 0x49),
            fingerprint(&tables, SlotClass::C3, 0x4D),
            fingerprint(&tables, SlotClass::C0, 5),
        );
        let mut state = seeded_state();
        w.mem.fail = Some((fail_at, false));
        let (mut fr, _) = ring(1 << 16, usize::MAX);
        let err = serve_material(
            &mut w.mem,
            &w.fake,
            &mut tables,
            &mut fr,
            &mut state,
            IMAGE,
            SET,
            0,
            0,
        )
        .unwrap_err();
        assert_eq!(err.reason, Refusal::ApplyFailed);
        assert!(!err.detail.contains("rollback failed"), "{}", err.detail);
        // Attempted stamps (a failing one may be partial) are back at their plan-time values.
        assert_eq!(w.mem.peek64(PREBUILT + 8), 0x1111, "fail at {fail_at:#x}");
        assert_eq!(w.mem.peek64(PREBUILT + 24), 0x2222, "fail at {fail_at:#x}");
        let restore_writes: Vec<usize> = w.mem.writes.iter().map(|w| w.0).collect();
        for address in &restored {
            assert!(
                restore_writes.iter().filter(|a| *a == address).count() >= 2,
                "stamp {address:#x} attempted then restored"
            );
        }
        if fail_at == PREBUILT + 8 {
            assert_eq!(
                restore_writes
                    .iter()
                    .filter(|a| **a == PREBUILT + 24)
                    .count(),
                0,
                "later stamp never attempted"
            );
        }
        assert_eq!(fingerprint(&tables, SlotClass::C3, 0x49), before.0);
        assert_eq!(fingerprint(&tables, SlotClass::C3, 0x4D), before.1);
        assert_eq!(fingerprint(&tables, SlotClass::C0, 5), before.2);
        assert_eq!(tables.gfx.dirty, 0);
        assert!(state.pass.is_none());
        assert_eq!(state.fixed, seeded_state().fixed);
        assert_eq!(state.applied, 0);
    }
}

#[test]
fn rollback_is_best_effort_and_reports_a_failed_restore() {
    let mut w = stamping_world();
    let mut tables = seeded_tables();
    let before = fingerprint(&tables, SlotClass::C0, 5);
    let mut state = seeded_state();
    // The second stamp fails and so does its restore; the first stamp is still restored.
    w.mem.fail = Some((PREBUILT + 24, true));
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let err = serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut fr,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap_err();
    assert_eq!(err.reason, Refusal::ApplyFailed);
    assert!(
        err.detail.contains("rollback failed") && err.detail.contains("stamp at"),
        "{}",
        err.detail
    );
    assert_eq!(
        w.mem.peek64(PREBUILT + 8),
        0x1111,
        "other restores still attempted"
    );
    assert_eq!(fingerprint(&tables, SlotClass::C0, 5), before);
    assert!(state.pass.is_none());
}

#[test]
fn table_checkpoint_restores_only_requested_slots() {
    let mut tables = seeded_tables();
    let cp = tables
        .checkpoint(
            ROUTE,
            &[
                (SlotClass::C3, 0x4D),
                (SlotClass::C3, 0x4D),
                (SlotClass::C0, 5),
            ],
        )
        .unwrap();
    let untouched = fingerprint(&tables, SlotClass::C3, 0x49);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    publish_transient(&mut tables, ROUTE, &mut fr, 0x4D, &[1; 16]).unwrap();
    tables.bind(ROUTE, SlotClass::C0, 5, Bound::Null).unwrap();
    publish_transient(&mut tables, ROUTE, &mut fr, 0x49, &[2; 16]).unwrap();
    tables.restore(&cp).unwrap();
    assert!(fingerprint(&tables, SlotClass::C3, 0x4D).contains("pending: 7"));
    assert!(fingerprint(&tables, SlotClass::C0, 5).contains("sampler: 3"));
    assert_ne!(
        fingerprint(&tables, SlotClass::C3, 0x49),
        untouched,
        "slots outside the checkpoint are not restored"
    );
    assert!(
        tables
            .checkpoint(ROUTE, &[(SlotClass::C3, 408 << 2)])
            .is_err()
    );
    assert!(
        BindTables::new(false)
            .checkpoint(Route::ComputeOnly, &[])
            .is_err()
    );
}

#[test]
fn plan_refusal_keeps_the_committed_fixed_state_and_drops_only_the_pass() {
    let mut w = World::new(&[(0x0049, 16)], &[], &[0x12, 1, 0, 1, 0], 1);
    let c0 = w.data(0, &[1; 16]);
    w.prebuilt(0, c0);
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let mut state = MaterialState::default();
    state.fixed = FixedState {
        raster: Some(1),
        depth: Some(2),
        color: Some(3),
        stencil: Some(4),
    };
    state.previous_fixed = FixedState {
        raster: Some(5),
        depth: Some(6),
        color: Some(7),
        stencil: Some(8),
    };
    state.pass = Some(AppliedPass {
        pass: 1,
        effect_ordinal: 1,
        pass_ordinal: 1,
    });
    state.pass_changed = true;
    let (fixed, previous) = (state.fixed, state.previous_fixed);
    let err = serve_material(
        &mut w.mem,
        &w.fake,
        &mut tables,
        &mut fr,
        &mut state,
        IMAGE,
        SET,
        0,
        0,
    )
    .unwrap_err();
    assert_eq!(err.reason, Refusal::PrebuiltScalarStorageRelative);
    assert!(state.pass.is_none() && !state.pass_changed);
    assert_eq!((state.fixed, state.previous_fixed), (fixed, previous));
}

#[test]
fn previous_fixed_changes_only_the_fields_the_pass_selects() {
    let mut w = World::new(&[], &[], &[0, 0, 0, 0], 0);
    w.fake.row[6] = 0x21;
    w.fake.row[8] = 0x33;
    w.fake.row[10] = 1 | 4; // raster + color
    let plan = w.plan().unwrap();
    let mut tables = BindTables::new(false);
    let (mut fr, _) = ring(1 << 16, usize::MAX);
    let mut state = MaterialState::default();
    state.fixed = FixedState {
        raster: Some(1),
        depth: Some(2),
        color: Some(3),
        stencil: Some(4),
    };
    state.previous_fixed = FixedState {
        raster: Some(50),
        depth: Some(60),
        color: Some(70),
        stencil: Some(80),
    };
    apply_material(&plan, &mut w.mem, &mut tables, &mut fr, &mut state).unwrap();
    assert_eq!(
        state.fixed,
        FixedState {
            raster: Some(0x21),
            depth: Some(2),
            color: Some(0x33),
            stencil: Some(4)
        }
    );
    assert_eq!(
        state.previous_fixed,
        FixedState {
            raster: Some(1),
            depth: Some(60),
            color: Some(3),
            stencil: Some(80)
        }
    );
}

/// `Fake` (every other test) bypasses `OwnedEffects`, hence `native_pass_link`. The production
/// catalogue gates success on `require_pass_link`; both non-success outcomes are named refusals.
#[test]
fn production_catalogue_requires_a_native_pass_link() {
    assert!(require_pass_link(Ok(Some(())), "fx", 0, 0x10).is_ok());
    let none = require_pass_link(Ok(None::<()>), "fx", 2, 0x10).unwrap_err();
    assert_eq!(none.reason, Refusal::NoPassLink);
    assert!(
        none.detail.contains("no native pass link"),
        "{}",
        none.detail
    );
    let failed = require_pass_link(
        Err::<Option<()>, _>(anyhow::anyhow!(
            "effect ordinal 3 left the mounted readiness"
        )),
        "fx",
        2,
        0x10,
    )
    .unwrap_err();
    assert_eq!(failed.reason, Refusal::NoPassLink);
    assert!(failed.detail.contains("link failed"), "{}", failed.detail);
    assert_eq!(Refusal::NoPassLink.name(), "no-native-pass-link");
}
