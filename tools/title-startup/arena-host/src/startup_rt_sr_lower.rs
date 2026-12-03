//! Native lowering of the non-ray SR passes (see target/handoff-rt-sr-lower.md).
//!
//! The original RDNA2 ISA of the lowerable `sr_tracing` / `sr_denoising` compute stages and of the tiled-upscale pixel
//! programs is decoded (`decode`), its console resource bindings are recovered as engine-keyed descriptor identities
//! (`plan`), and it is emitted as a Vulkan compute module (`spv`). `interp` is the CPU Wave64 specification the SPIR-V is
//! checked against on the GPU (`tests/startup_rt_sr_lower_fixture.rs`). `catalog` is the per-pass classification. Nothing
//! here ships shader payload: programs are read from the user's local dump at run time.
#![allow(dead_code)]
use anyhow::{Result, ensure};

/// FNV-1a64 over the program bytes (the catalog identity).
pub(crate) fn fnv1a64(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Decode, plan and lower one catalogued program. Refuses programs whose bytes do not match the catalog identity.
pub(crate) fn lower_pass(code: &[u8], row: &catalog::SrPassRow) -> Result<spv::Lowered> {
    ensure!(row.class.lowered(), "{} is not a lowered class ({:?})", row.name, row.class);
    ensure!(code.len() as u32 == row.len && fnv1a64(code) == row.fnv, "{}: program bytes do not match the catalog", row.name);
    let meta = row.meta();
    let prog = decode::decode_program(code)?;
    let end = decode::check_reach(&prog)?;
    let plan = plan::plan(&prog, end, meta.user_dwords, meta.wave32)?;
    spv::lower(&prog, &plan, end, &meta, &Default::default())
}
#[path = "startup_rt_sr_lower/decode.rs"]
pub(crate) mod decode;
#[path = "startup_rt_sr_lower/catalog.rs"]
pub(crate) mod catalog;
#[path = "startup_rt_sr_lower/denoise_consts.rs"]
pub(crate) mod denoise_consts;
#[path = "startup_rt_sr_lower/cpu.rs"]
pub(crate) mod cpu;
#[path = "startup_rt_sr_lower/isa.rs"]
pub(crate) mod isa;
#[path = "startup_rt_sr_lower/interp.rs"]
pub(crate) mod interp;
#[path = "startup_rt_sr_lower/plan.rs"]
pub(crate) mod plan;
#[path = "startup_rt_sr_lower/sem.rs"]
pub(crate) mod sem;
#[path = "startup_rt_sr_lower/spv.rs"]
pub(crate) mod spv;

#[cfg(test)]
mod tests {
    use super::*;
    use catalog::{PASSES, SrClass};

    #[test]
    fn catalog_counts_match_the_mounted_effects() {
        let c = |e: &str, k: SrClass| PASSES.iter().filter(|r| r.effect == e && r.class == k).count();
        // sr_tracing: 44 compute passes = 12 ray-query + 32 others (19 lowered + 13 replaced at the producer... see handoff)
        assert_eq!(c("sr_tracing", SrClass::RayQuery), 12);
        assert_eq!(c("sr_tracing", SrClass::LowerCompute) + c("sr_tracing", SrClass::ReplaceAtProducer), 32);
        // sr_denoising: 27 compute + 8 tiled pixel programs + the shared fullscreen vertex program
        assert_eq!(c("sr_denoising", SrClass::LowerCompute), 27);
        assert_eq!(c("sr_denoising", SrClass::GraphicsPixelPass), 8);
        assert_eq!(c("sr_denoising", SrClass::ReplaceFullscreenVs), 1);
        let mut stages: Vec<&str> = PASSES.iter().map(|r| r.stage).collect();
        stages.sort();
        stages.dedup();
        assert_eq!(stages.len(), PASSES.len(), "stage ids are unique");
    }

    #[test]
    fn denoise_constants_are_distinct_f32_literals() {
        let mut v: Vec<u32> = denoise_consts::ISA_CONSTANTS.iter().map(|c| c.bits).collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), denoise_consts::ISA_CONSTANTS.len());
    }

    /// With the local dump present, every lowered catalog program decodes, plans and lowers to a SPIR-V module.
    #[test]
    fn lowers_every_catalogued_program_from_the_local_dump() {
        let dir = std::env::var("SR_PROGRAM_DIR").unwrap_or_else(|_| "D:/SkylineVice/target/wk-srproofshaders/40000/".into());
        if !std::path::Path::new(&dir).exists() {
            eprintln!("SKIP: no local program dump at {dir}");
            return;
        }
        for row in PASSES.iter().filter(|r| r.class.lowered()) {
            let code = std::fs::read(format!("{dir}{}.bin", row.stage)).unwrap();
            let l = lower_pass(&code, row).unwrap_or_else(|e| panic!("{}: {e:#}", row.name));
            assert_eq!(l.spirv[0], 0x0723_0203, "{}", row.name);
            assert!(l.push_dwords >= 16, "{}", row.name);
        }
    }

    /// The strict decoder agrees with the independent AnyPS5 decode of the local dump (`<stage>.isa`, one line per
    /// instruction) on pc, length and mnemonic for every catalogued program.
    #[test]
    fn decoder_agrees_with_the_independent_decode() {
        let dir = std::env::var("SR_PROGRAM_DIR").unwrap_or_else(|_| "D:/SkylineVice/target/wk-srproofshaders/40000/".into());
        if !std::path::Path::new(&dir).exists() {
            eprintln!("SKIP: no local program dump at {dir}");
            return;
        }
        let mut checked = 0usize;
        for row in PASSES.iter().filter(|r| r.class != SrClass::RayQuery && r.class != SrClass::ReplaceFullscreenVs) {
            let code = std::fs::read(format!("{dir}{}.bin", row.stage)).unwrap();
            let prog = decode::decode_program(&code).unwrap();
            let text = std::fs::read_to_string(format!("{dir}{}.isa", row.stage)).unwrap();
            let mut theirs: Vec<(u32, String)> = vec![];
            for ln in text.lines() {
                let p: Vec<&str> = ln.split('\t').collect();
                if p.len() < 7 || ln.starts_with("STOP") {
                    break;
                }
                let t = p[p.len() - 1];
                let Some((_, rest)) = t.split_once(": ") else { break };
                if rest.starts_with("unsupported") {
                    break;
                }
                let pc = u32::from_str_radix(t.split(':').next().unwrap().trim_start_matches("0x"), 16).unwrap();
                theirs.push((pc, rest.split([' ', '\t']).next().unwrap().to_ascii_lowercase()));
            }
            assert!(theirs.len() > 4, "{}", row.name);
            for (pc, name) in &theirs {
                let i = prog.ins[prog.index_of(*pc).unwrap_or_else(|| panic!("{}: no instruction at {pc:#x}", row.name))];
                assert_eq!(i.pc, *pc);
                assert_eq!(&i.name.to_ascii_lowercase(), name, "{} at {pc:#x}", row.name);
                checked += 1;
            }
        }
        assert!(checked > 100_000, "{checked}");
    }
}
