//! PS344 specialization for a batch whose every proxy has zero volume counts.
//! Only the shared shader lowerer consumes this stream, never an RDNA device.
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use sv_shader::decode::{Enc, decode_program_general};

#[path = "stage_sha256.rs"]
mod digest;

const PS344_SHA256: [u8; 32] = [
    0xc4, 0x62, 0x24, 0xf5, 0x8b, 0x31, 0xf2, 0x35, 0x4a, 0x2f, 0x0d, 0xa7, 0x6b, 0xd6, 0xce, 0x11,
    0xaa, 0xc5, 0xba, 0xd8, 0x32, 0x1a, 0x3b, 0x9f, 0xfa, 0x19, 0x19, 0xb0, 0x9c, 0x2b, 0xa1, 0xf9,
];

fn target(pc: u32, word: u32) -> Result<u32> {
    Ok(u32::try_from(
        i64::from(pc) + 4 + 4 * i64::from(word as i16),
    )?)
}

/// Caller verifies the mounted stage identity and word 11 of every submitted
/// proxy. PC 188 loads that word. With both counts zero, 1D4..20C leaves
/// v39 = v45 = 0 and EXEC empty. Later v31 = v21 + v45 and v44 = v39 + v31,
/// so neither volume loop enters its load body. Keep all three EXEC restores.
pub(super) fn without_volumes(source: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        digest::sha256(source) == PS344_SHA256,
        "unexpected PS344 source"
    );
    let program = decode_program_general(source)?;
    let skip = [(0x210, 0x42c), (0x10a8, 0x11f4), (0x1224, 0x1374)];
    let mut pcs = BTreeMap::new();
    let mut words = Vec::new();
    let mut branches = Vec::new();
    let mut restores = Vec::new();
    let mut removed_load = false;
    for i in &program.ins {
        ensure!(
            !matches!(
                i.name,
                "s_getpc_b64" | "s_setpc_b64" | "s_swappc_b64" | "s_call_b64"
            ),
            "PS344 contains unsupported PC-relative control flow"
        );
        if i.pc == 0x1b0 {
            ensure!(
                i.enc == Enc::SMEM && i.name == "s_load_dwordx4",
                "PS344 volume descriptor changed"
            );
            removed_load = true;
            continue;
        }
        let pc = u32::try_from(words.len() * 4)?;
        if let Some(&(start, end)) = skip.iter().find(|&&(a, b)| (a..b).contains(&i.pc)) {
            if i.pc == start {
                ensure!(
                    i.enc == Enc::SOPP
                        && i.name == "s_cbranch_execz"
                        && target(i.pc, i.w[0])? == end,
                    "PS344 volume branch changed at {start:x}"
                );
                restores.push((pc, end));
            }
            continue;
        }
        pcs.insert(i.pc, pc);
        if i.enc == Enc::SOPP && (i.name == "s_branch" || i.name.starts_with("s_cbranch_")) {
            branches.push((pc, target(i.pc, i.w[0])?));
        }
        words.extend_from_slice(&i.w[..usize::from(i.nw)]);
    }
    ensure!(
        removed_load && restores.len() == skip.len(),
        "missing PS344 volume sites"
    );
    for (fallthrough, end) in restores {
        ensure!(
            pcs.get(&end) == Some(&fallthrough),
            "PS344 EXEC restore lost at {end:x}"
        );
    }
    for &(pc, old_target) in &branches {
        let dest = *pcs.get(&old_target).with_context(|| {
            format!("PS344 branch reaches removed or invalid PC {old_target:x}")
        })?;
        let delta = i16::try_from((i64::from(dest) - i64::from(pc) - 4) / 4)?;
        let word = &mut words[pc as usize / 4];
        *word = (*word & 0xffff_0000) | u32::from(delta as u16);
    }
    let last = program.ins.last().context("empty PS344")?;
    let end = last.pc as usize + usize::from(last.nw) * 4;
    let mut code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    code.extend_from_slice(&source[end..]);
    let decoded = decode_program_general(&code)?;
    ensure!(
        decoded.ins.iter().map(|i| i.pc).eq(pcs.values().copied()),
        "PS344 instruction boundaries changed after relocation"
    );
    for (pc, old_target) in branches {
        let i = decoded
            .ins
            .binary_search_by_key(&pc, |i| i.pc)
            .ok()
            .context("missing relocated PS344 branch")?;
        ensure!(
            target(pc, decoded.ins[i].w[0])? == pcs[&old_target],
            "PS344 branch relocation failed at {pc:x}"
        );
    }
    Ok(code)
}

#[test]
fn proxy_specialization_rejects_unpinned_code() {
    assert!(without_volumes(&[0; 32]).is_err());
}
