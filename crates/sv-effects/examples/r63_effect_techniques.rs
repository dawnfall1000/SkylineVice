//! r63 registry dev tool (CPU only, no GPU/title): for each effect named on the command
//! line, print every technique (ordinal, name, `name_hash` = the `+C80` key the registry
//! publishes), its pass rows and the stage ids each pass selects. Join the `STAGE` rows with
//! `target/census/r43-shader-failures-j1.tsv` (family 5 = CS, 0 = VS, 1 = PS; ordinal) to
//! see whether a technique's programs are in the sv-shader failure census.
//!   cargo run -p sv-effects --example r63_effect_techniques -- vfx_proj_decal_hit_detection
//!   cargo run -p sv-effects --example r63_effect_techniques -- --init im
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one, decode_mode_zero, name_hash};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};

fn main() -> anyhow::Result<()> {
    let mut file = sv_core::dump::open_shaders_rpf()?;
    let mut names = std::env::args().skip(1).peekable();
    let init = names.next_if(|arg| arg == "--init").is_some();
    let (offset, len, path) = if init {
        (0x0e98_0000, 0x1a433c, "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb")
    } else {
        (0x40000, 0x0E90_0DBF, "platform:/shaders/v2/fxdb/sga_ps5.fxdb")
    };
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; len];
    file.read_exact(&mut bytes)?;
    let member = MountedMember {
        expected_path: path, opened_path: path, logical_len: len, extended_stages: false,
    };
    let decoded = if init {
        decode_mode_zero(member, bytes.into())
    } else {
        decode_mode_one(member, bytes)
    };
    let db = Arc::new(decoded.map_err(|e| anyhow::anyhow!("decode: {e:?}"))?);
    for name in names {
        let ready = match EffectReadiness::build_for_effect(Arc::clone(&db), false, &name) {
            Ok(r) => r,
            Err(e) => {
                println!("REFUSED\t{name}\t{:#x}\t{}", e.offset, e.reason);
                continue;
            }
        };
        let Some(effect) = ready.effect(&name) else {
            println!("ABSENT\t{name}");
            continue;
        };
        let b = ready.catalog().bytes();
        println!("EFFECT\t{name}\t{:08x}\tordinal {}\ttechniques {}\tpasses {}", name_hash(name.as_bytes()),
            effect.ordinal, effect.techniques.len(), effect.passes.len());
        for t in &effect.techniques {
            let tname = String::from_utf8_lossy(&b[t.name.clone()]);
            println!("TECH\t{name}\t{}\t{:08x}\t{tname}\tpasses {:?}", t.ordinal, name_hash(&b[t.name.clone()]), t.passes);
            for p in t.passes.clone() {
                let pass = &effect.passes[p];
                let stages = match &pass.stages {
                    PassStages::Graphics { vertex, fragment, .. } => format!(
                        "graphics vs {}-{} ps {}",
                        vertex.family, vertex.ordinal,
                        fragment.map_or("-".into(), |f| format!("{}-{}", f.family, f.ordinal))
                    ),
                    PassStages::Compute(s) => format!("compute {}-{}", s.family, s.ordinal),
                    PassStages::Unlowered(r) => format!("unlowered ({r})"),
                };
                println!("STAGE\t{name}\t{}\t{tname}\t{p}\t{stages}", t.ordinal);
            }
        }
    }
    Ok(())
}
