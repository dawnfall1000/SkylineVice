//! Offline direct lowering only. The first matching pass represents a stage pair.
//! Neither its bindings nor a live draw are proved by successful translation.
use super::{EffectReadiness, EnabledShaderFeatures, PassStages, mesh_draw, proxy_contract};
use anyhow::{Result, ensure};
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

// Optional offline gate for the actual paired mesh/fragment output. Keep
// title variants off disk. The driver-facing relocated modules and descriptor
// plan are checked separately when a material owner claims a draw.
fn validate_stages(tool: &std::ffi::OsStr, pass: &mesh_draw::MeshPass) -> Result<()> {
    use std::process::{Command, Stdio};
    for stage in &pass.stages {
        let bytes = sv_shader::harness::spvcheck::bytes_from_words(&stage.lowered.spirv);
        let mut child = Command::new(tool)
            .args(["--target-env", "vulkan1.3", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let sent = child.stdin.take().expect("piped validator stdin").write_all(&bytes);
        let result = child.wait_with_output()?;
        ensure!(result.status.success(), "spirv-val {:?} {}: {}", stage.flags, result.status,
            String::from_utf8_lossy(&result.stderr).trim());
        sent?;
    }
    Ok(())
}

fn mounted_base() -> Result<EffectReadiness> {
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = decode_mode_one(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )
    .map_err(|e| anyhow::anyhow!("decode: {e:?}"))?;
    EffectReadiness::build(std::sync::Arc::new(db), false).map_err(|e| anyhow::anyhow!("{e:?}"))
}

// Mirror the broad discovery filters, not the stricter live owner checks.
fn covered_elsewhere(name: &str, pass: usize, input: &sv_shader::StageInput<'_>) -> Result<bool> {
    let bit_test = |b| {
        input
            .code
            .chunks_exact(4)
            .any(|w| w[1..] == [b, 0x0d, 0xbf])
    };
    Ok((name == "terrain_lod_grass_wetness" && pass < 4)
        || (name == "standard_2lyr_pxm" && pass == 0)
        || (matches!(name, "standard_2lyr_pxm" | "standard_2lyr_pxm_interior")
            && matches!(pass, 4 | 5 | 21))
        || (bit_test(0x9c) && bit_test(0x9b))
        || proxy_contract::cleared(input).is_some()
        || input
            .code
            .windows(4)
            .any(|w| w == 0x0011_000au32.to_le_bytes())
        || sv_shader::ngg::model_list_selector(input)?.is_some())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_direct_family() -> Result<()> {
    // Explicit lists override all heuristics and retain first-handout order.
    let requested = std::env::var_os("SKYLINEVICE_DIRECT_STAGES")
        .map(std::fs::read_to_string)
        .transpose()?;
    let validator = std::env::var_os("SV_DIRECT_SPIRV_VAL");
    let ready = mounted_base()?;
    let mut pairs = HashMap::new();
    let mut order = Vec::new();
    let mut excluded = HashSet::new();
    for effect in ready.effects() {
        let name = String::from_utf8_lossy(&ready.catalog().bytes()[effect.name.clone()]);
        for pass in &effect.passes {
            let PassStages::Graphics {
                vertex, fragment, ..
            } = &pass.stages
            else {
                continue;
            };
            let mut key = format!("{}-{}", vertex.family, vertex.ordinal);
            if let Some(ps) = fragment {
                key.push_str(&format!(",{}-{}", ps.family, ps.ordinal));
            }
            if requested.is_none() {
                let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
                if !sv_shader::ngg::is_fast_launch(&input)
                    || covered_elsewhere(&name, pass.ordinal, &input)?
                {
                    excluded.insert(key);
                    continue;
                }
            }
            pairs.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                (name.clone(), pass, *vertex, *fragment)
            });
        }
    }
    if let Some(list) = requested {
        let mut seen = HashSet::new();
        order = list
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && seen.insert(*s))
            .map(str::to_owned)
            .collect();
    } else {
        order.retain(|pair| !excluded.contains(pair));
    }
    ensure!(!order.is_empty(), "no direct stage sets selected");
    let output = std::env::var_os("SV_DIRECT_CENSUS")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("SV_MODEL_CENSUS")
                .map(|p| PathBuf::from(p).with_file_name("direct.tsv"))
        });
    let mut report: Box<dyn Write> = match output {
        Some(path) => Box::new(BufWriter::new(std::fs::File::create(path)?)),
        None => Box::new(std::io::sink()),
    };
    writeln!(report, "effect\tpass\tstage\tfragment\tcode_hash\tresult")?;
    let mut lowered = 0;
    let mut absent = 0;
    let mut invalid = 0usize;
    for key in &order {
        let Some((name, pass, vertex, fragment)) = pairs.get(key) else {
            absent += 1;
            let (stage, pixel) = key.split_once(',').unwrap_or((key.as_str(), ""));
            let ps = pixel
                .strip_prefix("1-")
                .map(|n| format!("Some({n})"))
                .unwrap_or("None".into());
            writeln!(
                report,
                "-\t-\t{stage}\t{ps}\t-\tno matching base graphics pass"
            )?;
            continue;
        };
        let mut hash = String::from("-");
        let result =
            sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex).and_then(|input| {
                hash = format!("{:016x}", sv_shader::fnv1a64(input.code));
                mesh_draw::lower_mesh_variant(
                    &ready,
                    &pass.stages,
                    EnabledShaderFeatures::default(),
                    mesh_draw::Selection::Direct,
                )
            });
        let result = result.and_then(|pass| {
            if let Some(tool) = &validator {
                if let Err(error) = validate_stages(tool, &pass) {
                    invalid += 1;
                    return Err(error.context("external stage validation"));
                }
            }
            Ok(pass)
        });
        let outcome = match result {
            Ok(_) => {
                lowered += 1;
                "lowered".to_owned()
            }
            Err(error) => format!("{error:#}").replace(['\t', '\r', '\n'], " "),
        };
        writeln!(
            report,
            "{name}\t{}\t{}-{}\t{:?}\t{hash}\t{outcome}",
            pass.ordinal,
            vertex.family,
            vertex.ordinal,
            fragment.map(|ps| ps.ordinal)
        )?;
    }
    report.flush()?;
    eprintln!(
        "direct census: {lowered}/{} lowered, {absent} absent",
        order.len()
    );
    ensure!(invalid == 0, "{invalid} lowered pairs failed external stage validation");
    ensure!(absent < order.len(), "no requested pair in mounted base");
    Ok(())
}
