//! Mounted retail census. Keep the candidate filter deliberately broader than
//! the runtime selector proof. Report refusals for every linked variation.
use super::{
    EffectReadiness, EnabledShaderFeatures, PassStages, PassUserData, binder, mesh_draw,
    proxy_bank, proxy_contract,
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
            let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex)?;
            if !sv_shader::ngg::is_fast_launch(&input) {
                continue;
            }
            totals[0] += 1;
            let bit_test = |b| {
                input
                    .code
                    .chunks_exact(4)
                    .any(|w| w[1..] == [b, 0x0d, 0xbf])
            };
            if !(bit_test(0x9c) && bit_test(0x9b)) {
                continue;
            }
            totals[1] += 1;
            let offsets = proxy_contract::offsets(&ready, effect, pass);
            let fields = offsets
                .as_ref()
                .map(|(a, b)| format!("{a:x}\t{b:x}"))
                .unwrap_or_else(|_| "-\t-".into());
            let check = (|| -> Result<()> {
                let offsets = offsets?;
                let mesh = mesh_draw::lower_mesh_variant(
                    &ready,
                    &pass.stages,
                    EnabledShaderFeatures::default(),
                    mesh_draw::Selection::Proxy,
                )?;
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
                let plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
                proxy_bank::claim(&plan, &mesh.mesh().lowered, offsets)?;
                Ok(())
            })();
            let result = match check {
                Ok(()) => {
                    totals[2] += 1;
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
    eprintln!("proxy census [fast launch, candidates, planned] {totals:?}");
    ensure!(
        covered == [true; 3],
        "observed proxy pass coverage {covered:?}"
    );
    Ok(())
}
