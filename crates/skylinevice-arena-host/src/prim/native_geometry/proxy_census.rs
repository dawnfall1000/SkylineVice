//! Mounted retail census. Keep the candidate filter deliberately broader than
//! the runtime selector proof. Report refusals for every linked variation.
use super::{
    EffectReadiness, EnabledShaderFeatures, PassStages, PassUserData, binder, mesh_draw,
    mesh_samplers, proxy_bank, proxy_contract,
};
use crate::startup_native_pass_slots::link_graphics_pass;
use anyhow::{Result, ensure};
use std::io::{Read, Seek, SeekFrom, Write};
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_proxy_family() -> Result<()> {
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = std::sync::Arc::new(
        decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("decode: {e:?}"))?,
    );
    let ready = EffectReadiness::build(db, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut report: Box<dyn Write> = match std::env::var_os("SV_PROXY_CENSUS") {
        Some(file) => Box::new(std::io::BufWriter::new(std::fs::File::create(file)?)),
        None => Box::new(std::io::sink()),
    };
    writeln!(
        report,
        "effect\tpass\tvertex\tfragment\tcode_hash\tselection\tqueue\tresult"
    )?;
    let mut covered = [false; 3];
    let mut packed = [false; 2];
    let mut cleared = [false; 3];
    let mut material_passes = Vec::new();
    let mut lod_passes = Vec::new();
    let mut batch_passes = Vec::new();
    let mut missing_wind_banks = Vec::new();
    let mut shared_blocks = std::collections::BTreeMap::new();
    let mut two_layer = Vec::new();
    let mut totals = [0; 3];
    for effect in ready.effects() {
        let name = String::from_utf8_lossy(&ready.catalog().bytes()[effect.name.clone()]);
        for pass in &effect.passes {
            let PassStages::Graphics {
                vertex, fragment, ..
            } = &pass.stages
            else {
                continue;
            };
            // A failed ABI decode must still identify the mounted vertex code.
            // Keep the vertex hash column stable even on a linked pixel error.
            let stage_failure = |report: &mut dyn Write, stage: &str, err: anyhow::Error| {
                let catalog = ready.catalog();
                let hash = catalog.stages.get(vertex.family as usize)
                    .and_then(|family| family.get(vertex.ordinal as usize))
                    .and_then(|stage| stage.program.as_ref())
                    .and_then(|program| catalog.bytes().get(program.code.clone()))
                    .map(|code| format!("{:016x}", sv_shader::fnv1a64(code)))
                    .unwrap_or_else(|| "-".into());
                let reason = format!("{err:#}").replace(['\t', '\n', '\r'], " ");
                writeln!(report, "{name}\t{}\t{}\t{:?}\t{hash}\t-\t-\t{stage} pass_stage_input: {reason}",
                    pass.ordinal, vertex.ordinal, fragment.map(|f| f.ordinal))
            };
            let input = match sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex) {
                Ok(input) => input,
                Err(err) => {
                    stage_failure(&mut report, "vertex", err)?;
                    continue;
                }
            };
            let fast_launch = sv_shader::ngg::is_fast_launch(&input);
            if fast_launch {
                totals[0] += 1;
            }
            let pixel = match fragment.map(|id| sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, id)).transpose() {
                Ok(pixel) => pixel,
                Err(err) => {
                    stage_failure(&mut report, "fragment", err)?;
                    continue;
                }
            };
            if !fast_launch {
                continue;
            }
            // Retain the historical candidate count for comparisons only.
            // Neither byte pattern is evidence that the selector is valid.
            let direct = proxy_contract::cleared(&input);
            let bit_test = |b| input.code.chunks_exact(4).any(|w| w[1..] == [b, 0x0d, 0xbf]);
            if direct.is_some() || (bit_test(0x9c) && bit_test(0x9b)) {
                totals[1] += 1;
            }
            // The same mesh also appears with a different pixel stage in
            // passes 23/24/29/30. A matching name or mesh must not claim it.
            if matches!(name.as_ref(), "standard_retroreflection_batch" | "prop_batch_retroreflection")
                && matches!(pass.ordinal, 20 | 21 | 23 | 24 | 26 | 27 | 29 | 30)
            {
                use crate::startup_effect_readiness::SideSource;
                let pixel = pixel.as_ref().ok_or_else(|| anyhow::anyhow!("missing retroreflection fragment"))?;
                let expected = matches!(pass.ordinal, 20 | 21 | 26 | 27).then_some((7, 3));
                ensure!(proxy_contract::batch_layout(&input, pixel) == expected,
                    "incorrect retroreflection span {name} pass {}", pass.ordinal);
                let blocks: Vec<_> = pass.side_indices.iter().map(|side| side.map(|index| {
                    let range = match &effect.side_records[index as usize] {
                        SideSource::Inline(r) | SideSource::Shared { bytes: r, .. } => r.clone(),
                    };
                    &ready.catalog().bytes()[range]
                })).collect();
                if let Some(other) = shared_blocks.insert(pass.ordinal, blocks.clone()) {
                    ensure!(blocks == other, "retroreflection link differs at pass {}", pass.ordinal);
                }
            }
            let two = matches!(name.as_ref(), "prop_2lyr_batch" | "prop_2lyr_procedural_batch")
                && matches!(pass.ordinal, 4 | 5 | 7 | 8 | 21);
            if matches!(vertex.ordinal, 1833 | 1834 | 1846) && !two {
                if let Some(ps) = &pixel {
                    ensure!(proxy_contract::batch_layout(&input, ps).is_none(),
                        "unexpected two-layer pair {name} pass {}", pass.ordinal);
                }
            }
            let mut fields = "-\t-".to_owned();
            let check = (|| -> Result<()> {
                // Every fast-launch pair reaches the runtime selector proof.
                // Matching descriptor offsets alone cannot establish eligibility.
                let mesh = mesh_draw::lower_mesh_variant(
                    &ready,
                    &pass.stages,
                    EnabledShaderFeatures::default(),
                    if direct.is_some() { mesh_draw::Selection::Cleared } else { mesh_draw::Selection::Proxy },
                )?;
                let offsets = proxy_contract::offsets(&ready, effect, pass)?;
                fields = format!("{:x}\t{:x}", offsets.0, offsets.1);
                // 001AE14C, world67a. Passes 18 and 19 use the same pair of
                // packed-half locations with distinct vertex and pixel programs.
                if name == "prop_batch_slod_regiontint_cpv" && matches!(pass.ordinal, 18 | 19) {
                    let i = pass.ordinal - 18;
                    ensure!(vertex.ordinal == 2302 + i as u32 && fragment.map(|f| f.ordinal) == Some(2489 + i as u32),
                        "unexpected packed mesh pair for pass {}", pass.ordinal);
                    ensure!(input.outputs.contains(&0x300404), "missing packed PARAM4");
                    let pixel = mesh.stages.iter().find(|s| s.flags == ash::vk::ShaderStageFlags::FRAGMENT)
                        .ok_or_else(|| anyhow::anyhow!("missing packed pixel stage"))?;
                    for location in [4, 12] {
                        for io in [&mesh.mesh().lowered.outputs, &pixel.lowered.inputs] {
                            ensure!(io.iter().filter(|s| s.builtin.is_none() && !s.flat && s.location == location).count() == 1,
                                "missing or duplicated packed location {location}");
                        }
                    }
                    for stage in &mesh.stages {
                        let report = sv_shader::harness::spvcheck::check_module(&stage.lowered.spirv);
                        ensure!(report.ok(), "SPIR-V structure: {:?}", report.errors);
                    }
                }
                // Distinct stand-in slots exercise link and remap only.
                // Live residency, actual semantic IDs and strides require a boot.
                let mut slots = std::collections::BTreeMap::new();
                let link = link_graphics_pass(
                    &ready,
                    effect,
                    "proxy census",
                    pass.ordinal,
                    &mut |class, hash| {
                        let next = (slots.len() + 1) as u16;
                        *slots.entry((class, hash)).or_insert(next << 2)
                    },
                )?;
                let user = PassUserData::from_link_bytes(link.user)?;
                let programs: Vec<_> = mesh.stages.iter().map(|stage| stage.program()).collect();
                let mut plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
                let samplers = mesh_samplers::claim(&user, &mut plan, &programs)?;
                let material = proxy_contract::material_word(&input);
                if let Some(is_cleared) = material {
                    use ash::vk::ShaderStageFlags as Flags;
                    let paired = !proxy_contract::slod_material(&input);
                    let mut expected = vec![(Flags::MESH_EXT, 10), (Flags::MESH_EXT, 11)];
                    if paired {
                        let ps = pixel.as_ref().ok_or_else(|| anyhow::anyhow!("no material pixel stage"))?;
                        if two {
                            let fields = if pass.ordinal == 21 { (0x540, 0x300) } else { (0x560, 0x320) };
                            ensure!(offsets == fields && proxy_contract::batch_layout(&input, ps) == Some((12, 3)),
                                "unexpected two-layer material {name} pass {}", pass.ordinal);
                        } else if let Some((count, layered, wind)) = proxy_contract::expected_batch(&name) {
                            ensure!(offsets == (0x560, 0x320)
                                && proxy_contract::wind_pair(&input, ps) == wind
                                && proxy_contract::batch_layout(&input, ps) == (!wind).then_some((count, layered)),
                                "unexpected paired material {name} pass {}", pass.ordinal);
                        } else {
                            ensure!(proxy_contract::lod_pair(&input, ps), "unsupported proxy shader pair");
                        }
                        expected.extend([(Flags::FRAGMENT, 10), (Flags::FRAGMENT, 11)]);
                        let mut fixed: Vec<_> = samplers.iter().map(|&(_, slot, cmp)| (slot, cmp)).collect();
                        fixed.sort_unstable();
                        // Wind meshes also sample through 400h and 420h. Keep both
                        // stages' slot 66 bindings in the comparison.
                        let slots: &[u32] = match name.as_ref() {
                            "prop_batch_um_wind" | "prop_batch_dirt_um_wind" => &[64, 66, 66, 67, 75, 82],
                            _ if two && pass.ordinal == 21 => &[65, 66, 67, 75],
                            _ if two => &[66, 67, 75],
                            _ => &[66, 67, 75, 82],
                        };
                        ensure!(fixed.iter().copied().eq(slots.iter().map(|&s| (s, false))),
                            "unexpected paired proxy sampler slots {fixed:?}");
                    }
                    if matches!(name.as_ref(), "prop_batch_dirt" | "prop_batch_dirt_cutout"
                        | "prop_batch_retroreflection_dirt" | "prop_batch_standard_fabric_dirt"
                        | "prop_batch_dirt_um_wind") {
                        // PS2208 and siblings. These offsets are within side zero.
                        // Slot numbers in a live frame are allocated independently.
                        for (dword, semantic) in [
                            (28, 0x598E_AD6B), (70, 0x9FC3_1AF3), (102, 0x1BA1_9C0E),
                            (110, 0x6E87_25E4), (178, 0xE9DA_8713),
                        ] {
                            let slot = slots.get(&(0, semantic)).ok_or_else(||
                                anyhow::anyhow!("missing dirt semantic {semantic:08X}"))? >> 2;
                            let key = crate::startup_reader_draws::SlotKey {
                                stage: 0, table: crate::startup_reader_draws::Table::A, slot, dword,
                            };
                            ensure!(binder::read_only_frame_buffer(&plan, &programs, key).is_some(),
                                "unverified dirt input {key:?} {semantic:08X}");
                        }
                    }
                    let bank = super::model_material::claim_proxy(&mut plan, &mesh, paired)?;
                    if two || proxy_contract::expected_batch(&name).is_some() {
                        ensure!(matches!(bank, super::model_material::ProxyBank::Batch(_)),
                            "missing layered material bank");
                    }
                    let layout = plan.stage(Flags::MESH_EXT)?;
                    ensure!(direct.is_some() == is_cleared && offsets.0 == if two && pass.ordinal == 21 { 0x540 } else { 0x560 }
                        && layout.meshlet_base == Some(12) && layout.user.len() == 12
                        && plan.value_dwords == expected,
                        "proxy parameter layout {:?}, values {:?}", layout, plan.value_dwords);
                    ensure!(crate::startup_native_pass_slots::linked_scalar_window(&link.user)
                        .is_some_and(|(base, count)| base == 10 && count >= 2),
                        "missing proxy parameter from user layout {:?}", link.user);
                }
                if name == "prop_batch_slod_regiontint_cpv" && pass.ordinal == 18 {
                    // PS2489 PC 480h reads slot 66 for an ordinary sample at 510h.
                    // Another sampler in this same program is used for depth.
                    let binding = plan.stage(ash::vk::ShaderStageFlags::FRAGMENT)?
                        .remap.iter().find(|(local, _)| *local == 12)
                        .ok_or_else(|| anyhow::anyhow!("missing PS2489 sampler remap"))?.1;
                    ensure!(samplers.contains(&(binding, 66, false)), "PS2489 fixed samplers {samplers:?}");
                }
                if let Some(offset) = direct {
                    ensure!(offset == offsets.0 && mesh.required_zero_user_bits.is_empty(), "cleared selection mismatch");
                    let (claimed, _) = proxy_bank::claim_cleared(&plan, &mesh.mesh().lowered, offset)?;
                    ensure!(claimed.owner_claims.iter().all(|(flags, claim)|
                        *flags == ash::vk::ShaderStageFlags::MESH_EXT && claim.starts_with("push stride buffer_stride_")),
                        "unserved cleared proxy inputs {:?}", claimed.owner_claims);
                    for stage in &mesh.stages {
                        let layout = claimed.stage(stage.flags)?;
                        let relocated = binder::relocate(&stage.lowered.spirv, &layout.remap, layout.push_offset)?;
                        let result = sv_shader::harness::spvcheck::check_module(&relocated);
                        ensure!(result.ok(), "cleared SPIR-V structure: {:?}", result.errors);
                    }
                    if name == "prop_batch_slod_regiontint_cpv" && matches!(pass.ordinal, 24..=26) {
                        let i = pass.ordinal - 24;
                        ensure!(offset == 0x560 && vertex.ordinal == if i == 0 { 2305 } else { 2306 }
                            && fragment.map(|f| f.ordinal) == Some(if i == 0 { 2494 } else { 2495 }),
                            "wrong cleared mesh and pixel pair");
                        cleared[i] = true;
                    }
                    return Ok(());
                }
                let (claimed, [_, queue, _, _]) = proxy_bank::claim(&plan, &programs, &mesh.mesh().lowered, offsets)?;
                if material.is_some() {
                    ensure!(claimed.owner_claims.iter().all(|(flags, claim)|
                        *flags == ash::vk::ShaderStageFlags::MESH_EXT && claim.starts_with("push stride buffer_stride_")),
                        "unserved proxy material inputs {:?}", claimed.owner_claims);
                    for stage in &mesh.stages {
                        let layout = claimed.stage(stage.flags)?;
                        let relocated = binder::relocate(&stage.lowered.spirv, &layout.remap, layout.push_offset)?;
                        let result = sv_shader::harness::spvcheck::check_module(&relocated);
                        ensure!(result.ok(), "material SPIR-V structure: {:?}", result.errors);
                    }
                }
                if name == "prop_batch_slod_regiontint_cpv" && matches!(pass.ordinal, 18 | 19) {
                    use ash::vk::ShaderStageFlags as Flags;
                    ensure!(claimed.owner_claims.iter().all(|(flags, claim)|
                        *flags == Flags::MESH_EXT && claim.starts_with("push stride buffer_stride_")),
                        "unserved packed proxy inputs {:?}", claimed.owner_claims);
                    let original = plan.bindings.iter().find(|b| b.slot.is_some_and(|s| s.dword == 100)
                        && b.stages == (Flags::MESH_EXT | Flags::FRAGMENT))
                        .ok_or_else(|| anyhow::anyhow!("missing shared frame row"))?;
                    let key = original.slot.unwrap();
                    ensure!(claimed.bindings.iter().any(|b| b.slot == Some(key)
                        && b.binding == original.binding && b.stages == Flags::FRAGMENT));
                    ensure!(binder::read_only_frame_buffer(&claimed, &programs, key).is_some());
                    ensure!(queue != original.binding && claimed.bindings.iter().any(|b|
                        b.binding == queue && b.stages == Flags::MESH_EXT && b.slot.is_none()));
                    for stage in &mesh.stages {
                        let layout = claimed.stage(stage.flags)?;
                        let relocated = binder::relocate(&stage.lowered.spirv, &layout.remap, layout.push_offset)?;
                        let result = sv_shader::harness::spvcheck::check_module(&relocated);
                        ensure!(result.ok(), "relocated SPIR-V structure: {:?}", result.errors);
                    }
                }
                Ok(())
            })();
            let result = match check {
                Ok(()) => {
                    totals[2] += 1;
                    if two && proxy_contract::material_word(&input) == Some(false) {
                        two_layer.push((name.to_string(), pass.ordinal));
                    }
                    if name == "prop_batch_slod" && proxy_contract::material_word(&input).is_some() {
                        material_passes.push(pass.ordinal);
                    }
                    if name == "prop_batch_lod" && proxy_contract::material_word(&input).is_some() {
                        lod_passes.push(pass.ordinal);
                    }
                    if proxy_contract::expected_batch(&name).is_some() && proxy_contract::material_word(&input).is_some() {
                        batch_passes.push((name.to_string(), pass.ordinal));
                    }
                    if name == "prop_batch_slod_regiontint_cpv" && matches!(pass.ordinal, 18 | 19) {
                        packed[pass.ordinal - 18] = true;
                    }
                    if pass.ordinal == 0 {
                        for (i, key) in [
                            ("prop_2lyr_batch", 1829),
                            ("prop_batch_lod", 1859),
                            ("prop_batch_slod_regiontint_cpv", 2262),
                        ]
                        .iter()
                        .enumerate()
                        {
                            if (name.as_ref(), vertex.ordinal) == *key {
                                covered[i] = true
                            }
                        }
                    }
                    "ok".to_owned()
                }
                Err(err) => format!("{err:#}").replace(['\t', '\n', '\r'], " "),
            };
            if matches!(name.as_ref(), "prop_batch_um_wind" | "prop_batch_dirt_um_wind")
                && matches!(pass.ordinal, 20 | 21 | 26 | 27)
            {
                ensure!(result.contains("unserved") && result.contains("RuntimeSampledImageArray { entry_bytes: 32, dim: D2 }")
                    && result.contains("RuntimeSampledImageCount"),
                    "unexpected wind ownership {name} pass {} {result}", pass.ordinal);
                missing_wind_banks.push((name.to_string(), pass.ordinal));
            }
            writeln!(
                report,
                "{name}\t{}\t{}\t{:?}\t{:016x}\t{fields}\t{result}",
                pass.ordinal,
                vertex.ordinal,
                fragment.map(|f| f.ordinal),
                sv_shader::fnv1a64(input.code)
            )?;
        }
    }
    report.flush()?;
    ensure!([18, 19, 20, 24, 25, 26].iter().all(|p| material_passes.contains(p)),
        "incomplete proxy parameter coverage {material_passes:?}");
    ensure!([18, 19, 20, 24, 25, 26].iter().all(|p| lod_passes.contains(p)),
        "incomplete LOD parameter coverage {lod_passes:?}");
    for effect in ["prop_2lyr_batch", "prop_2lyr_procedural_batch"] {
        for pass in [4, 5, 7, 8, 21] {
            ensure!(two_layer.iter().any(|(n, p)| n == effect && *p == pass),
                "missing two-layer material {effect} pass {pass}");
        }
    }
    for effect in proxy_contract::batch_effects() {
        for pass in [20, 21, 26, 27] {
            if matches!(effect, "prop_batch_um_wind" | "prop_batch_dirt_um_wind") {
                ensure!(missing_wind_banks.iter().any(|(n, p)| n == effect && *p == pass),
                    "unaccounted wind bank {effect} pass {pass}");
            } else {
                ensure!(batch_passes.iter().any(|(n, p)| n == effect && *p == pass),
                    "missing paired material {effect} pass {pass}");
            }
        }
    }
    ensure!(cleared == [true; 3], "cleared proxy coverage {cleared:?}");
    ensure!(packed == [true; 2], "packed PARAM4 proxy coverage {packed:?}");
    eprintln!("proxy census [fast launch, candidates, planned] {totals:?}");
    ensure!(
        covered == [true; 3],
        "observed proxy pass coverage {covered:?}"
    );
    Ok(())
}
