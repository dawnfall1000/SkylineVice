//! Title PCM witness (diagnostic only, round 26 package s13).
//!
//! Off unless `SKYLINEVICE_TRACE_WITNESS=1`; the normal path then pays one relaxed load.
//! When on, it answers "is the title producing sound" without a debugger, using the
//! `R25W pkg=g13 site=<ELF VA> tag=<name> src=native k=v ...` line format that
//! `tools/boot/r25_witness_parse.py` joins by `(pkg, site)`.
//!
//! Three observation points, none of which changes a decision or a sample:
//! * `audio-port` (site 08387811, the title's `sceAudioOut2ContextAdvance` call): the
//!   provider's mixer reports every captured port's PCM through
//!   [`skylinevice_audio_out2_witness_port`] (patch `audio-out2-port-witness-anyps5.patch`).
//!   The peak is taken over the grain exactly as the mixer will read it, raw and after the
//!   port volume, so a nonzero raw peak with zero volume is told apart from silent PCM.
//! * `audio-legacy` (site 08D5719C, legacy `sceAudioOutOutput`): same per-port peak for
//!   the legacy push in [`crate::startup_audioout_adapter`].
//! * `audio-mix` (site 04157D8D, `sceAudioOut2ContextPush`): the final main mix handed to SDL3
//!   by the refill callback, with callback, frame and nonzero-frame counts.
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

const PKG: &str = "g13";
const SITE_ADVANCE: u32 = 0x0838_7811;
const SITE_LEGACY: u32 = 0x08D5_719C;
const SITE_PUSH: u32 = 0x0415_7D8D;
const MAX_PORTS: usize = 256;
/// A per-port progress line is printed on the first grain, the first nonzero grain, and then
/// every this many grains of that port.
const PORT_REPORT_EVERY: u64 = 512;
/// The aggregate line is printed every this many port observations and mix callbacks.
const SUMMARY_EVERY: u64 = 4096;

static STATE: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 off, 2 on

/// True when `SKYLINEVICE_TRACE_WITNESS=1` (read once).
#[inline]
pub fn enabled() -> bool {
    match STATE.load(Ordering::Relaxed) {
        2 => true,
        1 => false,
        _ => {
            let on = std::env::var_os("SKYLINEVICE_TRACE_WITNESS").is_some_and(|v| v == "1");
            STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
    }
}

#[derive(Clone, Copy, Default)]
struct PortStat {
    grains: u64,
    nonzero_grains: u64,
    peak_bits: u32,
    first_nonzero_grain: u64,
    volume_zero_grains: u64,
}

struct Table {
    ports: [PortStat; MAX_PORTS],
    legacy: [PortStat; 64],
}

static TABLE: Mutex<Table> = Mutex::new(Table {
    ports: [PortStat { grains: 0, nonzero_grains: 0, peak_bits: 0, first_nonzero_grain: 0, volume_zero_grains: 0 }; MAX_PORTS],
    legacy: [PortStat { grains: 0, nonzero_grains: 0, peak_bits: 0, first_nonzero_grain: 0, volume_zero_grains: 0 }; 64],
});
static OBSERVATIONS: AtomicU64 = AtomicU64::new(0);
static MIX_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static MIX_FRAMES: AtomicU64 = AtomicU64::new(0);
static MIX_NONZERO_CALLBACKS: AtomicU64 = AtomicU64::new(0);
static MIX_PEAK_BITS: AtomicU64 = AtomicU64::new(0);

fn emit(site: u32, tag: &str, fields: std::fmt::Arguments<'_>) {
    let line = format!("R25W pkg={PKG} site={site:08X} tag={tag} src=native {fields}\n");
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// Largest finite magnitude of `samples` (interleaved `channels` wide) after multiplying
/// each channel by `volume`, and the same without volume. Non-finite samples are counted.
pub(crate) fn peaks<F: Fn(usize) -> f32>(
    count: usize,
    channels: usize,
    volume: &[f32],
    sample: F,
) -> (f32, f32, usize) {
    let (mut raw, mut scaled, mut nonfinite) = (0.0_f32, 0.0_f32, 0);
    for index in 0..count {
        let value = sample(index);
        if !value.is_finite() {
            nonfinite += 1;
            continue;
        }
        let magnitude = value.abs();
        raw = raw.max(magnitude);
        let gain = volume.get(index % channels.max(1)).copied().unwrap_or(1.0);
        scaled = scaled.max((magnitude * gain).abs());
    }
    (raw, scaled, nonfinite)
}

fn observe(stat: &mut PortStat, raw: f32, scaled: f32) -> (bool, bool) {
    stat.grains += 1;
    let first = stat.grains == 1;
    let mut first_nonzero = false;
    if raw > 0.0 {
        if stat.nonzero_grains == 0 {
            stat.first_nonzero_grain = stat.grains;
            first_nonzero = true;
        }
        stat.nonzero_grains += 1;
        stat.peak_bits = stat.peak_bits.max(raw.to_bits()); // positive floats order as bits
    }
    if raw > 0.0 && scaled == 0.0 {
        stat.volume_zero_grains += 1;
    }
    (first || first_nonzero || stat.grains % PORT_REPORT_EVERY == 0, first_nonzero)
}

fn summary(site: u32) {
    let (mut ports, mut nonzero_ports, mut grains, mut nonzero) = (0u32, 0u32, 0u64, 0u64);
    let mut peak = 0u32;
    if let Ok(table) = TABLE.lock() {
        for stat in table.ports.iter().chain(table.legacy.iter()).filter(|s| s.grains != 0) {
            ports += 1;
            nonzero_ports += u32::from(stat.nonzero_grains != 0);
            grains += stat.grains;
            nonzero += stat.nonzero_grains;
            peak = peak.max(stat.peak_bits);
        }
    }
    emit(
        site,
        "audio-summary",
        format_args!(
            "ports={ports} ports_nonzero={nonzero_ports} grains={grains} grains_nonzero={nonzero} port_peak={:e} mix_callbacks={} mix_nonzero_callbacks={} mix_frames={} mix_peak={:e}",
            f32::from_bits(peak),
            MIX_CALLBACKS.load(Ordering::Relaxed),
            MIX_NONZERO_CALLBACKS.load(Ordering::Relaxed),
            MIX_FRAMES.load(Ordering::Relaxed),
            f64::from_bits(MIX_PEAK_BITS.load(Ordering::Relaxed)),
        ),
    );
}

fn tick(site: u32) {
    if OBSERVATIONS.fetch_add(1, Ordering::Relaxed) % SUMMARY_EVERY == SUMMARY_EVERY - 1 {
        summary(site);
    }
}

/// Provider boundary: one call per captured AudioOut2 port per mixed grain, with the host
/// pointer the mixer is about to read (`frames * channels` samples) and the port volume
/// (`channels` floats). `int16` is 1 for signed 16-bit PCM. Nothing is written.
///
/// # Safety
/// `data` must point at `frames * channels` samples of the stated type and `volume` at
/// `channels` floats, both readable for the duration of the call (the mixer guarantees it).
pub unsafe extern "C" fn skylinevice_audio_out2_witness_port(
    port: u32,
    port_type: u32,
    channels: u32,
    int16: u32,
    frames: u32,
    data: *const std::ffi::c_void,
    volume: *const f32,
) {
    if !enabled() || data.is_null() || channels == 0 || channels > 12 || frames == 0 || frames > 65_536 {
        return;
    }
    let channels = channels as usize;
    let count = frames as usize * channels;
    let volume: &[f32] =
        if volume.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(volume, channels) } };
    let (raw, scaled, nonfinite) = if int16 != 0 {
        let pcm = unsafe { std::slice::from_raw_parts(data.cast::<i16>(), count) };
        peaks(count, channels, volume, |i| f32::from(pcm[i]) / 32768.0)
    } else {
        let pcm = unsafe { std::slice::from_raw_parts(data.cast::<f32>(), count) };
        peaks(count, channels, volume, |i| pcm[i])
    };
    let slot = (port as usize).min(MAX_PORTS - 1);
    let (report, first_nonzero, stat) = {
        let Ok(mut table) = TABLE.lock() else { return };
        let stat = &mut table.ports[slot];
        let (report, first_nonzero) = observe(stat, raw, scaled);
        (report, first_nonzero, *stat)
    };
    if report {
        emit(
            SITE_ADVANCE,
            "audio-port",
            format_args!(
                "port={port} type=0x{port_type:x} ch={channels} int16={int16} frames={frames} grain_peak={raw:e} grain_peak_after_volume={scaled:e} nonfinite={nonfinite} vol0={:e} grains={} nonzero_grains={} first_nonzero_grain={} port_peak={:e} volume_muted_grains={} first_nonzero={}",
                volume.first().copied().unwrap_or(f32::NAN),
                stat.grains,
                stat.nonzero_grains,
                stat.first_nonzero_grain,
                f32::from_bits(stat.peak_bits),
                stat.volume_zero_grains,
                u8::from(first_nonzero),
            ),
        );
    }
    tick(SITE_ADVANCE);
}

/// Legacy `sceAudioOutOutput` PCM handed to an SDL3 port.
pub(crate) fn legacy_put(id: u32, channels: u32, float: bool, pcm: &[u8]) {
    if !enabled() {
        return;
    }
    let level = crate::startup_audioout_adapter::peak(pcm, float).unwrap_or(f32::NAN);
    let slot = (id as usize).min(63);
    let (report, first_nonzero, stat) = {
        let Ok(mut table) = TABLE.lock() else { return };
        let stat = &mut table.legacy[slot];
        let (report, first_nonzero) = observe(stat, if level.is_finite() { level } else { 0.0 }, level);
        (report, first_nonzero, *stat)
    };
    if report {
        emit(
            SITE_LEGACY,
            "audio-legacy",
            format_args!(
                "port={id} ch={channels} float={} bytes={} grain_peak={level:e} grains={} nonzero_grains={} first_nonzero_grain={} port_peak={:e} first_nonzero={}",
                u8::from(float),
                pcm.len(),
                stat.grains,
                stat.nonzero_grains,
                stat.first_nonzero_grain,
                f32::from_bits(stat.peak_bits),
                u8::from(first_nonzero),
            ),
        );
    }
    tick(SITE_LEGACY);
}

/// Final main mix (interleaved stereo f32) queued to SDL3 by one refill callback.
pub(crate) fn main_mix(samples: &[f32]) {
    if !enabled() {
        return;
    }
    let peak = samples.iter().filter(|s| s.is_finite()).fold(0.0_f32, |p, s| p.max(s.abs()));
    let callbacks = MIX_CALLBACKS.fetch_add(1, Ordering::Relaxed);
    MIX_FRAMES.fetch_add(samples.len() as u64 / 2, Ordering::Relaxed);
    let was_zero = MIX_PEAK_BITS.load(Ordering::Relaxed) == 0;
    if peak > 0.0 {
        MIX_NONZERO_CALLBACKS.fetch_add(1, Ordering::Relaxed);
        let _ = MIX_PEAK_BITS.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
            (f64::from(peak) > f64::from_bits(old)).then(|| f64::from(peak).to_bits())
        });
        if was_zero {
            emit(
                SITE_PUSH,
                "audio-mix",
                format_args!("first_nonzero=1 callback={callbacks} frames={} peak={peak:e}", samples.len() / 2),
            );
        }
    } else if callbacks == 0 {
        emit(SITE_PUSH, "audio-mix", format_args!("first_callback=1 frames={} peak=0", samples.len() / 2));
    }
    tick(SITE_PUSH);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_apply_volume_per_channel_and_skip_nonfinite() {
        let pcm = [0.5_f32, -0.25, f32::NAN, 1.0];
        let (raw, scaled, bad) = peaks(4, 2, &[1.0, 0.0], |i| pcm[i]);
        assert_eq!(raw, 1.0); // the 1.0 sample is on the muted channel: raw counts it, scaled does not
        assert_eq!(scaled, 0.5);
        assert_eq!(bad, 1);
        let (raw, scaled, _) = peaks(2, 2, &[0.0, 0.0], |i| pcm[i]);
        assert_eq!((raw, scaled), (0.5, 0.0));
        assert_eq!(peaks(0, 2, &[], |_| 1.0), (0.0, 0.0, 0));
    }

    #[test]
    fn observe_reports_first_nonzero_once_and_counts_muted_grains() {
        let mut stat = PortStat::default();
        assert_eq!(observe(&mut stat, 0.0, 0.0), (true, false));
        assert_eq!(observe(&mut stat, 0.0, 0.0), (false, false));
        assert_eq!(observe(&mut stat, 0.25, 0.0), (true, true));
        assert_eq!(observe(&mut stat, 0.5, 0.5), (false, false));
        assert_eq!(stat.first_nonzero_grain, 3);
        assert_eq!(stat.nonzero_grains, 2);
        assert_eq!(stat.volume_zero_grains, 1);
        assert_eq!(f32::from_bits(stat.peak_bits), 0.5);
    }
}
