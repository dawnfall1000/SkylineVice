//! Consumer side of `resolved/<elf_sha256>.tsv` (SCHEMA.md §1). Only `ok` rows are returned; any other
//! status is refused with the entry's name, status and evidence.
use anyhow::{Context, Result, bail};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    pub kind: String,
    pub key: u64,
    pub va: Option<u64>,
    pub size: u32,
    pub stock: Option<Vec<u8>>,
    pub status: String,
    pub method: String,
    pub confidence: f32,
    pub evidence: String,
}

pub struct Resolved {
    pub elf_sha256: String,
    pub pe_bias: u64,
    pub rows: Vec<Row>,
    by_name: HashMap<String, usize>,
    by_key: HashMap<u64, usize>,
}

impl Resolved {
    pub fn parse(text: &str) -> Result<Resolved> {
        let mut lines = text.lines();
        let hdr = lines.next().context("empty table")?;
        if !hdr.starts_with("# sv-elfmap resolved v1") {
            bail!("not an sv-elfmap resolved v1 table");
        }
        let kv: HashMap<&str, &str> = hdr
            .split_whitespace()
            .filter_map(|t| t.split_once('='))
            .collect();
        let elf_sha256 = kv.get("elf_sha256").context("elf_sha256")?.to_string();
        let pe_bias = u64::from_str_radix(kv.get("pe_bias").copied().unwrap_or("10000"), 16)?;
        lines.next();
        let mut rows = vec![];
        for l in lines {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() < 10 {
                continue;
            }
            let hexo = |s: &str| {
                if s == "-" {
                    None
                } else {
                    u64::from_str_radix(s, 16).ok()
                }
            };
            rows.push(Row {
                name: c[0].into(),
                kind: c[1].into(),
                key: u64::from_str_radix(c[2], 16)?,
                va: hexo(c[3]),
                size: c[4].parse().unwrap_or(0),
                stock: if c[5] == "-" {
                    None
                } else {
                    Some(
                        (0..c[5].len() / 2)
                            .map(|i| u8::from_str_radix(&c[5][2 * i..2 * i + 2], 16).unwrap_or(0))
                            .collect(),
                    )
                },
                status: c[6].into(),
                method: c[7].into(),
                confidence: c[8].parse().unwrap_or(0.0),
                evidence: c[9].into(),
            });
        }
        let by_name = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.name.clone(), i))
            .collect();
        let by_key = rows.iter().enumerate().map(|(i, r)| (r.key, i)).collect();
        Ok(Resolved {
            elf_sha256,
            pe_bias,
            rows,
            by_name,
            by_key,
        })
    }

    pub fn load(path: &std::path::Path) -> Result<Resolved> {
        Resolved::parse(&std::fs::read_to_string(path)?)
    }

    fn ok(&self, i: Option<&usize>, what: &str) -> Result<&Row> {
        let r = &self.rows[*i.with_context(|| format!("{what}: not in the carrier"))?];
        if r.status != "ok" {
            bail!("{what} ({}): {} [{}]", r.name, r.status, r.evidence);
        }
        Ok(r)
    }
    pub fn va(&self, name: &str) -> Result<u64> {
        Ok(self.ok(self.by_name.get(name), name)?.va.unwrap())
    }
    pub fn va_key(&self, key: u64) -> Result<u64> {
        Ok(self
            .ok(self.by_key.get(&key), &format!("{key:08X}"))?
            .va
            .unwrap())
    }
    pub fn pe_rva_key(&self, key: u64) -> Result<u64> {
        Ok(self.va_key(key)? + self.pe_bias)
    }
}
