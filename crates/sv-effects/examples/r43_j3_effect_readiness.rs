//! r43-j3 dev tool (CPU only, no GPU/title): decode the local mounted FXDB and run
//! `EffectReadiness::build_for_effect` for each effect name given on the command line
//! (or the water/terrain/PED registry callers when none are given). Prints one line per name.
//!   cargo build -p sv-effects --example r43_j3_effect_readiness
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
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    if names.is_empty() {
        names = ["water_vehicle_related", "water", "water_clip_fx", "waterTex", "terrain_virtual_texture", "ped_skinning_cs"]
            .map(String::from)
            .to_vec();
    }
    for name in names {
        match EffectReadiness::build_for_effect(Arc::clone(&db), false, &name) {
            Ok(r) => {
                let e = r.effect(&name);
                println!("OK {name} techniques={:?}", e.map(|e| e.techniques.len()));
            }
            Err(e) => println!("ERR {name}: {e:?}"),
        }
    }
    Ok(())
}
