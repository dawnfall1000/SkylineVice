//! Row 180 Weathering pass recording, before any packet serialization. The
//! installer stays guarded until the bind/access and queue-join owners supply
//! live resources. No console command or guest descriptor enters this module.
#![allow(dead_code)]

use super::indirect_args::{self, ArgsReset, BINS, TileArgsGrid};
use super::weathering_recipes::{Pipeline, Recipe};
use crate::startup_menu_emitters::{DirectCompute, PreparedCompute};
use crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline;
use crate::startup_reader_chokes::{self, ImageUse, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::{DrawCall, NativeDraw, record_draw};
use crate::startup_row180_ph_g3::{G3View, view, weathering_indirect_root};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{ops::Range, sync::Arc};

fn list_root_cell() -> usize {
    sv_core::sym!("Row180C07c08C09BindGlobal22")
}
fn list_uav() -> usize {
    sv_core::sym!("WeatheringDriverListAliasCell")
}

struct ResetCoverage {
    tiles: [u32; 2],
    groups: [u32; 3],
    list: Vec<Range<u64>>,
    list_end: u64,
}

impl ResetCoverage {
    fn derive(pixel_extent: [u32; 2], tiles: [u32; 2]) -> Result<Self> {
        // SRT[0], constant buffer byte 0x44 supplies two f32 pixel extents.
        // For the representable engine domain, trunc((uint(pixels)+31)/32)
        // is exactly integer ceil(pixels/32), as used by the generator too.
        let grid = indirect_args::grid(pixel_extent[0], pixel_extent[1], tiles)?;
        let groups = [grid.groups[0], grid.groups[1], BINS];
        let words = (BINS * tiles[1]) as usize;
        let mut deltas = vec![0_i32; words + 1];
        // CS_ResetTiles +0x68..0xD0: z==0 and x/y in tile extent clears
        // the R32_UINT flag aspect. +0xDC..0x110 is a *different* domain:
        // the original store is dword z*globalX+globalY < 64*tilesY.
        // Do not fill the whole tile list (factory allocates tilesX larger),
        // or assume padded lanes are masked by the image-store predicate.
        let [nx, ny] = [groups[0] * 8, groups[1] * 8];
        for z in 0..BINS {
            for x in 0..nx {
                let begin = (z * x) as usize;
                if begin >= words {
                    break;
                }
                let end = (begin + ny as usize).min(words);
                deltas[begin] += 1;
                deltas[end] -= 1;
            }
        }
        let mut depth = 0;
        let mut start = 0;
        let mut list = Vec::new();
        for (i, delta) in deltas.into_iter().enumerate() {
            let next = depth + delta;
            if depth == 0 && next != 0 {
                start = i;
            }
            if depth != 0 && next == 0 {
                list.push((start as u64 * 4)..(i as u64 * 4));
            }
            depth = next;
        }
        let list_end = list
            .last()
            .context("empty Weathering reset list coverage")?
            .end;
        Ok(Self {
            tiles,
            groups,
            list,
            list_end,
        })
    }
}

fn list_root(image: usize, written: &G3View, bytes: u64) -> Result<G3View> {
    let root = view(image, list_root_cell())?.context("Weathering tile list root absent")?;
    let alias = view(image, list_uav())?.context("Weathering tile list UAV absent")?;
    ensure!(
        !root.alias
            && root.offset == 0
            && root.stride == 4
            && root.range == bytes
            && alias.alias
            && alias.offset == 0
            && alias.range == bytes
            && written.alias
            && written.generation == alias.generation
            && written.offset == alias.offset
            && written.range == alias.range
            && Arc::ptr_eq(&root.buffer, &alias.buffer)
            && Arc::ptr_eq(&root.buffer, &written.buffer),
        "Weathering list reader and writer do not resolve to the exact C09 generation"
    );
    Ok(root)
}

fn buffer_barrier(
    rec: &Recording<'_>,
    range: vk::DescriptorBufferInfo,
    src_stage: vk::PipelineStageFlags2,
    src_access: vk::AccessFlags2,
    dst_stage: vk::PipelineStageFlags2,
    dst_access: vk::AccessFlags2,
) {
    let barrier = vk::BufferMemoryBarrier2::default()
        .buffer(range.buffer)
        .offset(range.offset)
        .size(range.range)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(src_stage)
        .src_access_mask(src_access)
        .dst_stage_mask(dst_stage)
        .dst_access_mask(dst_access);
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
        );
    }
}

pub(crate) struct ResetInputs<'a> {
    pub(crate) flags_uav: &'a NativeBinding,
    pub(crate) args_uav: &'a G3View,
    pub(crate) list_uav: &'a G3View,
    pub(crate) pixels: [u32; 2],
    pub(crate) tiles: [u32; 2],
    pub(crate) groups: [u32; 3],
    pub(crate) vertex_count: u32,
}

/// Proof of recording, not of completion. The scheduler/queue owner must
/// establish the release/wait (and prior-frame last-use) independently.
pub(crate) struct RecordedReset {
    title: usize,
    frame: u64,
    flags: NativeBinding,
    args: G3View,
    list: G3View,
    grid: TileArgsGrid,
}

/// # Safety
/// Exact 0315DED9 inputs, including both live UAV aliases and the 0x44
/// constants from its actual SRT. Call outside rendering with writes ordered
/// after prior use on other queues; errors after recording require aborting.
pub(crate) unsafe fn record_reset(
    rec: &mut Recording<'_>,
    title: usize,
    args: &ArgsReset,
    input: ResetInputs<'_>,
) -> Result<RecordedReset> {
    let coverage = ResetCoverage::derive(input.pixels, input.tiles)?;
    ensure!(
        input.groups == coverage.groups && rec.frame != 0,
        "Weathering reset dispatch changed"
    );
    let grid = indirect_args::grid(input.pixels[0], input.pixels[1], input.tiles)?;
    let list = list_root(title, input.list_uav, grid.list_bytes)?;
    ensure!(
        coverage.list_end <= list.range,
        "Weathering reset list coverage outside C09 range"
    );
    let NativeBinding::Image {
        image,
        format,
        extent,
        usage,
        range,
        ..
    } = input.flags_uav
    else {
        bail!("Weathering tile-flags UAV is not an image");
    };
    ensure!(
        *image != vk::Image::null()
            && *format == vk::Format::R32_UINT
            && usage.contains(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::STORAGE)
            && [extent.width, extent.height] == coverage.tiles
            && extent.depth == 1
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "Weathering reset does not cover the exact flag image"
    );
    ensure!(
        args.vertex_count() == input.vertex_count,
        "Weathering reset args were prepared for another vertex count"
    );
    unsafe {
        weathering_indirect_root(title, input.args_uav)?;
    }
    (rec.retain)(list.buffer.clone())?;
    unsafe {
        args.record(rec, title, input.args_uav)?;
        startup_reader_chokes::use_image(rec, title, input.flags_uav, ImageUse::ClearDst)?;
        rec.device.cmd_clear_color_image(
            rec.command,
            *image,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &vk::ClearColorValue { uint32: [0; 4] },
            &[*range],
        );
    }
    let span = list.descriptor().range(coverage.list_end);
    // FillBuffer is a transfer operation; use the full transfer stage.
    let clear = vk::PipelineStageFlags2::ALL_TRANSFER;
    let write = vk::AccessFlags2::TRANSFER_WRITE;
    buffer_barrier(
        rec,
        span,
        vk::PipelineStageFlags2::ALL_COMMANDS,
        vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
        clear,
        write,
    );
    for r in coverage.list {
        unsafe {
            rec.device.cmd_fill_buffer(
                rec.command,
                span.buffer,
                span.offset + r.start,
                r.end - r.start,
                0,
            );
        }
    }
    buffer_barrier(
        rec,
        span,
        clear,
        write,
        vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::VERTEX_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
    );
    Ok(RecordedReset {
        title,
        frame: rec.frame,
        flags: input.flags_uav.clone(),
        args: input.args_uav.clone(),
        list: input.list_uav.clone(),
        grid,
    })
}

struct GeneratorBindings {
    device: ash::Device,
    pool: vk::DescriptorPool,
    _pipeline: Arc<startup_weathering_pipeline::GeneratorPipeline>,
    _flags: Lease,
    _list: G3View,
}

impl Drop for GeneratorBindings {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

unsafe fn prepare_generator(
    rec: &Recording<'_>,
    title: usize,
    grid: &TileArgsGrid,
    flags: &NativeBinding,
    args: &G3View,
    list: &G3View,
) -> Result<PreparedCompute> {
    let NativeBinding::Image {
        view,
        format,
        usage,
        lease,
        ..
    } = flags
    else {
        bail!("Weathering generator expects a flag image");
    };
    ensure!(
        *view != vk::ImageView::null()
            && *format == vk::Format::R32_UINT
            && usage.contains(vk::ImageUsageFlags::SAMPLED),
        "invalid Weathering generator flag view"
    );
    let pipe = startup_weathering_pipeline::generator(title, rec.device)?;
    let sizes = [
        vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::SAMPLED_IMAGE)
            .descriptor_count(1),
        vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(2),
    ];
    let pool = unsafe {
        rec.device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )
    }?;
    let bindings = Arc::new(GeneratorBindings {
        device: rec.device.clone(),
        pool,
        _pipeline: pipe.clone(),
        _flags: lease.clone(),
        _list: list.clone(),
    });
    let sets = unsafe {
        rec.device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&[pipe.set_layout]),
        )
    }?;
    let set = *sets
        .first()
        .context("missing Weathering generator descriptor set")?;
    let flags = [vk::DescriptorImageInfo::default()
        .image_view(*view)
        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let args = [args.descriptor()];
    let list = [list.descriptor()];
    let write = |binding, ty| {
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(binding)
            .descriptor_type(ty)
    };
    unsafe {
        rec.device.update_descriptor_sets(
            &[
                write(0, vk::DescriptorType::SAMPLED_IMAGE).image_info(&flags),
                write(1, vk::DescriptorType::STORAGE_BUFFER).buffer_info(&args),
                write(2, vk::DescriptorType::STORAGE_BUFFER).buffer_info(&list),
            ],
            &[],
        )
    };
    Ok(PreparedCompute {
        pipeline: pipe.pipeline,
        layout: pipe.layout,
        descriptor_sets: sets,
        max_groups: pipe.max_groups,
        push_constants: Some(grid.push),
        generation: rec.frame,
        lease: bindings,
    })
}

/// The generator dispatch (`0633CA6A`, CS 5-3147) of one recording: bind the live tile flags,
/// the C09 args alias and the tile-list alias, order the list allocation against earlier
/// same-queue uses, dispatch, then order the list writes before the vertex stage's reads.
/// Returns the proof the indirect draws need ([`RecordedArgs::record_draw`]).
///
/// # Safety
/// The classifier of the same frame has been recorded (the flags image holds its result) and
/// the scheduler owner joins readers from any other queue. `args_alias`/`list_alias` are the
/// live C09 UAV aliases (`0B3F53C0`/`0B3F53D8`); `flags_srv` the sampled view of `0B3F53A0`.
pub(crate) unsafe fn record_generator_dispatch(
    rec: &mut Recording<'_>,
    title: usize,
    grid: &TileArgsGrid,
    flags_srv: &NativeBinding,
    args_alias: &G3View,
    list_alias: &G3View,
) -> Result<indirect_args::RecordedArgs> {
    let list = list_root(title, list_alias, grid.list_bytes)?;
    let args_root = unsafe { weathering_indirect_root(title, args_alias)? };
    let generator = unsafe { prepare_generator(rec, title, grid, flags_srv, &args_root, &list)? };
    startup_reader_chokes::use_image(rec, title, flags_srv, ImageUse::ComputeSampled)?;
    // The generator can overwrite bins outside the reset fill spans. Order the entire
    // allocation after previous same-queue uses; the scheduler owner still joins readers
    // from any other queue.
    buffer_barrier(
        rec,
        list.descriptor(),
        vk::PipelineStageFlags2::VERTEX_SHADER
            | vk::PipelineStageFlags2::COMPUTE_SHADER
            | vk::PipelineStageFlags2::ALL_TRANSFER,
        vk::AccessFlags2::SHADER_STORAGE_READ
            | vk::AccessFlags2::SHADER_STORAGE_WRITE
            | vk::AccessFlags2::TRANSFER_WRITE,
        vk::PipelineStageFlags2::COMPUTE_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_WRITE,
    );
    let recorded = unsafe { indirect_args::record_generator(rec, title, grid, &generator, args_alias)? };
    buffer_barrier(
        rec,
        list.descriptor(),
        vk::PipelineStageFlags2::COMPUTE_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_WRITE,
        vk::PipelineStageFlags2::VERTEX_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_READ,
    );
    Ok(recorded)
}

pub(crate) struct ComputeRecord<'a> {
    pub(crate) pipeline: Arc<Pipeline>,
    pub(crate) dispatch: DirectCompute<'a>,
    pub(crate) groups: [u32; 3],
    pub(crate) frame: u64,
    pub(crate) resources: &'a [(NativeBinding, ImageUse)],
    pub(crate) buffer_reads: &'a [vk::DescriptorBufferInfo],
    pub(crate) lease: Lease,
}

impl ComputeRecord<'_> {
    fn admit(&self, rec: &Recording<'_>, recipe: Recipe) -> Result<()> {
        let abi = &self.pipeline.stages[0];
        ensure!(
            self.frame == rec.frame
                && self.frame != 0
                && self.pipeline.recipe == recipe
                && self.dispatch.pipeline == self.pipeline.pipeline
                && self.dispatch.layout == self.pipeline.layout
                && self.dispatch.sets.len() == self.pipeline.sets.len()
                && self.dispatch.push.len() as u64 == u64::from(abi.lowered.push.dwords) * 4,
            "stale or incompatible Weathering dispatch resources"
        );
        self.dispatch.validate(rec.command, self.groups)
    }

    unsafe fn record(&self, rec: &mut Recording<'_>, title: usize) -> Result<()> {
        (rec.retain)(self.pipeline.clone())?;
        (rec.retain)(self.lease.clone())?;
        for (binding, usage) in self.resources {
            startup_reader_chokes::use_image(rec, title, binding, *usage)?;
        }
        // Host upload writes are visible on submission. For a live native buffer that may
        // have a GPU writer on this queue, order only the slice this shader reads. Image
        // hazards (including classifier RMW) are already represented by `use_image` above.
        let barriers: Vec<_> = self.buffer_reads.iter().map(|b| vk::BufferMemoryBarrier2::default()
            .buffer(b.buffer).offset(b.offset).size(b.range)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)).collect();
        unsafe {
            if !barriers.is_empty() {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
                );
            }
            self.dispatch.encode(rec.device, rec.command, self.groups);
        }
        Ok(())
    }
}

/// One accumulate or classifier dispatch of a cut (r55-n3): admit against the recipe, then barrier,
/// resource uses and dispatch, exactly as `record_classified` does for the same record.
///
/// # Safety
/// As [`ComputeRecord::record`]: active recording outside rendering; the owner joins other queues.
pub(crate) unsafe fn record_compute_stage(
    rec: &mut Recording<'_>,
    title: usize,
    record: &ComputeRecord<'_>,
    recipe: Recipe,
) -> Result<()> {
    ensure!(matches!(recipe, Recipe::Accumulate | Recipe::Classify), "{recipe:?} is not a Weathering compute recipe");
    record.admit(rec, recipe)?;
    unsafe { record.record(rec, title) }
}

pub(crate) struct DrawRecord<'a> {
    pub(crate) draw: &'a NativeDraw,
    pub(crate) pipeline: Arc<Pipeline>,
}

impl DrawRecord<'_> {
    fn admit(&self, recipe: Recipe) -> Result<()> {
        ensure!(
            self.pipeline.recipe == recipe
                && self.draw.pipeline == self.pipeline.pipeline
                && self.draw.layout == self.pipeline.layout
                && self.draw.set_layouts == self.pipeline.sets,
            "Weathering graphics pipeline does not match the selected recipe"
        );
        Ok(())
    }
}

pub(crate) enum ClassifiedBranch<'a> {
    Tiled {
        flags_srv: &'a NativeBinding,
        bank_half: bool,
        draws: &'a [DrawRecord<'a>; BINS as usize],
    },
    Mirror {
        draw: DrawRecord<'a>,
    },
}

// 0633CCBC..0633D7DD is unrolled in stock state order, not bin-id
// order after 0..15. Each call computes the command offset from its bin;
// do not substitute the call's ordinal for EDX+ECX.
const TILED_ORDER: [u32; BINS as usize] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 24, 17, 25, 18, 26, 19, 27, 20, 28,
    21, 29, 22, 30, 23, 31, 32, 40, 48, 56, 33, 41, 49, 57, 34, 42, 50, 58, 35, 43, 51, 59, 36, 44,
    52, 60, 37, 45, 53, 61, 38, 46, 54, 62, 39, 47, 55, 63,
];

/// 0633CC7B..0633D7DD supplies the bin order. At 0633D9A1..0633D9C3
/// flag bit zero selects the recipe half without changing the indirect offset.
pub(crate) fn tiled_order(flags: u8) -> impl Iterator<Item = (u32, u8)> {
    let bank = (flags & 1) * BINS as u8;
    TILED_ORDER.into_iter().map(move |bin| (bin, bank + bin as u8))
}

#[test]
fn tiled_order_keeps_indirect_offsets_across_both_recipe_halves() -> Result<()> {
    use crate::startup_weathering_tiled_draw::bin_for;

    for half in [0u8, 1] {
        let rows: Vec<_> = tiled_order(half).collect();
        assert_eq!(rows.len(), 64);
        for flags in (half..=u8::MAX).step_by(2) {
            assert!(tiled_order(flags).eq(rows.iter().copied()));
        }
        let mut bins = Vec::new();
        for &(bin, slot) in &rows {
            assert_eq!(u32::from(slot), bin + 64 * u32::from(half));
            assert_eq!(bin_for(slot, bin * 16)?, bin);
            bins.push(bin);
        }
        assert_eq!(&bins[14..20], &[14, 15, 16, 24, 17, 25]);
        assert_eq!(&bins[30..38], &[23, 31, 32, 40, 48, 56, 33, 41]);
        assert_eq!(&bins[60..], &[39, 47, 55, 63]);
        assert!(bin_for(rows[17].1, 17 * 16).is_err());
        bins.sort_unstable();
        assert!(bins.into_iter().eq(0..64));
    }
    Ok(())
}

fn image_identity(left: &NativeBinding, right: &NativeBinding) -> bool {
    match (left, right) {
        (
            NativeBinding::Image {
                image: a,
                extent: ea,
                range: ra,
                ..
            },
            NativeBinding::Image {
                image: b,
                extent: eb,
                range: rb,
                ..
            },
        ) => {
            a == b
                && ea == eb
                && ra.aspect_mask == rb.aspect_mask
                && ra.base_array_layer == rb.base_array_layer
                && ra.layer_count == rb.layer_count
                && ra.base_mip_level == rb.base_mip_level
                && ra.level_count == rb.level_count
        }
        _ => false,
    }
}

/// Stock passes exist at distinct recording cuts. The driver is given the
/// witnessed dependencies; it cannot turn host receipt equality into a GPU wait.
///
/// # Safety
/// The producer must have joined the reset release to this recording, supplied
/// the exact reflected stage/resources/attachment state and synchronization,
/// and gated the draw(s) on stock enable/flush/CPU continuations. Same-queue
/// buffer/image barriers do not replace that join. On failure discard recording.
pub(crate) unsafe fn record_classified(
    rec: &mut Recording<'_>,
    ctx: usize,
    reset: &RecordedReset,
    accumulate: Option<&ComputeRecord<'_>>,
    classifier: &ComputeRecord<'_>,
    branch: ClassifiedBranch<'_>,
) -> Result<()> {
    ensure!(
        ctx != 0 && rec.frame == reset.frame,
        "Weathering recording did not join the reset frame"
    );
    let title = reset.title;
    if let Some(accumulate) = accumulate {
        accumulate.admit(rec, Recipe::Accumulate)?;
    }
    classifier.admit(rec, Recipe::Classify)?;
    match &branch {
        ClassifiedBranch::Mirror { draw } => draw.admit(Recipe::Mirror)?,
        ClassifiedBranch::Tiled {
            flags_srv,
            bank_half,
            draws,
        } => {
            ensure!(
                image_identity(&reset.flags, flags_srv),
                "Weathering generator flags changed"
            );
            for (bin, slot) in tiled_order(u8::from(*bank_half)) {
                draws[bin as usize].admit(Recipe::Tiled(slot))?;
            }
        }
    }
    ensure!(
        classifier
            .resources
            .iter()
            .any(|(binding, usage)| *usage == ImageUse::ComputeStorageReadWrite
                && image_identity(&reset.flags, binding)),
        "classifier is not writing the reset flag backing"
    );
    if let Some(accumulate) = accumulate {
        unsafe {
            accumulate.record(rec, title)?;
        }
    }
    unsafe {
        classifier.record(rec, title)?;
    }
    match branch {
        ClassifiedBranch::Mirror { draw } => {
            ensure!(
                matches!(
                    draw.draw.call,
                    DrawCall::Auto {
                        vertex_count: 3,
                        first_vertex: 0,
                        instances: 1
                    }
                ) && draw.draw.vertex.is_empty()
                    && draw.draw.index.is_none(),
                "Weathering mirror draw recipe changed"
            );
            // Caller supplies the distinct C11 attachments and executes 0633C66E afterwards.
            (rec.retain)(draw.pipeline)?;
            let _render_extent = unsafe { record_draw(rec, title, ctx, draw.draw)? };
        }
        ClassifiedBranch::Tiled {
            flags_srv, bank_half, draws,
        } => {
            let args = unsafe {
                record_generator_dispatch(rec, title, &reset.grid, flags_srv, &reset.args, &reset.list)?
            };
            for (bin, _) in tiled_order(u8::from(bank_half)) {
                let draw = &draws[bin as usize];
                (rec.retain)(draw.pipeline.clone())?;
                let _render_extent = unsafe { args.record_draw(rec, ctx, draw.draw, bin)? };
            }
        }
    }
    Ok(())
}
