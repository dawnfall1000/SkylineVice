use std::fs::File;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crossbeam_queue::ArrayQueue;

use crate::{PORTS, SvPadState, script::Script};

// A reader does not wait on a writer interrupted halfway through an update:
// the single SDL writer fills the inactive bank before flipping the index.
// A sequence recheck detects reuse of the bank during the read. The fields
// are atomic even on the failed attempt; no non-atomic seqlock data races.
struct Snapshot {
    seq: AtomicU64,
    banks: [[AtomicU64; 10]; 2],
}

impl Snapshot {
    const fn new() -> Self {
        const WORDS: [u64; 10] = encode(SvPadState::NEUTRAL);
        const BANK: [AtomicU64; 10] = [
            AtomicU64::new(WORDS[0]),
            AtomicU64::new(WORDS[1]),
            AtomicU64::new(WORDS[2]),
            AtomicU64::new(WORDS[3]),
            AtomicU64::new(WORDS[4]),
            AtomicU64::new(WORDS[5]),
            AtomicU64::new(WORDS[6]),
            AtomicU64::new(WORDS[7]),
            AtomicU64::new(WORDS[8]),
            AtomicU64::new(WORDS[9]),
        ];
        Self {
            seq: AtomicU64::new(0),
            banks: [BANK, BANK],
        }
    }

    fn write(&self, value: SvPadState) {
        let next = self.seq.load(SeqCst).wrapping_add(1);
        for (word, value) in self.banks[(next & 1) as usize].iter().zip(encode(value)) {
            word.store(value, SeqCst);
        }
        self.seq.store(next, SeqCst);
    }

    fn read(&self) -> SvPadState {
        loop {
            let start = self.seq.load(SeqCst);
            let bank = &self.banks[(start & 1) as usize];
            let words = std::array::from_fn(|i| bank[i].load(SeqCst));
            if self.seq.load(SeqCst) == start {
                return decode(words);
            }
        }
    }
}

const fn pair(a: f32, b: f32) -> u64 {
    (a.to_bits() as u64) | ((b.to_bits() as u64) << 32)
}
fn split(bits: u64) -> [f32; 2] {
    [
        f32::from_bits(bits as u32),
        f32::from_bits((bits >> 32) as u32),
    ]
}

const fn encode(s: SvPadState) -> [u64; 10] {
    [
        s.buttons as u64
            | ((s.connected as u64) << 32)
            | ((s.device_class as u64) << 40)
            | ((s.touch_count as u64) << 48),
        s.connect_generation,
        s.timestamp_us,
        u64::from_le_bytes([s.lx, s.ly, s.rx, s.ry, s.l2, s.r2, 0, 0]),
        (s.touch_x[0] as u64)
            | ((s.touch_x[1] as u64) << 16)
            | ((s.touch_y[0] as u64) << 32)
            | ((s.touch_y[1] as u64) << 48),
        pair(s.accel[0], s.accel[1]),
        pair(s.accel[2], s.gyro[0]),
        pair(s.gyro[1], s.gyro[2]),
        pair(s.orientation[0], s.orientation[1]),
        pair(s.orientation[2], s.orientation[3]),
    ]
}

fn decode([meta, generation, timestamp, axes, touch, a, b, c, d, e]: [u64; 10]) -> SvPadState {
    let [lx, ly, rx, ry, l2, r2, ..] = axes.to_le_bytes();
    let [ax, ay] = split(a);
    let [az, gx] = split(b);
    let [gy, gz] = split(c);
    let [ox, oy] = split(d);
    let [oz, ow] = split(e);
    SvPadState {
        version: 1,
        connected: (meta >> 32) as u8 as u32,
        connect_generation: generation,
        timestamp_us: timestamp,
        buttons: meta as u32,
        lx,
        ly,
        rx,
        ry,
        l2,
        r2,
        device_class: (meta >> 40) as u8,
        touch_count: (meta >> 48) as u8,
        touch_x: [touch as u16, (touch >> 16) as u16],
        touch_y: [(touch >> 32) as u16, (touch >> 48) as u16],
        accel: [ax, ay, az],
        gyro: [gx, gy, gz],
        orientation: [ox, oy, oz, ow],
    }
}

static RAW: [Snapshot; PORTS] = [const { Snapshot::new() }; PORTS];
static PUBLISHED: [Snapshot; PORTS] = [const { Snapshot::new() }; PORTS];
static CLOCK: OnceLock<Instant> = OnceLock::new();
static SCRIPT: OnceLock<Script> = OnceLock::new();
static FIRST_READ: AtomicU64 = AtomicU64::new(0);
static RECORD_START: AtomicU64 = AtomicU64::new(0);
static OUTPUT: OnceLock<ArrayQueue<Output>> = OnceLock::new();
static RECORD_ENABLED: AtomicBool = AtomicBool::new(false);
static RECORD: Mutex<Option<SyncSender<Sample>>> = Mutex::new(None);
static LOST_SAMPLES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn prepare(script: Option<Script>) {
    CLOCK.get_or_init(Instant::now);
    crate::guest::prepare();
    OUTPUT.get_or_init(|| ArrayQueue::new(256));
    if let Some(script) = script {
        let _ = SCRIPT.set(script);
    }
}

pub(crate) fn clock_us() -> u64 {
    CLOCK
        .get()
        .map_or(0, |time| 1 + time.elapsed().as_micros() as u64)
}

pub(crate) fn publish(port: usize, raw: SvPadState, state: SvPadState) {
    RAW[port].write(raw);
    PUBLISHED[port].write(state);
}

/// Snapshot before remap, keyboard/mouse merge, or script injection.
pub fn read_raw(port: i32) -> Option<SvPadState> {
    RAW.get(port as usize).map(Snapshot::read)
}

static CAPTURED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn set_captured(captured: bool) {
    CAPTURED.store(captured, std::sync::atomic::Ordering::Release);
}

pub(crate) fn neutral_controls(pad: SvPadState) -> SvPadState {
    SvPadState {
        connected: pad.connected,
        device_class: pad.device_class,
        connect_generation: pad.connect_generation,
        timestamp_us: pad.timestamp_us,
        ..SvPadState::NEUTRAL
    }
}

pub(crate) fn peek(port: i32) -> Option<SvPadState> {
    PUBLISHED.get(port as usize).map(Snapshot::read)
}

pub(crate) fn controls_captured() -> bool {
    CAPTURED.load(std::sync::atomic::Ordering::Acquire) || sv_input_remap::global_is_open()
}

fn read_elapsed_ms(epoch: &AtomicU64, now: u64) -> u64 {
    let start = epoch.compare_exchange(0, now, SeqCst, SeqCst).err().unwrap_or(now);
    now.saturating_sub(start) / 1000
}

pub fn read(port: i32) -> Option<SvPadState> {
    let mut pad = peek(port)?;
    let captured = controls_captured();
    if captured {
        pad = neutral_controls(pad); // includes replay/script input
    }
    let recording = port == 0 && RECORD_ENABLED.load(SeqCst);
    let script = (!captured && port == 0).then(|| SCRIPT.get()).flatten();
    if recording || script.is_some() {
        let now = clock_us();
        if let Some(script) = script {
            script.apply(read_elapsed_ms(&FIRST_READ, now), &mut pad);
        }
        if recording {
            // File I/O is never on a guest reader or the SDL pump. Only the
            // optional diagnostic path takes this lock; it is not held for I/O.
            let sender = RECORD.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(sender) = sender.as_ref() {
                let sample = Sample {
                    ms: read_elapsed_ms(&RECORD_START, now),
                    state: RecordedState::from(pad),
                };
                if matches!(sender.try_send(sample), Err(TrySendError::Full(_))) {
                    LOST_SAMPLES.fetch_add(1, SeqCst);
                }
            }
        }
    }
    Some(pad)
}

pub(crate) fn port_logged_in(port: i32) -> bool {
    port == 0 || peek(port).is_some_and(|p| p.connected != 0)
}

/// The executing base's player ID for a logged-in native port, or -1.
pub fn user_for_port(port: i32) -> i32 {
    crate::guest::configured_user_for_port(port)
        .filter(|_| port_logged_in(port))
        .unwrap_or(-1)
}

pub const EFFECT_SIZE: usize = 47;

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Vibration(u8, u8),
    Lightbar(u8, u8, u8),
    Trigger([u8; EFFECT_SIZE]),
}

pub(crate) struct Output {
    pub port: usize,
    pub generation: u64,
    pub command: Command,
}

pub(crate) fn next_output() -> Option<Output> {
    OUTPUT.get()?.pop()
}

fn submit(port: i32, trigger_only: bool, command: impl FnOnce() -> Option<Command>) -> i32 {
    let Some(state) = RAW.get(port as usize).map(Snapshot::read) else {
        return -1;
    };
    if state.connected == 0 || (trigger_only && state.device_class != 1) {
        return 0;
    }
    let Some(command) = command() else { return -1 };
    let Some(queue) = OUTPUT.get() else { return -1 };
    if queue
        .push(Output {
            port: port as usize,
            generation: state.connect_generation,
            command,
        })
        .is_err()
    {
        -2
    } else {
        0
    }
}

pub fn set_vibration(port: i32, large: u8, small: u8) -> i32 {
    submit(port, false, || Some(Command::Vibration(large, small)))
}

pub fn set_lightbar(port: i32, r: u8, g: u8, b: u8) -> i32 {
    submit(port, false, || Some(Command::Lightbar(r, g, b)))
}

/// The byte buffer is an SDL DualSense effect payload, not a USB/BT report.
/// # Safety
/// When a DualSense is bound and size is 47, non-null `effect` must be readable for 47 bytes.
pub unsafe fn set_trigger_effect(port: i32, effect: *const u8, size: u32) -> i32 {
    submit(port, true, || {
        if effect.is_null() || size as usize != EFFECT_SIZE {
            return None;
        }
        // SAFETY: this is an array of u8; the caller guarantees its read extent.
        Some(Command::Trigger(unsafe {
            effect.cast::<[u8; EFFECT_SIZE]>().read()
        }))
    })
}

#[derive(PartialEq, Eq, Clone, Copy)]
struct RecordedState {
    buttons: u32,
    axes: [u8; 6],
}
impl From<SvPadState> for RecordedState {
    fn from(s: SvPadState) -> Self {
        Self {
            buttons: s.buttons,
            axes: [s.lx, s.ly, s.rx, s.ry, s.l2, s.r2],
        }
    }
}
struct Sample {
    ms: u64,
    state: RecordedState,
}

pub(crate) struct Recorder<W = File> {
    writer: W,
    last: Option<Sample>,
}

pub(crate) struct Recording(Option<JoinHandle<()>>);

impl Recording {
    pub(crate) fn open(path: &std::path::Path) -> io::Result<Self> {
        let mut recorder = Recorder::new(File::create(path)?)?;
        let (sender, receiver) = mpsc::sync_channel(16_384);
        let writer = thread::Builder::new().name("sv-pad-record".into()).spawn(move || {
            for sample in receiver {
                if let Err(error) = recorder.write(sample) {
                    eprintln!("SV_INPUT_RECORD: write failed: {error}");
                    break;
                }
                let lost = LOST_SAMPLES.swap(0, SeqCst);
                if lost != 0 {
                    eprintln!("SV_INPUT_RECORD: queue overflow, dropped {lost} reads");
                }
            }
        })?;
        *RECORD.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender);
        RECORD_START.store(0, SeqCst);
        RECORD_ENABLED.store(true, SeqCst);
        Ok(Self(Some(writer)))
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        RECORD_ENABLED.store(false, SeqCst);
        // Disconnect the channel first so the writer finishes the queued reads.
        RECORD.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(writer) = self.0.take() {
            let _ = writer.join();
        }
    }
}

impl<W: Write> Recorder<W> {
    fn new(mut writer: W) -> io::Result<Self> {
        writer.write_all(b"APS5_PAD_RECORDING 1\n")?;
        Ok(Self { writer, last: None })
    }

    fn write(&mut self, mut sample: Sample) -> io::Result<()> {
        if let Some(last) = &self.last {
            if last.state == sample.state {
                return Ok(());
            }
            // Concurrent readers can enqueue out of clock order.
            sample.ms = sample.ms.max(last.ms);
        }
        let [lx, ly, rx, ry, l2, r2] = sample.state.axes;
        writeln!(
            self.writer,
            "{} {:x} {lx} {ly} {rx} {ry} {l2} {r2}",
            sample.ms, sample.state.buttons
        )?;
        self.last = Some(sample);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_read_never_tears_during_publication() {
        let snapshot = Snapshot::new();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for i in 1..=20_000u64 {
                    snapshot.write(SvPadState {
                        connected: 1,
                        connect_generation: i,
                        timestamp_us: i,
                        buttons: i as u32,
                        touch_x: [i as u16; 2],
                        orientation: [i as f32; 4],
                        ..SvPadState::NEUTRAL
                    });
                }
            });
            for _ in 0..20_000 {
                let state = snapshot.read();
                if state.connected != 0 {
                    let i = state.connect_generation;
                    assert_eq!(state.timestamp_us, i);
                    assert_eq!(state.buttons, i as u32);
                    assert_eq!(state.touch_x, [i as u16; 2]);
                    assert_eq!(state.orientation, [i as f32; 4]);
                }
            }
        });
    }

    #[test]
    fn recording_matches_aps5_format_and_deduplicates() {
        let mut recorder = Recorder::new(Vec::new()).unwrap();
        let state = RecordedState::from(SvPadState::NEUTRAL);
        recorder.write(Sample { ms: 0, state }).unwrap();
        recorder.write(Sample { ms: 1, state }).unwrap();
        recorder
            .write(Sample {
                ms: 250,
                state: RecordedState {
                    buttons: 0x4000,
                    ..state
                },
            })
            .unwrap();
        assert_eq!(
            recorder.writer,
            b"APS5_PAD_RECORDING 1\n0 0 128 128 128 128 0 0\n250 4000 128 128 128 128 0 0\n"
        );
    }
}
