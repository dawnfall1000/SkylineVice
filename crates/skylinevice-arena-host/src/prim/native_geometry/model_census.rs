//! Job 70 model and aggregate compute candidates on the mounted retail archive.
//! Keep the single-list arm live and report any required zero bits.
use super::{EffectReadiness, EnabledShaderFeatures, PassStages, PassUserData, binder, mesh_draw};
use crate::startup_native_pass_slots::link_graphics_pass;
use crate::startup_sv_pixel_binding::lower_pass_stage_with_features;
use anyhow::{Context, Result, ensure};
use std::io::{Read, Seek, SeekFrom, Write};
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

#[path = "model_census/archive.rs"]
mod archive;
#[path = "model_census/terrain_tess.rs"]
mod terrain_tess;

const TERRAIN_TWO: &str = "terrain_lod_2lyr_grass_wetness";
const TERRAIN: &str = "terrain_lod_grass_wetness";
const FOUR_LAYER_RIPPLE: [(&str, [usize; 4]); 2] = [
    ("standard_uber_4lyr_spx_dm_hbb", [2, 5, 6, 7]),
    ("standard_uber_4lyr_spx_dm_hbb_uv3", [1, 2, 3, 4]),
];

#[derive(Default)]
struct Layout {
    groups: Vec<String>,
    pushes: Vec<String>,
    bindings: Vec<String>,
}

impl Layout {
    fn add(&mut self, shader: &sv_shader::Lowered) {
        let stage = shader.stage;
        self.groups.push(format!("{stage:?}={:?}", shader.workgroup));
        self.pushes.push(format!("{stage:?}={:?}", shader.push));
        for d in &shader.descriptors {
            self.bindings.push(format!(
                "{stage:?} {}:{} {:?} {:?} {} {}",
                d.set, d.binding, d.kind, d.detail,
                if d.writable { "write" } else { "read" },
                d.source.key()
            ));
        }
    }
}

fn mounted_models() -> Result<std::sync::Arc<sv_effects::startup_effect_db::EffectCatalog>> {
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
    Ok(db)
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_model_shared_fields() -> Result<()> {
    use crate::startup_reader_draws::{SlotKey, Table::{A, B}};
    use std::sync::Arc;
    use sv_effects::{
        startup_effect_db::decode_mode_zero,
        startup_effect_semantics::prepare_effect_semantics,
        startup_full_effects::FullEffectCatalog,
    };

    // ID assignment starts in the init member. The family census below uses
    // synthetic IDs for layout coverage and cannot verify live slot identity.
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x0e98_0000))?;
    let mut bytes = vec![0; 0x1a433c];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let init = Arc::new(decode_mode_zero(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes.into(),
    ).map_err(|e| anyhow::anyhow!("{e:?}"))?);
    let initial_ids = prepare_effect_semantics(&init, "im")?;
    let initial = EffectReadiness::build(init, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let db = mounted_models()?;
    let ready = EffectReadiness::build(db.clone(), false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let full = FullEffectCatalog::<()>::prepare(
        Arc::new(initial), db, initial_ids, false,
    )?;
    // MV-07 skinned cascade, world72zbe. Preserve the mounted slot IDs
    // and record the semantics of the other live inputs on the same pair.
    let cascade = "ped_standard_lod_muv_alpha";
    let selected = ready.effect(cascade).context("missing skinned cascade effect")?;
    let link = link_graphics_pass(&ready, selected, cascade, 57, &mut |class, hash| {
        let id = full.semantics().lookup(class, hash).map_or(0, |id| id.value());
        if matches!(id >> 2, 35 | 49 | 66 | 84 | 143 | 150 | 249 | 284 | 1347) {
            eprintln!("cascade slot {} class {class} hash {hash:08X}", id >> 2);
        }
        id
    })?;
    let keys = link.keys();
    for (stage, slot, dword) in [(0, 143, 4), (0, 150, 116), (1, 284, 4), (1, 1347, 2)] {
        ensure!(keys.contains(&SlotKey { stage, table: A, slot, dword }), "missing A{slot} at field {dword}");
    }
    let name = "structure_lod_wetness";
    let effect = ready.effect(name).context("missing wetness effect")?;
    let link = link_graphics_pass(&ready, effect, name, 0, &mut |class, hash| {
        full.semantics().lookup(class, hash).map_or(0, |id| id.value())
    })?;
    let keys = link.keys();
    for (stage, table, dword, hash, slot) in [
        (0, A, 76, 0xDAAF2AC8, 4),
        (0, A, 96, 0x0048742C, 144),
        (0, A, 106, 0x6E8725E4, 146),
        (0, A, 122, 0xBD93BF83, 153),
        (0, A, 144, 0x9B65BDAD, 100),
        (0, A, 178, 0xE9DA8713, 145),
        (0, B, 248, 0x78262FB4, 261),
        (0, B, 500, 0xC6F8AAEE, 165),
        (0, B, 580, 0x12A7C75B, 168),
        (0, B, 660, 0x136D4AF8, 154),
        (1, A, 0, 0xE688861E, 283),
        (1, A, 2, 0xA96F368C, 285),
        (1, A, 4, 0x3D717C13, 284),
    ] {
        let id = full.semantics().lookup(0, hash).context("missing shared semantic")?.value();
        assert_eq!(id >> 2, slot, "{hash:08X}");
        let key = SlotKey { stage, table, slot, dword };
        ensure!(keys.contains(&key), "{hash:08X} missing {key:?}");
    }
    for (name, passes) in FOUR_LAYER_RIPPLE {
        let effect = ready.effect(name).with_context(|| format!("missing terrain effect {name}"))?;
        for ordinal in passes {
            let link = link_graphics_pass(&ready, effect, name, ordinal, &mut |class, hash| {
                full.semantics().lookup(class, hash).map_or(0, |id| id.value())
            })?;
            for (hash, slot, dword) in [(0x06AD2A7A, 2, 56), (0xD108AEFF, 227, 166)] {
                let id = full.semantics().lookup(0, hash).context("missing terrain ripple semantic")?.value();
                ensure!(id >> 2 == slot && link.keys().contains(&SlotKey { stage: 0, table: A, slot, dword }),
                    "{name} pass {ordinal} missing {hash:08X}");
            }
        }
    }
    // 00938B10 supplies both ripple rings. PS6063 and PS6064 use
    // different field offsets but consume the same five engine semantics.
    for name in [TERRAIN, TERRAIN_TWO] {
        let effect = ready.effect(name).context("missing grass effect")?;
        for ordinal in 1..=3 {
            let link = link_graphics_pass(&ready, effect, name, ordinal, &mut |class, hash| {
                full.semantics().lookup(class, hash).map_or(0, |id| id.value())
            })?;
            let keys = link.keys();
            for (table, hash, slot, first, later) in [
                (A, 0x06AD2A7A, 2, 0x1a0, 0x1c0), (A, 0x6E8725E4, 146, 0x350, 0x370),
                (A, 0xD108AEFF, 227, 0x510, 0x530), (B, 0x3D781CDA, 51, 0xde0, 0xb50),
                (B, 0xF7387DD4, 228, 0x1020, 0xc90),
            ] {
                let dword = (if ordinal == 1 { first } else { later }) / 8;
                let id = full.semantics().lookup(0, hash).context("missing grass semantic")?.value();
                ensure!(id >> 2 == slot && keys.contains(&SlotKey { stage: 0, table, slot, dword }),
                    "{name} pass {ordinal} missing {hash:08X}");
            }
        }
    }
    // 00924A2C publishes one frame span for both selector routes.
    // Verify the actual link and all aliases before the fallback owner runs.
    let name = "prop_batch_lod";
    let effect = ready.effect(name).context("missing LOD proxy effect")?;
    let slot = full.semantics().lookup(0, 0xE9DA8713).context("missing geometry extra semantic")?.value() >> 2;
    assert_eq!(slot, 145);
    for ordinal in [18, 19, 20, 24, 25, 26] {
        let link = link_graphics_pass(&ready, effect, name, ordinal, &mut |class, hash| {
            full.semantics().lookup(class, hash).map_or(0, |id| id.value())
        })?;
        let key = SlotKey { stage: 0, table: A, slot, dword: 178 };
        let keys = link.keys();
        ensure!(keys.contains(&key), "LOD pass {ordinal} missing {key:?}");
        let mode = if ordinal < 24 { mesh_draw::Selection::Proxy } else { mesh_draw::Selection::Cleared };
        let pass = mesh_draw::lower_mesh_variant(
            &ready, &effect.passes[ordinal].stages, EnabledShaderFeatures::default(), mode,
        )?;
        let programs: Vec<_> = pass.stages.iter().map(|stage| stage.program()).collect();
        let user = PassUserData::from_link_bytes(link.user)?;
        let plan = binder::plan_with_inline(&user, &keys, &programs)?;
        ensure!(binder::read_only_frame_buffer(&plan, &programs, key).is_some(),
            "LOD pass {ordinal} cannot share the frame's E9DA8713 buffer");
    }
    // Job 69, 001AE14C. Both packed pairs share the depth and frame
    // producers despite the different dword offsets in the model pass.
    let name = "prop_batch_slod_regiontint_cpv";
    let effect = ready.effect(name).context("missing proxy effect")?;
    for ordinal in [18, 19] {
        let link = link_graphics_pass(&ready, effect, name, ordinal, &mut |class, hash| {
            full.semantics().lookup(class, hash).map_or(0, |id| id.value())
        })?;
        let keys = link.keys();
        for (stage, table, dword, hash, id) in [
            (0, A, 110, 0x6E8725E4, 0x248),
            (0, B, 206, 0x7CC91648, 0x3E8),
            (0, B, 462, 0x362BE893, 0x408),
            (0, B, 466, 0xFA3E02F7, 0x404),
            (1, A, 10, 0x314B8C17, 0x479),
        ] {
            assert_eq!(full.semantics().lookup(0, hash).context("missing proxy semantic")?.value(), id);
            let key = SlotKey { stage, table, slot: id >> 2, dword };
            ensure!(keys.contains(&key), "pass {ordinal} {hash:08X} missing {key:?}");
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_meshlet_tessellation_family() -> Result<()> {
    use crate::startup_effect_readiness::{EffectReadinessEntry, StageId};
    use crate::startup_native_pass_slots::link_compute_stage;
    use crate::startup_reader_draws::{SlotKey, Table};
    use crate::startup_sv_pixel_binding::tessellation_material_output;
    use sv_shader::{Comp, DescKind, ResourcePath};

    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let uint = DescKind::TexelBuffer { storage: true, comp: Comp::Uint };
    // Link each occurrence against its own side records. Material techniques
    // can alias a CS ordinal while using different effect-local side tables.
    let mut captures = 0;
    let mut check = |entry: &EffectReadinessEntry, stages: &PassStages, id: StageId, stage: u8,
                 outputs: &[(u32, u32, DescKind)]| -> Result<u16> {
        let mut slots = std::collections::BTreeMap::new();
        let link = link_compute_stage(&ready, entry, "tessellation census", id, &mut |class, hash| {
            let next = (slots.len() + 1) as u16;
            *slots.entry((class, hash)).or_insert(next) << 2
        })?;
        let user = u16::from(link.user[usize::from(stage)]);
        ensure!(user != 0xff, "CS{} missing linked table {stage}", id.ordinal);
        let keys = link.keys();
        let shader = lower_pass_stage_with_features(&ready, stages, id, EnabledShaderFeatures::default())?;
        let result = sv_shader::harness::spvcheck::check_module(&shader.spirv);
        ensure!(result.ok(), "CS{} SPIR-V structure: {:?}", id.ordinal, result.errors);
        for (hash, byte, kind) in outputs {
            let slot = *slots.get(&(1, *hash))
                .with_context(|| format!("CS{} missing class 1 semantic {hash:08X}", id.ordinal))?;
            let key = SlotKey { stage, table: Table::C, slot, dword: u16::try_from(byte / 8)? };
            ensure!(keys.contains(&key), "CS{} {hash:08X} missing {key:?}", id.ordinal);
            let path = ResourcePath::user(user, *byte);
            let mut matching = shader.descriptors.iter().filter(|d| d.source == path);
            let output = matching.next().with_context(|| format!("CS{} missing {path:?}", id.ordinal))?;
            ensure!(matching.next().is_none() && output.writable && output.kind == *kind,
                "CS{} expected unique writable {kind:?} for {hash:08X}, got {output:?}", id.ordinal);
        }
        let material = match id.ordinal {
            2312 | 2320 | 2322 | 2330 => 0x560,
            2313 | 2321 | 2323 | 2331 => 0x540,
            2319 | 2329 => 0x3a0,
            _ => return Ok(user),
        };
        let slot = *slots.get(&(0, 0x7b09_bd38))
            .with_context(|| format!("CS{} missing class 0 material 7B09BD38", id.ordinal))?;
        let key = SlotKey { stage, table: Table::A, slot, dword: material / 8 };
        ensure!(user == 2 && keys.contains(&key),
            "CS{} missing 7B09BD38 at USER[2]+{material:#x} ({key:?}, USER[{user}])", id.ordinal);
        let program = binder::StageProgram {
            flags: ash::vk::ShaderStageFlags::COMPUTE,
            lowered: &shader,
            vertex_tables: vec![],
            user_end: ready.stage(id).and_then(|s| s.program.as_ref())
                .context("missing mounted capture program")?.reflection.user_data_dwords.end,
        };
        let linked_user = PassUserData::from_link_bytes(link.user)?;
        let mut plan = binder::plan_with_inline(&linked_user, &keys, std::slice::from_ref(&program))?;
        let owner = super::model_material::claim_capture(&linked_user, &mut plan, &program, id.ordinal)
            .with_context(|| format!("CS{} material capture", id.ordinal))?;
        ensure!(plan.owner_claims.iter().all(|(flags, claim)|
            *flags == program.flags && claim.starts_with("push stride ")),
            "CS{} unserved capture claims {:?}", id.ordinal, plan.owner_claims);
        assert_eq!(owner.material_user(2)?, 12);
        assert!(owner.material_user(3).is_err());
        captures += 1;
        Ok(user)
    };
    let effect = ready.effect("meshlet_tessellation").context("missing tessellation effect")?;
    let bytes = ready.catalog().bytes();
    let row = effect.techniques.iter().find(|row| {
        sv_effects::startup_effect_db::name_hash(&bytes[row.name.clone()]) == 0x9237_d37a
    }).context("missing tessellation technique")?;
    let hashes = [0x4c28_5ce6_627f_4288u64, 0xa9ab_d588_44e0_7f16, 0x6c1d_d975_425b_dfe9];
    assert_eq!(row.passes.len(), hashes.len());
    for (i, index) in row.passes.clone().enumerate() {
        let stages = &effect.passes[index].stages;
        let PassStages::Compute(id) = stages else { anyhow::bail!("non-compute pass {i}") };
        assert_eq!((id.family, id.ordinal), (5, 673 + i as u32));
        let input = sv_shader::fxdb::pass_stage_input(&ready, stages, *id)?;
        assert_eq!(sv_shader::fnv1a64(input.code), hashes[i]);
        assert_eq!(input.compute.context("missing workgroup")?.workgroup, [32, 1, 1]);
        // 02994070..02994207. CS675 remains an identity check only.
        if i < 2 {
            let outputs = [
                (0xdd0b_fca7, 0, uint.clone()),
                (0x75d5_81c9, 0x10, uint.clone()),
                (0xe34f_247d, 0x20, DescKind::StorageBuffer),
            ];
            check(effect, stages, *id, 1, &outputs[..if i == 0 { 1 } else { 3 }])?;
        }
    }
    // Scan the full material setup family, including forward and depth
    // variants. Structural coverage does not establish descriptor residency.
    let mut programs = std::collections::BTreeMap::new();
    let mut count = 0;
    for entry in ready.effects() {
        for technique in &entry.techniques {
            let name = String::from_utf8_lossy(&bytes[technique.name.clone()]);
            if !name.to_ascii_lowercase().contains("tessellatedsetup") { continue; }
            let Some(pass) = technique.passes.clone().next() else { continue; };
            let stages = &entry.passes[pass].stages;
            let PassStages::Compute(id) = stages else { continue; };
            count += 1;
            let input = sv_shader::fxdb::pass_stage_input(&ready, stages, *id)?;
            let hash = sv_shader::fnv1a64(input.code);
            assert_eq!(input.compute.context("missing setup workgroup")?.workgroup, [128, 1, 1]);
            if let Some(previous) = programs.insert(id.ordinal, hash) {
                assert_eq!(previous, hash);
            }
            let (user, payload) = tessellation_material_output(*id, hash)
                .with_context(|| format!("CS{} {hash:016x} missing tessellation outputs", id.ordinal))?;
            ensure!(matches!(payload, 0xb20 | 0x1160 | 0x1780), "CS{} payload {payload:#x}", id.ordinal);
            let linked = check(entry, stages, *id, 0, &[
                (0xe75c_234d, payload, uint.clone()),
                (0x37c6_86a1, payload + 0x10, DescKind::StorageBuffer),
            ])?;
            assert_eq!(user, linked, "CS{} material output origin", id.ordinal);
        }
    }
    assert_eq!((count, programs.len()), (73, 46));
    assert_eq!(captures, 16);
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_model_family_direct_materials() -> Result<()> {
    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut pairs = std::collections::BTreeSet::new();
    for effect in ready.effects() {
        let name = String::from_utf8_lossy(&ready.catalog().bytes()[effect.name.clone()]);
        for pass in &effect.passes {
            let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else { continue };
            if !matches!(pass.ordinal, 26 | 27) { continue; }
            let ms = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
            let ps = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *pixel)?;
            let Some(kind) = super::super::material_bind::model_pair(&name, pass.ordinal, &ms, &ps) else { continue };
            ensure!(sv_shader::ngg::model_list_selector(&ms)?.is_none(), "direct variant has a list branch");
            let mesh = mesh_draw::lower_mesh_variant(&ready, &pass.stages, EnabledShaderFeatures::default(),
                mesh_draw::Selection::Direct)?;
            let mut slots = std::collections::BTreeMap::new();
            let link = link_graphics_pass(
                &ready,
                effect,
                "model census",
                pass.ordinal,
                &mut |class, hash| {
                    let next = (slots.len() + 1) as u16;
                    *slots.entry((class, hash)).or_insert(next << 2)
                },
            )?;
            let user = PassUserData::from_link_bytes(link.user)?;
            let programs: Vec<_> = mesh.stages.iter().map(|stage| stage.program()).collect();
            let mut plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
            let _samplers = super::mesh_samplers::claim(&user, &mut plan, &programs)?;
            let _material = super::model_material::claim(&mut plan, &mesh, kind)?;
            let expected: &[u32] = match vertex.ordinal {
                3335 | 3336 | 3382 | 3383 | 3427 | 3549 | 3550 | 3973 | 4577 => &[7],
                2788 | 2789 | 4020 | 4021 => &[8, 12, 14],
                _ => &[8],
            };
            let pushes = super::proxy_primary::pack(&plan, 0, Some(0), |_, original| {
                let index = expected.iter().position(|&b| b == original)
                    .with_context(|| format!("unexpected direct stride {original} on {name} MS{}", vertex.ordinal))?;
                Ok(48 + 4 * index as u32)
            })?;
            let pushes = super::proxy_primary::finish_push(&mut plan, pushes)?;
            let strides: Vec<_> = (0..expected.len()).flat_map(|i| (48 + 4 * i as u32).to_le_bytes()).collect();
            ensure!(pushes.iter().any(|(_, _, bytes)| bytes.get(52..) == Some(strides.as_slice())),
                "direct strides missing for {name} MS{}", vertex.ordinal);
            pairs.insert((vertex.ordinal, pixel.ordinal));
        }
    }
    ensure!(pairs.len() == 74 && pairs.contains(&(2844, 3129)) && pairs.contains(&(2845, 3130)), "direct model pairs {pairs:?}");
    Ok(())
}

fn validate_stage(code: &[u32]) -> Result<()> {
    use std::process::{Command, Stdio};
    use sv_shader::harness::spvcheck;

    let report = spvcheck::check_module(code);
    ensure!(report.ok(), "SPIR-V structure: {:?}", report.errors);
    if let Some(tool) = std::env::var_os("SV_DIRECT_SPIRV_VAL") {
        let mut child = Command::new(tool).args(["--target-env", "vulkan1.3", "-"])
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
        let sent = child.stdin.take().context("missing validator stdin")?
            .write_all(&spvcheck::bytes_from_words(code));
        let result = child.wait_with_output()?;
        ensure!(result.status.success(), "spirv-val: {}", String::from_utf8_lossy(&result.stderr).trim());
        sent?;
    }
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_carried_shadow_rotation() -> Result<()> {
    use crate::startup_reader_draws::Table;
    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let name = "cascadeshadows";
    let effect = ready.effect(name).context("missing cascade effect")?;
    let pass = effect.passes.get(2).context("missing skinned override")?;
    let PassStages::Graphics { vertex, fragment: None, .. } = &pass.stages else {
        anyhow::bail!("expected a mesh-only carried pass");
    };
    assert_eq!((vertex.family, vertex.ordinal), (0, 30));
    let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
    assert_eq!(sv_shader::fnv1a64(input.code), 0xf2f3_6754_076a_c8dc);
    let mesh = mesh_draw::lower_pass_mesh(&ready, &pass.stages, EnabledShaderFeatures::default())?;
    let [stage] = mesh.stages.as_slice() else { anyhow::bail!("unexpected carried stage count") };
    let mut ids = std::collections::BTreeMap::new();
    let link = link_graphics_pass(&ready, effect, name, pass.ordinal, &mut |class, hash| {
        let next = (ids.len() + 1) as u16;
        *ids.entry((class, hash)).or_insert(next << 2)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let plan = binder::plan_with_inline(&user, &link.keys(), &[stage.program()])?;
    let linked = plan.stage(stage.flags)?;
    let binding = linked.remap.iter().find(|(src, _)| *src == 5).context("VS30 b5")?.1;
    let row = plan.bindings.iter().find(|b| b.binding == binding).context("missing rotation")?;
    let slot = row.slot.context("missing rotation semantic")?;
    assert_eq!((slot.stage, slot.table, slot.dword, slot.slot), (1, Table::A, 4, ids[&(0, 0xa1f5_9e16)] >> 2));
    assert!(linked.strides.iter().any(|(s, _)| s == "buffer_stride_5"));
    validate_stage(&binder::relocate(&stage.lowered.spirv, &linked.remap, linked.push_offset)?)?;
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_shadow_tessellation_5146() -> Result<()> {
    use super::super::terrain_banks;
    use crate::startup_reader_draws::Table;
    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let name = "standard_uber_4lyr_dpm_dfm_dm_hbb";
    let effect = ready.effect(name).context("missing four-layer effect")?;
    let pass = effect.passes.get(23).context("missing shadow pass")?;
    assert_eq!((effect.ordinal, pass.ordinal), (684, 23));
    let PassStages::Graphics { vertex, fragment: None, .. } = &pass.stages else {
        anyhow::bail!("expected a mesh-only shadow pass");
    };
    assert_eq!((vertex.family, vertex.ordinal), (0, 5146));
    let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
    assert_eq!(sv_shader::fnv1a64(input.code), 0xe2e0_84eb_a232_af10);
    // The four scalar buffer loads cover material words 3, 2, 0..=1 and 4..=5.
    for (pc, opcode, operand) in [
        (0x071c, 0xf420_1ac2u32, 0x2600_000cu32),
        (0x180c, 0xf420_1a82, 0x2600_0008),
        (0x1924, 0xf424_0b02, 0x2600_0000),
        (0x1a40, 0xf424_1a82, 0x2600_0010),
    ] {
        assert_eq!(&input.code[pc..pc + 4], &opcode.to_le_bytes(), "VS5146 PC {pc:#x}");
        assert_eq!(&input.code[pc + 4..pc + 8], &operand.to_le_bytes(), "VS5146 PC {pc:#x}");
    }
    let mesh = mesh_draw::lower_pass_mesh(&ready, &pass.stages, EnabledShaderFeatures::default())?;
    let [stage] = mesh.stages.as_slice() else { anyhow::bail!("unexpected shadow stage count") };
    validate_stage(&stage.lowered.spirv).context("VS5146 direct")?;
    let mut ids = std::collections::BTreeMap::new();
    let link = link_graphics_pass(&ready, effect, name, pass.ordinal, &mut |class, hash| {
        let next = (ids.len() + 1) as u16;
        *ids.entry((class, hash)).or_insert(next << 2)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let programs = [stage.program()];
    let mut plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
    let linked = plan.stage(stage.flags)?;
    let code = binder::relocate(&stage.lowered.spirv, &linked.remap, linked.push_offset)?;
    validate_stage(&code).context("VS5146 linked")?;
    for row in &plan.bindings {
        eprintln!("VS5146 b{} {:?} {:?} {:?}", row.binding, row.slot, row.source, row.kind);
    }
    let banks = terrain_banks::shadow_destinations(&plan, &mesh, |class, hash| {
        ids.get(&(class, hash)).copied().unwrap_or(0)
    })?;
    for (dst, table, byte, id) in [
        (&banks[0], Table::A, 0x100u16, ids[&(0, 0x4dc1_bccc)]),
        (&banks[1], Table::C, 0xb20u16, ids[&(1, 0xe75c_234d)]),
    ] {
        let row = plan.bindings.iter().find(|b| b.binding == dst.binding).context("missing bank")?;
        let slot = row.slot.context("missing bank semantic")?;
        assert_eq!((slot.stage, slot.table, slot.dword, slot.slot), (0, table, byte / 8, id >> 2));
    }
    assert!(terrain_banks::shadow_destinations(&plan, &mesh, |_, _| 0).is_err());
    // The global sampler owner consumes three fixed slots. The runtime
    // image array, its count and both immutable samplers keep their owners.
    assert_eq!(user.value_range, Some((10, 2)));
    let relocated = |original| {
        linked.remap.iter().find(|(src, _)| *src == original).unwrap().1
    };
    let scene = plan.bindings.iter().find(|row| row.binding == relocated(11))
        .context("missing VS5146 scene texture")?;
    let slot = scene.slot.context("missing scene texture semantic")?;
    assert_eq!((slot.stage, slot.table, slot.dword, slot.slot),
        (0, Table::B, 0x4e0 / 8, ids[&(0, 0xbc85_1c9b)] >> 2));
    assert_eq!(scene.ty, ash::vk::DescriptorType::SAMPLED_IMAGE);
    assert_eq!(scene.kind, sv_shader::DescKind::SampledImage {
        dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp: sv_shader::Comp::Uint,
    });
    let mut expected = [(20, 64), (21, 67), (24, 66)].map(|(src, slot)| {
        let desc = stage.lowered.descriptors.iter().find(|d| d.binding == src).unwrap();
        (relocated(src), slot, desc.detail == sv_shader::BindingDetail::ComparisonSampler)
    });
    for src in [22, 23] {
        let binding = relocated(src);
        let row = plan.bindings.iter().find(|b| b.binding == binding).unwrap();
        assert!(row.immutable.is_some());
    }
    let material_destinations = [7, 9, 25].map(relocated);
    for original in [1, 5, 8, 10, 12, 13, 15, 16, 17, 18, 19] {
        let (row, _) = super::super::depth_lists::shadow_destination(&plan, original, |class, hash| {
            ids.get(&(class, hash)).copied().unwrap_or_default()
        })?;
        assert_eq!(row.binding, relocated(original));
    }
    let bindings = plan.bindings.clone();
    let mut remaining = plan.owner_claims.clone();
    remaining.retain(|(flags, claim)| {
        *flags != stage.flags || ![20, 21, 24].iter().any(|src| claim.starts_with(&format!("binding {src}: ")))
    });
    let mut claimed = super::mesh_samplers::claim(&user, &mut plan, &programs)?;
    claimed.sort_unstable();
    expected.sort_unstable();
    assert_eq!(claimed, expected);
    assert_eq!(plan.bindings, bindings);
    assert_eq!(plan.owner_claims, remaining);
    for (src, kind) in [(9, "RuntimeSampledImageArray"), (25, "RuntimeSampledImageCount")] {
        assert!(plan.owner_claims.iter().any(|(flags, claim)| {
            *flags == stage.flags && claim.starts_with(&format!("binding {src}: ")) && claim.contains(kind)
        }), "missing VS5146 {kind} claim");
    }
    // PC 015C reads the stage 0 A+3A0 record. The D2 array and its count
    // must join the same material after stage relocation.
    use super::model_material::shadow_material;
    let semantic = ids[&(0, 0x7b09_bd38)];
    let material = shadow_material::claim(&mut plan, &programs[0], semantic)?;
    assert_eq!(material.destinations(), material_destinations);
    let images = plan.bindings.iter().find(|b| b.binding == material_destinations[1]).unwrap();
    assert_eq!(images.source, binder::Source::ShadowMeshImages);
    assert_eq!(plan.descriptor_count(images), 6);
    assert_eq!(user.inline_element(8), Some((0, 0)));
    let mesh = plan.stage(stage.flags)?;
    assert_eq!(mesh.meshlet_base, Some(12));
    assert_eq!(mesh.push_dwords, 15);
    assert_eq!(mesh.strides, vec![("buffer_stride_0".into(), 13), ("buffer_stride_2".into(), 14)]);
    let pushes = terrain_banks::shadow_push(&plan, 0x20_0060, 0, [4, 4])?;
    let [(flags, offset, bytes)] = pushes.as_slice() else { anyhow::bail!("unexpected shadow pushes") };
    assert_eq!((*flags, *offset), (stage.flags, 0));
    let words: Vec<_> = bytes.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
    assert_eq!(&words[10..], &[0x20_0060, 0, 0, 4, 4]);
    let mut wrong = binder::plan_with_inline(&user, &link.keys(), &programs)?;
    super::mesh_samplers::claim(&user, &mut wrong, &programs)?;
    assert!(shadow_material::claim(&mut wrong, &programs[0], ids[&(0, 0x4dc1_bccc)]).is_err());
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_model_family_base_cube_gradients() -> Result<()> {
    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let name = "standard_2lyr_interior";
    let effect = ready.effect(name).context("missing interior effect")?;
    let pass = effect.passes.iter().find(|p| p.ordinal == 4).context("missing interior pass 4")?;
    let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else {
        anyhow::bail!("missing interior stage pair");
    };
    assert_eq!((vertex.ordinal, pixel.ordinal), (2938, 3265));
    let ms = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
    let ps = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *pixel)?;
    let kind = super::super::material_bind::model_pair(name, pass.ordinal, &ms, &ps)
        .context("unclaimed interior stage pair")?;
    let mut slots = std::collections::BTreeMap::new();
    let link = link_graphics_pass(&ready, effect, name, pass.ordinal, &mut |class, hash| {
        let next = (slots.len() + 1) as u16;
        *slots.entry((class, hash)).or_insert(next << 2)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let lower = |selection| -> Result<mesh_draw::MeshPass> {
        let mesh = mesh_draw::lower_mesh_variant(
            &ready, &pass.stages, EnabledShaderFeatures::default(), selection,
        )?;
        let programs: Vec<_> = mesh.stages.iter().map(|stage| stage.program()).collect();
        let mut plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
        let _samplers = super::mesh_samplers::claim(&user, &mut plan, &programs)?;
        let (mut joined, _) = super::proxy_bank::claim_model(&plan, &mesh.mesh().lowered)?;
        let _layout = super::model_material::claim(&mut joined, &mesh, kind)?;
        for stage in &mesh.stages {
            validate_stage(&stage.lowered.spirv).with_context(|| format!("{selection:?} {:?}", stage.flags))?;
        }
        Ok(mesh)
    };
    let model = lower(mesh_draw::Selection::Model)?;
    let cube = lower(mesh_draw::Selection::ModelBaseCube)?;
    // The material claim above requires exactly [mesh, pixel] for both variants.
    for (a, b) in model.stages.iter().zip(&cube.stages) {
        assert_eq!(a.lowered.key, b.lowered.key);
        assert_eq!(a.lowered.descriptors, b.lowered.descriptors);
        assert_eq!(a.lowered.push, b.lowered.push);
    }
    ensure!(model.stages[0].lowered.spirv == cube.stages[0].lowered.spirv, "MS2938 changed");
    ensure!(model.stages[1].lowered.spirv != cube.stages[1].lowered.spirv, "PS3265 variant unchanged");
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_model_family() -> Result<()> {
    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut report: Box<dyn Write> = match std::env::var_os("SV_MODEL_CENSUS") {
        Some(file) => Box::new(std::io::BufWriter::new(std::fs::File::create(file)?)),
        None => Box::new(std::io::sink()),
    };
    writeln!(
        report,
        "effect\tpass\tvariation\tstage\tfragment\tcode_hash\tworkgroup\tpush\tbindings\trequired_zero_user_bits\towner_claims\tresult"
    )?;
    let mut terrain = [[None; 4]; 2];
    let mut compute = [false; 10];
    let mut traced = [false; 2];
    let mut layered = false;
    let mut terrain_errors = Vec::new();
    const TWO_LAYER: &[&str] = &[
        "standard_2lyr", "standard_2lyr_secmo", "standard_2lyr_ground",
        "standard_2lyr_cutout_hbb", "standard_2lyr_cutout_hbb_ground", "standard_2lyr_cutout_hbb_secmo",
        "standard_2lyr_fabric", "standard_2lyr_fabric_secmo", "standard_2lyr_fabric_pxm",
        "standard_2lyr_iridescence", "standard_2lyr_pxm", "standard_2lyr_pxm_ground", "standard_2lyr_tnt",
    ];
    const INTERIORS: [&str; 3] = [
        "standard_2lyr_pxm_interior", "standard_2lyr_interior", "standard_2lyr_curved_interior",
    ];
    const LAYERED: [&str; 52] = [
        "standard_doublesided", "standard_doublesided_secmo", "standard_doublesided_cutout",
        "standard_doublesided_cutout_secmo", "standard_doublesided_dirt", "standard_doublesided_dirt_secmo",
        "standard_bumpoffset", "standard_dirt_secmo", "standard_dirt_cutout",
        "standard_dirt_cutout_ground", "standard_dirt_cutout_secmo", "standard_dirt_ground",
        "standard_dirt_pxm_ground", "standard_dpm", "standard_dynamictint",
        "standard_fabric_anisotropy", "standard_glints_dirt", "standard_pxm_ground",
        "standard_window", "standard_window_ground", "standard_with_fur",
        "standard_with_fur_ground",
        "standard_emissive_layer_dirt", "standard_fabric", "standard_fabric_dirt",
        "standard_dirt_pxm", "standard_pxm", "standard_pxm_secmo",
        "standard_fabric_pxm", "standard_fabric_pxm_dirt",
        "standard_anisotropy", "standard_anisotropy_secmo", "standard_anisotropy_dirt_plus_normal",
        "standard_interior", "standard_pxm_interior",
        "standard_ground", "standard_lod_ground", "standard_cutout_hbb",
        "standard_cutout_hbb_ground", "standard_cutout_hbb_secmo",
        "standard_emissive_layer", "standard_dirt", "standard_anisotropy_dirt",
        "standard", "standard_secmo", "standard_cloth", "standard_lod", "standard_cloth_secmo",
        "standard_flakes", "standard_glints", "standard_retroreflection", "standard_translucency",
    ];
    let mut covered = std::collections::BTreeSet::new();
    let mut wetness = std::collections::BTreeSet::new();
    let mut siblings = std::collections::BTreeSet::new();
    let mut lds_candidates = std::collections::BTreeSet::new();
    let mut totals = [0; 4];
    for effect in ready.effects() {
        let name = String::from_utf8_lossy(&ready.catalog().bytes()[effect.name.clone()]);
        for pass in &effect.passes {
            let (id, fragment, variation) = match &pass.stages {
                PassStages::Compute(id) if name == "meshlet_culling" => {
                    let range = &effect.techniques.first().context("missing selector 0")?.passes;
                    if !range.contains(&pass.ordinal) || pass.ordinal - range.start >= compute.len() {
                        continue;
                    }
                    let index = pass.ordinal - range.start;
                    compute[index] = true;
                    (*id, None, Some(index))
                }
                PassStages::Graphics { vertex, fragment, .. } => (*vertex, *fragment, None),
                _ => continue,
            };
            let input = match sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, id) {
                Ok(input) => input,
                Err(err) if variation.is_none() => {
                    // Even when the adapter cannot classify a graphics stage,
                    // retain its exact catalog identity and report the failure.
                    let catalog = ready.catalog();
                    let hash = catalog.stages.get(usize::from(id.family))
                        .and_then(|family| family.get(id.ordinal as usize))
                        .and_then(|stage| stage.program.as_ref())
                        .and_then(|program| catalog.bytes().get(program.code.clone()))
                        .map(|code| format!("{:016x}", sv_shader::fnv1a64(code)))
                        .unwrap_or_else(|| "-".to_owned());
                    let reason = format!("{err:#}").replace(['\t', '\n', '\r'], " ");
                    writeln!(report,
                        "{name}\t{}\t{variation:?}\t{}-{}\t{:?}\t{hash}\t\t\t\t-\t-\tstage input: {reason}",
                        pass.ordinal, id.family, id.ordinal, fragment.map(|f| f.ordinal))?;
                    continue;
                }
                Err(err) => return Err(err),
            };
            // Include all four live-family passes even if the proof regresses.
            let terrain_index = usize::from(name == TERRAIN_TWO);
            let target = (name == TERRAIN || name == TERRAIN_TWO) && pass.ordinal < 4;
            let four_layer = FOUR_LAYER_RIPPLE.iter().any(|(effect, passes)| {
                name == *effect && passes.contains(&pass.ordinal)
            })
                || super::super::terrain_pair::model_pass(&name, pass.ordinal).is_some();
            let pxm = name == "standard_2lyr_pxm" && pass.ordinal == 0;
            let interior = INTERIORS.contains(&name.as_ref());
            let two_layer = (interior || TWO_LAYER.contains(&name.as_ref()))
                && matches!(pass.ordinal, 4 | 5 | 21)
                && !(name == "standard_2lyr_fabric_pxm" && pass.ordinal == 4);
            // Attempt every fast-launch pair. The model lowerer owns list
            // recognition and reports unsupported forms in the result column.
            if variation.is_none() && !target && !pxm && !two_layer && !four_layer
                && !sv_shader::ngg::is_fast_launch(&input)
            {
                continue;
            }
            let hash = sv_shader::fnv1a64(input.code);
            let standard = two_layer || (LAYERED.contains(&name.as_ref()) && matches!(pass.ordinal, 20 | 21));
            // The identical mesh can carry a different fragment program.
            // Check negative pairs even if pixel lowering fails first.
            let negative_pair = matches!(id.ordinal, 2670 | 2671) && !standard && variation.is_none();
            let negative_ps = fragment.filter(|_| negative_pair)
                .map(|ps| sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, ps))
                .transpose();
            if let Ok(Some(ps)) = &negative_ps {
                ensure!(super::super::material_bind::model_pair(&name, pass.ordinal, &input, ps).is_none(),
                    "unexpected model material claim {name} pass {}", pass.ordinal);
            }
            if target {
                terrain[terrain_index][pass.ordinal] = Some((id.family, id.ordinal, hash));
            }
            if variation.is_none() && pass.ordinal == 0 && id.family == 0
                && matches!(id.ordinal, 733 | 847 | 1142 | 2887 | 5276)
                && matches!(sv_shader::ngg::model_list_selector(&input), Ok(Some(_)))
            {
                siblings.insert(id.ordinal);
            }
            let mut layout = Layout::default();
            let mut clear = String::from("-");
            let mut claims = String::from("-");
            let check = (|| -> Result<()> {
                let enabled = EnabledShaderFeatures::default();
                if variation.is_some() {
                    totals[2] += 1;
                    let shader = lower_pass_stage_with_features(&ready, &pass.stages, id, enabled)?;
                    layout.add(&shader);
                    if id.ordinal == 656 {
                        super::super::model_cull::contract(&shader)?;
                    }
                    totals[3] += 1;
                    return Ok(());
                }
                totals[0] += 1;
                let _ = negative_ps?;
                let direct = super::super::terrain_pair::by_pass(&name, pass.ordinal);
                let selection = if direct.is_some() {
                    mesh_draw::Selection::Direct
                } else {
                    mesh_draw::Selection::Model
                };
                let mesh = mesh_draw::lower_mesh_variant(&ready, &pass.stages, enabled, selection)?;
                for stage in &mesh.stages {
                    layout.add(&stage.lowered);
                }
                clear = format!("{:x?}", mesh.required_zero_user_bits);
                // Slot identities are stable within each pass. Live descriptors
                // and the resource lifetimes behind them require a title run.
                let mut slots = std::collections::BTreeMap::new();
                let link = link_graphics_pass(
                    &ready,
                    effect,
                    "model census",
                    pass.ordinal,
                    &mut |class, hash| {
                        let next = (slots.len() + 1) as u16;
                        *slots.entry((class, hash)).or_insert(next << 2)
                    },
                )?;
                let user = PassUserData::from_link_bytes(link.user)?;
                let programs: Vec<_> = mesh.stages.iter().map(|stage| stage.program()).collect();
                let mut plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
                let samplers = super::mesh_samplers::claim(&user, &mut plan, &programs)?;
                claims = format!("{:?}", plan.owner_claims);
                if let Some(pair) = direct {
                    let ps = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, fragment.context("terrain PS")?)?;
                    ensure!(super::super::terrain_pair::by_stages(&input, &ps) == Some(pair), "wrong direct terrain pair");
                    let kind = super::super::material_bind::model_pair(&name, pass.ordinal, &input, &ps)
                        .context("direct terrain material record not established")?;
                    let _layout = super::model_material::claim(&mut plan, &mesh, kind)?;
                    let pages = super::model_material::terrain_strides(&plan)?;
                    let push = super::proxy_primary::pack_with_strides(&plan, 0, Some(0), Some(pages), |_, original| {
                        ensure!(matches!(original, 0 | 2), "unknown terrain mesh stride {original}");
                        Ok(4)
                    })?;
                    super::proxy_primary::finish_push(&mut plan, push)?;
                    ensure!(plan.owner_claims.is_empty(), "direct terrain owners {:?}", plan.owner_claims);
                    claims = "direct terrain layout".into();
                    totals[1] += 1;
                    return Ok(());
                }
                let (bound, _) = super::proxy_bank::claim_model(&plan, &mesh.mesh().lowered)?;
                if target && pass.ordinal == 0 {
                    ensure!(bound.owner_claims.is_empty(), "unserved {:?}", bound.owner_claims);
                    traced[terrain_index] = true;
                }
                // 0009B250 tests each recipient independently. The terrain
                // selector is shared but its material offset is pixel-only.
                if four_layer || standard || (name == "structure_lod_wetness" && pass.ordinal <= 2)
                    || (target && matches!(pass.ordinal, 1..=3)) {
                    use super::super::material_bind::{ModelLayout, model_pair};
                    let ps = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, fragment.context("model material PS")?)?;
                    let kind = model_pair(&name, pass.ordinal, &input, &ps).context("unverified model pair")?;
                    if standard {
                        let (words, layered) = match name.as_ref() {
                            "standard_retroreflection" | "standard_emissive_layer" => (7, 3),
                            _ if TWO_LAYER.contains(&name.as_ref()) => (12, 3),
                            "standard_dirt" | "standard_dirt_pxm" | "standard_fabric_dirt"
                            | "standard_fabric_pxm_dirt" | "standard_doublesided_dirt" | "standard_doublesided_dirt_secmo"
                            | "standard_dirt_secmo" | "standard_dirt_cutout" | "standard_dirt_cutout_ground"
                            | "standard_dirt_cutout_secmo" | "standard_dirt_ground" | "standard_dirt_pxm_ground"
                            | "standard_glints_dirt" | "standard_window" | "standard_window_ground" => (7, 4),
                            "standard_anisotropy_dirt" | "standard_emissive_layer_dirt" => (8, 4),
                            "standard_anisotropy" | "standard_anisotropy_secmo" | "standard_fabric_anisotropy" => (7, 3),
                            "standard_anisotropy_dirt_plus_normal" => (9, 4),
                            _ => (6, 3),
                        };
                        let expected_kind = match name.as_ref() {
                            "standard_interior" | "standard_pxm_interior" => ModelLayout::SingleInterior,
                            _ if interior => ModelLayout::Interior,
                            _ => ModelLayout::Layered { words, layered },
                        };
                        ensure!(kind == expected_kind, "wrong model span {name}");
                        let mut fixed: Vec<_> = samplers.iter().map(|&(_, slot, cmp)| (slot, cmp)).collect();
                        fixed.sort_unstable();
                        let mut expected = vec![(66, false), (67, false), (75, false), (82, false)];
                        if two_layer {
                            expected.pop(); // no sampler 82
                            if pass.ordinal == 21 { expected.insert(0, (65, false)); }
                        }
                        // PS3129/3130 and PS3874/3875 also load sampler 64 at A50.
                        if name.ends_with("_ground") && (!two_layer || pass.ordinal != 21) {
                            expected.insert(0, (64, false));
                        }
                        ensure!(fixed == expected, "unexpected {name} sampler slots {fixed:?}");
                    }
                    if four_layer {
                        ensure!(kind == ModelLayout::FourLayer, "missing four-layer material");
                    }
                    if target {
                        let words = [4, 8][terrain_index];
                        ensure!(kind == ModelLayout::Grass { words }, "{name} wetness width mismatch");
                    } else {
                        ensure!(!matches!(kind, ModelLayout::Grass { .. }), "unexpected grass material");
                    }
                    ensure!(crate::startup_native_pass_slots::linked_scalar_window(&link.user)
                        .is_some_and(|(base, count)| base == 10 && count >= 2), "missing model scalar window");
                    let mut joined = bound.clone();
                    let _layout = super::model_material::claim(&mut joined, &mesh, kind)?;
                    // Match mesh_route's ordering. A claim reserves explicit banks but
                    // must still pass through the automatic slot resolver before the
                    // material supplies those writes. Null views exercise the boundary
                    // without purporting to verify live image ownership.
                    let views: Vec<_> = link.keys().into_iter()
                        .map(|key| (key, crate::startup_reader_draws::SlotView::Null)).collect();
                    let request = crate::startup_reader_draws::PipelineRequest {
                        image: 0, ctx: 0, pass: 0, recipe: 0, primitive: 4,
                        call: crate::startup_reader_draws::DrawCall::Auto {
                            vertex_count: 1, first_vertex: 0, instances: 1,
                        },
                        index_type: None, color_formats: &[], depth_format: ash::vk::Format::UNDEFINED,
                        extent: ash::vk::Extent2D::default(), slots: &views,
                    };
                    let joined = binder::bind_request_views(&request, &programs, joined)
                        .context("automatic views before explicit model material writes")?;
                    let pushes = super::model_material::push(&joined, 0x1000_0000, kind)?;
                    ensure!(pushes.len() == 2 && pushes.iter().all(|(_, _, bytes)|
                        bytes[40..44] == 0x1000_0000u32.to_le_bytes() && bytes[44..48] == [0; 4]), "model material push");
                    for stage in &mesh.stages {
                        let linked = joined.stage(stage.flags)?;
                        let code = binder::relocate(&stage.lowered.spirv, &linked.remap, linked.push_offset)?;
                        let report = sv_shader::harness::spvcheck::check_module(&code);
                        ensure!(report.ok(), "model SPIR-V structure: {:?}", report.errors);
                    }
                    if standard || four_layer {
                        covered.insert((name.to_string(), pass.ordinal));
                    } else {
                        wetness.insert((name.to_string(), pass.ordinal));
                    }
                }
                if pxm {
                    ensure!((id.family, id.ordinal, hash) == (0, 2715, 0xe68f_78d0_2195_ba4f),
                        "changed standard_2lyr_pxm pass zero");
                    ensure!(bound.owner_claims.is_empty(), "unserved {:?}", bound.owner_claims);
                    layered = true;
                }
                totals[1] += 1;
                Ok(())
            })();
            if four_layer && let Err(e) = &check {
                terrain_errors.push(format!("four-layer {name} pass {}: {e:#}", pass.ordinal));
            }
            let result = match check {
                Ok(()) if variation.is_some() => "lowered".to_owned(),
                Ok(()) => "planned".to_owned(),
                Err(err) => format!("{err:#}").replace(['\t', '\n', '\r'], " "),
            };
            writeln!(
                report,
                "{name}\t{}\t{variation:?}\t{}-{}\t{:?}\t{hash:016x}\t{}\t{}\t{}\t{clear}\t{claims}\t{result}",
                pass.ordinal, id.family, id.ordinal, fragment.map(|f| f.ordinal),
                layout.groups.join("; "), layout.pushes.join("; "), layout.bindings.join("; ")
            )?;
            if name == "standard_uber_4lyr_dpm_dfm_dm_hbb" && id.family == 0
                && let Some(ps) = fragment && ps.family == 1
            {
                lds_candidates.insert((pass.ordinal, id.ordinal, ps.ordinal));
            }
        }
    }
    report.flush()?;
    for pair in [(9, 5142, 5116), (11, 5142, 5116), (13, 5143, 5117)] {
        ensure!(lds_candidates.contains(&pair),
            "missing standard_uber_4lyr_dpm_dfm_dm_hbb candidate {pair:?} in {lds_candidates:?}");
    }
    for pair in &super::super::terrain_pair::MODELS {
        for &ordinal in pair.passes {
            if !covered.contains(&(pair.effect.to_string(), ordinal)) {
                terrain_errors.push(format!("missing ordinary terrain {} pass {ordinal}", pair.effect));
            }
        }
    }
    ensure!(terrain_errors.is_empty(), "{}", terrain_errors.join(" | "));
    eprintln!("model census [candidates, planned, compute, lowered] {totals:?}");
    ensure!(terrain.iter().flatten().all(Option::is_some), "terrain coverage {terrain:?}");
    ensure!(
        terrain[0][0] == Some((0, 6303, 0x5aa8_505e_22d5_f40c))
            && terrain[1][0] == Some((0, 6294, 0x5aa8_505e_22d5_f40c)),
        "unexpected terrain pass zero: {:x?}", terrain
    );
    ensure!(traced == [true; 2] && totals[3] == 10, "missing job 70 model bank or compute plan");
    ensure!(siblings == [733, 847, 1142, 2887, 5276].into_iter().collect(),
        "missing scheduled model list sibling in {siblings:?}");
    for (name, passes) in FOUR_LAYER_RIPPLE {
        for pass in passes {
            ensure!(covered.contains(&(name.to_owned(), pass)), "missing four-layer {name} pass {pass}");
        }
    }
    for name in LAYERED {
        for pass in [20, 21] {
            ensure!(covered.contains(&(name.to_owned(), pass)), "missing {name} pass {pass} material");
        }
    }
    for (name, start) in [("structure_lod_wetness", 0), (TERRAIN, 1), (TERRAIN_TWO, 1)] {
        for pass in start..start + 3 {
            ensure!(wetness.contains(&(name.to_owned(), pass)), "missing {name} pass {pass} material");
        }
    }
    for pass in [4, 5, 21] {
        for name in INTERIORS {
            ensure!(covered.contains(&(name.to_owned(), pass)), "missing {name} pass {pass} material");
        }
        for &name in TWO_LAYER {
            if name == "standard_2lyr_fabric_pxm" && pass == 4 { continue; }
            ensure!(covered.contains(&(name.to_owned(), pass)), "missing {name} pass {pass} material");
        }
    }
    ensure!(layered, "missing standard_2lyr_pxm pass zero plan");
    ensure!(compute == [true; 10], "selector zero coverage {compute:?}");
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_two_layer_fabric() -> Result<()> {
    let ready = EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let name = "standard_2lyr_fabric_anisotropy";
    let effect = ready.effect(name).context("missing fabric effect")?;
    for (ordinal, pair) in [(4, (2752, 3054)), (5, (2753, 3055))] {
        let pass = effect.passes.iter().find(|p| p.ordinal == ordinal).context("missing fabric pass")?;
        let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else {
            anyhow::bail!("missing fabric stage pair");
        };
        assert_eq!((vertex.ordinal, pixel.ordinal), pair);
        let ms = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
        let ps = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *pixel)?;
        let kind = super::super::material_bind::model_pair(name, ordinal, &ms, &ps)
            .context("unclaimed fabric stage pair")?;
        let mut slots = std::collections::BTreeMap::new();
        let link = link_graphics_pass(&ready, effect, name, ordinal, &mut |class, hash| {
            let next = (slots.len() + 1) as u16;
            *slots.entry((class, hash)).or_insert(next << 2)
        })?;
        let user = PassUserData::from_link_bytes(link.user)?;
        let mesh = mesh_draw::lower_mesh_variant(
            &ready, &pass.stages, EnabledShaderFeatures::default(), mesh_draw::Selection::Model,
        )?;
        let programs: Vec<_> = mesh.stages.iter().map(|stage| stage.program()).collect();
        let mut plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
        let _samplers = super::mesh_samplers::claim(&user, &mut plan, &programs)?;
        let (mut joined, _) = super::proxy_bank::claim_model(&plan, &mesh.mesh().lowered)?;
        let _layout = super::model_material::claim(&mut joined, &mesh, kind)?;
        for stage in &mesh.stages {
            validate_stage(&stage.lowered.spirv).with_context(|| format!("fabric {ordinal} {:?}", stage.flags))?;
        }
    }
    Ok(())
}
