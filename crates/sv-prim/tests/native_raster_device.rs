#![cfg(all(windows, target_arch = "x86_64"))]

//! Standalone Vulkan 1.3 offscreen fixture, independent of title state.
//! Opt in with tools/tests/run_native_raster.ps1 or run this ignored test directly.

use anyhow::{Context, Result, ensure};
use ash::{Device, Entry, Instance, vk};
use std::{
    env,
    ffi::{CStr, c_void},
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
};
use sv_prim::{
    native_raster::record::{self as raster_record, ColorTarget, DepthTarget, Load, Scope},
    native_raster::*,
    startup_reader_chokes::{self as chokes, ImageRole, Recording},
};

const SIDE: u32 = 64;
const RGBA: vk::Format = vk::Format::R8G8B8A8_UNORM;
const DEPTH: vk::Format = vk::Format::D32_SFLOAT;
const COLOR_USE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw() | vk::ImageUsageFlags::TRANSFER_SRC.as_raw(),
);
const DEPTH_USE: vk::ImageUsageFlags = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
const TEX_USE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::SAMPLED.as_raw() | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
);
// Pure tracker namespace, never passed to title or treated as a pointer.
const TRACKER_KEY: usize = 0;
const LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
const DEBUG_EXT: &CStr = ash::ext::debug_utils::NAME;
const VALIDATION_EXT: &CStr = vk::EXT_VALIDATION_FEATURES_NAME;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const YELLOW: [u8; 4] = [255, 255, 0, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 255];
const TEXELS: [[u8; 4]; 4] = [RED, GREEN, BLUE, YELLOW];

#[test]
#[ignore = "requires Vulkan 1.3 GPU, Khronos sync validation and SDK shader tools"]
fn textured_geometry_depth_and_transforms() -> Result<()> {
    let (vs, fs) = shader_words()?;
    let messages = Arc::new(Mutex::new(Vec::new()));
    // The device/resources, messenger and instance are all gone before the error count is read.
    let result = run(&messages, &vs, &fs);
    let messages = messages.lock().expect("validation callback mutex");
    let errors: Vec<_> = messages
        .iter()
        .filter(|(severity, _)| severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR))
        .map(|(_, text)| text.as_str())
        .collect();
    println!(
        "validation including teardown: {} errors, {} non-error messages",
        errors.len(),
        messages.len() - errors.len()
    );
    for (severity, message) in messages.iter() {
        println!("validation {severity:?}: {message}");
    }
    assert!(
        errors.is_empty(),
        "Vulkan validation errors:\n{}",
        errors.join("\n")
    );
    let [a, b] = result?;

    let output = env::var_os("SV_RASTER_OUTPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/native-raster/textured_geometry_depth_and_transforms.ppm")
        });
    write_ppm(&output, [&a, &b])?;

    // Positive viewport height maps increasing clip y to increasing image row.
    // A: far x=8..48, y=12..48; near x=22..34, y=26..38.
    let a_samples = [
        (10, 15, RED, "top-left UV"),
        (45, 15, GREEN, "top-right UV"),
        (10, 45, BLUE, "bottom-left UV"),
        (45, 45, YELLOW, "bottom-right UV"),
        (24, 28, YELLOW, "near survives later red"),
        (31, 28, YELLOW, "near survives later green"),
        (24, 34, YELLOW, "near survives later blue"),
        (20, 28, RED, "left of occluder"),
        (35, 28, GREEN, "right of occluder"),
        (7, 30, CLEAR, "left model edge"),
        (48, 30, CLEAR, "right model edge"),
        (30, 11, CLEAR, "upper model edge"),
        (30, 48, CLEAR, "lower model edge"),
        (55, 15, CLEAR, "future camera coverage"),
    ];
    // B: same geometry/models/depth; camera UBO alone shifts (+12,-4) pixels.
    let b_samples = [
        (22, 11, RED, "moved top-left UV"),
        (57, 11, GREEN, "moved top-right UV"),
        (22, 41, BLUE, "moved bottom-left UV"),
        (57, 41, YELLOW, "moved bottom-right UV"),
        (36, 24, YELLOW, "moved near survives later red"),
        (43, 24, YELLOW, "moved near survives later green"),
        (36, 30, YELLOW, "moved near survives later blue"),
        (24, 28, BLUE, "old overlap now shows far geometry"),
        (10, 15, CLEAR, "old model coverage cleared"),
        (55, 15, GREEN, "new model coverage"),
        (19, 30, CLEAR, "moved left edge"),
        (60, 30, CLEAR, "moved right edge"),
        (42, 7, CLEAR, "moved upper edge"),
        (42, 44, CLEAR, "moved lower edge"),
    ];
    check_pixels("frame A", &a, &a_samples);
    check_pixels("frame B", &b, &b_samples);
    println!(
        "{} RGBA pixel assertions passed (UV orientation, u16/u32 geometry, reverse-Z overlap, model edges, camera motion); PPM: {}",
        a_samples.len() + b_samples.len(),
        output.display()
    );
    Ok(())
}

type PixelSample = (u32, u32, [u8; 4], &'static str);
fn check_pixels(frame: &str, data: &[u8], samples: &[PixelSample]) {
    for &(x, y, rgba, reason) in samples {
        let at = ((y * SIDE + x) * 4) as usize;
        assert_eq!(&data[at..at + 4], &rgba, "{frame} ({x},{y}): {reason}");
    }
}

fn write_ppm(path: &Path, frames: [&[u8]; 2]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut file = BufWriter::new(
        fs::File::create(path).with_context(|| format!("create {}", path.display()))?,
    );
    write!(file, "P6\n{} {}\n255\n", SIDE * 2, SIDE)?;
    for y in 0..SIDE as usize {
        let row = y * SIDE as usize * 4;
        for frame in frames {
            for pixel in frame[row..row + SIDE as usize * 4].chunks_exact(4) {
                file.write_all(&pixel[..3])?;
            }
        }
    }
    file.flush()?;
    Ok(())
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn shader_tool(setting: &str, name: &str) -> PathBuf {
    if let Some(tool) = env::var_os(setting) {
        return tool.into();
    }
    let known = Path::new("D:/VulkanSDK/1.4.363.1/Bin").join(name);
    if known.is_file() {
        return known;
    }
    if let Some(sdk) = env::var_os("VULKAN_SDK") {
        let tool = PathBuf::from(sdk).join("Bin").join(name);
        if tool.is_file() {
            return tool;
        }
    }
    name.into() // PATH; Command::output fails with the selected path in the error.
}

fn checked(command: &mut Command) -> Result<()> {
    let out = command
        .output()
        .with_context(|| format!("start {command:?}"))?;
    ensure!(
        out.status.success(),
        "{command:?}: {}\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}

fn shader_words() -> Result<(Vec<u32>, Vec<u32>)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/native_raster_shaders");
    let precompiled = env::var_os("SV_RASTER_SPIRV_DIR").map(PathBuf::from);
    let scratch = if precompiled.is_none() {
        let base = env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);
        let path = base.join(format!("sv-native-raster-{}", std::process::id()));
        fs::create_dir(&path).with_context(|| format!("create {}", path.display()))?;
        Some(Scratch(path))
    } else {
        None
    };
    let output = precompiled
        .as_ref()
        .or_else(|| scratch.as_ref().map(|s| &s.0))
        .unwrap();
    let glslang = shader_tool("SV_GLSLANG", "glslangValidator.exe");
    let spirv_val = shader_tool("SV_SPIRV_VAL", "spirv-val.exe");
    let load = |stage: &str| -> Result<Vec<u32>> {
        let module = output.join(format!("fixture.{stage}.spv"));
        // The PowerShell runner compiles authored sources before Cargo; direct invocation
        // compiles the very same sources here. Validate whichever binary we consume.
        if precompiled.is_none() {
            checked(
                Command::new(&glslang)
                    .args(["-V", "--target-env", "vulkan1.3", "-o"])
                    .arg(&module)
                    .arg(source.join(format!("fixture.{stage}"))),
            )?;
        }
        checked(
            Command::new(&spirv_val)
                .args(["--target-env", "vulkan1.3"])
                .arg(&module),
        )?;
        ash::util::read_spv(&mut fs::File::open(&module)?)
            .with_context(|| format!("decode {}", module.display()))
    };
    Ok((load("vert")?, load("frag")?))
}

type Messages = Mutex<Vec<(vk::DebugUtilsMessageSeverityFlagsEXT, String)>>;

unsafe extern "system" fn debug_callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _kind: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    userdata: *mut c_void,
) -> vk::Bool32 {
    if let (Some(messages), Some(data)) =
        unsafe { (userdata.cast::<Messages>().as_ref(), data.as_ref()) }
    {
        let text = if data.p_message.is_null() {
            "(null Vulkan message)".into()
        } else {
            unsafe { CStr::from_ptr(data.p_message) }
                .to_string_lossy()
                .into_owned()
        };
        // Never allow a poisoned mutex to unwind through the C ABI.
        messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((severity, text));
    }
    vk::FALSE
}

struct InstanceOwner {
    _entry: Entry,
    instance: Instance,
    debug: ash::ext::debug_utils::Instance,
    messenger: vk::DebugUtilsMessengerEXT,
    _messages: Arc<Messages>,
}

impl InstanceOwner {
    fn new(messages: &Arc<Messages>) -> Result<Self> {
        unsafe {
            let entry = Entry::load().context("load Vulkan loader")?;
            ensure!(
                entry
                    .try_enumerate_instance_version()?
                    .unwrap_or(vk::API_VERSION_1_0)
                    >= vk::API_VERSION_1_3,
                "Vulkan 1.3 loader is required"
            );
            let layers = entry.enumerate_instance_layer_properties()?;
            ensure!(
                layers
                    .iter()
                    .any(|l| CStr::from_ptr(l.layer_name.as_ptr()) == LAYER),
                "VK_LAYER_KHRONOS_validation is required"
            );
            let global = entry.enumerate_instance_extension_properties(None)?;
            let layer_extensions = entry.enumerate_instance_extension_properties(Some(LAYER))?;
            for required in [DEBUG_EXT, VALIDATION_EXT] {
                ensure!(
                    global
                        .iter()
                        .chain(&layer_extensions)
                        .any(|e| CStr::from_ptr(e.extension_name.as_ptr()) == required),
                    "required Vulkan instance extension {required:?} is unavailable"
                );
            }
            let layers = [LAYER.as_ptr()];
            let extensions = [DEBUG_EXT.as_ptr(), VALIDATION_EXT.as_ptr()];
            let app = vk::ApplicationInfo::default()
                .application_name(c"sv-prim native raster fixture")
                .api_version(vk::API_VERSION_1_3);
            let sync = [vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION];
            let mut validation =
                vk::ValidationFeaturesEXT::default().enabled_validation_features(&sync);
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
                .pfn_user_callback(Some(debug_callback))
                .user_data(Arc::as_ptr(messages).cast_mut().cast());
            let mut create_debug = debug_info;
            let info = vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_layer_names(&layers)
                .enabled_extension_names(&extensions)
                .push_next(&mut validation)
                .push_next(&mut create_debug);
            let instance = entry
                .create_instance(&info, None)
                .context("create Vulkan instance with sync validation")?;
            let debug = ash::ext::debug_utils::Instance::new(&entry, &instance);
            let mut owner = Self {
                _entry: entry,
                instance,
                debug,
                messenger: vk::DebugUtilsMessengerEXT::null(),
                _messages: messages.clone(),
            };
            owner.messenger = owner
                .debug
                .create_debug_utils_messenger(&debug_info, None)
                .context("create debug messenger")?;
            Ok(owner)
        }
    }
}

impl Drop for InstanceOwner {
    fn drop(&mut self) {
        unsafe {
            if self.messenger != vk::DebugUtilsMessengerEXT::null() {
                self.debug
                    .destroy_debug_utils_messenger(self.messenger, None);
            }
            // The vkCreateInstance pNext callback is active for vkDestroyInstance, too.
            self.instance.destroy_instance(None);
        }
    }
}

struct Gpu {
    device: Device,
    queue: vk::Queue,
    family: u32,
    memory: vk::PhysicalDeviceMemoryProperties,
    caps: DeviceCaps,
}

impl Gpu {
    fn new(instance: &Instance) -> Result<Self> {
        unsafe {
            for physical in instance.enumerate_physical_devices()? {
                let props = instance.get_physical_device_properties(physical);
                if props.api_version < vk::API_VERSION_1_3
                    || props.device_type == vk::PhysicalDeviceType::CPU
                {
                    continue;
                }
                let mut available = vk::PhysicalDeviceVulkan13Features::default();
                instance.get_physical_device_features2(
                    physical,
                    &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut available),
                );
                if available.dynamic_rendering != vk::TRUE || available.synchronization2 != vk::TRUE
                {
                    continue;
                }
                let Some(family) = instance
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .position(|q| {
                        q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                    })
                else {
                    continue;
                };
                let format_ok = |format, usage, side| {
                    instance
                        .get_physical_device_image_format_properties(
                            physical,
                            format,
                            vk::ImageType::TYPE_2D,
                            vk::ImageTiling::OPTIMAL,
                            usage,
                            vk::ImageCreateFlags::empty(),
                        )
                        .is_ok_and(|f| {
                            f.max_extent.width >= side
                                && f.max_extent.height >= side
                                && f.sample_counts.contains(vk::SampleCountFlags::TYPE_1)
                        })
                };
                if !format_ok(RGBA, COLOR_USE, SIDE)
                    || !format_ok(DEPTH, DEPTH_USE, SIDE)
                    || !format_ok(RGBA, TEX_USE, 2)
                {
                    continue;
                }
                let family = u32::try_from(family)?;
                let priorities = [1.0];
                let queues = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&priorities)];
                let core = vk::PhysicalDeviceFeatures::default();
                let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
                    .dynamic_rendering(true)
                    .synchronization2(true);
                let info = vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_features(&core)
                    .push_next(&mut v13);
                let device = instance
                    .create_device(physical, &info, None)
                    .context("create Vulkan 1.3 graphics device")?;
                let queue = device.get_device_queue(family, 0);
                println!(
                    "Vulkan device: {}",
                    CStr::from_ptr(props.device_name.as_ptr()).to_string_lossy()
                );
                return Ok(Self {
                    device,
                    queue,
                    family,
                    memory: instance.get_physical_device_memory_properties(physical),
                    caps: DeviceCaps::new(&props.limits, &core),
                });
            }
        }
        anyhow::bail!(
            "no Vulkan 1.3 GPU with graphics, dynamic rendering, synchronization2 and required RGBA8/D32 image usages"
        )
    }

    fn allocate(
        &self,
        req: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        let index = (0..self.memory.memory_type_count)
            .find(|&i| {
                req.memory_type_bits & (1 << i) != 0
                    && self.memory.memory_types[i as usize]
                        .property_flags
                        .contains(flags)
            })
            .with_context(|| format!("no compatible Vulkan memory type for {flags:?}"))?;
        Ok(unsafe {
            self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )
        }?)
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // Each Batch already retires its own in-flight resources before Gpu is dropped.
        unsafe { self.device.destroy_device(None) };
    }
}

struct Buffer {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    len: usize,
}

impl Buffer {
    fn new(gpu: &Gpu, usage: vk::BufferUsageFlags, len: usize) -> Result<Arc<Self>> {
        let device = &gpu.device;
        unsafe {
            let handle = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(len as u64)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let mut owner = Self {
                device: device.clone(),
                handle,
                memory: vk::DeviceMemory::null(),
                len,
            };
            owner.memory = gpu.allocate(
                device.get_buffer_memory_requirements(handle),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(handle, owner.memory, 0)?;
            Ok(Arc::new(owner))
        }
    }

    fn with_bytes(gpu: &Gpu, usage: vk::BufferUsageFlags, bytes: &[u8]) -> Result<Arc<Self>> {
        let out = Self::new(gpu, usage, bytes.len())?;
        unsafe {
            let mapped = out.device.map_memory(
                out.memory,
                0,
                out.len as u64,
                vk::MemoryMapFlags::empty(),
            )?;
            mapped
                .cast::<u8>()
                .copy_from_nonoverlapping(bytes.as_ptr(), out.len);
            out.device.unmap_memory(out.memory);
        }
        Ok(out)
    }

    fn read(&self) -> Result<Vec<u8>> {
        let mut bytes = vec![0u8; self.len];
        unsafe {
            let mapped = self.device.map_memory(
                self.memory,
                0,
                self.len as u64,
                vk::MemoryMapFlags::empty(),
            )?;
            bytes
                .as_mut_ptr()
                .copy_from_nonoverlapping(mapped.cast::<u8>(), self.len);
            self.device.unmap_memory(self.memory);
        }
        Ok(bytes)
    }

    fn slice(self: &Arc<Self>) -> BufferSlice {
        BufferSlice {
            buffer: self.handle,
            offset: 0,
            range: self.len as u64,
            lease: self.clone(),
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

struct Image {
    device: Device,
    handle: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    extent: vk::Extent3D,
    range: vk::ImageSubresourceRange,
}

impl Image {
    fn new(
        gpu: &Gpu,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
        side: u32,
    ) -> Result<Arc<Self>> {
        let device = &gpu.device;
        let extent = vk::Extent3D {
            width: side,
            height: side,
            depth: 1,
        };
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(aspect)
            .level_count(1)
            .layer_count(1);
        unsafe {
            let handle = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(extent)
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?;
            let mut owner = Self {
                device: device.clone(),
                handle,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
                format,
                usage,
                extent,
                range,
            };
            owner.memory = gpu.allocate(
                device.get_image_memory_requirements(handle),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            device.bind_image_memory(handle, owner.memory, 0)?;
            owner.view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(handle)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(range),
                None,
            )?;
            Ok(Arc::new(owner))
        }
    }

    fn binding(self: &Arc<Self>) -> NativeBinding {
        NativeBinding::Image {
            owner: "native raster fixture texture",
            role: if self
                .usage
                .contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            {
                ImageRole::Depth
            } else if self.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
                ImageRole::Color
            } else {
                ImageRole::Sampled
            },
            image: self.handle,
            view: self.view,
            format: self.format,
            extent: self.extent,
            usage: self.usage,
            range: self.range,
            dimensions: (1, 1),
            clear: None,
            lease: self.clone(),
        }
    }

    fn layers(&self) -> vk::ImageSubresourceLayers {
        vk::ImageSubresourceLayers::default()
            .aspect_mask(self.range.aspect_mask)
            .layer_count(1)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        let _ = chokes::forget_vk_image(TRACKER_KEY, self.handle);
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

struct Sampler(Device, vk::Sampler);
impl Sampler {
    fn new(device: &Device) -> Result<Arc<Self>> {
        let info = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::NEAREST)
            .min_filter(vk::Filter::NEAREST)
            .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE);
        Ok(Arc::new(Self(device.clone(), unsafe {
            device.create_sampler(&info, None)
        }?)))
    }
}
impl Drop for Sampler {
    fn drop(&mut self) {
        unsafe { self.0.destroy_sampler(self.1, None) };
    }
}

// Standalone completion owner for Recording: no engine frame slot or frame key.
struct Batch<'a> {
    gpu: &'a Gpu,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    in_flight: bool,
    leases: Vec<Lease>,
}

impl<'a> Batch<'a> {
    fn new(gpu: &'a Gpu) -> Result<Self> {
        let device = &gpu.device;
        unsafe {
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family),
                None,
            )?;
            let mut batch = Self {
                gpu,
                pool,
                cmd: vk::CommandBuffer::null(),
                fence: vk::Fence::null(),
                in_flight: false,
                leases: Vec::new(),
            };
            batch.cmd = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            batch.fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
            device.begin_command_buffer(
                batch.cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            Ok(batch)
        }
    }

    fn record(
        &mut self,
        frame: u64,
        body: impl FnOnce(&mut Recording<'_>) -> Result<()>,
    ) -> Result<()> {
        let mut retain = |lease| {
            self.leases.push(lease);
            Ok(())
        };
        body(&mut Recording {
            device: &self.gpu.device,
            command: self.cmd,
            frame,
            key: None,
            dynamic_rendering: false,
            retain: &mut retain,
        })
    }

    fn finish(mut self) -> Result<()> {
        let device = &self.gpu.device;
        unsafe {
            device.end_command_buffer(self.cmd)?;
            let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(self.cmd)];
            let submits = [vk::SubmitInfo2::default().command_buffer_infos(&commands)];
            device.queue_submit2(self.gpu.queue, &submits, self.fence)?;
            self.in_flight = true;
            device
                .wait_for_fences(&[self.fence], true, u64::MAX)
                .context("wait for raster readback")?;
            self.in_flight = false;
        }
        Ok(())
    }
}

impl Drop for Batch<'_> {
    fn drop(&mut self) {
        unsafe {
            if self.in_flight {
                // Error path after submission: drain before retiring command objects or leases.
                let _ = self.gpu.device.device_wait_idle();
            }
            self.gpu.device.destroy_fence(self.fence, None);
            self.gpu.device.destroy_command_pool(self.pool, None);
        }
        // Fields (retained pools/pipelines/resources) drop after command-buffer retirement.
    }
}

const fn extent() -> vk::Extent2D {
    vk::Extent2D {
        width: SIDE,
        height: SIDE,
    }
}
const fn area() -> vk::Rect2D {
    vk::Rect2D {
        offset: vk::Offset2D { x: 0, y: 0 },
        extent: extent(),
    }
}

fn affine(sx: f32, sy: f32, tx: f32, ty: f32) -> [f32; 16] {
    // GLSL matrices are column-major. W and Z remain the vertex's W=1 and Z.
    [
        sx, 0., 0., 0., 0., sy, 0., 0., 0., 0., 1., 0., tx, ty, 0., 1.,
    ]
}

// SAFETY: this fixture validates both modules with spirv-val before creation,
// enables Vulkan 1.3 dynamicRendering/synchronization2, queries real limits,
// and drops all pipeline and recording leases before destroying the device.
unsafe fn pipeline(gpu: &Gpu, vs: &[u32], fs: &[u32]) -> Result<Arc<RasterPipeline>> {
    use vk::{DescriptorType as DT, ShaderStageFlags as Stage};
    unsafe {
        RasterPipeline::create(
            &gpu.device,
            &PipelineDesc {
                vertex: ShaderStage {
                    spirv: vs,
                    entry: c"main",
                },
                fragment: Some(ShaderStage {
                    spirv: fs,
                    entry: c"main",
                }),
                vertex_bindings: &[vk::VertexInputBindingDescription {
                    binding: 0,
                    stride: 20,
                    input_rate: vk::VertexInputRate::VERTEX,
                }],
                vertex_attributes: &[
                    vk::VertexInputAttributeDescription {
                        location: 0,
                        binding: 0,
                        format: vk::Format::R32G32B32_SFLOAT,
                        offset: 0,
                    },
                    vk::VertexInputAttributeDescription {
                        location: 1,
                        binding: 0,
                        format: vk::Format::R32G32_SFLOAT,
                        offset: 12,
                    },
                ],
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                primitive_restart: false,
                color_formats: &[RGBA],
                blend: &[vk::PipelineColorBlendAttachmentState::default()
                    .color_write_mask(vk::ColorComponentFlags::RGBA)],
                blend_constants: [0.; 4],
                depth_stencil: Some(DepthStencil {
                    format: DEPTH,
                    depth_test: true,
                    depth_write: true,
                    depth_compare: vk::CompareOp::GREATER_OR_EQUAL,
                    stencil: None,
                }),
                raster: Raster {
                    cull: vk::CullModeFlags::NONE,
                    front_face: vk::FrontFace::COUNTER_CLOCKWISE,
                    depth_bias: None,
                },
                set_layouts: &[&[
                    LayoutBinding {
                        binding: 0,
                        ty: DT::UNIFORM_BUFFER,
                        count: 1,
                        stages: Stage::VERTEX,
                    },
                    LayoutBinding {
                        binding: 1,
                        ty: DT::COMBINED_IMAGE_SAMPLER,
                        count: 1,
                        stages: Stage::FRAGMENT,
                    },
                ]],
                push_ranges: &[vk::PushConstantRange {
                    stage_flags: Stage::VERTEX,
                    offset: 0,
                    size: 64,
                }],
                caps: gpu.caps,
            },
        )
    }
}

struct Scene {
    pipeline: Arc<RasterPipeline>,
    vertex: Arc<Buffer>,
    near_indices: Arc<Buffer>,
    far_indices: Arc<Buffer>,
    texture: Arc<Image>,
    sampler: Arc<Sampler>,
}

impl Scene {
    fn draws(&self, camera: &Arc<Buffer>) -> Result<[NativeDraw; 2]> {
        use vk::DescriptorType as DT;
        let draw = |indices: &Arc<Buffer>, ty, model: [f32; 16]| {
            self.pipeline.prepare(DrawSpec {
                vertex: vec![(0, self.vertex.slice())],
                index: Some((indices.slice(), ty)),
                descriptors: vec![
                    DescriptorWrite {
                        set: 0,
                        binding: 0,
                        ty: DT::UNIFORM_BUFFER,
                        sampler: vk::Sampler::null(),
                        resource: DescriptorResource::Buffer(camera.slice()),
                    },
                    DescriptorWrite {
                        set: 0,
                        binding: 1,
                        ty: DT::COMBINED_IMAGE_SAMPLER,
                        sampler: self.sampler.1,
                        resource: DescriptorResource::Image {
                            binding: self.texture.binding(),
                            layout_use: ImageUse::Sampled,
                        },
                    },
                ],
                push: vec![PushConstants {
                    stages: vk::ShaderStageFlags::VERTEX,
                    offset: 0,
                    bytes: model.into_iter().flat_map(f32::to_ne_bytes).collect(),
                }],
                call: DrawCall::Indexed {
                    index_count: 6,
                    first_index: 0,
                    vertex_offset: 0,
                    instances: 1,
                },
                viewport: vk::Viewport::default()
                    .width(SIDE as f32)
                    .height(SIDE as f32)
                    .min_depth(0.)
                    .max_depth(1.),
                scissor: area(),
                leases: vec![self.sampler.clone()],
            })
        };
        // Submit near first: wrong, disabled, or non-writing depth lets the far draw win.
        Ok([
            draw(
                &self.near_indices,
                vk::IndexType::UINT32,
                affine(0.1875, 0.1875, -0.125, 0.),
            )?,
            draw(
                &self.far_indices,
                vk::IndexType::UINT16,
                affine(0.625, 0.5625, -0.125, -0.0625),
            )?,
        ])
    }
}

fn run(messages: &Arc<Messages>, vs: &[u32], fs: &[u32]) -> Result<[Vec<u8>; 2]> {
    let instance = InstanceOwner::new(messages)?;
    let gpu = Gpu::new(&instance.instance)?;
    let positions_uv: [[f32; 5]; 8] = [
        [-1., -1., 0.2, 0., 0.],
        [1., -1., 0.4, 1., 0.],
        [1., 1., 0.4, 1., 1.],
        [-1., 1., 0.2, 0., 1.],
        [-1., -1., 0.8, 0.75, 0.75],
        [1., -1., 0.6, 0.75, 0.75],
        [1., 1., 0.6, 0.75, 0.75],
        [-1., 1., 0.8, 0.75, 0.75],
    ];
    let verts: Vec<_> = positions_uv
        .into_iter()
        .flatten()
        .flat_map(f32::to_ne_bytes)
        .collect();
    let near: Vec<_> = [4u32, 5, 6, 6, 7, 4]
        .into_iter()
        .flat_map(u32::to_ne_bytes)
        .collect();
    let far: Vec<_> = [0u16, 1, 2, 2, 3, 0]
        .into_iter()
        .flat_map(u16::to_ne_bytes)
        .collect();
    let scene = Scene {
        // SAFETY: shader modules passed spirv-val and Gpu enabled the required features.
        pipeline: unsafe { pipeline(&gpu, vs, fs)? },
        vertex: Buffer::with_bytes(&gpu, vk::BufferUsageFlags::VERTEX_BUFFER, &verts)?,
        near_indices: Buffer::with_bytes(&gpu, vk::BufferUsageFlags::INDEX_BUFFER, &near)?,
        far_indices: Buffer::with_bytes(&gpu, vk::BufferUsageFlags::INDEX_BUFFER, &far)?,
        texture: Image::new(&gpu, RGBA, TEX_USE, vk::ImageAspectFlags::COLOR, 2)?,
        sampler: Sampler::new(&gpu.device)?,
    };
    let staging = Buffer::with_bytes(
        &gpu,
        vk::BufferUsageFlags::TRANSFER_SRC,
        TEXELS.as_flattened(),
    )?;
    let a = render(&gpu, &scene, 1, affine(1., 1., 0., 0.), Some(staging))?;
    let b = render(&gpu, &scene, 2, affine(1., 1., 0.375, -0.125), None)?;
    Ok([a, b])
}

fn render(
    gpu: &Gpu,
    scene: &Scene,
    frame: u64,
    camera: [f32; 16],
    upload: Option<Arc<Buffer>>,
) -> Result<Vec<u8>> {
    let camera: Vec<_> = camera.into_iter().flat_map(f32::to_ne_bytes).collect();
    let camera = Buffer::with_bytes(gpu, vk::BufferUsageFlags::UNIFORM_BUFFER, &camera)?;
    let draws = scene.draws(&camera)?;
    // Fresh offscreen targets each frame; sharing only the read-only texture/geometry.
    let color = Image::new(gpu, RGBA, COLOR_USE, vk::ImageAspectFlags::COLOR, SIDE)?;
    let depth = Image::new(gpu, DEPTH, DEPTH_USE, vk::ImageAspectFlags::DEPTH, SIDE)?;
    let readback = Buffer::new(
        gpu,
        vk::BufferUsageFlags::TRANSFER_DST,
        (SIDE * SIDE * 4) as usize,
    )?;
    let mut batch = Batch::new(gpu)?;
    batch
        .leases
        .extend([color.clone() as Lease, depth.clone(), readback.clone()]);
    // The draw recorder must retain its inputs after the temporary NativeDraws disappear.
    drop(camera);
    let camera_lease = match &draws[0].descriptors[0].resource {
        DescriptorResource::Buffer(slice) => Arc::downgrade(&slice.lease),
        _ => unreachable!("binding 0 is the per-frame camera UBO"),
    };
    batch.record(frame, |rec| {
        let d = rec.device;
        let cb = rec.command;
        if let Some(staging) = upload {
            // Real producer and layout tracking: queue the transfer in the tracker's
            // TRANSFER_DST layout, then let prepare_reads emit copy->sample sync.
            chokes::use_image(
                rec,
                TRACKER_KEY,
                &scene.texture.binding(),
                ImageUse::TransferDst,
            )?;
            unsafe {
                d.cmd_copy_buffer_to_image(
                    cb,
                    staging.handle,
                    scene.texture.handle,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[vk::BufferImageCopy::default()
                        .image_subresource(scene.texture.layers())
                        .image_extent(scene.texture.extent)],
                );
            }
            (rec.retain)(staging)?;
        }
        // Exercise the production native scope service, including STORE -> LOAD
        // hazards across scopes. The near quad is drawn first; the far quad must
        // not overwrite it when the second scope loads the same depth image.
        for (index, draw) in draws.iter().enumerate() {
            let scope = Scope {
                colors: vec![Some(ColorTarget {
                    binding: color.binding(),
                    load: if index == 0 {
                        Load::Clear(vk::ClearColorValue {
                            float32: [0., 0., 0., 1.],
                        })
                    } else {
                        Load::Load
                    },
                })],
                depth: Some(DepthTarget {
                    binding: depth.binding(),
                    load: if index == 0 {
                        Load::Clear(vk::ClearDepthStencilValue {
                            depth: 0.,
                            stencil: 0,
                        })
                    } else {
                        Load::Load
                    },
                }),
                extent: extent(),
            };
            // SAFETY: real single-sample targets match the created pipeline,
            // uploaded sampled contents were registered above, and all leases
            // are retained until Batch's fence signals.
            unsafe { raster_record::record(rec, TRACKER_KEY, draw, &scope, &[RGBA], Some(DEPTH))? };
        }

        let to_copy = vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(color.handle)
            .subresource_range(color.range);
        let to_host = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ);
        unsafe {
            d.cmd_pipeline_barrier2(
                cb,
                &vk::DependencyInfo::default().image_memory_barriers(&[to_copy]),
            );
            d.cmd_copy_image_to_buffer(
                cb,
                color.handle,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.handle,
                &[vk::BufferImageCopy::default()
                    .image_subresource(color.layers())
                    .image_extent(color.extent)],
            );
            d.cmd_pipeline_barrier2(
                cb,
                &vk::DependencyInfo::default().memory_barriers(&[to_host]),
            );
        }
        Ok(())
    })?;
    drop(draws);
    ensure!(
        camera_lease.strong_count() > 0,
        "record_in_scope did not retain the camera UBO"
    );
    batch.finish()?;
    ensure!(
        camera_lease.strong_count() == 0,
        "completed batch did not release the camera UBO"
    );
    readback.read()
}
