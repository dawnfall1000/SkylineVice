use anyhow::{Context, Result};
use std::io::{Read, Seek, SeekFrom};
use sv_effects::{
    startup_effect_db::{MountedMember, decode_mode_one},
    startup_effect_readiness::{EffectReadiness, PassStages},
};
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

fn main() -> Result<()> {
    let ready =
        EffectReadiness::build(mounted_models()?, false).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    writeln!(out, "effect\tpass\tstage\tname\tpixel\tpixel_name")?;
    for e in ready.effects() {
        let bytes = ready.catalog().bytes();
        let name = String::from_utf8_lossy(&bytes[e.name.clone()]);
        for p in &e.passes {
            let (a, b) = match p.stages {
                PassStages::Graphics {
                    vertex, fragment, ..
                } => (vertex, fragment),
                PassStages::Compute(id) => (id, None),
                PassStages::Unlowered(_) => continue,
            };
            let label = |id| -> Result<_> {
                let stage = ready.stage(id).context("missing stage")?;
                Ok(String::from_utf8_lossy(&bytes[stage.name.clone()]))
            };
            writeln!(
                out,
                "{name}\t{}\t{}-{}\t{}\t{}\t{}",
                p.ordinal,
                a.family,
                a.ordinal,
                label(a)?,
                b.map(|id| format!("{}-{}", id.family, id.ordinal))
                    .unwrap_or_default(),
                b.map(label).transpose()?.unwrap_or_default()
            )?;
        }
    }
    out.flush()?;
    Ok(())
}
