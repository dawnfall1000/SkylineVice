use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one, name_hash};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};

#[test]
#[ignore = "requires the local retail shaders.rpf dump"]
fn color_picker_mounted_compute_contract() -> anyhow::Result<()> {
    let path = std::env::var("SKYLINEVICE_SHADERS_RPF")
        .unwrap_or_else(|_| "G:/GTAVIPS5/shaders.rpf".into());
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0e90_0dbf];
    file.read_exact(&mut bytes)?;
    let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = Arc::new(decode_mode_one(
        MountedMember {
            expected_path: member,
            opened_path: member,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )?);
    let ready = EffectReadiness::build_for_effect(Arc::clone(&db), false, "ColorPicker")?;
    let effect = ready.effect("ColorPicker").unwrap();
    assert_eq!(name_hash(&db.bytes()[effect.name.clone()]), 0x26b4_3b10);
    let [technique] = effect.techniques.as_slice() else {
        panic!("expected one technique");
    };
    assert_eq!(name_hash(&db.bytes()[technique.name.clone()]), 0x9e33_354b);
    assert_eq!(technique.passes, 0..2);
    assert!(effect.pass(0, 2).is_none());
    for (variation, (ordinal, stage_name, key, workgroup, lds, side)) in [
        (
            168,
            "ColorPicker:CS_Reduction_fed21e2b_Wrapped",
            0x737d_fdaa_bb0e_8cd8,
            [16, 16, 1],
            1024,
            1,
        ),
        (
            169,
            "ColorPicker:CS_SetPickedColors_eb6743fa_Wrapped",
            0x20b8_4abb_08d9_860d,
            [64, 1, 1],
            0,
            0,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let pass = effect.pass(0, variation).unwrap();
        let PassStages::Compute(id) = pass.stages else {
            panic!("expected compute");
        };
        assert_eq!(id, StageId { family: 5, ordinal });
        assert_eq!(db.bytes()[pass.record.start + 5], variation as u8 + 1);
        assert_eq!(pass.side_indices, [None, Some(side), None, None]);
        let stage = ready.stage(id).unwrap();
        assert_eq!(&db.bytes()[stage.name.clone()], stage_name.as_bytes());
        assert_eq!(stage.key, key);
        let reflection = &stage.program.as_ref().unwrap().reflection;
        let compute = reflection.compute.as_ref().unwrap();
        assert_eq!(compute.workgroup, workgroup);
        assert_eq!(compute.lds_dwords, lds);
        assert_eq!(reflection.srt_dwords, 2);
    }
    Ok(())
}
