//! Row 180's SR denoise upscale recipe bank. CPU metadata only: no retail
//! configuration, layout, pass-pair, BVH or command record is published.
use super::startup_row180_passtables::{
    selected_pass, skylinevice_row180_passtables_is_config, skylinevice_row180_passtables_is_effect,
};
use super::startup_row180_recipe_effects::skylinevice_row180_recipe_effect_guard;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

const SHIFT: usize = 0x10000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SrTraceVariant {
    Base,
    Bvh8,
}

impl SrTraceVariant {
    fn name(self) -> &'static str {
        match self {
            Self::Base => "sr_tracing",
            Self::Bvh8 => "sr_tracing_bvh8",
        }
    }
}

/// The trace owner supplies the selected variant and the stock variation at
/// its own engine cut. This only leases the immutable FXDB recipe; it does not
/// acquire scene geometry, bind a TLAS, or record a dispatch.
pub(crate) fn trace_recipe(
    variant: SrTraceVariant,
    selector: u8,
    variation: usize,
) -> Result<(
    Arc<crate::sched::effect_services::FullEffectCatalog>,
    usize,
    usize,
)> {
    let full = crate::sched::effect_services::full_effects()?;
    let (effect, pass) = trace_row(full.effect_catalogs()[1], variant, selector, variation)?;
    Ok((full, effect, pass))
}

// The current generic reflection decoder rejects a direct resource kind in
// SR tracing. Use the checked mounted table and raw program spans; do not
// present generic graphics/compute readiness to the RT shader transformer.
fn trace_row(
    catalog: &crate::startup_effect_db::EffectCatalog,
    variant: SrTraceVariant,
    selector: u8,
    variation: usize,
) -> Result<(usize, usize)> {
    let name = variant.name();
    let effect = catalog.effect(name).context("missing SR tracing effect")?;
    let (ordinal, _) = catalog
        .effect_by_hash(name_hash(name.as_bytes()))
        .context("missing SR tracing ordinal")?;
    let word = catalog.bytes()[effect.techniques.clone()]
        .chunks_exact(4)
        .nth(selector.into())
        .context("invalid SR tracing selector")?;
    let word = u32::from_le_bytes(word.try_into()?);
    let suffix = catalog.bytes()[effect.technique_names.clone()]
        .get((word & 0x7fff) as usize..)
        .context("bad SR technique name offset")?;
    let end = suffix
        .iter()
        .position(|&b| b == 0)
        .context("unterminated SR technique name")?;
    ensure!(
        name_hash(&suffix[..end]) == 0x7E20_4E39,
        "unexpected SR tracing technique"
    );
    let pass = ((word >> 15) & 0x1ff) as usize + variation.min(255);
    ensure!(
        variation < (word >> 24) as usize && pass < effect.passes.len() / 24,
        "invalid SR tracing variation"
    );
    Ok((ordinal, pass))
}
const SELECTOR: usize = 0x0B3F465A;
const CONFIG_FIRST: usize = 0x0B3F4720;
static CALLS: std::sync::LazyLock<[usize; 8]> =
    std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180RecipeEffectsRecipesSite14") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite15") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite16") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite17") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite18") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite19") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite20") as _), (sv_core::sym!("Row180RecipeEffectsRecipesSite21") as _),
]);

#[derive(Debug, Hash, Eq, PartialEq)]
pub(crate) struct SrConfiguration {
    pub vertex: StageId,
    pub fragment: Option<StageId>,
    pub color_state: u16,
    pub depth_state: u16,
    pub raster_state: u8,
    pub depth_format: u8,
}

#[derive(Clone)]
pub(crate) struct SrRecipe {
    pub readiness: Arc<EffectReadiness>,
    pub effect: usize,
    pub pass: usize,
    pub selector: u8,
    pub configuration: Arc<SrConfiguration>,
}

#[derive(Default)]
struct Bank {
    configurations: HashSet<Arc<SrConfiguration>>,
    rows: [Option<SrRecipe>; 8],
}

impl Bank {
    fn publish(&mut self, variation: usize, mut row: SrRecipe) -> Result<()> {
        if let Some(old) = &self.rows[variation] {
            ensure!(
                Arc::ptr_eq(&old.readiness, &row.readiness)
                    && old.effect == row.effect
                    && old.pass == row.pass
                    && old.selector == row.selector
                    && old.configuration == row.configuration,
                "conflicting SR recipe publication"
            );
            return Ok(());
        }
        if let Some(existing) = self.configurations.get(&row.configuration) {
            row.configuration = Arc::clone(existing);
        } else {
            self.configurations.insert(Arc::clone(&row.configuration));
        }
        self.rows[variation] = Some(row);
        Ok(())
    }
}

// The engine's eight rows are immutable for the title image lifetime. Readiness
// owns the stage and pass storage. A recorder must retain its per-frame images,
// acceleration structure and bindings independently through GPU completion.
static BANKS: LazyLock<Mutex<HashMap<usize, Bank>>> = LazyLock::new(Default::default);

pub(crate) fn denoise_upscale_recipe(
    image: usize,
    selector: u8,
    variation: usize,
) -> Option<SrRecipe> {
    let banks = BANKS.lock().ok()?;
    let bank = banks.get(&image)?;
    // Do not admit a reader during partial construction of the startup bank.
    if bank.rows.iter().any(Option::is_none) {
        return None;
    }
    let row = bank.rows.get(variation)?.as_ref()?;
    (row.selector == selector).then(|| row.clone())
}

fn configuration(row: &PassStages, raw: &[u8; 32]) -> Result<SrConfiguration> {
    ensure!(
        raw[8..16] == [0; 8],
        "SR upscale does not supply an optional layout"
    );
    ensure!(
        raw[21..31] == [0, 4, 0, 0, 0, 0, 0, 0, 0, 0] && matches!(raw[31], 0x37 | 0x76),
        "unexpected SR upscale state tokens or formats"
    );
    let PassStages::Graphics {
        vertex, fragment, ..
    } = row
    else {
        anyhow::bail!("SR upscale needs a graphics pass");
    };
    Ok(SrConfiguration {
        vertex: *vertex,
        fragment: *fragment,
        color_state: u16::from_le_bytes([raw[16], raw[17]]),
        depth_state: u16::from_le_bytes([raw[18], raw[19]]),
        raster_state: raw[20],
        depth_format: raw[31],
    })
}

fn resolve_recipe(
    image: usize,
    effect: usize,
    selector: u8,
    variation: usize,
    raw: &[u8; 32],
) -> Result<SrRecipe> {
    let (readiness, ordinal, pass) = selected_pass(image, effect, selector.into(), variation)
        .context("missing admitted SR pass row")?;
    let entry = readiness
        .effect("sr_denoising")
        .context("missing SR denoising effect")?;
    let technique = entry
        .techniques
        .get(usize::from(selector))
        .context("invalid SR selector")?;
    ensure!(
        entry.ordinal == ordinal
            && name_hash(&readiness.catalog().bytes()[technique.name.clone()]) == 0xC849_FE51,
        "SR effect or upscale technique changed"
    );
    let row = entry.passes.get(pass).context("invalid SR pass ordinal")?;
    ensure!(
        usize::from_le_bytes(raw[..8].try_into()?) == std::ptr::from_ref(row).addr(),
        "SR pass does not match the selected table row"
    );
    let configuration = Arc::new(configuration(&row.stages, raw)?);
    Ok(SrRecipe {
        readiness,
        effect: ordinal,
        pass,
        selector,
        configuration,
    })
}

/// Checked call-site ABI: 0 = unrelated/stock, 1 = admitted native publication,
/// 2 = owned failure. The success shim resumes stock CPU code with RAX=0 so
/// the unported guest configuration slots never see a native Rust pointer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_sr_recipe(
    image: usize,
    key: *const u8,
    effect: usize,
    ret: usize,
) -> u32 {
    if skylinevice_row180_passtables_is_effect(image, effect) == 0 {
        return if skylinevice_row180_recipe_effect_guard(image, effect) != 0 {
            2
        } else {
            0
        };
    }
    let result = std::panic::catch_unwind(|| -> Result<()> {
        let va = ret
            .checked_sub(image)
            .and_then(|rva| rva.checked_sub(SHIFT + 5));
        let variation = CALLS
            .iter()
            .position(|&call| Some(call) == va)
            .context("unexpected SR recipe return")?;
        ensure!(!key.is_null(), "missing SR configuration key");
        // Both memory operands come from byte-checked original engine code.
        let selector_addr = image
            .checked_add(SHIFT + SELECTOR)
            .context("invalid image base")?;
        let destination = image
            .checked_add(SHIFT + CONFIG_FIRST + variation * 8)
            .context("invalid SR slot base")?;
        ensure!(
            unsafe { (destination as *const usize).read() } == 0,
            "refusing to overwrite an existing retail SR configuration"
        );
        let selector = unsafe { (selector_addr as *const u8).read() };
        let raw = unsafe { key.cast::<[u8; 32]>().read_unaligned() };
        let row = resolve_recipe(image, effect, selector, variation, &raw)?;
        BANKS
            .lock()
            .map_err(|_| anyhow::anyhow!("SR bank poisoned"))?
            .entry(image)
            .or_default()
            .publish(variation, row)
    });
    match result {
        Ok(Ok(())) => 1,
        Ok(Err(err)) => {
            eprintln!("SkylineVice SR denoise upscale recipe refused: {err:#}");
            2
        }
        Err(_) => 2,
    }
}

/// `06334519`, before either effect-table dereference. The RT/render owner
/// must lower the bind AND its downstream draw together; a recipe is not a GPU
/// receipt. Keep the focus on this exact branch rather than replaying stock.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_sr_denoise_upscale_frame_gate(
    image: usize,
    context: usize,
    selector: u32,
    variation: usize,
    stock_effect: usize,
    stock_config: usize,
) -> u32 {
    let owns = BANKS
        .lock()
        .map_or(true, |banks| banks.contains_key(&image));
    // The existing SR guard also guards other pass-table-owned configs.
    if !owns {
        return skylinevice_row180_passtables_is_config(image, stock_config);
    }
    let recipe = u8::try_from(selector)
        .ok()
        .and_then(|s| denoise_upscale_recipe(image, s, variation));
    eprintln!(
        "SkylineVice SR denoise upscale frame bind pending native recorder: ctx={context:#x} selector={selector:#x} variation={variation} recipe={} guest_effect={stock_effect:#x} guest_config={stock_config:#x}",
        recipe.is_some()
    );
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn mounted_recipe_bank() -> Result<()> {
        let Some(path) = sv_core::dump::shaders_rpf_for_test() else { return Ok(()) };
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(
            Arc::clone(&db),
            false,
            "sr_denoising",
        )?);
        let entry = ready.effect("sr_denoising").unwrap();
        assert_eq!(
            name_hash(&db.bytes()[entry.techniques[1].name.clone()]),
            0xC849_FE51
        );
        let image = 0xABCD;
        let mut raw = [0u8; 32];
        raw[22] = 4;
        raw[31] = 0x37;
        for variation in 0..8 {
            let row = entry.pass(1, variation).unwrap();
            assert_eq!(row.ordinal, 27 + variation);
            let config = Arc::new(configuration(&row.stages, &raw)?);
            let recipe = SrRecipe {
                readiness: Arc::clone(&ready),
                effect: entry.ordinal,
                pass: row.ordinal,
                selector: 1,
                configuration: config,
            };
            let mut banks = BANKS.lock().unwrap();
            let bank = banks.entry(image).or_default();
            bank.publish(variation, recipe.clone())?;
            bank.publish(variation, recipe)?;
            if variation == 0 {
                assert!(bank.rows[1].is_none());
            }
        }
        assert!(denoise_upscale_recipe(image + 1, 1, 0).is_none());
        assert!(denoise_upscale_recipe(image, 0, 0).is_none());
        assert!(denoise_upscale_recipe(image, 1, 8).is_none());
        assert_eq!(denoise_upscale_recipe(image, 1, 7).unwrap().pass, 34);
        raw[8] = 1;
        assert!(configuration(&entry.pass(1, 0).unwrap().stages, &raw).is_err());
        BANKS.lock().unwrap().remove(&image);
        for (variant, ordinal) in [(SrTraceVariant::Base, 753), (SrTraceVariant::Bvh8, 754)] {
            let (effect, first) = trace_row(&db, variant, 0, 0)?;
            assert_eq!(effect, ordinal);
            assert!(trace_row(&db, variant, 0, 256).is_err());
            eprintln!("{}: first trace pass {first}", variant.name());
        }
        for (name, ordinal) in [
            ("sr_tracing", 753),
            ("sr_tracing_bvh8", 754),
            ("sr_denoising", 755),
        ] {
            let effect = db.effect(name).unwrap();
            let mut counts = [0; 2];
            for (family, indices) in effect.family_indices.iter().enumerate() {
                for &id in indices {
                    let stage = &db.stages[family][id as usize];
                    let Some(program) = &stage.program else {
                        continue;
                    };
                    let mut first = true;
                    for (i, pair) in db.bytes()[program.code.clone()]
                        .windows(8)
                        .step_by(4)
                        .enumerate()
                    {
                        let word = u32::from_le_bytes(pair[..4].try_into().unwrap());
                        let op = ((word >> 18) & 0x7f) | ((word & 1) << 7);
                        if word >> 26 == 0x3c && matches!(op, 0xe6 | 0xe7) {
                            counts[(op - 0xe6) as usize] += 1;
                            if first {
                                let next = u32::from_le_bytes(pair[4..].try_into().unwrap());
                                eprintln!(
                                    "{name} family={family} stage={id} code+{:#x}: {word:08x} {next:08x} MIMG op={op:x}",
                                    i * 4
                                );
                                first = false;
                            }
                        }
                    }
                }
            }
            eprintln!("{name} #{ordinal}: aligned MIMG BVH opcode candidates {counts:?}");
        }
        Ok(())
    }
}
