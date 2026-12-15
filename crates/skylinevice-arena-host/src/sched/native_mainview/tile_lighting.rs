//! Audit the incoming light batch before attempting any GPU work. A recipe
//! hit does not prove that MV-08 wrote the indirect buffer this frame.
use super::{tile_plan, tile_targets};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_deferred_cpu_recipes::deferred_recipe,
    startup_deferred_declarations::DeferredEffect::*,
    startup_effect_readiness::PassStages,
    startup_row180_mode2_buffers::acquire_tiled_arguments,
};
use anyhow::{Context, Result, ensure};
use std::sync::OnceLock;

pub(super) fn observe(image: usize, frame: Option<sv_frame::FrameGeneration>) {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var("SKYLINEVICE_DIAG_RSF_INPUTS").as_deref() == Ok("1"))
    {
        return;
    }
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| match inspect(image, frame) {
        Ok(line) => eprintln!("MV-14 tiled input audit {line}"),
        Err(err) => eprintln!("MV-14 tiled input audit unavailable {err:#}"),
    });
}

fn inspect(image: usize, frame: Option<sv_frame::FrameGeneration>) -> Result<String> {
    let mem = ImageMemory::live()?;
    ensure!(mem.global(0) == image + PE_BIAS, "wrong title image");
    let targets = match tile_targets::acquire(image, &mem) {
        Ok(t) => format!(
            "colour={:?} secondary={:?} depth={:?}",
            t.colour, t.secondary, t.depth
        ),
        Err(err) => format!("targets={err:#}"),
    };
    let args = match acquire_tiled_arguments(image) {
        Ok(b) => format!(
            "argument_bytes={} writer={:?}",
            b.binding().range,
            frame
                .context("no recording")
                .and_then(|f| super::tile_mask_receipt::require(image, f, &b))
        ),
        Err(err) => format!("arguments={err:#}"),
    };
    let x = mem.f32_at(mem.global(0x0d79_ae88))?;
    let y = mem.f32_at(mem.global(0x0d79_ae8c))?;
    let mut resolved = [0; 4];
    let mut planned = [0; 4];
    let mut first: [Option<String>; 4] = Default::default();
    for d in tile_plan::plan(x, y) {
        let g = d.group as usize;
        planned[g] += 1;
        let check = (|| -> Result<()> {
            let selector = mem.u8_at(mem.global(0x0b9a_aaf5) + 2 * g + d.variant as usize)?;
            let r = deferred_recipe(image, mem.global(0x0b9a_aed8) + 8 * d.recipe as usize)?
                .context("missing recipe")?;
            ensure!(
                r.kind
                    == [
                        TiledStandard,
                        TiledWetness,
                        TiledUnderwater,
                        TiledGlobalGlints
                    ][g]
                    && r.selector == Some(selector)
                    && r.variation == d.tile as usize,
                "unexpected {:?} selector {:?} (expected {selector}) variation {}",
                r.kind,
                r.selector,
                r.variation
            );
            let (_, p) = r.pass().context("missing mounted pass")?;
            ensure!(
                matches!(
                    p.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ),
                "missing graphics stages"
            );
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
        "gate={x},{y} {targets} {args} planned={planned:?} recipes={resolved:?} first_errors={first:?}"
    ))
}
