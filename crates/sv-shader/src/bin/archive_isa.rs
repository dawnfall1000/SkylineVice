//! Scan the exact mounted bytes, including retail-skipped programs. Never emit ISA.
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufWriter, Read, Write};
use std::path::PathBuf;

fn scan(code: &[u8]) -> String {
    let program = match sv_shader::decode(code) {
        Ok(p) => p,
        Err(e) => return format!("decode_error\t-\t-\t-\t-\t{e:#}"),
    };
    let len = program.code_len;
    let cfg = match sv_shader::cfg::build(&program) {
        Ok(c) => c,
        Err(e) => return format!("cfg_error\t{len}\t-\t-\t-\t{e:#}"),
    };
    let mut missing = BTreeMap::new();
    let mut count = 0;
    let mut bytes = 0;
    for block in &cfg.blocks {
        for i in &program.ins[block.first..=block.last] {
            count += 1;
            bytes += u32::from(i.nw) * 4;
            if sv_shader::handlers::claimant(i).is_none() {
                let entry = missing.entry(i.name).or_insert((0, i.pc));
                entry.0 += 1;
            }
        }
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
    format!(
        "{status}\t{len}\t{bytes}\t{count}\t{}\t{detail}",
        cfg.blocks.len()
    )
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
        "member\tstage\tsha256\tstatus\tcode_span\treachable_bytes\tinstructions\tblocks\tdetail"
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
            let result = scan(code).replace(['\r', '\n'], " ");
            writeln!(out, "{member}\t{stage}\t{hash}\t{result}")?;
        }
    }
    out.flush()?;
    Ok(())
}
