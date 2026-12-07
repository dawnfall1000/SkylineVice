//! `elfmap scan`: functions, call graph, rip-relative data refs, strings, pointer tables, imports.
use crate::elf::{Elf, Import};
use anyhow::Result;
use iced_x86::{
    Decoder, DecoderOptions, FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess,
    OpKind,
};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};

pub const SRC_EH: u8 = 0;
pub const SRC_CALL: u8 = 1;
pub const SRC_GAP: u8 = 2;
pub const SRCN: [&str; 3] = ["eh", "call", "gap"];

/// Reference kinds (rip-relative memory operands).
pub const R_READ: u8 = b'r';
pub const R_WRITE: u8 = b'w';
pub const R_RMW: u8 = b'm';
pub const R_ADDR: u8 = b'a'; // lea / no memory access
pub const R_ICALL: u8 = b'c'; // call [rip+x]
pub const R_IJMP: u8 = b'j'; // jmp [rip+x]

#[derive(Clone, Debug, Default)]
pub struct Func {
    pub va: u64,
    pub size: u32,
    pub src: u8,
    pub sig: u64,
    pub exact: u64,
    pub ninsn: u32,
    pub bad: u32,
    /// (insn offset, target) for direct calls leaving the function.
    pub calls: Vec<(u32, u64)>,
    /// (insn offset, target) for direct jumps leaving the function (tail jumps).
    pub tails: Vec<(u32, u64)>,
    /// (insn offset, target, kind) rip-relative references.
    pub refs: Vec<(u32, u64, u8)>,
}

pub struct Decoded {
    pub func: Func,
    /// per byte: 1 = masked (relocatable operand), 0 = stock byte
    pub mask: Vec<u8>,
    /// instruction start offsets
    pub insns: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Str {
    pub va: u64,
    pub text: String,
    pub xrefs: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub va: u64,
    pub targets: Vec<u64>,
}

pub struct Map {
    pub sha256: String,
    pub funcs: Vec<Func>,
    pub starts: HashMap<u64, usize>,
    pub strings: Vec<Str>,
    pub str_at: HashMap<u64, usize>,
    pub tables: Vec<Table>,
    pub imports: Vec<Import>,
    pub slot_import: HashMap<u64, usize>,
    /// RELATIVE pointer cells: slot -> target
    pub relptr: HashMap<u64, u64>,
    /// sorted unique rip-relative targets outside exec (data cells referenced by code)
    pub data_targets: Vec<u64>,
    /// target -> list of (func index, insn offset, kind)
    pub xrefs: HashMap<u64, Vec<(u32, u32, u8)>>,
}

pub fn fnv(h: &mut u64, b: u8) {
    *h ^= b as u64;
    *h = h.wrapping_mul(0x100_0000_01b3);
}

pub fn decode(elf: &Elf, va: u64, size: u32, src: u8) -> Decoded {
    let bytes = elf.read(va, size as usize).unwrap_or(&[]);
    let end = va + bytes.len() as u64;
    let mut f = Func {
        va,
        size: bytes.len() as u32,
        src,
        ..Default::default()
    };
    let mut mask = vec![0u8; bytes.len()];
    let mut insns = Vec::new();
    let mut dec = Decoder::with_ip(64, bytes, va, DecoderOptions::NONE);
    let mut ins = Instruction::default();
    let mut info = InstructionInfoFactory::new();
    while dec.can_decode() {
        let pos = dec.position();
        dec.decode_out(&mut ins);
        let len = ins.len();
        insns.push(pos as u32);
        f.ninsn += 1;
        if ins.is_invalid() {
            f.bad += 1;
            continue;
        }
        let off = pos as u32;
        if ins.is_ip_rel_memory_operand() {
            let t = ins.ip_rel_memory_address();
            let co = dec.get_constant_offsets(&ins);
            if co.has_displacement() {
                let d = pos + co.displacement_offset();
                for m in &mut mask[d..d + co.displacement_size()] {
                    *m = 1;
                }
            }
            let kind = match ins.flow_control() {
                FlowControl::IndirectCall => R_ICALL,
                FlowControl::IndirectBranch => R_IJMP,
                _ if ins.mnemonic() == Mnemonic::Lea => R_ADDR,
                _ => {
                    let i = info.info(&ins);
                    let mut k = R_READ;
                    for o in 0..ins.op_count() {
                        if ins.op_kind(o) == OpKind::Memory {
                            k = match i.op_access(o) {
                                OpAccess::Write | OpAccess::CondWrite => R_WRITE,
                                OpAccess::ReadWrite | OpAccess::ReadCondWrite => R_RMW,
                                OpAccess::NoMemAccess => R_ADDR,
                                _ => R_READ,
                            };
                        }
                    }
                    k
                }
            };
            f.refs.push((off, t, kind));
        }
        if ins.op_count() > 0 && ins.op0_kind() == OpKind::NearBranch64 {
            let t = ins.near_branch_target();
            if t < va || t >= end {
                let rel = t.wrapping_sub(ins.next_ip()) as i64;
                let tail = &bytes[pos..pos + len];
                let w = if len >= 5
                    && i32::from_le_bytes(tail[len - 4..].try_into().unwrap()) as i64 == rel
                {
                    4
                } else {
                    1
                };
                for m in &mut mask[pos + len - w..pos + len] {
                    *m = 1;
                }
                match ins.flow_control() {
                    FlowControl::Call => f.calls.push((off, t)),
                    _ => f.tails.push((off, t)),
                }
            }
        }
    }
    let (mut s, mut e) = (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64);
    for (i, &b) in bytes.iter().enumerate() {
        fnv(&mut s, if mask[i] != 0 { 0 } else { b });
        fnv(&mut s, mask[i]);
        fnv(&mut e, b);
    }
    for b in (bytes.len() as u32).to_le_bytes() {
        fnv(&mut s, b);
        fnv(&mut e, b);
    }
    f.sig = s;
    f.exact = e;
    Decoded {
        func: f,
        mask,
        insns,
    }
}

fn is_pad(b: u8) -> bool {
    b == 0xcc || b == 0x00 || b == 0x90
}

pub fn scan(elf: &Elf) -> Result<Map> {
    let exec = elf.exec_segs();
    let in_exec = |va: u64| exec.iter().any(|s| va >= s.va && va < s.va + s.filesz);
    let mut ranges: Vec<(u64, u64, u8)> = elf
        .eh_functions()?
        .into_iter()
        .filter(|(b, r)| *r > 0 && in_exec(*b))
        .map(|(b, r)| (b, r, SRC_EH))
        .collect();
    ranges.sort();
    ranges.dedup_by_key(|r| r.0);
    let mut funcs: Vec<Func> = ranges
        .par_iter()
        .map(|&(b, r, s)| decode(elf, b, r as u32, s).func)
        .collect();

    // Code not covered by unwind info: split at call/tail targets, trim padding.
    let mut targets: BTreeSet<u64> = BTreeSet::new();
    for f in &funcs {
        for &(_, t) in f.calls.iter().chain(f.tails.iter()) {
            if in_exec(t) {
                targets.insert(t);
            }
        }
        for &(_, t, _) in &f.refs {
            if in_exec(t) {
                targets.insert(t);
            }
        }
    }
    targets.insert(elf.entry);
    let mut extra: Vec<(u64, u64, u8)> = Vec::new();
    for s in &exec {
        let mut cursor = s.va;
        let seg_end = s.va + s.filesz;
        let mut bounds: Vec<(u64, u64)> = ranges
            .iter()
            .filter(|r| r.0 >= s.va && r.0 < seg_end)
            .map(|r| (r.0, r.0 + r.1))
            .collect();
        bounds.push((seg_end, seg_end));
        for (b, e) in bounds {
            if b > cursor {
                gap_pieces(elf, cursor, b, &targets, &mut extra);
            }
            cursor = cursor.max(e);
        }
    }
    let more: Vec<Func> = extra
        .par_iter()
        .map(|&(b, r, s)| decode(elf, b, r as u32, s).func)
        .collect();
    funcs.extend(more);
    funcs.sort_by_key(|f| f.va);
    let starts: HashMap<u64, usize> = funcs.iter().enumerate().map(|(i, f)| (f.va, i)).collect();

    // Relocations: pointer cells and tables.
    let relas = elf.relas(false);
    let mut relptr = HashMap::new();
    let mut rel_sorted: Vec<(u64, u64)> = Vec::new();
    for r in &relas {
        if r.typ == 8 {
            relptr.insert(r.off, r.addend as u64);
            rel_sorted.push((r.off, r.addend as u64));
        }
    }
    rel_sorted.sort();
    let mut tables = Vec::new();
    let mut i = 0;
    while i < rel_sorted.len() {
        let mut j = i;
        while j < rel_sorted.len()
            && starts.contains_key(&rel_sorted[j].1)
            && (j == i || rel_sorted[j].0 == rel_sorted[j - 1].0 + 8)
        {
            j += 1;
        }
        if j - i >= 2 {
            tables.push(Table {
                va: rel_sorted[i].0,
                targets: rel_sorted[i..j].iter().map(|x| x.1).collect(),
            });
            i = j;
        } else {
            i += 1;
        }
    }

    // Xrefs and strings.
    let mut xrefs: HashMap<u64, Vec<(u32, u32, u8)>> = HashMap::new();
    for (fi, f) in funcs.iter().enumerate() {
        for &(o, t, k) in &f.refs {
            xrefs.entry(t).or_default().push((fi as u32, o, k));
        }
    }
    let mut data_targets: Vec<u64> = xrefs.keys().copied().filter(|t| !in_exec(*t)).collect();
    data_targets.sort();
    let mut cand: HashSet<u64> = data_targets.iter().copied().collect();
    for &t in relptr.values() {
        if !in_exec(t) {
            cand.insert(t);
        }
    }
    let mut strings: Vec<Str> = cand
        .par_iter()
        .filter_map(|&va| {
            read_cstr(elf, va).map(|text| Str {
                va,
                text,
                xrefs: vec![],
            })
        })
        .collect();
    strings.sort_by_key(|s| s.va);
    for s in &mut strings {
        if let Some(x) = xrefs.get(&s.va) {
            s.xrefs = x
                .iter()
                .map(|&(fi, o, _)| funcs[fi as usize].va + o as u64)
                .collect();
        }
    }
    let str_at = strings.iter().enumerate().map(|(i, s)| (s.va, i)).collect();

    let mut imports = elf.imports();
    let slot_import: HashMap<u64, usize> = imports
        .iter()
        .enumerate()
        .map(|(i, m)| (m.slot, i))
        .collect();
    for f in &funcs {
        if let Some(&(0, t, R_IJMP)) = f.refs.first() {
            if let Some(&i) = slot_import.get(&t) {
                if imports[i].plt == 0 {
                    imports[i].plt = f.va;
                }
            }
        }
    }
    Ok(Map {
        sha256: elf.sha256.clone(),
        funcs,
        starts,
        strings,
        str_at,
        tables,
        imports,
        slot_import,
        relptr,
        data_targets,
        xrefs,
    })
}

fn gap_pieces(elf: &Elf, b: u64, e: u64, targets: &BTreeSet<u64>, out: &mut Vec<(u64, u64, u8)>) {
    let Some(bytes) = elf.read(b, (e - b) as usize) else {
        return;
    };
    let mut cuts: Vec<(u64, u8)> = vec![];
    let first = bytes.iter().position(|&c| !is_pad(c));
    let Some(first) = first else { return };
    cuts.push((b + first as u64, SRC_GAP));
    for &t in targets.range(b..e) {
        if t > b + first as u64 {
            cuts.push((t, SRC_CALL));
        } else if t == b + first as u64 {
            cuts[0].1 = SRC_CALL;
        }
    }
    for (k, &(s, src)) in cuts.iter().enumerate() {
        let lim = if k + 1 < cuts.len() { cuts[k + 1].0 } else { e };
        let mut end = lim;
        while end > s
            && is_pad(bytes[(end - 1 - b) as usize])
            && bytes[(end - 1 - b) as usize] != 0x90
        {
            end -= 1;
        }
        if end > s {
            out.push((s, end - s, src));
        }
    }
}

pub fn read_cstr(elf: &Elf, va: u64) -> Option<String> {
    let seg = elf.seg_of(va)?;
    let avail = (seg.va + seg.filesz).saturating_sub(va).min(4096) as usize;
    let b = elf.read(va, avail)?;
    let n = b.iter().position(|&c| c == 0)?;
    if n < 4 {
        return None;
    }
    if !b[..n]
        .iter()
        .all(|&c| (0x20..0x7f).contains(&c) || c == b'\t' || c == b'\n' || c == b'\r')
    {
        return None;
    }
    Some(String::from_utf8_lossy(&b[..n]).into_owned())
}

impl Map {
    /// Index of the function containing `va` (largest start <= va whose range covers it).
    pub fn func_containing(&self, va: u64) -> Option<usize> {
        let mut i = self.funcs.partition_point(|f| f.va <= va);
        let mut tries = 0;
        while i > 0 && tries < 8 {
            i -= 1;
            tries += 1;
            let f = &self.funcs[i];
            if va < f.va + f.size as u64 {
                return Some(i);
            }
        }
        None
    }

    pub fn write_json(&self, elf: &Elf, w: &mut impl std::io::Write) -> Result<()> {
        use serde_json::json;
        let h = |v: u64| format!("{v:#x}");
        let funcs: Vec<_> = self.funcs.iter().map(|f| json!({
            "va": h(f.va), "size": f.size, "src": SRCN[f.src as usize],
            "sig": format!("{:016x}", f.sig), "exact": format!("{:016x}", f.exact), "ninsn": f.ninsn,
            "calls": f.calls.iter().map(|c| json!([c.0, h(c.1)])).collect::<Vec<_>>(),
            "tails": f.tails.iter().map(|c| json!([c.0, h(c.1)])).collect::<Vec<_>>(),
            "drefs": f.refs.iter().map(|r| json!([r.0, h(r.1), (r.2 as char).to_string()])).collect::<Vec<_>>(),
        })).collect();
        let v = json!({
            "schema": "sv-elfmap/map/v1",
            "elf_sha256": self.sha256, "size": elf.data.len(), "entry": h(elf.entry), "pe_bias": "0x10000",
            "segments": elf.phdrs.iter().map(|s| json!({"idx": s.idx, "type": s.ptype, "flags": s.flags,
                "va": h(s.va), "off": h(s.off), "filesz": h(s.filesz), "memsz": h(s.memsz)})).collect::<Vec<_>>(),
            "functions": funcs,
            "strings": self.strings.iter().map(|s| json!({"va": h(s.va), "text": s.text,
                "xrefs": s.xrefs.iter().map(|x| h(*x)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "tables": self.tables.iter().map(|t| json!({"va": h(t.va), "count": t.targets.len(),
                "targets": t.targets.iter().map(|x| h(*x)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "imports": self.imports.iter().map(|m| json!({"slot": h(m.slot), "nid": m.nid, "plt": h(m.plt)})).collect::<Vec<_>>(),
        });
        serde_json::to_writer(w, &v)?;
        Ok(())
    }

    pub fn write_funcs_tsv(&self, w: &mut impl std::io::Write) -> Result<()> {
        let mut callers: HashMap<u64, u32> = HashMap::new();
        for f in &self.funcs {
            for c in &f.calls {
                *callers.entry(c.1).or_default() += 1;
            }
        }
        writeln!(
            w,
            "va\tsize\tsrc\tsig\texact\tninsn\tncalls\tncallers\tnrefs"
        )?;
        for f in &self.funcs {
            writeln!(
                w,
                "{:08X}\t{}\t{}\t{:016x}\t{:016x}\t{}\t{}\t{}\t{}",
                f.va,
                f.size,
                SRCN[f.src as usize],
                f.sig,
                f.exact,
                f.ninsn,
                f.calls.len(),
                callers.get(&f.va).copied().unwrap_or(0),
                f.refs.len()
            )?;
        }
        Ok(())
    }
}
