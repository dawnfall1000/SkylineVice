//! Row 180 C26: the mode-2 display slice planner `064D8988 -> 03863E50 -> 038645A0 ->
//! 03864662 (CALL 03864800)` and its per-slice view loop `03864750..03864771`.
//!
//! Engine boundary: `03864800(edi levels, esi size)` is where the engine still owns the
//! operation and its inputs. It decides the reflection-probe/display bank (quality byte
//! `0BED56EC`, size and level count from `038645A0`, the shadow size word `0BED22B8` and
//! the title scene flag `0BF1A5A8`) and builds each resource through `03868800 -> 03868860`
//! (keyed target; `desc14 = {w,h,layers,dim,fmt,layout,samples,mips,options,optbyte}`),
//! `08543290` (keyed depth), `01BCA490` and `01BC9780` (views) and `0386A650` (depth key).
//! Console state starts inside those callees, so this owner computes the whole bank from
//! the engine inputs and creates Vulkan images/views; all guest publications stay null.
//!
//! Recovered recipes, by stock order (quality byte 0 unless noted; ELF cells):
//!  BEFBC40 cube-compatible array, key 0x940025, `S x S`, 96 layers (16 probes x 6 faces),
//!          engine 0x1A, `levels` mips, usage word 0xA8; BEFBC58 all-mip all-layer array view
//!          (seed `{2,0,15,0}`, layers 0xFFF); BEFBBF8 first-cube view (layers 6).
//!  0D6FF3F8 (both qualities) key 0x6E0025, 128 x 128, 1 layer, engine 0x0A, 7 mips; usage
//!          0x28, or 0xA8 when `[0BF1A5A8] != 0`.
//!  BEFBC00/08/10 key 0x6A0025, `S x S`, 6 layers, 1 mip, engines 0x1D/0x1C/0x1A, usage 0x28.
//!  BEFBC18 `08543290` depth key 0x6A0025, `W x W` (W = word 0BED22B8), 6 layers, engine 0x14,
//!          options 1, flags 0x48.
//!  BEFBC70 cube key 0x3E0025, `S x S`, 6 layers, engine 0x1A, `levels` mips, usage 0xA8,
//!          views BEFBC80..A8 (six single-face 2D) and BEFBC78 (cube).
//!  BEFBCB0 `0386A650` depth key 0x270025, `S x S`, engine 0x14, flags 0x48.
//!  slice table BEFBC48 (CPU array, stock): `levels * 16` cube views of BEFBC40, index
//!          `level*16 + j`: mip `level`, 1 mip, layers `[6j, 6j+6)`.
//!
//! Stock failure paths kept: invalid shapes (zero width/height, level count outside the mip
//! chain) return STOCK so `03868860`/`08543290` return null and the title's own INT 41
//! assertions run (`03864D42..7C`, `038647F3`); a Vulkan failure is a focused stop.

use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::vk_device::with_startup_device;
use crate::vk_formats::{EngineVkFormat, engine_depth_attachment_to_vk, engine_format_to_vk};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;
/// Prepare-call guard only: the mip chain was generated natively; skip the stock `call 01987B40`.
const MIPPED: u32 = 3;
const ELF_TO_PE: usize = 0x10000;

// Guest cells (ELF VAs).
pub(crate) const BANK_ROOT: usize = 0x0BEF_BC40;
pub(crate) const BANK_VIEW_ALL: usize = 0x0BEF_BC58;
pub(crate) const BANK_VIEW_FIRST: usize = 0x0BEF_BBF8;
pub(crate) const LUT: usize = 0x0D6F_F3F8;
pub(crate) static FACE_A: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26SkipReadersGlobal75"));
pub(crate) static FACE_B: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26SkipReadersGlobal78"));
pub(crate) static FACE_C: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26SkipReadersGlobal81"));
pub(crate) static FACE_DEPTH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26PresenceGlobal10"));
pub(crate) static CUBE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26PrepareCallsGlobal114"));
pub(crate) const CUBE_VIEW: usize = 0x0BEF_BC78;
pub(crate) const CUBE_FACES: [usize; 6] = [
    0x0BEF_BC80,
    0x0BEF_BC88,
    0x0BEF_BC90,
    0x0BEF_BC98,
    0x0BEF_BCA0,
    0x0BEF_BCA8,
];
pub(crate) const CUBE_DEPTH: usize = 0x0BEF_BCB0;
/// Every guest cell the stock planner publishes; all must read null for a native plan.
pub(crate) static ALL_CELLS: std::sync::LazyLock<[usize; 16]> = std::sync::LazyLock::new(|| [
    BANK_ROOT,
    BANK_VIEW_ALL,
    BANK_VIEW_FIRST,
    LUT,
    *FACE_A,
    *FACE_B,
    *FACE_C,
    *FACE_DEPTH,
    *CUBE,
    CUBE_VIEW,
    CUBE_FACES[0],
    CUBE_FACES[1],
    CUBE_FACES[2],
    CUBE_FACES[3],
    CUBE_FACES[4],
    CUBE_DEPTH,
]);
const CELL_FACE5: usize = CUBE_FACES[5];

const QUALITY: usize = 0x0BED_56EC;
const SHADOW_SIZE: usize = 0x0BED_22B8;
static SCENE_FLAG: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_imEffect"));
/// ELF addresses of the 16-byte request constants the stock planner loads (verified by the
/// installer preflight and re-read at plan time).
const CLEAR_SEED: usize = 0x09AB_2320; // (0, 0, 0, 1.0f)
static SEED_ALL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimaryCompanionViewRequestSeed")); // (2, 0, 15, 0)
static SEED_FACE: std::sync::LazyLock<[usize; 6]> =
    std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180P2C11ContAnchorsTable11") as _),
    0x09AB_F590,
    0x09AB_8510,
    0x09AC_28C0,
    0x09AA_A7E0,
    0x09AA_C220,
]);
static RETURN_PLANNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26ReturnPlanner")); // CALL 03863E9D (03863E50 -> 038645A0) returns here
static RETURN_ROW_CALL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26AnchorsAnchor18")); // 064D8988 -> 03863E50 (row 180 C26)
static RETURN_RESIZE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C26AnchorsAnchor19")); // 06472240 -> 038645A0

// ---------------------------------------------------------------------------
// Pure planner
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dim {
    Tex2D,
    Cube,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImageRecipe {
    pub(crate) slot: usize,
    pub(crate) role: &'static str,
    /// `(last_pass << 16) | first_pass` as passed to `03868800`/`08543290`/`0386A650`.
    pub(crate) key: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) layers: u32,
    pub(crate) dim: Dim,
    pub(crate) engine_format: u8,
    pub(crate) mips: u32,
    /// Title usage word after `03868800`/`03868860` (`0x08` sampled, `0x20` color
    /// attachment, `0x40` depth attachment, `0x80` storage).
    pub(crate) flags: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewRecipe {
    /// Guest cell for named views; 0 for slice-table entries.
    pub(crate) slot: usize,
    pub(crate) role: &'static str,
    pub(crate) parent: usize,
    /// Request seed `{selector, first mip, mip count, first layer}` plus layer count.
    pub(crate) selector: u32,
    pub(crate) mip: u32,
    pub(crate) mips: u32,
    pub(crate) layer: u32,
    pub(crate) layers: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Inputs {
    /// `byte [0BED56EC] != 0`.
    pub(crate) quality: bool,
    /// EDI of `03864800` (mips of the cube roots).
    pub(crate) levels: u32,
    /// ESI of `03864800` (square size).
    pub(crate) size: u32,
    /// `word [0BED22B8]` (depth array size).
    pub(crate) shadow_size: u32,
    /// `qword [0BF1A5A8] != 0` (the `03868823` flag read).
    pub(crate) scene_flag: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) images: Vec<ImageRecipe>,
    pub(crate) views: Vec<ViewRecipe>,
}

/// The usage word of `03868800` + `03868860` for a color target.
pub(crate) fn color_flags(option_byte: u8, mips: u32, base: u32, scene_flag: bool) -> u32 {
    let narrow = (u32::from(option_byte & 0x10) << 3) | base | 0x28;
    let wide = base | 0xA8;
    (if scene_flag && mips >= 2 {
        wide
    } else {
        narrow
    }) | 0x28
}

fn chain(size: u32) -> u32 {
    32 - size.max(1).leading_zeros()
}

/// `Err` means the stock call would fail (null return and the title's INT 41); the caller
/// then replays stock unchanged.
pub(crate) fn plan(i: Inputs) -> Result<Plan> {
    ensure!(
        i.size > 0 && i.size <= 0xFFFF && i.shadow_size > 0 && i.shadow_size <= 0xFFFF,
        "stock rejects zero or out-of-range target size"
    );
    ensure!(
        i.levels >= 1 && i.levels <= chain(i.size),
        "mip count {} outside the {}-level chain of {}",
        i.levels,
        chain(i.size),
        i.size
    );
    let mut p = Plan::default();
    let image = |slot, role, key, w, h, layers, dim, fmt, mips, flags| ImageRecipe {
        slot,
        role,
        key,
        width: w,
        height: h,
        layers,
        dim,
        engine_format: fmt,
        mips,
        flags,
    };
    let view = |slot, role, parent, mip, mips, layer, layers| ViewRecipe {
        slot,
        role,
        parent,
        selector: 2,
        mip,
        mips,
        layer,
        layers,
    };
    let s = i.size;
    if !i.quality {
        p.images.push(image(
            BANK_ROOT,
            "probe cube array",
            0x0094_0025,
            s,
            s,
            96,
            Dim::Cube,
            0x1A,
            i.levels,
            color_flags(0x10, i.levels, 0, i.scene_flag),
        ));
        p.views.push(view(
            BANK_VIEW_ALL,
            "probe array, all mips and layers",
            BANK_ROOT,
            0,
            15,
            0,
            0xFFF,
        ));
        p.views.push(view(
            BANK_VIEW_FIRST,
            "probe cube 0, all mips",
            BANK_ROOT,
            0,
            15,
            0,
            6,
        ));
    }
    p.images.push(image(
        LUT,
        "128x128 lookup",
        0x006E_0025,
        128,
        128,
        1,
        Dim::Tex2D,
        0x0A,
        7,
        color_flags(0, 7, 0, i.scene_flag),
    ));
    if i.quality {
        return Ok(p);
    }
    for (slot, role, fmt) in [
        ((*FACE_A), "faces, sRGB", 0x1D),
        ((*FACE_B), "faces, UNORM", 0x1C),
        ((*FACE_C), "faces, R11G11B10F", 0x1A),
    ] {
        p.images.push(image(
            slot,
            role,
            0x006A_0025,
            s,
            s,
            6,
            Dim::Tex2D,
            fmt,
            1,
            color_flags(0, 1, 0, i.scene_flag),
        ));
    }
    p.images.push(image(
        (*FACE_DEPTH),
        "face depth array",
        0x006A_0025,
        i.shadow_size,
        i.shadow_size,
        6,
        Dim::Tex2D,
        0x14,
        1,
        0x48,
    ));
    p.images.push(image(
        (*CUBE),
        "capture cube",
        0x003E_0025,
        s,
        s,
        6,
        Dim::Cube,
        0x1A,
        i.levels,
        color_flags(0x10, i.levels, 0, i.scene_flag),
    ));
    for (n, &slot) in CUBE_FACES.iter().enumerate() {
        p.views
            .push(view(slot, "capture cube face", (*CUBE), 0, 1, n as u32, 1));
    }
    p.views
        .push(view(CUBE_VIEW, "capture cube, mip 0", (*CUBE), 0, 1, 0, 6));
    p.images.push(image(
        CUBE_DEPTH,
        "capture depth",
        0x0027_0025,
        s,
        s,
        1,
        Dim::Tex2D,
        0x14,
        1,
        0x48,
    ));
    Ok(p)
}

/// The per-slice recipe of the loop at `03864704`: one cube view per probe and level.
pub(crate) fn slice_recipes(levels: u32) -> Vec<(u32, ViewRecipe)> {
    let mut out = Vec::new();
    for level in 0..levels {
        for j in 0..16 {
            out.push((
                level * 16 + j,
                ViewRecipe {
                    slot: 0,
                    role: "probe cube slice",
                    parent: BANK_ROOT,
                    selector: 2,
                    mip: level,
                    mips: 1,
                    layer: 6 * j,
                    layers: 6,
                },
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Vulkan resources
// ---------------------------------------------------------------------------

pub(crate) struct NativeImage {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    sampled: vk::ImageView,
    attachments: Vec<vk::ImageView>,
    storage: Option<vk::ImageView>,
    pub(crate) recipe: ImageRecipe,
    pub(crate) format: vk::Format,
    pub(crate) generation: u64,
}

impl Drop for NativeImage {
    fn drop(&mut self) {
        unsafe {
            for view in self.attachments.drain(..) {
                self.device.destroy_image_view(view, None);
            }
            if let Some(view) = self.storage.take() {
                self.device.destroy_image_view(view, None);
            }
            self.device.destroy_image_view(self.sampled, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

impl NativeImage {
    pub(crate) fn image(&self) -> vk::Image {
        self.image
    }
    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.sampled
    }
    /// Mip 0, one layer; present for every image.
    pub(crate) fn attachment_view(&self, layer: u32) -> Option<vk::ImageView> {
        self.attachments.get(layer as usize).copied()
    }
    pub(crate) fn storage_view(&self) -> Option<vk::ImageView> {
        self.storage
    }
    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

pub(crate) struct NativeView {
    device: Device,
    view: vk::ImageView,
    pub(crate) recipe: ViewRecipe,
    pub(crate) view_type: vk::ImageViewType,
    // Keeps the backing alive until the view is destroyed.
    parent: Arc<NativeImage>,
}

impl Drop for NativeView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

impl NativeView {
    pub(crate) fn view(&self) -> vk::ImageView {
        self.view
    }
    pub(crate) fn parent(&self) -> &Arc<NativeImage> {
        &self.parent
    }
    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

fn memory_type(memory: &vk::PhysicalDeviceMemoryProperties, bits: u32) -> Result<u32> {
    memory
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .find(|(index, ty)| {
            bits & (1 << index) != 0
                && ty
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                && !ty.property_flags.intersects(
                    vk::MemoryPropertyFlags::PROTECTED | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
                )
        })
        .map(|(index, _)| index as u32)
        .context("no device-local memory type")
}

fn image_formats(recipe: &ImageRecipe) -> Result<(EngineVkFormat, bool)> {
    let depth = recipe.flags & 0x40 != 0;
    let format = if depth {
        engine_depth_attachment_to_vk(recipe.engine_format)
    } else {
        engine_format_to_vk(recipe.engine_format, 0)
    };
    Ok((
        format.with_context(|| {
            format!(
                "engine format {:#04x} has no Vulkan mapping",
                recipe.engine_format
            )
        })?,
        depth,
    ))
}

fn image_usage(recipe: &ImageRecipe, depth: bool) -> Result<vk::ImageUsageFlags> {
    const KNOWN: u32 = 0x28 | 0x40 | 0x80;
    ensure!(
        recipe.flags & !KNOWN == 0,
        "unknown usage word {:#x}",
        recipe.flags
    );
    let mut usage = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
    if recipe.flags & 0x08 != 0 {
        usage |= vk::ImageUsageFlags::SAMPLED;
    }
    if depth {
        usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
    } else if recipe.flags & 0x20 != 0 {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    if recipe.flags & 0x80 != 0 {
        usage |= vk::ImageUsageFlags::STORAGE;
    }
    Ok(usage)
}

fn default_view_type(recipe: &ImageRecipe) -> vk::ImageViewType {
    match (recipe.dim, recipe.layers) {
        (Dim::Cube, 6) => vk::ImageViewType::CUBE,
        (Dim::Cube, _) => vk::ImageViewType::CUBE_ARRAY,
        (Dim::Tex2D, 1) => vk::ImageViewType::TYPE_2D,
        (Dim::Tex2D, _) => vk::ImageViewType::TYPE_2D_ARRAY,
    }
}

fn aspect(format: &EngineVkFormat, depth: bool, sampled: bool) -> vk::ImageAspectFlags {
    if depth && sampled {
        vk::ImageAspectFlags::DEPTH
    } else {
        format.aspect
    }
}

unsafe fn create_image(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    recipe: &ImageRecipe,
    generation: u64,
) -> Result<NativeImage> {
    let (format, depth) = image_formats(recipe)?;
    let usage = image_usage(recipe, depth)?;
    unsafe {
        let features = instance
            .get_physical_device_format_properties(physical, format.format)
            .optimal_tiling_features;
        let checked = usage & !vk::ImageUsageFlags::SAMPLED;
        format
            .check_optimal_features(features, checked, vk::FormatFeatureFlags::empty())
            .map_err(|error| anyhow::anyhow!("{:?}: {error}", format.format))?;
        if usage.contains(vk::ImageUsageFlags::SAMPLED) {
            ensure!(
                features.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE),
                "{:?} lacks SAMPLED_IMAGE",
                format.format
            );
        }
        let cube = recipe.dim == Dim::Cube;
        ensure!(
            !cube || recipe.layers % 6 == 0,
            "cube layers {}",
            recipe.layers
        );
        let flags = if cube {
            vk::ImageCreateFlags::CUBE_COMPATIBLE
        } else {
            vk::ImageCreateFlags::empty()
        };
        let limits = instance
            .get_physical_device_image_format_properties(
                physical,
                format.format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                flags,
            )
            .with_context(|| format!("{:?} usage {usage:?} unsupported", format.format))?;
        ensure!(
            recipe.width <= limits.max_extent.width
                && recipe.height <= limits.max_extent.height
                && recipe.mips <= limits.max_mip_levels
                && recipe.layers <= limits.max_array_layers,
            "{recipe:?} exceeds {limits:?}"
        );
        let info = vk::ImageCreateInfo::default()
            .flags(flags)
            .image_type(vk::ImageType::TYPE_2D)
            .format(format.format)
            .extent(vk::Extent3D {
                width: recipe.width,
                height: recipe.height,
                depth: 1,
            })
            .mip_levels(recipe.mips)
            .array_layers(recipe.layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = device
            .create_image(&info, None)
            .context("create C26 image")?;
        let cleanup = |device: &Device, views: &[vk::ImageView], memory: vk::DeviceMemory| {
            for &v in views {
                device.destroy_image_view(v, None);
            }
            device.destroy_image(image, None);
            if memory != vk::DeviceMemory::null() {
                device.free_memory(memory, None);
            }
        };
        let requirements = device.get_image_memory_requirements(image);
        let props = instance.get_physical_device_memory_properties(physical);
        let index = match memory_type(&props, requirements.memory_type_bits) {
            Ok(index) => index,
            Err(error) => {
                cleanup(device, &[], vk::DeviceMemory::null());
                return Err(error);
            }
        };
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
        let memory = match device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(index)
                .push_next(&mut dedicated),
            None,
        ) {
            Ok(memory) => memory,
            Err(error) => {
                cleanup(device, &[], vk::DeviceMemory::null());
                return Err(error).context("allocate C26 image memory");
            }
        };
        if let Err(error) = device.bind_image_memory(image, memory, 0) {
            cleanup(device, &[], memory);
            return Err(error).context("bind C26 image memory");
        }
        let mut views: Vec<vk::ImageView> = Vec::new();
        let make = |ty: vk::ImageViewType,
                    aspect_mask: vk::ImageAspectFlags,
                    mip: u32,
                    mips: u32,
                    layer: u32,
                    layers: u32,
                    identity: bool|
         -> Result<vk::ImageView> {
            let mut info = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(ty)
                .format(format.format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask,
                    base_mip_level: mip,
                    level_count: mips,
                    base_array_layer: layer,
                    layer_count: layers,
                });
            if !identity {
                info = info.components(format.swizzle);
            }
            device
                .create_image_view(&info, None)
                .context("create C26 view")
        };
        let build = (|| -> Result<(vk::ImageView, Vec<vk::ImageView>, Option<vk::ImageView>)> {
            let sampled = make(
                default_view_type(recipe),
                aspect(&format, depth, true),
                0,
                recipe.mips,
                0,
                recipe.layers,
                false,
            )?;
            views.push(sampled);
            let mut attachments = Vec::new();
            if usage.intersects(
                vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            ) {
                for layer in 0..recipe.layers {
                    let v = make(
                        vk::ImageViewType::TYPE_2D,
                        format.aspect,
                        0,
                        1,
                        layer,
                        1,
                        true,
                    )?;
                    views.push(v);
                    attachments.push(v);
                }
            }
            let storage = if usage.contains(vk::ImageUsageFlags::STORAGE) {
                let v = make(
                    vk::ImageViewType::TYPE_2D_ARRAY,
                    format.aspect,
                    0,
                    1,
                    0,
                    recipe.layers,
                    true,
                )?;
                views.push(v);
                Some(v)
            } else {
                None
            };
            Ok((sampled, attachments, storage))
        })();
        match build {
            Ok((sampled, attachments, storage)) => Ok(NativeImage {
                device: device.clone(),
                image,
                memory,
                sampled,
                attachments,
                storage,
                recipe: *recipe,
                format: format.format,
                generation,
            }),
            Err(error) => {
                cleanup(device, &views, memory);
                Err(error)
            }
        }
    }
}

fn view_type_for(parent: &ImageRecipe, layers: u32) -> Result<vk::ImageViewType> {
    Ok(match (parent.dim, layers) {
        (_, 1) => vk::ImageViewType::TYPE_2D,
        (Dim::Cube, 6) => vk::ImageViewType::CUBE,
        (Dim::Cube, n) if n % 6 == 0 => vk::ImageViewType::CUBE_ARRAY,
        (Dim::Tex2D, _) => vk::ImageViewType::TYPE_2D_ARRAY,
        (Dim::Cube, n) => bail!("{n} layers is not a cube slice"),
    })
}

unsafe fn create_view(
    device: &Device,
    parent: &Arc<NativeImage>,
    recipe: &ViewRecipe,
) -> Result<NativeView> {
    ensure!(
        recipe.selector == 2,
        "unknown view selector {}",
        recipe.selector
    );
    let p = &parent.recipe;
    ensure!(
        recipe.mip < p.mips && recipe.layer < p.layers,
        "{recipe:?} outside the backing"
    );
    // The engine clamps an over-long count (15 mips, 0xFFF layers) to the backing.
    let mips = recipe.mips.min(p.mips - recipe.mip);
    let layers = if recipe.layers >= 0xFFF {
        p.layers - recipe.layer
    } else {
        recipe.layers
    };
    ensure!(
        layers >= 1 && recipe.layer + layers <= p.layers,
        "{recipe:?} layer range"
    );
    let view_type = view_type_for(p, layers)?;
    let (format, depth) = image_formats(p)?;
    let info = vk::ImageViewCreateInfo::default()
        .image(parent.image)
        .view_type(view_type)
        .format(parent.format)
        .components(format.swizzle)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: aspect(&format, depth, true),
            base_mip_level: recipe.mip,
            level_count: mips,
            base_array_layer: recipe.layer,
            layer_count: layers,
        });
    let view = unsafe { device.create_image_view(&info, None) }.context("create C26 slice view")?;
    Ok(NativeView {
        device: device.clone(),
        view,
        recipe: *recipe,
        view_type,
        parent: parent.clone(),
    })
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Bank {
    reader_bindings: Mutex<BTreeMap<ReaderView, crate::startup_reader_chokes::NativeBinding>>,
    generation: u64,
    quality: bool,
    levels: u32,
    images: BTreeMap<usize, Arc<NativeImage>>,
    views: BTreeMap<usize, Arc<NativeView>>,
    slices: BTreeMap<u32, Arc<NativeView>>,
}

static BANKS: Mutex<BTreeMap<usize, Bank>> = Mutex::new(BTreeMap::new());
static GENERATION: Mutex<u64> = Mutex::new(0);

fn banks() -> Result<std::sync::MutexGuard<'static, BTreeMap<usize, Bank>>> {
    BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("C26 bank lock poisoned"))
}

pub(crate) fn acquire_image(image: usize, slot: usize) -> Option<Arc<NativeImage>> {
    banks().ok()?.get(&image)?.images.get(&slot).cloned()
}

pub(crate) fn acquire_view(image: usize, slot: usize) -> Option<Arc<NativeView>> {
    banks().ok()?.get(&image)?.views.get(&slot).cloned()
}

pub(crate) fn acquire_slice(image: usize, index: u32) -> Option<Arc<NativeView>> {
    banks().ok()?.get(&image)?.slices.get(&index).cloned()
}

/// Called from `retire_prim_owners` before the device is destroyed.
pub(crate) fn retire_device() -> bool {
    match BANKS.lock() {
        Ok(mut banks) => {
            let live = !banks.is_empty();
            banks.clear();
            live
        }
        Err(poisoned) => {
            poisoned.into_inner().clear();
            true
        }
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn ReadProcessMemory(
        process: *mut std::ffi::c_void,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

fn read_bytes<const N: usize>(address: usize) -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    let mut read = 0;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            bytes.as_mut_ptr(),
            N,
            &mut read,
        )
    };
    ensure!(ok != 0 && read == N, "unreadable guest memory {address:#x}");
    Ok(bytes)
}

fn guest<const N: usize>(image: usize, elf: usize) -> Result<[u8; N]> {
    read_bytes(
        image
            .checked_add(ELF_TO_PE + elf)
            .context("guest overflow")?,
    )
}

fn raw<const N: usize>(address: usize) -> Result<[u8; N]> {
    read_bytes(address)
}

fn cells_cold(image: usize) -> Result<bool> {
    for &cell in ALL_CELLS.iter().chain(std::iter::once(&CELL_FACE5)) {
        if guest::<8>(image, cell)? != [0; 8] {
            return Ok(false);
        }
    }
    Ok(true)
}

fn verify_constants(image: usize) -> Result<()> {
    let seed = |a| guest::<16>(image, a);
    ensure!(
        seed(CLEAR_SEED)? == [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80, 0x3f],
        "clear seed"
    );
    let all = seed((*SEED_ALL))?;
    ensure!(
        all[..4] == 2u32.to_le_bytes()
            && all[4..8] == [0; 4]
            && all[8..12] == 15u32.to_le_bytes()
            && all[12..] == [0; 4],
        "view seed"
    );
    for (n, &a) in SEED_FACE.iter().enumerate() {
        let s = seed(a)?;
        let mut expect = [0u8; 16];
        expect[..4].copy_from_slice(&2u32.to_le_bytes());
        expect[8..12].copy_from_slice(&1u32.to_le_bytes());
        expect[12..].copy_from_slice(&(n as u32).to_le_bytes());
        ensure!(s == expect, "face seed {n}");
    }
    Ok(())
}

fn word(image: usize, elf: usize) -> Result<u32> {
    Ok(u32::from(u16::from_le_bytes(guest::<2>(image, elf)?)))
}

/// The mapped image base derived from the planner call's saved return word, when the call
/// comes from an admitted chain: `03863E9D` under the row 180 `064D8988` call (via the saved
/// RBP) or `06472622` (the exact resize caller). Anything else replays stock.
fn ancestry(rbp: usize) -> Result<Option<usize>> {
    let ret = usize::from_le_bytes(raw::<8>(rbp.checked_add(8).context("rbp")?)?);
    let base = |ret: usize, elf: usize| {
        let b = ret.wrapping_sub(ELF_TO_PE + elf);
        (b != 0 && b & 0xFFFF == 0).then_some(b)
    };
    if let Some(image) = base(ret, (*RETURN_PLANNER)) {
        let outer = usize::from_le_bytes(raw::<8>(rbp)?);
        let outer_ret = usize::from_le_bytes(raw::<8>(outer.checked_add(8).context("outer rbp")?)?);
        return Ok((outer_ret == image + ELF_TO_PE + (*RETURN_ROW_CALL)).then_some(image));
    }
    Ok(base(ret, (*RETURN_RESIZE)))
}

fn build_bank(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    plan: &Plan,
    inputs: Inputs,
    generation: u64,
) -> Result<Bank> {
    let mut bank = Bank {
        generation,
        quality: inputs.quality,
        levels: inputs.levels,
        ..Bank::default()
    };
    for recipe in &plan.images {
        let image = unsafe { create_image(instance, physical, device, recipe, generation) }
            .with_context(|| format!("C26 {} (cell {:08X})", recipe.role, recipe.slot))?;
        bank.images.insert(recipe.slot, Arc::new(image));
    }
    for recipe in &plan.views {
        let parent = bank
            .images
            .get(&recipe.parent)
            .context("view parent missing")?;
        let view = unsafe { create_view(device, parent, recipe) }
            .with_context(|| format!("C26 {} (cell {:08X})", recipe.role, recipe.slot))?;
        bank.views.insert(recipe.slot, Arc::new(view));
    }
    Ok(bank)
}

fn next_generation() -> Result<u64> {
    let mut g = GENERATION
        .lock()
        .map_err(|_| anyhow::anyhow!("generation lock"))?;
    *g = g.checked_add(1).context("generation exhausted")?;
    Ok(*g)
}

fn bridge(op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(v) => v,
        Err(error) => {
            eprintln!("SkylineVice row 180 C26 {op}: {error:#}");
            REFUSE
        }
    }
}

/// `03864662 CALL 03864800` (EDI levels, ESI size, RBP = 038645A0's frame).
/// 0: replay stock (foreign caller, foreign cells, or a shape the stock code rejects),
/// 1: native bank published, skip the call, 2: focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_plan(
    image_hint: usize,
    rbp: usize,
    levels: u32,
    size: u32,
) -> u32 {
    bridge("plan", || {
        ensure!(rbp != 0, "missing frame");
        let Some(image) = ancestry(rbp)? else {
            return Ok(STOCK);
        };
        ensure!(image == image_hint, "planner image base mismatch");
        let cold = cells_cold(image)?;
        if !cold {
            return Ok(STOCK); // stock objects already published
        }
        verify_constants(image)?;
        let inputs = Inputs {
            quality: guest::<1>(image, QUALITY)?[0] != 0,
            levels,
            size,
            shadow_size: word(image, SHADOW_SIZE)?,
            // r26-s1: a native im declaration leaves the root null; stock would see it.
            scene_flag: u64::from_le_bytes(guest::<8>(image, (*SCENE_FLAG))?) != 0
                || crate::startup_output::startup_row180_late_effects::im_declared_native(),
        };
        let Ok(plan) = plan(inputs) else {
            return Ok(STOCK); // the stock null return and INT 41 stay in charge
        };
        // The shared renderer lock may be held by a reader entering BANKS.
        // Never nest renderer acquisition under BANKS. No guest calls in this closure.
        let generation = with_startup_device(|instance, physical, device| {
            let mut all = banks()?;
            ensure!(
                cells_cold(image)?,
                "C26 guest cells changed during planning"
            );
            let generation = next_generation()?;
            let bank = build_bank(instance, physical, device, &plan, inputs, generation)?;
            let retired = all.insert(image, bank);
            drop(all);
            drop(retired);
            Ok(generation)
        })?;
        eprintln!(
            "SkylineVice row 180 C26 bank generation {generation}: quality {} size {size} levels {levels}, {} images {} views",
            inputs.quality as u8,
            plan.images.len(),
            plan.views.len()
        );
        Ok(NATIVE)
    })
}

/// `03864750..03864771` slice-view window; RBP = 038645A0's frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_slice(image: usize, rbp: usize) -> u32 {
    bridge("slice", || {
        let all = banks()?;
        let Some(bank) = all.get(&image) else {
            return Ok(STOCK);
        };
        ensure!(cells_cold(image)?, "mixed stock/native C26 ownership");
        ensure!(!bank.quality, "slice loop with the quality bank");
        let at = |off: usize| -> Result<u32> {
            Ok(u32::from_le_bytes(raw::<4>(rbp.wrapping_sub(off))?))
        };
        let index = u64::from_le_bytes(raw::<8>(rbp.wrapping_sub(0x58))?);
        let (selector, base, level, mips, layers) =
            (at(0x4C)?, at(0x50)?, at(0x48)?, at(0x44)?, at(0x3C)?);
        ensure!(
            selector == 2 && mips == 1 && layers == 6,
            "unexpected slice request"
        );
        ensure!(
            base % 6 == 0 && base / 6 < 16 && level < bank.levels,
            "slice outside the bank"
        );
        let expect = level * 16 + base / 6;
        ensure!(
            index == u64::from(expect),
            "slice index {index} != {expect}"
        );
        let recipe = slice_recipes(bank.levels)
            .into_iter()
            .find(|(i, _)| *i == expect)
            .map(|(_, r)| r)
            .context("slice recipe")?;
        let generation = bank.generation;
        drop(all);
        with_startup_device(|_, _, device| {
            let mut all = banks()?;
            let bank = all
                .get_mut(&image)
                .context("C26 bank retired during slice build")?;
            ensure!(
                bank.generation == generation,
                "C26 bank changed during slice build"
            );
            let parent = bank
                .images
                .get(&BANK_ROOT)
                .context("slice without a probe array")?;
            let view = unsafe { create_view(device, parent, &recipe) }?;
            let retired = bank.slices.insert(expect, Arc::new(view));
            drop(all);
            drop(retired);
            Ok(())
        })?;
        Ok(NATIVE)
    })
}

/// Entry of `06471FD0` / `06472240`: 0 when there is no native bank, 1 after it was dropped
/// (the guest cells are null, so the stock teardown skips every release itself).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_retire(image: usize) -> u32 {
    bridge("retire", || {
        let mut all = banks()?;
        if !all.contains_key(&image) {
            return Ok(STOCK);
        }
        ensure!(cells_cold(image)?, "mixed stock/native C26 retirement");
        let bank = all.remove(&image).context("C26 bank disappeared")?;
        drop(all);
        // Forget only this bank's Vulkan handles, not the other title resources.
        for resource in bank.images.values() {
            crate::startup_reader_chokes::forget_vk_image(image, resource.image())?;
        }
        // Slices and views before their backing images; recordings keep their own Arc.
        drop(bank);
        Ok(NATIVE)
    })
}

/// Slice-table cell (CPU array, stock); its entries are null for a native bank.
const SLICE_TABLE: usize = 0x0BEF_BC48;

/// The stock registry copies request `+0..+7` into backing `+0x38..+0x3f`
/// (01BCC44B/01BCC457). These are the requests, not Vulkan format ordinals.
fn scalar_value(recipe: ImageRecipe, site: u32) -> Option<u32> {
    match site {
        __s0 if __s0 == (sv_core::sym!("Row180C26GuardsAnchor28") as u32) => Some(recipe.width),
        __s1 if __s1 == (sv_core::sym!("Row180C26GuardsAnchor33") as u32) => Some(u32::from(recipe.engine_format)),
        // 064768EA divides the number of array layers by six for a cube.
        __s2 if __s2 == (sv_core::sym!("Row180C26GuardsAnchor47") as u32) && (recipe.dim == Dim::Cube && recipe.layers % 6 == 0) => Some(recipe.layers / 6),
        __s3 if __s3 == (sv_core::sym!("Row180C26GuardsAnchor51") as u32) => Some(recipe.width | (recipe.height << 16)),
        _ => None,
    }
}

/// RAX: 0 = stock, 1 = refuse, otherwise bit 32 set and the exact scalar in EAX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_scalar(image: usize, site: u32) -> u64 {
    let mut value = 0;
    let status = bridge("scalar", || {
        let cell = match site {
            __s4 if (__s4 == (sv_core::sym!("Row180C26GuardsAnchor28") as u32) || __s4 == (sv_core::sym!("Row180C26GuardsAnchor33") as u32)) => LUT,
            __s5 if __s5 == (sv_core::sym!("Row180C26GuardsAnchor47") as u32) => BANK_ROOT,
            __s6 if __s6 == (sv_core::sym!("Row180C26GuardsAnchor51") as u32) => (*CUBE),
            _ => bail!("unknown scalar reader {site:08X}"),
        };
        let all = banks()?;
        let Some(resource) = all.get(&image).and_then(|b| b.images.get(&cell)) else {
            return Ok(STOCK);
        };
        ensure!(
            guest::<8>(image, cell)? == [0; 8],
            "mixed C26 scalar ownership"
        );
        value = scalar_value(resource.recipe, site).context("unsupported C26 scalar recipe")?;
        Ok(NATIVE)
    });
    match status {
        STOCK => 0,
        NATIVE => (1u64 << 32) | u64::from(value),
        _ => 1,
    }
}

// Identity-only handles for bind/attachment selectors. Retain the identity allocations
// (not Vulkan resources) after retirement, until guest contexts are destroyed. A stale
// identity must never fall through to a console record dereference or alias a new bank.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReaderView {
    Sampled(usize),
    SampledFace(usize, u32),
    Slice(u32),
    Target(usize, u32),
}

type ReaderKey = (usize, u64, ReaderView);
#[derive(Default)]
struct ReaderTokens {
    by_key: BTreeMap<ReaderKey, usize>,
    by_address: BTreeMap<usize, (ReaderKey, Box<u64>)>,
}
static READER_TOKENS: Mutex<Option<ReaderTokens>> = Mutex::new(None);

/// Resolve before any stock probe or guest memory access. Unknown addresses are stock
/// candidates, while known but retired/foreign identities are errors, never stock.
pub(crate) fn resolve_reader_token(
    image: usize,
    record: usize,
) -> Result<Option<crate::startup_reader_chokes::NativeBinding>> {
    let key = READER_TOKENS
        .lock()
        .map_err(|_| anyhow::anyhow!("C26 token lock poisoned"))?
        .as_ref()
        .and_then(|t| t.by_address.get(&record))
        .map(|(key, _)| *key);
    let Some((owner, generation, view)) = key else {
        return Ok(None);
    };
    ensure!(owner == image, "foreign C26 reader identity {record:#x}");
    let all = banks()?;
    let bank = all
        .get(&image)
        .filter(|b| b.generation == generation)
        .context("retired C26 reader identity")?;
    cached_reader_binding(bank, view).map(Some)
}

fn cached_reader_binding(
    bank: &Bank,
    which: ReaderView,
) -> Result<crate::startup_reader_chokes::NativeBinding> {
    let mut bindings = bank
        .reader_bindings
        .lock()
        .map_err(|_| anyhow::anyhow!("C26 binding lock poisoned"))?;
    if let Some(b) = bindings.get(&which) {
        return Ok(b.clone());
    }
    let binding = reader_binding(bank, which)?;
    bindings.insert(which, binding.clone());
    Ok(binding)
}

/// Native binding for a selector. A sampled alias never doubles as an attachment:
/// attachment views have one mip/layer; sampled aliases preserve the stock range.
fn reader_binding(
    bank: &Bank,
    which: ReaderView,
) -> Result<crate::startup_reader_chokes::NativeBinding> {
    use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
    let from_view = |v: &Arc<NativeView>| {
        let p = v.parent();
        let r = v.recipe;
        (
            p.clone(),
            v.view(),
            r.mip,
            r.mips.min(p.recipe.mips - r.mip),
            r.layer,
            r.layers.min(p.recipe.layers - r.layer),
            ImageRole::Sampled,
            v.clone() as Lease,
        )
    };
    let (parent, view, mip, mips, layer, layers, role, lease) = match which {
        ReaderView::Sampled(cell) if bank.views.contains_key(&cell) => {
            from_view(&bank.views[&cell])
        }
        ReaderView::Sampled(cell) => {
            let p = bank
                .images
                .get(&cell)
                .context("unowned C26 sampled image")?;
            (
                p.clone(),
                p.sampled_view(),
                0,
                p.recipe.mips,
                0,
                p.recipe.layers,
                ImageRole::Sampled,
                p.clone() as Lease,
            )
        }
        ReaderView::Slice(index) => {
            from_view(bank.slices.get(&index).context("unpublished C26 slice")?)
        }
        ReaderView::SampledFace(cell, layer) => {
            let p = bank.images.get(&cell).context("unowned C26 sampled face")?;
            let alias = ViewRecipe {
                slot: cell,
                role: "C26 sampled face",
                parent: cell,
                selector: 2,
                mip: 0,
                mips: 1,
                layer,
                layers: 1,
            };
            // Views owned by the binding are kept through the recording fence by reader_chokes.
            let v = Arc::new(unsafe { create_view(&p.device, p, &alias) }?);
            from_view(&v)
        }
        ReaderView::Target(cell, layer) => {
            let p = bank.images.get(&cell).context("unowned C26 attachment")?;
            let view = p
                .attachment_view(layer)
                .context("C26 attachment layer out of range")?;
            let role = if p.recipe.flags & 0x40 != 0 {
                ImageRole::Depth
            } else {
                ImageRole::Color
            };
            (p.clone(), view, 0, 1, layer, 1, role, p.clone() as Lease)
        }
    };
    let (format, depth) = image_formats(&parent.recipe)?;
    Ok(NativeBinding::Image {
        owner: "C26 probe bank",
        role,
        image: parent.image(),
        view,
        format: parent.format,
        extent: vk::Extent3D {
            width: parent.recipe.width,
            height: parent.recipe.height,
            depth: 1,
        },
        usage: image_usage(&parent.recipe, depth)?,
        range: vk::ImageSubresourceRange {
            aspect_mask: aspect(&format, depth, role == ImageRole::Sampled),
            base_mip_level: mip,
            level_count: mips,
            base_array_layer: layer,
            layer_count: layers,
        },
        // Clear value/load semantics are pass-owned; selecting a view is not a write.
        clear: None,
        lease,
    })
}

fn reader_selection(site: u32, index: u32) -> Option<(usize, ReaderView)> {
    use ReaderView::*;
    Some(match site {
        __s7 if (__s7 == (sv_core::sym!("Row180C26GuardsAnchor24") as u32) || __s7 == (sv_core::sym!("Row180C26GuardsAnchor25") as u32)) => (BANK_VIEW_ALL, Sampled(BANK_VIEW_ALL)),
        s if [(sv_core::sym!("Row180C26GuardsAnchor26") as u32), (sv_core::sym!("Row180C26GuardsAnchor27") as u32), (sv_core::sym!("Row180C26GuardsAnchor34") as u32), (sv_core::sym!("Row180C26GuardsAnchor35") as u32), (sv_core::sym!("Row180C26GuardsAnchor63") as u32), (sv_core::sym!("Row180C26GuardsAnchor65") as u32)].contains(&s) => {
            (LUT, Sampled(LUT))
        }
        __s8 if __s8 == (sv_core::sym!("Row180C26GuardsAnchor43") as u32) => ((*FACE_DEPTH), Sampled((*FACE_DEPTH))),
        __s9 if __s9 == (sv_core::sym!("Row180C26BindsSite106") as u32) => ((*CUBE), Sampled((*CUBE))),
        __s10 if __s10 == (sv_core::sym!("Row180C26GuardsAnchor52") as u32) => (SLICE_TABLE, Slice(index)),
        __s11 if __s11 == (sv_core::sym!("Row180C26GuardsAnchor56") as u32) => ((*FACE_A), SampledFace((*FACE_A), index)),
        __s12 if __s12 == (sv_core::sym!("Row180C26GuardsAnchor57") as u32) => ((*FACE_B), SampledFace((*FACE_B), index)),
        __s13 if __s13 == (sv_core::sym!("Row180C26GuardsAnchor58") as u32) => ((*FACE_C), SampledFace((*FACE_C), index)),
        __s14 if __s14 == (sv_core::sym!("Row180C26GuardsAnchor59") as u32) => ((*FACE_DEPTH), SampledFace((*FACE_DEPTH), index)),
        __s15 if __s15 == (sv_core::sym!("Row180C26GuardsAnchor29") as u32) => (LUT, Target(LUT, 0)),
        __s16 if __s16 == (sv_core::sym!("Row180C26GuardsAnchor36") as u32) => ((*FACE_A), Target((*FACE_A), index)),
        __s17 if __s17 == (sv_core::sym!("Row180C26GuardsAnchor37") as u32) => ((*FACE_DEPTH), Target((*FACE_DEPTH), index)),
        __s18 if __s18 == (sv_core::sym!("Row180C26GuardsAnchor38") as u32) => ((*FACE_B), Target((*FACE_B), index)),
        __s19 if __s19 == (sv_core::sym!("Row180C26GuardsAnchor39") as u32) => ((*FACE_C), Target((*FACE_C), index)),
        __s20 if (__s20 == (sv_core::sym!("Row180C26GuardsAnchor40") as u32) || __s20 == (sv_core::sym!("Row180C26GuardsAnchor64") as u32)) => ((*CUBE), Target((*CUBE), index)),
        __s21 if __s21 == (sv_core::sym!("Row180C26GuardsAnchor41") as u32) => (CUBE_DEPTH, Target(CUBE_DEPTH, 0)),
        __s22 if __s22 == (sv_core::sym!("Row180C26GuardsAnchor60") as u32) => (*CUBE_FACES.get(index as usize)?, Target((*CUBE), index)),
        _ => return None,
    })
}

/// 0 = replay stock, 1 = refuse, all other results are opaque reader identities.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_binding(
    image: usize,
    site: u32,
    index: u32,
) -> usize {
    let mut address = 0;
    let status = bridge("binding", || {
        let (cell, which) =
            reader_selection(site, index).context("unknown C26 selector or face index")?;
        let all = banks()?;
        let Some(bank) = all.get(&image) else {
            return Ok(STOCK);
        };
        if !owns(bank, cell) {
            return Ok(STOCK);
        }
        if cell == SLICE_TABLE {
            let table = usize::from_le_bytes(guest::<8>(image, cell)?);
            let offset = usize::try_from(index)?
                .checked_mul(8)
                .context("C26 slice offset")?;
            ensure!(
                bank.slices.contains_key(&index)
                    && table != 0
                    && raw::<8>(table.checked_add(offset).context("C26 slice address")?)? == [0; 8],
                "unpublished or mixed C26 slice"
            );
        } else {
            ensure!(
                guest::<8>(image, cell)? == [0; 8],
                "mixed C26 reader ownership"
            );
        }
        let key = (image, bank.generation, which);
        let mut tokens = READER_TOKENS
            .lock()
            .map_err(|_| anyhow::anyhow!("C26 token lock poisoned"))?;
        let tokens = tokens.get_or_insert_with(ReaderTokens::default);
        if let Some(&known) = tokens.by_key.get(&key) {
            address = known;
            return Ok(NATIVE);
        }
        let _ = cached_reader_binding(bank, which)?; // validate before publishing a token
        let mut id = Box::new(0u64);
        address = (&mut *id as *mut u64) as usize;
        tokens.by_address.insert(address, (key, id));
        tokens.by_key.insert(key, address);
        Ok(NATIVE)
    });
    match status {
        STOCK => 0,
        NATIVE => address,
        _ => 1,
    }
}

/// Readers that take the stock "untracked resource" arm for a native-owned image (site, cell). Each
/// is `mov reg,[cell]; mov rdx,[reg+8]; test rdx,rdx; jz SKIP` before the console-only
/// `RecordResourceAccessBookkeeping` (0023F890) call, or the presence test of `0BEFBC18`.
static LOWERED: std::sync::LazyLock<[(u32, usize); 9]> = std::sync::LazyLock::new(|| [
    ((sv_core::sym!("Row180C26SkipReadersAnchor67") as _), LUT),
    ((sv_core::sym!("Row180C26SkipReadersAnchor70") as _), BANK_ROOT),
    ((sv_core::sym!("Row180C26PresenceAnchor9") as _), *FACE_DEPTH),
    ((sv_core::sym!("Row180C26SkipReadersAnchor73") as _), *FACE_A),
    ((sv_core::sym!("Row180C26SkipReadersAnchor76") as _), *FACE_B),
    ((sv_core::sym!("Row180C26SkipReadersAnchor79") as _), *FACE_C),
    ((sv_core::sym!("Row180C26SkipReadersAnchor82") as _), *FACE_DEPTH),
    ((sv_core::sym!("Row180C26LutContextAnchor6") as _), LUT),
    ((sv_core::sym!("Row180C26SkipReadersAnchor85") as _), *FACE_DEPTH),
]);

/// Whether the native bank of `image` owns the resource the guest cell `cell` would have held.
fn owns(bank: &Bank, cell: usize) -> bool {
    bank.images.contains_key(&cell)
        || bank.views.contains_key(&cell)
        || (cell == SLICE_TABLE && bank.images.contains_key(&BANK_ROOT))
}

/// Lowered reader: 0 = stock replay (no native owner of this cell), 1 = native arm (the stock
/// untracked path), 2 = focused stop (unknown site/cell pair or mixed ownership).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_lower(
    image: usize,
    site: u32,
    cell: u32,
) -> u32 {
    bridge("lower", || {
        let cell = cell as usize;
        ensure!(
            LOWERED.contains(&(site, cell)),
            "reader {site:08X} is not a lowered C26 site for cell {cell:08X}"
        );
        let all = banks()?;
        let Some(bank) = all.get(&image) else {
            return Ok(STOCK);
        };
        if !owns(bank, cell) {
            return Ok(STOCK);
        }
        ensure!(
            guest::<8>(image, cell)? == [0; 8],
            "mixed stock/native ownership of C26 cell {cell:08X} at {site:08X}"
        );
        Ok(NATIVE)
    })
}

/// Reader edges that dereference a native resource still need a native consumer (GPU bindings,
/// render-target views, view pointers handed to callees): 0 stock (no native owner of this cell),
/// 2 focused stop naming the site and cell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_guard(
    image: usize,
    site: u32,
    cell: u32,
) -> u32 {
    bridge("guard", || {
        let all = banks()?;
        let Some(bank) = all.get(&image) else {
            return Ok(STOCK);
        };
        let owner = owns(bank, cell as usize);
        // These entries are past the stock nonempty gates, and unconditionally
        // dereference or hand off a planner resource. An absent resource in a
        // live native bank (e.g. quality mismatch) is not a stock alternative.
        let choke = match (site, cell as usize) {
            (__s23, LUT) if (__s23 == (sv_core::sym!("Row180C26GuardsAnchor29") as u32) || __s23 == (sv_core::sym!("Row180C26GuardsAnchor64") as u32)) => "LUT render-target setup",
            (__s24, c) if c == *FACE_A && __s24 == (sv_core::sym!("Row180C26GuardsAnchor36") as u32) => "face render-target setup",
            (__s25, c) if c == *CUBE && __s25 == (sv_core::sym!("Row180C26GuardsAnchor40") as u32) => "cube render-target setup",
            (__s26, c) if c == *FACE_A && __s26 == (sv_core::sym!("Row180C26GuardsAnchor56") as u32) => "face descriptor bind builder",
            (s, LUT) if s == (sv_core::sym!("C26_LUT_GenerateMips_Call") as u32) => {
                "image preparation / clear selection"
            }
            (s, c) if c == *CUBE && (s == (sv_core::sym!("C26_Cube_GenerateMips_Call_A") as u32) || s == (sv_core::sym!("C26_Cube_GenerateMips_Call_B") as u32)) => {
                "image preparation / clear selection"
            }
            (__s27, SLICE_TABLE) if __s27 == (sv_core::sym!("Row180C26GuardsAnchor44") as u32) => "required probe slice bind",
            _ => "reader",
        };
        if !owner && choke == "reader" {
            return Ok(STOCK);
        }
        // r28-u7: the three `call 01987B40` prepare sites (`mov rdi,[cell]` first). A bank-owned
        // cell is null in the guest, so stock could only fault at `[rdi+8]`: the native bank
        // generates the chain from the image the planner published (base level written by its
        // render passes; the mip owner refuses a never-written base).
        if owner
            && match (site, cell as usize) {
                (s, LUT) if s == (sv_core::sym!("C26_LUT_GenerateMips_Call") as u32) => true,
                (s, c)
                    if c == *CUBE
                        && (s == (sv_core::sym!("C26_Cube_GenerateMips_Call_A") as u32)
                            || s == (sv_core::sym!("C26_Cube_GenerateMips_Call_B") as u32)) =>
                {
                    true
                }
                _ => false,
            }
        {
            let parent = bank.images.get(&(cell as usize)).cloned().with_context(|| {
                format!("C26 cell {cell:08X} is a view, mip generation needs the image")
            })?;
            let (format, depth) = image_formats(&parent.recipe)?;
            ensure!(!depth, "C26 mip generation of a depth image (cell {cell:08X})");
            let role = if parent.recipe.flags & 0x20 != 0 {
                crate::startup_reader_chokes::ImageRole::Color
            } else {
                crate::startup_reader_chokes::ImageRole::Sampled
            };
            let (mips, layers) = (parent.recipe.mips, parent.recipe.layers);
            let binding = crate::startup_reader_chokes::NativeBinding::Image {
                owner: "C26 probe bank",
                role,
                image: parent.image(),
                view: vk::ImageView::null(),
                format: parent.format,
                extent: vk::Extent3D { width: parent.recipe.width, height: parent.recipe.height, depth: 1 },
                usage: image_usage(&parent.recipe, depth)?,
                range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: mips,
                    base_array_layer: 0,
                    layer_count: layers,
                },
                clear: None,
                lease: parent.clone() as crate::startup_reader_chokes::Lease,
            };
            let _ = format;
            drop(all);
            let done = unsafe {
                crate::startup_reader_draws::mipgen::mipgen_native(image, &binding, mips, layers, 0, None)
            }?;
            ensure!(done == 1, "C26 native mip generation returned {done}");
            return Ok(MIPPED);
        }
        eprintln!(
            "SkylineVice row 180 C26 {choke} {site:08X} (cell {cell:08X}) reached a native bank without a native consumer"
        );
        Ok(REFUSE)
    })
}

/// Test-only: publish a complete native bank (images, views and every slice) for `image`.
#[cfg(test)]
pub(crate) unsafe fn test_publish_bank(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    image: usize,
    inputs: Inputs,
) -> Result<()> {
    let mut bank = build_bank(
        instance,
        physical,
        device,
        &plan(inputs)?,
        inputs,
        next_generation()?,
    )?;
    for (index, recipe) in slice_recipes(inputs.levels) {
        let root = bank.images.get(&BANK_ROOT).context("C26 root image")?;
        let view = unsafe { create_view(device, root, &recipe) }?;
        bank.slices.insert(index, Arc::new(view));
    }
    ensure!(
        banks()?.insert(image, bank).is_none(),
        "image already has a C26 bank"
    );
    Ok(())
}

/// Test-only: drop the bank of `image` (the device must still be alive).
#[cfg(test)]
pub(crate) fn test_unpublish_bank(image: usize) {
    if let Ok(mut all) = banks() {
        all.remove(&image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(quality: bool, levels: u32, size: u32) -> Inputs {
        Inputs {
            quality,
            levels,
            size,
            shadow_size: 1024,
            scene_flag: false,
        }
    }

    #[test]
    fn recovered_recipes_match_the_stock_planner() {
        let p = plan(input(false, 8, 256)).unwrap();
        assert_eq!(p.images.len(), 8);
        assert_eq!(p.views.len(), 2 + 6 + 1);
        let by = |slot| p.images.iter().find(|i| i.slot == slot).unwrap();
        let root = by(BANK_ROOT);
        assert_eq!(
            (
                root.width,
                root.layers,
                root.dim,
                root.engine_format,
                root.mips
            ),
            (256, 96, Dim::Cube, 0x1A, 8)
        );
        assert_eq!(root.flags, 0xA8);
        assert_eq!(by(LUT).flags, 0x28);
        assert_eq!(
            (
                by((*FACE_DEPTH)).width,
                by((*FACE_DEPTH)).flags,
                by((*FACE_DEPTH)).engine_format
            ),
            (1024, 0x48, 0x14)
        );
        assert_eq!(by(CUBE_DEPTH).key, 0x0027_0025);
        let order: Vec<usize> = p.images.iter().map(|i| i.slot).collect();
        assert_eq!(
            order,
            [
                BANK_ROOT, LUT, (*FACE_A), (*FACE_B), (*FACE_C), (*FACE_DEPTH), (*CUBE), CUBE_DEPTH
            ]
        );
        let q = plan(input(true, 1, 128)).unwrap();
        assert_eq!(q.images.iter().map(|i| i.slot).collect::<Vec<_>>(), [LUT]);
        assert!(q.views.is_empty());
        let slices = slice_recipes(8);
        assert_eq!(slices.len(), 128);
        assert_eq!(slices[17].0, 17);
        assert_eq!(
            (slices[17].1.mip, slices[17].1.layer, slices[17].1.layers),
            (1, 6, 6)
        );
    }

    #[test]
    fn usage_word_follows_03868800() {
        assert_eq!(color_flags(0x10, 8, 0, false), 0xA8);
        assert_eq!(color_flags(0, 7, 0, false), 0x28);
        assert_eq!(color_flags(0, 7, 0, true), 0xA8);
        assert_eq!(color_flags(0, 1, 0, true), 0x28);
    }

    #[test]
    fn invalid_shapes_stay_with_the_stock_failure_path() {
        assert!(plan(input(false, 8, 0)).is_err());
        assert!(plan(input(false, 0, 256)).is_err());
        assert!(plan(input(false, 9, 128)).is_err()); // 128 has an 8-level chain
        assert!(
            plan(Inputs {
                shadow_size: 0,
                ..input(false, 8, 256)
            })
            .is_err()
        );
    }

    #[test]
    fn lowered_sites_name_distinct_cells_and_ownership_follows_the_bank() {
        let mut seen = std::collections::BTreeSet::new();
        for (site, _) in LOWERED.iter().copied() {
            assert!(seen.insert(site), "{site:08X} listed twice");
        }
        let bank = Bank::default();
        assert!(!owns(&bank, LUT) && !owns(&bank, SLICE_TABLE));
    }

    fn with_gpu(work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, u32)) {
        let entry = unsafe { ash::Entry::load().unwrap() };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst = unsafe {
            entry
                .create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )
                .unwrap()
        };
        let phys = unsafe { inst.enumerate_physical_devices().unwrap() }
            .into_iter()
            .find(|&p| unsafe {
                inst.get_physical_device_properties(p).device_type
                    == vk::PhysicalDeviceType::DISCRETE_GPU
            })
            .unwrap();
        let queue = unsafe { inst.get_physical_device_queue_family_properties(phys) }
            .iter()
            .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .unwrap() as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue)
            .queue_priorities(&[1.0])];
        let mut features = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .dynamic_rendering(true);
        let core = vk::PhysicalDeviceFeatures::default().image_cube_array(true);
        let device = unsafe {
            inst.create_device(
                phys,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_features(&core)
                    .push_next(&mut features),
                None,
            )
            .unwrap()
        };
        work(&inst, phys, &device, queue);
        unsafe {
            device.destroy_device(None);
            inst.destroy_instance(None);
        }
    }

    #[test]
    #[ignore = "requires the scratch reader_chokes integration from test_ps5_row180_c26.py --cargo"]
    fn c26_view_tokens_reach_generic_binding_and_begin_rendering_on_rtx() {
        use crate::startup_reader_chokes as chokes;
        use chokes::{ImageRole, NativeBinding};
        crate::startup_sched_reader_hooks::register();
        with_gpu(|inst, phys, device, family| unsafe {
            let mut guest = vec![0u8; LUT + ELF_TO_PE + 8];
            let image = guest.as_mut_ptr() as usize;
            let inputs = input(false, 5, 64);
            let mut bank = build_bank(
                inst,
                phys,
                device,
                &plan(inputs).unwrap(),
                inputs,
                next_generation().unwrap(),
            )
            .unwrap();
            let (index, recipe) = slice_recipes(inputs.levels)[19];
            let slice = Arc::new(create_view(device, &bank.images[&BANK_ROOT], &recipe).unwrap());
            assert_eq!(slice.recipe.mip, 1);
            assert_eq!(slice.recipe.layer, 18);
            bank.slices.insert(index, slice);
            let table = [0usize; 20];
            let table_offset = SLICE_TABLE + ELF_TO_PE;
            guest[table_offset..table_offset + 8]
                .copy_from_slice(&(table.as_ptr() as usize).to_le_bytes());
            assert!(banks().unwrap().insert(image, bank).is_none());
            assert_eq!(
                skylinevice_row180_c26_scalar(image, (sv_core::sym!("Row180C26GuardsAnchor28") as _)),
                0x100000080
            );
            assert_eq!(
                skylinevice_row180_c26_scalar(image, (sv_core::sym!("Row180C26GuardsAnchor33") as _)),
                0x10000000A
            );
            assert_eq!(
                skylinevice_row180_c26_scalar(image, (sv_core::sym!("Row180C26GuardsAnchor47") as _)),
                0x100000010
            );
            assert_eq!(
                skylinevice_row180_c26_scalar(image, (sv_core::sym!("Row180C26GuardsAnchor51") as _)),
                0x100400040
            );
            let sampled = [
                ((sv_core::sym!("Row180C26GuardsAnchor24") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor25") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor26") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor27") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor34") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor35") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor63") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor65") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor43") as _), 0),
                ((sv_core::sym!("Row180C26BindsSite106") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor52") as _), 19),
                ((sv_core::sym!("Row180C26GuardsAnchor56") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor57") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor58") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor59") as _), 3),
            ];
            let targets = [
                ((sv_core::sym!("Row180C26GuardsAnchor29") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor36") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor37") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor38") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor39") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor40") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor41") as _), 0),
                ((sv_core::sym!("Row180C26GuardsAnchor60") as _), 3),
                ((sv_core::sym!("Row180C26GuardsAnchor64") as _), 3),
            ];
            for (site, index) in sampled.into_iter().chain(targets) {
                let record = skylinevice_row180_c26_binding(image, site, index);
                assert!(record > 1, "{site:x}");
                assert_eq!(record, skylinevice_row180_c26_binding(image, site, index));
                let NativeBinding::Image {
                    view, role, range, ..
                } = chokes::resolve_binding(image, record).unwrap().unwrap()
                else {
                    panic!("expected image")
                };
                assert_ne!(view, vk::ImageView::null());
                if targets.contains(&(site, index)) {
                    assert_eq!(
                        role,
                        if (site == (sv_core::sym!("Row180C26GuardsAnchor37") as u32) || site == (sv_core::sym!("Row180C26GuardsAnchor41") as u32)) {
                            ImageRole::Depth
                        } else {
                            ImageRole::Color
                        }
                    );
                    assert_eq!(
                        (range.base_array_layer, range.layer_count, range.level_count),
                        (index, 1, 1)
                    );
                } else {
                    assert_eq!(role, ImageRole::Sampled);
                    if site == (sv_core::sym!("Row180C26GuardsAnchor52") as u32) {
                        assert_eq!(
                            (
                                range.base_mip_level,
                                range.base_array_layer,
                                range.layer_count
                            ),
                            (1, 18, 6)
                        );
                    }
                }
            }
            let pooled = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                    None,
                )
                .unwrap();
            let command = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pooled)
                        .command_buffer_count(1),
                )
                .unwrap()[0];
            let colors = [
                skylinevice_row180_c26_binding(image, (sv_core::sym!("Row180C26GuardsAnchor36") as _), 3),
                skylinevice_row180_c26_binding(image, (sv_core::sym!("Row180C26GuardsAnchor38") as _), 3),
                skylinevice_row180_c26_binding(image, (sv_core::sym!("Row180C26GuardsAnchor39") as _), 3),
            ];
            let depth = skylinevice_row180_c26_binding(image, (sv_core::sym!("Row180C26GuardsAnchor37") as _), 3);
            let mut ctx = vec![0u8; 0x12520];
            for (n, record) in colors.into_iter().enumerate() {
                let offset = 0x124D0 + n * 8;
                ctx[offset..offset + 8].copy_from_slice(&record.to_le_bytes());
            }
            ctx[0x12510..0x12518].copy_from_slice(&depth.to_le_bytes());
            ctx[0x1251C..0x12520].copy_from_slice(&3u32.to_le_bytes());
            device
                .begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())
                .unwrap();
            let mut leases = Vec::new();
            let extent = chokes::begin_rendering(
                &mut chokes::Recording {
                    device,
                    command,
                    frame: 1,
                    key: None,
                    dynamic_rendering: true,
                    retain: &mut |lease| {
                        leases.push(lease);
                        Ok(())
                    },
                },
                image,
                ctx.as_ptr() as usize,
            )
            .unwrap();
            assert_eq!(
                extent,
                vk::Extent2D {
                    width: 64,
                    height: 64
                }
            );
            assert!(leases.len() >= 4);
            device.cmd_end_rendering(command);
            device.end_command_buffer(command).unwrap();
            let fence = device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .unwrap();
            let list = [command];
            device
                .queue_submit(
                    device.get_device_queue(family, 0),
                    &[vk::SubmitInfo::default().command_buffers(&list)],
                    fence,
                )
                .unwrap();
            device.wait_for_fences(&[fence], true, u64::MAX).unwrap();
            device.destroy_fence(fence, None);
            device.destroy_command_pool(pooled, None);
            assert!(chokes::resolve_binding(image + 8, depth).is_err());
            assert!(resolve_reader_token(image, 0xdead_beef).unwrap().is_none());
            guest[LUT + ELF_TO_PE] = 3;
            assert_eq!(skylinevice_row180_c26_binding(image, (sv_core::sym!("Row180C26GuardsAnchor26") as _), 0), 1);
            assert_eq!(skylinevice_row180_c26_scalar(image, (sv_core::sym!("Row180C26GuardsAnchor28") as _)), 1);
            guest[LUT + ELF_TO_PE] = 0;
            assert_eq!(skylinevice_row180_c26_binding(image, (sv_core::sym!("Row180C26GuardsAnchor36") as _), 6), 1);
            assert_eq!(skylinevice_row180_c26_retire(image), NATIVE);
            assert!(chokes::resolve_binding(image, depth).is_err());
            assert_eq!(skylinevice_row180_c26_scalar(image, (sv_core::sym!("Row180C26GuardsAnchor28") as _)), 0);
            chokes::retire_image(image).unwrap();
            drop(leases);
            println!(
                "C26: {} sampled/{} attachment selectors, submitted 3 MRT + depth, retired identity refused",
                sampled.len(),
                targets.len()
            );
        });
    }

    #[test]
    fn creates_both_banks_on_the_real_device() {
        with_gpu(|inst, phys, device, _queue| {
            let properties = unsafe { inst.get_physical_device_properties(phys) };
            let name = unsafe { std::ffi::CStr::from_ptr(properties.device_name.as_ptr()) };
            println!("Vulkan device: {}", name.to_string_lossy());
            for (quality, levels, size, flag) in [
                (false, 8, 256, false),
                (false, 7, 128, true),
                (true, 1, 128, true),
            ] {
                let inputs = Inputs {
                    scene_flag: flag,
                    ..input(quality, levels, size)
                };
                let p = plan(inputs).unwrap();
                let bank = build_bank(inst, phys, device, &p, inputs, 1).unwrap();
                assert_eq!(bank.images.len(), p.images.len());
                assert_eq!(bank.views.len(), p.views.len());
                assert!(owns(&bank, LUT), "the lookup exists in both qualities");
                assert_eq!(owns(&bank, (*FACE_DEPTH)), !quality);
                assert_eq!(owns(&bank, CUBE_FACES[3]), !quality);
                if !quality {
                    let root = &bank.images[&BANK_ROOT];
                    assert_eq!(root.format, vk::Format::B10G11R11_UFLOAT_PACK32);
                    assert!(root.storage_view().is_some());
                    let all = &bank.views[&BANK_VIEW_ALL];
                    assert_eq!(all.view_type, vk::ImageViewType::CUBE_ARRAY);
                    assert_eq!(
                        bank.views[&BANK_VIEW_FIRST].view_type,
                        vk::ImageViewType::CUBE
                    );
                    assert_eq!(
                        bank.views[&CUBE_FACES[3]].view_type,
                        vk::ImageViewType::TYPE_2D
                    );
                    assert_eq!(bank.views[&CUBE_VIEW].view_type, vk::ImageViewType::CUBE);
                    let depth = &bank.images[&(*FACE_DEPTH)];
                    assert!(depth.format == vk::Format::D32_SFLOAT_S8_UINT);
                    assert_eq!(
                        depth.attachment_view(5).is_some() && depth.attachment_view(6).is_none(),
                        true
                    );
                    let mut slices = 0;
                    let parent = bank.images[&BANK_ROOT].clone();
                    for (index, recipe) in slice_recipes(levels) {
                        let v = unsafe { create_view(device, &parent, &recipe) }.unwrap();
                        assert_eq!(v.view_type, vk::ImageViewType::CUBE, "slice {index}");
                        slices += 1;
                    }
                    assert_eq!(slices, levels * 16);
                } else {
                    assert_eq!(bank.images.len(), 1);
                    assert_eq!(bank.images[&LUT].format, vk::Format::R16G16B16A16_SFLOAT);
                }
            }
        });
    }
}

// ---- w2-09: wave-2 census pin ----
// `03864AE3 -> 08543290` (the BEFBC18 keyed depth: key 0x6A0025, `W x W`, 6 layers, engine 0x14,
// options 1, flags 0x48) reaches `040D4180` InitTransientTextureBackingNode at `0854333D` (return
// `0x0854_3342`, prior wrapper `[BEFBC18] != 0`) or `08543380` (return `0x0854_3385`, fresh). Armed
// (`--arm-c26`), the planner cut at `03864662` skips `03864800` entirely. Disarmed (default), the stock
// call builds only CPU planner bookkeeping: the tag-2 node, registry id (`01BCC370`) and queued
// F08/F18 requests. No console memory or descriptor is produced. The native row-252 placement cut
// (`0852FEF2`, `skylinevice_place_transient_slot`) materializes the row and its views, and
// unsupported rows reject there (UD2); they do not reach stock.
#[cfg(test)]
mod w2_09_census {
    use super::*;

    #[test]
    fn w2_09_keyed_depth_planner_rows_match_the_bank_recipe() {
        // Both 040D4180 calls of 08543290 carry the recipe the armed planner builds as FACE_DEPTH.
        const RETURNS: [u32; 2] = [0x0854_3342, 0x0854_3385];
        assert!(RETURNS.iter().all(|&r| (0x0854_3290..0x0854_34A6).contains(&r)));
        let p = plan(Inputs { quality: false, levels: 8, size: 256, shadow_size: 1024, scene_flag: false }).unwrap();
        let depth = p.images.iter().find(|i| i.slot == (*FACE_DEPTH)).unwrap();
        assert_eq!((depth.width, depth.flags, depth.engine_format, depth.key), (1024, 0x48, 0x14, 0x006A_0025));
    }
}
// ---- end w2-09 ----
