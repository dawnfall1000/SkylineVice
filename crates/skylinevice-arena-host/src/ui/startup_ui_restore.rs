//! Package 12c: temporary group target and the typed surface restore of the
//! retail ordered UI pass (ELF VA; PE RVA = VA + 0x10000). Static evidence
//! (original ELF plus a private IDA copy); nothing here was observed live.
//!
//! * Producer: `00514E2F -> 02F66F80(renderer, &dims, 1, 0)` returns a retained
//!   CPU surface holder (manager `renderer+0x260`, vcall `+0x38`), stored at
//!   `renderer+0x1F0` after releasing the previous one (`00514E34..4D`). The
//!   stock call keeps running; this module only adds the native offscreen image
//!   keyed by the returned holder, with the engine's own `dims` as extent.
//! * Setup: `00514E8A -> 0050C0F0(renderer, holder, 8, &rect, &zero)` pushes a
//!   0x340 CPU entry and, with a null `renderer+0x258` context, would fault at
//!   `0050CB8E` (ctx reset `034668A0`, matrix rows, dirty byte). The hook there
//!   rejoins at `0050CAAB` after the one CPU store `0050CC26`.
//! * Restore: `0051351F..48` selects the entry whose first pointer is
//!   `renderer+0x1F0`. `00510D00(0)` restores ctx state from the entry
//!   (`00510DE9..0051122D`, ctx only), then restores renderer `+0x1190/+0x1164`
//!   and pops the entry (CPU). The typed draw `005137F7 -> vtbl+0x230 =
//!   08D091C0` selects selector 9 (or the override's `1`/`+8`), publishes two
//!   32-byte constant blocks (ids 0x16 and 0x22 = two 4-float transform rows
//!   each, the TexTG vertex push layout) and issues six vertices.
//!   Block B (`005137AD..F2`) is `[[sx,0,0,0],[0,sy,0,0]]` with
//!   `sx=(right-left)/texW`, `sy=(bottom-top)/texH` and the identity rows at
//!   `0E7C1A30` (runtime-initialized by `051B3250`).
//!   Block A is read from the legacy ctx (`+0x2A0`, 8 floats).
//!
//! Round-3 static findings (ELF `retail.i64` private copy and the local FXDB;
//! not observed):
//!
//! * The temporary holder **has a depth texture**: `00514DFE: mov edx,1`
//!   makes `02F66F80`'s `a3 = 1`, which returns a holder only with depth
//!   (attached through `02F67160` when missing). `022ED9F0` binds colour
//!   (`011EBD40`) and depth (`011EB9D0`), runs `00514F10` (viewport matrices
//!   into the ctx from `renderer+0x1190..0x119C`) and clears with the colour
//!   bytes at `[r8]` of the `0050C0F0` call (`&0` from `00514E8A`: transparent)
//!   and zero depth/stencil arguments (`022EDB90(ctx, 255, colour, 0, 0, 0)`).
//! * Default selector 9 is `SF_BatchTexTG` (see [`DEFAULT_SELECTOR`]); only its
//!   vertex stage (ordinal 92) differs from the lowered SF_TexTG program.
//! * Blend: `00513754 -> 08ED15A0(renderer, 1, 1, 1)` selects the colour id
//!   `u16[renderer + 0x9F02 + 2 * 21]` (index 40 when `u32[renderer + 0x1F8]` is
//!   2, 3, 4 or 7). Depth, raster and stencil reference are set by the linked
//!   pass through the state flush `00129BB0`.
//! * Block A (`ctx+0x2A0`, a 2x4 float matrix: `01A1FA70` reads it as
//!   `[[a,b,.,tx],[c,d,.,ty]]` and inverts it) has no recovered producer: it is
//!   neither saved nor restored by the 0x340 entry (`00510DE9..0051122D` covers
//!   ctx `+0x10..+0x290`), and `00514F10`/`034668A0` write `+0x10/+0x20` and
//!   `+0x1E0/+0x1F0` instead.
//!
//! Round-4 findings (static; private `retail.i64` copy, local FXDB; not observed):
//!
//! * Selector 9 is lowered: [`batch_textg`] decodes the SF_BatchTexTG vertex window
//!   word by word, evaluates it exactly and proves batch 0 equals the SF_TexTG rows
//!   (fragment stage byte-identical). The draw then runs the lowered SF_TexTG program
//!   with `[A0, A1, B0, B1]` as the four table rows. The batch index being 0 is an
//!   inference (one 64-byte table); the quad's vertex stream is not observed.
//! * Block A has no recoverable writer ([`LegacyCtxBlockA`] lists the exclusions);
//!   the provider stays `None`, so live admission stays off.
//! * The blend / depth / raster derivation is [`engine_state::derive`]
//!   ([`restore_engine_pass_state`] as a provider callback); it refuses when the
//!   `08ED15A0` colour id and the bound pass record disagree.
//!
//! Admission to the native path needs the temp target, both blocks, the
//! selector's program and the draw state to be native. Everything else keeps
//! the stock replay (non-null ctx) or the focused UD2 (null ctx).

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use super::super::startup_ui_host::WORKER_CONTEXT;
use crate::startup_guard_log::effect_bridge_result;
use crate::vk_device::with_startup_device;
use super::{
    OrderedUiContent, record_attachment_scope, record_load_scope, rendering_attachment,
    reuse_attachment,
};
use crate::startup_regular_pass::{AttachmentAccess, RecordedRegularPass};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame};
use crate::startup_ui_draw::{
    UiDrawFrame, UiDrawPipelines, UiDrawState, UiPassTargets, UiRetailBlend, UiRetailDepthStencil,
    UiRetailRaster, UiRetailVertex, UiSampledView,
};
use crate::startup_ui_material::{UiFill, UiMaterialBranch, UiMaterialInput, UiTransformRows};
use crate::startup_ui_mesh::{
    UiConvertedSpan, UiDrawInstances, UiIndexedDraw, UiMeshCacheEntry, UiMeshCounts,
};
use std::num::{NonZeroU32, NonZeroUsize};

/// The only selector whose program is lowered: SF_TexTG (recipe pair 1/1).
pub(super) const LOWERED_SELECTOR: u32 = 1;
/// The default restore selector (`08D091C0`: `ESI = 9` without an override).
///
/// Identity, proven from the ELF tables and the local FXDB (not observed):
/// `ApplyRetailUiMaterialSelection` maps selector 9 to material row 196; the
/// technique key `dword_9EB9368[196] = 0x240C0775` is the engine's name hash
/// of **`SF_BatchTexTG`** (hash re-derived with the title's `byte_9EB82D0`
/// folding table); `dword_9EBBF90[96] = 1` is the HAL effect-cache index,
/// i.e. the FXDB effect `scaleform_shaders_base1` (effect #6, technique #96,
/// word `0x1300DF1`, pass #96). Its vertex stage is ordinal 92 (896 bytes,
/// RDNA2 with buffer fetches of per-batch constants); its fragment stage is
/// ordinal 87, the same program as SF_TexTG. Only the vertex program is
/// unlowered, as are the vertex layout (recipe 145: batch index attribute) and
/// the batch constant array it indexes.
pub(super) const DEFAULT_SELECTOR: u32 = 9;
pub(super) const BATCH_TEXTG_NAME: &str = "SF_BatchTexTG";
const MAX_EXTENT: u32 = 16384;
const READ_STAGE: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::FRAGMENT_SHADER;

const COLOR_ACCESS: AttachmentAccess = AttachmentAccess {
    layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
    access: vk::AccessFlags2::from_raw(
        vk::AccessFlags2::COLOR_ATTACHMENT_READ.as_raw()
            | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE.as_raw(),
    ),
};
const SAMPLED_ACCESS: AttachmentAccess = AttachmentAccess {
    layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    stage: READ_STAGE,
    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
};
const UNDEFINED_ACCESS: AttachmentAccess = AttachmentAccess {
    layout: vk::ImageLayout::UNDEFINED,
    stage: vk::PipelineStageFlags2::NONE,
    access: vk::AccessFlags2::NONE,
};

fn colour_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}

/// Device-local single-sample 2D colour image, its view and a clamped linear
/// sampler. The owner must be retained until the recording's fence signals.
pub(super) struct TempImage {
    device: Device,
    image: vk::Image,
    // Boxed so its address is a stable engine-visible attachment identity.
    view: Box<vk::ImageView>,
    memory: vk::DeviceMemory,
    sampler: vk::Sampler,
    extent: vk::Extent2D,
    format: vk::Format,
    depth: Option<TempDepth>,
}

/// The depth half of a temporary group target. `02F66F80(renderer, &dims, 1, 0)`
/// passes `a3 = 1`: the pool holder is returned only with a depth texture
/// (`02F66F80`: `!a3 || [color+8]`, else the manager's vcall `+0x40` creates one
/// and `02F67160` attaches it), and `022ED9F0` binds both (`011EBD40` colour,
/// `011EB9D0` depth). Depth-only formats; stencil is not part of the selected
/// regular pass either (`ordinary_targets`).
struct TempDepth {
    image: vk::Image,
    view: Box<vk::ImageView>,
    memory: vk::DeviceMemory,
    format: vk::Format,
}

impl TempImage {
    /// # Safety
    /// `device` belongs to `physical`/`instance`; the image must be retired
    /// (fence or successful abort) before the last `Arc` is dropped.
    pub(super) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
        format: vk::Format,
        depth_format: Option<vk::Format>,
    ) -> Result<Self> {
        ensure!(
            (1..=MAX_EXTENT).contains(&extent.width) && (1..=MAX_EXTENT).contains(&extent.height),
            "temporary UI target extent {}x{} is outside the supported range",
            extent.width,
            extent.height
        );
        let features = unsafe { instance.get_physical_device_format_properties(physical, format) }
            .optimal_tiling_features;
        let need = vk::FormatFeatureFlags::COLOR_ATTACHMENT
            | vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND
            | vk::FormatFeatureFlags::SAMPLED_IMAGE
            | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR
            | vk::FormatFeatureFlags::TRANSFER_SRC;
        ensure!(
            features.contains(need),
            "format {format:?} cannot back a temporary UI target"
        );
        let mem = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut this = Self {
            device: device.clone(),
            image: vk::Image::null(),
            view: Box::new(vk::ImageView::null()),
            memory: vk::DeviceMemory::null(),
            sampler: vk::Sampler::null(),
            extent,
            format,
            depth: None,
        };
        this.image = unsafe {
            device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: extent.width,
                        height: extent.height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(
                        vk::ImageUsageFlags::COLOR_ATTACHMENT
                            | vk::ImageUsageFlags::SAMPLED
                            | vk::ImageUsageFlags::TRANSFER_SRC,
                    ),
                None,
            )
        }
        .context("create temporary UI image")?;
        let req = unsafe { device.get_image_memory_requirements(this.image) };
        let index = (0..mem.memory_type_count)
            .find(|&i| {
                req.memory_type_bits & (1 << i) != 0
                    && mem.memory_types[i as usize]
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .context("no device-local memory for a temporary UI image")?;
        this.memory = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )
        }
        .context("allocate temporary UI image")?;
        unsafe { device.bind_image_memory(this.image, this.memory, 0) }?;
        *this.view = unsafe {
            device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(this.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(colour_range()),
                None,
            )
        }?;
        this.sampler = unsafe {
            device.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )
        }?;
        if let Some(depth_format) = depth_format {
            this.depth = Some(unsafe {
                TempDepth::create(instance, physical, device, extent, depth_format)
            }?);
        }
        Ok(this)
    }

    pub(super) fn image(&self) -> vk::Image {
        self.image
    }
    pub(super) fn extent(&self) -> vk::Extent2D {
        self.extent
    }
    pub(super) fn format(&self) -> vk::Format {
        self.format
    }
    /// Stable attachment identity used as the draw state's `title_color`.
    pub(super) fn token(&self) -> NonZeroUsize {
        NonZeroUsize::new(std::ptr::from_ref(&*self.view).addr()).expect("boxed view address")
    }
    /// Stable identity of the depth attachment (`title_depth_stencil`), if any.
    pub(super) fn depth_token(&self) -> Option<NonZeroUsize> {
        self.depth
            .as_ref()
            .and_then(|d| NonZeroUsize::new(std::ptr::from_ref(&*d.view).addr()))
    }
    #[allow(dead_code)]
    pub(super) fn depth_format(&self) -> Option<vk::Format> {
        self.depth.as_ref().map(|d| d.format)
    }
    fn targets(self: &Arc<Self>) -> Arc<UiPassTargets> {
        let area = vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: self.extent,
        };
        Arc::new(UiPassTargets {
            title_color: self.token(),
            title_depth_stencil: self.depth_token(),
            color_image: self.image,
            color: *self.view,
            color_format: self.format,
            depth: self
                .depth
                .as_ref()
                .map_or(vk::ImageView::null(), |d| *d.view),
            depth_format: self
                .depth
                .as_ref()
                .map_or(vk::Format::UNDEFINED, |d| d.format),
            stencil: vk::ImageView::null(),
            stencil_format: vk::Format::UNDEFINED,
            depth_stencil_image: self.depth.as_ref().map_or(vk::Image::null(), |d| d.image),
            extent: self.extent,
            samples: vk::SampleCountFlags::TYPE_1,
            render_area: area,
            keep_alive: self.clone(),
        })
    }
}

impl TempDepth {
    /// # Safety
    /// As `TempImage::create`.
    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
        format: vk::Format,
    ) -> Result<Self> {
        // r86: engine 0x14 (the regular / scene depth) is D32_SFLOAT_S8_UINT (shared
        // vk_formats table); its temporary counterpart keeps both planes.
        ensure!(
            matches!(
                format,
                vk::Format::D32_SFLOAT
                    | vk::Format::D16_UNORM
                    | vk::Format::X8_D24_UNORM_PACK32
                    | vk::Format::D32_SFLOAT_S8_UINT
            ),
            "temporary UI depth format {format:?} is not a supported depth format"
        );
        let features = unsafe { instance.get_physical_device_format_properties(physical, format) }
            .optimal_tiling_features;
        ensure!(
            features.contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT),
            "format {format:?} cannot back a temporary UI depth target"
        );
        let mem = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut this = Self {
            image: vk::Image::null(),
            view: Box::new(vk::ImageView::null()),
            memory: vk::DeviceMemory::null(),
            format,
        };
        // Release whatever was created if a later step fails.
        let result = (|| -> Result<()> {
            this.image = unsafe {
                device.create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(vk::Extent3D {
                            width: extent.width,
                            height: extent.height,
                            depth: 1,
                        })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT),
                    None,
                )
            }
            .context("create temporary UI depth image")?;
            let req = unsafe { device.get_image_memory_requirements(this.image) };
            let index = (0..mem.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && mem.memory_types[i as usize]
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .context("no device-local memory for a temporary UI depth image")?;
            this.memory = unsafe {
                device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )
            }
            .context("allocate temporary UI depth image")?;
            unsafe { device.bind_image_memory(this.image, this.memory, 0) }?;
            *this.view = unsafe {
                device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(this.image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(format)
                        .subresource_range(depth_range(format)),
                    None,
                )
            }?;
            Ok(())
        })();
        if let Err(error) = result {
            unsafe { this.destroy(device) };
            return Err(error);
        }
        Ok(this)
    }

    unsafe fn destroy(&mut self, device: &Device) {
        unsafe {
            if *self.view != vk::ImageView::null() {
                device.destroy_image_view(*self.view, None);
            }
            if self.image != vk::Image::null() {
                device.destroy_image(self.image, None);
            }
            if self.memory != vk::DeviceMemory::null() {
                device.free_memory(self.memory, None);
            }
        }
    }
}

pub(crate) use sv_vkcore::vk_formats::depth_aspects;

fn depth_range(format: vk::Format) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(depth_aspects(format))
        .level_count(1)
        .layer_count(1)
}

/// The attachment access of a temporary depth of `format` (combined formats use
/// DEPTH_STENCIL_ATTACHMENT_OPTIMAL: both planes are attachments).
fn depth_access(format: vk::Format) -> AttachmentAccess {
    AttachmentAccess {
        layout: if depth_aspects(format).contains(vk::ImageAspectFlags::STENCIL) {
            vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
        } else {
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL
        },
        ..DEPTH_ACCESS
    }
}

const DEPTH_ACCESS: AttachmentAccess = AttachmentAccess {
    layout: vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
    stage: vk::PipelineStageFlags2::from_raw(
        vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS.as_raw()
            | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS.as_raw(),
    ),
    access: vk::AccessFlags2::from_raw(
        vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ.as_raw()
            | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE.as_raw(),
    ),
};

impl Drop for TempImage {
    fn drop(&mut self) {
        unsafe {
            if let Some(mut depth) = self.depth.take() {
                depth.destroy(&self.device);
            }
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_image_view(*self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

/// One engine surface holder (the `02F66F80` result) and its native image.
pub(super) struct TempTarget {
    surface: NonZeroUsize,
    image: Arc<TempImage>,
    access: AttachmentAccess,
    depth_access: AttachmentAccess,
}

impl TempTarget {
    pub(super) fn new(surface: NonZeroUsize, image: Arc<TempImage>) -> Self {
        Self {
            surface,
            image,
            access: UNDEFINED_ACCESS,
            depth_access: UNDEFINED_ACCESS,
        }
    }
    pub(super) fn image(&self) -> &Arc<TempImage> {
        &self.image
    }
}

/// Per-frame temp-target bookkeeping. `acquired` holds holders the producer
/// has seen but the setup call has not yet begun; `stack` mirrors the engine's
/// 0x340 entries for temporary targets; `armed` is the surface whose restore
/// the gate at `0051373D` admitted until the typed draw consumes it.
#[derive(Default)]
pub(super) struct TempState {
    acquired: Vec<TempTarget>,
    stack: Vec<TempTarget>,
    armed: Option<(NonZeroUsize, bool)>,
    popped: Option<TempTarget>,
}

impl TempState {
    pub(super) fn is_active(&self) -> bool {
        !self.stack.is_empty()
    }
    pub(super) fn top(&self) -> Option<&TempTarget> {
        self.stack.last()
    }
    pub(super) fn top_mut(&mut self) -> Option<&mut TempTarget> {
        self.stack.last_mut()
    }
    /// A newer producer result for the same holder supersedes an unused one
    /// (the engine released the old surface at `00514E43`); the image itself
    /// stays alive through the recording's retained list.
    pub(super) fn register(&mut self, target: TempTarget) {
        self.acquired.retain(|t| t.surface != target.surface);
        self.acquired.push(target);
    }
    pub(super) fn begin(&mut self, surface: NonZeroUsize) -> Result<&mut TempTarget> {
        ensure!(
            self.armed.is_none() && self.popped.is_none(),
            "temporary target begun inside a pending restore"
        );
        let at = self
            .acquired
            .iter()
            .position(|t| t.surface == surface)
            .context("target setup names a surface the producer did not register")?;
        let target = self.acquired.remove(at);
        self.stack.push(target);
        Ok(self.stack.last_mut().unwrap())
    }
    /// The gate at `0051373D` already proved the engine's top entry is
    /// `renderer+0x1F0`; this ties it to the native stack top.
    pub(super) fn arm(&mut self, surface: NonZeroUsize) -> Result<()> {
        ensure!(
            self.armed.is_none() && self.popped.is_none(),
            "nested temporary restore"
        );
        ensure!(
            self.top().is_some_and(|t| t.surface == surface),
            "restore surface is not the active temporary target"
        );
        self.armed = Some((surface, false));
        Ok(())
    }
    pub(super) fn is_armed(&self) -> bool {
        self.armed.is_some()
    }
    /// `00510DE9` null-context skip: the entry pop (CPU) is about to run.
    pub(super) fn consume_arm_for_pop(&mut self) -> Result<()> {
        let (surface, popped) = self
            .armed
            .as_mut()
            .context("ctx restore skip is not armed")?;
        ensure!(!*popped, "temporary restore popped twice");
        ensure!(
            self.stack.last().is_some_and(|t| t.surface == *surface),
            "temporary stack changed under the restore"
        );
        *popped = true;
        self.popped = self.stack.pop();
        Ok(())
    }
    pub(super) fn pending_restore(&self) -> Option<&TempTarget> {
        self.popped.as_ref()
    }
    pub(super) fn finish_restore(&mut self) {
        self.armed = None;
        self.popped = None;
    }
}

/// Per-recording GPU owners of the restore draw.
pub(super) struct RestoreGpu {
    pipelines: UiDrawPipelines,
    frame: UiDrawFrame,
    quad: UiMeshCacheEntry,
}

impl RestoreGpu {
    /// The native vertex source of the restore: one unit quad, positions in
    /// `[0,1]^2`, mapped to clip space by block A and to UVs by block B.
    /// (The stock source object `renderer+0x9DC8` is a CPU object whose
    /// contents were not recovered; the unit range is an inference.)
    pub(super) unsafe fn new(
        device: &Device,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        frame: RecordingFrame,
    ) -> Result<Self> {
        let mem = unsafe { instance.get_physical_device_memory_properties(physical) };
        let vertices = [0f32, 0., 1., 0., 0., 1., 1., 1.]
            .map(f32::to_le_bytes)
            .concat();
        let quad = unsafe {
            UiMeshCacheEntry::prepare(
                device,
                &mem,
                UiMeshCounts {
                    vertex_stride: NonZeroU32::new(8).unwrap(),
                    vertex_count: 4,
                    index_count: 6,
                },
                &[UiConvertedSpan {
                    vertices: &vertices,
                    indices: &[0, 1, 2, 2, 1, 3],
                }],
            )
        }?;
        Ok(Self {
            pipelines: UiDrawPipelines::new(device),
            frame: UiDrawFrame::new(frame),
            quad,
        })
    }
}

/// Fixed-function state of the restore draw: the interned colour, depth and
/// raster keys of the linked pass and the stencil reference.
///
/// Sources recovered statically: the colour id is set by `08ED15A0(renderer,
/// 1, 1, 1)` at `00513754` to `u16[renderer + 0x9F02 + 2 * (21 or 40)]` (40 when
/// `u32[renderer + 0x1F8]` is 2, 3, 4 or 7) and may be overridden by the
/// material row's 24-byte state record (`ApplyRetailUiMaterialSelection`
/// tail). Depth, raster and stencil reference come from the linked pass objects
/// through the state flush `00129BB0` (ctx `+1221E`, `+1221C`, `+12218`); that
/// flush is not lowered for this draw.
#[derive(Clone, Copy)]
pub(crate) struct RestoreState {
    pub blend: UiRetailBlend,
    /// Interned key `0E385E9A + id * 0x18`.
    pub depth_stencil: [u8; 24],
    /// Interned key `0E384CFC + id * 0x10`.
    pub raster: [u8; 16],
    pub stencil_reference: u32,
}

/// Everything the typed draw consumes, resolved from engine state.
pub(super) struct RestoreDraw<'a> {
    pub selector: u32,
    /// Block A (`renderer[+258]+2A0`, id 0x16): position rows.
    pub position: UiTransformRows,
    /// Block B (`rsp+0xA0`, id 0x22): UV rows.
    pub uv: UiTransformRows,
    pub state: RestoreState,
    /// Origin, size, depth range / x, y, w, h of the restored viewport.
    pub viewport: [f32; 6],
    pub scissor: [i32; 4],
    pub readiness: &'a EffectReadiness,
}

/// Expected block B from the surface rectangle and the source texture size.
/// `005137AD..F2` computes `rect/size` in binary32 and multiplies the
/// identity rows `0E7C1A30`. Returns `None` for a zero-sized texture.
pub(super) fn expected_uv_rows(rect: [i32; 4], tex: [u64; 2]) -> Option<UiTransformRows> {
    if tex[0] == 0 || tex[1] == 0 {
        return None;
    }
    let sx = (rect[2].wrapping_sub(rect[0]) as f32) / (tex[0] as f32);
    let sy = (rect[3].wrapping_sub(rect[1]) as f32) / (tex[1] as f32);
    Some(UiTransformRows([[sx, 0., 0., 0.], [0., sy, 0., 0.]]))
}

fn transition(
    image: vk::Image,
    prior: &mut AttachmentAccess,
    next: AttachmentAccess,
) -> vk::ImageMemoryBarrier2<'static> {
    let barrier = reuse_attachment(image, colour_range(), *prior, next);
    *prior = next;
    barrier
}

/// Begin of the temporary target: undefined contents become transparent black
/// (the group is composited over its parent; the stock clear at `022ED9F0` was
/// not modelled, so this is an inference).
///
/// # Safety
/// No rendering scope is open on `active`'s command buffer.
pub(super) unsafe fn record_temp_begin(
    device: &Device,
    active: RecordingFrame,
    target: &mut TempTarget,
) -> Result<()> {
    let area = vk::Rect2D {
        offset: vk::Offset2D::default(),
        extent: target.image.extent,
    };
    let mut barriers = vec![transition(
        target.image.image,
        &mut target.access,
        COLOR_ACCESS,
    )];
    let clear = [
        rendering_attachment(*target.image.view, COLOR_ACCESS.layout)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.; 4] },
            }),
    ];
    // `022ED9F0` clears with `022EDB90(ctx, 255, colour, 0, 0, 0)` where the
    // colour bytes are `[r8]` of the `0050C0F0` call, `&0` from `00514E8A`: all
    // zero. The depth value argument is zero too (call-site evidence; the
    // callee's parameter order was not decompiled).
    let depth_clear = target.image.depth.as_ref().map(|depth| {
        let access = depth_access(depth.format);
        barriers.push(reuse_attachment(
            depth.image,
            depth_range(depth.format),
            target.depth_access,
            access,
        ));
        target.depth_access = access;
        rendering_attachment(*depth.view, access.layout)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 0.0,
                    stencil: 0,
                },
            })
    });
    let mut scope = vk::RenderingInfo::default()
        .layer_count(1)
        .render_area(area)
        .color_attachments(&clear);
    if let Some(info) = depth_clear.as_ref() {
        scope = scope.depth_attachment(info);
    }
    unsafe {
        record_load_scope(device, active.command_buffer(), &barriers, &scope, || Ok(()))
    }
}

/// Scope on a temporary target for ordered draws (LOAD/STORE).
///
/// # Safety
/// As `record_attachment_scope`: no scope open; `record` records into it.
pub(super) unsafe fn record_temp_scope(
    device: &Device,
    active: RecordingFrame,
    target: &mut TempTarget,
    record: impl FnOnce(Arc<UiPassTargets>) -> Result<()>,
) -> Result<()> {
    ensure!(
        target.access.layout != vk::ImageLayout::UNDEFINED,
        "temporary target was not begun (contents undefined; the begin clear must precede its draws)"
    );
    let targets = target.image.targets();
    let area = targets.render_area;
    let mut barriers = vec![transition(
        target.image.image,
        &mut target.access,
        COLOR_ACCESS,
    )];
    let load = [rendering_attachment(
        *target.image.view,
        COLOR_ACCESS.layout,
    )];
    let depth_load = target.image.depth.as_ref().map(|depth| {
        ensure!(
            target.depth_access.layout != vk::ImageLayout::UNDEFINED,
            "temporary depth was not cleared by the begin"
        );
        let access = depth_access(depth.format);
        barriers.push(reuse_attachment(
            depth.image,
            depth_range(depth.format),
            target.depth_access,
            access,
        ));
        Ok(rendering_attachment(*depth.view, access.layout))
    });
    let depth_load = depth_load.transpose()?;
    target.depth_access = if depth_load.is_some() {
        target.image.depth.as_ref().map_or(DEPTH_ACCESS, |depth| depth_access(depth.format))
    } else {
        target.depth_access
    };
    let mut scope = vk::RenderingInfo::default()
        .layer_count(1)
        .render_area(area)
        .color_attachments(&load);
    if let Some(info) = depth_load.as_ref() {
        scope = scope.depth_attachment(info);
    }
    unsafe {
        record_load_scope(device, active.command_buffer(), &barriers, &scope, || {
            record(targets)
        })
    }
}

/// Destination of the restore: the selected regular pass colour or the
/// enclosing temporary target.
pub(super) enum RestoreDest<'a> {
    Pass {
        pass: &'a mut RecordedRegularPass,
        targets: Arc<UiPassTargets>,
    },
    Temp(&'a mut TempTarget),
}

/// Record the typed restore draw: sample `source` into `dest` through the
/// lowered SF_TexTG program with the engine's two constant blocks. Pixels
/// outside the quad keep their contents (LOAD). Returns the source to the
/// caller for release.
///
/// # Safety
/// `active` is the live recording; no rendering scope is open. `source` and
/// the destination image stay retained through the recording's fence.
pub(super) unsafe fn record_temp_restore(
    device: &Device,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    commands: &FrameCommands,
    active: RecordingFrame,
    gpu: &mut RestoreGpu,
    source: &mut TempTarget,
    dest: RestoreDest<'_>,
    draw: &RestoreDraw<'_>,
) -> Result<()> {
    // Selector 1 is SF_TexTG itself. Selector 9 (SF_BatchTexTG) is admitted only after
    // the strict decode of its vertex stage proves batch 0 equals the SF_TexTG rows
    // (`batch_textg::verify_vertex`); it then runs the lowered SF_TexTG program with
    // table rows `[A0, A1, B0, B1]`. Any other selector has no lowered program.
    let material_selector = match draw.selector {
        LOWERED_SELECTOR => LOWERED_SELECTOR,
        DEFAULT_SELECTOR => {
            batch_textg::admit(draw.readiness)
                .context("selector 9 (SF_BatchTexTG) program is not verified")?;
            ensure!(
                batch_textg::BATCH_INDEX == 0,
                "only batch 0 maps onto the push rows"
            );
            LOWERED_SELECTOR
        }
        other => bail!(
            "restore selector {other:#x} has no lowered program (selector {LOWERED_SELECTOR} = SF_TexTG, \
             selector {DEFAULT_SELECTOR} = {BATCH_TEXTG_NAME})"
        ),
    };
    ensure!(
        draw.position.0.iter().flatten().all(|v| v.is_finite())
            && draw.uv.0.iter().flatten().all(|v| v.is_finite()),
        "restore constant blocks are not finite"
    );
    ensure!(
        source.image.format == vk::Format::R8G8B8A8_UNORM
            || source.image.format == vk::Format::B8G8R8A8_UNORM
            || source.image.format == vk::Format::R8G8B8A8_SRGB,
        "unsupported temporary target format {:?}",
        source.image.format
    );
    let source_token = source.image.token();
    let sampled = Arc::new(UiSampledView {
        title_texture: source_token,
        image: source.image.image,
        view: *source.image.view,
        sampler: source.image.sampler,
        layout: SAMPLED_ACCESS.layout,
        view_type: vk::ImageViewType::TYPE_2D,
        aspect: vk::ImageAspectFlags::COLOR,
        samples: vk::SampleCountFlags::TYPE_1,
        float_sampled: true,
        unnormalized_coordinates: false,
        compare_sampler: false,
        keep_alive: source.image.clone(),
    });
    let source_barrier = transition(source.image.image, &mut source.access, SAMPLED_ACCESS);
    unsafe {
        device.cmd_pipeline_barrier2(
            active.command_buffer(),
            &vk::DependencyInfo::default().image_memory_barriers(&[source_barrier]),
        )
    };
    let rows: [[u32; 2]; 2] = [[0, 0x162], [0, 0]];
    let RestoreGpu {
        pipelines,
        frame,
        quad,
    } = gpu;
    let mut run = |targets: Arc<UiPassTargets>| -> Result<()> {
        ensure!(
            targets.color_image != source.image.image,
            "restore would sample its own destination"
        );
        let state = UiDrawState {
            vertex: UiRetailVertex {
                stride: 8,
                rows: &rows,
                fetch_format: vk::Format::R32G32_SFLOAT,
            },
            blend: draw.state.blend,
            blend_constants: [0.; 4],
            depth_stencil: UiRetailDepthStencil(draw.state.depth_stencil),
            stencil_reference: draw.state.stencil_reference,
            raster: UiRetailRaster(draw.state.raster),
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            primitive_restart: false,
            sample_mask: 1,
            alpha_to_coverage: false,
            alpha_to_one: false,
            sample_shading: false,
            viewport: draw.viewport,
            scissor: draw.scissor,
            title_color: targets.title_color,
            title_depth_stencil: targets.title_depth_stencil,
            title_texture: Some(source_token),
        };
        unsafe {
            frame.record(
                commands,
                pipelines,
                instance,
                physical,
                draw.readiness,
                quad,
                targets,
                &state,
                UiMaterialInput {
                    branch: UiMaterialBranch::Ordinary,
                    fill_kind: 5,
                    selector: material_selector,
                    position: draw.position,
                    fill: UiFill::SingleTexture {
                        sampled: sampled.clone(),
                        uv: draw.uv,
                    },
                },
                UiIndexedDraw {
                    first_index_in_storage: 0,
                    cache_index_byte_offset: 0,
                    index_count: 6,
                    instances: UiDrawInstances::Single,
                },
            )
        }
    };
    match dest {
        RestoreDest::Temp(parent) => {
            ensure!(
                !Arc::ptr_eq(&parent.image, &source.image),
                "restore into itself"
            );
            unsafe { record_temp_scope(device, active, parent, &mut run) }
        }
        RestoreDest::Pass { pass, targets } => {
            let targets_run = targets.clone();
            unsafe {
                record_attachment_scope(device, commands, active, pass, &targets, || {
                    run(targets_run)
                })
            }
        }
    }
}

/// Everything the solid surface fill (`08D05150`) consumes, resolved from
/// engine state by `startup_sf_surface_fill.rs`.
pub(super) struct SolidFillDraw<'a> {
    /// `B, G, R, A` bytes of the engine's colour dword (`SF_Solid` binding order).
    pub bgra: [u8; 4],
    /// Block id 22: the two position rows of the unit quad.
    pub position: UiTransformRows,
    pub state: RestoreState,
    pub viewport: [f32; 6],
    pub scissor: [i32; 4],
    pub readiness: &'a EffectReadiness,
}

/// Record the solid fill through the lowered `SF_Solid` program (selector
/// `0x800000`, the same pass `SF_BatchSolid` row 0 evaluates to once
/// `startup_sf_surface_fill::batch_solid` admitted it). Pixels outside the
/// quad keep their contents (LOAD).
///
/// # Safety
/// `active` is the live recording; no rendering scope is open and the
/// destination stays retained through the recording's fence.
pub(super) unsafe fn record_solid_fill(
    device: &Device,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    commands: &FrameCommands,
    active: RecordingFrame,
    gpu: &mut RestoreGpu,
    dest: RestoreDest<'_>,
    draw: &SolidFillDraw<'_>,
) -> Result<()> {
    ensure!(
        draw.position.0.iter().flatten().all(|v| v.is_finite()),
        "surface fill rows are not finite"
    );
    let rows: [[u32; 2]; 2] = [[0, 0x162], [0, 0]];
    let RestoreGpu {
        pipelines,
        frame,
        quad,
    } = gpu;
    let mut run = |targets: Arc<UiPassTargets>| -> Result<()> {
        let state = UiDrawState {
            vertex: UiRetailVertex {
                stride: 8,
                rows: &rows,
                fetch_format: vk::Format::R32G32_SFLOAT,
            },
            blend: draw.state.blend,
            blend_constants: [0.; 4],
            depth_stencil: UiRetailDepthStencil(draw.state.depth_stencil),
            stencil_reference: draw.state.stencil_reference,
            raster: UiRetailRaster(draw.state.raster),
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            primitive_restart: false,
            sample_mask: 1,
            alpha_to_coverage: false,
            alpha_to_one: false,
            sample_shading: false,
            viewport: draw.viewport,
            scissor: draw.scissor,
            title_color: targets.title_color,
            title_depth_stencil: targets.title_depth_stencil,
            title_texture: None,
        };
        unsafe {
            frame.record(
                commands,
                pipelines,
                instance,
                physical,
                draw.readiness,
                quad,
                targets,
                &state,
                UiMaterialInput {
                    branch: UiMaterialBranch::Ordinary,
                    fill_kind: 2,
                    selector: 0x80_0000,
                    position: draw.position,
                    fill: UiFill::Solid { bgra: draw.bgra },
                },
                UiIndexedDraw {
                    first_index_in_storage: 0,
                    cache_index_byte_offset: 0,
                    index_count: 6,
                    instances: UiDrawInstances::Single,
                },
            )
        }
    };
    match dest {
        RestoreDest::Temp(parent) => unsafe { record_temp_scope(device, active, parent, &mut run) },
        RestoreDest::Pass { pass, targets } => {
            let targets_run = targets.clone();
            unsafe {
                record_attachment_scope(device, commands, active, pass, &targets, || {
                    run(targets_run)
                })
            }
        }
    }
}

// ------------------------------------------------ SF_BatchTexTG (selector 9)

/// Strict decode, exact evaluation and admission of the default restore
/// program: FXDB `scaleform_shaders_base1` technique 96 `SF_BatchTexTG`,
/// vertex stage family 0 ordinal 92, fragment stage family 1 ordinal 87.
///
/// Evidence (static, from the local FXDB dump; nothing here was observed):
///
/// * The fragment stage (header and code) is byte-identical to the SF_TexTG
///   fragment stage (ordinal 87, same FNV fingerprints as `startup_ui_material`).
/// * The vertex stage is an RDNA2 NGG program: a fetch prelude (`[0, 0x16c)`,
///   guarded by a fingerprint like the SF_TexTG lowering guards its prelude),
///   then a straight-line window `[0x16c, 0x228)` decoded here word by word:
///   `buffer_load_format_x v0` (attribute 0: the **batch index**) and
///   `buffer_load_format_xy v16` (attribute 1: position x, y) precede it; the
///   window builds the four row offsets `16 * (4i + {1, 0, 3, 2})` through
///   `v_lshl_add_u32`/`v_cvt_f32_u32`/`v_add_f32 1.1, 0.1`/`v_cvt_i32_f32`/
///   `v_lshlrev_b32 4`, issues four `global_load_dwordx4` from the per-batch
///   constant table at `s[8:9]` and evaluates, with separately rounded
///   `v_mad_f32`/`v_mac_f32`, `row(x, y) = (x * r.x + r.w) + y * r.y` for
///   position x/y = rows `4i`, `4i + 1` and UV x/y = rows `4i + 2`, `4i + 3`,
///   exporting `pos = (px, py, 0, 1)` (target 12) and `uv = (u, v)` (target 32).
/// * For batch index 0 the four rows are exactly the SF_TexTG push rows
///   (position rows 0/1, UV rows 2/3) and the association of the float
///   operations is the SF_TexTG vertex program's (`0xf0..0x120`). The restore
///   draw therefore runs the lowered SF_TexTG program with
///   `[block A rows, block B rows]` as table row 0..3 — **only** when the batch
///   index is the constant [`BATCH_INDEX`] (an inference: the restore draw
///   publishes exactly one 64-byte constant table; the vertex stream of the
///   quad is not observed).
pub(super) mod batch_textg {
    use anyhow::{Context, Result, bail, ensure};

    use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};

    pub(in super::super) const EFFECT: &str = "scaleform_shaders_base1";
    pub(in super::super) const TECHNIQUE: &str = "SF_BatchTexTG";
    /// The one batch the restore draw publishes (inference, see module docs).
    pub(in super::super) const BATCH_INDEX: u32 = 0;
    const PASS_RECORD: u64 = 0x8bc7_d5ea_1bf8_c4e6;
    const VERTEX: (u32, u64, u64) = (92, 0x31ef_5331_f256_d01c, 0xddd7_7bb7_a56d_318b);
    const FRAGMENT: (u32, u64, u64) = (87, 0x3bae_f315_937d_0d5e, 0xa92e_07b3_8d10_2895);
    const PRELUDE_END: usize = 0x16c;
    const PRELUDE: u64 = 0xdfa3_042c_b346_c7f6;
    const END: usize = 0x228;
    const MAX_INDEX: u32 = 1 << 20;

    pub(in super::super) fn fingerprint(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    pub(in super::super) fn word(code: &[u8], pc: usize) -> Result<u32> {
        let bytes = code.get(pc..pc + 4).context("truncated SF_BatchTexTG vertex stage")?;
        Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
    }

    /// The decoded straight-line window (VGPR numbers are plain indices).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(in super::super) enum Ins {
        /// `v_lshlrev_b32 dst, shift, src`
        ShlImm { dst: u8, shift: u8, src: u8 },
        /// `v_lshl_add_u32 dst, src, shift, add`
        LshlAdd { dst: u8, src: u8, shift: u8, add: u8 },
        CvtF32U32 { dst: u8, src: u8 },
        CvtI32F32 { dst: u8, src: u8 },
        /// `v_add_f32 dst, literal, src`
        AddLit { dst: u8, lit: u32, src: u8 },
        /// `global_load_dwordx4 v[dst..dst+4], addr, s[base..]` (offset 0)
        Load4 { dst: u8, addr: u8, sbase: u8 },
        /// `v_mad_f32 dst, a, b, c` (separately rounded)
        Mad { dst: u8, a: u8, b: u8, c: u8 },
        /// `v_mac_f32 dst, a, b` (`dst = a * b + dst`)
        Mac { dst: u8, a: u8, b: u8 },
        /// `exp pos0` (target 12, all four components)
        ExportPosition { regs: [u8; 4] },
        /// `exp param0` (target 32, x and y)
        ExportParam { regs: [u8; 2] },
        End,
    }

    fn vgpr(source: u32) -> Result<u8> {
        ensure!((256..512).contains(&source), "operand {source:#x} is not a VGPR");
        Ok((source - 256) as u8)
    }

    fn inline_int(source: u32) -> Result<u8> {
        ensure!(
            (128..=192).contains(&source),
            "operand {source:#x} is not an inline integer constant"
        );
        Ok((source - 128) as u8)
    }

    /// Decode `[0x16c, 0x228)`. Anything outside the verified instruction set
    /// refuses; waits (`s_waitcnt`) are dropped because the evaluator is in order.
    pub(in super::super) fn decode_window(code: &[u8]) -> Result<Vec<Ins>> {
        decode_range(code, PRELUDE_END, END)
    }

    /// [`decode_window`] over `[start, end)`; the window must end exactly at
    /// its `s_endpgm`. `SF_BatchSolid` (`startup_sf_surface_fill.rs`) shares
    /// the instruction set with a different window.
    pub(in super::super) fn decode_range(code: &[u8], start: usize, end: usize) -> Result<Vec<Ins>> {
        let mut out = Vec::new();
        let mut pc = start;
        while pc < end {
            let w = word(code, pc)?;
            let here = pc;
            let at = move |what: &str| format!("{what} at {here:#x} ({w:#010x})");
            if w >> 16 == 0xbf8c {
                pc += 4;
                continue;
            }
            if w == 0xbf81_0000 {
                out.push(Ins::End);
                pc += 4;
                break;
            }
            let class = w >> 25;
            let ins = if class == 0x3f {
                // VOP1 with a VGPR source.
                let op = (w >> 9) & 0xff;
                let (dst, src) = (((w >> 17) & 0xff) as u8, vgpr(w & 0x1ff).with_context(|| at("VOP1"))?);
                pc += 4;
                match op {
                    6 => Ins::CvtF32U32 { dst, src },
                    8 => Ins::CvtI32F32 { dst, src },
                    _ => bail!("unsupported VOP1 opcode {op} at {:#x}", pc - 4),
                }
            } else if class == 0x3e {
                bail!("unexpected VOPC {}", at("compare"));
            } else if w >> 31 == 0 {
                let op = (w >> 25) & 0x3f;
                let dst = ((w >> 17) & 0xff) as u8;
                let vsrc1 = ((w >> 9) & 0xff) as u8;
                let src0 = w & 0x1ff;
                match op {
                    // v_add_f32 with the literal constant.
                    3 => {
                        ensure!(src0 == 255, "{}", at("v_add_f32 without a literal"));
                        let lit = word(code, pc + 4)?;
                        pc += 8;
                        Ins::AddLit { dst, lit, src: vsrc1 }
                    }
                    // v_lshlrev_b32 by an inline integer.
                    0x1a => {
                        pc += 4;
                        Ins::ShlImm { dst, shift: inline_int(src0).with_context(|| at("shift"))?, src: vsrc1 }
                    }
                    // v_mac_f32
                    0x1f => {
                        pc += 4;
                        Ins::Mac { dst, a: vgpr(src0).with_context(|| at("v_mac_f32"))?, b: vsrc1 }
                    }
                    _ => bail!("unsupported VOP2 opcode {op:#x} at {pc:#x}"),
                }
            } else if w >> 26 == 0x35 {
                // VOP3: no abs, clamp, omod or neg anywhere.
                let w2 = word(code, pc + 4)?;
                ensure!(
                    (w >> 8) & 0x7f == 0 && (w >> 15) & 1 == 0 && w2 >> 27 == 0,
                    "{}",
                    at("VOP3 modifier")
                );
                let op = (w >> 16) & 0x3ff;
                let dst = (w & 0xff) as u8;
                let [s0, s1, s2] = [w2 & 0x1ff, (w2 >> 9) & 0x1ff, (w2 >> 18) & 0x1ff];
                pc += 8;
                match op {
                    0x141 => Ins::Mad {
                        dst,
                        a: vgpr(s0)?,
                        b: vgpr(s1)?,
                        c: vgpr(s2)?,
                    },
                    0x346 => Ins::LshlAdd {
                        dst,
                        src: vgpr(s0)?,
                        shift: inline_int(s1)?,
                        add: inline_int(s2)?,
                    },
                    _ => bail!("unsupported VOP3 opcode {op:#x} at {:#x}", pc - 8),
                }
            } else if w >> 26 == 0x37 {
                // FLAT segment 2 (global), op 0x0e = dwordx4, no offset, no cache bits.
                let w2 = word(code, pc + 4)?;
                ensure!(
                    w & 0xfff == 0
                        && (w >> 12) & 3 == 0
                        && (w >> 14) & 3 == 2
                        && (w >> 16) & 3 == 0
                        && (w >> 18) & 0x7f == 0x0e
                        && (w2 >> 8) & 0xff == 0
                        && (w2 >> 23) & 1 == 0,
                    "{}",
                    at("unsupported FLAT form")
                );
                pc += 8;
                Ins::Load4 {
                    dst: (w2 >> 24) as u8,
                    addr: (w2 & 0xff) as u8,
                    sbase: ((w2 >> 16) & 0x7f) as u8,
                }
            } else if w >> 26 == 0x3e {
                // EXP: not compressed, no valid-mask.
                let w2 = word(code, pc + 4)?;
                ensure!((w >> 10) & 1 == 0 && (w >> 12) & 1 == 0, "{}", at("compressed or vm export"));
                let (target, enable) = ((w >> 4) & 0x3f, w & 0xf);
                let regs = w2.to_le_bytes();
                pc += 8;
                match (target, enable) {
                    (12, 0xf) => Ins::ExportPosition { regs },
                    (32, 0x3) => Ins::ExportParam { regs: [regs[0], regs[1]] },
                    _ => bail!("unsupported export target {target} mask {enable:#x}"),
                }
            } else {
                bail!("unsupported instruction {}", at("word"));
            };
            out.push(ins);
        }
        ensure!(
            out.last() == Some(&Ins::End) && pc == end,
            "vertex window does not end at s_endpgm {:#x}",
            end - 4
        );
        Ok(out)
    }

    /// Results of one vertex.
    #[derive(Debug, PartialEq)]
    pub(in super::super) struct Output {
        pub position: [f32; 4],
        pub uv: [f32; 2],
        /// Table rows (16-byte units) fetched, in program order.
        pub rows: Vec<u32>,
    }

    /// Evaluate the decoded window for batch `index` and vertex `xy`. `table`
    /// returns one 16-byte row; VGPR 18/19 hold the prelude constants 0.0/1.0.
    pub(in super::super) fn evaluate(
        window: &[Ins],
        index: u32,
        xy: [f32; 2],
        table: &dyn Fn(u32) -> [f32; 4],
    ) -> Result<Output> {
        evaluate_with(window, index, xy, table, [16, 17, 18, 19], true)
    }

    /// [`evaluate`] with the VGPRs of the position attribute `[x, y]` and the
    /// prelude constants `[0.0, 1.0]` given; `need_uv` false admits a program
    /// without the parameter export (`uv` is then zero).
    pub(in super::super) fn evaluate_with(
        window: &[Ins],
        index: u32,
        xy: [f32; 2],
        table: &dyn Fn(u32) -> [f32; 4],
        regs: [u8; 4],
        need_uv: bool,
    ) -> Result<Output> {
        let mut v = [0u32; 256];
        v[0] = index;
        v[usize::from(regs[0])] = xy[0].to_bits();
        v[usize::from(regs[1])] = xy[1].to_bits();
        v[usize::from(regs[2])] = 0.0f32.to_bits();
        v[usize::from(regs[3])] = 1.0f32.to_bits();
        let f = |v: &[u32; 256], r: u8| f32::from_bits(v[usize::from(r)]);
        let mut rows = Vec::new();
        let (mut position, mut uv) = (None, None);
        for ins in window {
            match *ins {
                Ins::ShlImm { dst, shift, src } => v[dst as usize] = v[src as usize] << (shift & 31),
                Ins::LshlAdd { dst, src, shift, add } => {
                    v[dst as usize] = (v[src as usize] << (shift & 31)).wrapping_add(u32::from(add))
                }
                Ins::CvtF32U32 { dst, src } => v[dst as usize] = (v[src as usize] as f32).to_bits(),
                Ins::CvtI32F32 { dst, src } => {
                    // Truncating, saturating, NaN -> 0 (the Rust cast is exactly that).
                    v[dst as usize] = (f(&v, src) as i32) as u32
                }
                Ins::AddLit { dst, lit, src } => {
                    v[dst as usize] = (f32::from_bits(lit) + f(&v, src)).to_bits()
                }
                Ins::Load4 { dst, addr, .. } => {
                    let offset = v[addr as usize];
                    ensure!(offset % 16 == 0, "table fetch offset {offset:#x} is not a row");
                    let row = offset / 16;
                    rows.push(row);
                    for (k, value) in table(row).into_iter().enumerate() {
                        v[usize::from(dst) + k] = value.to_bits();
                    }
                }
                Ins::Mad { dst, a, b, c } => {
                    let product = f(&v, a) * f(&v, b);
                    v[dst as usize] = (product + f(&v, c)).to_bits();
                }
                Ins::Mac { dst, a, b } => {
                    let product = f(&v, a) * f(&v, b);
                    v[dst as usize] = (product + f(&v, dst)).to_bits();
                }
                Ins::ExportPosition { regs } => position = Some(regs.map(|r| f(&v, r))),
                Ins::ExportParam { regs } => uv = Some(regs.map(|r| f(&v, r))),
                Ins::End => {}
            }
        }
        Ok(Output {
            position: position.context("no position export")?,
            uv: if need_uv {
                uv.context("no parameter export")?
            } else {
                ensure!(uv.is_none(), "unexpected parameter export");
                [0.0; 2]
            },
            rows,
        })
    }

    /// `row(x, y)` of the SF_TexTG vertex program (`0xf0..0x120`): a mad, then a mac.
    pub(in super::super) fn textg_row(row: [f32; 4], xy: [f32; 2]) -> f32 {
        let first = xy[0] * row[0];
        let sum = first + row[3];
        let second = xy[1] * row[1];
        second + sum
    }

    /// Strict verification of the vertex stage against the SF_TexTG contract.
    pub(in super::super) fn verify_vertex(code: &[u8]) -> Result<()> {
        ensure!(code.len() >= END, "SF_BatchTexTG vertex stage is shorter than its code");
        ensure!(
            fingerprint(&code[..PRELUDE_END]) == PRELUDE,
            "changed SF_BatchTexTG fetch prelude"
        );
        // Constants the evaluator assumes: v_mov v18, 0 and v_mov v19, 1.0, then the
        // two typed-buffer fetches: attribute 0 (x components) into v0, attribute 1 (xy) into v16.
        for (pc, expect) in [
            (0x40, 0x7e24_0280),
            (0x64, 0x7e26_02f2),
            (0xe4, 0xe000_2000),
            (0xe8, 0x6b00_0000),
            (0x160, 0xe004_2000),
            (0x164, 0x6a00_1001),
        ] {
            ensure!(word(code, pc)? == expect, "unexpected prelude word at {pc:#x}");
        }
        let window = decode_window(code)?;
        // Exact structure of the four-row table fetch and the export registers.
        let loads = window.iter().filter(|i| matches!(i, Ins::Load4 { .. })).count();
        ensure!(loads == 4, "expected four table fetches, found {loads}");
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let unit = |bits: u64| ((bits >> 40) as f32 / (1u64 << 24) as f32) * 16.0 - 8.0;
        for round in 0..4096u32 {
            let index = match round {
                0 => 0,
                1 => 1,
                2 => MAX_INDEX,
                _ => (next() % u64::from(MAX_INDEX + 1)) as u32,
            };
            let salt = next();
            let rows = move |row: u32| -> [f32; 4] {
                let mut h = salt ^ (u64::from(row).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                std::array::from_fn(|_| {
                    h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    unit(h)
                })
            };
            let xy = [unit(next()) * 100.0, unit(next()) * 100.0];
            let got = evaluate(&window, index, xy, &rows)?;
            let base = 4 * index;
            ensure!(
                got.rows == [base + 1, base, base + 3, base + 2],
                "unexpected table rows {:?} for batch {index}",
                got.rows
            );
            let expected_position = [
                textg_row(rows(base), xy),
                textg_row(rows(base + 1), xy),
                0.0,
                1.0,
            ];
            let expected_uv = [textg_row(rows(base + 2), xy), textg_row(rows(base + 3), xy)];
            ensure!(
                got.position.map(f32::to_bits) == expected_position.map(f32::to_bits)
                    && got.uv.map(f32::to_bits) == expected_uv.map(f32::to_bits),
                "SF_BatchTexTG batch {index} differs from the SF_TexTG row arithmetic"
            );
        }
        Ok(())
    }

    /// Admit selector 9 for the restore draw: identity of the pass, its two
    /// stages and the strict vertex verification. On success the draw may run
    /// the lowered SF_TexTG program with table rows `[A0, A1, B0, B1]`.
    pub(in super::super) fn admit(readiness: &EffectReadiness) -> Result<()> {
        let bytes = readiness.catalog().bytes();
        let effect = readiness
            .effect(EFFECT)
            .context("missing local scaleform_shaders_base1 effect")?;
        let pass = readiness
            .technique(effect, TECHNIQUE)
            .and_then(|technique| effect.pass(technique.ordinal, 0))
            .context("missing local SF_BatchTexTG technique")?;
        let PassStages::Graphics {
            vertex,
            fragment: Some(fragment),
            ..
        } = &pass.stages
        else {
            bail!("SF_BatchTexTG pass lacks its graphics pair");
        };
        ensure!(
            fingerprint(&bytes[pass.record.clone()]) == PASS_RECORD,
            "unexpected SF_BatchTexTG pass record"
        );
        let stage = |id: StageId, family: u8, (ordinal, header, code): (u32, u64, u64)| {
            ensure!(
                id == (StageId { ordinal, family }),
                "unexpected SF_BatchTexTG stage identity {id:?}"
            );
            let program = readiness
                .stage(id)
                .and_then(|stage| stage.program.as_ref())
                .context("missing local SF_BatchTexTG stage program")?;
            let (header_bytes, code_bytes) =
                (&bytes[program.header.clone()], &bytes[program.code.clone()]);
            ensure!(
                fingerprint(header_bytes) == header && fingerprint(code_bytes) == code,
                "changed SF_BatchTexTG shader {id:?}"
            );
            Ok(code_bytes)
        };
        let vertex_code = stage(*vertex, 0, VERTEX)?;
        stage(*fragment, 1, FRAGMENT)?;
        verify_vertex(vertex_code)
    }
}

// ------------------------------------------------- legacy ctx block A (+0x2A0)

/// The typed value of the legacy context's `+0x2A0` block: two rows
/// `[[a, b, ., tx], [c, d, ., ty]]` (`01A1FA70` loads `+0x2A0/2A4/2A8/2AC` and
/// `+0x2B0/2B4/2B8/2BC` and inverts `det = [2B0]*[2A4] - [2B4]*[2A0]`).
///
/// Producer: **not recovered** (round 4). The static scans over the whole ELF
/// (every instruction that writes a `[reg + 0x2A0..0x2BC]` operand, 2,154
/// functions, then those that also write the ctx matrices `+0x120/+0x1E0/+0x1F0/
/// +0x280` or the interned ids `+0x12218..+0x12228`) leave only whole-struct
/// by-value copies of the ctx `+0x20..+0x2D0` span (frame jobs, camera
/// objects), never a writer that computes the rows. The constructors
/// (`03B2A590`/`03B2A640` memset the whole `0x49100` allocation to zero,
/// `03B2A6F0` and `03B2A820` never write `+0x2A0`), `08EE76E0`/`08EE7270` (the
/// 0x340 entry restore/assign) stop at `+0x290`, and the `0x6A0`-byte viewport
/// objects (`03465B00` zeroes, `03465C00` stages centre/extent at `+0x2A0`) are
/// a different class (singular as a 2x4 block). A ctx that nothing wrote holds
/// zeros, which `01A1FA70` treats as singular (`01A1FD44`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LegacyCtxBlockA(pub [[f32; 4]; 2]);

impl LegacyCtxBlockA {
    /// Validate a native producer's rows: finite and not singular
    /// (`det == 0` takes the engine's degenerate path at `01A1FD44`).
    pub(crate) fn new(rows: [[f32; 4]; 2]) -> Result<Self> {
        ensure!(
            rows.iter().flatten().all(|v| v.is_finite()),
            "block A rows are not finite"
        );
        let det = rows[1][0] * rows[0][1] - rows[1][1] * rows[0][0];
        ensure!(det != 0.0, "block A is singular (01A1FA70 takes its degenerate path)");
        Ok(Self(rows))
    }

    /// What a never-written ctx holds (the memset state): all zero. Not usable
    /// for drawing; kept so callers can name the stock value explicitly.
    pub(crate) const STOCK_ZERO: Self = Self([[0.0; 4]; 2]);

    pub(crate) fn rows(self) -> UiTransformRows {
        UiTransformRows(self.0)
    }
}

// ------------------------------------------------------ draw state derivation

/// Read access to guest memory so the derivation can be exercised on a sparse
/// image in tests and on the live process through [`RawGuest`].
pub(crate) trait GuestMemory {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;
}

/// The live process (guest and host share the address space).
pub(crate) struct RawGuest;

impl GuestMemory for RawGuest {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        ensure!(
            address >= 0x10000 && address.checked_add(out.len()).is_some_and(|end| end < (1 << 47)),
            "guest address {address:#x} is not a plausible pointer"
        );
        unsafe { std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len()) };
        Ok(())
    }
}

fn read_as<T: Copy + Default, const N: usize>(
    mem: &dyn GuestMemory,
    address: usize,
    parse: impl FnOnce([u8; N]) -> T,
) -> Result<T> {
    let mut bytes = [0u8; N];
    mem.read(address, &mut bytes)?;
    Ok(parse(bytes))
}

fn read_u8(mem: &dyn GuestMemory, a: usize) -> Result<u8> {
    read_as::<u8, 1>(mem, a, |b| b[0])
}
fn read_u16(mem: &dyn GuestMemory, a: usize) -> Result<u16> {
    read_as::<u16, 2>(mem, a, u16::from_le_bytes)
}
fn read_u32(mem: &dyn GuestMemory, a: usize) -> Result<u32> {
    read_as::<u32, 4>(mem, a, u32::from_le_bytes)
}
fn read_usize(mem: &dyn GuestMemory, a: usize) -> Result<usize> {
    Ok(read_as::<u64, 8>(mem, a, u64::from_le_bytes)? as usize)
}

/// Static derivation of the restore draw's fixed-function state.
///
/// Sources (ELF VA; PE RVA = VA + 0x10000; static evidence only):
///
/// * **Blend-mode id**, `00513754: 08ED15A0(renderer, 1, 1, 1)`: the setter
///   writes `ctx+0x12228 = u16[renderer + 0x9F02 + 2 * idx]` with `idx = 21`,
///   or `idx = 40` when `u32[renderer + 0x1F8]` is 2, 3, 4 or 7 (`156 >> n & 1`).
/// * **Pass ids**, state flush `00129BB0`: when `ctx+0x121E0` holds a pass
///   record the flush reads colour id `u16 +0x18`, depth id `u16 +0x1A`, raster
///   id `u8 +0x1C` from it, otherwise `ctx+0x12228 / +0x1221E / +0x1221C`. The
///   record of the bound pass is `[effect + 0xC78][(u32[effect + 0xC68 + 4 *
///   technique] >> 15) & 0x1FF]` (`011DE090`, `01A23A3B..77`) with `effect =
///   [[hal + 0x1230] + 8 * row]`, the HAL cache row of the material
///   (`dword_9EBBF90[96] = 1`); `hal` is the `renderer` argument (rbx of `00512B40`).
/// * **Interned keys** (interner store sites): colour `0E389002 + id * 0x44`
///   (blend slot = key bytes 4..12), depth/stencil `0E385E9A + id * 0x18`,
///   raster `0E384CFC + id * 0x10`.
///
/// The two colour-id sources must agree; when they do not the derivation
/// refuses instead of choosing (the stock `ctx+0x121E0` value at the restore is
/// unknown). The write mask is `0xF` (the null ctx has no `+0x12210`), the
/// stencil reference 0 (no material state record sets bit 3 for this pass).
pub(crate) mod engine_state {
    use super::*;

    /// `renderer` of this module is the Scaleform HAL object of `RenderRetailTypeOneUiViewportContent`
    /// (`+0x258` legacy ctx, `+0x1220` selector, `+0x1230` effect array; `startup_sf_publish`
    /// reaches the title renderer through `HAL+0x2560`).
    const EFFECT_ARRAY: usize = 0x1230;
    /// `dword_9EBBF90[96]`: HAL effect-cache row of `scaleform_shaders_base1`.
    pub(crate) const EFFECT_ROW: usize = 1;
    /// FXDB technique ordinal of SF_BatchTexTG (= pass ordinal).
    pub(crate) const TECHNIQUE: usize = 96;
    const POOL_IDS: usize = 0x200;
    const PE_SHIFT: usize = 0x10000;
    pub(crate) const COLOR_TABLE: usize = 0x0E38_9002;
    const COLOR_RECORD: usize = 0x44;
    pub(crate) const DEPTH_TABLE: usize = 0x0E38_5E9A;
    const DEPTH_RECORD: usize = 0x18;
    pub(crate) const RASTER_TABLE: usize = 0x0E38_4CFC;
    const RASTER_RECORD: usize = 0x10;

    /// `08ED15A0(renderer, 1, 1, 1)`: the colour id the blend-mode setter publishes.
    pub(crate) fn blend_mode_colour_id(mem: &dyn GuestMemory, renderer: usize) -> Result<u16> {
        let mode = read_u32(mem, renderer + 0x1f8)?;
        let index = if mode < 8 && (156u32 >> mode) & 1 == 1 { 40 } else { 21 };
        read_u16(mem, renderer + 0x9f02 + 2 * index)
    }

    /// The bound pass record (`+0x10` recipe, `+0x18/+0x1A/+0x1C` ids).
    pub(crate) fn pass_record(mem: &dyn GuestMemory, renderer: usize) -> Result<usize> {
        let effects = read_usize(mem, renderer + EFFECT_ARRAY)?;
        let effect = read_usize(mem, effects + 8 * EFFECT_ROW)?;
        ensure!(effect != 0, "HAL effect row {EFFECT_ROW} is not published");
        let word = read_u32(mem, effect + 0xc68 + 4 * TECHNIQUE)?;
        let pass = ((word >> 15) & 0x1ff) as usize;
        ensure!(pass == TECHNIQUE, "technique word {word:#x} selects pass {pass}, not {TECHNIQUE}");
        let objects = read_usize(mem, effect + 0xc78)?;
        let record = read_usize(mem, objects + 8 * pass)?;
        ensure!(record != 0, "linked pass object {pass} is not published");
        Ok(record)
    }

    /// Interned state keys of explicit ids (colour `0E389002`, depth/stencil
    /// `0E385E9A`, raster `0E384CFC`), as [`derive`] reads them from the
    /// pass record. Used by the surface fill, whose ids come from the native
    /// child begin and material receipts (`startup_sf_surface_fill.rs`).
    pub(crate) fn state_from_ids(
        mem: &dyn GuestMemory,
        image: usize,
        colour: u16,
        depth: u16,
        raster: u8,
        stencil_reference: u32,
    ) -> Result<RestoreState> {
        ensure!(
            usize::from(colour) < POOL_IDS && usize::from(depth) < POOL_IDS,
            "state ids {:?} outside the interner pools",
            (colour, depth, raster)
        );
        ensure!(usize::from(raster) < POOL_IDS, "raster id {raster} outside the interner pool");
        let at = |table: usize, id: u16, size: usize| image + PE_SHIFT + table + usize::from(id) * size;
        let mut color_key = [0u8; COLOR_RECORD];
        mem.read(at(COLOR_TABLE, colour, COLOR_RECORD), &mut color_key)?;
        let mut depth_stencil = [0u8; DEPTH_RECORD];
        mem.read(at(DEPTH_TABLE, depth, DEPTH_RECORD), &mut depth_stencil)?;
        let mut raster_key = [0u8; RASTER_RECORD];
        mem.read(at(RASTER_TABLE, u16::from(raster), RASTER_RECORD), &mut raster_key)?;
        Ok(RestoreState {
            blend: UiRetailBlend {
                slot: color_key[4..12].try_into().unwrap(),
                context_mask: 15,
            },
            depth_stencil,
            raster: raster_key,
            stencil_reference,
        })
    }

    pub(crate) fn derive(
        mem: &dyn GuestMemory,
        image: usize,
        renderer: usize,
    ) -> Result<RestoreState> {
        let mode_colour = blend_mode_colour_id(mem, renderer)?;
        let record = pass_record(mem, renderer)?;
        let colour = read_u16(mem, record + 0x18)?;
        let depth = read_u16(mem, record + 0x1a)?;
        let raster = read_u8(mem, record + 0x1c)?;
        ensure!(
            usize::from(colour) < POOL_IDS
                && usize::from(depth) < POOL_IDS
                && usize::from(raster) < POOL_IDS,
            "state ids {:?} outside the interner pools",
            (colour, depth, raster)
        );
        ensure!(
            colour == mode_colour,
            "ambiguous restore colour state: blend-mode id {mode_colour} (08ED15A0) vs pass record id {colour} (00129BB0)"
        );
        let at = |table: usize, id: u16, size: usize| image + PE_SHIFT + table + usize::from(id) * size;
        let mut color_key = [0u8; COLOR_RECORD];
        mem.read(at(COLOR_TABLE, colour, COLOR_RECORD), &mut color_key)?;
        let mut depth_stencil = [0u8; DEPTH_RECORD];
        mem.read(at(DEPTH_TABLE, depth, DEPTH_RECORD), &mut depth_stencil)?;
        let mut raster_key = [0u8; RASTER_RECORD];
        mem.read(at(RASTER_TABLE, u16::from(raster), RASTER_RECORD), &mut raster_key)?;
        Ok(RestoreState {
            blend: UiRetailBlend {
                slot: color_key[4..12].try_into().unwrap(),
                context_mask: 15,
            },
            depth_stencil,
            raster: raster_key,
            stencil_reference: 0,
        })
    }
}

/// Title image base of the last restore bridge call (the provider callbacks
/// receive only the renderer).
static IMAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Provider-compatible derivation over the live process: `pass_state:
/// restore_engine_pass_state`. `None` until a bridge supplied the image base or
/// when any engine field fails its check.
pub(crate) fn restore_engine_pass_state(renderer: usize) -> Option<RestoreState> {
    let image = IMAGE.load(std::sync::atomic::Ordering::Relaxed);
    if image == 0 {
        return None;
    }
    match engine_state::derive(&RawGuest, image, renderer) {
        Ok(state) => Some(state),
        Err(error) => {
            eprintln!("SkylineVice restore pass state refused: {error:#}");
            None
        }
    }
}

// ---------------------------------------------------------------- providers

/// Native owners of what the restore needs from the legacy context. All three
/// are absent today: the null-context renderer has no producer for them.
pub(crate) struct RestoreProvider {
    pub readiness: Arc<EffectReadiness>,
    /// Block A: the ctx-held `+0x2A0` transform rows.
    pub position_rows: fn(renderer: usize) -> Option<[[f32; 4]; 2]>,
    /// Fixed-function state of the restore draw's linked pass.
    pub pass_state: fn(renderer: usize) -> Option<RestoreState>,
}

static PROVIDER: Mutex<Option<Arc<RestoreProvider>>> = Mutex::new(None);

pub(crate) fn register_restore_provider(provider: RestoreProvider) -> Result<()> {
    *PROVIDER
        .lock()
        .map_err(|_| anyhow::anyhow!("restore provider lock poisoned"))? = Some(Arc::new(provider));
    Ok(())
}

pub(super) fn provider() -> Option<Arc<RestoreProvider>> {
    PROVIDER.lock().ok()?.clone()
}

// ------------------------------------------------------------------- bridges

unsafe fn word<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

/// The renderer fields the stock selection reads (`08D091C0`): default
/// selector 9; an active override object (`renderer+0x1208[idx]`, `idx` at
/// `+0x1220`) would need its guest vcall, which is not run here.
unsafe fn restore_selector(renderer: *const u8) -> Result<u32> {
    let index = unsafe { word::<i32>(renderer, 0x1220) };
    if index < 0 {
        return Ok(DEFAULT_SELECTOR);
    }
    let table = unsafe { word::<usize>(renderer, 0x1208) };
    ensure!(table != 0, "selector override table is missing");
    let object = unsafe { ((table + 8 * index as usize) as *const usize).read_unaligned() };
    ensure!(
        object == 0,
        "restore selector override object {object:#x} needs its guest vcall"
    );
    Ok(DEFAULT_SELECTOR)
}

fn guard_scope(content: &OrderedUiContent, image: usize, receiver: usize) -> Result<()> {
    let scope = content
        .scope_for_restore()
        .context("temporary restore outside an admitted ordered UI record")?;
    ensure!(
        scope.image == image && scope.receiver.get() == receiver,
        "temporary restore receiver changed"
    );
    Ok(())
}

/// Called after the stock `02F66F80` returned `surface` (RAX). Non-null
/// `renderer+0x258` or a null surface (allocation failure) keep the stock
/// path: status 0.
///
/// # Safety
/// Byte-checked thunk at `00514E2F`; `dims` is the pair copied from
/// `[RBP-0x60]` before the call (low = width, high = height).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_ui_temp_acquire(
    image: *const u8,
    renderer: *const u8,
    dims: u64,
    surface: *const u8,
) -> u32 {
    effect_bridge_result("acquire temporary UI target", || {
        // r78: `+0x258` is the CPU MatrixState of an initialised HAL; only a
        // live console context (`+0x9BA0`) keeps the stock-only acquire.
        if renderer.is_null() || unsafe { word::<usize>(renderer, 0x9ba0) } != 0 {
            return Ok(0);
        }
        let Some(surface) = NonZeroUsize::new(surface.addr()) else {
            return Ok(0);
        };
        let (w, h) = (dims as u32 as i32, (dims >> 32) as u32 as i32);
        ensure!(w > 0 && h > 0, "temporary UI target dims {w}x{h}");
        with_startup_device(|instance, physical, device| {
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context
                    .first_frame
                    .as_mut()
                    .context("missing ordered UI recording")?;
                let active = frame
                    .commands
                    .active()
                    .context("missing active command buffer")?;
                let pass = frame
                    .regular_pass
                    .as_ref()
                    .context("missing selected UI pass")?;
                let format = pass
                    .color
                    .as_ref()
                    .context("missing selected UI colour")?
                    .0
                    .binding()
                    .format;
                // `02F66F80(.., a3 = 1, ..)` always returns a holder with a depth
                // texture; its format is the manager's. The selected pass depth is
                // the best native counterpart; a pass without depth uses D32_SFLOAT.
                let depth_format = pass
                    .depth
                    .as_ref()
                    .map_or(vk::Format::D32_SFLOAT, |(t, _)| t.binding().format);
                let ui = frame
                    .regular_ui
                    .as_mut()
                    .context("missing ordered UI state")?;
                guard_scope(&ui.ordered_content, image.addr(), renderer.addr())?;
                let extent = vk::Extent2D {
                    width: w as u32,
                    height: h as u32,
                };
                let target = Arc::new(unsafe {
                    TempImage::create(instance, physical, device, extent, format, Some(depth_format))
                }?);
                frame.commands.retain(active.key(), target.clone())?;
                ui.ordered_content
                    .temps_mut()
                    .register(TempTarget::new(surface, target));
                Ok(1)
            })
        })
    })
    .unwrap_or(2)
}

/// `0050CB8E` null-context arm of `0050C0F0` (flags `8`). Returns 1 to rejoin
/// at `0050CAAB` after the CPU store at `0050CC26`.
///
/// # Safety
/// Byte-checked thunk; the caller's return address is `00514E8F`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_ui_temp_begin(
    image: *const u8,
    renderer: *const u8,
    surface: *const u8,
    flags: u32,
    rect: *const f32,
) -> u32 {
    effect_bridge_result("begin temporary UI target", || {
        ensure!(
            !renderer.is_null() && !rect.is_null() && flags == 8,
            "temporary begin flags {flags:#x}"
        );
        ensure!(
            unsafe { word::<usize>(renderer, 0x9ba0) } == 0,
            "begin with a legacy context"
        );
        let surface = NonZeroUsize::new(surface.addr()).context("null temporary surface")?;
        let r = [0, 1, 2, 3].map(|i| unsafe { rect.add(i).read_unaligned() });
        with_startup_device(|_, _, device| {
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context
                    .first_frame
                    .as_mut()
                    .context("missing ordered UI recording")?;
                let active = frame
                    .commands
                    .active()
                    .context("missing active command buffer")?;
                let ui = frame
                    .regular_ui
                    .as_mut()
                    .context("missing ordered UI state")?;
                guard_scope(&ui.ordered_content, image.addr(), renderer.addr())?;
                let target = ui.ordered_content.temps_mut().begin(surface)?;
                let e = target.image.extent;
                ensure!(
                    r == [0.0, 0.0, e.width as f32, e.height as f32],
                    "temporary target rectangle {r:?} differs from its {}x{} image",
                    e.width,
                    e.height
                );
                unsafe { record_temp_begin(device, active, target) }?;
                Ok(1)
            })
        })
    })
    .unwrap_or(2)
}

/// Gate at `0051373D` (null context): ties the engine's top entry
/// (`renderer+0x1F0`) to the native stack and arms the entry pop. Called from
/// the context gate (operation 2), which already checked the scope, the
/// generation and a null `renderer+0x258`.
pub(super) fn arm_restore(image: *const u8, renderer: *const u8) -> Result<()> {
    let surface = NonZeroUsize::new(unsafe { word::<usize>(renderer, 0x1f0) })
        .context("restore without a temporary surface")?;
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let ui = context
            .first_frame
            .as_mut()
            .and_then(|f| f.regular_ui.as_mut())
            .context("missing ordered UI state")?;
        guard_scope(&ui.ordered_content, image.addr(), renderer.addr())?;
        ui.ordered_content.temps_mut().arm(surface)
    })
}

/// `00510DE9`: ctx restore block skipped, entry pop continues stock.
///
/// # Safety
/// Byte-checked thunk with RBX the renderer, `[RBX+0x258] == 0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_ui_restore_pop(
    image: *const u8,
    renderer: *const u8,
    rbp: usize,
) -> u32 {
    effect_bridge_result("pop temporary UI target", || {
        // r83: EndDisplay's pop of the BeginDisplay default target (no temporary
        // restore is armed for it). Only the null-context skip is native.
        if unsafe { super::sf_default_target::pop_is_default(image.addr(), renderer.addr(), rbp)? } {
            let armed = WORKER_CONTEXT.with_borrow(|context| {
                context.first_frame.as_ref().and_then(|f| f.regular_ui.as_ref()).is_some_and(|ui| ui.ordered_content.temps.is_armed())
            });
            ensure!(!armed, "EndDisplay pop while a temporary restore is armed");
            return Ok(1);
        }
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let ui = context
                .first_frame
                .as_mut()
                .and_then(|f| f.regular_ui.as_mut())
                .context("missing ordered UI state")?;
            guard_scope(&ui.ordered_content, image.addr(), renderer.addr())?;
            ui.ordered_content.temps_mut().consume_arm_for_pop()?;
            Ok(1)
        })
    })
    .unwrap_or(2)
}

/// `00513778`: the legacy `+0x2A0` read. Writes block A to `dst` (8 floats).
///
/// # Safety
/// Byte-checked thunk; `dst` is the stack copy at `rsp+0xC0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_ui_restore_position(
    image: *const u8,
    renderer: *const u8,
    dst: *mut [f32; 8],
) -> u32 {
    IMAGE.store(image.addr(), std::sync::atomic::Ordering::Relaxed);
    effect_bridge_result("restore position rows", || {
        let provider = provider().context("no native owner of the legacy ctx +0x2A0 rows")?;
        WORKER_CONTEXT.with_borrow(|context| {
            let ui = context
                .first_frame
                .as_ref()
                .and_then(|f| f.regular_ui.as_ref())
                .context("missing ordered UI state")?;
            guard_scope(&ui.ordered_content, image.addr(), renderer.addr())?;
            ensure!(
                ui.ordered_content.temps.pending_restore().is_some(),
                "position rows requested outside a restore"
            );
            Ok(())
        })?;
        let rows =
            (provider.position_rows)(renderer.addr()).context("position rows are not native")?;
        let rows = LegacyCtxBlockA::new(rows)?.0;
        unsafe { dst.write_unaligned([rows[0], rows[1]].concat().try_into().unwrap()) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// `005137F7`: the typed draw. Returns 1 to skip the call and continue at
/// `005137FE`.
///
/// # Safety
/// Byte-checked thunk: RDI renderer, RSI source texture object, RDX block A
/// copy, RCX block B copy (8 floats each).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_ui_restore_draw(
    image: *const u8,
    renderer: *const u8,
    texture: *const u8,
    a: *const [f32; 8],
    b: *const [f32; 8],
) -> u32 {
    IMAGE.store(image.addr(), std::sync::atomic::Ordering::Relaxed);
    effect_bridge_result("restore temporary UI target", || {
        ensure!(
            unsafe { word::<usize>(renderer, 0x9ba0) } == 0,
            "typed restore with a legacy context"
        );
        let provider = provider().context("restore draw state has no native owner")?;
        let selector = unsafe { restore_selector(renderer) }?;
        let a = unsafe { a.read_unaligned() };
        let b = unsafe { b.read_unaligned() };
        let rows =
            |v: [f32; 8]| UiTransformRows([[v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]]]);
        // Engine fields: surface rect (+0x28..+0x34 of the holder) and texture
        // size (+0x38/+0x3C, u64 each) must reproduce block B.
        let surface = unsafe { word::<usize>(renderer, 0x1f0) } as *const u8;
        let rect = [0x28, 0x2c, 0x30, 0x34].map(|o| unsafe { word::<i32>(surface, o) });
        let tex = [0x38, 0x3c].map(|o| unsafe { word::<u64>(texture, o) });
        let expected = expected_uv_rows(rect, tex).context("restore texture has no size")?;
        ensure!(
            expected
                .0
                .iter()
                .flatten()
                .zip(b.iter())
                .all(|(x, y)| x.to_bits() == y.to_bits()),
            "block B {b:?} is not the rect/size rows {:?}",
            expected.0
        );
        let state =
            (provider.pass_state)(renderer.addr()).context("restore pass state is not native")?;
        let viewport_origin = [unsafe { word::<f32>(renderer, 0x1190) }, unsafe {
            word::<f32>(renderer, 0x1194)
        }];
        let viewport_end = [unsafe { word::<f32>(renderer, 0x1198) }, unsafe {
            word::<f32>(renderer, 0x119c)
        }];
        let size = [
            viewport_end[0] - viewport_origin[0],
            viewport_end[1] - viewport_origin[1],
        ];
        ensure!(size[0] > 0.0 && size[1] > 0.0, "restored viewport is empty");
        let draw = RestoreDraw {
            selector,
            position: rows(a),
            uv: rows(b),
            state,
            viewport: [
                viewport_origin[0],
                viewport_origin[1],
                size[0],
                size[1],
                0.0,
                1.0,
            ],
            scissor: [
                viewport_origin[0] as i32,
                viewport_origin[1] as i32,
                size[0] as i32,
                size[1] as i32,
            ],
            readiness: &provider.readiness,
        };
        with_startup_device(|instance, physical, device| {
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context
                    .first_frame
                    .as_mut()
                    .context("missing ordered UI recording")?;
                let active = frame
                    .commands
                    .active()
                    .context("missing active command buffer")?;
                let ui = frame
                    .regular_ui
                    .as_mut()
                    .context("missing ordered UI state")?;
                guard_scope(&ui.ordered_content, image.addr(), renderer.addr())?;
                let content = &mut ui.ordered_content;
                content.failed = true;
                let mut source = content.temps_mut().take_pending()?;
                ensure!(
                    u64::from(source.image.extent.width) == tex[0]
                        && u64::from(source.image.extent.height) == tex[1],
                    "restore texture size differs from its native image"
                );
                if content.restore_gpu.is_none() {
                    content.restore_gpu =
                        Some(unsafe { RestoreGpu::new(device, instance, physical, active) }?);
                }
                let result = (|| {
                    let mut gpu = content.restore_gpu.take().unwrap();
                    let outcome = if let Some(parent) = content.temps.top_mut() {
                        unsafe {
                            record_temp_restore(
                                device,
                                instance,
                                physical,
                                &frame.commands,
                                active,
                                &mut gpu,
                                &mut source,
                                RestoreDest::Temp(parent),
                                &draw,
                            )
                        }
                    } else {
                        let pass = frame
                            .regular_pass
                            .as_mut()
                            .context("missing selected UI pass")?;
                        let (color, _) =
                            pass.color.as_ref().context("missing selected UI colour")?;
                        let color = color.binding();
                        let token =
                            NonZeroUsize::new(color.title).unwrap();
                        let depth = pass.depth.as_ref().map(|(t, _)| {
                            NonZeroUsize::new(t.binding().title).unwrap()
                        });
                        let area = vk::Rect2D {
                            offset: vk::Offset2D::default(),
                            extent: color.extent,
                        };
                        let targets = crate::startup_ui_ingress::ordinary_targets(
                            &frame.commands,
                            pass,
                            token,
                            depth,
                            area,
                        )?;
                        unsafe {
                            record_temp_restore(
                                device,
                                instance,
                                physical,
                                &frame.commands,
                                active,
                                &mut gpu,
                                &mut source,
                                RestoreDest::Pass { pass, targets },
                                &draw,
                            )
                        }
                    };
                    content.restore_gpu = Some(gpu);
                    outcome
                })();
                content.failed = result.is_err();
                result?;
                content.temps_mut().finish_restore();
                Ok(1)
            })
        })
    })
    .unwrap_or(2)
}

impl TempState {
    fn take_pending(&mut self) -> Result<TempTarget> {
        self.popped
            .take()
            .context("restore draw without a popped temporary target")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_zero};
    use crate::startup_frame_commands::FrameCommands;
    use ash::Entry;

    fn fixture_fxdb() -> Option<std::path::PathBuf> {
        std::env::var_os("SKYLINEVICE_UI_FIXTURE_FXDB")
            .map(Into::into)
            .or_else(|| {
                let default =
                    std::path::PathBuf::from("D:/SkylineVice/target/ps5-fxdb-mounted-input.bin");
                default.exists().then_some(default)
            })
    }

    fn readiness(path: &std::path::Path, effect: &str) -> Result<EffectReadiness> {
        let bytes = std::fs::read(path)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = decode_mode_zero(
            MountedMember {
                expected_path: name,
                opened_path: name,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?;
        Ok(EffectReadiness::build_for_effect(
            Arc::new(catalog),
            false,
            effect,
        )?)
    }

    /// Development probe (ignored): which FXDB effect/pass/stages carry a technique.
    #[test]
    #[ignore]
    fn probe_dump_technique() -> Result<()> {
        let Some(path) = fixture_fxdb() else {
            return Ok(());
        };
        let want = std::env::var("PROBE_TECHNIQUE").unwrap_or("SF_BatchTexTG".into());
        let out = std::env::var("PROBE_OUT").unwrap_or("D:/SkylineVice/target/wk-ui-restore3".into());
        let bytes = std::fs::read(&path)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = decode_mode_zero(
            MountedMember {
                expected_path: name,
                opened_path: name,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?;
        let readiness = EffectReadiness::build(Arc::new(catalog), false)?;
        let all = readiness.catalog().bytes();
        for effect in readiness.effects() {
            let ename = String::from_utf8_lossy(&all[effect.name.clone()]).to_string();
            if !ename.starts_with("scaleform") {
                continue;
            }
            for t in &effect.techniques {
                let tname = String::from_utf8_lossy(&all[t.name.clone()]).to_string();
                if tname == want {
                    let pass = effect.pass(t.ordinal, 0).context("pass")?;
                    eprintln!(
                        "PROBE effect#{} {ename} technique#{} {tname} word={:#x} passes={:?} pass#{} record={:?}",
                        effect.ordinal, t.ordinal, t.word, t.passes, pass.ordinal, pass.record
                    );
                    if let crate::startup_effect_readiness::PassStages::Graphics {
                        vertex,
                        fragment,
                        interpolants,
                    } = &pass.stages
                    {
                        eprintln!("PROBE vertex {vertex:?} fragment {fragment:?} interp {interpolants:?} side {:?}", pass.side_indices);
                        for (label, id) in [("vs", Some(*vertex)), ("ps", *fragment)] {
                            let Some(id) = id else { continue };
                            let s = readiness.stage(id).context("stage")?;
                            let p = s.program.as_ref().context("program")?;
                            eprintln!(
                                "PROBE {label} {id:?} header={:?} code={:?}",
                                p.header, p.code
                            );
                            std::fs::write(format!("{out}/{want}_{label}_code.bin"), &all[p.code.clone()])?;
                            std::fs::write(format!("{out}/{want}_{label}_header.bin"), &all[p.header.clone()])?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn uv_rows_are_rect_over_texture_size_on_identity_rows() {
        // 005137AD..F2: (r-l)/texW and (b-t)/texH times the identity rows 0E7C1A30.
        let rows = expected_uv_rows([2, 4, 14, 10], [16, 8]).unwrap();
        assert_eq!(rows.0, [[12.0 / 16.0, 0., 0., 0.], [0., 6.0 / 8.0, 0., 0.]]);
        assert!(expected_uv_rows([0, 0, 1, 1], [0, 8]).is_none());
        assert_eq!(restore_selector_default(), DEFAULT_SELECTOR);
        assert_ne!(DEFAULT_SELECTOR, LOWERED_SELECTOR);
    }

    fn restore_selector_default() -> u32 {
        // No override object (index < 0): the engine selects 9 (08D091C0).
        let mut renderer = vec![0u8; 0x1300];
        renderer[0x1220..0x1224].copy_from_slice(&(-1i32).to_le_bytes());
        unsafe { restore_selector(renderer.as_ptr()) }.unwrap()
    }

    struct Gpu {
        instance: Instance,
        device: Option<Device>,
        buffer: vk::Buffer,
        memory: vk::DeviceMemory,
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    device.destroy_buffer(self.buffer, None);
                    device.free_memory(self.memory, None);
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    const BLEND_OFF: UiRetailBlend = UiRetailBlend {
        slot: [0, 0, 0, 0, 0, 0, 0, 15],
        context_mask: 15,
    };
    const STATE_OFF: RestoreState = RestoreState {
        blend: BLEND_OFF,
        depth_stencil: [0; 24],
        raster: [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0],
        stencil_reference: 0,
    };

    /// Temp render (two SF_Solid draws into a temporary target), then the
    /// typed restore into a second target holding other pixels, with readback.
    #[test]
    fn temp_target_render_then_typed_restore_preserves_untouched_pixels() -> Result<()> {
        restore_fixture(LOWERED_SELECTOR)
    }

    /// The default selector (9, SF_BatchTexTG) through the strict vertex
    /// verification: identical pixels to the SF_TexTG restore.
    #[test]
    fn selector_nine_batch_textg_restore_reads_back_the_same_pixels() -> Result<()> {
        restore_fixture(DEFAULT_SELECTOR)
    }

    fn full_readiness(path: &std::path::Path) -> Result<EffectReadiness> {
        let bytes = std::fs::read(path)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = decode_mode_zero(
            MountedMember {
                expected_path: name,
                opened_path: name,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?;
        Ok(EffectReadiness::build(Arc::new(catalog), false)?)
    }

    fn restore_fixture(selector: u32) -> Result<()> {
        let Some(fxdb) = fixture_fxdb() else {
            eprintln!("SKIPPED: set SKYLINEVICE_UI_FIXTURE_FXDB");
            return Ok(());
        };
        let solid = readiness(&fxdb, "scaleform_shaders_base_text")?;
        let textured = if selector == DEFAULT_SELECTOR {
            full_readiness(&fxdb)?
        } else {
            readiness(&fxdb, "scaleform_shaders_base")?
        };
        let textured_only = readiness(&fxdb, "scaleform_shaders_base")?;
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let mut gpu = Gpu {
                instance: entry.create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )?,
                device: None,
                buffer: vk::Buffer::null(),
                memory: vk::DeviceMemory::null(),
            };
            let instance = &gpu.instance;
            let (physical, family) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|p| {
                    instance
                        .get_physical_device_queue_family_properties(p)
                        .iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                        .map(|family| (p, family as u32))
                })
                .context("no Vulkan graphics device")?;
            eprintln!(
                "ordered UI restore fixture: {}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()?
                    .to_string_lossy()
            );
            let mem = instance.get_physical_device_memory_properties(physical);
            let mut features = vk::PhysicalDeviceVulkan13Features::default()
                .dynamic_rendering(true)
                .synchronization2(true);
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            gpu.device = Some(
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut features),
                    None,
                )?,
            );
            let device = gpu.device.as_ref().unwrap();
            gpu.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(36)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            let req = device.get_buffer_memory_requirements(gpu.buffer);
            let host =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let index = (0..mem.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && mem.memory_types[i as usize].property_flags.contains(host)
                })
                .context("no host memory")?;
            gpu.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )?;
            device.bind_buffer_memory(gpu.buffer, gpu.memory, 0)?;

            let mut commands =
                FrameCommands::new(device, device.get_device_queue(family, 0), family)?;
            let active = commands.begin(8)?.context("fixture recording busy")?;
            let extent = vk::Extent2D {
                width: 3,
                height: 1,
            };
            let format = vk::Format::R8G8B8A8_UNORM;
            let make = |surface: usize| -> Result<TempTarget> {
                Ok(TempTarget::new(
                    NonZeroUsize::new(surface).unwrap(),
                    Arc::new(TempImage::create(
                        instance,
                        physical,
                        device,
                        extent,
                        format,
                        Some(vk::Format::D32_SFLOAT),
                    )?),
                ))
            };

            // TempState: registration, begin, arm, pop and refusal of misordered steps.
            let mut state = TempState::default();
            assert!(state.begin(NonZeroUsize::new(0x100).unwrap()).is_err());
            state.register(make(0x100)?);
            state.register(make(0x200)?);
            state.register(make(0x200)?); // a newer producer result supersedes the unused one
            assert!(state.arm(NonZeroUsize::new(0x100).unwrap()).is_err());
            assert!(state.consume_arm_for_pop().is_err());
            let mut source = {
                state.begin(NonZeroUsize::new(0x100).unwrap())?;
                assert!(state.arm(NonZeroUsize::new(0x200).unwrap()).is_err());
                state.arm(NonZeroUsize::new(0x100).unwrap())?;
                assert!(state.begin(NonZeroUsize::new(0x200).unwrap()).is_err());
                state.consume_arm_for_pop()?;
                assert!(state.consume_arm_for_pop().is_err());
                assert!(!state.is_active());
                state.take_pending()?
            };
            state.finish_restore();
            state.begin(NonZeroUsize::new(0x200).unwrap())?;
            let mut dest = state.stack.pop().context("missing parent")?;
            assert!(state.acquired.is_empty());

            // Temporary target: cleared transparent, then red x2, green x1 (SF_Solid).
            let tex_extent = extent;
            record_temp_begin(device, active, &mut source)?;
            record_temp_begin(device, active, &mut dest)?;
            let verts = [-1.0f32, -1.0, 3.0, -1.0, -1.0, 3.0]
                .map(f32::to_le_bytes)
                .concat();
            let tri = UiMeshCacheEntry::prepare(
                device,
                &mem,
                UiMeshCounts {
                    vertex_stride: NonZeroU32::new(8).unwrap(),
                    vertex_count: 3,
                    index_count: 3,
                },
                &[UiConvertedSpan {
                    vertices: &verts,
                    indices: &[0, 1, 2],
                }],
            )?;
            let mut pipelines = UiDrawPipelines::new(device);
            let mut draw_frame = UiDrawFrame::new(active);
            let rows: [[u32; 2]; 2] = [[0, 0x162], [0, 0]];
            let mut solid_draw = |target: &mut TempTarget,
                                  width: u32,
                                  bgra: [u8; 4]|
             -> Result<()> {
                record_temp_scope(device, active, target, |targets| {
                    let state = UiDrawState {
                        vertex: UiRetailVertex {
                            stride: 8,
                            rows: &rows,
                            fetch_format: vk::Format::R32G32_SFLOAT,
                        },
                        blend: BLEND_OFF,
                        blend_constants: [0.; 4],
                        depth_stencil: UiRetailDepthStencil([0; 24]),
                        stencil_reference: 0,
                        raster: UiRetailRaster([3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
                        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                        primitive_restart: false,
                        sample_mask: 1,
                        alpha_to_coverage: false,
                        alpha_to_one: false,
                        sample_shading: false,
                        viewport: [0., 0., 3., 1., 0., 1.],
                        scissor: [0, 0, width as i32, 1],
                        title_color: targets.title_color,
                        title_depth_stencil: targets.title_depth_stencil,
                        title_texture: None,
                    };
                    draw_frame.record(
                        &commands,
                        &mut pipelines,
                        instance,
                        physical,
                        &solid,
                        &tri,
                        targets,
                        &state,
                        UiMaterialInput {
                            branch: UiMaterialBranch::Ordinary,
                            fill_kind: 2,
                            selector: 0x800000,
                            position: UiTransformRows([[1., 0., 0., 0.], [0., 1., 0., 0.]]),
                            fill: UiFill::Solid { bgra },
                        },
                        UiIndexedDraw {
                            first_index_in_storage: 0,
                            cache_index_byte_offset: 0,
                            index_count: 3,
                            instances: UiDrawInstances::Single,
                        },
                    )
                })
            };
            solid_draw(&mut source, 2, [0, 0, 255, 255])?; // red: pixels 0,1
            solid_draw(&mut source, 1, [0, 255, 0, 255])?; // green: pixel 0
            solid_draw(&mut dest, 3, [255, 0, 0, 255])?; // blue: all of the parent

            let copy = AttachmentAccess {
                layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                stage: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_READ,
            };
            let layers = vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1);
            let snapshot = |target: &mut TempTarget, offset: u64| {
                let barrier = transition(target.image.image, &mut target.access, copy);
                device.cmd_pipeline_barrier2(
                    active.command_buffer(),
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
                device.cmd_copy_image_to_buffer(
                    active.command_buffer(),
                    target.image.image,
                    copy.layout,
                    gpu.buffer,
                    &[vk::BufferImageCopy::default()
                        .buffer_offset(offset)
                        .image_subresource(layers)
                        .image_extent(vk::Extent3D {
                            width: 3,
                            height: 1,
                            depth: 1,
                        })],
                );
            };
            snapshot(&mut dest, 0); // parent before the restore
            let _ = tex_extent;

            // Typed restore: dest pixels 1..2 <- source texels 0..1 (rect 2 wide of a 3 wide texture).
            let mut restore_gpu = RestoreGpu::new(device, instance, physical, active)?;
            let draw = RestoreDraw {
                selector,
                position: UiTransformRows([[4. / 3., 0., 0., -1. / 3.], [0., 2., 0., -1.]]),
                uv: expected_uv_rows([0, 0, 2, 1], [3, 1]).unwrap(),
                state: STATE_OFF,
                viewport: [0., 0., 3., 1., 0., 1.],
                scissor: [0, 0, 3, 1],
                readiness: &textured,
            };
            // An unlowered selector is refused before any GPU work; selector 9 is also
            // refused when its effect (scaleform_shaders_base1) is not in the readiness.
            let bad = RestoreDraw {
                selector: 0x40,
                ..draw_clone(&draw)
            };
            let missing_base1 = RestoreDraw {
                selector: DEFAULT_SELECTOR,
                readiness: &textured_only,
                ..draw_clone(&draw)
            };
            assert!(
                record_temp_restore(
                    device,
                    instance,
                    physical,
                    &commands,
                    active,
                    &mut restore_gpu,
                    &mut source,
                    RestoreDest::Temp(&mut dest),
                    &missing_base1
                )
                .is_err(),
                "selector 9 without its FXDB effect must be refused"
            );
            assert!(
                record_temp_restore(
                    device,
                    instance,
                    physical,
                    &commands,
                    active,
                    &mut restore_gpu,
                    &mut source,
                    RestoreDest::Temp(&mut dest),
                    &bad
                )
                .is_err(),
                "an unlowered selector must be refused before any GPU work"
            );
            let nan = RestoreDraw {
                position: UiTransformRows([[f32::NAN; 4]; 2]),
                ..draw_clone(&draw)
            };
            assert!(
                record_temp_restore(
                    device,
                    instance,
                    physical,
                    &commands,
                    active,
                    &mut restore_gpu,
                    &mut source,
                    RestoreDest::Temp(&mut dest),
                    &nan
                )
                .is_err()
            );
            record_temp_restore(
                device,
                instance,
                physical,
                &commands,
                active,
                &mut restore_gpu,
                &mut source,
                RestoreDest::Temp(&mut dest),
                &draw,
            )?;
            snapshot(&mut source, 12);
            snapshot(&mut dest, 24);
            let barrier = vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ);
            device.cmd_pipeline_barrier2(
                active.command_buffer(),
                &vk::DependencyInfo::default().memory_barriers(&[barrier]),
            );
            let submitted = commands.submit(active.key(), vk::SubmitInfo::default())?;
            ensure!(
                commands.wait_complete(submitted, u64::MAX)?,
                "fixture GPU did not complete"
            );
            let mapped = device.map_memory(gpu.memory, 0, 36, vk::MemoryMapFlags::empty())?;
            let pixels = mapped.cast::<[[u8; 12]; 3]>().read();
            device.unmap_memory(gpu.memory);
            let [before, temp, after] = pixels;
            let (green, red, clear, blue) = (
                [0, 255, 0, 255],
                [255, 0, 0, 255],
                [0, 0, 0, 0],
                [0, 0, 255, 255],
            );
            let px = |a: [u8; 4], b: [u8; 4], c: [u8; 4]| [a, b, c].concat();
            eprintln!(
                "ordered UI restore readback: parent before {before:?}; temporary {temp:?}; parent after {after:?}"
            );
            assert_eq!(before.to_vec(), px(blue, blue, blue));
            assert_eq!(
                temp.to_vec(),
                px(green, red, clear),
                "temporary target content"
            );
            assert_eq!(
                after.to_vec(),
                px(blue, green, red),
                "pixel 0 is outside the quad and must keep its value"
            );
            draw_frame.retire(&mut commands, submitted).ok();
            restore_gpu.frame.retire(&mut commands, submitted).ok();
        }
        Ok(())
    }

    // ------------------------------------------------ SF_BatchTexTG / state / block A

    fn batch_vertex_code(readiness: &EffectReadiness) -> Result<Vec<u8>> {
        let bytes = readiness.catalog().bytes();
        let effect = readiness
            .effect(batch_textg::EFFECT)
            .context("missing scaleform_shaders_base1")?;
        let pass = readiness
            .technique(effect, batch_textg::TECHNIQUE)
            .and_then(|t| effect.pass(t.ordinal, 0))
            .context("missing SF_BatchTexTG")?;
        let crate::startup_effect_readiness::PassStages::Graphics { vertex, .. } = &pass.stages
        else {
            anyhow::bail!("not graphics");
        };
        let program = readiness
            .stage(*vertex)
            .and_then(|s| s.program.as_ref())
            .context("vertex program")?;
        Ok(bytes[program.code.clone()].to_vec())
    }

    #[test]
    fn batch_textg_vertex_is_strictly_decoded_and_equals_the_textg_rows() -> Result<()> {
        let Some(fxdb) = fixture_fxdb() else {
            eprintln!("SKIPPED: set SKYLINEVICE_UI_FIXTURE_FXDB");
            return Ok(());
        };
        let readiness = full_readiness(&fxdb)?;
        batch_textg::admit(&readiness)?;
        let code = batch_vertex_code(&readiness)?;
        let window = batch_textg::decode_window(&code)?;
        eprintln!("SF_BatchTexTG window: {} instructions", window.len());
        // Hand-computed vertex: x=4, y=8, batch 0 rows A0, A1, B0, B1.
        let rows = [
            [2., 0., 0., 1.],
            [0., 3., 0., 2.],
            [0.5, 0., 0., 0.],
            [0., 0.25, 0., 0.],
        ];
        let table = |row: u32| rows[row as usize];
        let out = batch_textg::evaluate(&window, 0, [4., 8.], &table)?;
        assert_eq!(out.position, [9., 26., 0., 1.]);
        assert_eq!(out.uv, [2., 2.]);
        assert_eq!(out.rows, [1, 0, 3, 2]);
        // Batch 5 reads rows 20..23 (offsets 16 * (4i + k)).
        let table5 = |row: u32| rows[(row - 20) as usize];
        let out = batch_textg::evaluate(&window, 5, [4., 8.], &table5)?;
        assert_eq!(out.rows, [21, 20, 23, 22]);
        assert_eq!(out.position, [9., 26., 0., 1.]);
        // Mutations of the verified code refuse.
        for (pc, mutate) in [
            (0x16c_usize, 0x0000_0001_u32), // shift becomes a different op
            (0x1e4, 0x0000_0001),           // mad opcode
            (0x1f0, 0x0100_0000),           // mac -> other VOP2
            (0x214, 0x0000_0010),           // export target
            (0x1c0, 0x0004_0000),           // FLAT form
            (0x20, 0x0000_0001),            // prelude
        ] {
            let mut bad = code.clone();
            let word = u32::from_le_bytes(bad[pc..pc + 4].try_into().unwrap()) ^ mutate;
            bad[pc..pc + 4].copy_from_slice(&word.to_le_bytes());
            assert!(
                batch_textg::verify_vertex(&bad).is_err(),
                "mutation at {pc:#x} must refuse"
            );
        }
        assert!(batch_textg::verify_vertex(&code[..0x200]).is_err());
        batch_textg::verify_vertex(&code)?;
        Ok(())
    }

    #[test]
    fn block_a_is_finite_and_non_singular() {
        let ok = LegacyCtxBlockA::new([[4. / 3., 0., 0., -1. / 3.], [0., 2., 0., -1.]]).unwrap();
        assert_eq!(ok.rows().0[1][1], 2.0);
        assert!(LegacyCtxBlockA::new(LegacyCtxBlockA::STOCK_ZERO.0).is_err());
        assert!(LegacyCtxBlockA::new([[f32::NAN, 0., 0., 0.], [0., 1., 0., 0.]]).is_err());
        assert!(LegacyCtxBlockA::new([[1., 2., 0., 0.], [2., 4., 0., 0.]]).is_err());
    }

    #[derive(Default)]
    struct Sparse(std::collections::HashMap<usize, u8>);

    impl Sparse {
        fn put(&mut self, address: usize, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.0.insert(address + i, *b);
            }
        }
    }

    impl GuestMemory for Sparse {
        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            for (i, slot) in out.iter_mut().enumerate() {
                *slot = *self
                    .0
                    .get(&(address + i))
                    .with_context(|| format!("unmapped guest byte {:#x}", address + i))?;
            }
            Ok(())
        }
    }

    /// A synthetic HAL/effect/pass/interner image with the documented layout.
    fn state_image(mode: u32, record_colour: u16) -> (Sparse, usize, usize) {
        let (image, hal, effects, effect, objects, record) = (
            0x10_0000usize,
            0x4000_0000usize,
            0x4100_0000usize,
            0x4200_0000usize,
            0x4300_0000usize,
            0x4400_0000usize,
        );
        let mut m = Sparse::default();
        m.put(hal + 0x1f8, &mode.to_le_bytes());
        // Blend-mode ids: index 21 -> 7, index 40 -> 9.
        m.put(hal + 0x9f02 + 2 * 21, &7u16.to_le_bytes());
        m.put(hal + 0x9f02 + 2 * 40, &9u16.to_le_bytes());
        m.put(hal + 0x1230, &(effects as u64).to_le_bytes());
        m.put(effects + 8, &(effect as u64).to_le_bytes());
        m.put(effect + 0xc68 + 4 * 96, &((96u32 << 15) | 0xdf1).to_le_bytes());
        m.put(effect + 0xc78, &(objects as u64).to_le_bytes());
        m.put(objects + 8 * 96, &(record as u64).to_le_bytes());
        m.put(record + 0x18, &record_colour.to_le_bytes());
        m.put(record + 0x1a, &5u16.to_le_bytes());
        m.put(record + 0x1c, &[2u8]);
        let at = |table: usize, id: usize, size: usize| image + 0x10000 + table + id * size;
        for id in [7usize, 9] {
            let mut key = [0u8; 0x44];
            // Slot 0 (bytes 4..12): blend on, src alpha / inv src alpha, add; mask f.
            key[4..12].copy_from_slice(&[1, 5, 6, 1, 2, 6, 1, 15]);
            key[0] = id as u8;
            m.put(at(engine_state::COLOR_TABLE, id, 0x44), &key);
        }
        m.put(at(engine_state::DEPTH_TABLE, 5, 0x18), &[1u8; 24]);
        m.put(
            at(engine_state::RASTER_TABLE, 2, 0x10),
            &[3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0],
        );
        (m, image, hal)
    }

    #[test]
    fn engine_state_derives_blend_depth_and_raster_from_the_bound_pass() {
        let (m, image, hal) = state_image(0, 7);
        let state = engine_state::derive(&m, image, hal).unwrap();
        assert_eq!(state.blend.slot, [1, 5, 6, 1, 2, 6, 1, 15]);
        assert_eq!(state.blend.context_mask, 15);
        assert_eq!(state.depth_stencil, [1u8; 24]);
        assert_eq!(state.raster, [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]);
        assert_eq!(state.stencil_reference, 0);
        assert!(state.blend.attachment().is_ok());
        // Modes 2, 3, 4 and 7 select blend-mode index 40 (id 9): agrees with record id 9 only.
        for mode in [2u32, 3, 4, 7] {
            assert!(engine_state::derive(&state_image(mode, 7).0, image, hal).is_err());
            assert!(engine_state::derive(&state_image(mode, 9).0, image, hal).is_ok());
        }
        for mode in [0u32, 1, 5, 6, 8, 100] {
            assert_eq!(
                engine_state::blend_mode_colour_id(&state_image(mode, 7).0, hal).unwrap(),
                7
            );
        }
    }

    #[test]
    fn engine_state_refuses_inconsistent_or_unpublished_fields() {
        let (_, image, hal) = state_image(0, 7);
        // Colour ids disagree.
        let (m, _, _) = state_image(0, 9);
        let error = engine_state::derive(&m, image, hal).err().unwrap().to_string();
        assert!(error.contains("ambiguous"), "{error}");
        // Id outside the interner pools.
        let (m, _, _) = state_image(0, 0x400);
        assert!(engine_state::derive(&m, image, hal).is_err());
        // The technique word selects another pass.
        let (mut m, _, _) = state_image(0, 7);
        m.put(0x4200_0000 + 0xc68 + 4 * 96, &(95u32 << 15).to_le_bytes());
        assert!(engine_state::derive(&m, image, hal).is_err());
        // Unpublished pass object.
        let (mut m, _, _) = state_image(0, 7);
        m.put(0x4300_0000 + 8 * 96, &0u64.to_le_bytes());
        assert!(engine_state::derive(&m, image, hal).is_err());
        // Unmapped interner key.
        let (mut m, _, _) = state_image(0, 7);
        m.0.retain(|a, _| *a < 0x10_0000);
        assert!(engine_state::derive(&m, image, hal).is_err());
    }

    fn draw_clone<'a>(d: &RestoreDraw<'a>) -> RestoreDraw<'a> {
        RestoreDraw {
            selector: d.selector,
            position: d.position,
            uv: d.uv,
            state: d.state,
            viewport: d.viewport,
            scissor: d.scissor,
            readiness: d.readiness,
        }
    }
}
