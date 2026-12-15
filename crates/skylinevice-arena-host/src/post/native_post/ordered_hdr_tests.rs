//! AI2 unit tests: step order and gates of the native 018E4F80 body (`ordered_hdr`).

use super::*;
use std::collections::BTreeMap;

const BANK_BYTES: usize = 0x1_1000;

struct FakeTitle {
    cells: BTreeMap<u32, u8>,
    heap: BTreeMap<u64, u8>,
    bank: Vec<u8>,
    mark: (bool, u8),
    ranges: Vec<u32>,
    stores: Vec<(u32, u32)>,
}

impl FakeTitle {
    fn new(v16: bool, flags: u8) -> Self {
        Self { cells: BTreeMap::new(), heap: BTreeMap::new(), bank: vec![0; BANK_BYTES], mark: (v16, flags), ranges: Vec::new(), stores: Vec::new() }
    }
    fn set(&mut self, va: u32, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.cells.insert(va + i as u32, *b);
        }
    }
    fn set_bank(&mut self, at: usize, bytes: &[u8]) {
        self.bank[at..at + bytes.len()].copy_from_slice(bytes);
    }
    fn read(&self, va: u32, n: usize) -> u64 {
        (0..n).rev().fold(0u64, |v, i| v << 8 | u64::from(*self.cells.get(&(va + i as u32)).unwrap_or(&0)))
    }
}

impl Title for FakeTitle {
    fn byte(&self, va: u32) -> u8 {
        self.read(va, 1) as u8
    }
    fn dword(&self, va: u32) -> u32 {
        self.read(va, 4) as u32
    }
    fn qword(&self, va: u32) -> u64 {
        self.read(va, 8)
    }
    fn absolute_qword(&self, address: u64) -> u64 {
        (0..8).rev().fold(0u64, |v, i| v << 8 | u64::from(*self.heap.get(&(address + i)).unwrap_or(&0)))
    }
    fn absolute_byte(&self, address: u64) -> u8 {
        *self.heap.get(&address).unwrap_or(&0)
    }
    fn bank(&self, offset: usize, out: &mut [u8]) {
        out.copy_from_slice(&self.bank[offset..offset + out.len()]);
    }
    fn put_dword(&mut self, va: u32, value: u32) {
        self.stores.push((va, value));
        self.set(va, &value.to_le_bytes());
    }
    fn mark(&mut self) -> Result<(bool, u8)> {
        Ok(self.mark)
    }
    fn switch_range(&mut self, range: u32) -> Result<()> {
        self.ranges.push(range);
        Ok(())
    }
}

#[derive(Default)]
struct FakeGpu {
    absent: bool,
    refuse: Option<&'static str>,
    calls: Vec<String>,
}

impl FakeGpu {
    fn act(&mut self, name: &'static str, line: String) -> Result<()> {
        if self.refuse == Some(name) {
            bail!("fake refusal of {name}");
        }
        self.calls.push(line);
        Ok(())
    }
}

impl Gpu for FakeGpu {
    fn destination_present(&self) -> bool {
        !self.absent
    }
    fn blur_pyramid(&mut self, site: u32, source: Slot) -> Result<()> {
        self.act("blur", format!("blur {site:08X} {source:?}"))
    }
    fn mosaic(&mut self, site: u32, record: &[u8; 16], source: Slot, destination: Slot) -> Result<()> {
        self.act("mosaic", format!("mosaic {site:08X} {source:?}->{destination:?} {:02x}", record[0]))
    }
    fn postfx_pass(&mut self, call: PassCall) -> Result<[u8; 96]> {
        self.act("postfx", format!("postfx {} {:08X} {:?}->{:?}", call.relative, call.site, call.source, call.destination))?;
        Ok(call.constants)
    }
    fn turbulent(&mut self, site: u32, _record: &[u8; TURBULENT_RECORD], source: Slot, destination: Slot) -> Result<()> {
        self.act("turbulent", format!("turbulent {site:08X} {source:?}->{destination:?}"))
    }
    fn freeze_frame(&mut self, site: u32, _record: &[u8; FREEZE_FRAME_RECORD], destination: Slot) -> Result<()> {
        self.act("freeze", format!("freeze {site:08X} {destination:?}"))
    }
}

fn steps(r: &Report) -> Vec<String> {
    r.names()
}

fn turbulent_drawing(t: &mut FakeTitle) {
    let mut rec = [0u8; TURBULENT_RECORD];
    rec[0] = 1;
    for at in [8, 0xC, 0x68] {
        rec[at..at + 4].copy_from_slice(&1.0f32.to_le_bytes());
    }
    t.set_bank(bank::TURBULENT, &rec);
}

fn footage_a_armed(t: &mut FakeTitle, mode: u32) {
    t.set_bank(bank::FOOTAGE_A + bank::LAYER_COUNT, &1u32.to_le_bytes());
    t.set_bank(bank::MODE + 2 * bank::SLOT_STRIDE, &mode.to_le_bytes());
    t.set_bank(bank::STRENGTH + 2 * bank::SLOT_STRIDE, &0.5f32.to_le_bytes());
}

#[test]
fn short_path_runs_only_the_cpu_steps() {
    let mut t = FakeTitle::new(false, 0);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(steps(&r), ["Range(184)=cpu", "Mark=cpu", "Capture=cpu", "Readback=cpu"]);
    assert_eq!(t.ranges, [0xB8], "the short path never selects 185");
    assert!(g.calls.is_empty());
    // Without a primary lease stock takes LABEL_30 straight to 0647FD90.
    let mut t = FakeTitle::new(false, 0);
    let r = run(&mut t, &mut FakeGpu { absent: true, ..Default::default() }).unwrap();
    assert_eq!(steps(&r), ["Range(184)=cpu", "Mark=cpu", "Readback=cpu"]);
}

#[test]
fn empty_chain_needs_no_copy() {
    let mut t = FakeTitle::new(true, 0);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(
        steps(&r),
        ["Range(184)=cpu", "Mark=cpu", "Range(185)=cpu", "Capture=cpu", "Readback=cpu", "TailCopy=none", "Rebind=omitted"]
    );
    assert_eq!(t.ranges, [0xB8, 0xB9]);
    assert!(g.calls.is_empty());
    assert_eq!(r.final_slot, Some(Slot::Primary));
    assert!(r.chain_refusal.is_none());
}

#[test]
fn mosaic_writes_the_working_image_and_the_tail_copies_it_back() {
    let mut t = FakeTitle::new(true, 0x10);
    t.set_bank(bank::MOSAIC, &[0xAB]);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["mosaic 018E5815 Primary->Working ab", "postfx 25 018E5E60 Working->Primary"]);
    assert!(steps(&r).contains(&"TailCopy=recorded".to_string()));
    assert_eq!(r.final_slot, Some(Slot::Primary));
}

#[test]
fn turbulent_after_mosaic_returns_to_the_primary_without_a_copy() {
    let mut t = FakeTitle::new(true, 0x14);
    turbulent_drawing(&mut t);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["mosaic 018E5815 Primary->Working 00", "turbulent 018E5BA2 Working->Primary"]);
    assert!(steps(&r).contains(&"TailCopy=none".to_string()));
    // Turbulent gate closed: no draw and no rotation, the tail copy still runs.
    let mut t = FakeTitle::new(true, 0x14);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["mosaic 018E5815 Primary->Working 00", "postfx 25 018E5E60 Working->Primary"]);
    assert!(steps(&r).contains(&"Turbulent=none".to_string()));
}

#[test]
fn footage_composite_refusal_stops_the_primary_chain_but_not_the_cpu_steps() {
    let mut t = FakeTitle::new(true, 0x11);
    footage_a_armed(&mut t, 2);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert!(g.calls.is_empty(), "no pass after the refused composite: {:?}", g.calls);
    assert_eq!(
        steps(&r),
        [
            "Range(184)=cpu",
            "Mark=cpu",
            "FootageComposite { site: 26105142 }=omitted",
            "BlurPyramid=omitted",
            "Mosaic { secondary: false }=omitted",
            "Range(185)=cpu",
            "Capture=cpu",
            "Readback=cpu",
            "TailCopy=none",
            "Rebind=omitted"
        ]
    );
    assert!(r.chain_refusal.as_deref().unwrap().contains("06493D50"));
    assert!(r.chain_refusal.as_deref().unwrap().contains("postfx_footage"));
}

#[test]
fn footage_gate_needs_a_mode_two_slot_and_layers() {
    // Mode 1: no composite, the pyramid reads the primary.
    let mut t = FakeTitle::new(true, 0x01);
    footage_a_armed(&mut t, 1);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["blur 018E57D8 Primary"]);
    assert!(steps(&r).contains(&"FootageComposite { site: 26105142 }=none".to_string()));
    // Mode 2 but no layers: same.
    let mut t = FakeTitle::new(true, 0x01);
    footage_a_armed(&mut t, 2);
    t.set_bank(bank::FOOTAGE_A + bank::LAYER_COUNT, &0u32.to_le_bytes());
    assert!(!footage_a_active(&t));
    // Strength NaN fails `ja`.
    let mut t = FakeTitle::new(true, 0x01);
    footage_a_armed(&mut t, 2);
    t.set_bank(bank::STRENGTH + 2 * bank::SLOT_STRIDE, &f32::NAN.to_le_bytes());
    assert!(!footage_a_active(&t));
}

#[test]
fn pass_29_and_bit_3_are_named_refusals() {
    let mut t = FakeTitle::new(true, 0x02);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert!(r.chain_refusal.as_deref().unwrap().contains("062BB670"));
    assert!(g.calls.is_empty());
    let mut t = FakeTitle::new(true, 0x08);
    t.set_bank(bank::FOOTAGE_B + bank::LAYER_COUNT, &3u32.to_le_bytes());
    let r = run(&mut t, &mut FakeGpu::default()).unwrap();
    let why = r.chain_refusal.unwrap();
    assert!(why.contains("0120ACB0") && why.contains("06493D50"), "{why}");
}

#[test]
fn freeze_frame_draws_in_place_on_the_current_image() {
    let owner = 0x7000_0000u64;
    let mut t = FakeTitle::new(true, 0x30);
    t.set(cell::FREEZE_FRAME_OWNER, &owner.to_le_bytes());
    for (i, b) in 1u64.to_le_bytes().iter().enumerate() {
        t.heap.insert(owner + 0x118 + i as u64, *b);
    }
    t.heap.insert(owner + 4, 1);
    let mut rec = [0u8; FREEZE_FRAME_RECORD];
    rec[0] = 1;
    rec[0x34..0x38].copy_from_slice(&1.0f32.to_le_bytes());
    t.set_bank(bank::FREEZE_FRAME, &rec);
    let mut g = FakeGpu::default();
    run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["mosaic 018E5815 Primary->Working 00", "freeze 018E5C6E Working", "postfx 25 018E5E60 Working->Primary"]);
    // Null owner: no draw.
    let mut t = FakeTitle::new(true, 0x20);
    t.set_bank(bank::FREEZE_FRAME, &rec);
    let r = run(&mut t, &mut FakeGpu::default()).unwrap();
    assert!(steps(&r).contains(&"FreezeFrame=none".to_string()));
}

#[test]
fn secondary_leg_is_named_and_independent_of_the_primary_chain() {
    let mut t = FakeTitle::new(true, 0x10);
    t.set(cell::SECONDARY_OUTPUT, &[1]);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["mosaic 018E5815 Primary->Working 00", "postfx 25 018E5E60 Working->Primary"]);
    let s = steps(&r);
    assert!(s.contains(&"Mosaic { secondary: true }=omitted".to_string()));
    assert!(s.contains(&"SecondaryCopy=omitted".to_string()));
    assert!(r.chain_refusal.is_none());
}

#[test]
fn hdr_transient_arm_and_missing_lease_refuse_every_pass() {
    let mut t = FakeTitle::new(true, 0x10);
    t.set(cell::HDR_OUTPUT, &[1]);
    t.set(cell::TRANSIENT_MODE, &[1]);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert!(r.hdr_arm && g.calls.is_empty());
    assert!(r.chain_refusal.unwrap().contains("0BF1A5B0"));
    // HDR alone (transient mode 0) stays on the selected output.
    let mut t = FakeTitle::new(true, 0x10);
    t.set(cell::HDR_OUTPUT, &[1]);
    let mut g = FakeGpu::default();
    let r = run(&mut t, &mut g).unwrap();
    assert!(!r.hdr_arm && g.calls.len() == 2);
    let mut t = FakeTitle::new(true, 0x10);
    let mut g = FakeGpu { absent: true, ..Default::default() };
    let r = run(&mut t, &mut g).unwrap();
    assert!(g.calls.is_empty() && r.chain_refusal.unwrap().contains("018E507C"));
}

#[test]
fn a_gpu_refusal_after_a_recorded_pass_skips_the_tail_copy() {
    let mut t = FakeTitle::new(true, 0x14);
    turbulent_drawing(&mut t);
    let mut g = FakeGpu { refuse: Some("turbulent"), ..Default::default() };
    let r = run(&mut t, &mut g).unwrap();
    assert_eq!(g.calls, ["mosaic 018E5815 Primary->Working 00"]);
    assert!(steps(&r).contains(&"TailCopy=omitted".to_string()));
    assert_eq!(r.final_slot, Some(Slot::Working));
}

#[test]
fn capture_state_machine_follows_stock() {
    assert_eq!(capture_step(7, 1, 1, 9, 0), Capture::Phase(0));
    assert_eq!(capture_step(0, 0, 1, 9, 0), Capture::Request);
    assert_eq!(capture_step(0, 0, 0, 9, 0), Capture::Keep);
    assert_eq!(capture_step(0, 1, 0, 10, 9), Capture::Keep);
    assert_eq!(capture_step(0, 1, 0, 11, 9), Capture::Phase(2));
    assert_eq!(capture_step(0, 1, 0, 3, 9), Capture::Keep, "a wrapped epoch is a negative 64-bit difference");
    assert_eq!(capture_step(4, 2, 0, 0, 0), Capture::Phase(0));
    assert_eq!(capture_step(3, 2, 0, 0, 0), Capture::Keep);
    // State 7 stores phase 0 (xchg) and continues.
    let mut t = FakeTitle::new(false, 0);
    t.set(cell::CAPTURE_STATE, &7u32.to_le_bytes());
    t.set(cell::CAPTURE_PHASE, &1u32.to_le_bytes());
    run(&mut t, &mut FakeGpu::default()).unwrap();
    assert_eq!(t.stores, [(cell::CAPTURE_PHASE, 0)]);
    // A capture request is a hard refusal before any store.
    let mut t = FakeTitle::new(true, 0);
    t.set_bank(bank::CAPTURE_REQUEST, &[1]);
    let error = run(&mut t, &mut FakeGpu::default()).unwrap_err();
    assert!(format!("{error:#}").contains("BF0D668") && t.stores.is_empty());
}

#[test]
fn armed_readback_client_runs_its_cpu_states() {
    assert_eq!(readback_step(0, 0, 5, 0), Readback::Keep);
    assert_eq!(readback_step(9, 2, 5, 0), Readback::ResetPhase);
    assert_eq!(readback_step(3, 0, 5, 0), Readback::Context);
    assert_eq!(readback_step(3, 1, 5, 4), Readback::Keep);
    assert_eq!(readback_step(3, 1, 6, 4), Readback::Context);
    assert_eq!(readback_step(3, 2, 6, 4), Readback::Keep);
    // Armed, idle state: CPU only, the title continues.
    let mut t = FakeTitle::new(false, 0);
    t.set(cell::READBACK_CLIENT_A, &1u64.to_le_bytes());
    t.set(cell::READBACK_CLIENT_B, &1u64.to_le_bytes());
    run(&mut t, &mut FakeGpu::default()).unwrap();
    // State 8 resets the phase.
    t.set(cell::READBACK_STATE, &8u32.to_le_bytes());
    t.set(cell::READBACK_PHASE, &2u32.to_le_bytes());
    run(&mut t, &mut FakeGpu::default()).unwrap();
    assert!(t.stores.contains(&(cell::READBACK_PHASE, 0)));
    // State 3 phase 0 writes the context: named refusal.
    t.set(cell::READBACK_STATE, &3u32.to_le_bytes());
    t.set(cell::READBACK_PHASE, &0u32.to_le_bytes());
    assert!(format!("{:#}", run(&mut t, &mut FakeGpu::default()).unwrap_err()).contains("0647FD90"));
}

fn f32s(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
}

#[test]
fn pass_29_record_lanes_follow_the_018e5918_block() {
    let mut b = [0u8; 0x20];
    for (at, v) in [(0x00, 2.0f32), (0x04, 3.0), (0x08, 1.5), (0x10, 4.0), (0x14, 10.0)] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    b[0x0C] = 1; // B+1BCC
    b[0x1A] = 1;
    b[0x1B] = 1;
    b[0x1C] = 1;
    let fract = {
        let x = (10.0f32 * f32::from_bits(0x3CCC_CCCD)) * 1.5;
        x - x.trunc()
    };
    let x5 = fract.mul_add(f32::from_bits(0x3F7F_BE77), f32::from_bits(0x3A83_126F));
    let sdr = f32s(&pass29_record_lanes(&b, 0, 7));
    assert_eq!(sdr, [x5, 1.0, 3.0, 2.0, 4.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    b[0x0C] = 0;
    let hdr = f32s(&pass29_record_lanes(&b, 1, 7));
    assert_eq!(hdr, [x5, 1.0, -4.0, 2.0, 2.0, 0.0, 1.0, 0.0, 0.0, 7.0, 1.0, 1.0]);
    // B+1BDC bit 0 clear: 0.05 replaces 0.5 (when B+1BDB is clear) and the last lane is 0.
    b[0x1B] = 0;
    b[0x1C] = 0;
    let lanes = f32s(&pass29_record_lanes(&b, 1, 7));
    assert_eq!(lanes[4], f32::from_bits(0x3D4C_CCCD) * 4.0);
    assert_eq!((lanes[10], lanes[11]), (0.0, 0.0));
}

/// Reads `n` bytes at an ELF VA through the program headers.
fn elf_bytes(elf: &[u8], va: u64, n: usize) -> Option<Vec<u8>> {
    let phoff = u64::from_le_bytes(elf[0x20..0x28].try_into().ok()?) as usize;
    let count = u16::from_le_bytes(elf[0x38..0x3A].try_into().ok()?) as usize;
    (0..count).find_map(|i| {
        let h = &elf[phoff + 56 * i..phoff + 56 * (i + 1)];
        let kind = u32::from_le_bytes(h[0..4].try_into().unwrap());
        let off = u64::from_le_bytes(h[8..16].try_into().unwrap());
        let vaddr = u64::from_le_bytes(h[16..24].try_into().unwrap());
        let size = u64::from_le_bytes(h[32..40].try_into().unwrap());
        (kind == 1 && vaddr <= va && va + n as u64 <= vaddr + size)
            .then(|| elf[(off + va - vaddr) as usize..(off + va - vaddr) as usize + n].to_vec())
    })
}

#[test]
fn literals_and_sites_match_the_elf() {
    assert_eq!(lit::F_9C7B784.to_le_bytes(), [0, 0, 0, 0x3f]);
    let Ok(elf) = std::fs::read("D:/SkylineVice/_decomp/ps5-retail/eboot.elf") else {
        eprintln!("eboot.elf not present: ELF byte checks skipped");
        return;
    };
    let at = |va: u32, n: usize| elf_bytes(&elf, u64::from(va), n).expect("mapped VA");
    assert_eq!(at(BODY_ENTRY, 8), [0x48, 0x83, 0x3d, 0xb5, 0x4c, 0xb0, 0x08, 0x00]);
    assert_eq!(at(BODY_EXIT, 7), [0x48, 0x8b, 0x03, 0x48, 0x3b, 0x45, 0xd0]);
    assert_eq!(at(MARK, 16), MARK_PROLOGUE);
    for (va, want) in [
        (0x09C7_9E64u32, lit::F_9C79E64.to_bits()),
        (0x09C7_B784, lit::F_9C7B784.to_bits()),
        (0x09C7_C28C, lit::F_9C7C28C),
        (0x09C7_A2DC, lit::ONE.to_bits()),
        (0x09C7_AEA0, lit::F_9C7AEA0),
        (0x09C7_C2A8, lit::F_9C7C2A8),
        (0x09C7_E280, lit::F_9C7E280),
    ] {
        assert_eq!(u32::from_le_bytes(at(va, 4).try_into().unwrap()), want, "{va:08X}");
    }
    for (va, want) in [(0x09AB_6460u32, lit::V_9AB6460), (0x09AB_BD40, lit::V_9ABBD40), (0x09AB_EEE0, lit::DEPTH_LANES_9ABEEE0)] {
        assert_eq!(f32s(&at(va, 16)), want, "{va:08X}");
    }
    // Call sites (e8 rel32 -> callee).
    for (call, callee) in [
        (site::RANGE_B8, 0x011F_5120u32),
        (site::MARK, MARK),
        (site::FOOTAGE_A, 0x0649_3D50),
        (site::PYRAMID, 0x062B_3420),
        (site::MOSAIC, 0x062B_0FD0),
        (site::RANGE_B9, 0x011F_5120),
        (site::TONEMAP_OVERLAY, 0x062B_B670),
        (site::PASS_29, 0x012D_E6D0),
        (site::TURBULENT, 0x062B_A480),
        (site::PHASE_CONSTANTS_15, 0x0120_ACB0),
        (site::FOOTAGE_B, 0x0649_3D50),
        (site::FREEZE_FRAME, 0x062A_8B60),
        (site::READBACK, 0x0647_FD90),
        (site::TAIL_COPY, 0x012D_E6D0),
        (site::SECONDARY_COPY, 0x012D_E6D0),
        (site::REBIND, 0x011E_C030),
    ] {
        let b = at(call, 5);
        assert_eq!(b[0], 0xE8, "{call:08X}");
        let target = (i64::from(call) + 5 + i64::from(i32::from_le_bytes(b[1..5].try_into().unwrap()))) as u32;
        assert_eq!(target, callee, "{call:08X}");
    }
}
