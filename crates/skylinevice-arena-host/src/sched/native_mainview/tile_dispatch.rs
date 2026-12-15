//! One MV-08 material operation. Never reduce uninitialized or stale masks.
use super::{
    services, tile_depth,
    tile_depth_stage::{self, Scratch},
    tile_diffuse, tile_formats, tile_inherited, tile_link, tile_mask_receipt, tile_outputs,
    tile_packet::{self, Packet},
    tile_planes, tile_sample,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_native_pass_slots as slots,
    startup_reader_chokes::{NativeBinding, Recording},
    startup_row180_mode2_buffers::Row180Mode2Buffer,
    startup_row180_ph_g3::G3View,
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_frame::FrameGeneration;
use sv_shader::ResourcePath;

struct Batch {
    written: Arc<tile_mask_receipt::Masks>,
    initial: Packet,
    reduce: Packet,
    scratch: Arc<Scratch>,
    depth: NativeBinding,
    diffuse: tile_diffuse::Diffuse,
}

fn g3(v: &G3View, list: bool) -> NativeBinding {
    let b = v.descriptor();
    NativeBinding::Buffer {
        owner: "tile diffuse",
        buffer: b.buffer,
        offset: b.offset,
        range: b.range,
        shader_offset: 0,
        element_stride: Some(4),
        format: list.then_some(vk::Format::R32_UINT),
        lease: v.buffer.clone(),
    }
}

fn match_masks(outputs: &tile_outputs::Outputs, planes: &tile_planes::Planes) -> Result<()> {
    let [x, y, z] = outputs.groups;
    ensure!(
        z == 1
            && x > 0
            && y > 0
            && x.checked_mul(y).is_some_and(|n| n <= 14400)
            && planes.groups == [x.div_ceil(8), y.div_ceil(8), 1],
        "material grid {:?} -> {:?}",
        outputs.groups,
        planes.groups
    );
    for (a, b) in outputs.bindings[3..].iter().zip(&planes.bindings[..2]) {
        let (
            NativeBinding::Image {
                image: i,
                range: r,
                format: f,
                ..
            },
            NativeBinding::Image {
                image: j,
                range: s,
                format: g,
                ..
            },
        ) = (a, b)
        else {
            bail!("nonimage tile mask")
        };
        ensure!(
            i == j
                && f == g
                && r.base_mip_level == s.base_mip_level
                && r.base_array_layer == s.base_array_layer
                && r.aspect_mask == s.aspect_mask,
            "material mask mismatch {a:?} -> {b:?}"
        );
    }
    Ok(())
}

fn prepare(
    m: &dyn TitleMemory,
    base: usize,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    db: &EffectReadiness,
    selector: usize,
    args: &Arc<Row180Mode2Buffer>,
    grid: tile_mask_receipt::Grid,
) -> Result<Batch> {
    let effect = db
        .effect("tiled_lighting")
        .context("missing material effect")?;
    let (_, enabled) = vk_device::try_shader_device().context("missing material device")?;
    let stage = |variation, ordinal| -> Result<_> {
        let pass = effect
            .pass(selector, variation)
            .context("missing material pass")?;
        let PassStages::Compute(id) = pass.stages else {
            bail!("material pass not compute")
        };
        ensure!(id.ordinal == ordinal, "wrong material stage {id:?}");
        let mut hashes = BTreeMap::new();
        let link =
            slots::link_compute_stage(db, effect, "tiled_lighting", id, &mut |class, hash| {
                let id = slots::engine_semantic_id(base, class, hash);
                if id != 0 {
                    hashes.insert((class, id >> 2), hash);
                }
                id
            })?;
        ensure!(
            link.misses.is_empty(),
            "material stage {ordinal} unlinked {:?}",
            link.misses
        );
        let shader = tile_formats::lower(db, &pass.stages, id, enabled)?;
        Ok((link, hashes, shader))
    };
    let (a, hashes, initial) = stage(2, 2705)?;
    let (b, _, reduce) = stage(3, 2706)?;
    let paths = tile_link::initial(m, &a)?;
    let next = tile_link::paths(m, &b)?;
    let tables = &ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<services::ArenaBindTables>())
        .context("missing tile tables")?
        .tables;
    let mut errors = Vec::new();
    macro_rules! read {
        ($name:literal,$expr:expr) => {
            match $expr {
                Ok(v) => Some(v),
                Err(e) => {
                    errors.push(format!("{}: {e:#}", $name));
                    None
                }
            }
        };
    }
    let inherited = read!(
        "inherited",
        tile_inherited::acquire(m, base, &a, tables, &hashes, &initial.descriptors)
    );
    let out = read!("stores", tile_outputs::acquire(m, base));
    let planes = read!("reduction", tile_planes::acquire(m, base));
    let sample = read!("sample", tile_sample::acquire(m, base));
    let depth = read!("depth", tile_depth::acquire(m, base));
    let diffuse = read!("diffuse", tile_diffuse::acquire(base));
    let (Some(mut first), Some(out), Some(planes), Some(sample), Some(depth), Some(diffuse)) =
        (inherited, out, planes, sample, depth, diffuse)
    else {
        bail!("material inputs {}", errors.join("; "))
    };
    match_masks(&out, &planes)?;
    let [width, height] = grid.extent;
    ensure!(
        planes.groups == [width, height, 1],
        "CS2706 reduction {:?} differs from CS2703 reset {grid:?}",
        planes.groups
    );
    let common = ResourcePath {
        user_sgpr: 0,
        chain: vec![(0x1288, false)],
        byte: 0,
        dynamic: false,
    };
    ensure!(
        tile_link::constant_key(&a)?
            .context("missing initial constants")?
            .slot
            == tile_link::constant_key(&b)?
                .context("missing reduction constants")?
                .slot,
        "material F11 changed"
    );
    let mut second = BTreeMap::new();
    second.insert(
        common.clone(),
        first
            .get(&common)
            .context("missing shared tile constants")?
            .clone(),
    );
    let NativeBinding::Image { extent, .. } = &depth else {
        bail!("missing material depth")
    };
    let size = vk::Extent2D {
        width: extent.width,
        height: extent.height,
    };
    ensure!(
        out.groups == [size.width.div_ceil(16), size.height.div_ceil(16), 1],
        "material depth extent {size:?} vs {:?}",
        out.groups
    );
    let scratch = Arc::new(vk_device::with_startup_device(
        |instance, physical, device| unsafe { Scratch::new(instance, physical, device, size) },
    )?);
    ensure!(
        paths[6] == ResourcePath::user(2, 0x60)
            && paths[7] == ResourcePath::user(2, 0x50)
            && paths[8] == ResourcePath::user(2, 0x40),
        "material local view mapping changed"
    );
    let locals = out.bindings.into_iter().chain([
        sample,
        tile_depth_stage::storage(scratch.clone()),
        g3(&diffuse.list, true),
        g3(&diffuse.arguments, false),
    ]);
    for (key, value) in paths.into_iter().zip(locals) {
        ensure!(
            first.insert(key, value).is_none(),
            "duplicate initial material input"
        )
    }
    let buf = args.binding();
    let dest = NativeBinding::Buffer {
        owner: "tile indirect",
        buffer: buf.buffer,
        offset: buf.offset,
        range: buf.range,
        shader_offset: 0,
        element_stride: Some(args.geometry().1),
        format: None,
        lease: args.clone(),
    };
    let written = Arc::new([planes.bindings[2].clone(), planes.bindings[3].clone()]);
    for (key, value) in next
        .into_iter()
        .zip(planes.bindings.into_iter().chain([dest]))
    {
        ensure!(
            second.insert(key, value).is_none(),
            "duplicate reduced material input"
        )
    }
    let p = tile_formats::pipeline(&initial, enabled)?;
    let q = tile_formats::pipeline(&reduce, enabled)?;
    let left = tile_packet::prepare(
        base,
        &initial,
        &p,
        first,
        out.groups,
        Some(scratch.image.image),
    );
    let right = tile_packet::prepare(base, &reduce, &q, second, planes.groups, None);
    match (left, right) {
        (Ok(initial), Ok(reduce)) => Ok(Batch {
            written,
            initial,
            reduce,
            scratch,
            depth,
            diffuse,
        }),
        (a, b) => bail!("CS2705 {:?} CS2706 {:?}", a.err(), b.err()),
    }
}

pub(super) fn dependency(rec: &Recording<'_>, after: bool) {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let barrier = if after {
        vk::MemoryBarrier2::default()
            .src_stage_mask(S::COMPUTE_SHADER)
            .src_access_mask(A::SHADER_STORAGE_WRITE)
            .dst_stage_mask(S::DRAW_INDIRECT | S::ALL_GRAPHICS | S::COMPUTE_SHADER)
            .dst_access_mask(A::INDIRECT_COMMAND_READ | A::SHADER_READ)
    } else {
        vk::MemoryBarrier2::default()
            .src_stage_mask(S::ALL_COMMANDS | S::HOST)
            .src_access_mask(A::MEMORY_WRITE | A::MEMORY_READ | A::HOST_WRITE)
            .dst_stage_mask(S::COMPUTE_SHADER)
            .dst_access_mask(A::SHADER_READ | A::SHADER_WRITE)
    };
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(&[barrier]),
        )
    };
}

pub(super) fn record(
    m: &dyn TitleMemory,
    base: usize,
    frame: FrameGeneration,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    db: &EffectReadiness,
    selector: usize,
    args: &Arc<Row180Mode2Buffer>,
    grid: tile_mask_receipt::Grid,
) -> Result<()> {
    let constants = super::tile_pixel::capture(m, grid);
    let batch = match prepare(m, base, ctx, db, selector, args, grid) {
        Ok(b) => b,
        Err(e) => {
            super::job::log_once("material-inputs-incomplete", || {
                format!("MV-08 CS2705/6 omitted before dispatch {frame:?}: {e:#}")
            });
            return Ok(());
        }
    };
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(frame), "material frame changed");
        batch.initial.validate(rec)?;
        batch.reduce.validate(rec)?;
        if let Err(e) = batch
            .initial
            .ready(rec, base)
            .and_then(|_| tile_diffuse::require_reset(base, frame, &batch.diffuse))
        {
            super::job::log_once("material-producer-incomplete", || {
                format!("MV-08 material producer unavailable {frame:?}: {e:#}")
            });
            return Ok(());
        }
        dependency(rec, false);
        // Both immutable descriptor sets and grids have been validated.
        // MV-08 is outside all graphics scopes on this primary.
        tile_depth_stage::around_dispatch(
            rec,
            base,
            &batch.depth,
            batch.scratch.clone(),
            |rec| unsafe { batch.initial.encode(rec, base) },
        )?;
        unsafe { batch.reduce.encode(rec, base) }?;
        dependency(rec, true);
        (rec.retain)(batch.written.clone())?;
        tile_mask_receipt::publish(base, frame, args, grid, constants.clone(), &batch.written)?;
        super::job::log_once("material-dispatched", || {
            format!(
                "MV-08 CS2705 and CS2706 recorded {frame:?} indirect {:?}",
                args.binding()
            )
        });
        Ok(())
    })
}
