//! Inventory the whole mounted catalog independently of effect and pass use.
//! A ready stage has native reflection, not necessarily a Vulkan pipeline.
use anyhow::{Context, Result, bail, ensure};
use std::fmt::Write;
use std::path::Path;
use sv_effects::startup_effect_readiness::{EffectReadiness, StageId};

fn field(text: &str) -> String {
    text.replace(['\t', '\r', '\n', '\0'], " ")
}

pub(super) fn write(ready: &EffectReadiness, dir: &Path) -> Result<()> {
    let catalog = ready.catalog();
    let bytes = catalog.bytes();
    // Validate every family before publishing the report. In particular a
    // readiness object restricted to a single effect may have ordinal holes.
    let mut report = String::from(
        "stage\tname\tkey\tcode_hash\tstate\treason\twrapper_start\twrapper_len\tcode_start\tcode_len\tbinary_type\n",
    );
    for (family, stages) in catalog.stages.iter().enumerate() {
        let family = u8::try_from(family)?;
        for (ordinal, raw) in stages.iter().enumerate() {
            let id = StageId {
                family,
                ordinal: u32::try_from(ordinal)?,
            };
            let stage = ready
                .stage(id)
                .with_context(|| format!("missing readiness for stage {family}-{ordinal}"))?;
            ensure!(
                stage.id == id
                    && stage.name == raw.name
                    && stage.key == raw.key
                    && stage.wrapper == raw.wrapper
                    && stage.flags == raw.flags,
                "catalog identity mismatch for stage {family}-{ordinal}"
            );
            let name = bytes
                .get(raw.name.clone())
                .with_context(|| format!("invalid name for stage {family}-{ordinal}"))?;
            let wrapper = bytes
                .get(raw.wrapper.clone())
                .with_context(|| format!("invalid wrapper for stage {family}-{ordinal}"))?;
            let (state, reason) = match (&raw.program, &stage.program, stage.unlowered) {
                (Some(program), Some(native), None) => {
                    ensure!(
                        program.code == native.code
                            && program.header == native.header
                            && program.binary_type == native.binary_type,
                        "program mismatch for stage {family}-{ordinal}"
                    );
                    ("ready", "-")
                }
                (Some(program), None, Some(refusal))
                    if program.binary_type == refusal.binary_type =>
                {
                    ("unlowered", refusal.reason)
                }
                (None, None, None) => ("retail_skip", "-"),
                _ => bail!("inconsistent readiness state for stage {family}-{ordinal}"),
            };
            // Reflection can fail even when the complete retail program is present.
            let (hash, start, len, binary) = if let Some(program) = &raw.program {
                let code = &program.code;
                ensure!(
                    raw.wrapper.start <= program.header.start
                        && program.header.start < program.header.end
                        && program.header.end == code.start
                        && code.start < code.end
                        && code.end == raw.wrapper.end,
                    "invalid program extent for stage {family}-{ordinal}"
                );
                let hash = sv_shader::fnv1a64(&bytes[code.clone()]);
                (
                    format!("{hash:016x}"),
                    code.start.to_string(),
                    code.len(),
                    program.binary_type.to_string(),
                )
            } else {
                ("-".into(), "-".into(), 0, "-".into())
            };
            writeln!(
                report,
                "{family}-{ordinal}\t{}\t{:016x}\t{hash}\t{state}\t{}\t{}\t{}\t{start}\t{len}\t{binary}",
                field(&String::from_utf8_lossy(name)),
                raw.key,
                field(reason),
                raw.wrapper.start,
                wrapper.len()
            )?;
        }
        let next = StageId {
            family,
            ordinal: u32::try_from(stages.len())?,
        };
        ensure!(
            ready.stage(next).is_none(),
            "extra readiness stage {next:?}"
        );
    }
    let path = dir.join("stages.tsv");
    std::fs::write(&path, report).with_context(|| format!("write {}", path.display()))
}
