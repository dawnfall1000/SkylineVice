//! Native owner of `ProcessRetailDecorationSceneLists` 02BB3BA0, phase 1: the CPU contract
//! (spec `docs/engine/native-renderer-spec/S7-decoration/spec.md` sections 1-4; line numbers
//! `:NNN` are `target/pseudoc/02/02BB3BA0.c`).
//!
//! Entry: the byte-checked cut at 02BB3BA0 tail-jumps here with `(image, manager)` for all three
//! callers (`RenderRetailRegularCallback` 0113C964, `RenderPhaseType36_PreBuildDrawListJob`
//! 02BB3B8F, `FinishRetailAlternateOutputRenderCallback` 05308CA5); their lock/gate and unlock
//! stay stock and none of them reads rax (S7 section 4). The job-36 body itself is also owned
//! natively ([`DecorationJob`]) when the native job dispatcher is armed.
//!
//! The walk performs every game-visible CPU decision and write of the stock body in stock order:
//! the four retire reasons (`entry+216 = 1`, `entry+208 = RendererFrameEpoch`), the constants
//! block words `entry+128/132/136/140`, the B-chain SRV heap indices `entry+48+16*L`, the
//! stage-R retire and the export record writes (`+4 = 1`, `+0 = RendererFrameEpoch`). The stock
//! game-core residency check `sub_691C50` is called as a title function. Every GPU stage (P
//! publish/camera, K pre-pass, G group draws incl. `DrawDrawableModelLod` and `sub_84E0AB0`,
//! group copies, B aux/blur, M mips, Z compression, X export copies, L frame-progress label) is
//! logged once and treated as recorded: the decoration images stay cleared (phase 2 records them).
//! The TLS saves/restores (`fs:-2620`, `-4808`, `-2632`, `-2372/-2371`) have no net effect and no
//! callee kept here reads them, so none is written.

use std::sync::atomic::{AtomicU32, Ordering};

const PE_BIAS: usize = 0x10000;
/// `RendererFrameEpoch` (u32; `02BB3F4D mov eax,[rip+..]` -> 0E7BB964).
const FRAME_EPOCH_VA: usize = 0x0E7B_B964;
/// `ConsoleDescriptorHeapBase_T32` (u64; `02BB5BAE sub rcx,[rip+..]` -> 0E7911F8).
const HEAP_BASE_VA: usize = 0x0E79_11F8;
/// `sub_691C50(item, &budget, slot) -> u8` texture residency/stream check (S7 1.4, DC-0b).
const RESIDENCY_VA: usize = 0x0069_1C50;
/// `RetailFrameProgressMarkerMagic == -76731549` enables the frame-progress marker (`:543`).
const MARKER_MAGIC: i32 = -76_731_549;

const LIST_FIRST: usize = 48;
const LIST_END: usize = 128;
const ENTRY_SIZE: usize = 272;
const SUB_RECORD_SIZE: usize = 304;
const EXPORT_RECORD_SIZE: usize = 48;

// Entry fields (S7 1.2).
const E_LAYER_INDEX: usize = 48;
const E_CURRENT_TARGET: usize = 128;
const E_MAIN_TARGET_WORD: usize = 132;
const E_GROUP_START: usize = 136;
const E_GROUP_END: usize = 140;
const E_SUB_COUNT: usize = 164;
const E_SUB_RECORDS: usize = 168;
const E_LAYER_MASK: usize = 188;
const E_SIZE: usize = 192;
const E_MAIN_TARGET: usize = 200;
const E_RETIRE_EPOCH: usize = 208;
const E_DONE: usize = 216;
const E_SLOT: usize = 217;
const E_TEXTURE_SET: usize = 224;
const E_STATE: usize = 232;
const E_ITEM_COUNT: usize = 244;
const E_ITEMS: usize = 248;
const E_MODEL_COUNT: usize = 260;
const E_MODELS: usize = 264;
// Manager fields (S7 1.1).
const M_B_CHAINS: usize = 272;
const M_MAX_LOG2: usize = 1672;
const M_EXPORT_COUNT: usize = 180;
const M_EXPORT_RECORDS: usize = 184;

/// Why an entry was retired (`entry+216 = 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retire {
    /// `entry+224 == 0` (`:628-631`).
    NoTextureSet,
    /// `entry+232 != 0 && [entry+232]+8 == 2` (`:628-631`).
    Cancelled,
    /// An item failed `sub_691C50` (`:699-708`).
    NotResident,
    /// `entry+192 > (u16)(1 << [RetailDecorationBlendManager]+1672)` (`:719-722`).
    TooLarge,
    /// Stage R after the entry's stages (`:2121-2123`).
    Processed,
}

/// GPU stages the stock body would record (logged once each, skipped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// L: frame-progress marker + `CbReleaseMem` label (`:543-573`).
    Marker,
    /// P: frame constants select, RA1 declares, constants publish, sub-record buffer, camera
    /// (`:725-1441`).
    Prologue,
    /// K: silhouette pre-pass per target idx with `need` (`:1442-1731`).
    PrePass,
    /// G copy: `B_L mip0 <- A_L mip0` before a non-first group (`:2173-2316`).
    GroupCopy,
    /// G(a): `DrawDrawableModelLod` (`:2323-2419`).
    ModelDraw,
    /// G(b): `decoration_blend` fullscreen triangle (`:2446-2652`).
    FullscreenDraw,
    /// G(c): owner drawable through `sub_84E0AB0` (`:2657-2994`).
    OwnerDraw,
    /// B: aux compute + blur (`:1769-1968`).
    AuxBlur,
    /// M: mip generation of A_L (`:1969-2058`).
    Mips,
    /// Z: BC compression into the decoration texture set (`:2060-2117`).
    Compression,
    /// X: export copies (`:3015-3141`).
    ExportCopy,
}

impl Stage {
    const ALL: [Stage; 11] = [
        Stage::Marker,
        Stage::Prologue,
        Stage::PrePass,
        Stage::GroupCopy,
        Stage::ModelDraw,
        Stage::FullscreenDraw,
        Stage::OwnerDraw,
        Stage::AuxBlur,
        Stage::Mips,
        Stage::Compression,
        Stage::ExportCopy,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Stage::Marker => "L (frame-progress marker / CbReleaseMem label)",
            Stage::Prologue => "P (frame constants, declares, constants publish, camera)",
            Stage::PrePass => "K (silhouette pre-pass)",
            Stage::GroupCopy => "G-copy (B_L mip0 <- A_L mip0)",
            Stage::ModelDraw => "G(a) (DrawDrawableModelLod)",
            Stage::FullscreenDraw => "G(b) (decoration_blend fullscreen draw)",
            Stage::OwnerDraw => "G(c) (owner drawable draw, sub_84E0AB0)",
            Stage::AuxBlur => "B (aux compute / blur)",
            Stage::Mips => "M (mip generation)",
            Stage::Compression => "Z (BC compression)",
            Stage::ExportCopy => "X (export copies)",
        }
    }

    fn bit(self) -> u32 {
        1 << Stage::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// One group of the stage-G walk (`:2130-2172`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub start: u32,
    pub end: u32,
    pub case: Stage,
}

/// What one invocation did (for the log and the tests).
#[derive(Default, Debug)]
pub struct Report {
    pub retired: Vec<(usize, Retire)>,
    pub groups: Vec<(usize, Group)>,
    /// First entry (or export record) that reached each stage.
    pub stages: Vec<(Stage, usize)>,
    pub exports_retired: u32,
    /// Sub-record target indices outside 0..5 (stock would index past its 6-byte flag arrays).
    pub bad_target_index: Option<(usize, i32)>,
}

impl Report {
    fn stage(&mut self, stage: Stage, at: usize) {
        if !self.stages.iter().any(|(s, _)| *s == stage) {
            self.stages.push((stage, at));
        }
    }
}

/// Title cells and the kept stock callee.
pub struct Title<'a> {
    pub epoch: *const u32,
    pub heap_base: *const u64,
    /// `RetailDecorationBlendManager` cell (the size cap reads it, not the argument, `:719`).
    pub manager_cell: *const usize,
    pub marker_magic: *const i32,
    /// `sub_691C50(item, &budget[16], slot)`.
    pub residency: &'a mut dyn FnMut(usize, &[u8; 16], u8) -> bool,
}

unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

/// Per-entry flag arrays (`v663` need, `v661` sample, `v659` nomerge; 6 bytes each, `:731-775`).
#[derive(Default)]
struct Flags {
    need: [bool; 6],
    sample: [bool; 6],
    nomerge: [bool; 6],
}

fn slot(index: i32) -> Option<usize> {
    usize::try_from(index).ok().filter(|i| *i < 6)
}

/// The stock walk. Returns what it did; performs the CPU writes in place.
///
/// # Safety
/// `manager` is the live `RetailDecorationBlendManager` object (0x6A0 bytes) with its scene
/// lists, entries, sub-records, model arrays, B chains and export records as the stock body reads
/// them; the `Title` cells are readable.
pub unsafe fn run(manager: usize, title: &mut Title<'_>) -> Report {
    let mut report = Report::default();
    let epoch = |t: &Title<'_>| unsafe { t.epoch.read_unaligned() };
    // `[ConsoleDescriptorHeapBase_T32]`: stock reads it at each B-index write; nothing here
    // changes it.
    let heap_base = unsafe { title.heap_base.read_unaligned() };
    if unsafe { title.marker_magic.read_unaligned() } == MARKER_MAGIC {
        report.stage(Stage::Marker, manager);
    }
    let mut list = LIST_FIRST;
    while list != LIST_END {
        let count: u32 = unsafe { rd(manager + list + 4) };
        if count != 0 {
            let first: usize = unsafe { rd(manager + list + 8) };
            let end = first + ENTRY_SIZE * count as usize;
            let mut entry = first;
            while entry != end {
                if let Some(reason) = unsafe { entry_gate(entry, title) } {
                    unsafe {
                        wr::<u8>(entry + E_DONE, 1);
                        wr::<u32>(entry + E_RETIRE_EPOCH, epoch(title));
                    }
                    report.retired.push((entry, reason));
                } else if unsafe { rd::<u8>(entry + E_DONE) } == 0 {
                    unsafe { process_entry(manager, entry, heap_base, &mut report) };
                    // Stage R (`:2121-2123`).
                    unsafe {
                        wr::<u8>(entry + E_DONE, 1);
                        wr::<u32>(entry + E_RETIRE_EPOCH, epoch(title));
                    }
                    report.retired.push((entry, Retire::Processed));
                }
                entry += ENTRY_SIZE;
            }
        }
        list += 16;
    }
    // Epilogue (`:3000-3014`): FlushRenderPhaseFrameConstants / SwitchRetailLegacyCommandRange /
    // marker pop are GPU-side; the TLS -2620 restore has no net effect.
    // Stage X export records (`:3015-3152`).
    let records: u32 = unsafe { rd(manager + M_EXPORT_COUNT) };
    if records != 0 {
        let first: usize = unsafe { rd(manager + M_EXPORT_RECORDS) };
        for k in 0..records as usize {
            let record = first + EXPORT_RECORD_SIZE * k;
            if unsafe { rd::<u8>(record + 4) } != 0 {
                continue;
            }
            let control: usize = unsafe { rd(record + 40) };
            if control != 0 && unsafe { rd::<i32>(control + 8) } >= 3 {
                // The per-layer `P/Q vtbl+48(L)` lookups only select copies.
                report.stage(Stage::ExportCopy, record);
            }
            unsafe {
                wr::<u8>(record + 4, 1);
                wr::<u32>(record, epoch(title));
            }
            report.exports_retired += 1;
        }
    }
    report
}

/// Entry gate (`:621-724`): `None` = skip already-done entries or process; `Some` = retire.
/// Already-done entries return `None` and are filtered by the caller's `+216` test.
unsafe fn entry_gate(entry: usize, title: &mut Title<'_>) -> Option<Retire> {
    if unsafe { rd::<u8>(entry + E_DONE) } != 0 {
        return None;
    }
    if unsafe { rd::<usize>(entry + E_TEXTURE_SET) } == 0 {
        return Some(Retire::NoTextureSet);
    }
    let state: usize = unsafe { rd(entry + E_STATE) };
    if state != 0 && unsafe { rd::<u32>(state + 8) } == 2 {
        return Some(Retire::Cancelled);
    }
    let items: u32 = unsafe { rd(entry + E_ITEM_COUNT) };
    if items != 0 {
        let array: usize = unsafe { rd(entry + E_ITEMS) };
        for k in 0..items as usize {
            let item: usize = unsafe { rd(array + 16 * k) };
            let mask: u32 = unsafe { rd(entry + E_LAYER_MASK) };
            let budget = unsafe { residency_budget(item, mask) };
            let slot: u8 = unsafe { rd(entry + E_SLOT) };
            if !(title.residency)(item, &budget, slot) {
                return Some(Retire::NotResident);
            }
        }
    }
    let manager: usize = unsafe { title.manager_cell.read_unaligned() };
    let shift: u8 = unsafe { rd(manager + M_MAX_LOG2) };
    // `shlx eax, r13d(=1), eax; movzx eax, ax; cmp [rbx+0C0h], eax; jbe` (02BB3F30..44).
    let cap = u32::from(1u32.wrapping_shl(u32::from(shift)) as u16);
    if unsafe { rd::<u32>(entry + E_SIZE) } > cap {
        return Some(Retire::TooLarge);
    }
    None
}

/// The `{u16 x5}` budget passed to `sub_691C50` (`:642-698`): item `+150 + 2L` for layers in the
/// mask, `min(v, 128)`, else 0. The 16-byte buffer is the stock `v665` slot; bytes 10..16 are
/// unused by the callee's `{u64, u16}` read and are zero here.
unsafe fn residency_budget(item: usize, mask: u32) -> [u8; 16] {
    let mut budget = [0u8; 16];
    for layer in 0..5 {
        if mask & (1 << layer) != 0 {
            let value: u16 = unsafe { rd(item + 150 + 2 * layer) };
            let value = if value >= 0x80 { 128 } else { value };
            budget[2 * layer..2 * layer + 2].copy_from_slice(&value.to_le_bytes());
        }
    }
    budget
}

/// One admitted entry (`:725-2123`): CPU writes only, GPU stages reported.
unsafe fn process_entry(manager: usize, entry: usize, heap_base: u64, report: &mut Report) {
    report.stage(Stage::Prologue, entry);
    let count: u32 = unsafe { rd(entry + E_SUB_COUNT) };
    let subs: usize = unsafe { rd(entry + E_SUB_RECORDS) };
    let main: i32 = unsafe { rd(entry + E_MAIN_TARGET) };
    let sub_index = |i: u32| -> i32 { unsafe { rd(subs + SUB_RECORD_SIZE * i as usize + 84) } };
    // Flags (`:747-775`).
    let mut flags = Flags::default();
    let mut secondary = false;
    let mut note_bad = |report: &mut Report, index: i32| {
        if report.bad_target_index.is_none() {
            report.bad_target_index = Some((entry, index));
        }
    };
    for i in 0..count {
        let index = sub_index(i);
        let bits: u32 = unsafe { rd(subs + SUB_RECORD_SIZE * i as usize + 80) };
        match slot(index) {
            Some(s) if bits & 2 != 0 => {
                flags.need[s] = true;
                flags.sample[s] = true;
            }
            Some(s) if bits & 0x40 != 0 => flags.nomerge[s] = true,
            Some(_) => {}
            None => note_bad(report, index),
        }
        if index != main {
            secondary = true;
            match slot(main) {
                Some(s) => flags.need[s] = true,
                None => note_bad(report, main),
            }
        }
    }
    // Stage K (`:1442-1731`): `entry+128 = entry+132 = idx` for every idx with `need`.
    for idx in 0..6u32 {
        if flags.need[idx as usize] {
            report.stage(Stage::PrePass, entry);
            unsafe {
                wr::<u32>(entry + E_CURRENT_TARGET, idx);
                wr::<u32>(entry + E_MAIN_TARGET_WORD, idx);
            }
        }
    }
    // Stage G (`:1734-2172`, `:2323-2445`, `:2657-2658`).
    let size: u32 = unsafe { rd(entry + E_SIZE) };
    let mip0 = 11u32.wrapping_sub(size.trailing_zeros());
    if count != 0 {
        unsafe { groups(manager, entry, mip0, heap_base, &flags, report, &mut note_bad) };
    }
    // LABEL_489 tail (`:1761-2120`).
    if secondary {
        report.stage(Stage::AuxBlur, entry);
    }
    let mask: u32 = unsafe { rd(entry + E_LAYER_MASK) };
    if mask & 0x1F != 0 {
        report.stage(Stage::Mips, entry);
        // The `(**S)(S)` class walk only selects the compression jobs.
        if unsafe { rd::<usize>(entry + E_TEXTURE_SET) } != 0 {
            report.stage(Stage::Compression, entry);
        }
    }
}

/// Group walk (`:1734-1746` initial group, `:2125-2172` loop, `LABEL_303/306` advance).
unsafe fn groups(
    manager: usize,
    entry: usize,
    mip0: u32,
    heap_base: u64,
    flags: &Flags,
    report: &mut Report,
    note_bad: &mut dyn FnMut(&mut Report, i32),
) {
    let subs: usize = unsafe { rd(entry + E_SUB_RECORDS) };
    let main: i32 = unsafe { rd(entry + E_MAIN_TARGET) };
    let sub_index = |i: u32| -> i32 { unsafe { rd(subs + SUB_RECORD_SIZE * i as usize + 84) } };
    let flag = |a: &[bool; 6], index: i32| slot(index).is_some_and(|s| a[s]);
    let models: usize = unsafe { rd(entry + E_MODELS) };
    let model = |i: u32| -> usize {
        if models == 0 {
            0
        } else {
            unsafe { rd(models + 8 * i as usize) }
        }
    };
    // `:1734-1746`.
    let first_index = sub_index(0);
    if slot(first_index).is_none() {
        note_bad(report, first_index);
    }
    let mut elig_group = first_index == main && !flag(&flags.sample, first_index) && !flag(&flags.nomerge, first_index);
    let mut index_group = first_index;
    let mut model_group = if unsafe { rd::<u32>(entry + E_MODEL_COUNT) } != 0 { model(0) } else { 0 };
    let mut start = 0u32;
    let mut i = 1u32;
    let mut count: u32 = unsafe { rd(entry + E_SUB_COUNT) };
    loop {
        // `while (v315 != v311)`: extend the group or stop at a boundary.
        let mut next = None;
        while i != count {
            let index = sub_index(i);
            let m = model(i);
            let elig = index == main && !flag(&flags.sample, index) && !flag(&flags.nomerge, index) && m == 0;
            if elig != elig_group || index != index_group || m != 0 || model_group != 0 {
                next = Some((elig, index, m));
                break;
            }
            model_group = 0;
            count = unsafe { rd(entry + E_SUB_COUNT) };
            i += 1;
            if i > count {
                return;
            }
        }
        // LABEL_250: group [start, i).
        let at_count = count;
        unsafe {
            wr::<u32>(entry + E_GROUP_START, start);
            wr::<u32>(entry + E_GROUP_END, i);
        }
        if start != 0 {
            report.stage(Stage::GroupCopy, entry);
            for layer in 0..5usize {
                let mask: u32 = unsafe { rd(entry + E_LAYER_MASK) };
                if mask & (1 << layer) != 0 {
                    let word = unsafe { b_chain_heap_index(manager, layer, mip0, heap_base) };
                    unsafe { wr::<u32>(entry + E_LAYER_INDEX + 16 * layer, word) };
                }
            }
        }
        let case = if model_group != 0 {
            Stage::ModelDraw
        } else if elig_group {
            Stage::FullscreenDraw
        } else {
            unsafe {
                wr::<u32>(entry + E_CURRENT_TARGET, index_group as u32);
                wr::<u32>(entry + E_MAIN_TARGET_WORD, main as u32);
            }
            Stage::OwnerDraw
        };
        report.stage(case, entry);
        report.groups.push((entry, Group { start, end: i, case }));
        // LABEL_303.
        if i != at_count {
            let (elig, index, m) = next.unwrap_or((elig_group, index_group, 0));
            start = i;
            elig_group = elig;
            index_group = index;
            model_group = m;
        }
        // LABEL_306.
        count = unsafe { rd(entry + E_SUB_COUNT) };
        i += 1;
        if i > count {
            return;
        }
    }
}

/// `entry+48+16*L` (`02BB5B8A..02BB5BB9`): `B_L = [manager+272+8L]`, `s = (B_L+118 == 3) ? 1 :
/// u16 B_L+116`, `view = (B_L+40)[mip0 * s]` (32-bit product), word `= ([view+18h] -
/// [ConsoleDescriptorHeapBase_T32]) >> 5` truncated to u32 - the stock heap index that native
/// binders resolve back to the registry view (`startup_default_cells::resolve_heap_index`).
///
/// # Safety
/// `manager`'s B chain `L` and its SRV array entry are live.
pub unsafe fn b_chain_heap_index(manager: usize, layer: usize, mip0: u32, heap_base: u64) -> u32 {
    let set: usize = unsafe { rd(manager + M_B_CHAINS + 8 * layer) };
    let stride = if unsafe { rd::<u8>(set + 118) } == 3 { 1 } else { u32::from(unsafe { rd::<u16>(set + 116) }) };
    let views: usize = unsafe { rd(set + 40) };
    let view: usize = unsafe { rd(views + 8 * mip0.wrapping_mul(stride) as usize) };
    let descriptor: u64 = unsafe { rd(view + 0x18) };
    (descriptor.wrapping_sub(heap_base) >> 5) as u32
}

static LOGGED_STAGES: AtomicU32 = AtomicU32::new(0);

fn log_report(report: &Report) {
    for (stage, at) in &report.stages {
        let bit = stage.bit();
        if LOGGED_STAGES.fetch_or(bit, Ordering::AcqRel) & bit == 0 {
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice decoration pass: stage {} GPU work not native yet (entry {at:#x})",
                stage.label()
            ));
        }
    }
    if let Some((entry, index)) = report.bad_target_index {
        sv_core::startup_guard_log::observe_once("decoration sub-record target index", entry as u64, || {
            format!("decoration entry {entry:#x}: target index {index} outside 0..5; its flag bytes are not set")
        });
    }
}

/// Runs the owner over the live title image.
///
/// # Safety
/// `image` is the mapped title PE; `manager` is the live decoration manager the caller passed.
pub(crate) unsafe fn run_title(image: usize, manager: usize) -> Report {
    let at = |va: usize| image + va + PE_BIAS;
    let residency_fn = unsafe {
        std::mem::transmute::<usize, unsafe extern "sysv64" fn(usize, *const u8, u32) -> u8>(at(RESIDENCY_VA))
    };
    // Stock game core (no ctx, no AGC import; S7 1.4), called with the entry's `+217` slot as
    // a zero-extended byte (`02BB3EF3 movzx edx, byte [rbx+0D9h]`).
    let mut residency = |item: usize, budget: &[u8; 16], slot: u8| unsafe {
        residency_fn(item, budget.as_ptr(), u32::from(slot)) != 0
    };
    let mut title = Title {
        epoch: at(FRAME_EPOCH_VA) as *const u32,
        heap_base: at(HEAP_BASE_VA) as *const u64,
        manager_cell: at(sv_core::sym!("RetailDecorationBlendManager")) as *const usize,
        marker_magic: at(sv_core::sym!("RetailFrameProgressMarkerMagic")) as *const i32,
        residency: &mut residency,
    };
    let report = unsafe { run(manager, &mut title) };
    log_report(&report);
    report
}

/// Entry cut at 02BB3BA0 (`attach_ps5_regular_decoration.py`): `rdi` = image (thunk), `rsi` =
/// the caller's manager. Returns to the stock caller; rax is ignored by all three callers.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on the caller's title thread with the caller's
/// lock (`manager+1684`) held where the caller takes it.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_decoration_scene_lists(image: *const u8, manager: *const u8) -> u64 {
    if image.is_null() || manager.is_null() {
        sv_core::startup_guard_log::log_now("SkylineVice decoration pass: called without image or manager; nothing done");
        return 0;
    }
    let result = std::panic::catch_unwind(|| unsafe { run_title(image as usize, manager as usize) });
    if result.is_err() {
        sv_core::startup_guard_log::log_now("SkylineVice decoration pass panicked");
    }
    0
}

/// Native owner of the job-36 body `RenderPhaseType36_PreBuildDrawListJob` 02BB3B70:
/// `BeginRenderPhaseJob(phase, 36, 1); if (RetailDecorationBlendManager) ProcessRetailDecorationSceneLists(); EndRenderPhaseJob();`
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod job {
    use anyhow::{Result, ensure};
    use sv_frame::frame_graph::{JobCtx, NativeJob};

    use crate::native_mainview::job::log_once;
    use crate::native_mainview::services::job_env;

    pub const JOB_FN: u32 = 0x02BB_3B70;
    const PE_BIAS: usize = super::PE_BIAS;
    /// `xmmword_E6B4650`: dword per render thread (011F6070).
    const PHASE_ID_ARRAY_VA: usize = 0x0E6B_4650;
    const TLS_THREAD_INDEX: usize = 324;
    const TLS_VTABLE_FLAG: usize = 4796;

    pub struct DecorationJob;

    impl NativeJob for DecorationJob {
        fn name(&self) -> &'static str {
            "native RenderPhaseType36_PreBuildDrawListJob (decoration scene lists)"
        }

        fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
            let env = job_env()?;
            ensure!(env.tls != 0, "job 36 without guest TLS");
            let phase = ctx.job.argument as usize;
            ensure!(phase != 0, "job 36 without a phase object");
            // ---- BeginRenderPhaseJob(phase, 36, 1) 011F6070, game-visible parts.
            // SAFETY: the phase object the producer enqueued (record argument).
            let vtable = unsafe { (phase as *const usize).read_unaligned() };
            ensure!(vtable != 0, "phase object {phase:#x} has no vtable");
            // Game-core virtual `[vtbl+48h](phase)`, stock.
            let slot72 = unsafe { ((vtable + 0x48) as *const usize).read_unaligned() };
            let virtual72 = unsafe { std::mem::transmute::<usize, unsafe extern "sysv64" fn(usize)>(slot72) };
            unsafe { virtual72(phase) };
            // `v9 = phase+12` (or -1 when it is -1: the same value).
            let phase_id = unsafe { ((phase + 12) as *const u32).read_unaligned() };
            let tid = unsafe { ((env.tls - TLS_THREAD_INDEX) as *const u8).read() };
            // SAFETY: dword cell of this render thread.
            unsafe {
                ((env.image + PHASE_ID_ARRAY_VA + PE_BIAS + 4 * usize::from(tid)) as *mut u32).write_unaligned(phase_id)
            };
            let vtbl_byte = unsafe { ((vtable - 17) as *const u8).read() };
            unsafe { ((env.tls - TLS_VTABLE_FLAG) as *mut u8).write(u8::from(vtbl_byte & 4 != 0)) };
            log_once("job36-begin-drops", || {
                "job 36 BeginRenderPhaseJob: default texture slot rebind (GPU bind), sub_11E2EE0 camera ticket wait \
                 and RegisterShadowWorkResourceAccesses 011F9BC0 have no native effect here"
                    .into()
            });
            // ---- body: `if (RetailDecorationBlendManager) ProcessRetailDecorationSceneLists()`.
            let cell = env.image + sv_core::sym!("RetailDecorationBlendManager") + PE_BIAS;
            let manager = unsafe { (cell as *const usize).read_unaligned() };
            if manager != 0 {
                unsafe { super::run_title(env.image, manager) };
            }
            // ---- EndRenderPhaseJob 011F61E0: command-range close (renderer TLS bookkeeping only).
            ctx.end_job();
            Ok(())
        }
    }

    pub fn owner() -> (u32, std::sync::Arc<dyn NativeJob>) {
        (JOB_FN, std::sync::Arc::new(DecorationJob))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 8-aligned synthetic memory block.
    struct Block(Vec<u64>);

    impl Block {
        fn new(bytes: usize) -> Self {
            Block(vec![0; bytes.div_ceil(8)])
        }
        fn at(&self, off: usize) -> usize {
            self.0.as_ptr() as usize + off
        }
        fn put<T: Copy>(&mut self, off: usize, value: T) {
            unsafe { wr(self.0.as_mut_ptr() as usize + off, value) }
        }
        fn get<T: Copy>(&self, off: usize) -> T {
            unsafe { rd(self.at(off)) }
        }
    }

    const EPOCH: u32 = 0x1234;
    const HEAP: u64 = 0x7000_0000;

    struct World {
        manager: Block,
        entries: Block,
        subs: Block,
        models: Block,
        items: Block,
        item: Block,
        state: Block,
        bsets: Vec<Block>,
        views: Vec<Block>,
        srv_arrays: Vec<Block>,
        exports: Block,
        controls: Block,
    }

    fn world(entries: usize) -> World {
        let mut w = World {
            manager: Block::new(0x6A0),
            entries: Block::new(ENTRY_SIZE * entries),
            subs: Block::new(SUB_RECORD_SIZE * 8),
            models: Block::new(8 * 8),
            items: Block::new(16 * 2),
            item: Block::new(0x200),
            state: Block::new(16),
            bsets: (0..5).map(|_| Block::new(144)).collect(),
            views: (0..5).map(|_| Block::new(0x40)).collect(),
            srv_arrays: (0..5).map(|_| Block::new(8 * 64)).collect(),
            exports: Block::new(EXPORT_RECORD_SIZE * 3),
            controls: Block::new(16),
        };
        w.manager.put::<u8>(M_MAX_LOG2, 11);
        // List 0 holds the entries.
        w.manager.put::<u32>(LIST_FIRST + 4, entries as u32);
        w.manager.put::<usize>(LIST_FIRST + 8, w.entries.at(0));
        for layer in 0..5 {
            // B_L: type 1, array size 2 -> s = 2.
            w.bsets[layer].put::<u8>(118, 1);
            w.bsets[layer].put::<u16>(116, 2);
            w.bsets[layer].put::<usize>(40, w.srv_arrays[layer].at(0));
            w.views[layer].put::<u64>(0x18, HEAP + 0x20 * (100 + layer as u64));
            w.manager.put::<usize>(M_B_CHAINS + 8 * layer, w.bsets[layer].at(0));
        }
        w
    }

    fn admit(w: &mut World, e: usize, size: u32, mask: u32, main: i32) {
        let o = ENTRY_SIZE * e;
        w.entries.put::<usize>(o + E_TEXTURE_SET, 0x1000);
        w.entries.put::<u32>(o + E_SIZE, size);
        w.entries.put::<u32>(o + E_LAYER_MASK, mask);
        w.entries.put::<i32>(o + E_MAIN_TARGET, main);
    }

    fn subs(w: &mut World, e: usize, rows: &[(i32, u32, usize)]) {
        let o = ENTRY_SIZE * e;
        for (i, (index, bits, model)) in rows.iter().enumerate() {
            w.subs.put::<i32>(SUB_RECORD_SIZE * i + 84, *index);
            w.subs.put::<u32>(SUB_RECORD_SIZE * i + 80, *bits);
            w.models.put::<usize>(8 * i, *model);
        }
        w.entries.put::<u32>(o + E_SUB_COUNT, rows.len() as u32);
        w.entries.put::<usize>(o + E_SUB_RECORDS, w.subs.at(0));
        w.entries.put::<u32>(o + E_MODEL_COUNT, rows.len() as u32);
        w.entries.put::<usize>(o + E_MODELS, w.models.at(0));
    }

    fn go(w: &mut World, resident: bool, calls: &mut Vec<(usize, [u8; 16], u8)>) -> Report {
        let epoch = EPOCH;
        let heap = HEAP;
        let magic = 0i32;
        let cell = w.manager.at(0);
        let mut residency = |item: usize, budget: &[u8; 16], slot: u8| {
            calls.push((item, *budget, slot));
            resident
        };
        let mut title = Title {
            epoch: &epoch,
            heap_base: &heap,
            manager_cell: &cell,
            marker_magic: &magic,
            residency: &mut residency,
        };
        unsafe { run(w.manager.at(0), &mut title) }
    }

    #[test]
    fn retire_reasons_follow_the_stock_gate_order() {
        let mut w = world(6);
        // 0: done -> untouched.
        w.entries.put::<u8>(E_DONE, 1);
        w.entries.put::<u32>(E_RETIRE_EPOCH, 7);
        // 1: no texture set.
        // 2: cancelled state.
        admit(&mut w, 2, 256, 1, 0);
        w.state.put::<u32>(8, 2);
        w.entries.put::<usize>(2 * ENTRY_SIZE + E_STATE, w.state.at(0));
        // 3: not resident (one item, mask layers 0,2,4).
        admit(&mut w, 3, 256, 0b10101, 0);
        w.item.put::<u16>(150, 0x200);
        w.item.put::<u16>(152, 9);
        w.item.put::<u16>(154, 0x7F);
        w.item.put::<u16>(158, 0x80);
        w.items.put::<usize>(0, w.item.at(0));
        w.entries.put::<u32>(3 * ENTRY_SIZE + E_ITEM_COUNT, 1);
        w.entries.put::<usize>(3 * ENTRY_SIZE + E_ITEMS, w.items.at(0));
        w.entries.put::<u8>(3 * ENTRY_SIZE + E_SLOT, 3);
        // 4: too large for 1 << 11.
        admit(&mut w, 4, 4096, 1, 0);
        // 5: processed (no sub-records).
        admit(&mut w, 5, 2048, 1, 0);
        let mut calls = Vec::new();
        let report = go(&mut w, false, &mut calls);
        let retired: Vec<Retire> = report.retired.iter().map(|(_, r)| *r).collect();
        assert_eq!(
            retired,
            [Retire::NoTextureSet, Retire::Cancelled, Retire::NotResident, Retire::TooLarge, Retire::Processed]
        );
        assert_eq!(w.entries.get::<u32>(E_RETIRE_EPOCH), 7, "done entry untouched");
        for e in 1..6 {
            assert_eq!(w.entries.get::<u8>(e * ENTRY_SIZE + E_DONE), 1);
            assert_eq!(w.entries.get::<u32>(e * ENTRY_SIZE + E_RETIRE_EPOCH), EPOCH);
        }
        // Budget: layer 0 clamped to 128, layer 1 masked out, layer 2 = 0x7F, layer 4 = 128.
        assert_eq!(calls.len(), 1);
        let (item, budget, slot) = calls[0];
        assert_eq!((item, slot), (w.item.at(0), 3));
        let words: Vec<u16> = (0..5).map(|l| u16::from_le_bytes([budget[2 * l], budget[2 * l + 1]])).collect();
        assert_eq!(words, [128, 0, 0x7F, 0, 128]);
    }

    #[test]
    fn size_cap_is_a_u16_shift_of_the_global_manager() {
        let mut w = world(1);
        admit(&mut w, 0, 128, 1, 0);
        w.manager.put::<u8>(M_MAX_LOG2, 16); // (u16)(1 << 16) == 0
        let report = go(&mut w, true, &mut Vec::new());
        assert_eq!(report.retired, [(w.entries.at(0), Retire::TooLarge)]);
    }

    #[test]
    fn groups_write_the_constants_words_and_b_indices() {
        let mut w = world(1);
        // size 512 -> tzcnt 9 -> mip0 2; mask layers 0 and 3; main idx 1.
        admit(&mut w, 0, 512, 0b01001, 1);
        let model = 0xAB00usize;
        // rows: 0 idx1 plain (elig), 1 idx1 plain (extends), 2 idx1 model (boundary, case a),
        //       3 idx2 flag 0x2 (boundary, case c, sample), 4 idx2 flag 0 (extends c group).
        subs(&mut w, 0, &[(1, 0, 0), (1, 0, 0), (1, 0, model), (2, 2, 0), (2, 0, 0)]);
        // B SRV views at index mip0 * s = 2 * 2 = 4.
        for layer in 0..5 {
            let view = w.views[layer].at(0);
            w.srv_arrays[layer].put::<usize>(8 * 4, view);
        }
        let report = go(&mut w, true, &mut Vec::new());
        let groups: Vec<Group> = report.groups.iter().map(|(_, g)| *g).collect();
        assert_eq!(
            groups,
            [
                Group { start: 0, end: 2, case: Stage::FullscreenDraw },
                Group { start: 2, end: 3, case: Stage::ModelDraw },
                Group { start: 3, end: 5, case: Stage::OwnerDraw },
            ]
        );
        // Last group: +136/+140 = 3/5; case c: +128 = idx 2, +132 = main 1.
        assert_eq!(w.entries.get::<u32>(E_GROUP_START), 3);
        assert_eq!(w.entries.get::<u32>(E_GROUP_END), 5);
        assert_eq!(w.entries.get::<u32>(E_CURRENT_TARGET), 2);
        assert_eq!(w.entries.get::<u32>(E_MAIN_TARGET_WORD), 1);
        // B indices for layers 0 and 3 only.
        assert_eq!(w.entries.get::<u32>(E_LAYER_INDEX), 100);
        assert_eq!(w.entries.get::<u32>(E_LAYER_INDEX + 48), 103);
        for layer in [1, 2, 4] {
            assert_eq!(w.entries.get::<u32>(E_LAYER_INDEX + 16 * layer), 0);
        }
        // Secondary sub-records (idx 2 != main) => aux/blur; K ran for idx 1 (secondary) and 2.
        let stages: Vec<Stage> = report.stages.iter().map(|(s, _)| *s).collect();
        for s in [Stage::Prologue, Stage::PrePass, Stage::GroupCopy, Stage::ModelDraw, Stage::OwnerDraw, Stage::AuxBlur, Stage::Mips, Stage::Compression] {
            assert!(stages.contains(&s), "{s:?}");
        }
        assert_eq!(report.retired, [(w.entries.at(0), Retire::Processed)]);
    }

    #[test]
    fn single_group_writes_no_b_indices_and_k_words_follow_need() {
        let mut w = world(1);
        admit(&mut w, 0, 2048, 0b11111, 0);
        // Main idx 0 with depth flag: need/sample[0]; one group, case c (sample breaks elig).
        subs(&mut w, 0, &[(0, 2, 0), (0, 2, 0)]);
        let report = go(&mut w, true, &mut Vec::new());
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].1, Group { start: 0, end: 2, case: Stage::OwnerDraw });
        assert_eq!(w.entries.get::<u32>(E_GROUP_START), 0);
        assert_eq!(w.entries.get::<u32>(E_GROUP_END), 2);
        assert_eq!(w.entries.get::<u32>(E_CURRENT_TARGET), 0);
        for layer in 0..5 {
            assert_eq!(w.entries.get::<u32>(E_LAYER_INDEX + 16 * layer), 0);
        }
        assert!(!report.stages.iter().any(|(s, _)| *s == Stage::AuxBlur));
    }

    #[test]
    fn b_heap_index_is_the_stock_expression() {
        let mut w = world(0);
        // Type 3 -> s = 1; mip0 3 -> SRV index 3.
        w.bsets[2].put::<u8>(118, 3);
        let view = w.views[2].at(0);
        w.srv_arrays[2].put::<usize>(8 * 3, view);
        w.views[2].put::<u64>(0x18, HEAP + 0x20 * 0x1_0000_0005);
        // (addr - base) >> 5 truncated to u32.
        assert_eq!(unsafe { b_chain_heap_index(w.manager.at(0), 2, 3, HEAP) }, 5);
        w.views[2].put::<u64>(0x18, 0x40);
        assert_eq!(unsafe { b_chain_heap_index(w.manager.at(0), 2, 3, 0) }, 2);
    }

    #[test]
    fn export_records_retire_once_with_the_epoch() {
        let mut w = world(0);
        w.controls.put::<i32>(8, 3);
        let control = w.controls.at(0);
        w.exports.put::<usize>(40, control); // record 0: gated copy, retired
        w.exports.put::<u8>(EXPORT_RECORD_SIZE + 4, 1); // record 1: already done
        w.exports.put::<u32>(EXPORT_RECORD_SIZE, 9);
        // record 2: no control block, still retired.
        w.manager.put::<u32>(M_EXPORT_COUNT, 3);
        w.manager.put::<usize>(M_EXPORT_RECORDS, w.exports.at(0));
        let report = go(&mut w, true, &mut Vec::new());
        assert_eq!(report.exports_retired, 2);
        assert_eq!((w.exports.get::<u8>(4), w.exports.get::<u32>(0)), (1, EPOCH));
        assert_eq!(w.exports.get::<u32>(EXPORT_RECORD_SIZE), 9);
        let r2 = 2 * EXPORT_RECORD_SIZE;
        assert_eq!((w.exports.get::<u8>(r2 + 4), w.exports.get::<u32>(r2)), (1, EPOCH));
        assert_eq!(report.stages, [(Stage::ExportCopy, w.exports.at(0))]);
    }
}
