//! Selected legacy lighting raster/mip owner. The dictionary texture is a
//! leased input, never a technique selector. No synthetic targets or vertex
//! arithmetic are supplied here: the source CPU vertex producer must supply
//! its six 48-byte vertices per item through the existing ring.
use super::interface::{FrameIdentity, SelectedPass};
use super::stage_transform;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::{BufferSlice, DescriptorResource, DrawCall, NativeDraw};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{num::NonZeroU32, sync::Arc};
use sv_frame::resource_access::{AccessState, AspectClass, SubRange, Want};
use sv_prim::native_raster::record::{self as raster, Scope};
use sv_prim::native_raster::{DrawSpec, RasterPipeline};

pub(crate) const DICTIONARY_TEXTURE_HASH: u32 = 0x3472_ef9e;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LegacyTargetId {
    First7fe8,
    Second8028,
    Optional8030,
}
impl LegacyTargetId {
    fn facts(self) -> (vk::Format, u32, u32) {
        match self {
            Self::First7fe8 => (vk::Format::R8G8B8A8_UNORM, 512, 6),
            Self::Second8028 => (vk::Format::R8G8_UNORM, 1024, 6),
            Self::Optional8030 => (vk::Format::R8_UNORM, 1024, 1),
        }
    }
}

/// These two views come from one existing backing acquisition. The attachment
/// has mip0 only; the sampled alias spans the six source mips (or one for8030).
#[derive(Clone)]
pub(crate) struct LegacyTarget {
    pub id: LegacyTargetId,
    /// Registry key at acquisition. The shared Arc on both aliases pins this generation.
    pub child: usize,
    pub backing_usage: vk::ImageUsageFlags,
    pub attachment: NativeBinding,
    pub sampled: NativeBinding,
}
impl LegacyTarget {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            self.child != 0,
            "missing actual legacy target identity"
        );
        let (expected, size, mips) = self.id.facts();
        let NativeBinding::Image {
            image,
            view,
            role: chokes::ImageRole::Color,
            dimensions,
            format,
            extent,
            range,
            usage,
            lease,
            ..
        } = &self.attachment
        else {
            bail!("legacy attachment is not an image")
        };
        let NativeBinding::Image {
            image: sampled,
            view: sampled_view,
            role: chokes::ImageRole::Sampled,
            extent: sampled_extent,
            dimensions: sampled_dimensions,
            format: f,
            range: r,
            usage: u,
            lease: l,
            ..
        } = &self.sampled
        else {
            bail!("legacy sampled alias is not an image")
        };
        ensure!(
            *image != vk::Image::null()
                && *view != vk::ImageView::null()
                && *sampled_view != vk::ImageView::null()
                && *dimensions == (mips, 1)
                && dimensions == sampled_dimensions
                && extent == sampled_extent
                && *image == *sampled
                && Arc::ptr_eq(lease, l)
                && *format == expected
                && *f == expected
                && extent.width == size
                && extent.height == size
                && extent.depth == 1,
            "legacy aliases do not share the exact source backing/generation/format/extent"
        );
        ensure!(
            range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_mip_level == 0
                && range.level_count == 1
                && range.base_array_layer == 0
                && range.layer_count == 1
                && r.aspect_mask == vk::ImageAspectFlags::COLOR
                && r.base_mip_level == 0
                && r.level_count == mips
                && r.base_array_layer == 0
                && r.layer_count == 1,
            "legacy target mip ranges differ from source"
        );
        ensure!(
            usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                && u.contains(vk::ImageUsageFlags::SAMPLED),
            "legacy view effective usage is invalid"
        );
        if mips > 1 {
            ensure!(
                self.backing_usage.contains(
                    vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST
                ),
                "actual legacy backing lacks mip blit usage"
            );
        }
        Ok(())
    }
    fn lease(&self) -> Lease {
        match &self.attachment {
            NativeBinding::Image { lease, .. } | NativeBinding::Buffer { lease, .. } => {
                lease.clone()
            }
        }
    }
}

pub(crate) fn item_chunks(items: u32) -> Vec<(u32, u32)> {
    (0..items)
        .step_by(1024)
        .map(|first| (first, (items - first).min(1024)))
        .collect()
}

/// Exact per-item CPU stream output is an explicit external hook. A fullscreen
/// triangle or arbitrary placeholder vertices cannot satisfy this contract.
pub(crate) struct LegacyItemChunk {
    pub first_item: u32,
    pub items: u32,
    pub vertices: BufferSlice,
    pub stride: u32,
    pub settings_constants: BufferSlice,
    pub item_constants: BufferSlice,
}
impl LegacyItemChunk {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            (1..=1024).contains(&self.items)
                && self.stride == 48
                && self.vertices.buffer != vk::Buffer::null()
                && self.vertices.range == u64::from(self.items) * 6 * 48,
            "legacy source requires exactly six 48-byte vertices per item, <=1024 items/chunk"
        );
        ensure!(
            self.settings_constants.range == 48
                && self.item_constants.range == 32
                && self.settings_constants.buffer != vk::Buffer::null()
                && self.item_constants.buffer != vk::Buffer::null(),
            "legacy settings/item constant publication sizes differ from source"
        );
        Ok(())
    }
}

pub(crate) struct LegacyDraw {
    pub target: LegacyTargetId,
    selected: Arc<SelectedPass>,
    pipeline: Arc<RasterPipeline>,
    draw: NativeDraw,
    scope: Scope,
    /// Wind and the separate four-rectangle clear carry no item chunk.
    chunk: Option<LegacyItemChunk>,
}
impl LegacyDraw {
    /// # Safety
    /// `pipeline` was built by the shared raster service from this exact checked
    /// mounted VS/PS selection and original fixed/blend recipe. Item vertices
    /// are the output of the original source arithmetic translated at the CPU
    /// producer, not fabricated by this recorder. Descriptor/constant bindings
    /// derive from the same frozen BindTables/ring publication as `selected`.
    pub(crate) unsafe fn prepare(
        db: &EffectReadiness,
        selected: Arc<SelectedPass>,
        pipeline: Arc<RasterPipeline>,
        spec: DrawSpec,
        scope: Scope,
        target: &LegacyTarget,
        dictionary_texture: Option<&NativeBinding>,
        chunk: Option<LegacyItemChunk>,
    ) -> Result<Self> {
        stage_transform::checked_pass(db, &selected)?;
        ensure!(
            selected.effect == "deferred_lighting",
            "legacy draw must use actual selected deferred_lighting child"
        );
        target.validate()?;
        ensure!(
            pipeline.color_formats() == [target.id.facts().0] && pipeline.depth_format().is_none(),
            "legacy pipeline target state differs from source"
        );
        scope.validate(pipeline.color_formats(), pipeline.depth_format())?;
        ensure!(
            scope.colors.len() == 1 && scope.depth.is_none(),
            "legacy target scope differs from source"
        );
        let attachment = scope.colors[0]
            .as_ref()
            .context("legacy source color target missing")?;
        ensure!(
            same_view(&attachment.binding, &target.attachment),
            "legacy draw uses a substitute target"
        );
        let vertices = if let Some(chunk) = &chunk {
            chunk.validate()?;
            ensure!(
                spec.vertex
                    .iter()
                    .any(|(_, v)| same_slice(v, &chunk.vertices)),
                "legacy exact source stream is not bound"
            );
            ensure!([&chunk.settings_constants,&chunk.item_constants].into_iter().all(|expected|
                spec.descriptors.iter().any(|d|matches!(&d.resource,DescriptorResource::Buffer(actual) if same_slice(actual,expected)))),
                "legacy settings/item constant slices are not actually bound");
            chunk.items * 6
        } else {
            match target.id {
                LegacyTargetId::First7fe8 => {
                    // PS295 samples the texture selected by the dictionary lookup.
                    let texture = dictionary_texture.context("wind ripple texture missing")?;
                    ensure!(spec.descriptors.iter().any(|d| matches!(&d.resource,
                        DescriptorResource::Image { binding, .. } if same_view(binding, texture))),
                        "wind ripple dictionary texture is not bound");
                    3
                }
                LegacyTargetId::Second8028 => rectangle_vertices(&spec.vertex)?,
                LegacyTargetId::Optional8030 => bail!("third ripple draw requires item data"),
            }
        };
        ensure!(
            matches!(spec.call, DrawCall::Auto { vertex_count, first_vertex:0, instances:1 } if vertex_count == vertices)
                && spec.index.is_none(),
            "legacy item, wind or rectangle draw contract violated"
        );
        let draw = pipeline.prepare(spec)?;
        Ok(Self {
            target: target.id,
            selected,
            pipeline,
            draw,
            scope,
            chunk,
        })
    }
}
// 01985EB8 requests twelve 24-byte vertices. Expand the four source rectangles
// to two triangles each before passing the stream to Vulkan. PS299 is constant.
fn rectangle_vertices(bindings: &[(u32, BufferSlice)]) -> Result<u32> {
    const VERTICES: u32 = 4 * 6;
    ensure!(
        matches!(bindings, [(_, v)] if v.buffer != vk::Buffer::null()
            && v.range == u64::from(VERTICES) * 24),
        "ripple clear requires four expanded rectangles with a 24-byte stride"
    );
    Ok(VERTICES)
}
fn same_slice(a: &BufferSlice, b: &BufferSlice) -> bool {
    a.buffer == b.buffer
        && a.offset == b.offset
        && a.range == b.range
        && Arc::ptr_eq(&a.lease, &b.lease)
}
pub(super) fn same_view(a: &NativeBinding, b: &NativeBinding) -> bool {
    matches!((a,b), (NativeBinding::Image { image:a,view:av,range:ar,lease:al,.. },
        NativeBinding::Image { image:b,view:bv,range:br,lease:bl,.. }) if a==b && av==bv
        && ar.aspect_mask==br.aspect_mask && ar.base_mip_level==br.base_mip_level && ar.level_count==br.level_count
        && ar.base_array_layer==br.base_array_layer && ar.layer_count==br.layer_count && Arc::ptr_eq(al,bl))
}

pub(crate) enum LegacyStep {
    Draw(LegacyDraw),
    Mips(LegacyTargetId),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LegacyArmSelection {
    /// From the actual selected child/per-arm selector byte, not dictionary hash.
    pub selector: u16,
    pub variation: u16,
}
impl LegacyArmSelection {
    fn matches(self, selected: &SelectedPass) -> bool {
        selected.effect == "deferred_lighting"
            && selected.selector == self.selector
            && selected.variation == self.variation
    }
}
pub(crate) struct LegacySelection {
    pub frame: FrameIdentity,
    pub enabled_by_title: bool,
    /// Draw1 latch/list gate, not the independent overall legacy gate.
    pub first_draw: bool,
    pub optional_third: bool,
    pub item_counts: [u32; 3],
    pub tail_fullscreen: bool,
    pub prepass_selection: Option<LegacyArmSelection>,
    /// Child +7FF8, independent of the second item list's count.
    pub rectangle_selection: LegacyArmSelection,
    pub item_selections: [Option<LegacyArmSelection>; 3],
}
#[derive(Debug, Eq, PartialEq)]
enum ExpectedStep {
    Draw(LegacyTargetId, Option<(u32, u32)>, LegacyArmSelection),
    Mips(LegacyTargetId),
}
impl LegacySelection {
    fn expected_steps(&self) -> Result<Vec<ExpectedStep>> {
        use ExpectedStep::{Draw, Mips};
        use LegacyTargetId::{First7fe8, Optional8030, Second8028};
        let mut steps = Vec::new();
        let items = |steps: &mut Vec<ExpectedStep>, target, arm: usize| -> Result<()> {
            for chunk in item_chunks(self.item_counts[arm]) {
                let selected = self.item_selections[arm].context("missing ripple item selection")?;
                steps.push(Draw(target, Some(chunk), selected));
            }
            Ok(())
        };
        if self.first_draw {
            steps.push(Draw(First7fe8, None, self.prepass_selection.context("missing wind selection")?));
            items(&mut steps, First7fe8, 0)?;
            steps.push(Mips(First7fe8));
        }
        items(&mut steps, Second8028, 1)?;
        // 019860A4 follows 01985D3D even when no item vertices were emitted.
        steps.push(Draw(Second8028, None, self.rectangle_selection));
        if self.optional_third {
            items(&mut steps, Optional8030, 2)?;
        }
        steps.push(Mips(Second8028));
        Ok(steps)
    }
}
pub(crate) struct LegacyProducer {
    pub image: vk::Image,
    pub range: vk::ImageSubresourceRange,
    pub publication: u64,
    pub completion: sv_frame::FrameGeneration,
    pub lease: Lease,
}

pub(crate) struct PreparedLegacy {
    selection: LegacySelection,
    targets: Vec<LegacyTarget>,
    steps: Vec<LegacyStep>,
    dependencies: Vec<LegacyProducer>,
}
impl PreparedLegacy {
    pub(crate) fn frame(&self) -> FrameIdentity {
        self.selection.frame
    }

    pub(crate) fn prepare(
        selection: LegacySelection,
        targets: Vec<LegacyTarget>,
        steps: Vec<LegacyStep>,
        dependencies: Vec<LegacyProducer>,
    ) -> Result<Self> {
        ensure!(
            selection.enabled_by_title,
            "off-by-title legacy selection must not become Recorded"
        );
        ensure!(
            !selection.tail_fullscreen,
            "selected legacy tail fullscreen needs its actual target/recipe external hook; not dropped"
        );
        for target in &targets {
            target.validate()?;
        }
        let expected = selection.expected_steps()?;
        ensure!(
            steps.len() == expected.len(),
            "legacy selected command/mip sequence is incomplete"
        );
        for (step, expected) in steps.iter().zip(expected) {
            let target = match step {
                LegacyStep::Draw(draw) => draw.target,
                LegacyStep::Mips(id) => *id,
            };
            ensure!(
                targets.iter().filter(|t| t.id == target).count() == 1,
                "missing/duplicate selected legacy target"
            );
            match (step, expected) {
                (LegacyStep::Draw(draw), ExpectedStep::Draw(id, chunk, arm)) => ensure!(
                    draw.target == id
                        && draw.chunk.as_ref().map(|c| (c.first_item, c.items)) == chunk
                        && arm.matches(&draw.selected),
                    "legacy wind/item/rectangle order differs from source"
                ),
                (LegacyStep::Mips(id), ExpectedStep::Mips(selected)) => ensure!(
                    *id == selected,
                    "legacy mipgen target differs from source"
                ),
                _ => bail!("legacy mipgen point differs from source"),
            }
        }
        // Validate blit support during preparation, before any prefix commands.
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("legacy renderer absent")?;
        for step in &steps {
            if let LegacyStep::Mips(id) = step {
                let properties = unsafe {
                    pool.owner
                        .instance
                        .get_physical_device_format_properties(pool.physical, id.facts().0)
                };
                ensure!(
                    properties.optimal_tiling_features.contains(
                        vk::FormatFeatureFlags::BLIT_SRC
                            | vk::FormatFeatureFlags::BLIT_DST
                            | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR
                    ),
                    "selected legacy format cannot use supported native linear mip recorder"
                );
            }
        }
        Ok(Self {
            selection,
            targets,
            steps,
            dependencies,
        })
    }

    fn preflight_contents(&self, image_key: usize) -> Result<()> {
        let mut planned = Vec::<(vk::Image, u32, u32)>::new();
        let check = |binding: &NativeBinding, planned: &[(vk::Image, u32, u32)]| -> Result<()> {
            let NativeBinding::Image {
                image,
                range,
                lease,
                owner,
                usage,
                ..
            } = binding
            else {
                bail!("legacy image read carries buffer")
            };
            if *owner == crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER {
                ensure!(
                    *usage == vk::ImageUsageFlags::SAMPLED,
                    "immutable legacy sample has invalid usage"
                );
                return Ok(());
            }
            for mip in range.base_mip_level..range.base_mip_level + range.level_count {
                let from_plan = planned
                    .iter()
                    .any(|(i, m, n)| i == image && *m <= mip && mip < *m + *n);
                if !from_plan {
                    ensure!(
                        self.dependencies.iter().any(|d| d.image == *image
                            && d.publication > 0
                            && Arc::ptr_eq(&d.lease, lease)
                            && d.range.base_mip_level <= mip
                            && mip < d.range.base_mip_level + d.range.level_count
                            && d.range.base_array_layer == range.base_array_layer
                            && d.range.layer_count == range.layer_count),
                        "legacy read/LOAD has no actual producer completion for mip {mip}"
                    );
                    let runs = chokes::tracked_runs(image_key, *image)?;
                    for layer in range.base_array_layer..range.base_array_layer + range.layer_count
                    {
                        ensure!(
                            runs.iter().any(|(m, mc, l, lc, state)| *m <= mip
                                && mip < *m + *mc
                                && *l <= layer
                                && layer < *l + *lc
                                && state.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)),
                            "legacy required image read has no initialized produced range"
                        );
                    }
                }
            }
            Ok(())
        };
        for step in &self.steps {
            match step {
                LegacyStep::Draw(draw) => {
                    let target = self
                        .targets
                        .iter()
                        .find(|t| t.id == draw.target)
                        .context("legacy target missing")?;
                    let color = draw.scope.colors[0]
                        .as_ref()
                        .context("legacy attachment missing")?;
                    if matches!(color.load, raster::Load::Load) {
                        check(&target.attachment, &planned)?;
                    }
                    for d in &draw.draw.descriptors {
                        match &d.resource {
                            DescriptorResource::Image { binding, .. } => check(binding, &planned)?,
                            DescriptorResource::ImageArray(images) => {
                                for binding in images.iter() {
                                    check(binding, &planned)?;
                                }
                            }
                            _ => {}
                        }
                    }
                    let NativeBinding::Image { image, .. } = &target.attachment else {
                        bail!("legacy target buffer")
                    };
                    planned.push((*image, 0, 1));
                }
                LegacyStep::Mips(id) => {
                    let target = self
                        .targets
                        .iter()
                        .find(|t| t.id == *id)
                        .context("legacy mip target missing")?;
                    check(&target.attachment, &planned)?;
                    let NativeBinding::Image { image, .. } = &target.attachment else {
                        bail!("legacy mip target buffer")
                    };
                    planned.push((*image, 0, id.facts().2));
                }
            }
        }
        Ok(())
    }

    /// # Safety
    /// Outside a render scope on the same ordered frame/device as prepared raster
    /// pipelines and uploads. The full selected sequence was prepared before any
    /// command. Existing source mip0 contents are required for an empty list;
    /// no clear is silently substituted for required legacy draw outputs.
    pub(crate) unsafe fn record(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        image_key: usize,
        validate_dependency: &mut dyn FnMut(&LegacyProducer, &Recording<'_>) -> Result<()>,
    ) -> Result<LegacyReceipt> {
        let completion = rec
            .key
            .context("legacy completion requires frame-owned recording")?;
        for dependency in &self.dependencies {
            validate_dependency(dependency, rec)?;
        }
        self.preflight_contents(image_key)?;
        // Retain every escaped sampled alias and complete prepared command owner,
        // including after an error on a later mip or descriptor allocation.
        (rec.retain)(self.clone())?;
        for target in &self.targets {
            (rec.retain)(target.lease())?;
        }
        let mut commands = 0u32;
        for step in &self.steps {
            match step {
                LegacyStep::Draw(draw) => {
                    unsafe {
                        record_legacy_draw(
                            rec,
                            image_key,
                            draw,
                            self.targets
                                .iter()
                                .find(|t| t.id == draw.target)
                                .context("legacy draw target vanished")?,
                        )?;
                    }
                    commands += 1;
                }
                LegacyStep::Mips(id) => {
                    let target = self
                        .targets
                        .iter()
                        .find(|t| t.id == *id)
                        .context("legacy mip target vanished")?;
                    commands += mips(rec, image_key, target)?;
                }
            }
        }
        Ok(LegacyReceipt {
            frame: self.selection.frame,
            completion,
            commands: NonZeroU32::new(commands)
                .context("empty legacy source sequence is not Recorded")?,
            sampled_targets: self.targets.clone(),
        })
    }
}

/// Shared draw encoder with a ranged multi-mip target scope. The generic
/// native_raster scope currently fixes tracker dimensions to (1,1), which is
/// not the source's six-mip backing. Keep the same pipeline/descriptors/draw
/// owner, but declare only mip0 against the actual whole-image dimensions.
unsafe fn record_legacy_draw(
    rec: &mut Recording<'_>,
    image_key: usize,
    draw: &LegacyDraw,
    target: &LegacyTarget,
) -> Result<()> {
    let NativeBinding::Image {
        image,
        view,
        format,
        lease,
        ..
    } = &target.attachment
    else {
        bail!("legacy target is a buffer")
    };
    let (_, size, levels) = target.id.facts();
    let color = draw.scope.colors[0]
        .as_ref()
        .context("legacy color attachment missing")?;
    let mut scoped = Recording {
        device: rec.device,
        command: rec.command,
        frame: rec.frame,
        key: rec.key,
        dynamic_rendering: false,
        retain: &mut *rec.retain,
    };
    if matches!(color.load, raster::Load::Load) {
        ensure!(
            chokes::image_tracked(image_key, *image)?,
            "legacy LOAD has no produced contents"
        );
    }
    unsafe {
        crate::startup_reader_draws::prepare_reads(&mut scoped, image_key, &draw.draw)?;
    }
    chokes::apply_image_access(
        &mut scoped,
        image_key,
        *image,
        *format,
        Some((levels, 1)),
        Some(SubRange {
            mip0: 0,
            mips: 1,
            layer0: 0,
            layers: 1,
            aspect: AspectClass::Color,
        }),
        Want::State(AccessState {
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::COLOR_ATTACHMENT_READ
                | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        }),
        lease,
    )?;
    let mut attachment = vk::RenderingAttachmentInfo::default()
        .image_view(*view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .store_op(vk::AttachmentStoreOp::STORE);
    attachment = match color.load {
        raster::Load::Load => attachment.load_op(vk::AttachmentLoadOp::LOAD),
        raster::Load::Clear(clear) => attachment
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue { color: clear }),
    };
    unsafe {
        scoped.device.cmd_begin_rendering(
            scoped.command,
            &vk::RenderingInfo::default()
                .layer_count(1)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D::default(),
                    extent: vk::Extent2D {
                        width: size,
                        height: size,
                    },
                })
                .color_attachments(&[attachment]),
        )
    };
    scoped.dynamic_rendering = true;
    let result = unsafe { crate::startup_reader_draws::record_in_scope(&mut scoped, &draw.draw) };
    unsafe { scoped.device.cmd_end_rendering(scoped.command) };
    result
}

pub(super) fn mips(rec: &mut Recording<'_>, image_key: usize, target: &LegacyTarget) -> Result<u32> {
    let NativeBinding::Image {
        image,
        format,
        lease,
        ..
    } = &target.attachment
    else {
        bail!("legacy target is a buffer")
    };
    let (_, size, levels) = target.id.facts();
    ensure!(
        chokes::image_tracked(image_key, *image)?,
        "legacy mip0 has no actual producer"
    );
    for level in 1..levels {
        for (mip, layout, access) in [
            (
                level - 1,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                vk::AccessFlags2::TRANSFER_READ,
            ),
            (
                level,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::AccessFlags2::TRANSFER_WRITE,
            ),
        ] {
            chokes::apply_image_access(
                rec,
                image_key,
                *image,
                *format,
                Some((levels, 1)),
                Some(SubRange {
                    mip0: mip,
                    mips: 1,
                    layer0: 0,
                    layers: 1,
                    aspect: AspectClass::Color,
                }),
                Want::State(AccessState {
                    layout,
                    stage: vk::PipelineStageFlags2::BLIT,
                    access,
                }),
                lease,
            )?;
        }
        let src = (size >> (level - 1)).max(1) as i32;
        let dst = (size >> level).max(1) as i32;
        let region = vk::ImageBlit::default()
            .src_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .mip_level(level - 1)
                    .layer_count(1),
            )
            .src_offsets([
                vk::Offset3D::default(),
                vk::Offset3D {
                    x: src,
                    y: src,
                    z: 1,
                },
            ])
            .dst_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .mip_level(level)
                    .layer_count(1),
            )
            .dst_offsets([
                vk::Offset3D::default(),
                vk::Offset3D {
                    x: dst,
                    y: dst,
                    z: 1,
                },
            ]);
        unsafe {
            rec.device.cmd_blit_image(
                rec.command,
                *image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                *image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
                vk::Filter::LINEAR,
            )
        };
    }
    chokes::apply_image_access(
        rec,
        image_key,
        *image,
        *format,
        Some((levels, 1)),
        None,
        Want::State(AccessState {
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            stage: vk::PipelineStageFlags2::ALL_GRAPHICS | vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        }),
        lease,
    )?;
    Ok(levels - 1)
}

pub(crate) struct LegacyReceipt {
    pub frame: FrameIdentity,
    pub completion: sv_frame::FrameGeneration,
    pub commands: NonZeroU32,
    pub sampled_targets: Vec<LegacyTarget>,
}

#[cfg(test)]
#[path = "legacy_tests.rs"]
mod tests;
