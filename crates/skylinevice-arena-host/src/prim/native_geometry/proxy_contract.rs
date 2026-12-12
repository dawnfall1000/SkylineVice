//! The two fields in the global mesh block are located by semantic, not
//! by descriptor ordinal. The same array and queue move between pass tables.
use crate::startup_effect_readiness::{
    EffectReadiness, EffectReadinessEntry, PassReadiness, SideSource,
};
use anyhow::{Context, Result, ensure};

const SELECTION: u32 = 0x7b09_bd38;
const QUEUE_CONFIG: u32 = 0x0048_742c;

fn global_fields(record: &[u8]) -> Result<(u32, u32)> {
    let header = record.get(..24).context("short proxy global side record")?;
    let size = u16::from_le_bytes([header[8], header[9]]) as u32 * 8;
    let entries = record
        .get(24..24 + 8 * header[10] as usize)
        .context("truncated proxy table A")?;
    let mut fields = [None; 2];
    for entry in entries.chunks_exact(8) {
        let hash = u32::from_le_bytes(entry[..4].try_into()?);
        let index = match hash {
            SELECTION => 0,
            QUEUE_CONFIG => 1,
            _ => continue,
        };
        // Same raw qword field as 085146B0 / cook_side_record. Table A
        // contains 16-byte resources. No console descriptor is read.
        let offset = u32::from(u16::from_le_bytes([entry[6], entry[7]]) & 0x3ff) * 8;
        ensure!(offset + 16 <= size, "proxy field {hash:08x} exceeds block");
        ensure!(
            fields[index].replace(offset).is_none(),
            "ambiguous proxy field {hash:08x}"
        );
    }
    let [Some(selection), Some(queue)] = fields else {
        anyhow::bail!("missing primary list semantics in global block {fields:x?}");
    };
    ensure!(
        selection.abs_diff(queue) >= 16,
        "overlapping primary list fields"
    );
    Ok((selection, queue))
}

pub(super) fn offsets(
    ready: &EffectReadiness,
    effect: &EffectReadinessEntry,
    pass: &PassReadiness,
) -> Result<(u32, u32)> {
    let id = pass.side_indices[0].context("missing proxy global block")?;
    let range = match effect
        .side_records
        .get(usize::from(id))
        .context("missing proxy side record")?
    {
        SideSource::Inline(r) | SideSource::Shared { bytes: r, .. } => r.clone(),
    };
    global_fields(
        ready
            .catalog()
            .bytes()
            .get(range)
            .context("proxy side range")?,
    )
}

// 001AE178 clears USER[10] before selecting the shared or private command.
// In this family s18 holds USER[10]. The two shift tests at 58h and 160h
// skip to 12Ch and 264h for zero. There is no nested meshlet queue.
// The original shader is lowered unchanged, including the guarded selection
// load at 1ECh. The descriptor at that load must match the engine semantic.
pub(super) fn cleared(input: &sv_shader::StageInput<'_>) -> Option<u32> {
    if input.key.family != 0
        || input.user_sgprs != 11
        || !sv_shader::ngg::is_fast_launch(input)
        || sv_shader::ngg::user_sgpr_base(input) != 8
    {
        return None;
    }
    cleared_offset(input.code)
}

fn cleared_offset(code: &[u8]) -> Option<u32> {
    let word = |pc| Some(u32::from_le_bytes(code.get(pc..pc + 4)?.try_into().ok()?));
    for (pc, expected) in [
        (0x54, 0x9010_9d12),
        (0x58, 0xbf08_ff12),
        (0x5c, 0x1fff_ffff),
        (0x84, 0xbf84_0029),
        (0x140, 0x8700_ff12),
        (0x144, 0x0800_0000),
        (0x160, 0xbf08_ff12),
        (0x164, 0x1fff_ffff),
        (0x1dc, 0xbf84_0021),
        (0x1e8, 0xbf84_000e),
        (0x1ec, 0xf408_0305),
        (0x1f4, 0x8f6a_8212),
        (0x1f8, 0x876a_ff6a),
        (0x1fc, 0x1fff_fffc),
    ] {
        if word(pc)? != expected {
            return None;
        }
    }
    let encoded = word(0x1f0)?;
    (encoded & 0xffe0_0007 == 0xfa00_0000).then_some(encoded & 0x1f_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn global_table_uses_the_two_named_fields_only() {
        let mut bytes = [0u8; 48];
        bytes[8..10].copy_from_slice(&0x100u16.to_le_bytes());
        bytes[10] = 3;
        for (row, hash, off) in [
            (0, QUEUE_CONFIG, 0x140u16),
            (1, 0x456, 0x560),
            (2, SELECTION, 0x2b0),
        ] {
            let at = 24 + row * 8;
            bytes[at..at + 4].copy_from_slice(&hash.to_le_bytes());
            bytes[at + 6..at + 8].copy_from_slice(&(0x8000 | off / 8).to_le_bytes());
        }
        assert_eq!(global_fields(&bytes).unwrap(), (0x2b0, 0x140));
        assert!(global_fields(&bytes[..47]).is_err());
        bytes[8..10].copy_from_slice(&0x55u16.to_le_bytes());
        assert!(global_fields(&bytes).is_err());
        bytes[8..10].copy_from_slice(&0x100u16.to_le_bytes());
        bytes[32..36].copy_from_slice(&SELECTION.to_le_bytes());
        assert!(global_fields(&bytes).is_err());
        bytes[32..36].fill(0);
        bytes[46..48].copy_from_slice(&0x29u16.to_le_bytes());
        assert!(global_fields(&bytes).is_err());
    }
}
