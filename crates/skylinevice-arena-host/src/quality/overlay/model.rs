//! Overlay data model: host-supplied statistics and frame timing. Settings live in `options`.
//!
//! Plain data: nothing here touches Vulkan, SDL or egui, so it can be unit tested.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Present mode as the swapchain was created with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentMode {
    #[default]
    Unknown,
    Fifo,
    FifoRelaxed,
    Mailbox,
    Immediate,
}

impl PresentMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Fifo => "FIFO",
            Self::FifoRelaxed => "FIFO relaxed",
            Self::Mailbox => "Mailbox",
            Self::Immediate => "Immediate",
        }
    }
}

/// What the host knows about the swapchain.
#[derive(Clone, Debug, Default)]
pub struct PresentInfo {
    pub mode: PresentMode,
    pub width: u32,
    pub height: u32,
    pub image_count: u32,
    /// Human readable format, e.g. `B8G8R8A8_UNORM`.
    pub format: String,
    /// Refresh rate in Hz when known, else 0.
    pub refresh_hz: f32,
}

/// Startup progress: pending startup-group jobs and the last native producer hit.
#[derive(Clone, Debug, Default)]
pub struct StartupProgress {
    pub pending_jobs: u32,
    pub total_jobs: u32,
    /// Name of the most recent native engine producer that fired, e.g. `startup_bloom`.
    pub last_native_producer: String,
    /// Number of distinct native producers hit so far.
    pub native_producers_hit: u32,
    /// True once the title reports startup as finished.
    pub complete: bool,
}

/// Native resource accounting for one owner (subsystem).
#[derive(Clone, Debug, Default)]
pub struct OwnerResources {
    pub owner: String,
    pub count: u64,
    pub bytes: u64,
}

/// Native world streaming hooks. All fields are totals or gauges from the streaming producer.
#[derive(Clone, Debug, Default)]
pub struct StreamingStats {
    pub pending_requests: u32,
    pub inflight_requests: u32,
    pub bytes_read_total: u64,
    pub bytes_uploaded_total: u64,
    /// p99 first-use delay in milliseconds over the producer's window, if measured.
    pub p99_first_use_ms: Option<f32>,
    pub missed_deadlines: u64,
}

/// Snapshot handed to [`super::Overlay::update_stats`]. Owned so the host can build it on any
/// cadence (2 Hz is plenty) and only when [`super::Overlay::wants_stats`] says so.
#[derive(Clone, Debug, Default)]
pub struct HostStats {
    pub present: PresentInfo,
    pub startup: Option<StartupProgress>,
    pub resources: Vec<OwnerResources>,
    pub streaming: Option<StreamingStats>,
    /// Optional free-form lines (key, value) shown under "Other".
    pub extra: Vec<(String, String)>,
}

/// Number of frames kept for the frame graph.
pub const HISTORY: usize = 240;

/// Rolling frame timing: FPS, CPU and GPU frame time.
///
/// CPU frame time is the span between [`Timing::frame_begin`] and [`Timing::frame_cpu_done`];
/// the frame interval (FPS) is begin-to-begin. GPU time arrives later through
/// [`Timing::push_gpu`] once the timestamp query of that frame retired.
pub struct Timing {
    last_begin: Option<Instant>,
    begin: Option<Instant>,
    window_start: Instant,
    window_frames: u32,
    window_cpu: f64,
    window_cpu_frames: u32,
    window_gpu: f64,
    window_gpu_frames: u32,
    window_worst: f32,
    pub fps: Option<f32>,
    pub frame_ms: Option<f32>,
    pub cpu_ms: Option<f32>,
    pub gpu_ms: Option<f32>,
    pub worst_ms: Option<f32>,
    pub interval_history: VecDeque<f32>,
    pub gpu_history: VecDeque<f32>,
    /// Bumped whenever the rolling numbers above change (about twice a second).
    pub revision: u64,
}

impl Timing {
    pub fn new(now: Instant) -> Self {
        Self {
            last_begin: None,
            begin: None,
            window_start: now,
            window_frames: 0,
            window_cpu: 0.0,
            window_cpu_frames: 0,
            window_gpu: 0.0,
            window_gpu_frames: 0,
            window_worst: 0.0,
            fps: None,
            frame_ms: None,
            cpu_ms: None,
            gpu_ms: None,
            worst_ms: None,
            interval_history: VecDeque::with_capacity(HISTORY),
            gpu_history: VecDeque::with_capacity(HISTORY),
            revision: 0,
        }
    }

    pub fn frame_begin(&mut self, now: Instant) {
        if let Some(last) = self.last_begin {
            let ms = now.duration_since(last).as_secs_f32() * 1000.0;
            push_capped(&mut self.interval_history, ms);
            self.window_frames += 1;
            self.window_worst = self.window_worst.max(ms);
        }
        self.last_begin = Some(now);
        self.begin = Some(now);
        self.roll(now);
    }

    pub fn frame_cpu_done(&mut self, now: Instant) {
        if let Some(begin) = self.begin.take() {
            self.window_cpu += now.duration_since(begin).as_secs_f64() * 1000.0;
            self.window_cpu_frames += 1;
        }
    }

    pub fn push_gpu(&mut self, ms: f32) {
        if ms.is_finite() && ms >= 0.0 {
            push_capped(&mut self.gpu_history, ms);
            self.window_gpu += f64::from(ms);
            self.window_gpu_frames += 1;
        }
    }

    fn roll(&mut self, now: Instant) {
        let elapsed = now.duration_since(self.window_start);
        if elapsed < Duration::from_millis(500) {
            return;
        }
        let secs = elapsed.as_secs_f32();
        if self.window_frames > 0 {
            self.fps = Some(self.window_frames as f32 / secs);
            self.frame_ms = Some(secs * 1000.0 / self.window_frames as f32);
            self.worst_ms = Some(self.window_worst);
        }
        self.cpu_ms = (self.window_cpu_frames > 0)
            .then(|| (self.window_cpu / f64::from(self.window_cpu_frames)) as f32);
        self.gpu_ms = (self.window_gpu_frames > 0)
            .then(|| (self.window_gpu / f64::from(self.window_gpu_frames)) as f32);
        self.window_start = now;
        self.window_frames = 0;
        self.window_cpu = 0.0;
        self.window_cpu_frames = 0;
        self.window_gpu = 0.0;
        self.window_gpu_frames = 0;
        self.window_worst = 0.0;
        self.revision += 1;
    }

    /// 1% low FPS over the retained history (the mean of the slowest 1% of frames).
    pub fn one_percent_low_fps(&self) -> Option<f32> {
        if self.interval_history.len() < 20 {
            return None;
        }
        let mut sorted: Vec<f32> = self.interval_history.iter().copied().collect();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let n = (sorted.len() / 100).max(1);
        let mean = sorted[..n].iter().sum::<f32>() / n as f32;
        (mean > 0.0).then(|| 1000.0 / mean)
    }
}

fn push_capped(queue: &mut VecDeque<f32>, value: f32) {
    if queue.len() == HISTORY {
        queue.pop_front();
    }
    queue.push_back(value);
}

/// Human readable byte size.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MiB");
    }
}
