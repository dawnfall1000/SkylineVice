//! `elfmap carry`: describe named 1.0 entries without VAs (signature, containing function + offset,
//! xref roles, pointer-table cells, string text, import NID).
use crate::elf::Elf;
use crate::scan::{Decoded, Map, decode};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// In-edge: `from` (another carrier entry) reaches this entry. Edge ops:
/// `C` direct call at insn offset `at`, `T` tail jump, `r w m a c j` rip-relative ref kinds,
/// `p` RELATIVE pointer cell at `from + at`. Candidate VA = edge target in the new ELF + `delta`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Via {
    pub from: String,
    pub at: i64,
    pub op: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub delta: i64,
    /// code edges: masked pattern `pre|insn|post` (hex, `??` = relocated) to re-find the
    /// instruction when the source function's body changed
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pat: Option<String>,
}
fn is_zero(v: &i64) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Entry {
    pub name: String,
    pub kind: String,
    pub key: String,
    pub size: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sig: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub func: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<u32>,
    /// stock window (sites, and functions that are patched at their entry)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<String>,
    /// per byte `ff` = must match, `00` = relocated operand (masked)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
    /// sites: masked pattern `pre|window|post` (48 bytes of context each side, within the function)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pat: Option<String>,
    /// sites inside an instruction: byte offset of the key within the anchoring instruction
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ioff: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nid: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<Via>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub aux: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub src: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Carrier {
    pub schema: String,
    pub source_sha256: String,
    pub pe_bias: String,
    pub entries: Vec<Entry>,
}

#[derive(Default, Clone)]
pub struct Req {
    pub name: Option<String>,
    pub size: Option<u32>,
    pub stock: Option<Vec<u8>>,
    pub srcs: Vec<String>,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect()
}
pub fn key_str(k: u64) -> String {
    format!("{k:08X}")
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_whitespace() || c == '\t' {
                '_'
            } else {
                c
            }
        })
        .collect()
}

pub struct Index<'a> {
    pub map: &'a Map,
    pub sigcount: HashMap<(u64, u32), u32>,
    /// target -> (func idx, off, op)
    pub inbound: HashMap<u64, Vec<(u32, u32, u8)>>,
    /// pointer target -> cells
    pub ptr_in: HashMap<u64, Vec<u64>>,
    /// cell -> table start
    pub cell_table: HashMap<u64, u64>,
}

impl<'a> Index<'a> {
    pub fn new(map: &'a Map) -> Index<'a> {
        let mut sigcount: HashMap<(u64, u32), u32> = HashMap::new();
        let mut inbound: HashMap<u64, Vec<(u32, u32, u8)>> = HashMap::new();
        for (fi, f) in map.funcs.iter().enumerate() {
            *sigcount.entry((f.sig, f.size)).or_default() += 1;
            for &(o, t) in &f.calls {
                inbound.entry(t).or_default().push((fi as u32, o, b'C'));
            }
            for &(o, t) in &f.tails {
                inbound.entry(t).or_default().push((fi as u32, o, b'T'));
            }
        }
        for (t, v) in &map.xrefs {
            inbound.entry(*t).or_default().extend(v.iter().copied());
        }
        let mut ptr_in: HashMap<u64, Vec<u64>> = HashMap::new();
        for (c, t) in &map.relptr {
            ptr_in.entry(*t).or_default().push(*c);
        }
        for v in ptr_in.values_mut() {
            v.sort();
        }
        let mut cell_table = HashMap::new();
        for t in &map.tables {
            for i in 0..t.targets.len() {
                cell_table.insert(t.va + 8 * i as u64, t.va);
            }
        }
        Index {
            map,
            sigcount,
            inbound,
            ptr_in,
            cell_table,
        }
    }
    pub fn unique(&self, fi: usize) -> bool {
        let f = &self.map.funcs[fi];
        self.sigcount.get(&(f.sig, f.size)).copied() == Some(1)
    }
}

pub fn build(
    elf: &Elf,
    map: &Map,
    reqs: &BTreeMap<u64, Req>,
    names: &HashMap<u64, String>,
    max_via: usize,
) -> Result<Carrier> {
    let ix = Index::new(map);
    let mut entries: BTreeMap<u64, Entry> = BTreeMap::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(u64, bool, u32)> = reqs.keys().map(|k| (*k, false, 0)).collect();
    let mut dcache: HashMap<usize, Decoded> = HashMap::new();
    let mut warnings = 0usize;
    let exec_end = elf
        .exec_segs()
        .iter()
        .map(|s| s.va + s.filesz)
        .max()
        .unwrap_or(0);

    let name_for = |k: u64, dflt: String, used: &mut HashSet<String>| -> String {
        let base = names.get(&k).map(|s| sanitize(s)).unwrap_or(dflt);
        let n = if used.contains(&base) {
            format!("{base}_{k:08X}")
        } else {
            base
        };
        used.insert(n.clone());
        n
    };
    // First pass: reserve names for requested + named keys so aux defaults never steal them.
    let mut pending_names: HashMap<u64, String> = HashMap::new();

    while let Some((k, aux, depth)) = queue.pop_front() {
        if entries.contains_key(&k) {
            continue;
        }
        let req = reqs.get(&k).cloned().unwrap_or_default();
        let mut e = Entry {
            key: key_str(k),
            aux: aux && !reqs.contains_key(&k),
            src: req.srcs.clone(),
            ..Default::default()
        };
        let mut deps: Vec<u64> = vec![];
        let want_via = depth < 3;
        if let Some(&ii) = map.slot_import.get(&k) {
            let nid = map.imports[ii].nid.clone();
            e.kind = "import".into();
            e.size = 8;
            e.name = name_for(k, sanitize(&format!("imp_{}", nid)), &mut used);
            e.nid = Some(nid);
        } else if let Some(&fi) = map.starts.get(&k) {
            let f = &map.funcs[fi];
            e.kind = "func".into();
            e.size = f.size;
            e.sig = Some(format!("{:016x}", f.sig));
            e.exact = Some(format!("{:016x}", f.exact));
            e.name = name_for(k, format!("sub_{k:08X}"), &mut used);
            if let Some(w) = req.size.filter(|_| req.stock.is_some()) {
                let d = dcache
                    .entry(fi)
                    .or_insert_with(|| decode(elf, f.va, f.size, f.src));
                let (st, mk) = window(elf, d, k, 0, w);
                check_stock(&req, &st, k, &mut warnings);
                e.stock = Some(hex(&st));
                e.mask = Some(mk);
            }
            if want_via || !ix.unique(fi) {
                add_vias(&ix, k, 0, &mut e, &mut deps, max_via);
            }
        } else if k < exec_end && elf.is_exec(k) {
            e.kind = "site".into();
            match map.func_containing(k) {
                Some(fi) => {
                    let f = &map.funcs[fi];
                    let off = (k - f.va) as u32;
                    let d = dcache
                        .entry(fi)
                        .or_insert_with(|| decode(elf, f.va, f.size, f.src));
                    let boundary = d.insns.binary_search(&off);
                    // a key inside an instruction (operand/immediate patch) is anchored on the
                    // containing instruction: window = that instruction, `ioff` = byte offset in it
                    let (aoff, ioff) = match boundary {
                        Ok(_) => (off, 0u32),
                        Err(i) => {
                            let s0 = d.insns[i.saturating_sub(1)];
                            (s0, off - s0)
                        }
                    };
                    let w = match (boundary, req.size) {
                        (Ok(_), Some(w)) => w,
                        (Ok(i), None) => d.insns.get(i + 1).copied().unwrap_or(f.size) - off,
                        (Err(i), _) => (d.insns.get(i).copied().unwrap_or(f.size) - aoff)
                            .max(ioff + req.size.unwrap_or(1)),
                    };
                    if boundary.is_err() {
                        e.src.push("nonboundary".into());
                        e.ioff = Some(ioff);
                    }
                    let (st, mk) = window(elf, d, f.va + aoff as u64, aoff, w);
                    if boundary.is_ok() {
                        check_stock(&req, &st, k, &mut warnings);
                    }
                    e.size = w;
                    e.off = Some(aoff);
                    e.stock = Some(hex(&st));
                    e.mask = Some(mk);
                    e.pat = Some(pattern(elf, d, f.va, aoff, w, 48, 48));
                    let fname = entries
                        .get(&f.va)
                        .map(|x| x.name.clone())
                        .unwrap_or_else(|| {
                            pending_names
                                .entry(f.va)
                                .or_insert_with(|| {
                                    name_for(f.va, format!("sub_{:08X}", f.va), &mut used)
                                })
                                .clone()
                        });
                    e.name = name_for(k, format!("{fname}+{off:X}"), &mut used);
                    e.func = Some(fname);
                    deps.push(f.va);
                }
                None => {
                    e.name = name_for(k, format!("site_{k:08X}"), &mut used);
                    e.src.push("unanchored:no-function".into());
                }
            }
        } else {
            let is_str = map.str_at.get(&k);
            let is_tab = map.tables.binary_search_by_key(&k, |t| t.va).is_ok();
            e.kind = if is_str.is_some() {
                "str"
            } else if is_tab {
                "vtbl"
            } else {
                "data"
            }
            .into();
            e.size = req.size.unwrap_or(if let Some(&si) = is_str {
                map.strings[si].text.len() as u32 + 1
            } else {
                8
            });
            let pre = match e.kind.as_str() {
                "str" => "str",
                "vtbl" => "vt",
                _ => "g",
            };
            e.name = name_for(k, format!("{pre}_{k:08X}"), &mut used);
            if let Some(&si) = is_str {
                e.text = Some(map.strings[si].text.clone());
            }
            add_vias(&ix, k, 0, &mut e, &mut deps, max_via.max(4));
            if e.via.is_empty() {
                // struct field / array element: nearest preceding code-referenced cell in the same segment
                // (nearest code-referenced cell on either side, same segment; preceding preferred)
                let i = map.data_targets.partition_point(|&t| t <= k);
                let seg = elf.seg_of(k).map(|s| s.idx);
                let mut near: Vec<(u64, u64)> = vec![];
                for j in i.saturating_sub(4)..(i + 4).min(map.data_targets.len()) {
                    let b = map.data_targets[j];
                    if elf.seg_of(b).map(|s| s.idx) == seg {
                        let d = if b <= k { k - b } else { (b - k) * 2 };
                        near.push((d, b));
                    }
                }
                near.sort();
                for (d, b) in near {
                    if d > 0x40_0000 {
                        break;
                    }
                    add_vias(
                        &ix,
                        b,
                        k as i64 - b as i64,
                        &mut e,
                        &mut deps,
                        max_via.max(4),
                    );
                    if !e.via.is_empty() {
                        if d > 0x10000 {
                            e.src.push(format!("far-base:{:+X}", k as i64 - b as i64));
                        }
                        break;
                    }
                }
            }
            if e.via.len() < 2 && depth < 5 {
                // referenced only through RELATIVE pointer cells: anchor on the cell (itself a data entry)
                if let Some(cells) = ix.ptr_in.get(&k) {
                    for &c in cells.iter().take(2) {
                        if e.via.iter().any(|v| v.op == "p") {
                            break;
                        }
                        if ix.cell_table.contains_key(&c)
                            && ix.inbound.contains_key(&ix.cell_table[&c])
                        {
                            continue;
                        }
                        e.via.push(Via {
                            from: format!("{c:X}"),
                            at: 0,
                            op: "p".into(),
                            delta: 0,
                            pat: None,
                        });
                        deps.push(c);
                    }
                }
            }
            if e.via.is_empty() {
                e.src.push("unanchored:no-xref".into());
            }
            if elf.seg_of(k).map(|s| s.flags == 0).unwrap_or(true) {
                // e.g. ELF >= end of the last RW PT_LOAD memsz: not title data in the ELF; the
                // relinked image places its own storage there (layout-dependent, not resolvable)
                e.src.push("nonloaded-segment".into());
            }
        }
        if let Some(n) = pending_names.remove(&k) {
            used.remove(&e.name);
            e.name = n;
        }
        // Resolve dependency names now (their entries are created later in the queue).
        for v in &mut e.via {
            let fk = u64::from_str_radix(&v.from, 16).unwrap();
            if v.op != "p" && v.op != "n" {
                if let Some(&fi) = map.starts.get(&fk) {
                    let f = &map.funcs[fi];
                    let d = dcache
                        .entry(fi)
                        .or_insert_with(|| decode(elf, f.va, f.size, f.src));
                    let off = v.at as u32;
                    if let Ok(i) = d.insns.binary_search(&off) {
                        let len = d.insns.get(i + 1).copied().unwrap_or(f.size) - off;
                        v.pat = Some(pattern(elf, d, f.va, off, len, 16, 16));
                    }
                }
            }
            let fname = entries.get(&fk).map(|x| x.name.clone()).unwrap_or_else(|| {
                pending_names
                    .entry(fk)
                    .or_insert_with(|| {
                        let d = if map.starts.contains_key(&fk) {
                            format!("sub_{fk:08X}")
                        } else if map.tables.binary_search_by_key(&fk, |t| t.va).is_ok() {
                            format!("vt_{fk:08X}")
                        } else {
                            format!("g_{fk:08X}")
                        };
                        name_for(fk, d, &mut used)
                    })
                    .clone()
            });
            v.from = fname;
        }
        for d in deps {
            if !entries.contains_key(&d) {
                queue.push_back((d, true, depth + 1));
            }
        }
        entries.insert(k, e);
    }
    if warnings > 0 {
        eprintln!("carry: {warnings} stock mismatches vs requested stock (see src=stock-mismatch)");
    }
    Ok(Carrier {
        schema: "sv-elfmap/carrier/v1".into(),
        source_sha256: map.sha256.clone(),
        pe_bias: "0x10000".into(),
        entries: entries.into_values().collect(),
    })
}

fn check_stock(req: &Req, st: &[u8], k: u64, warnings: &mut usize) {
    if let Some(s) = &req.stock {
        if s.as_slice() != st {
            *warnings += 1;
            if *warnings <= 10 {
                eprintln!(
                    "  stock mismatch at {k:08X}: req {} elf {}",
                    hex(s),
                    hex(st)
                );
            }
        }
    }
}

/// Stock bytes and mask (`ff` keep / `00` relocated) for [k, k+w) using the decoded containing function.
pub fn window(elf: &Elf, d: &Decoded, k: u64, off: u32, w: u32) -> (Vec<u8>, String) {
    let st = elf
        .read(k, w as usize)
        .map(|b| b.to_vec())
        .unwrap_or_default();
    let mut mk = String::new();
    for i in 0..st.len() {
        let o = off as usize + i;
        mk.push_str(if o < d.mask.len() && d.mask[o] != 0 {
            "00"
        } else {
            "ff"
        });
    }
    (st, mk)
}

/// In-edges of `target`: callers/referrers (code) and RELATIVE pointer cells. Prefers sources whose
/// masked signature is unique (they resolve by signature alone). `delta` is added to the edge target.
fn add_vias(ix: &Index, target: u64, delta: i64, e: &mut Entry, deps: &mut Vec<u64>, max: usize) {
    let map = ix.map;
    let mut cands: Vec<(u8, u64, i64, u8)> = vec![]; // (rank, from key, at, op)
    if let Some(v) = ix.inbound.get(&target) {
        for &(fi, o, op) in v {
            let f = &map.funcs[fi as usize];
            if f.va == target {
                continue;
            }
            let rank = if ix.unique(fi as usize) { 0 } else { 2 };
            cands.push((rank, f.va, o as i64, op));
        }
    }
    if let Some(cells) = ix.ptr_in.get(&target) {
        for &c in cells.iter().take(16) {
            // anchor the cell on the nearest code-referenced cell at or below it (vtables are
            // referenced as `lea [vt+0x10]`, arrays by their base), within the same table/struct span
            let i = map.data_targets.partition_point(|&t| t <= c);
            if i > 0 && c - map.data_targets[i - 1] <= 0x1000 {
                let b = map.data_targets[i - 1];
                cands.push((1, b, (c - b) as i64, b'p'));
            } else if i < map.data_targets.len() && map.data_targets[i] - c <= 0x400 {
                let b = map.data_targets[i];
                cands.push((1, b, c as i64 - b as i64, b'p'));
            }
        }
        // neighbour cells in the same pointer run: "the cell after the one that points to F"
        // (rarest neighbour within 4 slots first: a target pointed to from few cells pins the run)
        for &c in cells.iter().take(4) {
            for d in [8i64, 16, 24, 32] {
                for (nb, at) in [((c as i64 - d) as u64, d), ((c as i64 + d) as u64, -d)] {
                    if let Some(&t) = map.relptr.get(&nb) {
                        let pop = ix.ptr_in.get(&t).map(|v| v.len()).unwrap_or(0);
                        if t != target && pop <= 64 {
                            cands.push((2 + pop.min(200) as u8, t, at, b'n'));
                        }
                    }
                }
            }
        }
    }
    cands.sort();
    cands.dedup_by_key(|c| (c.1, c.2, c.3));
    let mut seen_from = HashSet::new();
    let (mut ncode, mut nptr) = (0usize, 0usize);
    for (_, from, at, op) in cands {
        let is_ptr = op == b'p' || op == b'n';
        if (!is_ptr && ncode >= max) || (is_ptr && nptr >= 3) {
            continue;
        }
        if !seen_from.insert((from, op)) {
            continue;
        }
        if is_ptr {
            nptr += 1
        } else {
            ncode += 1
        }
        e.via.push(Via {
            from: format!("{from:X}"),
            at,
            op: (op as char).to_string(),
            delta,
            pat: None,
        });
        deps.push(from);
    }
}

/// Masked byte pattern `pre|core|post` around [off, off+len) of a decoded function (`??` = masked).
pub fn pattern(
    elf: &Elf,
    d: &Decoded,
    fva: u64,
    off: u32,
    len: u32,
    pre: u32,
    post: u32,
) -> String {
    let size = d.mask.len() as u32;
    let body = elf.read(fva, size as usize).unwrap_or(&[]);
    let seg = |a: u32, b: u32| -> String {
        (a..b.min(size))
            .map(|o| {
                if d.mask[o as usize] != 0 {
                    "??".to_string()
                } else {
                    format!("{:02x}", body[o as usize])
                }
            })
            .collect()
    };
    format!(
        "{}|{}|{}",
        seg(off.saturating_sub(pre), off),
        seg(off, off + len),
        seg(off + len, off + len + post)
    )
}

/// Parse one pattern segment into (byte, must_match).
pub fn pat_bytes(s: &str) -> Vec<(u8, bool)> {
    (0..s.len() / 2)
        .map(|i| {
            let h = &s[2 * i..2 * i + 2];
            if h == "??" {
                (0, false)
            } else {
                (u8::from_str_radix(h, 16).unwrap_or(0), true)
            }
        })
        .collect()
}
