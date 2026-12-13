//! Complete pass inventory and offline shader probes. A probe deliberately
//! uses the generic compiler without owner-specific descriptor overrides.
use super::mounted_models;
use anyhow::{Result, ensure};
use std::collections::HashMap;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_zero};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};

#[path = "archive_stages.rs"]
mod archive_stages;

fn probe(ready: &EffectReadiness, pass: &PassStages, id: StageId) -> (&'static str, String) {
    let input = match sv_shader::fxdb::pass_stage_input(ready, pass, id) {
        Ok(input) => input,
        Err(e) => return ("adapter_error", format!("{e:#}")),
    };
    let mesh = sv_shader::ngg::is_fast_launch(&input);
    let kind = if mesh {
        "fast_launch"
    } else if sv_shader::ngg::is_ngg(&input) {
        "other_ngg"
    } else if id.family == 5 {
        "compute"
    } else if id.family == 1 {
        "pixel"
    } else {
        "vertex"
    };
    let opts = Default::default();
    let result = if mesh {
        sv_shader::ngg::mesh_lower::lower_mesh_stage(&input, &opts).map(|_| ())
    } else {
        sv_shader::lower(&input, &opts).map(|_| ())
    };
    (
        kind,
        match result {
            Ok(()) => "lowered".into(),
            Err(e) => format!("refused {e:#}"),
        },
    )
}

fn scan(ready: &EffectReadiness, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    archive_stages::write(ready, dir)?;
    let catalog = ready.catalog();
    let bytes = catalog.bytes();
    let mut report = BufWriter::new(std::fs::File::create(dir.join("passes.tsv"))?);
    writeln!(
        report,
        "effect_id\teffect\ttechnique_id\ttechnique\tvariation\tpass\tstages\trecord\tkind\tprimary\tfragment"
    )?;
    let mut cache = HashMap::new();
    ensure!(
        catalog.effects.len() == ready.effects().len(),
        "incomplete effects"
    );
    for (index, e) in ready.effects().iter().enumerate() {
        let raw = &catalog.effects[index];
        ensure!(
            index == e.ordinal
                && raw.name == e.name
                && raw.passes.len() == e.passes.len() * 24
                && raw.techniques.len() == e.techniques.len() * 4,
            "effect mismatch {index}"
        );
        let name = std::str::from_utf8(&bytes[e.name.clone()])?;
        let mut next = 0;
        for t in &e.techniques {
            let technique = std::str::from_utf8(&bytes[t.name.clone()])?;
            for (variation, ordinal) in t.passes.clone().enumerate() {
                let p = &e.passes[ordinal];
                ensure!(
                    ordinal == next
                        && ordinal == p.ordinal
                        && p.record.start == raw.passes.start + 24 * ordinal,
                    "pass mismatch {name} {ordinal}"
                );
                next += 1;
                let mut selected = vec![];
                for (family, ids) in e.local_stages.iter().enumerate() {
                    let selector = bytes[p.record.start + family] as usize;
                    if selector != 0 {
                        let id = ids[selector - 1];
                        selected.push(format!("{}-{}", id.family, id.ordinal));
                    }
                }
                let stages = if selected.is_empty() {
                    "-".into()
                } else {
                    selected.join(",")
                };
                let (kind, primary, fragment) = match &p.stages {
                    PassStages::Unlowered(reason) => ("unlowered", reason.to_string(), "-".into()),
                    other => {
                        // Pixel interpolants depend on the exact producer. Never cache
                        // by code hash or PS ordinal alone, even for identical code.
                        let (id, ps) = match other {
                            PassStages::Graphics {
                                vertex, fragment, ..
                            } => (*vertex, *fragment),
                            PassStages::Compute(id) => (*id, None),
                            _ => unreachable!(),
                        };
                        let (kind, primary) = cache
                            .entry((id, None))
                            .or_insert_with(|| probe(ready, other, id))
                            .clone();
                        let fragment = ps
                            .map(|ps| {
                                let (k, r) = cache
                                    .entry((ps, Some(id)))
                                    .or_insert_with(|| probe(ready, other, ps));
                                format!("{k} {r}")
                            })
                            .unwrap_or_else(|| "-".into());
                        (kind, primary, fragment)
                    }
                };
                let clean = |s: String| s.replace(['\t', '\r', '\n'], " ");
                writeln!(
                    report,
                    "{index}\t{name}\t{}\t{technique}\t{variation}\t{ordinal}\t{stages}\t{}\t{kind}\t{}\t{}",
                    t.ordinal,
                    p.record.start,
                    clean(primary),
                    clean(fragment)
                )?;
            }
        }
        ensure!(next == e.passes.len(), "unvisited passes for {name}");
    }
    report.flush()?;
    std::fs::write(dir.join("effects.count"), catalog.effects.len().to_string())?;
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_archive_coverage() -> Result<()> {
    let output =
        std::env::var_os("SV_ARCHIVE_CENSUS").unwrap_or_else(|| "target/archive-census".into());
    let root = Path::new(&output);
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x0e98_0000))?;
    let mut bytes = vec![0; 0x1a433c];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let init = decode_mode_zero(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes.into(),
    )
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    for (name, db) in [
        ("init", std::sync::Arc::new(init)),
        ("main", mounted_models()?),
    ] {
        let ready = EffectReadiness::build(db, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        scan(&ready, &root.join(name))?;
    }
    Ok(())
}
