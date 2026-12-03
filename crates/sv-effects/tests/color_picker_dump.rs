//! Development tool, not a check: writes the two mounted ColorPicker stage payloads to
//! `SKYLINEVICE_DUMP_DIR` for offline ISA decoding (tools/ps5-color-picker). Nothing it
//! writes is committed. `cargo test -p sv-effects --test color_picker_dump -- --ignored`
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};

#[test]
#[ignore = "requires the local retail shaders.rpf dump and SKYLINEVICE_DUMP_DIR"]
fn dump_color_picker_stages() -> anyhow::Result<()> {
    let path = std::env::var("SKYLINEVICE_SHADERS_RPF").unwrap_or_else(|_| "G:/GTAVIPS5/shaders.rpf".into());
    let out = std::env::var("SKYLINEVICE_DUMP_DIR")?;
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0e90_0dbf];
    file.read_exact(&mut bytes)?;
    let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = Arc::new(decode_mode_one(
        MountedMember { expected_path: member, opened_path: member, logical_len: bytes.len(), extended_stages: false },
        bytes,
    )?);
    let ready = EffectReadiness::build_for_effect(Arc::clone(&db), false, "ColorPicker")?;
    let effect = ready.effect("ColorPicker").unwrap();
    for v in 0..2 {
        let PassStages::Compute(id) = effect.pass(0, v).unwrap().stages else { panic!("not compute") };
        let program = ready.stage(id).unwrap().program.as_ref().unwrap();
        std::fs::write(format!("{out}/stage{v}.code"), &db.bytes()[program.code.clone()])?;
    }
    Ok(())
}
