//! MainView 234. Match the retained 0252C542 recipes to the selected
//! mounted graphics pairs before constructing any indirect command.
use super::{tile_indirect::Arguments, tile_plan::Draw};
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_lighting::range81_raster::{Program, TileComponents, linked_program},
    startup_deferred_cpu_recipes::{DeferredRecipe, deferred_recipe},
    startup_deferred_declarations::DeferredEffect::{self, *},
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_native_pass_slots::engine_semantic_id,
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_effects::startup_effect_db::name_hash;

pub(super) const GROUPS: [(DeferredEffect, &str); 4] = [
    (TiledStandard, "tiled_lighting_standard"),
    (TiledWetness, "tiled_lighting_wetness"),
    (TiledUnderwater, "tiled_lighting_underwater"),
    (TiledGlobalGlints, "tiled_lighting_global_glints"),
];
const TECHNIQUES: [u32; 2] = [0x93e87960, 0xea8f56de];

pub(super) fn recipe(image: usize, mem: &dyn TitleMemory, d: Draw) -> Result<DeferredRecipe> {
    let g = d.group as usize;
    let (kind, name) = GROUPS.get(g).context("invalid lighting group")?;
    let selector = mem.u8_at(mem.global(0x0b9a_aaf5) + 2 * g + d.variant as usize)?;
    let r = deferred_recipe(image, mem.global(0x0b9a_aed8) + 8 * d.recipe as usize)?
        .context("missing lighting recipe")?;
    ensure!(
        r.kind == *kind && r.selector == Some(selector) && r.variation == d.tile as usize,
        "unexpected {:?} selector {:?} (expected {selector}) variation {}",
        r.kind,
        r.selector,
        r.variation
    );
    let (db, p) = r.pass().context("missing lighting pass")?;
    let index = pass_index(db, name, selector as usize, d.variant as usize, r.variation)?;
    ensure!(index == p.ordinal, "lighting recipe changed");
    Ok(r)
}

fn pass_index(
    db: &EffectReadiness,
    name: &'static str,
    selector: usize,
    variant: usize,
    tile: usize,
) -> Result<usize> {
    let effect = db.effect(name).context("missing lighting effect")?;
    let technique = effect
        .techniques
        .get(selector)
        .context("invalid lighting selector")?;
    ensure!(
        name_hash(&db.catalog().bytes()[technique.name.clone()])
            == *TECHNIQUES.get(variant).context("lighting variant")?,
        "wrong {name} technique for variant {variant}"
    );
    let pass = effect
        .pass(selector, tile)
        .context("missing tile variation")?;
    ensure!(
        matches!(pass.stages,PassStages::Graphics{vertex,fragment:Some(_),..} if vertex.family==0 && vertex.ordinal==6348),
        "unexpected {name} pass {}",
        pass.ordinal
    );
    Ok(pass.ordinal)
}

pub(super) struct Selection {
    pub(super) written: std::sync::Arc<super::tile_mask_receipt::Masks>,
    pub(super) constants: super::tile_pixel::Snapshot,
    pub(super) grid: super::tile_mask_receipt::Grid,
    pub(super) recipe: DeferredRecipe,
    pub(super) draw: Draw,
    pub(super) command: vk::DescriptorBufferInfo,
}

impl Selection {
    pub(super) fn new(args: &Arguments, draw: Draw, recipe: DeferredRecipe) -> Result<Self> {
        Ok(Self {
            written: args.written.clone(),
            constants: args.constants.clone(),
            grid: args.grid(),
            recipe,
            draw,
            command: args.command(draw)?,
        })
    }
    pub(super) fn program(
        &self,
        image: usize,
        enabled: EnabledShaderFeatures,
        components: TileComponents,
        probes: &mut Vec<(u8, u32, u16)>,
    ) -> Result<Linked> {
        let (db, p) = self.recipe.pass().context("missing mounted pair")?;
        let name = GROUPS[self.draw.group as usize].1;
        let mut semantic = |class, hash| {
            let id = engine_semantic_id(image, class, hash);
            probes.push((class, hash, id));
            id
        };
        link(db, name, p.ordinal, enabled, components, &mut semantic)
    }
}

pub(super) fn light_inputs(
    recipe: &DeferredRecipe,
    key: sv_frame::FrameGeneration,
) -> Result<crate::native_lighting::tile_bank::Inputs> {
    let (db, pass) = recipe.pass().context("missing mounted light reader")?;
    check_light_reader(db, &pass.stages)?;
    crate::native_lighting::tile_bank::acquire(key)
}

pub(super) fn check_light_reader(db: &EffectReadiness, stages: &PassStages) -> Result<()> {
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = *stages
    else {
        anyhow::bail!("missing tiled fragment program")
    };
    let vs = sv_shader::fxdb::pass_stage_input(db, stages, vertex)?;
    ensure!(
        vertex.family == 0
            && vertex.ordinal == 6348
            && sv_shader::fnv1a64(vs.code) == 0x1af98648138fbbd0,
        "unverified tile corner generator {vertex:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, stages, pixel)?;
    ensure!(
        pixel.family == 1
            && input.wave32
            && super::tile_readers::fingerprint(pixel.ordinal as u32)
                == Some(sv_shader::fnv1a64(input.code)),
        "unverified tiled light reader {pixel:?}"
    );
    Ok(())
}

fn link(
    db: &EffectReadiness,
    name: &'static str,
    index: usize,
    enabled: EnabledShaderFeatures,
    components: TileComponents,
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<Linked> {
    let program = linked_program(db, name, index, enabled, true, components, semantic)?;
    validated(name, index, program)
}

pub(super) fn validated(name: &str, index: usize, program: Program) -> Result<Linked> {
    crate::startup_sv_pixel_binding::binder::check_vertex_inputs(&program.stages, &[])?;
    let plan = &program.plan;
    let banks = bank_slots(&program)?;
    let v = vk::ShaderStageFlags::VERTEX;
    ensure!(
        plan.value_dwords.len() == 2 && [6, 7].iter().all(|i| plan.value_dwords.contains(&(v, *i))),
        "unexpected {name} {index} scalar layout {:?}",
        plan.value_dwords
    );
    Ok(Linked { program, banks })
}

/// Relocated descriptor numbers. Keep the four claims on the plan until the
/// live descriptor owner supplies both indexed arrays and their count buffers.
pub(super) struct Linked {
    pub(super) program: Program,
    pub(super) banks: [Bank; 2],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bank {
    pub(super) images: u32,
    pub(super) count: u32,
}

fn bank_slots(program: &Program) -> Result<[Bank; 2]> {
    use crate::startup_sv_pixel_binding::binder::Source;
    use sv_shader::{BindingDetail as Detail, Comp, DescKind, ImageDim};
    let plan = &program.plan;
    let flags = vk::ShaderStageFlags::FRAGMENT;
    let stage = plan
        .stages
        .iter()
        .find(|s| s.flags == flags)
        .context("missing lighting PS")?;
    let shader = &program
        .stages
        .iter()
        .find(|s| s.flags == flags)
        .context("missing lowered PS")?
        .lowered;
    let mut arrays = [None; 2];
    let mut counts = std::collections::BTreeMap::new();
    let mut pending = plan.owner_claims.clone();
    for &(local, relocated) in &stage.remap {
        let b = plan
            .bindings
            .get(relocated as usize)
            .context("missing relocated slot")?;
        let Source::Owner(what) = &b.source else {
            continue;
        };
        let d = shader
            .descriptors
            .iter()
            .find(|d| d.binding == local)
            .context("missing PS descriptor")?;
        ensure!(
            b.stages == flags
                && b.binding == relocated
                && b.slot.is_none()
                && b.kind == d.kind
                && b.detail == d.detail
                && d.set == 0
                && !d.writable
                && d.source.user_sgpr == 0
                && d.source.chain == [(0x10, true)]
                && d.source.byte == 0
                && d.source.dynamic,
            "unexpected PS bank {local} -> {relocated} {d:?}"
        );
        match (&d.kind, d.detail) {
            (
                DescKind::SampledImage {
                    dim,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float,
                },
                Detail::RuntimeSampledImageArray {
                    entry_bytes: 32,
                    dim: kind,
                },
            ) if *dim == kind => {
                let i = match kind {
                    ImageDim::D2 => 0,
                    ImageDim::Cube => 1,
                    _ => anyhow::bail!("unexpected tile bank {kind:?}"),
                };
                ensure!(
                    arrays[i].replace((local, relocated)).is_none(),
                    "duplicate tile bank"
                );
            }
            (DescKind::StorageBuffer, Detail::RuntimeSampledImageCount { array_binding }) => {
                ensure!(
                    counts.insert(array_binding, relocated).is_none(),
                    "duplicate tile bank count"
                );
            }
            _ => anyhow::bail!("unknown lighting owner {what}"),
        }
        let claim = (flags, format!("binding {local}: {what}"));
        let i = pending
            .iter()
            .position(|v| v == &claim)
            .context("bank has no owner claim")?;
        pending.swap_remove(i);
    }
    ensure!(
        pending.is_empty() && counts.len() == 2,
        "missing or unexpected lighting claims {pending:?}"
    );
    let mut resolve = |i: usize| -> Result<Bank> {
        let (local, images) = arrays[i].context("missing tile bank")?;
        Ok(Bank {
            images,
            count: counts.remove(&local).context("missing bank count")?,
        })
    };
    Ok([resolve(0)?, resolve(1)?])
}

#[cfg(test)]
#[test]
#[ignore = "reads the mounted PS5 FXDB and lowers 240 lighting pairs"]
fn mounted_lighting_pairs() -> Result<()> {
    audit_lighting_pairs(TileComponents::default())
}

#[test]
#[ignore = "reads the mounted PS5 FXDB and checks the R16_UINT bank"]
fn mounted_indexed_lighting_pairs() -> Result<()> {
    audit_lighting_pairs(TileComponents { indexed_uint: true, ..Default::default() })
}

#[cfg(test)]
#[test]
#[ignore = "reads the mounted PS5 FXDB and checks both banks with R32_UINT history"]
fn mounted_history_lighting_pairs() -> Result<()> {
    for indexed_uint in [false, true] {
        audit_lighting_pairs(TileComponents { indexed_uint, history_uint: true, ..Default::default() })?;
    }
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "reads the mounted PS5 FXDB and checks the auxiliary and secondary history banks"]
fn mounted_auxiliary_lighting_pairs() -> Result<()> {
    audit_lighting_pairs(TileComponents { aux_uint: true, ..Default::default() })?;
    audit_lighting_pairs(TileComponents {
        indexed_uint: true, history_uint: true, secondary_uint: true, aux_uint: true,
    })
}

#[cfg(test)]
fn audit_lighting_pairs(components: TileComponents) -> Result<()> {
    use std::io::Write;
    let mut table_one_reads = std::collections::BTreeMap::new();
    let TileComponents { indexed_uint, history_uint, secondary_uint, aux_uint } = components;
    let mut routes = std::env::var_os(if secondary_uint {
        "SV_TILE_ALL_ROUTES"
    } else if aux_uint {
        "SV_TILE_AUX_ROUTES"
    } else { match (indexed_uint, history_uint) {
        (false, false) => "SV_TILE_ROUTES",
        (true, false) => "SV_TILE_INDEXED_ROUTES",
        (false, true) => "SV_TILE_HISTORY_ROUTES",
        (true, true) => "SV_TILE_BOTH_ROUTES",
    }})
        .map(std::fs::File::create)
        .transpose()?
        .map(std::io::BufWriter::new);
    if let Some(out) = &mut routes {
        writeln!(out, "effect\tvariant\ttile\tbinding\tstage\ttable\tbyte\tclass\tsemantic\tkind")?;
    }
    // A lowerer refusal stays a failure of that individual recipe. Exercise
    // all 240, pin each previously working pair and fail on ANY link error.
    let mut baseline = std::collections::BTreeSet::new();
    for row in super::tile_readers::CENSUS.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        if fields[5] == "validated" {
            assert!(baseline.insert((
                fields[0],
                fields[1].parse::<usize>()?,
                fields[2].parse::<usize>()?
            )));
        }
    }
    let mut count = 0;
    let mut errors = vec![];
    for (_, name) in GROUPS {
        let db = super::tile_formats::retail::mounted_named(name)?;
        for variant in 0..2 {
            for tile in 0..30 {
                let mut ids = std::collections::BTreeMap::new();
                let mut semantic = |class, hash| {
                    let next = 4 * (ids.len() + 1) as u16;
                    *ids.entry((class, hash)).or_insert(next)
                };
                let result = pass_index(&db, name, variant, variant, tile)
                    .and_then(|i| link(&db, name, i, Default::default(), components, &mut semantic));
                match result {
                    Ok(pair) => {
                        use crate::native_geometry::title_mem::FakeMemory;
                        let [a, b, c] = super::tile_vertex_slots::paths(&pair)?;
                        let mut m = FakeMemory::default();
                        for (cell, id) in [(0x0b9a_aa4c, b), (0x0b9a_aa50, a), (0x0b9a_aa4e, c)] {
                            m.write(m.g(cell), &(id << 2).to_le_bytes())?;
                        }
                        let slots = super::tile_vertex_slots::slots(&pair, &m)?;
                        assert_ne!(slots[0], slots[1]);
                        let [a, b] = pair.banks;
                        assert_eq!(
                            [a.images, a.count, b.images, b.count]
                                .into_iter()
                                .collect::<std::collections::BTreeSet<_>>()
                                .len(),
                            4
                        );
                        assert_eq!(pair.program.plan.owner_claims.len(), 4);
                        for row in &pair.program.plan.bindings {
                            let Some(key) = row.slot else { continue };
                            if key.table == crate::startup_reader_draws::Table::A
                                && key.stage == 1 && key.dword == 4
                            {
                                let hash = 0x3697_ff0a;
                                ensure!(ids.get(&(0, hash)).is_some_and(|id| id >> 2 == key.slot)
                                    && row.stages == vk::ShaderStageFlags::FRAGMENT
                                    && matches!(row.kind, sv_shader::DescKind::StorageBuffer),
                                    "wrong infiniteRR route in {name}/{variant}/{tile}: {row:?}");
                                *table_one_reads.entry((hash, row.stages.as_raw())).or_insert(0usize) += 1;
                            }
                            if key.table != crate::startup_reader_draws::Table::B {
                                continue;
                            }
                            if key.stage == 0 {
                                let offset = u32::from(key.dword) * 8;
                                let hash = match offset {
                                    0x360 => 0xfc3b_de55,
                                    0x440 => 0x28f6_c2df,
                                    0xce0 => 0x8128_44e6,
                                    0xde0 => 0x90e2_5369,
                                    0x9e0 => 0x3dc9_802e,
                                    0xd60 => 0xdf57_c74c,
                                    0xc40 => 0xe6e8_2359,
                                    0xf40 => 0xf6ea_1860,
                                    _ => continue,
                                };
                                ensure!(ids.get(&(0, hash)).is_some_and(|id| id >> 2 == key.slot)
                                    && row.stages == vk::ShaderStageFlags::FRAGMENT
                                    && matches!(row.kind, sv_shader::DescKind::SampledImage {
                                        dim: sv_shader::ImageDim::D2, arrayed: false, ms: false,
                                        comp,
                                    } if comp == match offset {
                                        0xde0 => sv_shader::Comp::Float,
                                        0xce0 if !history_uint => sv_shader::Comp::Float,
                                        0x360 if !secondary_uint => sv_shader::Comp::Float,
                                        0x440 if !aux_uint => sv_shader::Comp::Float,
                                        _ => sv_shader::Comp::Uint,
                                    }), "wrong indexed scene view {hash:08X} in {name}/{variant}/{tile}: {row:?}");
                                continue;
                            }
                            if key.stage != 1 { continue; }
                            let (hash, dim, component) = match u32::from(key.dword) * 8 {
                                0xa0 => (0x4103_7446u32, sv_shader::ImageDim::D2, sv_shader::Comp::Float),
                                0xe0 => (0xA11A_E320u32, sv_shader::ImageDim::D2,
                                    if indexed_uint { sv_shader::Comp::Uint } else { sv_shader::Comp::Float }),
                                0x100 => (0xB95E_05A2u32, sv_shader::ImageDim::D3, sv_shader::Comp::Uint),
                                _ => continue,
                            };
                            ensure!(ids.get(&(0, hash)).is_some_and(|id| id >> 2 == key.slot)
                                && row.stages == vk::ShaderStageFlags::FRAGMENT
                                && matches!(row.kind, sv_shader::DescKind::SampledImage {
                                    dim: actual, arrayed: false, ms: false, comp,
                                } if actual == dim && comp == component),
                                "wrong table 1 route {hash:08X} in {name}/{variant}/{tile}: {row:?}");
                            *table_one_reads.entry((hash, row.stages.as_raw())).or_insert(0usize) += 1;
                        }
                        // The fixture uses unique synthetic IDs, never runtime
                        // slots. Join by relocated binding and semantic instead.
                        if let Some(out) = &mut routes {
                            for row in &pair.program.plan.bindings {
                                let Some(key) = row.slot else { continue };
                                let (&(class, hash), _) = ids.iter()
                                    .find(|(_, id)| **id >> 2 == key.slot)
                                    .context("missing mounted tile semantic")?;
                                writeln!(out, "{name}\t{variant}\t{tile}\t{}\t{}\t{:?}\t{:#x}\t{class}\t{hash:08X}\t{:?}",
                                    row.binding, key.stage, key.table, u32::from(key.dword)*8, row.kind)?;
                            }
                        }
                        let layout = super::tile_descriptors::layout(&pair, 7)?;
                        assert!(layout.owner_claims.is_empty());
                        for bank in pair.banks {
                            assert_eq!(
                                layout.descriptor_count(&layout.bindings[bank.images as usize]),
                                7
                            );
                            assert_eq!(
                                layout.descriptor_count(&layout.bindings[bank.count as usize]),
                                1
                            );
                        }
                        let stages = &db
                            .effect(name)
                            .context("tiled effect")?
                            .pass(variant, tile)
                            .context("tiled variation")?
                            .stages;
                        if let PassStages::Graphics {
                            fragment: Some(pixel),
                            ..
                        } = stages
                            && super::tile_readers::verified(pixel.ordinal as u32)
                        {
                            check_light_reader(&db, stages)?;
                            let ps = sv_shader::fxdb::pass_stage_input(&db, stages, *pixel)?;
                            super::tile_reader_audit::audit(ps.code)
                                .with_context(|| format!("sorted light fields {pixel:?}"))?;
                            let binding = super::tile_descriptors::light_slot(&pair)?;
                            let owned =
                                super::tile_pixel_slots::slots(&pair, variant as u32, |c, h| {
                                    ids.get(&(c, h)).copied().unwrap_or(0)
                                })?;
                            assert_eq!(
                                owned
                                    .into_iter()
                                    .collect::<std::collections::BTreeSet<_>>()
                                    .len(),
                                3 - variant
                            );
                            assert!(
                                super::tile_pixel_slots::slots(&pair, variant as u32, |_, _| 0)
                                    .is_err()
                            );
                            let common = super::tile_descriptors::common_slots(&pair)?;
                            assert!(!common.contains(&binding));
                            assert_eq!(
                                layout.bindings[binding as usize].ty,
                                vk::DescriptorType::STORAGE_BUFFER
                            );
                        }
                        count += 1;
                    }
                    Err(e)
                        if !baseline.contains(&(name, variant, tile))
                            && format!("{e:#}").contains("paired pixel lowering:") =>
                    {
                        eprintln!("MV-14 unsupported {name}/{variant}/{tile}: {e:#}");
                    }
                    Err(e) => errors.push(format!("{name}/{variant}/{tile}: {e:#}")),
                }
            }
        }
    }
    for ((hash, stages), n) in table_one_reads {
        eprintln!("MV-14 table 1 {hash:08X} stages={:?} pairs={n}", vk::ShaderStageFlags::from_raw(stages));
    }
    eprintln!("MV-14 linked {count}/240 shader pairs before live bank acquisition");
    if let Some(out) = &mut routes {
        out.flush()?;
    }
    ensure!(
        errors.is_empty(),
        "{count}/240 mounted graphics pairs linked. First failures {:?}",
        &errors[..errors.len().min(5)]
    );
    Ok(())
}
