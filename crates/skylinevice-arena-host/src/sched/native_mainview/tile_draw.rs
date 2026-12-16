//! MV-14 row 234. A recorded indirect draw is never a full-pass receipt.
use super::{
    job::{log_once, services},
    services::with_job_recording,
    tile_descriptors::Packet,
    tile_graphics, tile_indirect, tile_plan, tile_targets, water_raster_access,
};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_reader_chokes::{self as chokes, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::{
    FrameGeneration,
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};

fn initialized(runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)]) -> bool {
    runs.iter().any(|&(m, n, l, k, state)| {
        m == 0 && l == 0 && n > 0 && k > 0 && state.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)
    })
}

enum Outcome {
    Recorded,
    Omitted(String),
}

#[derive(Default)]
struct Report {
    recorded: usize,
    omitted: std::collections::BTreeMap<String, Vec<(tile_plan::Draw, Option<u32>)>>,
}

impl Report {
    fn log(&self, first_group: u32, key: FrameGeneration, cmd: vk::CommandBuffer) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        for (cause, skipped) in &self.omitted {
            // Keep the process-wide log key small even if most recipes share a failure.
            let mut signature = DefaultHasher::new();
            cause.hash(&mut signature);
            for (d, ps) in skipped {
                (d.recipe, ps).hash(&mut signature);
            }
            log_once(format!("mv14-omit-{:x}", signature.finish()), || {
                let ids = skipped
                    .iter()
                    .map(|(d, ps)| {
                        let ps = ps.map_or_else(|| "?".into(), |n| n.to_string());
                        format!(
                            "t{}g{}v{}@{:08X}/r{}/PS{ps}",
                            d.tile, d.group, d.variant, d.site, d.recipe
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                format!(
                    "MV-14 row 234 omitted {} draws [{ids}] because {cause}",
                    skipped.len()
                )
            });
        }
        let count = self.recorded;
        let omitted: usize = self.omitted.values().map(Vec::len).sum();
        log_once(
            format!("mv14-recorded-{first_group}-{count}-{omitted}"),
            || {
                format!(
                    "MV-14 row 234 groups {first_group},1,2 recorded {count} indirect draws, omitted {omitted} on {key:?} {cmd:?}. No pass receipt"
                )
            },
        );
    }
}

// Prepare, retain and record each ready draw before selecting the next one.
// Only the identities and reasons for omissions survive the iteration.
fn visit<R>(
    draws: impl Iterator<Item = tile_plan::Draw>,
    mut select: impl FnMut(tile_plan::Draw) -> Result<(u32, R)>,
    verified: impl Fn(u32) -> bool,
    mut issue: impl FnMut(tile_plan::Draw, R) -> Result<Outcome>,
    report: &mut Report,
) -> Result<()> {
    for d in draws {
        let (ps, recipe) = match select(d) {
            Ok(pair) => pair,
            Err(e) => {
                report
                    .omitted
                    .entry(format!("recipe: {e:#}"))
                    .or_default()
                    .push((d, None));
                continue;
            }
        };
        let outcome = if verified(ps) {
            issue(d, recipe).with_context(|| format!("MV-14 {d:?} PS{ps}"))?
        } else {
            Outcome::Omitted("unverified light reader".into())
        };
        match outcome {
            Outcome::Recorded => report.recorded += 1,
            Outcome::Omitted(reason) => report
                .omitted
                .entry(reason)
                .or_default()
                .push((d, Some(ps))),
        }
    }
    Ok(())
}

pub(super) fn record(image: usize, key: FrameGeneration, ctx: &mut JobCtx<'_>) -> Result<()> {
    use crate::startup_effect_readiness::PassStages;
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "MV-14 title changed");
    let mut draws = tile_plan::plan(
        m.f32_at(m.global(0x0d79_ae88))?,
        m.f32_at(m.global(0x0d79_ae8c))?,
    )
    .peekable();
    let first_group = draws.peek().context("missing MV-14 plan")?.group;
    let args = tile_indirect::acquire(image, key);
    if args.is_ok() {
        super::tile_cache::warm(image, key, &m, draws.clone());
    }
    let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    let cmd = *ctx.segment().context("missing MV-14 segment")?;
    let mut shared = super::tile_descriptors::Shared::default();
    let mut report = Report::default();
    let record_start = std::time::Instant::now();
    let result = visit(
        draws,
        |d| {
            let recipe = tile_graphics::recipe(image, &m, d)?;
            let (_, pass) = recipe.pass().context("missing mounted MV-14 pass")?;
            let PassStages::Graphics {
                fragment: Some(pixel),
                ..
            } = &pass.stages
            else {
                bail!("missing MV-14 pixel stage");
            };
            ensure!(pixel.family == 1, "unexpected MV-14 pixel family {pixel:?}");
            Ok((pixel.ordinal, recipe))
        },
        super::tile_readers::verified,
        |d, recipe| {
            let args = match &args {
                Ok(args) => args,
                Err(e) => return Ok(Outcome::Omitted(format!("arguments: {e:#}"))),
            };
            let selection = tile_graphics::Selection::new(args, d, recipe)?;
            let inputs = services(ctx)
                .context("missing MV-14 tables")
                .and_then(|(binds, _)| {
                    selection.prepare_shared(image, key, &binds.tables, &mut shared)
                });
            let prepared = match inputs {
                Ok(value) => value,
                Err(e) => return Ok(Outcome::Omitted(format!("inputs: {e:#}"))),
            };
            let targets = tile_targets::acquire(image, &m)?;
            let packet = match prepared.write_shared(&device, targets, &mut shared) {
                Ok(packet) => packet,
                Err(e) => return Ok(Outcome::Omitted(format!("packet: {e:#}"))),
            };
            draw(image, cmd, args, selection.command, Arc::new(packet))?;
            Ok(Outcome::Recorded)
        },
        &mut report,
    );
    static FIRST_BATCH: std::sync::Once = std::sync::Once::new();
    FIRST_BATCH.call_once(|| eprintln!("MV-14 first draw batch including pipeline preparation {:?} recorded={}", record_start.elapsed(), report.recorded));
    report.log(first_group, key, cmd);
    result
}

fn draw(
    image: usize,
    cmd: vk::CommandBuffer,
    args: &tile_indirect::Arguments,
    indirect: vk::DescriptorBufferInfo,
    packet: Arc<Packet>,
) -> Result<()> {
    let t = &packet.targets;
    let NativeBinding::Image {
        image: z,
        view,
        format,
        dimensions,
        lease,
        extent: size,
        ..
    } = &t.depth
    else {
        bail!("MV-14 depth buffer")
    };
    // The F11 projection was checked against the matching full-resolution
    // colour mip by Prepared::write_shared. Range 80 has no separate scissor update.
    let extent = vk::Extent2D {
        width: size.width,
        height: size.height,
    };
    let (vp, scissor) = crate::startup_reader_pipelines::rectangles(
        [0., 0., size.width as f32, size.height as f32, 0., 1.],
        [
            0,
            0,
            i32::try_from(size.width)?,
            i32::try_from(size.height)?,
        ],
        extent,
    )?;
    let depth = vk::RenderingAttachmentInfo::default()
        .image_view(*view)
        .image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::NONE);
    let stencil = matches!(
        *format,
        vk::Format::D16_UNORM_S8_UINT
            | vk::Format::D24_UNORM_S8_UINT
            | vk::Format::D32_SFLOAT_S8_UINT
    );
    let targets: Vec<_> = std::iter::once(&t.colour)
        .chain(t.secondary.iter())
        .chain([&t.depth])
        .cloned()
        .collect();
    with_job_recording(&mut |rec| {
        ensure!(
            rec.command == cmd && rec.dynamic_rendering,
            "MV-14 segment changed"
        );
        args.retain(rec)?;
        (rec.retain)(packet.clone())?;
        let mut colors = Vec::new();
        for (i, target) in targets.iter().enumerate() {
            let NativeBinding::Image {
                image: handle,
                view,
                ..
            } = target
            else {
                bail!("MV-14 attachment {i} is a buffer")
            };
            ensure!(
                !targets[..i]
                    .iter()
                    .any(|prev| matches!(prev,NativeBinding::Image{image,..} if image==handle)),
                "MV-14 duplicate attachment {handle:?}"
            );
            chokes::drain_first_init_of(rec, image, *handle)?;
            ensure!(
                initialized(&chokes::tracked_runs(image, *handle)?),
                "MV-14 LOAD without initialized base subresource {handle:?}"
            );
            if handle != z {
                colors.push(
                    vk::RenderingAttachmentInfo::default()
                        .image_view(*view)
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE),
                );
            }
        }
        water_raster_access::prepare_tiled(
            rec,
            image,
            &packet.inputs,
            &packet.plan,
            &targets,
            indirect,
            &packet.lights,
        )?;
        for target in &targets[..colors.len()] {
            chokes::begin_color_image_attachment(rec, image, target)?;
        }
        chokes::apply_image_access(
            rec,
            image,
            *z,
            *format,
            Some(*dimensions),
            None,
            Want::State(AccessState {
                layout: vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
                stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
            }),
            lease,
        )?;
        let rendering = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: Default::default(),
                extent,
            })
            .layer_count(1)
            .color_attachments(&colors)
            .depth_attachment(&depth);
        let rendering = if stencil {
            rendering.stencil_attachment(&depth)
        } else {
            rendering
        };
        let d = rec.device;
        let layout = packet.pipeline.layouts.pipeline_layout;
        // SAFETY: all views, sets and uploads live with the retained packet.
        // The indirect owner and 16-byte command range were checked above.
        unsafe {
            d.cmd_begin_rendering(cmd, &rendering);
            d.cmd_bind_pipeline(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                packet.pipeline.pipeline,
            );
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                layout,
                0,
                &[packet.sets.set],
                &[],
            );
            d.cmd_set_viewport(cmd, 0, &[vp]);
            d.cmd_set_scissor(cmd, 0, &[scissor]);
            for (stage, offset, bytes) in &packet.push {
                d.cmd_push_constants(cmd, layout, *stage, *offset, bytes);
            }
            d.cmd_draw_indirect(cmd, indirect.buffer, indirect.offset, 1, 16);
            d.cmd_end_rendering(cmd);
        }
        if crate::native_post::rsf_evidence::enabled() {
            for target in targets.iter() {
                if let NativeBinding::Image { image, view, .. } = target && image != z {
                    crate::native_post::rsf_evidence::attachment(
                        rec.key, cmd, *image, *view, scissor, "MV-14 tile indirect",
                    );
                }
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn city87_both_gates_issue_verified_pairs_in_engine_order() -> Result<()> {
        let rows = super::super::tile_readers::CENSUS;
        let mut recipes = std::collections::BTreeMap::new();
        for line in rows.lines().skip(1) {
            let fields: Vec<_> = line.split('\t').collect();
            let group = match fields[0] {
                "tiled_lighting_standard" => 0u32,
                "tiled_lighting_wetness" => 1,
                "tiled_lighting_underwater" => 2,
                "tiled_lighting_global_glints" => 3,
                effect => bail!("unknown census effect {effect}"),
            };
            let recipe = 30 * (2 * group + fields[1].parse::<u32>()?) + fields[2].parse::<u32>()?;
            let pair = (fields[4].parse::<u32>()?, fields[5] == "validated");
            assert!(recipes.insert(recipe, pair).is_none());
        }
        assert_eq!(recipes.len(), 240);
        for (x, count) in [(1., 145), (0., 143)] {
            let mut report = Report::default();
            let mut issued = Vec::new();
            visit(
                tile_plan::plan(x, 0.),
                |d| Ok((recipes[&d.recipe].0, ())),
                super::super::tile_readers::verified,
                |d, ()| {
                    issued.push(d);
                    Ok(Outcome::Recorded)
                },
                &mut report,
            )?;
            let expected: Vec<_> = tile_plan::plan(x, 0.)
                .filter(|d| recipes[&d.recipe].1)
                .collect();
            assert_eq!(issued, expected);
            assert_eq!(report.recorded, count);
            assert_eq!(report.omitted["unverified light reader"].len(), 180 - count);
        }
        Ok(())
    }

    #[test]
    fn omissions_preserve_sibling_order_and_fatal_errors_stop_recording() {
        let mut report = Report::default();
        let mut attempted = Vec::new();
        let result = visit(
            tile_plan::plan(1., 0.),
            |d| {
                ensure!(d.recipe != 0, "missing");
                Ok((1000 + d.recipe, ()))
            },
            |ps| ps != 1060,
            |d, ()| {
                attempted.push(d.recipe);
                match d.recipe {
                    30 | 120 => Ok(Outcome::Omitted("missing input".into())),
                    150 => bail!("command failed"),
                    _ => Ok(Outcome::Recorded),
                }
            },
            &mut report,
        );
        assert!(format!("{:#}", result.unwrap_err()).contains("command failed"));
        assert_eq!(attempted, [30, 90, 120, 150]);
        assert_eq!(report.recorded, 1);
        assert_eq!(report.omitted["recipe: missing"][0].1, None);
        assert_eq!(report.omitted["unverified light reader"][0].1, Some(1060));
        let omitted: Vec<_> = report.omitted["missing input"]
            .iter()
            .map(|(d, ps)| (d.recipe, *ps))
            .collect();
        assert_eq!(omitted, [(30, Some(1030)), (120, Some(1120))]);
    }

    #[test]
    fn load_needs_the_base_mip_and_layer() {
        let state = Some(vk::ImageLayout::GENERAL);
        assert!(!initialized(&[
            (1, 1, 0, 1, state),
            (0, 1, 1, 1, state),
            (0, 1, 0, 1, None),
            (0, 1, 0, 1, Some(vk::ImageLayout::UNDEFINED))
        ]));
        assert!(initialized(&[(0, 2, 0, 4, state)]));
    }
}
