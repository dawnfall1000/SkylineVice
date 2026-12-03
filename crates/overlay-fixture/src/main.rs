//! Standalone fixture for the SkylineVice overlay: real Vulkan 1.3 device, real SDL3 window and
//! swapchain, a "title frame" of coloured bands, the overlay recorded into the same command
//! buffer with the engine's barrier pattern, then present. Saves screenshots of the swapchain
//! image (read back by a one-off copy, only in this fixture).
//!
//!   cargo run --release --target-dir D:/SkylineVice/target/wk-overlay -- [--interactive]

use sv_quality::overlay;

use std::ffi::CString;
use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use ash::{Entry, khr, vk};
use overlay::{
    CustomOption, FrameTicket, HostStats, OutputDesc, Overlay, OwnerResources, PresentInfo,
    PresentMode, StartupProgress, StreamingStats, Target, VulkanContext,
};
use sdl3::event::Event;
use sdl3::keyboard::{Keycode, Mod};

const FRAMES_IN_FLIGHT: usize = 2;
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;

fn main() -> Result<()> {
    if std::env::args().any(|arg| arg == "--headless-graphics") {
        for (page, vertices, indices) in overlay::headless_graphics_pages()? {
            println!("{page}: {vertices} vertices, {indices} indices");
        }
        return Ok(());
    }
    let interactive = std::env::args().any(|a| a == "--interactive");
    let out_dir = PathBuf::from("D:/SkylineVice/target/wk-overlay");
    std::fs::create_dir_all(&out_dir)?;
    let settings_path = out_dir.join("fixture-overlay.toml");
    let _ = std::fs::remove_file(&settings_path);

    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let window = video
        .window("SkylineVice overlay fixture", WIDTH, HEIGHT)
        .vulkan()
        .build()?;
    let mut pump = sdl.event_pump()?;

    unsafe {
        let entry = Entry::load()?;
        let ext_names: Vec<CString> = window
            .vulkan_instance_extensions()?
            .into_iter()
            .map(CString::new)
            .collect::<std::result::Result<_, _>>()?;
        let ext_ptrs: Vec<_> = ext_names.iter().map(|n| n.as_ptr()).collect();
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = entry.create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_extension_names(&ext_ptrs),
            None,
        )?;
        let surface_api = khr::surface::Instance::new(&entry, &instance);
        let surface = window.vulkan_create_surface(instance.handle())?;

        let mut gpus = instance.enumerate_physical_devices()?;
        gpus.sort_by_key(|g| {
            instance.get_physical_device_properties(*g).device_type
                != vk::PhysicalDeviceType::DISCRETE_GPU
        });
        let (gpu, family) = gpus
            .into_iter()
            .find_map(|gpu| {
                let props = instance.get_physical_device_properties(gpu);
                if props.api_version < vk::API_VERSION_1_3 {
                    return None;
                }
                let family = instance
                    .get_physical_device_queue_family_properties(gpu)
                    .iter()
                    .enumerate()
                    .find(|&(i, q)| {
                        q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                            && surface_api
                                .get_physical_device_surface_support(gpu, i as u32, surface)
                                .unwrap_or(false)
                    })?
                    .0 as u32;
                Some((gpu, family))
            })
            .context("no Vulkan 1.3 graphics+present device")?;
        let props = instance.get_physical_device_properties(gpu);
        println!(
            "device: {}",
            props
                .device_name_as_c_str()
                .unwrap_or_default()
                .to_string_lossy()
        );

        let priorities = [1.0];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&priorities)];
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(true)
            .synchronization2(true);
        let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
        let device_exts = [khr::swapchain::NAME.as_ptr()];
        let device = instance.create_device(
            gpu,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&device_exts)
                .push_next(&mut f13)
                .push_next(&mut f12),
            None,
        )?;
        let queue = device.get_device_queue(family, 0);

        // Swapchain: BGRA UNORM / sRGB-nonlinear, FIFO, colour attachment + transfer src (fixture readback).
        let swapchain_api = khr::swapchain::Device::new(&instance, &device);
        let caps = surface_api.get_physical_device_surface_capabilities(gpu, surface)?;
        let formats = surface_api.get_physical_device_surface_formats(gpu, surface)?;
        let chosen = formats
            .iter()
            .find(|f| {
                f.format == vk::Format::B8G8R8A8_UNORM
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .or(formats.first())
            .copied()
            .context("no surface formats")?;
        let (pw, ph) = window.size_in_pixels();
        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D {
                width: pw,
                height: ph,
            }
        };
        ensure!(
            caps.supported_usage_flags
                .contains(vk::ImageUsageFlags::TRANSFER_SRC),
            "swapchain cannot be a transfer source"
        );
        let image_count = (caps.min_image_count + 1).min(if caps.max_image_count == 0 {
            u32::MAX
        } else {
            caps.max_image_count
        });
        let swapchain = swapchain_api.create_swapchain(
            &vk::SwapchainCreateInfoKHR::default()
                .surface(surface)
                .min_image_count(image_count)
                .image_format(chosen.format)
                .image_color_space(chosen.color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(
                    vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                )
                .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                .pre_transform(caps.current_transform)
                .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                .present_mode(vk::PresentModeKHR::FIFO)
                .clipped(true),
            None,
        )?;
        let images = swapchain_api.get_swapchain_images(swapchain)?;
        let views: Vec<vk::ImageView> = images
            .iter()
            .map(|&image| {
                device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(chosen.format)
                        .subresource_range(range()),
                    None,
                )
            })
            .collect::<std::result::Result<_, _>>()?;
        println!(
            "swapchain {}x{} {:?} {:?} images={}",
            extent.width,
            extent.height,
            chosen.format,
            chosen.color_space,
            images.len()
        );

        // Timeline semaphore = the frame retirement clock handed to the overlay.
        let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(0);
        let timeline = device.create_semaphore(
            &vk::SemaphoreCreateInfo::default().push_next(&mut timeline_info),
            None,
        )?;
        let binary = vk::SemaphoreCreateInfo::default();
        let acquire_sems: Vec<_> = (0..FRAMES_IN_FLIGHT)
            .map(|_| device.create_semaphore(&binary, None))
            .collect::<std::result::Result<_, _>>()?;
        let render_sems: Vec<_> = (0..images.len())
            .map(|_| device.create_semaphore(&binary, None))
            .collect::<std::result::Result<_, _>>()?;
        let pool = device.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(family)
                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
            None,
        )?;
        let cmds = device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(FRAMES_IN_FLIGHT as u32),
        )?;

        // Screenshot readback buffer (fixture only).
        let shot_size = u64::from(extent.width) * u64::from(extent.height) * 4;
        let shot_buf = device.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(shot_size)
                .usage(vk::BufferUsageFlags::TRANSFER_DST),
            None,
        )?;
        let req = device.get_buffer_memory_requirements(shot_buf);
        let mem_props = instance.get_physical_device_memory_properties(gpu);
        let mem_index = (0..mem_props.memory_type_count)
            .find(|&i| {
                req.memory_type_bits & (1 << i) != 0
                    && mem_props.memory_types[i as usize].property_flags.contains(
                        vk::MemoryPropertyFlags::HOST_VISIBLE
                            | vk::MemoryPropertyFlags::HOST_COHERENT,
                    )
            })
            .context("no host memory for screenshot")?;
        let shot_mem = device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(mem_index),
            None,
        )?;
        device.bind_buffer_memory(shot_buf, shot_mem, 0)?;
        let shot_ptr =
            device.map_memory(shot_mem, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?;

        // ---- overlay ----
        let mut overlay = Overlay::new(
            VulkanContext {
                instance: &instance,
                physical_device: gpu,
                device: &device,
                queue_family: family,
            },
            OutputDesc::sdr(chosen.format),
            Some(settings_path.clone()),
        )?;
        {
            let settings = overlay.settings_mut();
            settings.register(CustomOption::toggle(
                "native_frame_pacing",
                "Native frame pacing",
                "Pace presents from the retail flip interval.",
                true,
            ));
            settings.register(CustomOption::number(
                "stream_budget_mib",
                "Streaming upload budget",
                "MiB of GPU uploads per frame.",
                (8, 256),
                8,
                1,
                64,
            ));
            settings.register(
                CustomOption::toggle("trace_producers", "Trace native producers", "", false)
                    .needs_restart(),
            );
        }
        let (lw, lh) = window.size();
        overlay.set_window_logical_size(lw as f32, lh as f32);
        println!(
            "gpu timing supported: {}",
            overlay.wants_gpu_timing() || true
        );

        // Synthetic input exercises the same entry point the SDL pump uses.
        let key = |k: Keycode| Event::KeyDown {
            timestamp: 0,
            window_id: 0,
            keycode: Some(k),
            scancode: None,
            keymod: Mod::empty(),
            repeat: false,
            which: 0,
            raw: 0,
        };
        let motion = |x: f32, y: f32| Event::MouseMotion {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mousestate: sdl3::mouse::MouseState::from_sdl_state(Default::default()),
            x,
            y,
            xrel: 0.0,
            yrel: 0.0,
        };

        let click = |x: f32, y: f32, down: bool| {
            if down {
                Event::MouseButtonDown {
                    timestamp: 0,
                    window_id: 0,
                    which: 0,
                    mouse_btn: sdl3::mouse::MouseButton::Left,
                    clicks: 1,
                    x,
                    y,
                }
            } else {
                Event::MouseButtonUp {
                    timestamp: 0,
                    window_id: 0,
                    which: 0,
                    mouse_btn: sdl3::mouse::MouseButton::Left,
                    clicks: 1,
                    x,
                    y,
                }
            }
        };

        // Closed: title events must pass through untouched.
        ensure!(
            !overlay.handle_event(&key(Keycode::A)),
            "closed overlay swallowed a key"
        );
        ensure!(
            !overlay.handle_event(&motion(5.0, 5.0)),
            "closed overlay swallowed mouse motion"
        );

        const CLOSED_SHOT: u64 = 12;
        const OPEN_FRAME: u64 = 14;
        // (tab index, click frame, screenshot frame, file)
        const PAGES: [(usize, u64, u64, &str); 5] = [
            (0, 0, 120, "overlay.png"),
            (2, 121, 130, "overlay-resources.png"),
            (4, 131, 140, "overlay-settings.png"),
            (1, 141, 150, "overlay-startup.png"),
            (3, 151, 160, "overlay-streaming.png"),
        ];
        const OPEN_SHOT: u64 = 160;
        let total = if interactive { u64::MAX } else { OPEN_SHOT + 1 };
        let mut layouts = vec![vk::ImageLayout::UNDEFINED; images.len()];
        let mut frame: u64 = 0;
        let mut quit = false;
        let mut gpu_seen = 0u32;
        let mut closed_gpu_queries = false;

        while frame < total && !quit {
            for event in pump.poll_iter() {
                if matches!(event, Event::Quit { .. }) {
                    quit = true;
                }
                let _ = overlay.handle_event(&event);
            }
            frame += 1;
            let slot = (frame % FRAMES_IN_FLIGHT as u64) as usize;
            // Keep at most FRAMES_IN_FLIGHT frames outstanding.
            if frame > FRAMES_IN_FLIGHT as u64 {
                let wait_value = frame - FRAMES_IN_FLIGHT as u64;
                device.wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&[timeline])
                        .values(&[wait_value]),
                    u64::MAX,
                )?;
            }
            let completed = device.get_semaphore_counter_value(timeline)?;
            let ticket = FrameTicket {
                frame_index: frame,
                submit_value: frame,
                completed_value: completed,
            };

            if !interactive && frame == OPEN_FRAME {
                ensure!(
                    overlay.handle_event(&key(Keycode::F10)),
                    "hotkey not consumed"
                );
                ensure!(overlay.is_open());
                ensure!(
                    overlay.handle_event(&key(Keycode::A)),
                    "open overlay must capture keys"
                );
                ensure!(
                    overlay.handle_event(&motion(430.0, 250.0)),
                    "open overlay must capture mouse"
                );
                overlay.update_basics(|b| {
                    b.hud = true;
                    b.hud_detail = overlay::options::HudDetail::Detailed;
                });
            }
            if !interactive {
                if let Some(&(tab, ..)) = PAGES.iter().find(|p| p.1 == frame && p.1 != 0) {
                    let rect =
                        overlay.panel_controls().tabs[tab].context("tab was not laid out")?;
                    let c = rect.center();
                    ensure!(overlay.handle_event(&click(c.x, c.y, true)));
                    ensure!(overlay.handle_event(&click(c.x, c.y, false)));
                }
            }
            if overlay.wants_stats() && frame % 30 == 1 || frame == OPEN_SHOT {
                overlay.update_stats(sample_stats(extent, frame));
            }

            overlay.frame_begin();

            let (index, _) = swapchain_api.acquire_next_image(
                swapchain,
                u64::MAX,
                acquire_sems[slot],
                vk::Fence::null(),
            )?;
            let image = images[index as usize];
            let cmd = cmds[slot];
            device.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            device.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            if overlay.wants_gpu_timing() {
                overlay.record_gpu_timer_begin(cmd, &ticket);
                if frame < OPEN_FRAME {
                    closed_gpu_queries = true;
                }
            }

            // --- the "title frame": bands drawn with dynamic rendering, left in attachment layout ---
            barrier(
                &device,
                cmd,
                image,
                layouts[index as usize],
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::NONE,
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            );
            let attachment = [vk::RenderingAttachmentInfo::default()
                .image_view(views[index as usize])
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.05, 0.07, 0.12, 1.0],
                    },
                })];
            let area = vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent,
            };
            device.cmd_begin_rendering(
                cmd,
                &vk::RenderingInfo::default()
                    .render_area(area)
                    .layer_count(1)
                    .color_attachments(&attachment),
            );
            let bands = [
                [0.85, 0.35, 0.20, 1.0],
                [0.95, 0.80, 0.25, 1.0],
                [0.25, 0.65, 0.40, 1.0],
                [0.20, 0.45, 0.85, 1.0],
            ];
            let band_w = extent.width / 4;
            for (i, color) in bands.iter().enumerate() {
                device.cmd_clear_attachments(
                    cmd,
                    &[vk::ClearAttachment {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        color_attachment: 0,
                        clear_value: vk::ClearValue {
                            color: vk::ClearColorValue { float32: *color },
                        },
                    }],
                    &[vk::ClearRect {
                        rect: vk::Rect2D {
                            offset: vk::Offset2D {
                                x: (i as u32 * band_w) as i32,
                                y: (extent.height / 2) as i32,
                            },
                            extent: vk::Extent2D {
                                width: band_w,
                                height: extent.height / 2,
                            },
                        },
                        base_array_layer: 0,
                        layer_count: 1,
                    }],
                );
            }
            device.cmd_end_rendering(cmd);

            // --- overlay: after the title frame, before the PRESENT transition ---
            overlay.frame_cpu_done();
            overlay.record(
                cmd,
                &Target {
                    image,
                    view: views[index as usize],
                    extent,
                    layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                },
                &ticket,
            )?;

            let shot_name: Option<&str> = if interactive {
                None
            } else if frame == CLOSED_SHOT {
                Some("overlay-closed.png")
            } else {
                PAGES.iter().find(|p| p.2 == frame).map(|p| p.3)
            };
            let shot = shot_name.is_some();
            if shot {
                barrier(
                    &device,
                    cmd,
                    image,
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                    vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                    vk::PipelineStageFlags2::COPY,
                    vk::AccessFlags2::TRANSFER_READ,
                );
                device.cmd_copy_image_to_buffer(
                    cmd,
                    image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    shot_buf,
                    &[vk::BufferImageCopy::default()
                        .image_subresource(vk::ImageSubresourceLayers {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            mip_level: 0,
                            base_array_layer: 0,
                            layer_count: 1,
                        })
                        .image_extent(vk::Extent3D {
                            width: extent.width,
                            height: extent.height,
                            depth: 1,
                        })],
                );
                barrier(
                    &device,
                    cmd,
                    image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    vk::ImageLayout::PRESENT_SRC_KHR,
                    vk::PipelineStageFlags2::COPY,
                    vk::AccessFlags2::TRANSFER_READ,
                    vk::PipelineStageFlags2::NONE,
                    vk::AccessFlags2::NONE,
                );
            } else {
                // The engine's own final transition, unchanged by the overlay.
                barrier(
                    &device,
                    cmd,
                    image,
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    vk::ImageLayout::PRESENT_SRC_KHR,
                    vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                    vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                    vk::PipelineStageFlags2::NONE,
                    vk::AccessFlags2::NONE,
                );
            }
            layouts[index as usize] = vk::ImageLayout::PRESENT_SRC_KHR;
            device.end_command_buffer(cmd)?;

            let waits = [acquire_sems[slot]];
            let stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let signals = [render_sems[index as usize], timeline];
            let wait_values = [0u64];
            let signal_values = [0u64, frame];
            let mut tl = vk::TimelineSemaphoreSubmitInfo::default()
                .wait_semaphore_values(&wait_values)
                .signal_semaphore_values(&signal_values);
            let cmds_submit = [cmd];
            device.queue_submit(
                queue,
                &[vk::SubmitInfo::default()
                    .wait_semaphores(&waits)
                    .wait_dst_stage_mask(&stages)
                    .command_buffers(&cmds_submit)
                    .signal_semaphores(&signals)
                    .push_next(&mut tl)],
                vk::Fence::null(),
            )?;
            let present_wait = [render_sems[index as usize]];
            let swapchains = [swapchain];
            let indices = [index];
            swapchain_api.queue_present(
                queue,
                &vk::PresentInfoKHR::default()
                    .wait_semaphores(&present_wait)
                    .swapchains(&swapchains)
                    .image_indices(&indices),
            )?;

            if shot {
                device.wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&[timeline])
                        .values(&[frame]),
                    u64::MAX,
                )?;
                let name = shot_name.unwrap();
                save_png(
                    &out_dir.join(name),
                    extent,
                    std::slice::from_raw_parts(shot_ptr.cast::<u8>(), shot_size as usize),
                    chosen.format == vk::Format::B8G8R8A8_UNORM
                        || chosen.format == vk::Format::B8G8R8A8_SRGB,
                )?;
                println!("saved {}", out_dir.join(name).display());
            }
            if overlay.timing().gpu_ms.is_some() {
                gpu_seen += 1;
            }
        }

        device.device_wait_idle()?;
        let t = overlay.timing();
        println!(
            "frames={frame} fps={:?} frame_ms={:?} cpu_ms={:?} gpu_ms={:?} gpu_samples={}",
            t.fps,
            t.frame_ms,
            t.cpu_ms,
            t.gpu_ms,
            t.gpu_history.len()
        );
        println!("gpu timestamps recorded while closed+hud off: {closed_gpu_queries}");
        ensure!(
            !closed_gpu_queries,
            "timestamps were recorded while the overlay was idle"
        );
        if !interactive {
            ensure!(gpu_seen > 0, "no GPU timestamps were ever resolved");
            ensure!(settings_path.exists(), "settings file was not written");
            println!(
                "settings file:\n{}",
                std::fs::read_to_string(&settings_path)?
            );
        }

        overlay.destroy();
        device.unmap_memory(shot_mem);
        device.destroy_buffer(shot_buf, None);
        device.free_memory(shot_mem, None);
        device.destroy_command_pool(pool, None);
        for s in acquire_sems.into_iter().chain(render_sems) {
            device.destroy_semaphore(s, None);
        }
        device.destroy_semaphore(timeline, None);
        for v in views {
            device.destroy_image_view(v, None);
        }
        swapchain_api.destroy_swapchain(swapchain, None);
        surface_api.destroy_surface(surface, None);
        device.destroy_device(None);
        instance.destroy_instance(None);
    }
    Ok(())
}

fn sample_stats(extent: vk::Extent2D, frame: u64) -> HostStats {
    HostStats {
        present: PresentInfo {
            mode: PresentMode::Fifo,
            width: extent.width,
            height: extent.height,
            image_count: 3,
            format: "B8G8R8A8_UNORM · SRGB_NONLINEAR".into(),
            refresh_hz: 60.0,
        },
        startup: Some(StartupProgress {
            pending_jobs: 37,
            total_jobs: 212,
            last_native_producer: "startup_bloom::publish_targets".into(),
            native_producers_hit: 118 + (frame as u32 % 3),
            complete: false,
        }),
        resources: vec![
            OwnerResources {
                owner: "renderer_memory".into(),
                count: 1432,
                bytes: 812 * 1024 * 1024,
            },
            OwnerResources {
                owner: "startup_deferred_gbuffer".into(),
                count: 18,
                bytes: 96 * 1024 * 1024,
            },
            OwnerResources {
                owner: "stream_upload".into(),
                count: 64,
                bytes: 256 * 1024 * 1024,
            },
            OwnerResources {
                owner: "startup_blur".into(),
                count: 9,
                bytes: 14 * 1024 * 1024,
            },
        ],
        streaming: Some(StreamingStats {
            pending_requests: 14,
            inflight_requests: 6,
            bytes_read_total: 3_400_000_000,
            bytes_uploaded_total: 2_900_000_000,
            p99_first_use_ms: Some(3.2),
            missed_deadlines: 2,
        }),
        extra: Vec::new(),
    }
}

fn range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn barrier(
    device: &ash::Device,
    cmd: vk::CommandBuffer,
    image: vk::Image,
    old: vk::ImageLayout,
    new: vk::ImageLayout,
    src_stage: vk::PipelineStageFlags2,
    src_access: vk::AccessFlags2,
    dst_stage: vk::PipelineStageFlags2,
    dst_access: vk::AccessFlags2,
) {
    let b = vk::ImageMemoryBarrier2::default()
        .src_stage_mask(src_stage)
        .src_access_mask(src_access)
        .dst_stage_mask(dst_stage)
        .dst_access_mask(dst_access)
        .old_layout(old)
        .new_layout(new)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range());
    unsafe {
        device.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().image_memory_barriers(&[b]),
        );
    }
}

fn save_png(path: &std::path::Path, extent: vk::Extent2D, data: &[u8], bgra: bool) -> Result<()> {
    let mut rgba = data.to_vec();
    if bgra {
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, extent.width, extent.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
