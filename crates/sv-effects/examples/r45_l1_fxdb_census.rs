//! r45-l1 dev tool (CPU only, no GPU/title): decode the local mounted FXDB, run
//! `EffectReadiness::build_for_effect` for every effect and print the failures, then the
//! family/binary-type census of every stage that the effects named on the command line list.
//!   cargo build -p sv-effects --example r45_l1_fxdb_census
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
use sv_effects::startup_effect_readiness::EffectReadiness;

fn main() -> anyhow::Result<()> {
    let path = std::env::var("SKYLINEVICE_SHADERS_RPF").unwrap_or_else(|_| "G:/GTAVIPS5/shaders.rpf".into());
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = Arc::new(
        decode_mode_one(
            MountedMember { expected_path: path, opened_path: path, logical_len: bytes.len(), extended_stages: false },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("decode: {e:?}"))?,
    );
    let name_of = |r: std::ops::Range<usize>| String::from_utf8_lossy(&db.bytes()[r]).into_owned();
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut ok = 0;
    let mut unlowered: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut unlowered_effects: BTreeMap<String, usize> = BTreeMap::new();
    for effect in &db.effects {
        let name = name_of(effect.name.clone());
        println!("NAME\t{:08x}\t{name}", sv_effects::startup_effect_db::name_hash(name.as_bytes()));
        match EffectReadiness::build_for_effect(Arc::clone(&db), false, &name) {
            Ok(ready) => {
                ok += 1;
                for entry in ready.effects() {
                    for pass in &entry.passes {
                        if let sv_effects::startup_effect_readiness::PassStages::Unlowered(reason) = pass.stages {
                            *unlowered.entry(reason).or_default() += 1;
                            *unlowered_effects.entry(name.clone()).or_default() += 1;
                        }
                    }
                }
            }
            Err(e) => {
                *reasons.entry(e.reason).or_default() += 1;
                println!("FAIL\t{name}\t{:#x}\t{}", e.offset, e.reason);
            }
        }
    }
    println!("TOTAL\t{}\tok {ok}", db.effects.len());
    for (r, n) in &reasons {
        println!("REASON\t{n}\t{r}");
    }
    println!("UNLOWERED_EFFECTS\t{}", unlowered_effects.len());
    for (r, n) in &unlowered {
        println!("UNLOWERED\t{n}\t{r}");
    }
    for (e, n) in &unlowered_effects {
        println!("UNLOWERED_EFFECT\t{e}\t{n}");
    }
    let mut global: BTreeMap<(usize, Option<u8>), usize> = BTreeMap::new();
    for (family, stages) in db.stages.iter().enumerate() {
        for stage in stages {
            *global.entry((family, stage.program.as_ref().map(|p| p.binary_type))).or_default() += 1;
        }
    }
    for ((f, t), n) in &global {
        println!("STAGES\tfamily {f}\tbinary_type {t:?}\t{n}");
    }
    for name in std::env::args().skip(1) {
        let Some(effect) = db.effect(&name) else {
            println!("ABSENT\t{name}");
            continue;
        };
        match sv_effects::startup_effect_params::layout(db.bytes(), effect) {
            Ok(layout) => println!(
                "LAYOUT\t{name}\tok\tside_flag {}\tpass block {} bytes",
                layout.side_flag,
                sv_effects::startup_effect_params::pass_block(db.bytes(), effect, &layout).len()
            ),
            Err(e) => println!("LAYOUT\t{name}\terr\t{e:#}"),
        }
        for (family, indices) in effect.family_indices.iter().enumerate() {
            for (local, &index) in indices.iter().enumerate() {
                let stage = &db.stages[family][index as usize];
                println!(
                    "STAGE\t{name}\tfamily {family}\tlocal {}\tordinal {index}\tflags {:#x}\ttype {:?}\theader {:#x?}\t{}",
                    local + 1,
                    stage.flags,
                    stage.program.as_ref().map(|p| p.binary_type),
                    stage.program.as_ref().map(|p| p.header.start),
                    name_of(stage.name.clone())
                );
            }
        }
        let bytes = db.bytes();
        let (rows, _) = bytes[effect.passes.clone()].as_chunks::<24>();
        for (i, row) in rows.iter().enumerate() {
            println!("PASS\t{name}\t{i}\t{:02x?}", row);
        }
        for row in bytes[effect.techniques.clone()].chunks_exact(4) {
            let word = u32::from_le_bytes(row.try_into()?);
            let s = effect.technique_names.start + (word & 0x7fff) as usize;
            let t = bytes[s..].split(|&b| b == 0).next().unwrap();
            println!(
                "TECH\t{name}\t{}\tfirst {}\tcount {}",
                String::from_utf8_lossy(t),
                (word >> 15) & 0x1ff,
                word >> 24
            );
        }
    }
    Ok(())
}
