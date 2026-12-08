//! Bounded guest handoff for the first ordinary movie mesh. The stock movie
//! owner still chooses and retains the capture. Use the prepare adapter only
//! at the stock cache miss, and dispatch its result at the matching ordered
//! draw. Unsupported inputs return to the hook's original failure or guard.

use std::{
    num::{NonZeroU32, NonZeroUsize},
    ops::Range,
    sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use crate::startup_regular_pass::RecordedRegularPass;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame, SubmittedFrame};
use crate::startup_ui_draw::{
    UiDrawFrame, UiDrawPipelines, UiDrawState, UiPassTargets, UiSampledView,
};
use crate::startup_ui_material::{UiFill, UiMaterialBranch, UiMaterialInput, UiTransformRows};
use crate::startup_ui_mesh::{
    UiConvertedSpan, UiDrawInstances, UiIndexedDraw, UiMeshCacheEntry, UiMeshCounts,
};

/// Implement with the hook's mapped and retained guest spans. Each read must
/// prove the complete range is backed by the current producer's lease and
/// reject stale or unrelated storage. No guest pointers become host references.
pub(crate) trait UiGuestRead {
    fn copy(&self, address: usize, target: &mut [u8]) -> Result<()>;
}

pub(crate) struct UiGuestSpan<'a> {
    pub address: usize,
    pub bytes: &'a [u8],
}

/// A hook can borrow the live owner ranges or detach copies with their same
/// addresses. Disjoint ranges never get combined to justify a pointer read.
pub(crate) struct UiGuestSpans<'a>(pub &'a [UiGuestSpan<'a>]);

impl UiGuestRead for UiGuestSpans<'_> {
    fn copy(&self, address: usize, target: &mut [u8]) -> Result<()> {
        let bytes = self
            .0
            .iter()
            .find_map(|span| {
                let start = address.checked_sub(span.address)?;
                span.bytes.get(start..start.checked_add(target.len())?)
            })
            .with_context(|| {
                format!(
                    "UI guest range {address:#x}+{:#x} is not retained",
                    target.len()
                )
            })?;
        target.copy_from_slice(bytes);
        Ok(())
    }
}

fn at(base: usize, offset: usize) -> Result<usize> {
    base.checked_add(offset)
        .context("UI guest address overflow")
}

fn read<const N: usize>(guest: &impl UiGuestRead, base: usize, offset: usize) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    guest.copy(at(base, offset)?, &mut bytes)?;
    Ok(bytes)
}

fn ptr(guest: &impl UiGuestRead, base: usize, offset: usize) -> Result<NonZeroUsize> {
    NonZeroUsize::new(usize::from_le_bytes(read(guest, base, offset)?))
        .context("missing UI guest object")
}

fn u32_at(guest: &impl UiGuestRead, base: usize, offset: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(read(guest, base, offset)?))
}

/// The hook supplies these from the admitted stock movie/capture and cache
/// owner. A new cache allocation or reused address needs a fresh generation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct UiBatchKey {
    pub renderer: NonZeroUsize,
    pub capture: NonZeroUsize,
    pub batch: NonZeroUsize,
    pub cache_generation: NonZeroUsize,
}

pub(crate) struct UiIngressLimits {
    pub mesh_count: usize,
    pub recipe_rows: usize,
    pub geometry_bytes: usize,
}

pub(crate) struct UiVertexConversion {
    pub mesh: NonZeroUsize,
    pub ordinal: usize,
    pub source_recipe: NonZeroUsize,
    pub destination_recipe: NonZeroUsize,
    pub vertex_count: u32,
    pub source: Range<usize>,
    pub destination_bytes: usize,
}

pub(crate) type StockUiCpuConverter = unsafe extern "sysv64-unwind" fn(
    source_recipe: *const u8,
    source: *const u8,
    destination_recipe: *const u8,
    destination: *mut u8,
    vertex_count: u32,
    context: *const *const usize,
) -> usize;

impl UiVertexConversion {
    /// Call the original CPU-only converter with the stock two-level mesh
    /// ordinal context from 0x02fe28cf/0x02fe28dd and native scratch spans.
    ///
    /// # Safety
    /// `converter` must be the verified live ELF 0x0222a6f0. Retain both
    /// original recipe objects and conversion dispatch tables. Prove the
    /// selected conversions only read and write these spans and use the
    /// supplied ordinal context. Skip every unresolved converter variant.
    pub(crate) unsafe fn convert_stock(
        &self,
        converter: StockUiCpuConverter,
        source: &[u8],
        destination: &mut [u8],
    ) -> Result<()> {
        ensure!(
            source.len() == self.source.len() && destination.len() == self.destination_bytes,
            "UI CPU conversion spans changed"
        );
        let ordinal = std::ptr::from_ref(&self.ordinal);
        unsafe {
            converter(
                self.source_recipe.get() as *const u8,
                source.as_ptr(),
                self.destination_recipe.get() as *const u8,
                destination.as_mut_ptr(),
                self.vertex_count,
                &ordinal,
            )
        };
        Ok(())
    }
}

/// Detached inputs from the stock call at ELF 0x0051563f. The original source
/// owner and its recipe objects must still be retained when `prepare` runs.
pub(crate) struct UiPrepareBatch {
    key: UiBatchKey,
    fill: NonZeroUsize,
    fill_kind: u32,
    kind: u32,
    mesh_count: u32,
    recipe: Vec<[u32; 2]>,
    counts: UiMeshCounts,
    meshes: Vec<(UiVertexConversion, Range<usize>)>,
}

impl UiPrepareBatch {
    /// `source_backing` is supplied by the actual owner of [cache +0x68].
    /// Its lengths are never inferred from neighboring guest mappings.
    pub(crate) fn inspect(
        guest: &impl UiGuestRead,
        key: UiBatchKey,
        cache: NonZeroUsize,
        cache_key: NonZeroUsize,
        source_backing: Range<usize>,
        limits: &UiIngressLimits,
    ) -> Result<Option<Self>> {
        let batch = key.batch.get();
        let primitive = ptr(guest, batch, 0x40)?.get();
        let fill = ptr(guest, primitive, 0x18)?;
        let fill_kind = u32_at(guest, fill.get(), 0x10)?;
        let mesh_count = u32_at(guest, batch, 0x48)?;
        if !matches!(fill_kind, 2 | 5) || mesh_count == 0 {
            return Ok(None);
        }
        ensure!(
            ptr(guest, cache.get(), 0x68)?.get() == source_backing.start,
            "UI cache source backing identity changed"
        );
        let kind = u32_at(guest, batch, 0x28)?;
        let span_count = if kind == 2 { 1 } else { mesh_count as usize };
        ensure!(
            span_count <= limits.mesh_count,
            "UI mesh count exceeds capture bound"
        );
        // RCX at 0x0051563f points at the stock key view built by 0x005153a0.
        // Compare its exact producer order with the primitive's draw records.
        let key_base = cache_key.get();
        let key_records = ptr(guest, key_base, 0)?.get();
        ensure!(
            u32_at(guest, key_base, 8)? as usize == span_count
                && usize::from_le_bytes(read(guest, key_base, 0x10)?) == 16,
            "UI stock cache key does not cover the expected batch"
        );
        let ordinal = u32_at(guest, batch, 0x4c)? as usize;
        let records = ptr(guest, primitive, 0x38)?.get();
        let source_recipe = ptr(guest, fill.get(), 0x30)?;
        let destination_recipe = ptr(guest, batch, 0x30)?;
        let source_stride = NonZeroU32::new(u32_at(guest, source_recipe.get(), 0)?)
            .context("zero UI source vertex stride")?;
        let vertex_stride = NonZeroU32::new(u32_at(guest, destination_recipe.get(), 0)?)
            .context("zero UI destination vertex stride")?;
        let fields = ptr(guest, destination_recipe.get(), 8)?.get();
        let mut recipe = Vec::new();
        for field in 0..limits.recipe_rows {
            let offset = field.checked_mul(8).context("UI recipe offset overflow")?;
            let row = [
                u32_at(guest, fields, offset)?,
                u32_at(guest, fields, at(offset, 4)?)?,
            ];
            recipe.push(row);
            if row[1] == 0 {
                break;
            }
        }
        ensure!(
            recipe.last().is_some_and(|row| row[1] == 0),
            "UI recipe exceeds capture bound"
        );

        let src_range = |mesh: NonZeroUsize, field, len| -> Result<_> {
            let offset = usize::from_le_bytes(read(guest, mesh.get(), field)?);
            let start = at(source_backing.start, offset)?;
            let end = at(start, len)?;
            ensure!(
                end <= source_backing.end,
                "UI mesh source exceeds owned backing"
            );
            Ok(start..end)
        };
        let mut counts = UiMeshCounts {
            vertex_stride,
            vertex_count: 0,
            index_count: 0,
        };
        let mut total_bytes = 0usize;
        let mut meshes = Vec::new();
        meshes.try_reserve_exact(span_count)?;
        for i in 0..span_count {
            let index = at(ordinal, i)?;
            let record = index.checked_mul(16).context("UI mesh record overflow")?;
            let mesh = ptr(guest, records, at(record, 8)?)?;
            let key_offset = i.checked_mul(16).context("UI key record overflow")?;
            ensure!(
                ptr(guest, key_records, key_offset)? == mesh,
                "UI stock cache key order changed"
            );
            if i == 0 {
                ensure!(
                    read::<1>(guest, mesh.get(), 0xd0)?[0] != 1,
                    "UI cache miss selects the mesh generation callback"
                );
            }
            let vertex_count = u32_at(guest, mesh.get(), 0x44)?;
            let index_count = u32_at(guest, mesh.get(), 0x48)?;
            ensure!(
                ptr(guest, mesh.get(), 0x28).is_ok(),
                "title UI mesh omits its CPU conversion"
            );
            let size = |count: u32, stride: u32| {
                (count as usize)
                    .checked_mul(stride as usize)
                    .context("UI geometry byte count overflow")
            };
            let source_bytes = size(vertex_count, source_stride.get())?;
            let destination_bytes = size(vertex_count, vertex_stride.get())?;
            let index_bytes = size(index_count, 2)?;
            total_bytes = at(
                at(at(total_bytes, source_bytes)?, destination_bytes)?,
                index_bytes,
            )?;
            ensure!(
                total_bytes <= limits.geometry_bytes,
                "UI geometry exceeds capture byte bound"
            );
            counts.vertex_count = counts
                .vertex_count
                .checked_add(vertex_count)
                .context("UI vertex count overflow")?;
            counts.index_count = counts
                .index_count
                .checked_add(index_count)
                .context("UI index count overflow")?;
            meshes.push((
                UiVertexConversion {
                    mesh,
                    ordinal: i,
                    source_recipe,
                    destination_recipe,
                    vertex_count,
                    source: src_range(mesh, 0x30, source_bytes)?,
                    destination_bytes,
                },
                src_range(mesh, 0x38, index_bytes)?,
            ));
        }
        if counts.index_count == 0 {
            return Ok(None);
        }
        ensure!(counts.vertex_count != 0, "indexed UI batch has no vertices");
        Ok(Some(Self {
            key,
            fill,
            fill_kind,
            kind,
            mesh_count,
            recipe,
            counts,
            meshes,
        }))
    }

    /// `convert` executes the admitted stock CPU vertex conversion
    /// (0x0222a6f0) or an equivalent verified producer. Supply the original
    /// per-mesh ordinal and recipes, and write the full destination span.
    /// Publish this entry only if the stock cache owner would publish the
    /// matching allocation. Preserve the stock allocation failure path.
    ///
    /// # Safety
    /// Keep the source owners live through conversion and keep `device` live
    /// through the last cache and submitted-frame lease.
    pub(crate) unsafe fn prepare(
        self,
        guest: &impl UiGuestRead,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        mut convert: impl FnMut(&UiVertexConversion, &[u8], &mut [u8]) -> Result<()>,
    ) -> Result<UiPreparedBatch> {
        let mut spans = Vec::new();
        let mut vertex_base = 0u16;
        for (request, source_indices) in &self.meshes {
            let mut source = vec![0; request.source.len()];
            guest.copy(request.source.start, &mut source)?;
            let mut vertices = vec![0; request.destination_bytes];
            convert(request, &source, &mut vertices)?;
            let mut source = vec![0; source_indices.len()];
            guest.copy(source_indices.start, &mut source)?;
            let indices = source
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect::<Vec<_>>();
            ensure!(
                indices
                    .iter()
                    .all(|index| u32::from(index.wrapping_add(vertex_base))
                        < self.counts.vertex_count),
                "rebased title UI index exceeds the produced vertex span"
            );
            vertex_base = vertex_base.wrapping_add(request.vertex_count as u16);
            spans.push((vertices, indices));
        }
        let spans = spans
            .iter()
            .map(|(vertices, indices)| UiConvertedSpan { vertices, indices })
            .collect::<Vec<_>>();
        let mesh = unsafe { UiMeshCacheEntry::prepare(device, memory, self.counts, &spans) }?;
        Ok(UiPreparedBatch { source: self, mesh })
    }
}

pub(crate) struct UiPreparedBatch {
    source: UiPrepareBatch,
    mesh: UiMeshCacheEntry,
}

impl UiPreparedBatch {
    pub(super) fn key(&self) -> UiBatchKey {
        self.source.key
    }

    pub(super) fn index_count(&self) -> u32 {
        self.source.counts.index_count
    }

    pub(crate) fn geometry(&self) -> &UiMeshCacheEntry {
        &self.mesh
    }
}

/// From the native texture owner's identity and sampler selection, using the
/// actual fill +0x18 control word. The owner resolves the original six slots.
pub(crate) struct UiBoundTexture {
    pub fill_control: u16,
    pub view: Arc<UiSampledView>,
    pub uv: UiTransformRows,
}

pub(crate) struct UiIngressFrame(UiDrawFrame);

impl UiIngressFrame {
    pub(crate) fn new(frame: RecordingFrame) -> Self {
        Self(UiDrawFrame::new(frame))
    }

    /// Called only for a stock ordered ordinary batch after material selection
    /// at 0x01a2043b and before console command production. A cache hit must
    /// reuse the prepared entry for the same retained cache generation.
    ///
    /// # Safety
    /// Bind the actual active rendering scope and its current dependencies.
    /// The caller resolves the verified vertex declaration and fixed state,
    /// retains all objects and leaves original movie traversal/clip unmodified.
    pub(crate) unsafe fn record(
        &mut self,
        guest: &impl UiGuestRead,
        commands: &FrameCommands,
        pipelines: &mut UiDrawPipelines,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        readiness: &EffectReadiness,
        key: UiBatchKey,
        prepared: &UiPreparedBatch,
        targets: Arc<UiPassTargets>,
        state: UiDrawState<'_>,
        branch: UiMaterialBranch,
        selector: u32,
        position: UiTransformRows,
        texture: Option<UiBoundTexture>,
        draw: UiIndexedDraw,
    ) -> Result<()> {
        let source = &prepared.source;
        ensure!(
            key == source.key && branch == UiMaterialBranch::Ordinary,
            "UI ordered draw does not match the retained ordinary batch"
        );
        let primitive = ptr(guest, key.batch.get(), 0x40)?.get();
        let fill = ptr(guest, primitive, 0x18)?;
        ensure!(
            fill == source.fill && u32_at(guest, fill.get(), 0x10)? == source.fill_kind,
            "UI fill changed between prepare and draw"
        );
        ensure!(
            draw.index_count == source.counts.index_count
                && draw.first_index_in_storage.checked_mul(2) == Some(draw.cache_index_byte_offset)
                && match (&draw.instances, source.kind) {
                    (UiDrawInstances::Instanced(count), 2) => *count == source.mesh_count,
                    (UiDrawInstances::Single, kind) => kind != 2,
                    _ => false,
                },
            "UI ordered draw range or instance count changed"
        );
        ensure!(
            state.vertex.rows == source.recipe
                && state.vertex.stride == source.counts.vertex_stride.get(),
            "UI draw declaration disagrees with converted geometry"
        );
        let fill = match (source.fill_kind, selector, texture) {
            (2, 0x800000, None) => UiFill::Solid {
                bgra: read(guest, fill.get(), 0x14)?,
            },
            (5, 1, Some(texture)) => {
                let control = u16::from_le_bytes(read(guest, fill.get(), 0x18)?);
                let wrapper = ptr(guest, fill.get(), 0x20)?;
                ensure!(
                    texture.fill_control == control
                        && texture.view.title_texture == wrapper
                        && state.title_texture == Some(wrapper),
                    "UI sampled backing or sampler selection changed"
                );
                UiFill::SingleTexture {
                    sampled: texture.view,
                    uv: texture.uv,
                }
            }
            _ => bail!("UI draw has an unsupported live selection {selector:#x}"),
        };
        let input = UiMaterialInput {
            branch,
            selector,
            position,
            fill_kind: source.fill_kind,
            fill,
        };
        unsafe {
            self.0.record(
                commands,
                pipelines,
                instance,
                physical,
                readiness,
                &prepared.mesh,
                targets,
                &state,
                input,
                draw,
            )
        }
    }

    pub(crate) fn retire(
        &mut self,
        commands: &mut FrameCommands,
        submitted: SubmittedFrame,
    ) -> Result<bool> {
        self.0.retire(commands, submitted)
    }
}

/// Resolve the first ordinary, independently backed regular-pass target.
/// The caller opens the matching load scope and orders all attachment reads
/// and writes on this recording. Additional UI targets require their own lease.
pub(crate) fn ordinary_targets(
    commands: &FrameCommands,
    pass: &RecordedRegularPass,
    color: NonZeroUsize,
    depth: Option<NonZeroUsize>,
    render_area: vk::Rect2D,
) -> Result<Arc<UiPassTargets>> {
    pass.validate_rebind(commands, color.get(), depth.map_or(0, NonZeroUsize::get))?;
    ensure!(
        !pass.color_is_primary,
        "UI draw selects the acquired primary path"
    );
    let (color_owner, access) = pass.color.as_ref().context("missing UI color lease")?;
    ensure!(
        access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        "UI pass color target is not in its attachment scope"
    );
    let native_color = color_owner.binding();
    ensure!(
        native_color.title == color.get(),
        "UI color backing identity changed"
    );
    let depth_owner = pass.depth.as_ref().map(|(target, _)| target);
    let native_depth = depth_owner.map(|target| target.binding());
    if let Some(binding) = native_depth.as_ref() {
        let Some((_, access)) = &pass.depth else {
            unreachable!()
        };
        ensure!(
            matches!(
                access.layout,
                vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL
                    | vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
            ) && binding.range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH)
                && binding.range.aspect_mask == sv_vkcore::vk_formats::depth_aspects(binding.format)
                && binding.extent == native_color.extent
                && binding.samples == native_color.samples
                && depth
                    .is_some_and(|token| binding.title == token.get()),
            "UI depth backing identity or layout changed"
        );
    }
    Ok(Arc::new(UiPassTargets {
        title_color: color,
        title_depth_stencil: depth,
        color_image: *native_color.image,
        color: *native_color.view,
        color_format: native_color.format,
        depth: native_depth
            .as_ref()
            .map_or(vk::ImageView::null(), |binding| *binding.view),
        depth_format: native_depth
            .as_ref()
            .map_or(vk::Format::UNDEFINED, |binding| binding.format),
        // r86: a combined depth/stencil selection (engine 0x14 = D32 + S8) attaches the
        // same view as the stencil attachment (VUID-VkRenderingInfo-pDepthAttachment-06085).
        stencil: native_depth
            .as_ref()
            .filter(|binding| binding.range.aspect_mask.contains(vk::ImageAspectFlags::STENCIL))
            .map_or(vk::ImageView::null(), |binding| *binding.view),
        stencil_format: native_depth
            .as_ref()
            .filter(|binding| binding.range.aspect_mask.contains(vk::ImageAspectFlags::STENCIL))
            .map_or(vk::Format::UNDEFINED, |binding| binding.format),
        depth_stencil_image: native_depth
            .as_ref()
            .map_or(vk::Image::null(), |binding| *binding.image),
        extent: native_color.extent,
        samples: native_color.samples,
        render_area,
        keep_alive: Arc::new((color_owner.clone(), depth_owner.cloned())),
    }))
}
