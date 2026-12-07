//! elfmap — scan / carry / resolve / synth-shift / check. See SCHEMA.md.
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use sv_elfmap::carrier::{self, Carrier, Req};
use sv_elfmap::elf::{Elf, sha256_hex};
use sv_elfmap::{matcher, resolve, scan, synth};

const USAGE: &str = "usage:
  elfmap scan <elf> --out <dir>                      write <dir>/<sha>.json + <sha>.funcs.tsv
  elfmap carry <elf> --out <carrier.json> [--names F]... [--sites F]... [--keys F]... [--pe-bias HEX] [--max-via N]
  elfmap resolve <carrier.json> <elf> --out <dir> [--old-elf <elf>]   write <dir>/<sha>.tsv/.json
  elfmap synth-shift <elf> <out.elf> --at HEX --pad HEX
  elfmap check <resolved.tsv> (--identity | --shift AT:PAD:TEXTEND)  exit 1 unless every non-aux row is ok at the expected VA";

fn hexarg(s: &str) -> Result<u64> {
    let t = s
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X")
        .replace('_', "");
    u64::from_str_radix(&t, 16).with_context(|| format!("bad hex {s}"))
}

struct Args {
    pos: Vec<String>,
    opt: HashMap<String, Vec<String>>,
}
fn args() -> Args {
    let mut pos = vec![];
    let mut opt: HashMap<String, Vec<String>> = HashMap::new();
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < v.len() {
        if let Some(k) = v[i].strip_prefix("--") {
            if k == "identity" {
                opt.entry(k.into()).or_default().push("1".into());
                i += 1;
                continue;
            }
            opt.entry(k.into())
                .or_default()
                .push(v.get(i + 1).cloned().unwrap_or_default());
            i += 2;
        } else {
            pos.push(v[i].clone());
            i += 1;
        }
    }
    Args { pos, opt }
}
impl Args {
    fn one(&self, k: &str) -> Option<&str> {
        self.opt.get(k).and_then(|v| v.last()).map(|s| s.as_str())
    }
    fn all(&self, k: &str) -> Vec<String> {
        self.opt.get(k).cloned().unwrap_or_default()
    }
}

fn main() -> Result<()> {
    let a = args();
    let cmd = a.pos.first().map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "scan" => {
            let elf = Elf::open(Path::new(&a.pos[1]))?;
            let t = std::time::Instant::now();
            let m = scan::scan(&elf)?;
            let out = PathBuf::from(a.one("out").context("--out")?);
            std::fs::create_dir_all(&out)?;
            m.write_json(
                &elf,
                &mut BufWriter::new(std::fs::File::create(
                    out.join(format!("{}.json", m.sha256)),
                )?),
            )?;
            m.write_funcs_tsv(&mut BufWriter::new(std::fs::File::create(
                out.join(format!("{}.funcs.tsv", m.sha256)),
            )?))?;
            summary(&m, t);
        }
        "carry" => {
            let elf = Elf::open(Path::new(&a.pos[1]))?;
            let m = scan::scan(&elf)?;
            let bias = a.one("pe-bias").map(hexarg).transpose()?.unwrap_or(0x10000);
            let mut names: HashMap<u64, String> = HashMap::new();
            let mut reqs: BTreeMap<u64, Req> = BTreeMap::new();
            for f in a.all("names") {
                load_names(Path::new(&f), &mut names, &mut reqs)?;
            }
            for f in a.all("sites") {
                load_sites(Path::new(&f), bias, &mut reqs)?;
            }
            for f in a.all("keys") {
                load_keys(Path::new(&f), &mut reqs)?;
            }
            let max_via = a
                .one("max-via")
                .map(|s| s.parse())
                .transpose()?
                .unwrap_or(3);
            eprintln!(
                "carry: {} names, {} requested keys",
                names.len(),
                reqs.len()
            );
            let c = carrier::build(&elf, &m, &reqs, &names, max_via)?;
            let mut kinds: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
            for e in &c.entries {
                let k = kinds.entry(e.kind.as_str()).or_default();
                if e.aux { k.1 += 1 } else { k.0 += 1 }
            }
            eprintln!(
                "carry: {} entries (kind: requested/aux) {kinds:?}",
                c.entries.len()
            );
            let un: Vec<&str> = c
                .entries
                .iter()
                .filter(|e| e.src.iter().any(|s| s.starts_with("unanchored")))
                .map(|e| e.key.as_str())
                .collect();
            eprintln!(
                "carry: {} unanchored {:?}",
                un.len(),
                &un[..un.len().min(12)]
            );
            let out = a.one("out").context("--out")?;
            let mut w = BufWriter::new(std::fs::File::create(out)?);
            serde_json::to_writer(&mut w, &c)?;
        }
        "resolve" => {
            let cbytes = std::fs::read(&a.pos[1])?;
            let csha = sha256_hex(&cbytes);
            let c: Carrier = serde_json::from_slice(&cbytes)?;
            let elf = Elf::open(Path::new(&a.pos[2]))?;
            let t = std::time::Instant::now();
            let m = scan::scan(&elf)?;
            let mut r = resolve::Resolver::new(&c, &elf, &m);
            if let Some(old) = a.one("old-elf") {
                let oe = Elf::open(Path::new(old))?;
                if oe.sha256 != c.source_sha256 {
                    bail!(
                        "--old-elf sha {} != carrier source {}",
                        oe.sha256,
                        c.source_sha256
                    );
                }
                let om = scan::scan(&oe)?;
                let mm = matcher::match_maps(&om, &m);
                eprintln!(
                    "matcher: {} / {} old functions mapped ({} body-equal), {} data cells",
                    mm.funcs.len(),
                    om.funcs.len(),
                    mm.body_equal,
                    mm.data.len()
                );
                let mut xc: HashMap<u64, u64> = HashMap::new();
                for e in &c.entries {
                    let k = u64::from_str_radix(&e.key, 16)?;
                    if let Some(v) = mm.map_va(&om, k) {
                        xc.insert(k, v);
                    }
                }
                r.xc = Some(xc);
            }
            r.run();
            r.crosscheck();
            let out = PathBuf::from(a.one("out").context("--out")?);
            std::fs::create_dir_all(&out)?;
            let mut tsv = BufWriter::new(std::fs::File::create(
                out.join(format!("{}.tsv", m.sha256)),
            )?);
            let mut js = BufWriter::new(std::fs::File::create(
                out.join(format!("{}.json", m.sha256)),
            )?);
            r.write(&mut tsv, &mut js, &csha)?;
            tsv.flush()?;
            let mut st: BTreeMap<(String, &str, bool), usize> = BTreeMap::new();
            for (e, x) in c.entries.iter().zip(&r.res) {
                *st.entry((e.kind.clone(), x.status, e.aux)).or_default() += 1;
            }
            for ((k, s, aux), n) in &st {
                eprintln!("  {k:7} {s:9} {} {n}", if *aux { "aux" } else { "req" });
            }
            let ok = r.res.iter().filter(|x| x.ok()).count();
            eprintln!(
                "resolve: {ok}/{} ok in {:?} -> {}",
                r.res.len(),
                t.elapsed(),
                out.join(format!("{}.tsv", m.sha256)).display()
            );
        }
        "synth-shift" => {
            let elf = Elf::open(Path::new(&a.pos[1]))?;
            let m = scan::scan(&elf)?;
            let at = hexarg(a.one("at").context("--at")?)?;
            let pad = hexarg(a.one("pad").context("--pad")?)?;
            let mut out = synth::shift(&elf, &m, at, pad)?;
            if let Some(kf) = a.one("mutate-keys") {
                let every: usize = a
                    .one("mutate-every")
                    .map(|s| s.parse())
                    .transpose()?
                    .unwrap_or(10);
                let keys: Vec<u64> = std::fs::read_to_string(kf)?
                    .lines()
                    .filter_map(|l| hexarg(l.split('\t').next().unwrap_or("")).ok())
                    .collect();
                let done = synth::mutate(&elf, &m, &mut out, &keys, every, at, pad);
                let list: String = done.iter().map(|v| format!("{v:08X}\n")).collect();
                std::fs::write(format!("{}.mutated.txt", a.pos[2]), list)?;
                eprintln!(
                    "synth-shift: mutated one imm8 in {} key-bearing functions",
                    done.len()
                );
            }
            std::fs::write(&a.pos[2], &out)?;
            let ne = Elf::from_bytes(out)?;
            let nm = scan::scan(&ne)?;
            let text = elf.exec_segs()[0].clone();
            eprintln!(
                "synth-shift: {} -> {} funcs {} -> {}; TEXTEND={:X}",
                elf.sha256,
                ne.sha256,
                m.funcs.len(),
                nm.funcs.len(),
                text.va + text.filesz
            );
        }
        "check" => check(&a)?,
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
    Ok(())
}

fn summary(m: &scan::Map, t: std::time::Instant) {
    let (mut ni, mut nr, mut nc) = (0u64, 0u64, 0u64);
    for f in &m.funcs {
        ni += f.ninsn as u64;
        nr += f.refs.len() as u64;
        nc += f.calls.len() as u64;
    }
    let srcs: Vec<usize> = (0..3)
        .map(|s| m.funcs.iter().filter(|f| f.src == s).count())
        .collect();
    let mut sc: HashMap<(u64, u32), u32> = HashMap::new();
    for f in &m.funcs {
        *sc.entry((f.sig, f.size)).or_default() += 1;
    }
    let uniq = m.funcs.iter().filter(|f| sc[&(f.sig, f.size)] == 1).count();
    eprintln!(
        "scan {}: funcs {} (eh/call/gap {:?}, sig-unique {}), insns {ni}, calls {nc}, rip-refs {nr}, strings {}, tables {}, imports {} ({} with PLT), {:?}",
        m.sha256,
        m.funcs.len(),
        srcs,
        uniq,
        m.strings.len(),
        m.tables.len(),
        m.imports.len(),
        m.imports.iter().filter(|i| i.plt != 0).count(),
        t.elapsed()
    );
}

fn load_names(
    p: &Path,
    names: &mut HashMap<u64, String>,
    reqs: &mut BTreeMap<u64, Req>,
) -> Result<()> {
    let s = std::fs::read_to_string(p)?;
    let tag = p.to_string_lossy().replace('\\', "/");
    let mut n = 0;
    for line in s.lines() {
        let line = line.trim_end_matches('\r');
        let (va, name) = if line.starts_with("0x") {
            let mut it = line.split_whitespace();
            (
                it.next().unwrap().to_string(),
                it.next().unwrap_or("").to_string(),
            )
        } else if line.contains('\t') && !line.starts_with("va\t") {
            let c: Vec<&str> = line.split('\t').collect();
            if c.len() < 3 {
                continue;
            }
            (c[0].to_string(), c[2].to_string())
        } else {
            continue;
        };
        let Ok(k) = hexarg(&va) else { continue };
        if name.is_empty() {
            continue;
        }
        if !names.contains_key(&k) {
            names.insert(k, name);
            n += 1;
        }
        let r = reqs.entry(k).or_default();
        if r.srcs.len() < 4 {
            r.srcs.push(format!(
                "names:{}",
                tag.rsplit('/')
                    .take(2)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("/")
            ));
        }
    }
    eprintln!("names {}: {n} new", p.display());
    Ok(())
}

fn load_sites(p: &Path, bias: u64, reqs: &mut BTreeMap<u64, Req>) -> Result<()> {
    let s = std::fs::read_to_string(p)?;
    let mut lines = s.lines();
    let hdr: Vec<String> = lines
        .next()
        .unwrap_or("")
        .trim_end_matches('\r')
        .split('\t')
        .map(|x| x.to_string())
        .collect();
    let col = |n: &str| hdr.iter().position(|h| h == n);
    let (kc, pe) = match (col("pe_rva"), col("key")) {
        (Some(c), _) => (c, true),
        (None, Some(c)) => (c, false),
        _ => bail!("{}: need pe_rva or key column", p.display()),
    };
    let sc = col("bytes").or(col("size"));
    let stc = col("stock");
    let oc = col("caller").or(col("owner"));
    let mut n = 0;
    for line in lines {
        let c: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
        if c.len() <= kc {
            continue;
        }
        let mut k = hexarg(c[kc])?;
        if pe {
            k -= bias;
        }
        let r = reqs.entry(k).or_default();
        let size: Option<u32> = sc.and_then(|i| c.get(i)).and_then(|x| x.parse().ok());
        let stock = stc.and_then(|i| c.get(i)).map(|x| carrier::unhex(x));
        match (r.size, size) {
            (Some(a), Some(b)) if b > a => {
                r.size = Some(b);
                r.stock = stock;
            }
            (None, Some(_)) => {
                r.size = size;
                r.stock = stock;
            }
            _ => {}
        }
        let o = oc.and_then(|i| c.get(i)).unwrap_or(&"");
        if r.srcs.len() < 4 {
            r.srcs.push(format!("site:{o}"));
        }
        n += 1;
    }
    eprintln!("sites {}: {n} rows", p.display());
    Ok(())
}

fn load_keys(p: &Path, reqs: &mut BTreeMap<u64, Req>) -> Result<()> {
    let s = std::fs::read_to_string(p)?;
    let mut n = 0;
    for line in s.lines() {
        let c: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
        if c[0].starts_with('#') || c[0] == "key" || c[0].is_empty() {
            continue;
        }
        let Ok(k) = hexarg(c[0]) else { continue };
        let r = reqs.entry(k).or_default();
        if r.srcs.len() < 4 {
            r.srcs.push(format!("census:{}", c.get(1).unwrap_or(&"")));
        }
        n += 1;
    }
    eprintln!("keys {}: {n}", p.display());
    Ok(())
}

fn check(a: &Args) -> Result<()> {
    let s = std::fs::read_to_string(&a.pos[1])?;
    let shift = a
        .one("shift")
        .map(|x| x.split(':').map(hexarg).collect::<Result<Vec<_>>>())
        .transpose()?;
    let expect = |k: u64| match &shift {
        Some(v) if k >= v[0] && k < v[2] => k + v[1],
        _ => k,
    };
    let aux_of: HashMap<String, bool> = match a.one("json") {
        Some(j) => {
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(j)?)?;
            v["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    (
                        e["name"].as_str().unwrap().to_string(),
                        e["aux"].as_bool().unwrap_or(false),
                    )
                })
                .collect()
        }
        None => HashMap::new(),
    };
    let (mut good, mut bad, mut wrong) = (0, 0, 0);
    let mut fails: Vec<String> = vec![];
    let mut by: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for line in s.lines().skip(2) {
        let c: Vec<&str> = line.split('\t').collect();
        if aux_of.get(c[0]).copied().unwrap_or(false) {
            continue;
        }
        let k = hexarg(c[2])?;
        let ent = by.entry(c[1].to_string()).or_default();
        if c[6] == "ok" && hexarg(c[3])? == expect(k) {
            good += 1;
            ent.0 += 1;
            continue;
        }
        ent.1 += 1;
        if c[6] == "ok" {
            wrong += 1;
        } else {
            bad += 1;
        }
        if fails.len() < 40 {
            fails.push(format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                c[0], c[1], c[2], c[3], c[6], c[9]
            ));
        }
    }
    eprintln!(
        "check: {good} exact, {wrong} ok-but-WRONG-VA, {bad} refused; per kind (good,fail) {by:?}"
    );
    for f in &fails {
        eprintln!("  {f}");
    }
    if wrong > 0 || bad > 0 {
        std::process::exit(1);
    }
    Ok(())
}
