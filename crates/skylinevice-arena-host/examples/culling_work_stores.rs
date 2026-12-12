//! Check work-record stores in the four mounted InstanceCulling programs.
//! cargo run -p skylinevice-arena-host --example culling_work_stores
//!
//! This is a static reachability check. Only the matching ID-zero branches
//! are constrained. Other conditional branches retain both successors.

#[cfg(not(all(windows, target_arch = "x86_64")))]
fn main() {
    eprintln!("The culling work-store check requires Windows x86-64 and a mounted PS5 dump.");
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn main() -> anyhow::Result<()> {
    mounted::check()
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod mounted {
    use anyhow::{Context, Result, ensure};
    use std::collections::{BTreeMap, BTreeSet};
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
    use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, SideSource};
    use sv_shader::decode::{Inst, decode_program_general};

    // (CS ordinal, mounted code hash, store sites, normal PCs, ID-zero PCs)
    const STAGES: [(u32, u64, usize, usize, usize); 4] = [
        (619, 0x81ce_f02d_99e1_1681, 28, 3736, 2763),
        (621, 0x0a17_04d6_bc4a_1989, 28, 2247, 1274),
        (624, 0xd1e3_6b98_85a2_2bad, 32, 4289, 3177),
        (625, 0xc1cb_9815_439f_90d2, 4, 2008, 1869),
    ];

    // These are declarations shared by all four stages, not evidence that
    // every shader or branch executes a load from each listed side slot.
    const SLOTS: [(usize, char, u16, u32); 7] = [
        (0, 'A', 0x100, 0xca14_dcc1),
        (2, 'A', 0x00, 0x6d40_4c93),
        (2, 'C', 0x10, 0xaa62_a5b0),
        (2, 'C', 0x20, 0x5c51_ca47),
        (2, 'C', 0x30, 0xc138_d95c),
        (2, 'C', 0x40, 0x72be_9840),
        (2, 'F', 0x50, 0x0748_7391),
    ];

    fn check_declarations(bytes: &[u8], records: &[SideSource]) -> Result<()> {
        let mut declared = BTreeSet::new();
        for side in [0usize, 2] {
            let range = match records
                .get(side)
                .with_context(|| format!("missing side {side}"))?
            {
                SideSource::Inline(range) | SideSource::Shared { bytes: range, .. } => range,
            };
            let record = bytes
                .get(range.clone())
                .context("invalid side record range")?;
            let header = record.get(..24).context("short side header")?;
            let mut entries = record[24..].chunks_exact(8);
            for (table, field) in [('A', 10), ('B', 11), ('C', 12), ('D', 13), ('F', 15)] {
                for _ in 0..header[field] {
                    let entry = entries
                        .next()
                        .with_context(|| format!("short side {side} table {table}"))?;
                    let key = u32::from_le_bytes(entry[..4].try_into()?);
                    let offset = 8 * (u16::from_le_bytes([entry[6], entry[7]]) & 0x3ff);
                    declared.insert((side, table, offset, key));
                }
            }
        }
        let mut summary = Vec::new();
        for (side, table, offset, key) in SLOTS {
            ensure!(
                declared.contains(&(side, table, offset, key)),
                "missing side {side} {table}+{offset:#x} key {key:08X}"
            );
            summary.push(format!("{side}{table}+{offset:x}={key:08X}"));
        }
        println!(
            "Declared side keys (access depends on shader path): {}",
            summary.join(" ")
        );
        Ok(())
    }

    type Code = BTreeMap<u32, Inst>;

    fn zero_id_gate(code: &Code, branch: &Inst) -> bool {
        let pc = branch.pc;
        if branch.name != "s_cbranch_scc0" || pc < 16 {
            return false;
        }
        let (Some(load), Some(wait), Some(cmp)) = (
            code.get(&(pc - 16)),
            code.get(&(pc - 8)),
            code.get(&(pc - 4)),
        ) else {
            return false;
        };
        // SCC is clear when the first loaded dword equals the inline zero.
        load.name == "s_buffer_load_dwordx2"
            && load.w[1] & 0x000f_ffff == 0
            && wait.name == "s_waitcnt"
            && cmp.name == "s_cmp_lg_u32"
            && cmp.w[0] & 0xff == 128
            && (cmp.w[0] >> 8) & 0xff == (load.w[0] >> 6) & 0x7f
    }

    fn reachable(code: &Code, simple: bool) -> Result<BTreeSet<u32>> {
        let mut pending = vec![0u32];
        let mut visited = BTreeSet::new();
        while let Some(pc) = pending.pop() {
            if !visited.insert(pc) {
                continue;
            }
            let ins = code
                .get(&pc)
                .with_context(|| format!("no decoded instruction at {pc:#x}"))?;
            if ins.name == "s_endpgm" {
                continue;
            }
            if ins.name == "s_branch" || ins.name.starts_with("s_cbranch_") {
                let displacement = i32::from(ins.w[0] as i16) * 4;
                pending.push(
                    (pc + 4)
                        .checked_add_signed(displacement)
                        .context("branch PC overflow")?,
                );
                if ins.name == "s_branch" || (simple && zero_id_gate(code, ins)) {
                    continue;
                }
            }
            pending.push(pc + 4 * u32::from(ins.nw));
        }
        Ok(visited)
    }

    pub(super) fn check() -> Result<()> {
        let mut file = sv_core::dump::open_shaders_rpf()?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("decode mounted FXDB: {e:?}"))?;
        let name = "InstanceCulling";
        let ready = EffectReadiness::build_for_effect(Arc::new(db), false, name)
            .map_err(|e| anyhow::anyhow!("InstanceCulling at {:#x}: {:?}", e.offset, e.reason))?;
        let effect = ready.effect(name).context("missing InstanceCulling")?;
        let bytes = ready.catalog().bytes();
        check_declarations(bytes, &effect.side_records)?;
        let mut checked = BTreeSet::new();
        for pass in &effect.passes {
            let PassStages::Compute(id) = &pass.stages else {
                continue;
            };
            let Some(&(ordinal, expected_hash, sites, full_count, simple_count)) = STAGES
                .iter()
                .find(|stage| stage.0 == id.ordinal && id.family == 5)
            else {
                continue;
            };
            let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *id)?;
            let hash = sv_shader::fnv1a64(input.code);
            ensure!(
                hash == expected_hash,
                "CS{ordinal} unexpected mounted hash {hash:016x}"
            );
            let stage = ready.stage(*id).context("missing mounted stage metadata")?;
            let metadata = bytes
                .get(stage.metadata.clone())
                .context("invalid stage metadata range")?;
            ensure!(
                metadata.get(0x58..0x5c) == Some(&[0, 2, 255, 255][..]),
                "CS{ordinal} unexpected side indices"
            );
            let bank = metadata[15] >> 6;
            ensure!(bank != 0, "CS{ordinal} missing bank bits");
            // Passes 2 and 3 share CS621. Check both identities and walk its code once.
            if !checked.insert(ordinal) {
                continue;
            }
            let decoded = decode_program_general(input.code)?;
            let code: Code = decoded.ins.into_iter().map(|ins| (ins.pc, ins)).collect();
            let stores: BTreeSet<_> = code
                .values()
                .filter(|ins| ins.name == "buffer_store_dwordx4")
                .map(|ins| ins.pc)
                .collect();
            let full = reachable(&code, false)?;
            let simple = reachable(&code, true)?;
            let normal_stores = stores.intersection(&full).count();
            let simple_stores = stores.intersection(&simple).count();
            println!(
                "CS{ordinal} hash={hash:016x} sides=0,2 bank={bank} PCs normal={} simple={} stores total={} normal={normal_stores} simple={simple_stores}",
                full.len(),
                simple.len(),
                stores.len()
            );
            ensure!(
                (full.len(), simple.len()) == (full_count, simple_count),
                "CS{ordinal} unexpected reachable PC counts"
            );
            ensure!(
                stores.len() == sites && normal_stores == sites,
                "CS{ordinal} expected all {sites} stores reachable"
            );
            ensure!(
                simple_stores == 0,
                "CS{ordinal} simple triples can reach work stores"
            );
        }
        for (ordinal, ..) in STAGES {
            ensure!(
                checked.contains(&ordinal),
                "missing InstanceCulling CS{ordinal}"
            );
        }
        Ok(())
    }
}
