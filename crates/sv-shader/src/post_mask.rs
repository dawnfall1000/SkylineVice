//! Source-pinned blur mask-pyramid access specialization, not a missing-image fallback.
//!
//! Retail 062A35D2 stores synthesis `k-1` at per-level constant+8. The original PS44/46
//! loads that word through USER0[0x88], compares !=0, and samples inherited USER0+0x20
//! only on the nonzero arm (ISA 0x28 / 0x50 / 0x60). The generic predication lowerer
//! emits that sample before selecting its result. Specializing the *original control
//! flow* before reflection removes only the untaken arm, including its descriptors.
//! No image bytes, dummy binding, lane test or image-value substitution is introduced.
use crate::{Lowered, Options, ResourcePath, Stage, StageInput, reflect::ReflectOptions};
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};

pub const TRANSFORM: &str = "retail-blur-mask-pyramid-level-v1";
const PS44_SHA: &str = "675c18d6181b6afa22fb43a64a40fb37bbe96619297ce63e1e9f7318b3063137";
const PS46_SHA: &str = "89d81b987b05350a70099b6b9dbe225994d8b0ac4482c082839bbd993d281630";
const NOP: u32 = 0xbf80_0000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VariantIdentity {
    pub transform: &'static str,
    pub source_sha256: String,
    pub transformed_sha256: String,
    /// A uniform constant predicate, NOT the mask texel or a per-lane condition.
    pub level_nonzero: bool,
}

impl VariantIdentity {
    /// Pipeline-cache admission for a fresh per-draw upload. Numerical fields (including a
    /// different nonzero level) may change without recompiling this zero/nonzero variant.
    /// The recorder separately guarantees the uploaded bytes equal its current producer snapshot.
    pub fn verify_level_record(&self, bytes: &[u8]) -> Result<()> {
        ensure!(bytes.len() == 64, "mask-pyramid level upload must be exactly 64 bytes");
        let level = u32::from_le_bytes(bytes[8..12].try_into()?);
        ensure!((level != 0) == self.level_nonzero, "mask-pyramid cached variant/level predicate mismatch");
        Ok(())
    }
}

pub struct MaskPyramidLowered {
    pub lowered: Lowered,
    pub identity: VariantIdentity,
    /// Snapshot of the *entire* record supplied to the specialization. The native recorder
    /// must upload these exact bytes at USER0[0x88]+0 and retain that ring slice.
    level_record: [u8; 64],
}

impl MaskPyramidLowered {
    pub fn level_record(&self) -> &[u8; 64] { &self.level_record }

    pub fn level_constant_path() -> ResourcePath {
        ResourcePath { user_sgpr: 0, chain: vec![(0x88, false)], byte: 0, dynamic: false }
    }

    /// Exact snapshot/upload check for the draw used to produce this result. For a cached pipeline
    /// and a fresh draw, use `identity.verify_level_record` on the fresh bound record, and compare
    /// that upload separately to the fresh producer snapshot; do not recompile numerical changes.
    pub fn verify_bound_record(&self, bytes: &[u8]) -> Result<()> {
        self.identity.verify_level_record(bytes)?;
        verify_record(&self.level_record, bytes)
    }
}

fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

fn verify_record(expected: &[u8; 64], bound: &[u8]) -> Result<()> {
    ensure!(bound == expected, "mask-pyramid specialization/constant upload mismatch");
    Ok(())
}

fn erase_untaken_arm(code: &mut [u8], join: usize, level_nonzero: bool) {
    let mut nop = |start: usize, end: usize| {
        for word in code[start..end].chunks_exact_mut(4) { word.copy_from_slice(&NOP.to_le_bytes()); }
    };
    if level_nonzero {
        nop(0x50, 0x54);
        nop(0x68, join);
    } else {
        nop(0x50, 0x6c);
    }
}

/// The returned code has exactly the original length. Replacing whole DWORD spans with s_nop
/// preserves every PC/branch displacement outside the removed arm; no relocation is necessary.
fn specialize(input: &StageInput<'_>, level_record: &[u8; 64]) -> Result<(Vec<u8>, VariantIdentity)> {
    ensure!(input.stage == Stage::Pixel && !input.wave32, "mask-pyramid adapter requires the proved Wave64 pixel stage");
    let source_sha256 = sha(input.code);
    let join = match (input.code.len(), source_sha256.as_str()) {
        (1072, PS44_SHA) => 0x114,
        (1184, PS46_SHA) => 0x190,
        _ => anyhow::bail!("unproved mask-pyramid shader source {source_sha256} ({} bytes)", input.code.len()),
    };
    let level_nonzero = u32::from_le_bytes(level_record[8..12].try_into()?) != 0;
    let mut code = input.code.to_vec();
    // At level zero the source jumps to 0x6c; nonzero falls through into the sample
    // then jumps to `join`. Remove only the source-proven untaken arm and its branch.
    erase_untaken_arm(&mut code, join, level_nonzero);
    let identity = VariantIdentity { transform: TRANSFORM, source_sha256, transformed_sha256: sha(&code), level_nonzero };
    Ok((code, identity))
}

/// Lower a proved PS44/46 source with access/reflection specialized to the exact per-level upload.
///
/// Native consumer obligations: select from the current mounted effect/readiness; pass the actual
/// 64-byte level record (not just a level argument); use the returned descriptors/accesses and
/// `level_record` upload; include `identity` plus ordinary stage/header/options/format/readiness
/// identity in the immutable pipeline key. No ordinal/name match bypasses the full source hash.
/// Level-zero needs no inherited ACE3726D binding. Nonzero needs that binding's established
/// same-generation content and lease. This API creates no resource or initialization witness.
pub fn lower_mask_pyramid(
    input: &StageInput<'_>, level_record: &[u8; 64], opts: &Options, reflection: &ReflectOptions,
) -> Result<MaskPyramidLowered> {
    let (code, identity) = specialize(input, level_record)?;
    let mut adapted = input.clone();
    adapted.code = &code;
    let mut lowered = crate::lower_with_reflection(&adapted, opts, reflection)?;
    let inherited = ResourcePath::user(0, 0x20);
    ensure!(identity.level_nonzero || !lowered.descriptors.iter().any(|d| d.source == inherited),
        "level-zero mask specialization unexpectedly retained inherited mask descriptor");
    lowered.notes.push(format!("{} source={} transformed={} level_nonzero={}",
        identity.transform, identity.source_sha256, identity.transformed_sha256, identity.level_nonzero));
    Ok(MaskPyramidLowered { lowered, identity, level_record: *level_record })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_upload_identity_rejects_numeric_or_predicate_mismatch() {
        let record = [0u8; 64];
        let same = record;
        let mut different = record;
        different[8] = 1;
        assert!(verify_record(&record, &same).is_ok());
        assert!(verify_record(&record, &different).is_err());
        different = record;
        different[63] = 1;
        assert!(verify_record(&record, &different).is_err());
        assert!(verify_record(&record, &record[..63]).is_err());
    }

    #[test]
    fn cached_nonzero_pipeline_admits_new_numeric_records_not_zero_predicate() {
        let id = VariantIdentity { transform: TRANSFORM, source_sha256: String::new(), transformed_sha256: String::new(), level_nonzero: true };
        let mut bytes = [0u8; 64];
        assert!(id.verify_level_record(&bytes).is_err());
        for level in [1u32, 4, u32::MAX] {
            bytes[8..12].copy_from_slice(&level.to_le_bytes());
            bytes[63] = level as u8;
            assert!(id.verify_level_record(&bytes).is_ok());
        }
        assert!(id.verify_level_record(&bytes[..63]).is_err());
    }

    #[test]
    fn source_digest_covers_entire_byte_sequence() {
        assert_ne!(sha(&[0; 1072]), PS44_SHA);
        assert_ne!(sha(&[0; 1184]), PS46_SHA);
        let mut bytes = vec![0u8; 1072];
        let before = sha(&bytes);
        bytes[1071] = 1;
        assert_ne!(sha(&bytes), before);
    }

    #[test]
    fn erased_arm_preserves_other_bytes_and_pc_layout() {
        for join in [0x114, 0x190] {
            let original = vec![0x55u8; 512];
            for nonzero in [false, true] {
                let mut code = original.clone();
                erase_untaken_arm(&mut code, join, nonzero);
                assert_eq!(code.len(), original.len());
                for at in (0..512).step_by(4) {
                    let erased = if nonzero { at == 0x50 || (0x68..join).contains(&at) }
                        else { (0x50..0x6c).contains(&at) };
                    let expected = if erased { NOP.to_le_bytes() } else { [0x55; 4] };
                    assert_eq!(code[at..at + 4], expected);
                }
            }
        }
    }

    #[test]
    fn wrong_source_is_not_admitted_by_ordinal() {
        let input = StageInput::new(crate::StageKey { family: 1, ordinal: 44 }, Stage::Pixel, &[0; 1072]);
        assert!(specialize(&input, &[0; 64]).is_err());
    }

    /// Parent-only opt-in local payload regression; no shader payload is distributed or generated.
    #[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
    #[test]
    #[ignore = "requires SV_POST_STAGE_DIR extracted from the authorized local dump"]
    fn local_mask_sources_remove_only_the_uniformly_untaken_resources() {
        use crate::harness::sga::Sga;
        let dir = std::path::PathBuf::from(std::env::var_os("SV_POST_STAGE_DIR").expect("SV_POST_STAGE_DIR"));
        let manifest = std::fs::read_to_string(dir.join("manifest.tsv")).unwrap();
        let mut lines = manifest.lines();
        let headers: Vec<_> = lines.next().unwrap().split('\t').collect();
        let col = |key| headers.iter().position(|v| *v == key).unwrap();
        let mut sources = 0;
        for row in lines.map(|l| l.split('\t').collect::<Vec<_>>()).filter(|r| r[col("effect")] == "BlurFilters" && r[col("family")] == "1" && matches!(r[col("ordinal")], "44" | "46")) {
            sources += 1;
            let source = std::fs::read(dir.join(row[col("blob")])).unwrap();
            let vertex = std::fs::read(dir.join(row[col("vertex_blob")])).unwrap();
            let sga = Sga::parse(&source).unwrap();
            let vs = Sga::parse(&vertex).unwrap();
            let input = crate::fxdb::extracted_stage_input(crate::StageKey { family: 1, ordinal: row[col("ordinal")].parse().unwrap() }, sga.header, sga.code,
                Some((row[col("vertex_ordinal")].parse().unwrap(), vs.header))).unwrap();
            for level in [0u32, 1, 4] {
                let mut record = [0u8; 64];
                record[8..12].copy_from_slice(&level.to_le_bytes());
                let result = lower_mask_pyramid(&input, &record, &Default::default(), &Default::default()).unwrap();
                assert_eq!(result.lowered.descriptors.iter().any(|d| d.source == ResourcePath::user(0, 0x20)), level != 0);
                assert!(result.lowered.descriptors.iter().any(|d| d.source == ResourcePath::user(0, 0x60)));
                result.verify_bound_record(&record).unwrap();
                record[63] ^= 1;
                assert!(result.verify_bound_record(&record).is_err());
            }
            let mut mutated = input.code.to_vec();
            mutated[0] ^= 1;
            let altered = StageInput { code: &mutated, ..input.clone() };
            assert!(specialize(&altered, &[0; 64]).is_err());
        }
        assert_eq!(sources, 2, "both actual selected sources must be exercised");
    }
}
