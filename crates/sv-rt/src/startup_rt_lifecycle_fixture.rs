//! GPU lifecycle fixture for the native RT scene (docs/engine/vulkan-rt/validation.md).
//!
//! Drives the registry the way the arena owner does (`Completion::External`: the fixture keeps
//! each frame's lease until that frame's own fence has signalled) and looks at every frame's
//! TLAS through the `RT-DBG` trace (`DebugTrace`, the `bvh8` ray-query kernel, the descriptor
//! helpers of `startup_rt_bind`). No title is needed.
//!
//! Phase 1, each frame traced and checked from its hit records: static geometry built once and
//! reused, a moving instance, a producer added, a producer removed, an empty scene, a released
//! address coming back with a new generation, a deformed geometry built and then refitted, a
//! large static geometry compacted.
//! Phase 2, 48 frames with up to three submissions in flight and no wait in between: instances
//! move, a deformed geometry changes every frame, a producer comes and goes (evicted on
//! removal), every seventh recording is discarded, idle geometry is evicted.
//!
//! `SKYLINEVICE_RT_FIXTURE_VALIDATION=1` enables `VK_LAYER_KHRONOS_validation` (`=sync` adds
//! synchronization validation); the layer must be discoverable (`VK_ADD_LAYER_PATH`).
//! Errors fail the fixture; all warnings are printed and included in message totals. `SKYLINEVICE_RT_FIXTURE_NEGATIVE=1` is the negative
//! control: leases are dropped at commit and the fixture passes only if the layer reports it. Run:
//! `cargo test -p sv-rt --lib rtx_lifecycle -- --include-ignored --nocapture`.
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]
use crate::startup_rt_debug_trace::{Camera, DebugTrace, HitStats, shade};
use crate::startup_rt_scene::{
    Completion, Deferred, FrameStats, Geometry, GeometryKey, Mutability, Registry, SceneInstance,
    SceneKey,
};
use anyhow::{Context, Result, ensure};
use ash::{Device, Entry, ext, khr, vk};
use std::collections::VecDeque;
use std::ffi::{CStr, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sv_vkcore::vk_device::{
    RAY_TRACING_DISABLED_BY_ENV, RayTracingCaps, RayTracingProbe, RayTracingSupport,
};
use sv_vkcore::vk_upload_ring::{UploadLimits, UploadQueue};

static MESSAGES: AtomicU32 = AtomicU32::new(0);
static ERRORS: AtomicU32 = AtomicU32::new(0);
static FIXTURE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

unsafe extern "system" fn on_message(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _ty: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user: *mut c_void,
) -> vk::Bool32 {
    MESSAGES.fetch_add(1, Ordering::Relaxed);
    if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        ERRORS.fetch_add(1, Ordering::Relaxed);
    }
    // SAFETY: the loader passes a valid callback record for the duration of the call.
    let text = unsafe { data.as_ref() }
        .filter(|data| !data.p_message.is_null())
        .map(|data| {
            unsafe { CStr::from_ptr(data.p_message) }
                .to_string_lossy()
                .into_owned()
        })
        .unwrap_or_default();
    println!("VALIDATION {severity:?}: {text}");
    vk::FALSE
}

const SLOTS: usize = 3;

struct Rig {
    dev: Device,
    queue: vk::Queue,
    commands: [vk::CommandBuffer; SLOTS],
    fences: [vk::Fence; SLOTS],
    /// Serial of the submission each slot's fence belongs to (0: none).
    slot_serial: [u64; SLOTS],
    upload: UploadQueue,
    registry: Registry,
    trace: DebugTrace,
    camera: Camera,
    /// Leases of committed frames, dropped when their own fence has signalled.
    leases: VecDeque<(u64, Arc<dyn Send + Sync>)>,
    serial: u64,
    frame: u64,
    owner: GeometryKey,
    /// Negative control: drop each frame's lease at commit instead of at its fence.
    split: bool,
    require_all: bool,
    drop_leases_early: bool,
    withdraw_before_commit: Option<GeometryKey>,
}

struct Outcome {
    stats: FrameStats,
    deferred: Deferred,
    hits: Option<HitStats>,
}

impl Rig {
    /// Waits for the slot's previous submission and reports it to the registry.
    unsafe fn settle(&mut self, slot: usize) -> Result<()> {
        if self.slot_serial[slot] == 0 {
            return Ok(());
        }
        unsafe {
            self.dev
                .wait_for_fences(&[self.fences[slot]], true, u64::MAX)?;
            self.dev.reset_fences(&[self.fences[slot]])?;
        }
        let done = std::mem::take(&mut self.slot_serial[slot]);
        self.registry.set_completed(done);
        while self
            .leases
            .front()
            .is_some_and(|(serial, _)| *serial <= done)
        {
            self.leases.pop_front();
        }
        Ok(())
    }

    /// One frame: record, optionally trace it, submit (or discard). A traced frame is waited
    /// for before its hits are read; its lease is still kept until the slot is reused.
    unsafe fn run(
        &mut self,
        geometries: &[Geometry<'_>],
        instances: &[SceneInstance],
        capture: bool,
        discard: bool,
    ) -> Result<Outcome> {
        unsafe {
            self.frame += 1;
            let slot = (self.frame as usize) % SLOTS;
            self.settle(slot)?;
            let cmd = self.commands[slot];
            self.dev
                .reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            self.dev.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let key = SceneKey { owner: self.owner, frame: self.frame };
            let stages = vk::PipelineStageFlags2::COMPUTE_SHADER;
            let frame = if self.split {
                let bottoms = if self.require_all {
                    self.registry.record_required_bottoms(key, cmd, &mut self.upload, geometries)?
                } else {
                    self.registry.record_bottoms(key, cmd, &mut self.upload, geometries)?
                };
                let _lease = bottoms.lease();
                ensure!(!self.require_all || bottoms.deferred().geometries.is_empty(), "required geometry deferred");
                self.registry.finish_bottoms(bottoms, cmd, &mut self.upload, instances, stages)?
            } else {
                self.registry.record(key, cmd, &mut self.upload, geometries, instances, stages)?
            };
            if let Some(key) = self.withdraw_before_commit.take() { self.registry.evict(key); }
            let stats = frame.stats();
            let deferred = frame.deferred().clone();
            if capture {
                self.trace.record(cmd, frame.trace(), &self.camera)?;
            }
            if discard {
                // The abandon path: the command buffer is reset first, then the frame's objects
                // (including BLAS built only by this recording) are dropped without a commit.
                self.dev
                    .reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
                drop(frame);
                return Ok(Outcome {
                    stats,
                    deferred,
                    hits: None,
                });
            }
            self.dev.end_command_buffer(cmd)?;
            self.dev.queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default().command_buffer_infos(&[
                    vk::CommandBufferSubmitInfo::default().command_buffer(cmd),
                ])],
                self.fences[slot],
            )?;
            self.serial += 1;
            self.slot_serial[slot] = self.serial;
            let lease = frame.lease();
            self.registry.commit(frame, self.serial);
            if !self.drop_leases_early {
                self.leases.push_back((self.serial, lease));
            }
            let hits = if capture {
                self.dev
                    .wait_for_fences(&[self.fences[slot]], true, u64::MAX)?;
                Some(shade(&self.trace.read_hits()?)?.stats)
            } else {
                None
            };
            Ok(Outcome {
                stats,
                deferred,
                hits,
            })
        }
    }
}

fn unit_box() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let positions = (0..8u32)
        .map(|i| {
            [
                (i & 1) as f32 - 0.5,
                ((i >> 1) & 1) as f32 - 0.5,
                ((i >> 2) & 1) as f32 - 0.5,
            ]
        })
        .collect();
    let triangles = vec![
        [0, 1, 3],
        [0, 3, 2],
        [4, 6, 7],
        [4, 7, 5],
        [0, 4, 5],
        [0, 5, 1],
        [2, 3, 7],
        [2, 7, 6],
        [0, 2, 6],
        [0, 6, 4],
        [1, 5, 7],
        [1, 7, 3],
    ];
    (positions, triangles)
}

/// A unit quad in the XZ plane (it faces the fixture camera, which looks along +Y).
fn unit_quad(y: f32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    (
        vec![
            [-0.5, y, -0.5],
            [0.5, y, -0.5],
            [0.5, y, 0.5],
            [-0.5, y, 0.5],
        ],
        vec![[0, 1, 2], [0, 2, 3]],
    )
}

/// A flat `cells` x `cells` grid in the XZ plane, `size` wide: large enough for compaction.
fn grid(cells: u32, size: f32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let row = cells + 1;
    let at = |i: u32| (i as f32 / cells as f32 - 0.5) * size;
    let positions = (0..row * row)
        .map(|i| [at(i % row), 0.0, at(i / row)])
        .collect();
    let triangles = (0..cells * cells)
        .flat_map(|i| {
            let corner = i / cells * row + i % cells;
            [
                [corner, corner + 1, corner + row + 1],
                [corner, corner + row + 1, corner + row],
            ]
        })
        .collect();
    (positions, triangles)
}

fn geometry<'a>(
    key: GeometryKey,
    revision: u64,
    mesh: &'a (Vec<[f32; 3]>, Vec<[u32; 3]>),
    mutability: Mutability,
) -> Geometry<'a> {
    Geometry {
        key,
        revision,
        positions: &mesh.0,
        triangles: &mesh.1,
        mutability,
        opaque: false,
        material: 0,
        baked: None,
    }
}

fn instance(geometry: GeometryKey, at: [f32; 3], id: u32) -> SceneInstance {
    SceneInstance {
        geometry,
        rows: [
            [1., 0., 0., at[0]],
            [0., 1., 0., at[1]],
            [0., 0., 1., at[2]],
        ],
        id,
        mask: 0xFF,
        flags: vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE,
        material: 0,
    }
}

fn ids(hits: &HitStats) -> Vec<u32> {
    hits.instances.keys().copied().collect()
}

#[test]
#[ignore = "requires an RTX 5080; set SKYLINEVICE_RT_FIXTURE_VALIDATION=1|sync for the validation layer"]
fn rtx_lifecycle() -> Result<()> {
    unsafe { run(false, false) }
}

#[test]
#[ignore = "requires Vulkan RT; run serially with synchronization validation; authored PSR fixture, not title geometry"]
fn rtx_baked_reconstruction() -> Result<()> {
    unsafe { run(true, false) }
}

#[test]
#[ignore = "requires Vulkan RT and synchronization validation"]
fn rtx_split_baked() -> Result<()> {
    unsafe { run(true, true) }
}

#[path = "startup_rt_baked_gpu_fixture.rs"]
mod baked_fixture;

unsafe fn run(baked_only: bool, split: bool) -> Result<()> {
    let _exclusive = FIXTURE_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("RT fixture lock poisoned"))?;
    MESSAGES.store(0, Ordering::Relaxed);
    ERRORS.store(0, Ordering::Relaxed);
    unsafe {
        let validation = std::env::var("SKYLINEVICE_RT_FIXTURE_VALIDATION").ok();
        let validate = validation
            .as_deref()
            .is_some_and(|value| value == "1" || value == "sync");
        let sync = validation.as_deref() == Some("sync");
        ensure!(
            !baked_only || sync,
            "baked fixture requires SKYLINEVICE_RT_FIXTURE_VALIDATION=sync and a discoverable validation layer"
        );
        // Negative control (`SKYLINEVICE_RT_FIXTURE_NEGATIVE=1`, needs validation): the leases
        // are dropped at commit, so objects die under pending command buffers. The fixture then
        // passes only if the validation layer reports it.
        let negative =
            std::env::var("SKYLINEVICE_RT_FIXTURE_NEGATIVE").is_ok_and(|value| value == "1");
        ensure!(
            !negative || validate,
            "the negative control needs SKYLINEVICE_RT_FIXTURE_VALIDATION"
        );
        let entry = Entry::load()?;
        let layers = [c"VK_LAYER_KHRONOS_validation".as_ptr()];
        let mut extensions = vec![ext::debug_utils::NAME.as_ptr()];
        if sync {
            let global = entry.enumerate_instance_extension_properties(None)?;
            let layer = entry
                .enumerate_instance_extension_properties(Some(c"VK_LAYER_KHRONOS_validation"))?;
            ensure!(
                global
                    .iter()
                    .chain(&layer)
                    .any(|p| p.extension_name_as_c_str() == Ok(ext::validation_features::NAME)),
                "VK_EXT_validation_features is unavailable on the loader/validation layer"
            );
            extensions.push(ext::validation_features::NAME.as_ptr());
        }
        let debug_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                    | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(on_message));
        let mut creation_debug = debug_info;
        let enables = [vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION];
        let mut features =
            vk::ValidationFeaturesEXT::default().enabled_validation_features(&enables);
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let mut info = vk::InstanceCreateInfo::default().application_info(&app);
        if validate {
            info = info
                .enabled_layer_names(&layers)
                .enabled_extension_names(&extensions)
                .push_next(&mut creation_debug);
            if sync {
                info = info.push_next(&mut features);
            }
        }
        let inst = entry
            .create_instance(&info, None)
            .context("create instance (is the validation layer discoverable?)")?;
        let messenger = if validate {
            let api = ext::debug_utils::Instance::new(&entry, &inst);
            let handle = api.create_debug_utils_messenger(&debug_info, None)?;
            Some((api, handle))
        } else {
            None
        };
        println!(
            "validation layer: {}",
            if sync {
                "on, with synchronization validation"
            } else if validate {
                "on"
            } else {
                "off"
            }
        );
        let physical = inst
            .enumerate_physical_devices()?
            .into_iter()
            .find(|&p| {
                inst.get_physical_device_properties(p)
                    .device_name_as_c_str()
                    .is_ok_and(|s| s.to_bytes().windows(8).any(|x| x == b"RTX 5080"))
            })
            .context("RTX 5080 unavailable")?;
        let family = inst
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .position(|f| {
                f.queue_flags
                    .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
            })
            .context("no graphics/compute queue")? as u32;
        let mut acc = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut rq = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default()
            .timeline_semaphore(true)
            .buffer_device_address(true);
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .maintenance4(true);
        let names = [
            khr::acceleration_structure::NAME.as_ptr(),
            khr::deferred_host_operations::NAME.as_ptr(),
            khr::ray_query::NAME.as_ptr(),
        ];
        let dev = inst.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .enabled_extension_names(&names)
                .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&[1.0])])
                .push_next(&mut acc)
                .push_next(&mut rq)
                .push_next(&mut v12)
                .push_next(&mut v13),
            None,
        )?;
        let queue = dev.get_device_queue(family, 0);
        let pool = dev.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(family)
                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
            None,
        )?;
        let commands: [vk::CommandBuffer; SLOTS] = dev
            .allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(SLOTS as u32),
            )?
            .try_into()
            .ok()
            .context("command buffer count")?;
        let mut fences = [vk::Fence::null(); SLOTS];
        for fence in &mut fences {
            *fence = dev.create_fence(&vk::FenceCreateInfo::default(), None)?;
        }
        let caps = RayTracingCaps::query(&inst, physical);
        // Capability gating against the real driver: the device layer's negotiation with this
        // device's own answers enables ray tracing, and `SKYLINEVICE_RT=0` refuses it.
        {
            let extensions = inst.enumerate_device_extension_properties(physical)?;
            let supports = |name: &CStr| {
                extensions
                    .iter()
                    .any(|e| e.extension_name_as_c_str() == Ok(name))
            };
            let mut acc = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
            let mut rq = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
            let mut query = vk::PhysicalDeviceFeatures2::default()
                .push_next(&mut acc)
                .push_next(&mut rq)
                .push_next(&mut v12);
            inst.get_physical_device_features2(physical, &mut query);
            let probe = RayTracingProbe {
                accel_ext: supports(khr::acceleration_structure::NAME)
                    && supports(khr::deferred_host_operations::NAME),
                ray_query_ext: supports(khr::ray_query::NAME),
                buffer_address: v12.buffer_device_address != 0,
                acceleration_structure: acc.acceleration_structure,
                ray_query: rq.ray_query,
                float3_vertex_format: inst
                    .get_physical_device_format_properties(physical, vk::Format::R32G32B32_SFLOAT)
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR),
                caps,
            };
            let support = RayTracingSupport::negotiate(probe);
            println!("negotiation on this device: {support:?}");
            ensure!(
                support == RayTracingSupport::Enabled(caps),
                "ray tracing was not negotiated: {support:?}"
            );
            ensure!(
                support.with_env_override(Some("0"))
                    == RayTracingSupport::Refused(RAY_TRACING_DISABLED_BY_ENV),
                "SKYLINEVICE_RT=0 did not refuse"
            );
            let no_query = RayTracingSupport::negotiate(RayTracingProbe {
                ray_query_ext: false,
                ..probe
            });
            ensure!(
                matches!(no_query, RayTracingSupport::Refused(_)),
                "a device without VK_KHR_ray_query was not refused"
            );
        }
        // The arena's shape: 32 copies per batch, 14 BLAS operations per frame.
        let upload = UploadQueue::new(
            &inst,
            physical,
            &dev,
            queue,
            family,
            UploadLimits {
                bytes: 4 << 20,
                leases: 256,
                batches: 8,
                copies_per_batch: if split { 2 } else { 32 },
            },
        )?;
        let mut registry =
            Registry::new(&inst, physical, &dev, caps, Completion::External, SLOTS + 1)?;
        registry.set_work_budget(14, 64 << 20)?;
        let trace = DebugTrace::new(&inst, physical, &dev, caps)?;
        let camera = Camera::look_at([0.0, -10.0, 0.0], [0.0; 3], 0.3, 100.0)?;
        let mut rig = Rig {
            dev: dev.clone(),
            queue,
            commands,
            fences,
            slot_serial: [0; SLOTS],
            upload,
            registry,
            trace,
            camera,
            leases: VecDeque::new(),
            serial: 0,
            frame: 0,
            owner: GeometryKey {
                object: 0x5CE0E,
                generation: 1,
            },
            split,
            require_all: split,
            drop_leases_early: negative,
            withdraw_before_commit: None,
        };

        if baked_only {
            ensure!(
                !negative,
                "baked fixture does not support destructive negative-control mode"
            );
            baked_fixture::run(&mut rig)?;
        } else {
            let cube = unit_box();
            let quad = unit_quad(0.0);
            let a = GeometryKey {
                object: 0xA,
                generation: 1,
            };
            let b = GeometryKey {
                object: 0xB,
                generation: 1,
            };
            let c = GeometryKey {
                object: 0xC,
                generation: 1,
            };
            let near = |value: f32, expected: f32| (value - expected).abs() < 0.02;
            let stat = Mutability::Static;

            // 1. Static geometry: one BLAS, one instance, the cube's front face at t = 9.5.
            let out = rig.run(
                &[geometry(a, 1, &cube, stat)],
                &[instance(a, [0.0; 3], 7)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 1 hits")?;
            println!("frame 1 static: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 1 && out.stats.instances == 1,
                "frame 1 build counts {:?}",
                out.stats
            );
            ensure!(
                hits.hits > 500 && hits.other == 0 && ids(&hits) == [7] && near(hits.t_min, 9.5),
                "frame 1 picture {hits:?}"
            );
            let static_pixels = hits.hits;

            // 2. The same producer again: nothing is built, the picture is the same.
            let out = rig.run(
                &[geometry(a, 1, &cube, stat)],
                &[instance(a, [0.0; 3], 7)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 2 hits")?;
            println!("frame 2 reuse: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 0 && out.stats.blas_reused == 1,
                "static BLAS was rebuilt: {:?}",
                out.stats
            );
            ensure!(
                hits.hits == static_pixels && near(hits.t_min, 9.5),
                "frame 2 picture {hits:?}"
            );

            // 3. Moving instance: same BLAS, new transform in the rebuilt TLAS.
            let out = rig.run(
                &[geometry(a, 1, &cube, stat)],
                &[instance(a, [0.0, 3.0, 0.0], 7)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 3 hits")?;
            println!("frame 3 moved: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 0 && near(hits.t_min, 12.5) && hits.hits < static_pixels,
                "frame 3 picture {hits:?}"
            );

            // 4. A producer is added at runtime.
            let both = [geometry(a, 1, &cube, stat), geometry(b, 1, &quad, stat)];
            let out = rig.run(
                &both,
                &[
                    instance(a, [-2.0, 0.0, 0.0], 7),
                    instance(b, [2.0, 0.0, 0.0], 9),
                ],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 4 hits")?;
            println!("frame 4 added: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 1 && out.stats.blas_reused == 1 && out.stats.instances == 2,
                "frame 4 counts {:?}",
                out.stats
            );
            // The cube now sits off the view axis, so its nearest hit is a little beyond 9.5.
            ensure!(
                ids(&hits) == [7, 9] && hits.t_min > 9.5 && hits.t_min < 9.8,
                "frame 4 picture {hits:?}"
            );

            // 5. The first producer is removed (and its address released by the engine).
            rig.registry.evict(a);
            let out = rig.run(
                &[geometry(b, 1, &quad, stat)],
                &[instance(b, [2.0, 0.0, 0.0], 9)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 5 hits")?;
            println!("frame 5 removed: {:?} {hits:?}", out.stats);
            ensure!(
                ids(&hits) == [9] && rig.registry.geometry_count() == 1,
                "frame 5 picture {hits:?}"
            );

            // 6. Every producer gone: an empty TLAS, every ray misses.
            rig.registry.evict(b);
            let out = rig.run(&[], &[], true, false)?;
            let hits = out.hits.context("frame 6 hits")?;
            println!("frame 6 empty: {:?} {hits:?}", out.stats);
            ensure!(
                hits.hits == 0
                    && hits.other == 0
                    && out.stats.instances == 0
                    && rig.registry.geometry_count() == 0,
                "frame 6 picture {hits:?}"
            );

            // 7. The released address comes back as a different mesh under a new generation.
            let a2 = GeometryKey {
                object: a.object,
                generation: 2,
            };
            let out = rig.run(
                &[geometry(a2, 1, &quad, stat)],
                &[instance(a2, [0.0; 3], 3)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 7 hits")?;
            println!("frame 7 re-added: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 1 && ids(&hits) == [3] && near(hits.t_min, 10.0),
                "frame 7 picture {hits:?}"
            );

            // 8 and 9. Deformed geometry: built, then refitted when its positions change.
            let deformed = Mutability::Deformed;
            let out = rig.run(
                &[geometry(c, 1, &quad, deformed)],
                &[instance(c, [0.0; 3], 5)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 8 hits")?;
            println!("frame 8 deformed: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 1 && out.stats.blas_refit == 0 && near(hits.t_min, 10.0),
                "frame 8 picture {hits:?}"
            );
            let pushed = unit_quad(2.0);
            let out = rig.run(
                &[geometry(c, 2, &pushed, deformed)],
                &[instance(c, [0.0; 3], 5)],
                true,
                false,
            )?;
            let hits = out.hits.context("frame 9 hits")?;
            println!("frame 9 refit: {:?} {hits:?}", out.stats);
            ensure!(
                out.stats.blas_built == 0 && out.stats.blas_refit == 1 && near(hits.t_min, 12.0),
                "frame 9 picture {hits:?}"
            );

            // 10. Compaction: a static BLAS above the size threshold is built with a compacted-size
            // query; once its build has executed, a later frame copies it into a smaller structure
            // and the instances move over to the copy. The picture must not change.
            let sheet = grid(96, 4.0);
            let d = GeometryKey {
                object: 0xD,
                generation: 1,
            };
            let mut first = None;
            let mut compacted = None;
            for attempt in 0..8u32 {
                let out = rig.run(
                    &[geometry(d, 1, &sheet, stat)],
                    &[instance(d, [0.0; 3], 11)],
                    true,
                    false,
                )?;
                let hits = out.hits.context("compaction frame hits")?;
                ensure!(
                    ids(&hits) == [11] && near(hits.t_min, 10.0) && hits.other == 0,
                    "compaction frame {attempt} picture {hits:?}"
                );
                let size = rig
                    .registry
                    .geometry_size(d)
                    .context("sheet BLAS missing")?
                    .0;
                match first {
                    None => {
                        ensure!(
                            out.stats.blas_built == 1,
                            "sheet not built: {:?}",
                            out.stats
                        );
                        first = Some((size, hits.hits));
                    }
                    Some((_, pixels)) => ensure!(
                        hits.hits == pixels,
                        "picture changed in compaction frame {attempt}: {hits:?}"
                    ),
                }
                if out.stats.blas_compacted == 1 {
                    compacted = Some((attempt, size));
                    break;
                }
            }
            let (built_bytes, pixels) = first.context("no sheet frame")?;
            let (attempt, compact_bytes) =
                compacted.context("the sheet BLAS was never compacted")?;
            println!(
                "compaction: BLAS {built_bytes} B -> {compact_bytes} B in frame {attempt} after the build"
            );
            ensure!(
                compact_bytes < built_bytes,
                "compaction did not shrink the BLAS"
            );
            let out = rig.run(
                &[geometry(d, 1, &sheet, stat)],
                &[instance(d, [0.0; 3], 11)],
                true,
                false,
            )?;
            let hits = out.hits.context("compacted frame hits")?;
            ensure!(
                out.stats.blas_reused == 1
                    && out.stats.blas_compacted == 0
                    && out.stats.blas_built == 0
                    && hits.hits == pixels,
                "compacted BLAS frame {:?} {hits:?}",
                out.stats
            );
            rig.registry.evict(d);

            // Phase 2: churn with submissions in flight.
            let mut b_generation = 2u64;
            let mut b_present = false;
            let mut discarded = 0;
            let mut traced = 0;
            let mut allocations_early = 0;
            let (mut built, mut refit) = (0, 0);
            for step in 0..48u64 {
                let wave = (step as f32 * 0.4).sin();
                let moved = unit_quad(1.0 + wave);
                let b_key = GeometryKey {
                    object: b.object,
                    generation: b_generation,
                };
                let want_b = (step / 3) % 2 == 0;
                if b_present && !want_b {
                    // The producer went away: its BLAS leaves the registry while frames that
                    // reference it may still be executing.
                    rig.registry.evict(b_key);
                    b_generation += 1;
                }
                b_present = want_b;
                let b_key = GeometryKey {
                    object: b.object,
                    generation: b_generation,
                };
                let mut geometries = vec![
                    geometry(a2, 1, &quad, stat),
                    geometry(c, 3 + step, &moved, deformed),
                ];
                let mut instances = vec![
                    instance(a2, [-2.0 + wave, 0.0, 1.0], 3),
                    instance(c, [0.0, 0.0, -1.0], 5),
                ];
                if want_b {
                    geometries.push(geometry(b_key, 1, &cube, stat));
                    instances.push(instance(b_key, [2.5, wave, 0.0], 9));
                }
                let discard = step % 7 == 6;
                let capture = step % 5 == 4 && !discard;
                let out = rig.run(&geometries, &instances, capture, discard)?;
                ensure!(
                    out.deferred.geometries.is_empty(),
                    "churn step {step} deferred work within budget"
                );
                built += out.stats.blas_built;
                refit += out.stats.blas_refit;
                discarded += u32::from(discard);
                if let Some(hits) = out.hits {
                    traced += 1;
                    let expected: &[u32] = if want_b { &[3, 5, 9] } else { &[3, 5] };
                    ensure!(
                        ids(&hits) == expected && hits.other == 0,
                        "churn step {step} picture {hits:?}"
                    );
                }
                rig.registry.evict_idle(rig.frame, 2);
                if step == 12 {
                    allocations_early = sv_vkcore::vk_memory::stats(&dev).vk_allocations;
                }
            }
            let stats = sv_vkcore::vk_memory::stats(&dev);
            println!(
                "churn: 48 frames, {discarded} discarded, {traced} traced, BLAS built {built} refit {refit}, registered {}, leases held {}, vk allocations {} (after 13 frames: {allocations_early}), device-address blocks {}",
                rig.registry.geometry_count(),
                rig.leases.len(),
                stats.vk_allocations,
                stats.device_address_blocks,
            );
            ensure!(
                refit > 30 && built >= 8,
                "churn did not exercise refit and rebuild: built {built} refit {refit}"
            );
            ensure!(
                stats.vk_allocations <= allocations_early,
                "device memory objects grew during churn: {allocations_early} -> {}",
                stats.vk_allocations
            );
            ensure!(
                rig.leases.len() <= SLOTS,
                "leases outlived their fences: {}",
                rig.leases.len()
            );
        }

        // Teardown in the arena's order: device idle, then every lease and the registry.
        for slot in 0..SLOTS {
            rig.settle(slot)?;
        }
        dev.device_wait_idle()?;
        ensure!(rig.leases.is_empty(), "a lease outlived every submission");
        let Rig {
            mut registry,
            trace,
            upload,
            ..
        } = rig;
        registry.clear();
        drop(trace);
        drop(registry);
        drop(upload);
        let live = sv_vkcore::vk_memory::retire_device(&dev);
        for fence in fences {
            dev.destroy_fence(fence, None);
        }
        dev.destroy_command_pool(pool, None);
        dev.destroy_device(None);
        if let Some((api, handle)) = messenger {
            api.destroy_debug_utils_messenger(handle, None);
        }
        inst.destroy_instance(None);
        ensure!(live == 0, "{live} RT allocation(s) outlived the registry");
        let messages = MESSAGES.load(Ordering::Relaxed);
        let errors = ERRORS.load(Ordering::Relaxed);
        if negative {
            ensure!(
                errors != 0,
                "negative control: early lease drops were not reported by the validation layer"
            );
            println!(
                "rtx_lifecycle negative control: ok, the validation layer reported {messages} message(s)"
            );
            return Ok(());
        }
        ensure!(
            errors == 0,
            "{errors} validation error(s), {messages} total message(s)"
        );
        println!(
            "{}: ok, validation errors: {errors}, total messages (warnings preserved): {messages}",
            if baked_only {
                "rtx_baked_reconstruction"
            } else {
                "rtx_lifecycle"
            }
        );
        Ok(())
    }
}
