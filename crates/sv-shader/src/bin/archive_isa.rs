//! Scan the exact mounted bytes, including retail-skipped programs. Never emit ISA.
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufWriter, Read, Write};
use std::path::PathBuf;

fn gaps(len: u32, mut ranges: Vec<(u32, u32)>) -> Result<String> {
    ranges.sort_unstable();
    let mut cursor = 0;
    let mut holes = Vec::new();
    for (start, end) in ranges {
        ensure!(
            cursor <= start && start < end && end <= len,
            "invalid reachable interval {start}..{end} at {cursor} of {len}"
        );
        if cursor < start {
            holes.push(format!("{cursor}:{start}"));
        }
        cursor = end;
    }
    if cursor < len {
        holes.push(format!("{cursor}:{len}"));
    }
    Ok(holes.join(","))
}

fn unclaimed_sites(mut sites: Vec<(u32, &str, u32)>) -> String {
    sites.sort_unstable_by_key(|&(pc, _, _)| pc);
    sites
        .into_iter()
        .map(|(pc, op, width)| format!("{op}@{pc:#x}:{width}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn scan(code: &[u8]) -> Result<String> {
    let program = match sv_shader::decode(code) {
        Ok(p) => p,
        Err(e) => return Ok(format!("decode_error\t-\t-\t-\t-\t{e:#}\t-\t-")),
    };
    let len = program.code_len;
    let cfg = match sv_shader::cfg::build(&program) {
        Ok(c) => c,
        Err(e) => return Ok(format!("cfg_error\t{len}\t-\t-\t-\t{e:#}\t-\t-")),
    };
    let mut missing = BTreeMap::new();
    let mut sites = Vec::new();
    let mut count = 0;
    let mut bytes = 0;
    let mut ranges = Vec::with_capacity(cfg.blocks.len());
    for block in &cfg.blocks {
        let start = program.ins[block.first].pc;
        let mut end = start;
        for i in &program.ins[block.first..=block.last] {
            ensure!(i.pc == end && i.nw > 0, "invalid instruction at {}", i.pc);
            let width = u32::from(i.nw) * 4;
            end += width;
            count += 1;
            bytes += width;
            if sv_shader::handlers::claimant(i).is_none() {
                sites.push((i.pc, i.name, width));
                let entry = missing.entry(i.name).or_insert((0, i.pc));
                entry.0 += 1;
                entry.1 = entry.1.min(i.pc);
            }
        }
        ranges.push((start, end));
    }
    let status = if missing.is_empty() {
        "claimed"
    } else {
        "unclaimed"
    };
    let detail = missing
        .iter()
        .map(|(op, (n, pc))| format!("{op}*{n}@{pc:#x}"))
        .collect::<Vec<_>>()
        .join(",");
    Ok(format!(
        "{status}\t{len}\t{bytes}\t{count}\t{}\t{detail}\t{}\t{}",
        cfg.blocks.len(),
        gaps(len, ranges)?,
        unclaimed_sites(sites)
    ))
}

fn main() -> Result<()> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("archive report directory"),
    );
    let mut data = Vec::new();
    std::io::stdin().read_to_end(&mut data)?;
    let mut out = BufWriter::new(std::io::stdout().lock());
    writeln!(
        out,
        "member\tstage\tsha256\tstatus\tcode_span\treachable_bytes\tinstructions\tblocks\tdetail\tunreached_ranges\tunclaimed_sites"
    )?;
    for member in ["init", "main"] {
        let index = std::fs::read_to_string(root.join(member).join("isa.tsv"))?;
        for line in index.lines().skip(1) {
            let fields: Vec<_> = line.split('\t').collect();
            let [stage, start, size, hash] = fields[..] else {
                anyhow::bail!("invalid ISA row")
            };
            let start: usize = start.parse()?;
            let size: usize = size.parse()?;
            ensure!(
                start <= data.len() && size <= data.len() - start,
                "bad ISA bounds"
            );
            let code = &data[start..start + size];
            ensure!(
                format!("{:x}", Sha256::digest(code)) == hash,
                "stale {member} {stage}"
            );
            let result = scan(code)
                .map_err(|e| anyhow::anyhow!("{member} {stage}: {e}"))?
                .replace(['\r', '\n'], " ");
            writeln!(out, "{member}\t{stage}\t{hash}\t{result}")?;
        }
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_unclaimed_operations_retain_each_pc_and_byte_width() {
        let sites = vec![(0x10, "op", 12), (0x4, "op", 4), (0x8, "other", 8)];
        assert_eq!(unclaimed_sites(sites), "op@0x4:4,other@0x8:8,op@0x10:12");
        assert_eq!(unclaimed_sites(vec![]), "");
    }
}
