//! `elfmap resolve`: find every carrier entry in a target ELF by signature, then by propagation from
//! resolved neighbours (vias), verify uniqueness and stock bytes, emit name -> VA with evidence.
use crate::carrier::{Carrier, Entry, hex, pat_bytes, unhex};
use crate::elf::Elf;
use crate::scan::{Map, decode, read_cstr};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Res {
    pub va: Option<u64>,
    pub status: &'static str,
    pub method: &'static str,
    pub conf: f32,
    pub ev: Vec<String>,
}

impl Res {
    fn none() -> Res {
        Res {
            va: None,
            status: "missing",
            method: "-",
            conf: 0.0,
            ev: vec![],
        }
    }
    pub fn ok(&self) -> bool {
        self.status == "ok"
    }
}

pub struct Resolver<'a> {
    pub c: &'a Carrier,
    pub elf: &'a Elf,
    pub map: &'a Map,
    pub by_name: HashMap<&'a str, usize>,
    pub res: Vec<Res>,
    sig_ix: HashMap<(u64, u32), Vec<usize>>,
    ptr_in: HashMap<u64, Vec<u64>>,
    icache: std::cell::RefCell<HashMap<usize, Vec<u32>>>,
    /// old->new matcher result (cross-check): disagreement blocks an entry
    pub xc: Option<HashMap<u64, u64>>,
}

fn parse_sig(s: &Option<String>) -> u64 {
    s.as_deref()
        .map(|x| u64::from_str_radix(x, 16).unwrap_or(0))
        .unwrap_or(0)
}

impl<'a> Resolver<'a> {
    pub fn new(c: &'a Carrier, elf: &'a Elf, map: &'a Map) -> Self {
        let by_name = c
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.name.as_str(), i))
            .collect();
        let mut sig_ix: HashMap<(u64, u32), Vec<usize>> = HashMap::new();
        for (i, f) in map.funcs.iter().enumerate() {
            sig_ix.entry((f.sig, f.size)).or_default().push(i);
        }
        Resolver {
            c,
            elf,
            map,
            by_name,
            res: vec![Res::none(); c.entries.len()],
            sig_ix,
            icache: Default::default(),
            xc: None,
            ptr_in: {
                let mut p: HashMap<u64, Vec<u64>> = HashMap::new();
                for (c, t) in &map.relptr {
                    p.entry(*t).or_default().push(*c);
                }
                p
            },
        }
    }

    /// Function body at the resolved VA has the carrier's masked signature and size.
    fn body_equal(&self, i: usize) -> Option<usize> {
        let e = &self.c.entries[i];
        let va = self.res[i].va?;
        if !self.res[i].ok() || e.kind != "func" {
            return None;
        }
        let fi = *self.map.starts.get(&va)?;
        let f = &self.map.funcs[fi];
        (f.sig == parse_sig(&e.sig) && f.size == e.size).then_some(fi)
    }

    fn eval_via(&self, v: &crate::carrier::Via) -> Option<u64> {
        let &fi_e = self.by_name.get(v.from.as_str())?;
        let target = match v.op.as_str() {
            "n" => {
                let f = self.res[fi_e].va.filter(|_| self.res[fi_e].ok())?;
                if self.ptr_in.get(&f).map(|v| v.len()).unwrap_or(0) > 64 {
                    return None;
                }
                let mut c: Vec<u64> = self
                    .ptr_in
                    .get(&f)?
                    .iter()
                    .filter_map(|q| self.map.relptr.get(&((*q as i64 + v.at) as u64)).copied())
                    .collect();
                c.sort();
                c.dedup();
                if c.len() != 1 {
                    return None;
                }
                c[0]
            }
            "p" => {
                let base = self.res[fi_e].va.filter(|_| self.res[fi_e].ok())?;
                *self.map.relptr.get(&((base as i64 + v.at) as u64))?
            }
            op => {
                let (fi, at) = match self.body_equal(fi_e) {
                    Some(fi) => (fi, v.at),
                    None => {
                        // changed body: re-find the instruction by its masked context pattern
                        let va = self.res[fi_e].va.filter(|_| self.res[fi_e].ok())?;
                        let fi = *self.map.starts.get(&va)?;
                        let same = self.map.funcs[fi].size == self.c.entries[fi_e].size;
                        let o = self
                            .locate(fi, v.pat.as_deref()?, same.then_some(v.at as u32))
                            .ok()?;
                        (fi, o as i64)
                    }
                };
                let f = &self.map.funcs[fi];
                match op {
                    "C" => f.calls.iter().find(|c| c.0 as i64 == at)?.1,
                    "T" => f.tails.iter().find(|c| c.0 as i64 == at)?.1,
                    _ => f.refs.iter().find(|r| r.0 as i64 == at)?.1,
                }
            }
        };
        Some((target as i64 + v.delta) as u64)
    }

    /// Find the instruction offset in new function `fi` whose bytes match the core of `pat` (masked)
    /// with the best unique context score (>= 60% of the context bytes). Err(n) = n tied/insufficient.
    pub fn locate(&self, fi: usize, pat: &str, prefer: Option<u32>) -> Result<u32, usize> {
        let mut parts = pat.split('|');
        let (pre, core, post) = (
            pat_bytes(parts.next().unwrap_or("")),
            pat_bytes(parts.next().unwrap_or("")),
            pat_bytes(parts.next().unwrap_or("")),
        );
        let f = &self.map.funcs[fi];
        let body = self.elf.read(f.va, f.size as usize).unwrap_or(&[]);
        let insns = {
            let mut c = self.icache.borrow_mut();
            c.entry(fi)
                .or_insert_with(|| decode(self.elf, f.va, f.size, f.src).insns)
                .clone()
        };
        let m = |at: i64, p: &[(u8, bool)]| -> (usize, usize) {
            let (mut ok, mut tot) = (0, 0);
            for (i, &(b, must)) in p.iter().enumerate() {
                if !must {
                    continue;
                }
                tot += 1;
                let o = at + i as i64;
                if o >= 0 && (o as usize) < body.len() && body[o as usize] == b {
                    ok += 1;
                }
            }
            (ok, tot)
        };
        let mut scored: Vec<(usize, u32)> = vec![];
        let mut possible = 0;
        for &o in &insns {
            let (ok, tot) = m(o as i64, &core);
            if ok != tot || o as usize + core.len() > body.len() {
                continue;
            }
            let (a, ta) = m(o as i64 - pre.len() as i64, &pre);
            let (b, tb) = m(o as i64 + core.len() as i64, &post);
            possible = ta + tb;
            scored.push((a + b, o));
        }
        scored.sort_by(|x, y| y.0.cmp(&x.0));
        match scored.as_slice() {
            [] => Err(0),
            [(s0, o)] if *s0 * 10 >= possible * 6 => Ok(*o),
            [(s0, o), (s1, _), ..] if s0 > s1 && *s0 * 10 >= possible * 6 => Ok(*o),
            // tie between identical code runs: keep the original offset when it is among the best
            v if prefer.is_some_and(|p| v.iter().any(|(sc, o)| *sc == v[0].0 && *o == p))
                && v[0].0 * 10 >= possible * 6 =>
            {
                Ok(prefer.unwrap())
            }
            v => Err(v.len()),
        }
    }

    pub fn run(&mut self) {
        let mut nid_ix: HashMap<&str, Vec<u64>> = HashMap::new();
        for m in &self.map.imports {
            nid_ix.entry(m.nid.as_str()).or_default().push(m.slot);
        }
        let mut str_ix: HashMap<&str, Vec<u64>> = HashMap::new();
        for s in &self.map.strings {
            str_ix.entry(s.text.as_str()).or_default().push(s.va);
        }
        // Pass 0: identities that need no neighbours.
        for i in 0..self.c.entries.len() {
            let e = &self.c.entries[i];
            match e.kind.as_str() {
                "import" => {
                    let c = nid_ix
                        .get(e.nid.as_deref().unwrap_or(""))
                        .cloned()
                        .unwrap_or_default();
                    self.res[i] = match c.len() {
                        1 => Res {
                            va: Some(c[0]),
                            status: "ok",
                            method: "exact",
                            conf: 1.0,
                            ev: vec![format!("nid={}", e.nid.as_deref().unwrap_or(""))],
                        },
                        0 => Res {
                            ev: vec!["nid-absent".into()],
                            ..Res::none()
                        },
                        _ => Res {
                            status: "ambiguous",
                            ev: vec![format!("nid-slots={}", c.len())],
                            ..Res::none()
                        },
                    };
                }
                "func" => {
                    let c = self
                        .sig_ix
                        .get(&(parse_sig(&e.sig), e.size))
                        .map(|v| v.len())
                        .unwrap_or(0);
                    if c == 1 {
                        let fi = self.sig_ix[&(parse_sig(&e.sig), e.size)][0];
                        let f = &self.map.funcs[fi];
                        let exact = format!("{:016x}", f.exact) == *e.exact.as_ref().unwrap();
                        self.res[i] = Res {
                            va: Some(f.va),
                            status: "ok",
                            method: "exact",
                            conf: if exact { 1.0 } else { 0.99 },
                            ev: vec![
                                format!("sig={}", e.sig.as_deref().unwrap_or("")),
                                format!("bytes={}", if exact { "same" } else { "relocated" }),
                            ],
                        };
                    } else if c > 1 {
                        self.res[i].ev.push(format!("sig-cands={c}"));
                    }
                }
                "str" => {
                    let c = str_ix
                        .get(e.text.as_deref().unwrap_or(""))
                        .cloned()
                        .unwrap_or_default();
                    if c.len() == 1 {
                        self.res[i] = Res {
                            va: Some(c[0]),
                            status: "ok",
                            method: "exact",
                            conf: 0.98,
                            ev: vec!["text-unique".into()],
                        };
                    } else if c.len() > 1 {
                        self.res[i].ev.push(format!("text-cands={}", c.len()));
                    }
                }
                _ => {}
            }
        }
        // Propagation to fixpoint, then consistency; any entry found inconsistent is blocked and
        // everything derived by propagation is recomputed without it, until nothing new is blocked.
        let pass0 = self.res.clone();
        let mut blocked: std::collections::HashSet<usize> = Default::default();
        loop {
            loop {
                let mut changed = 0;
                for i in 0..self.c.entries.len() {
                    if self.res[i].ok()
                        || blocked.contains(&i)
                        || self.res[i].status == "ambiguous"
                        || self.c.entries[i].kind == "site"
                        || self.c.entries[i].kind == "import"
                    {
                        continue;
                    }
                    let e = &self.c.entries[i];
                    let votes: Vec<u64> = e.via.iter().filter_map(|v| self.eval_via(v)).collect();
                    if votes.is_empty() {
                        continue;
                    }
                    let first = votes[0];
                    if votes.iter().any(|&v| v != first) {
                        let mut u = votes.clone();
                        u.sort();
                        u.dedup();
                        self.res[i].status = "ambiguous";
                        self.res[i].ev.push(format!(
                            "via-conflict={}",
                            u.iter()
                                .map(|v| format!("{v:X}"))
                                .collect::<Vec<_>>()
                                .join("/")
                        ));
                        changed += 1;
                        continue;
                    }
                    let nv = votes.len();
                    let mut r = Res {
                        va: Some(first),
                        status: "ok",
                        method: "xref",
                        conf: (0.93 + 0.02 * nv as f32).min(0.99),
                        ev: vec![format!("vias={nv}/{}", e.via.len())],
                    };
                    r.ev.extend(self.res[i].ev.drain(..));
                    match e.kind.as_str() {
                        "func" => match self.map.starts.get(&first) {
                            Some(&fi) => {
                                let f = &self.map.funcs[fi];
                                if f.sig != parse_sig(&e.sig) || f.size != e.size {
                                    r.conf = 0.90;
                                    r.ev.push("body-changed".into());
                                    // a pointer-table slot can move when the table changes; only code
                                    // edges from identical bodies may carry a changed function
                                    let code_vote = e.via.iter().any(|v| {
                                        v.op != "p" && v.op != "n" && self.eval_via(v).is_some()
                                    });
                                    if !code_vote {
                                        r.status = "ambiguous";
                                        r.ev.push("ptr-only".into());
                                    }
                                } else {
                                    r.ev.push("sig=same".into());
                                }
                            }
                            None => {
                                r.status = "mismatch";
                                r.ev.push("not-a-function-start".into());
                            }
                        },
                        "str" => {
                            if read_cstr(self.elf, first).as_deref() != e.text.as_deref() {
                                r.status = "mismatch";
                                r.ev.push("text-differs".into());
                            }
                        }
                        _ => {
                            if self.elf.seg_of(first).is_none() {
                                r.status = "mismatch";
                                r.ev.push("unmapped".into());
                            }
                        }
                    }
                    if e.via.iter().any(|v| v.delta != 0) {
                        r.ev.push("base-relative".into());
                        if let Some(fb) = e.src.iter().find(|s| s.starts_with("far-base")) {
                            r.ev.push(fb.clone());
                            r.conf = r.conf.min(0.90);
                        }
                        r.conf = r.conf.min(0.95);
                    }
                    self.res[i] = r;
                    changed += 1;
                }
                if changed == 0 {
                    break;
                }
            }
            // Consistency: resolved entries must agree with every evaluable via and the matcher.
            let mut newly = 0;
            let mut notes: Vec<(usize, String)> = vec![];
            for i in 0..self.c.entries.len() {
                if !self.res[i].ok() || self.c.entries[i].kind == "import" || blocked.contains(&i) {
                    continue;
                }
                let e = &self.c.entries[i];
                let votes: Vec<u64> = e.via.iter().filter_map(|v| self.eval_via(v)).collect();
                let va = self.res[i].va.unwrap();
                let bad = votes.iter().filter(|&&v| v != va).count();
                let key = u64::from_str_radix(&e.key, 16).unwrap_or(0);
                let xc = self.xc.as_ref().and_then(|m| m.get(&key)).copied();
                if bad > 0 || xc.is_some_and(|x| x != va) {
                    blocked.insert(i);
                    newly += 1;
                    self.res[i].status = "ambiguous";
                    if bad > 0 {
                        self.res[i].ev.push(format!(
                            "vias-agree={}/{}",
                            votes.len() - bad,
                            votes.len()
                        ));
                        self.res[i].ev.push("via-disagrees".into());
                    }
                    if let Some(x) = xc.filter(|x| *x != va) {
                        self.res[i].ev.push(format!("xc=differs:{x:X}"));
                    }
                } else if !votes.is_empty() && self.res[i].method == "exact" {
                    notes.push((i, format!("vias-agree={}/{}", votes.len(), votes.len())));
                }
            }
            if newly == 0 {
                for (i, n) in notes {
                    self.res[i].ev.push(n);
                }
                break;
            }
            for i in 0..self.res.len() {
                if !blocked.contains(&i) && self.res[i].method == "xref" {
                    self.res[i] = pass0[i].clone();
                }
            }
        }
        // Unresolved functions with signature candidates.
        for i in 0..self.c.entries.len() {
            if self.res[i].va.is_none()
                && self.res[i].status == "missing"
                && self.c.entries[i].kind == "func"
                && self.res[i].ev.iter().any(|x| x.starts_with("sig-cands"))
            {
                self.res[i].status = "ambiguous";
            }
        }
        // Sites and stock windows.
        for i in 0..self.c.entries.len() {
            let e = &self.c.entries[i];
            if e.kind == "site" {
                self.res[i] = self.site(e);
            } else if e.kind == "func" && e.stock.is_some() && self.res[i].ok() {
                let va = self.res[i].va.unwrap();
                if !self.window_ok(va, e) {
                    self.res[i].status = "mismatch";
                    self.res[i].ev.push("entry-stock-differs".into());
                } else {
                    self.res[i].ev.push("stock=ok".into());
                }
            }
        }
    }

    fn window_ok(&self, va: u64, e: &Entry) -> bool {
        let st = unhex(e.stock.as_deref().unwrap_or(""));
        let mk = unhex(e.mask.as_deref().unwrap_or(""));
        match self.elf.read(va, st.len()) {
            Some(b) => b
                .iter()
                .zip(&st)
                .zip(&mk)
                .all(|((x, y), m)| *m == 0 || x == y),
            None => false,
        }
    }

    fn site(&self, e: &Entry) -> Res {
        let mut r = self.site_anchor(e);
        if let (Some(va), Some(io)) = (r.va, e.ioff) {
            r.va = Some(va + io as u64);
            r.ev.push(format!("in-insn+{io}"));
        }
        r
    }

    fn site_anchor(&self, e: &Entry) -> Res {
        let Some(fname) = e.func.as_deref() else {
            return Res {
                ev: vec!["unanchored".into()],
                ..Res::none()
            };
        };
        let Some(&fe) = self.by_name.get(fname) else {
            return Res {
                ev: vec!["no-func-entry".into()],
                ..Res::none()
            };
        };
        let fr = &self.res[fe];
        if !fr.ok() {
            return Res {
                status: if fr.status == "missing" {
                    "missing"
                } else {
                    "ambiguous"
                },
                ev: vec![format!("func-{}", fr.status)],
                ..Res::none()
            };
        }
        let off = e.off.unwrap_or(0) as u64;
        let fva = fr.va.unwrap();
        if self.body_equal(fe).is_some() {
            let va = fva + off;
            if self.window_ok(va, e) {
                return Res {
                    va: Some(va),
                    status: "ok",
                    method: "offset",
                    conf: fr.conf.min(0.99).max(0.9),
                    ev: vec![
                        format!("func={}", fr.method),
                        "body=same".into(),
                        "stock=ok".into(),
                    ],
                };
            }
            return Res {
                va: Some(va),
                status: "mismatch",
                method: "offset",
                conf: 0.0,
                ev: vec!["stock-differs".into()],
            };
        }
        // Body changed: rescan the function for the masked stock window, unique hit only.
        let Some(&fi) = self.map.starts.get(&fva) else {
            return Res {
                status: "mismatch",
                ev: vec!["func-not-start".into()],
                ..Res::none()
            };
        };
        if let Some(p) = e.pat.as_deref() {
            let fva2 = self.map.funcs[fi].va;
            let same = self.map.funcs[fi].size == self.c.entries[fe].size;
            return match self.locate(fi, p, same.then_some(e.off.unwrap_or(0))) {
                Ok(o) => Res {
                    va: Some(fva2 + o as u64),
                    status: "ok",
                    method: "offset",
                    conf: 0.92,
                    ev: vec![
                        "body-changed".into(),
                        "context-unique".into(),
                        format!("off={o:X}"),
                        "stock=ok".into(),
                    ],
                },
                Err(0) => Res {
                    status: "mismatch",
                    ev: vec!["body-changed".into(), "stock-not-found".into()],
                    ..Res::none()
                },
                Err(n) => Res {
                    status: "ambiguous",
                    ev: vec!["body-changed".into(), format!("context-ties={n}")],
                    ..Res::none()
                },
            };
        }
        let f = &self.map.funcs[fi];
        let st = unhex(e.stock.as_deref().unwrap_or(""));
        let mk = unhex(e.mask.as_deref().unwrap_or(""));
        let body = self.elf.read(f.va, f.size as usize).unwrap_or(&[]);
        let insns = decode(self.elf, f.va, f.size, f.src).insns;
        let hits: Vec<u64> = insns
            .iter()
            .map(|&o| o as usize)
            .filter(|&o| {
                o + st.len() <= body.len()
                    && body[o..o + st.len()]
                        .iter()
                        .zip(&st)
                        .zip(&mk)
                        .all(|((x, y), m)| *m == 0 || x == y)
            })
            .map(|o| f.va + o as u64)
            .collect();
        match hits.len() {
            1 => Res {
                va: Some(hits[0]),
                status: "ok",
                method: "offset",
                conf: 0.90,
                ev: vec![
                    "body-changed".into(),
                    "rescan-unique".into(),
                    "stock=ok".into(),
                ],
            },
            0 => Res {
                status: "mismatch",
                ev: vec!["body-changed".into(), "stock-not-found".into()],
                ..Res::none()
            },
            n => Res {
                status: "ambiguous",
                ev: vec!["body-changed".into(), format!("rescan-hits={n}")],
                ..Res::none()
            },
        }
    }

    /// Cross-check with the old->new matcher (old VA -> new VA). Disagreement refuses the entry.
    /// Annotate evidence with the old->new matcher verdict (disagreements were blocked in `run`).
    pub fn crosscheck(&mut self) {
        let Some(xc) = self.xc.take() else { return };
        for i in 0..self.c.entries.len() {
            let key = u64::from_str_radix(&self.c.entries[i].key, 16).unwrap_or(0);
            let Some(va) = self.res[i].va else { continue };
            match xc.get(&key) {
                Some(&x) if x == va => self.res[i].ev.push("xc=agree".into()),
                Some(_) => {}
                None => self.res[i].ev.push("xc=none".into()),
            }
        }
        self.xc = Some(xc);
    }

    pub fn write(
        &self,
        tsv: &mut impl std::io::Write,
        json: &mut impl std::io::Write,
        carrier_sha: &str,
    ) -> anyhow::Result<()> {
        let nok = self.res.iter().filter(|r| r.ok()).count();
        writeln!(
            tsv,
            "# sv-elfmap resolved v1 elf_sha256={} carrier_sha256={} pe_bias=10000 status={}/{}",
            self.map.sha256,
            carrier_sha,
            nok,
            self.res.len()
        )?;
        writeln!(
            tsv,
            "name\tkind\tkey\tva\tsize\tstock\tstatus\tmethod\tconfidence\tevidence"
        )?;
        let mut rows = vec![];
        for (e, r) in self.c.entries.iter().zip(&self.res) {
            let stock = match (e.kind.as_str(), r.va) {
                ("site", Some(va)) => self
                    .elf
                    .read(va, (e.size - e.ioff.unwrap_or(0)) as usize)
                    .map(hex)
                    .unwrap_or("-".into()),
                _ => "-".into(),
            };
            let va = r.va.map(|v| format!("{v:08X}")).unwrap_or("-".into());
            let mut evs = r.ev.clone();
            if !r.ok() {
                evs.extend(
                    e.src
                        .iter()
                        .filter(|s| s.starts_with("unanchored") || s.starts_with("nonloaded"))
                        .cloned(),
                );
            }
            let ev = if evs.is_empty() {
                "-".into()
            } else {
                evs.join(";")
            };
            writeln!(
                tsv,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{}",
                e.name, e.kind, e.key, va, e.size, stock, r.status, r.method, r.conf, ev
            )?;
            rows.push(serde_json::json!({"name": e.name, "kind": e.kind, "key": e.key, "va": va, "size": e.size, "stock": stock,
                "status": r.status, "method": r.method, "confidence": (r.conf * 100.0).round() / 100.0, "evidence": ev, "aux": e.aux}));
        }
        serde_json::to_writer(
            json,
            &serde_json::json!({"schema": "sv-elfmap/resolved/v1", "elf_sha256": self.map.sha256,
            "carrier_sha256": carrier_sha, "pe_bias": "0x10000", "entries": rows}),
        )?;
        Ok(())
    }
}
