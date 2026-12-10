//! `RT-DBG`, the arena side (docs/engine/vulkan-rt/design.md section 5, step b2): arms the
//! diagnostic trace, places the debug stage, and turns executed captures into PNG files.
//!
//! Enable: `SKYLINEVICE_RT_DEBUG_TRACE=1` (with `SKYLINEVICE_NATIVE_JOBS=1`, which the native
//! body of render job 37/78 needs). It also runs the RT stage for any scene record, like
//! `SKYLINEVICE_RT_STAGE=force`. Pictures go to `SKYLINEVICE_RT_DEBUG_TRACE_DIR` (an absolute
//! directory; default `<temp>/skylinevice-rt-debug`) as `rt-debug-<scene frame>.png`, 480x272:
//! one colour per TLAS instance, darker with distance, dark background where rays miss. Each
//! capture also logs its hit counts per instance.
//!
//! Off (the default) nothing here is created: no pipeline, no buffer, no instance, no file.
//! It needs the RT scene owner, so it is also absent when ray tracing was refused.
//!
//! Off the frame path: a capture is traced on the frame's command buffer once every
//! [`CAPTURE_INTERVAL`] scene frames, at most [`MAX_CAPTURES`] times, and one at a time. Its hit
//! buffer is read on the CPU only after the frame owner reports that recording as executed.
//!
//! The debug stage. The TLAS has no engine instances until the engine's instance walk is decoded
//! (design prerequisite B1). While that is so, an armed debug view adds one synthetic instance
//! per producer geometry (`sv_rt::startup_rt_debug_trace::debug_stage`) and looks at them with
//! its own camera. The triangles are the producers'; their placement is not the engine's. Once
//! engine instances exist the stage is not added, and the trace needs the main-view camera
//! instead (not implemented: logged once, no capture).

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context as _, Result, ensure};
use ash::vk;
use sv_frame::FrameGeneration;
use sv_rt::startup_rt_debug_trace::{Camera, DebugTrace, Picture, StageItem, bounds, debug_stage, shade};
use sv_rt::startup_rt_scene::{GeometryKey, TraceScene};
use sv_rt::startup_rt_scene_collect::{OwnedGeometry, Receipt};

use crate::vk_device::DeviceServices;

/// Scene frames between two captures.
const CAPTURE_INTERVAL: u64 = 120;
const MAX_CAPTURES: u32 = 8;

/// The output directory when the debug view is armed.
fn parse_request() -> Result<Option<PathBuf>> {
    if !std::env::var("SKYLINEVICE_RT_DEBUG_TRACE").is_ok_and(|value| value.trim() == "1") {
        return Ok(None);
    }
    let dir = match std::env::var_os("SKYLINEVICE_RT_DEBUG_TRACE_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::temp_dir().join("skylinevice-rt-debug"),
    };
    ensure!(dir.is_absolute(), "SKYLINEVICE_RT_DEBUG_TRACE_DIR must be an absolute directory");
    Ok(Some(dir))
}

fn request() -> Option<&'static PathBuf> {
    static REQUEST: OnceLock<Option<PathBuf>> = OnceLock::new();
    REQUEST
        .get_or_init(|| match parse_request() {
            Ok(Some(dir)) => {
                eprintln!(
                    "SkylineVice RT debug trace: armed (SKYLINEVICE_RT_DEBUG_TRACE=1), pictures go to {}; the RT stage runs for any scene record",
                    dir.display()
                );
                Some(dir)
            }
            Ok(None) => None,
            Err(error) => {
                eprintln!("SkylineVice RT debug trace disabled: {error:#}");
                None
            }
        })
        .as_ref()
}

/// Whether `SKYLINEVICE_RT_DEBUG_TRACE=1` armed the debug view.
pub(crate) fn armed() -> bool {
    request().is_some()
}

struct Capture {
    key: FrameGeneration,
    frame: u64,
    instances: u32,
}

pub(crate) struct DebugView {
    trace: DebugTrace,
    dir: PathBuf,
    capture: Option<Capture>,
    captures: u32,
    next_frame: u64,
    /// A failed record or read turns the view off for the session (logged).
    failed: bool,
}

impl DebugView {
    /// `Ok(None)`: not armed.
    ///
    /// # Safety
    /// `services` is the live renderer device with ray tracing negotiated; the view is dropped
    /// before it, with the device idle.
    pub(crate) unsafe fn create(services: &DeviceServices) -> Result<Option<Self>> {
        let Some(dir) = request() else {
            return Ok(None);
        };
        let caps = services.enabled_shader_features.require_ray_tracing()?;
        let trace = unsafe { DebugTrace::new(&services.owner.instance, services.physical, &services.device, caps) }
            .context("create the RT debug trace")?;
        Ok(Some(Self { trace, dir: dir.clone(), capture: None, captures: 0, next_frame: 0, failed: false }))
    }

    /// The recording whose receipt the next `resolve` needs.
    pub(crate) fn receipt_key(&self) -> Option<FrameGeneration> {
        self.capture.as_ref().map(|capture| capture.key)
    }

    /// Finishes the capture in flight once its recording has executed: reads the hits, writes
    /// the picture and logs the counts. A discarded recording drops the capture.
    pub(crate) fn resolve(&mut self, receipt: &dyn Fn(FrameGeneration) -> Receipt) {
        let Some(capture) = self.capture.as_ref() else {
            return;
        };
        match receipt(capture.key) {
            Receipt::Recording | Receipt::Pending => {}
            Receipt::Aborted => {
                eprintln!(
                    "SkylineVice RT debug trace: the recording of scene frame {} was discarded; no picture for it",
                    capture.frame
                );
                // The next capture is a full interval away, long after any executed prefix.
                self.capture = None;
            }
            Receipt::Retired => {
                let Capture { frame, instances, .. } = self.capture.take().expect("checked above");
                // SAFETY: the recording that wrote the hits has executed, no later capture exists.
                let result = unsafe { self.trace.read_hits() }.and_then(|hits| shade(&hits)).and_then(|picture| {
                    let path = self.dir.join(format!("rt-debug-{frame:06}.png"));
                    write_png(&path, &picture).map(|()| (picture, path))
                });
                match result {
                    Ok((picture, path)) => {
                        self.captures += 1;
                        let stats = &picture.stats;
                        let per_instance: Vec<String> =
                            stats.instances.iter().map(|(id, pixels)| format!("{id}:{pixels}")).collect();
                        eprintln!(
                            "SkylineVice RT debug trace: scene frame {frame}, TLAS instances {instances}, rays {}, hit {} (pixels per instance custom index {}), miss {}, invalid {}, t [{:.3}, {:.3}], wrote {} ({}/{MAX_CAPTURES})",
                            stats.rays,
                            stats.hits,
                            if per_instance.is_empty() { "none".to_owned() } else { per_instance.join(" ") },
                            stats.misses,
                            stats.other,
                            stats.t_min,
                            stats.t_max,
                            path.display(),
                            self.captures,
                        );
                        if self.captures == MAX_CAPTURES {
                            eprintln!("SkylineVice RT debug trace: {MAX_CAPTURES} pictures written; no further capture this session");
                        }
                    }
                    Err(error) => self.fail(&format!("capture of scene frame {frame}: {error:#}")),
                }
            }
        }
    }

    fn fail(&mut self, what: &str) {
        self.failed = true;
        eprintln!("SkylineVice RT debug trace: turned off for this session: {what}");
    }

    /// The synthetic placement and camera for a frame without engine instances; `None` when
    /// engine instances exist (the stage is not mixed into a real scene) or nothing is usable.
    pub(crate) fn stage(&self, engine_instances: usize, geometries: &[std::sync::Arc<OwnedGeometry>]) -> Option<(Vec<StageItem>, Camera)> {
        if self.failed {
            return None;
        }
        if engine_instances != 0 {
            sv_core::startup_guard_log::observe_once("rt debug trace main camera", 0, || {
                "RT debug trace: the scene has engine instances; the debug stage is not added and the main-view camera path is not implemented, so no picture is captured (logged once)".into()
            });
            return None;
        }
        let boxes: Vec<(GeometryKey, [f32; 3], [f32; 3])> = geometries
            .iter()
            .filter_map(|geometry| bounds(&geometry.positions).map(|(low, high)| (geometry.key, low, high)))
            .collect();
        match debug_stage(&boxes) {
            Ok((items, camera)) if !items.is_empty() => {
                sv_core::startup_guard_log::observe_once("rt debug trace stage", 0, || {
                    format!(
                        "RT debug trace: the TLAS has no engine instances (instance walk not decoded, design B1); debug stage adds {} synthetic instance(s), one per producer geometry, each scaled to unit size on a row. Triangles are the producers'; placement and camera are the debug view's (logged once)",
                        items.len()
                    )
                });
                Some((items, camera))
            }
            Ok(_) => None,
            Err(error) => {
                sv_core::startup_guard_log::observe_once("rt debug trace stage error", 0, || format!("RT debug trace: no debug stage: {error:#}"));
                None
            }
        }
    }

    /// Records one capture against the frame's TLAS when one is due.
    ///
    /// # Safety
    /// As `DebugTrace::record`: `command` is the open recording `key` outside a rendering scope,
    /// after the commands that built `scene`; the owner keeps the frame's lease until `key` has
    /// executed and resolves this view before the next capture.
    pub(crate) unsafe fn record(
        &mut self,
        command: vk::CommandBuffer,
        key: FrameGeneration,
        frame: u64,
        scene: TraceScene<'_>,
        instances: u32,
        camera: &Camera,
    ) {
        if self.failed || self.capture.is_some() || self.captures >= MAX_CAPTURES || frame < self.next_frame || instances == 0 {
            return;
        }
        // SAFETY: caller contract; no capture is in flight (checked above).
        match unsafe { self.trace.record(command, scene, camera) } {
            Ok(()) => {
                self.capture = Some(Capture { key, frame, instances });
                self.next_frame = frame + CAPTURE_INTERVAL;
            }
            Err(error) => self.fail(&format!("record in scene frame {frame}: {error:#}")),
        }
    }
}

fn write_png(path: &Path, picture: &Picture) -> Result<()> {
    let dir = path.parent().context("RT debug picture path has no directory")?;
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .with_context(|| format!("create RT debug picture {}", path.display()))?;
    encode_png(file, picture).with_context(|| format!("write RT debug picture {}", path.display()))
}

fn encode_png(file: File, picture: &Picture) -> Result<()> {
    let mut file = BufWriter::new(file);
    let mut encoder = png::Encoder::new(&mut file, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&picture.rgb)?;
    writer.finish()?;
    file.flush()?;
    Ok(())
}
