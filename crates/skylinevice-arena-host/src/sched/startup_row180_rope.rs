//! Rope and cable CPU recipes selected by the retail ld technique group.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::{EffectCatalog, name_hash};
use crate::startup_effect_readiness::StageId;
use anyhow::{Context, Result, ensure};
use std::sync::Mutex;

const PE_SHIFT: usize = 0x10000;
static LD_GROUP: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180RopeLdGroup0A918C20"));
static GROUP_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_RetailTechniqueGroupCount"));
static GROUP_ROWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_RetailTechniqueGroupRows"));
const TECHNIQUE_SLOTS: usize = 20;
const MAX_GROUPS: usize = 155;
const EXTENDED_PRIMITIVE_SLOTS: u32 = 0x000b_00b0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Topology {
    Triangles = 4,
    Extended = 0x20,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PipelineState {
    color: u16,
    depth: u16,
    raster: u8,
}

#[derive(PartialEq, Eq)]
struct Recipe {
    pass: usize,
    vertex: StageId,
    fragment: StageId,
    topology: Topology,
    state: PipelineState,
    attachment_formats: [u8; 9],
    attachment_flags: u8,
}

#[derive(PartialEq, Eq)]
struct Declaration {
    image: usize,
    mounted_ordinal: usize,
    group: u8,
    recipes: Vec<Recipe>,
}

/// The temporary retail arrays die at 0642EAC4 and 0642ED9E. The resulting
/// CPU keys belong to the same mounted catalog generation as their stages.
#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Declaration>; 2]>);

fn stage_id(
    catalog: &EffectCatalog,
    ordinal: usize,
    family: usize,
    selector: u8,
) -> Result<StageId> {
    let local = usize::from(selector)
        .checked_sub(1)
        .context("null graphics selector")?;
    let index = *catalog.effects[ordinal].family_indices[family]
        .get(local)
        .context("rope/cable stage selector outside mounted effect")?;
    let stage = &catalog.stages[family][index as usize];
    let program = stage
        .program
        .as_ref()
        .context("missing rope/cable graphics program")?;
    ensure!(
        (family, program.binary_type) == (0, 2) || (family, program.binary_type) == (1, 1),
        "unhandled rope/cable graphics stage type"
    );
    if family == 0 {
        // 08505D3C copies these bytes to stage+0x30. 0854128B..131A uses
        // bit 52 of stage+0x38 to skip automatic vertex declaration creation.
        // The selected ld programs take this branch and pass a null layout.
        let flags = &catalog.bytes()[stage.metadata.start + 8..stage.metadata.start + 16];
        ensure!(
            le_u64(flags) & (1 << 52) != 0,
            "rope/cable pass needs automatic vertex declaration"
        );
    }
    Ok(StageId {
        family: family as u8,
        ordinal: index,
    })
}

fn le_u64(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes.try_into().expect("checked eight-byte FXDB span"))
}

fn recipes(
    catalog: &EffectCatalog,
    ordinal: usize,
    group: [u32; TECHNIQUE_SLOTS],
    states: &[PipelineState],
    formats: [u8; 9],
    attachment_flags: u8,
) -> Result<Vec<Recipe>> {
    let effect = &catalog.effects[ordinal];
    let bytes = catalog.bytes();
    let technique_rows = bytes[effect.techniques.clone()].chunks_exact(4);
    let mut keys = Vec::with_capacity(technique_rows.len());
    for row in technique_rows {
        let word = u32::from_le_bytes(row.try_into()?);
        let names = &bytes[effect.technique_names.clone()];
        let start = (word & 0x7fff) as usize;
        let name = names[start..]
            .split(|&byte| byte == 0)
            .next()
            .expect("validated FXDB name");
        keys.push((name_hash(name), word));
    }
    let mut expanded = Vec::new();
    for (slot, hash) in group.into_iter().enumerate() {
        let Some((_, word)) = keys.iter().find(|(key, _)| *key == hash) else {
            continue; // Stock materialized selector is 0xff.
        };
        let start = ((word >> 15) & 0x1ff) as usize;
        let count = (word >> 24) as usize;
        let topology = if EXTENDED_PRIMITIVE_SLOTS & (1 << slot) == 0 {
            Topology::Triangles
        } else {
            Topology::Extended
        };
        for pass in start..start + count {
            let offset = effect.passes.start + 24 * pass;
            let row = &bytes[offset..offset + 24];
            if row[5] != 0 {
                // 0851F946 clears the graphics pass slot for compute variations.
                continue;
            }
            ensure!(
                row[2..5] == [0; 3],
                "rope/cable pass needs extra graphics stages"
            );
            ensure!(
                row[10] & 7 == 0,
                "rope/cable pass needs effect-local fixed-state remapping"
            );
            let vertex = stage_id(catalog, ordinal, 0, row[0])?;
            let fragment = stage_id(catalog, ordinal, 1, row[1])?;
            let identity = (pass, topology, vertex, fragment);
            if !expanded.contains(&identity) {
                expanded.push(identity);
            }
        }
    }
    // The interner iterates pass rows, then the state array within the live
    // single attachment row. No draw or host shader compilation occurs here.
    Ok(expanded
        .into_iter()
        .flat_map(|(pass, topology, vertex, fragment)| {
            states.iter().copied().map(move |state| Recipe {
                pass,
                vertex,
                fragment,
                topology,
                state,
                attachment_formats: formats,
                attachment_flags,
            })
        })
        .collect())
}

/// 0 re-enters the required stock lookup, 1 retained the CPU configuration
/// keys, and 2 diagnoses an unmet prerequisite.
///
/// # Safety
/// The checked call window passes the mapped PE base, original site and live
/// temporary state and attachment allocations. The rope site also passes
/// its actual latched group from R14. The title still owns both allocations.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_rope(
    image: *const u8,
    site: u32,
    latched_group: u32,
    state: *const u8,
    attachment: *const u8,
) -> u32 {
    effect_bridge_result("row 180 rope/cable declaration", || {
        let (index, effect, expected_ordinal, state_count) = match site {
            value if value == (sv_core::sym!("Row180RopeRow180RopeAnchor1")) as u32 => {
                (0, "rope_standard", 314, 1)
            }
            value if value == (sv_core::sym!("Row180RopeRow180RopeAnchor3")) as u32 => {
                (1, "cable", 15, 2)
            }
            _ => anyhow::bail!("unknown rope/cable lookup site {site:#x}"),
        };
        ensure!(
            !image.is_null() && !state.is_null() && !attachment.is_null(),
            "missing original rope/cable inputs"
        );
        let full = full_effects()?;
        if !full.contains_effect(effect) {
            return Ok(0);
        }
        let catalog = full.effect_catalogs()[1];
        let (ordinal, _) = catalog
            .effect_by_hash(name_hash(effect.as_bytes()))
            .context("rope/cable declaration outside mode-one FXDB")?;
        ensure!(
            ordinal == expected_ordinal,
            "rope/cable declaration order changed"
        );
        let group = if index == 0 {
            u8::try_from(latched_group)?
        } else {
            unsafe { image.add(*LD_GROUP + PE_SHIFT).read() }
        };
        let count = unsafe {
            image
                .add(*GROUP_COUNT + PE_SHIFT)
                .cast::<u32>()
                .read_unaligned()
        } as usize;
        ensure!(
            count <= MAX_GROUPS && usize::from(group) < count,
            "ld technique row was not registered (group {group}, count {count})"
        );
        let row = unsafe { image.add(*GROUP_ROWS + PE_SHIFT + usize::from(group) * 80) };
        let keys =
            std::array::from_fn(|i| unsafe { row.add(i * 4).cast::<u32>().read_unaligned() });
        ensure!(
            keys[0] == name_hash(b"ld_draw"),
            "selected rope/cable group is not ld_draw"
        );
        let pack = unsafe { std::slice::from_raw_parts(state, 6 * state_count) };
        let states: Vec<_> = pack
            .chunks_exact(6)
            .map(|row| PipelineState {
                color: u16::from_le_bytes([row[0], row[1]]),
                depth: u16::from_le_bytes([row[2], row[3]]),
                raster: row[4],
            })
            .collect();
        let formats: [u8; 9] = unsafe { attachment.cast::<[u8; 9]>().read() };
        let attachment_flags = unsafe { attachment.add(9).read() } & 0x7f;
        ensure!(
            formats == [0, 0, 0, 0, 0, 0, 0, 0, 0x37] && attachment_flags == 0,
            "changed original rope/cable attachment row"
        );
        let recipes = recipes(catalog, ordinal, keys, &states, formats, attachment_flags)?;
        ensure!(
            !recipes.is_empty(),
            "mounted ld group produced no rope/cable graphics recipes"
        );
        let mut declarations = full
            .row180_rope
            .0
            .lock()
            .ok()
            .context("rope/cable declarations poisoned")?;
        let prior = &mut declarations[index];
        ensure!(
            prior.as_ref().is_none_or(|old| old.image == image.addr()),
            "rope/cable image changed"
        );
        let count = recipes.len();
        *prior = Some(Declaration {
            image: image.addr(),
            mounted_ordinal: ordinal,
            group,
            recipes,
        });
        eprintln!("SkylineVice retained {count} CPU recipes for {effect}, ld group {group}");
        Ok(1)
    })
    .unwrap_or(2)
}
