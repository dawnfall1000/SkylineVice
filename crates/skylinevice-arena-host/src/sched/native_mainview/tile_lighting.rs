//! Audit the incoming light batch before attempting any GPU work. A recipe
//! hit does not prove that MV-08 wrote the indirect buffer this frame.
use super::{tile_graphics, tile_indirect, tile_plan, tile_targets};
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use anyhow::{Context, Result, ensure};
use std::sync::OnceLock;

pub(super) fn observe(
    image: usize,
    frame: Option<sv_frame::FrameGeneration>,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var("SKYLINEVICE_DIAG_RSF_INPUTS").as_deref() == Ok("1"))
    {
        return;
    }
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| match inspect(image, frame, ctx) {
        Ok(line) => eprintln!("MV-14 tiled input audit {line}"),
        Err(err) => eprintln!("MV-14 tiled input audit unavailable {err:#}"),
    });
}

impl tile_targets::Targets {
    pub(super) fn vertex_constants(&self, mem: &dyn TitleMemory) -> Result<[u8; 0x40]> {
        let crate::startup_reader_chokes::NativeBinding::Image { extent, .. } = &self.colour else {
            anyhow::bail!("MV-14 missing colour image")
        };
        super::tile_common::project_vertex(
            mem,
            mem.global(0x0b9a_ae60),
            [extent.width, extent.height],
        )
    }
}

fn inspect(
    image: usize,
    frame: Option<sv_frame::FrameGeneration>,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Result<String> {
    let mem = ImageMemory::live()?;
    ensure!(mem.global(0) == image + PE_BIAS, "wrong title image");
    let targets = match tile_targets::acquire(image, &mem) {
        Ok(t) => {
            let vertex = t.vertex_constants(&mem).map(|data| {
                data.chunks_exact(4)
                    .take(3)
                    .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                    .collect::<Vec<_>>()
            });
            format!(
                "colour={:?} secondary={:?} depth={:?} VS6348={vertex:x?}",
                t.colour, t.secondary, t.depth
            )
        }
        Err(err) => format!("targets={err:#}"),
    };
    let arguments = frame
        .context("no recording")
        .and_then(|f| tile_indirect::acquire(image, f));
    let args = match &arguments {
        Ok(a) => match a.constants.as_ref() {
            Ok(data) => format!(
                "MV-08 indirect producer ready grid={:?} F11={} bytes",
                a.grid(),
                data.len()
            ),
            Err(e) => format!(
                "MV-08 indirect producer ready grid={:?} F11 unavailable {e:#}",
                a.grid()
            ),
        },
        Err(e) => format!("arguments={e:#}"),
    };
    let mut indirect = 0;
    let mut lights = String::from("PS6175 unselected");
    let x = mem.f32_at(mem.global(0x0d79_ae88))?;
    let y = mem.f32_at(mem.global(0x0d79_ae8c))?;
    let mut resolved = [0; 4];
    let mut planned = [0; 4];
    let mut first: [Option<String>; 4] = Default::default();
    for d in tile_plan::plan(x, y) {
        let g = d.group as usize;
        planned[g] += 1;
        let check = (|| -> Result<()> {
            let recipe = tile_graphics::recipe(image, &mem, d)?;
            if d.recipe == 0 && arguments.is_err() {
                lights = match frame
                    .context("no recording")
                    .and_then(|f| tile_graphics::light_inputs(&recipe, f))
                    .and_then(|inputs| {
                        let (_, features) = crate::vk_device::try_shader_device()
                            .context("missing lighting device")?;
                        let arrays = super::tile_descriptors::light_views(
                            &inputs,
                            features.null_descriptor(),
                        )?;
                        Ok((inputs, arrays[0].len()))
                    }) {
                    Ok((inputs, capacity)) => format!(
                        "PS6175 rows={} textures={} array_capacity={capacity}",
                        inputs.records.len() / 512,
                        inputs.textures.len()
                    ),
                    Err(e) => format!("PS6175 inputs={e:#}"),
                };
            }
            if let Ok(args) = &arguments {
                let selection = tile_graphics::Selection::new(args, d, recipe)?;
                if d.recipe == 0 {
                    let inputs = super::job::services(ctx)
                        .context("missing MV-14 graphics tables")
                        .and_then(|(binds, _)| {
                            selection.prepare_lights(
                                image,
                                frame.context("missing recording")?,
                                &binds.tables,
                            )
                        });
                    lights = match inputs {
                        Ok(p) => p.summary(),
                        Err(e) => format!("PS6175 inputs={e:#}"),
                    };
                }
                ensure!(
                    selection.command.range == 16,
                    "invalid tiled indirect command"
                );
                indirect += 1;
            }
            Ok(())
        })();
        match check {
            Ok(()) => resolved[g] += 1,
            Err(err) => {
                first[g].get_or_insert_with(|| format!("{d:?} {err:#}"));
            }
        }
    }
    Ok(format!(
        "gate={x},{y} {targets} {args} {lights} planned={planned:?} recipes={resolved:?} indirect={indirect} first_errors={first:?}"
    ))
}
