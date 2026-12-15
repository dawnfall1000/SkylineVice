//! Opt-in GPU breadcrumbs and one-shot device-lost report (`SKYLINEVICE_GPU_BREADCRUMBS=1`).
//!
//! Off (the default) nothing is requested from the driver and every entry point here is a relaxed
//! atomic load. On, the device requests `VK_NV_device_diagnostic_checkpoints` and
//! `VK_EXT_device_fault` when supported. A checkpoint marker is a monotonically increasing
//! sequence number cast to the `pCheckpointMarker` pointer; the sequence indexes a ring of
//! [`Crumb`]s so a lost device can be reported with the producer label, invocation and frame
//! generation of the last executed markers (`vkGetQueueCheckpointData2NV`), followed by
//! `vkGetDeviceFaultInfoEXT` (counts first, then data).

use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use ash::{Device, Instance, vk};

pub const ENV: &str = "SKYLINEVICE_GPU_BREADCRUMBS";
pub const CHECKPOINTS_NAME: &CStr = ash::nv::device_diagnostic_checkpoints::NAME;
pub const DEVICE_FAULT_NAME: &CStr = vk::EXT_DEVICE_FAULT_NAME;

/// Whether the environment asks for breadcrumbs (read once).
pub fn env_requested() -> bool {
    static REQUESTED: OnceLock<bool> = OnceLock::new();
    *REQUESTED.get_or_init(|| std::env::var(ENV).is_ok_and(|value| !value.is_empty() && value != "0"))
}

/// What the logical device actually enabled.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DiagnosticFeatures {
    pub checkpoints: bool,
    pub device_fault: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Enter,
    Exit,
    Submit,
    Present,
}

/// What one checkpoint marker names.
#[derive(Clone, Copy, Debug)]
pub struct Crumb {
    pub label: &'static str,
    /// ELF VA for `Job` / `StockJob` / `Region`, else 0.
    pub va: u32,
    pub invocation: u64,
    pub frame_generation: u64,
    pub phase: Phase,
}

const RING: usize = 1 << 16;

struct Entry {
    seq: u64,
    crumb: Crumb,
}

struct State {
    device: vk::Device,
    queue: vk::Queue,
    features: DiagnosticFeatures,
    set_checkpoint: Option<vk::PFN_vkCmdSetCheckpointNV>,
    queue_checkpoints2: Option<vk::PFN_vkGetQueueCheckpointData2NV>,
    fault_info: Option<vk::PFN_vkGetDeviceFaultInfoEXT>,
    /// `SKYLINEVICE_GPU_TIMESTAMPS=1`: one timestamp per marker (host-reset ring).
    timestamps: Option<Timestamps>,
}

struct Timestamps {
    device: Device,
    pool: vk::QueryPool,
    period_ns: f64,
}

const QUERY_RING: u32 = 1 << 16;
/// Frames whose marker timestamps were already reported (first few world frames only).
static TIMED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
const TIMED_FRAMES: usize = 6;

static STATE: OnceLock<State> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);
static NEXT_SEQ: AtomicU64 = AtomicU64::new(1);
static REPORTED: AtomicBool = AtomicBool::new(false);
static TABLE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

#[derive(Clone, Copy)]
pub enum ReadbackKind {
    CasterGroups,
    TreePacket,
    CasterCompletion,
    WindLanes,
}

impl ReadbackKind {
    fn is_copy(self) -> bool {
        matches!(self, Self::CasterGroups | Self::TreePacket)
    }

    fn row_words(self) -> usize {
        match self {
            Self::CasterGroups => 3,
            Self::TreePacket | Self::WindLanes => 4,
            Self::CasterCompletion => 1,
        }
    }

    fn rows(self, words: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
        let stride = self.row_words();
        (0..words).step_by(stride).map(move |start| start..(start + stride).min(words))
    }
}

// A loss can interrupt the shader between stores. Preserve any remaining sentinel words.
fn wind_lane(index: usize, row: &[u32]) -> Option<String> {
    let [v73, v15, v71, progress] = row else { return None };
    row.iter().any(|&word| word != u32::MAX).then(|| {
        format!("wind_lane index={index} v73={v73} v15={v15} v71={v71} progress={progress}")
    })
}

// Caller guarantees coherent, readable storage for the retired lease.
unsafe fn decode_retired_wind(words: *const u32, word_count: usize) -> Vec<String> {
    let mut changed = Vec::new();
    for i in 0..word_count / 4 {
        let row: [u32; 4] = std::array::from_fn(|k| unsafe { words.add(i * 4 + k).read_volatile() });
        if let Some(lane) = wind_lane(i, &row) {
            changed.push(lane);
        }
    }
    changed
}

fn print_retired_wind(changed: &[String], detail: &str) {
    let lanes = if changed.is_empty() { String::new() } else { format!("\n{}", changed.join("\n")) };
    eprintln!("SkylineVice GPU retired wind probe changed={} | {detail}{lanes}", changed.len());
}

/// Print a host-selected draw even if every lane still contains the sentinel.
/// The host limits pair selection independently of the generic report budget.
///
/// # Safety
/// The caller must retain the completed or cancelled lease and provide
/// word_count coherent, readable u32s with no pending writes through this call.
pub unsafe fn report_paired_wind(words: *const u32, word_count: usize, detail: &str) {
    let changed = unsafe { decode_retired_wind(words, word_count) };
    print_retired_wind(&changed, detail);
}

/// Print up to four changed wind probes across all retired draws. A retired
/// lease can also belong to a cancelled submission.
///
/// # Safety
/// The caller retains the completed or cancelled lease through this call.
/// `words` must point to `word_count` coherent, readable u32s with no pending writes.
pub unsafe fn report_retired_wind(words: *const u32, word_count: usize, detail: &str) {
    static REMAINING: AtomicUsize = AtomicUsize::new(4);
    if REMAINING.load(Ordering::Relaxed) == 0 {
        return;
    }
    let changed = unsafe { decode_retired_wind(words, word_count) };
    if changed.is_empty() {
        return;
    }
    if REMAINING.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1)).is_ok() {
        print_retired_wind(&changed, detail);
    }
}

#[derive(Default)]
struct ReadbackFrame {
    batches: usize,
    rows: usize,
    copied_groups: usize,
    copied_packets: usize,
    completion_checks: usize,
    completed: usize,
    max_groups: [u32; 3],
}

impl ReadbackFrame {
    /// Return whether this row has GPU copy evidence. The direct-draw marker only
    /// exists in the caster command buffer. Packet words are opaque.
    fn observe(&mut self, kind: ReadbackKind, row: &[u32]) -> bool {
        if matches!(kind, ReadbackKind::WindLanes) {
            return false;
        }
        if matches!(kind, ReadbackKind::CasterCompletion) {
            self.completion_checks += 1;
            let reached = row == [0xC057_6682];
            self.completed += usize::from(reached);
            return reached;
        }
        self.rows += 1;
        if row.iter().all(|&word| word == u32::MAX) {
            return false;
        }
        match kind {
            ReadbackKind::CasterGroups => {
                if row.get(1) == Some(&0xD1EC_7000) {
                    return false;
                }
                self.copied_groups += 1;
                for (max, &word) in self.max_groups.iter_mut().zip(row) {
                    *max = (*max).max(word);
                }
            }
            ReadbackKind::TreePacket => self.copied_packets += 1,
            ReadbackKind::CasterCompletion | ReadbackKind::WindLanes => unreachable!(),
        }
        true
    }
}

/// Host-visible GPU copies, markers or shader writes retained for device-lost reporting.
struct Readback {
    label: &'static str,
    frame_generation: u64,
    words: *const u32,
    word_count: usize,
    kind: ReadbackKind,
    detail: String,
    _lease: Box<dyn std::any::Any + Send + Sync>,
}
// SAFETY: the pointer is a persistently mapped coherent allocation owned by `_lease`.
unsafe impl Send for Readback {}

static READBACKS: Mutex<VecDeque<Readback>> = Mutex::new(VecDeque::new());
const READBACK_KEEP: usize = 8192;

/// Register mapped, coherent words. A tree packet can end in a partial row.
///
/// # Safety
/// `words` stays mapped and valid for `word_count` u32 while `lease` lives.
pub unsafe fn register_readback(
    label: &'static str,
    frame_generation: u64,
    words: *const u32,
    word_count: usize,
    kind: ReadbackKind,
    detail: String,
    lease: Box<dyn std::any::Any + Send + Sync>,
) {
    if !active() {
        return;
    }
    let mut list = READBACKS.lock().unwrap_or_else(|e| e.into_inner());
    if list.len() >= READBACK_KEEP {
        list.pop_front();
    }
    list.push_back(Readback { label, frame_generation, words, word_count, kind, detail, _lease: lease });
}

/// True once the device enabled checkpoints (never true while the env is unset).
#[inline]
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Load the entry points after device creation. `queue` is the single graphics/compute/upload
/// queue (queue 0 of the renderer family).
///
/// # Safety
/// `device` was created from `instance` with the extensions `features` names.
pub unsafe fn install(
    instance: &Instance,
    device: &Device,
    queue: vk::Queue,
    features: DiagnosticFeatures,
    host_query_reset: bool,
    timestamp_period: f32,
) {
    if !features.checkpoints && !features.device_fault {
        return;
    }
    let handle = device.handle();
    let load = |name: &CStr| unsafe { instance.get_device_proc_addr(handle, name.as_ptr()) };
    let state = unsafe {
        State {
            device: handle,
            queue,
            features,
            set_checkpoint: features
                .checkpoints
                .then(|| load(c"vkCmdSetCheckpointNV"))
                .flatten()
                .map(|f| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkCmdSetCheckpointNV>(f)),
            queue_checkpoints2: features
                .checkpoints
                .then(|| load(c"vkGetQueueCheckpointData2NV"))
                .flatten()
                .map(|f| {
                    std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkGetQueueCheckpointData2NV>(f)
                }),
            fault_info: features
                .device_fault
                .then(|| load(c"vkGetDeviceFaultInfoEXT"))
                .flatten()
                .map(|f| std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkGetDeviceFaultInfoEXT>(f)),
            timestamps: (host_query_reset && std::env::var_os("SKYLINEVICE_GPU_TIMESTAMPS").is_some())
                .then(|| {
                    let info = vk::QueryPoolCreateInfo::default()
                        .query_type(vk::QueryType::TIMESTAMP)
                        .query_count(QUERY_RING);
                    let pool = device.create_query_pool(&info, None).ok()?;
                    device.reset_query_pool(pool, 0, QUERY_RING);
                    Some(Timestamps { device: device.clone(), pool, period_ns: f64::from(timestamp_period) })
                })
                .flatten(),
        }
    };
    let checkpoints = state.set_checkpoint.is_some();
    if STATE.set(state).is_ok() {
        ACTIVE.store(checkpoints, Ordering::Relaxed);
    }
    eprintln!(
        "SkylineVice GPU breadcrumbs: checkpoints {} (marker + queue data2 {}), device fault {}, timestamps {}",
        features.checkpoints,
        checkpoints && STATE.get().is_some_and(|s| s.queue_checkpoints2.is_some()),
        features.device_fault && STATE.get().is_some_and(|s| s.fault_info.is_some()),
        STATE.get().is_some_and(|s| s.timestamps.is_some()),
    );
}

/// A checkpoint right after `vkBeginCommandBuffer` of a side submission (uploads, clears,
/// lane work), labelled with the caller's file and line.
///
/// # Safety
/// As [`mark`].
#[track_caller]
#[inline]
pub unsafe fn mark_begin(command: vk::CommandBuffer) {
    if !active() {
        return;
    }
    let at = std::panic::Location::caller();
    unsafe {
        mark(command, Crumb { label: at.file(), va: at.line(), invocation: 0, frame_generation: 0, phase: Phase::Enter })
    };
}

/// Record `crumb` as the next checkpoint of `command`. No-op unless breadcrumbs are active.
///
/// # Safety
/// `command` is in the recording state, externally synchronized by the caller, on a queue family
/// that supports graphics, compute or transfer (VUID-vkCmdSetCheckpointNV-commandBuffer-cmdpool).
#[inline]
pub unsafe fn mark(command: vk::CommandBuffer, crumb: Crumb) {
    if !active() {
        return;
    }
    let Some(set) = STATE.get().and_then(|s| s.set_checkpoint) else { return };
    let seq = NEXT_SEQ.fetch_add(1, Ordering::Relaxed);
    {
        let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
        if table.is_empty() {
            table.extend((0..RING).map(|_| Entry { seq: 0, crumb }));
        }
        table[(seq as usize) % RING] = Entry { seq, crumb };
    }
    unsafe { set(command, seq as usize as *const c_void) };
    if let Some(t) = STATE.get().and_then(|s| s.timestamps.as_ref()) {
        let slot = (seq % u64::from(QUERY_RING)) as u32;
        unsafe {
            t.device.reset_query_pool(t.pool, slot, 1);
            t.device.cmd_write_timestamp2(command, vk::PipelineStageFlags2::ALL_COMMANDS, t.pool, slot);
        }
    }
}

/// Report where the GPU time of the first few world frames went: for each completed frame (all
/// marker timestamps available), the 25 longest intervals between consecutive markers of that
/// frame, attributed to the marker that opens the interval. Call after each frame submit.
pub fn report_timestamps() {
    report_timestamps_with(false);
}

/// `partial`: also report the available prefix of an incomplete frame (device-lost report).
fn report_timestamps_with(partial: bool) {
    let Some(t) = STATE.get().and_then(|s| s.timestamps.as_ref()) else { return };
    let entries: Vec<(u64, Crumb)> = {
        let table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
        table.iter().filter(|e| e.seq != 0 && e.crumb.frame_generation != 0).map(|e| (e.seq, e.crumb)).collect()
    };
    let mut frames: std::collections::BTreeMap<u64, Vec<(u64, Crumb)>> = Default::default();
    for (seq, crumb) in entries {
        frames.entry(crumb.frame_generation).or_default().push((seq, crumb));
    }
    let mut timed = TIMED.lock().unwrap_or_else(|e| e.into_inner());
    for (frame, mut list) in frames {
        // World frames only (loading frames have a handful of markers); a device-lost report
        // (`partial`) is never limited.
        if timed.contains(&frame) || (!partial && (timed.len() >= TIMED_FRAMES || list.len() < 500)) || list.len() < 2 {
            continue;
        }
        list.sort_by_key(|(seq, _)| *seq);
        let mut stamps = Vec::with_capacity(list.len());
        let mut complete = true;
        for (seq, _) in &list {
            let slot = (seq % u64::from(QUERY_RING)) as u32;
            let mut data = [[0u64; 2]];
            let ok = unsafe {
                t.device.get_query_pool_results(
                    t.pool,
                    slot,
                    &mut data,
                    vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WITH_AVAILABILITY,
                )
            };
            if ok.is_err() || data[0][1] == 0 {
                complete = false;
                break;
            }
            stamps.push(data[0][0]);
        }
        if !complete && !(partial && stamps.len() >= 2) {
            continue;
        }
        if !complete {
            list.truncate(stamps.len());
            eprintln!("SkylineVice GPU timestamps: frame {frame} INCOMPLETE: {} of its markers executed", stamps.len());
        }
        timed.push(frame);
        let ns = |ticks: u64| ticks as f64 * t.period_ns;
        let (first, last) = (*stamps.iter().min().unwrap_or(&0), *stamps.iter().max().unwrap_or(&0));
        let mut intervals: Vec<(f64, usize)> = (0..stamps.len() - 1)
            .map(|i| (ns(stamps[i + 1].saturating_sub(stamps[i])), i))
            .collect();
        intervals.sort_by(|a, b| b.0.total_cmp(&a.0));
        eprintln!(
            "SkylineVice GPU timestamps: frame {frame}: {} markers, span {:.3} ms",
            list.len(),
            ns(last - first) / 1e6
        );
        for (duration, i) in intervals.into_iter().take(25) {
            let (_, c) = list[i];
            let (_, next) = list[i + 1];
            eprintln!(
                "SkylineVice GPU timestamps: frame {frame}: {:.3} ms after {:?} {} va {:#x} inv {} (until {:?} {} va {:#x})",
                duration / 1e6, c.phase, c.label, c.va, c.invocation, next.phase, next.label, next.va
            );
        }
    }
}

fn resolve(marker: usize) -> Option<Crumb> {
    let table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    table.get(marker % RING).filter(|e| e.seq == marker as u64).map(|e| e.crumb)
}

/// Observe a Vulkan result; the first `ERROR_DEVICE_LOST` prints the report.
pub fn note_result(result: vk::Result) {
    if result == vk::Result::ERROR_DEVICE_LOST {
        report_device_lost();
    }
}

/// Convenience for `Result<_, vk::Result>` call sites.
pub fn note<T>(result: &Result<T, vk::Result>) {
    if let Err(error) = result {
        note_result(*error);
    }
}

fn describe(desc: &[c_char]) -> String {
    let bytes: Vec<u8> = desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Print checkpoint data of the renderer queue and the device-fault info, once per process.
pub fn report_device_lost() {
    // Each line also goes, synced, to SKYLINEVICE_GPU_BREADCRUMBS_FILE (default
    // `gpu-device-lost.txt` in the working directory): the stderr relay can lose the tail
    // when the process dies after a device loss (live1y).
    let path = std::env::var_os("SKYLINEVICE_GPU_BREADCRUMBS_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("gpu-device-lost.txt"));
    let file = std::sync::Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&path).ok());
    macro_rules! line {
        ($($arg:tt)*) => {{
            let text = format!($($arg)*);
            eprintln!("{text}");
            if let Some(f) = file.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "{text}");
                let _ = f.sync_all();
            }
        }};
    }
    let Some(state) = STATE.get() else { return };
    if REPORTED.swap(true, Ordering::AcqRel) {
        return;
    }
    line!("SkylineVice GPU device lost: report (checkpoints {}, device fault {})", state.features.checkpoints, state.features.device_fault);
    if let Some(get) = state.queue_checkpoints2 {
        let mut count = 0u32;
        unsafe { get(state.queue, &mut count, std::ptr::null_mut()) };
        let mut data = vec![vk::CheckpointData2NV::default(); count as usize];
        unsafe { get(state.queue, &mut count, data.as_mut_ptr()) };
        data.truncate(count as usize);
        line!("SkylineVice GPU device lost: queue checkpoints {count}");
        for entry in &data {
            let marker = entry.p_checkpoint_marker as usize;
            match resolve(marker) {
                Some(crumb) => line!(
                    "SkylineVice GPU device lost: checkpoint stage {:?} marker {marker}: {:?} {} va {:#010x} invocation {} frame generation {}",
                    entry.stage, crumb.phase, crumb.label, crumb.va, crumb.invocation, crumb.frame_generation
                ),
                None => line!(
                    "SkylineVice GPU device lost: checkpoint stage {:?} marker {marker}: unresolved (ring overwritten or foreign)",
                    entry.stage
                ),
            }
        }
    }
    report_timestamps_with(true);
    {
        // Per frame: batches, rows the GPU copied (not the sentinel), the largest group counts;
        // rows of executed copies are printed in full, sentinel-only batches only counted.
        let list = READBACKS.lock().unwrap_or_else(|e| e.into_inner());
        let mut frames: std::collections::BTreeMap<u64, ReadbackFrame> = Default::default();
        let mut last_executed: std::collections::BTreeMap<u64, usize> = Default::default();
        for (index, r) in list.iter().enumerate() {
            if matches!(r.kind, ReadbackKind::WindLanes) {
                let mut changed = Vec::new();
                for (i, range) in r.kind.rows(r.word_count).enumerate() {
                    let row: Vec<u32> = range.map(|k| unsafe { r.words.add(k).read_volatile() }).collect();
                    if let Some(lane) = wind_lane(i, &row) {
                        changed.push(lane);
                    }
                }
                // Sync once per draw, including when all lanes still contain the sentinel.
                line!("SkylineVice GPU device lost: wind probe #{index} frame {} changed={} | {}{}",
                    r.frame_generation, changed.len(), r.detail,
                    if changed.is_empty() { String::new() } else { format!("\n{}", changed.join("\n")) });
                continue;
            }
            let entry = frames.entry(r.frame_generation).or_default();
            if matches!(r.kind, ReadbackKind::CasterCompletion) {
                if r.word_count == 1 {
                    let word = unsafe { r.words.read_volatile() };
                    let reached = entry.observe(r.kind, &[word]);
                    line!("SkylineVice GPU device lost: caster completion marker #{index} frame {} reached={reached} word={word:#010x} | {}", r.frame_generation, r.detail);
                }
                continue;
            }
            entry.batches += 1;
            let mut executed = Vec::new();
            for (i, range) in r.kind.rows(r.word_count).enumerate() {
                let row: Vec<u32> = range.map(|k| unsafe { r.words.add(k).read_volatile() }).collect();
                if entry.observe(r.kind, &row) {
                    executed.push(format!("{i}:{row:?}"));
                }
            }
            if !executed.is_empty() {
                line!("SkylineVice GPU device lost: readback #{index} {} frame {}: {} | {}", r.label, r.frame_generation, executed.join(" "), r.detail);
                last_executed.insert(r.frame_generation, index);
            }
        }
        for (&frame, &last) in &last_executed {
            for (index, r) in list.iter().enumerate().skip(last + 1).filter(|(_, r)| r.frame_generation == frame && r.kind.is_copy()).take(3) {
                let rows = r.word_count.div_ceil(r.kind.row_words());
                line!("SkylineVice GPU device lost: readback #{index} frame {frame} NOT copied (after the last copied #{last}): {rows} rows | {}", r.detail);
            }
        }
        for (frame, stats) in frames {
            let ReadbackFrame { batches, rows, copied_groups, copied_packets, max_groups, completed, completion_checks } = stats;
            line!("SkylineVice GPU device lost: frame {frame} caster completion markers {completed}/{completion_checks}");
            let executed = copied_groups + copied_packets;
            line!("SkylineVice GPU device lost: readback frame {frame}: {batches} batches, {rows} rows, {executed} copied by the GPU, max groups {max_groups:?}, copied group rows {copied_groups}, copied packet rows {copied_packets}");
        }
    }
    // vkGetDeviceFaultInfoEXT crashed the NVIDIA driver after a loss (live2a, live2f): opt-in.
    if std::env::var_os("SKYLINEVICE_GPU_FAULT_INFO").is_none() {
        line!("SkylineVice GPU device lost: device fault query skipped (set SKYLINEVICE_GPU_FAULT_INFO=1)");
        return;
    }
    if let Some(get) = state.fault_info {
        unsafe {
            let mut counts = vk::DeviceFaultCountsEXT::default();
            let first = get(state.device, &mut counts, std::ptr::null_mut());
            if first != vk::Result::SUCCESS && first != vk::Result::INCOMPLETE {
                line!("SkylineVice GPU device lost: vkGetDeviceFaultInfoEXT counts failed: {first:?}");
                return;
            }
            let mut addresses = vec![vk::DeviceFaultAddressInfoEXT::default(); counts.address_info_count as usize];
            let mut vendors = vec![vk::DeviceFaultVendorInfoEXT::default(); counts.vendor_info_count as usize];
            let mut info = vk::DeviceFaultInfoEXT::default();
            info.p_address_infos = addresses.as_mut_ptr();
            info.p_vendor_infos = vendors.as_mut_ptr();
            // Vendor binary not requested: pVendorBinaryData stays null.
            let second = get(state.device, &mut counts, &mut info);
            line!(
                "SkylineVice GPU device lost: fault info {second:?}: \"{}\" ({} address infos, {} vendor infos)",
                describe(&info.description),
                counts.address_info_count,
                counts.vendor_info_count
            );
            for a in &addresses {
                line!(
                    "SkylineVice GPU device lost: fault address type {:?} reported {:#018x} precision {:#x}",
                    a.address_type, a.reported_address, a.address_precision
                );
            }
            for v in &vendors {
                line!(
                    "SkylineVice GPU device lost: fault vendor \"{}\" code {:#x} data {:#x}",
                    describe(&v.description),
                    v.vendor_fault_code,
                    v.vendor_fault_data
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ReadbackFrame, ReadbackKind::*};

    #[test]
    fn retired_wind_skips_sentinels_and_preserves_last_lane_index() {
        let mut words = [u32::MAX; 768 * 4];
        let decode = |data: &[u32]| unsafe { super::decode_retired_wind(data.as_ptr(), data.len()) };
        assert!(decode(&words).is_empty());
        words[767 * 4..].copy_from_slice(&[13, 513, 1, 2]);
        assert_eq!(decode(&words), ["wind_lane index=767 v73=13 v15=513 v71=1 progress=2"]);
        assert!(decode(&words[..words.len() - 1]).is_empty());
    }

    #[test]
    fn wind_lanes_keep_partial_stores_separate_from_copies() {
        assert_eq!(WindLanes.rows(256 * 4).count(), 256);
        assert!(!WindLanes.is_copy());
        assert_eq!(super::wind_lane(0, &[u32::MAX; 4]), None);
        assert_eq!(super::wind_lane(0, &[1, 2, 3]), None);
        let row = [16, 0x1234, 52, u32::MAX];
        assert_eq!(
            super::wind_lane(255, &row).as_deref(),
            Some("wind_lane index=255 v73=16 v15=4660 v71=52 progress=4294967295")
        );
        let mut frame = ReadbackFrame::default();
        assert!(!frame.observe(WindLanes, &row));
        assert_eq!((frame.rows, frame.copied_groups, frame.copied_packets), (0, 0, 0));
        assert_eq!(frame.max_groups, [0; 3]);
    }

    #[test]
    fn completion_requires_exact_fill_and_never_changes_copy_counts() {
        let mut frame = ReadbackFrame::default();
        for word in [u32::MAX, 0, 0xC057_6681] {
            assert!(!frame.observe(CasterCompletion, &[word]));
        }
        assert!(frame.observe(CasterCompletion, &[0xC057_6682]));
        assert_eq!((frame.completed, frame.completion_checks), (1, 4));
        assert_eq!((frame.rows, frame.copied_groups, frame.copied_packets), (0, 0, 0));
        assert_eq!(frame.max_groups, [0; 3]);
    }

    #[test]
    fn readback_packet_words_cannot_change_indirect_group_maxima() {
        let mut frame = ReadbackFrame::default();
        assert!(frame.observe(CasterGroups, &[6, 1, 2]));
        assert!(frame.observe(TreePacket, &[u32::MAX, 0, 0, 0]));
        assert!(frame.observe(TreePacket, &[0, 0xD1EC_7000, u32::MAX, 3]));
        assert!(frame.observe(CasterGroups, &[1, 4, 1]));
        assert_eq!(frame.max_groups, [6, 4, 2]);
        assert_eq!((frame.rows, frame.copied_groups, frame.copied_packets), (4, 2, 2));
    }

    #[test]
    fn readback_direct_and_pending_rows_do_not_count_as_gpu_copies() {
        let mut frame = ReadbackFrame::default();
        assert!(!frame.observe(CasterGroups, &[99, 0xD1EC_7000, u32::MAX]));
        assert!(!frame.observe(CasterGroups, &[u32::MAX; 3]));
        assert!(!frame.observe(TreePacket, &[u32::MAX; 4]));
        assert_eq!((frame.rows, frame.copied_groups, frame.copied_packets), (3, 0, 0));
        assert_eq!(frame.max_groups, [0; 3]);
    }

    #[test]
    fn readback_rows_stop_at_the_last_mapped_word() {
        assert_eq!(CasterGroups.rows(6).collect::<Vec<_>>(), [0..3, 3..6]);
        assert_eq!(TreePacket.rows(0).count(), 0);
        for n in 1..=4 {
            assert_eq!(TreePacket.rows(n).collect::<Vec<_>>(), [0..n]);
            assert_eq!(TreePacket.rows(4 + n).collect::<Vec<_>>(), [0..4, 4..4 + n]);
        }
    }
}
