//! SPIR-V validation step of the sv-shader harness.
//!
//! Two layers, both GPU-free:
//!  1. `check_module`: a built-in structural validator (header, instruction framing, id uniqueness/bound, id
//!     definition for every checked use, function/block structure, terminators, merge-instruction placement,
//!     branch targets, entry points, execution-mode requirements, Vulkan logical-addressing basics). It does NOT
//!     prove dominance, type correctness or capability/extension completeness; that is what layer 2 is for.
//!  2. `run_external`: the Khronos `spirv-val` binary (`--target-env vulkan1.3`) when found via the `SPIRV_VAL`
//!     environment variable or `PATH`. If absent the result is `Skipped`, never `Pass`.
//! A `naga` pass (feature `naga-val`) is deliberately not wired here: the workspace lock has no naga, and adding
//! it needs a dependency change owned by x1 (see handoff integration line).
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Default)]
pub struct SpvReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub words: usize,
    pub bound: u32,
    pub functions: u32,
    pub blocks: u32,
    pub instructions: u32,
    pub unchecked_opcodes: BTreeSet<u16>,
    pub capabilities: BTreeSet<u32>,
    /// (execution model, entry name)
    pub entries: Vec<(u32, String)>,
    pub local_size: Option<[u32; 3]>,
}

impl SpvReport {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

pub fn words_from_bytes(b: &[u8]) -> Result<Vec<u32>, String> {
    if b.len() % 4 != 0 {
        return Err(format!("SPIR-V byte length {} is not a multiple of 4", b.len()));
    }
    Ok(b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect())
}

pub fn bytes_from_words(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}

// (has_type, has_result) for the opcodes the checker understands.
fn shape(op: u16) -> Option<(bool, bool)> {
    Some(match op {
        // debug / annotation / mode-setting: no result id
        2 | 3 | 4 | 5 | 6 | 7 | 8 | 14 | 15 | 16 | 17 | 71 | 72 | 73 | 74 | 75 | 330 | 331 | 332 => (false, false),
        11 => (false, true), // OpExtInstImport
        // types
        19..=38 | 321 | 322 => (false, true),
        39 => (false, false), // OpTypeForwardPointer (pointer type id, storage class)
        // constants
        41..=52 => (true, true),
        54 | 55 => (true, true),
        56 => (false, false),
        57 => (true, true),
        59 => (true, true),
        61 => (true, true),
        62 => (false, false),
        65 | 66 | 67 | 68 => (true, true),
        // OpImageWrite (99) has no result; every other image/sampling op in 87..=107 does.
        99 => (false, false),
        // OpEmitVertex/EndPrimitive/EmitStreamVertex/EndStreamPrimitive: no result.
        218..=221 => (false, false),
        // OpCopyMemory / OpCopyMemorySized: no result.
        63 | 64 => (false, false),
        77..=84 | 86 | 87..=98 | 100..=107 | 109..=127 | 128..=206 | 207..=217 => (true, true),
        1 => (true, true), // OpUndef
        0 => (false, false),
        224 | 225 | 228 | 255 | 252 | 253 | 254 | 249 | 250 | 251 | 246 | 247 => (false, false),
        226..=242 => (true, true),
        245 => (true, true),
        248 => (false, true),
        12 => (true, true),
        333..=366 => (true, true),
        _ => return None,
    })
}

fn is_terminator(op: u16) -> bool {
    matches!(op, 249..=255)
}

/// Indices (into the instruction words, 0 = opcode word) that are value/type ids used by the instruction.
fn use_ids(op: u16, w: &[u32]) -> Vec<usize> {
    let n = w.len();
    let rng = |a: usize| (a..n).collect::<Vec<_>>();
    match op {
        5 | 6 | 71 | 72 | 16 | 74 => vec![1],
        15 => {
            // exec model, function id, name string, interface ids
            let mut at = 3;
            while at < n && !w[at].to_le_bytes().contains(&0) {
                at += 1;
            }
            at += 1;
            let mut v = vec![2];
            v.extend(at..n);
            v
        }
        19..=22 | 26 | 41 | 42 | 43 | 46 | 11 => if matches!(op, 41 | 42 | 43 | 46) { vec![1] } else { vec![] },
        23 | 24 | 27 | 29 => vec![2],
        28 => vec![2, 3],
        25 => vec![2],
        30 | 33 => rng(2),
        32 => vec![3],
        44 => { let mut v = vec![1]; v.extend(rng(3)); v }
        54 => vec![1, 4],
        55 => vec![1],
        57 => { let mut v = vec![1]; v.extend(rng(3)); v }
        59 => { let mut v = vec![1]; if n > 4 { v.push(4); } v }
        61 => vec![1, 3],
        62 => vec![1, 2],
        65 | 66 => { let mut v = vec![1]; v.extend(rng(3)); v }
        79 => vec![1, 3, 4],
        80 => { let mut v = vec![1]; v.extend(rng(3)); v }
        81 => vec![1, 3],
        82 => vec![1, 3, 4],
        109..=127 | 128..=206 | 207..=223 => { let mut v = vec![1]; v.extend(rng(3)); v }
        226..=242 => { let mut v = vec![1]; v.extend(rng(3)); v }
        224 | 225 => rng(1),
        245 => { let mut v = vec![1]; v.extend(rng(3)); v }
        246 => vec![1, 2],
        247 | 249 | 254 => vec![1],
        250 => vec![1, 2, 3],
        12 => { let mut v = vec![1, 3]; v.extend(rng(5)); v }
        333..=366 => { let mut v = vec![1]; v.extend(rng(3).into_iter().take(1)); v }
        _ => vec![],
    }
}

pub fn check_module(m: &[u32]) -> SpvReport {
    let mut r = SpvReport { words: m.len(), ..Default::default() };
    macro_rules! err { ($($a:tt)*) => { r.errors.push(format!($($a)*)) } }
    if m.len() < 5 {
        err!("module shorter than the 5-word header");
        return r;
    }
    if m[0] != 0x0723_0203 {
        err!("bad magic {:#010x}", m[0]);
        return r;
    }
    let ver = m[1];
    if !(0x0001_0000..=0x0001_0600).contains(&ver) || ver & 0xff00_00ff != 0 {
        err!("unsupported version word {ver:#010x}");
    }
    r.bound = m[3];
    if r.bound == 0 {
        err!("id bound 0");
    }
    if m[4] != 0 {
        err!("schema word is {} (must be 0)", m[4]);
    }
    // framing
    struct I { op: u16, at: usize, len: usize }
    let mut ins: Vec<I> = vec![];
    let mut at = 5;
    while at < m.len() {
        let (len, op) = ((m[at] >> 16) as usize, (m[at] & 0xffff) as u16);
        if len == 0 || at + len > m.len() {
            err!("instruction at word {at} (op {op}) has bad word count {len}");
            return r;
        }
        ins.push(I { op, at, len });
        at += len;
    }
    r.instructions = ins.len() as u32;
    // definitions
    let mut defs: BTreeMap<u32, usize> = BTreeMap::new();
    let mut unknown = false;
    for i in &ins {
        let w = &m[i.at..i.at + i.len];
        match shape(i.op) {
            Some((t, true)) => {
                let ri = if t { 2 } else { 1 };
                if i.len <= ri {
                    err!("op {} at word {} lacks its result id", i.op, i.at);
                    continue;
                }
                let id = w[ri];
                if id == 0 || id >= r.bound {
                    err!("result id {id} at word {} outside bound {}", i.at, r.bound);
                } else if defs.insert(id, i.at).is_some() {
                    err!("id {id} defined twice (second at word {})", i.at);
                }
            }
            Some(_) => {}
            None => {
                unknown = true;
                r.unchecked_opcodes.insert(i.op);
            }
        }
    }
    // uses
    for i in &ins {
        let w = &m[i.at..i.at + i.len];
        for k in use_ids(i.op, w) {
            let Some(&id) = w.get(k) else {
                err!("op {} at word {} is too short for operand {k}", i.op, i.at);
                continue;
            };
            if id == 0 || id >= r.bound {
                err!("op {} at word {} uses id {id} outside bound {}", i.op, i.at, r.bound);
            } else if !defs.contains_key(&id) && !unknown {
                err!("op {} at word {} uses undefined id {id}", i.op, i.at);
            }
        }
    }
    // module-level rules
    let mut seen_mm = 0;
    let mut modes: BTreeMap<u32, Vec<Vec<u32>>> = BTreeMap::new();
    let mut entry_fns: Vec<(u32, u32, String)> = vec![];
    for i in &ins {
        let w = &m[i.at..i.at + i.len];
        match i.op {
            17 if w.len() > 1 => {
                r.capabilities.insert(w[1]);
            }
            14 if w.len() >= 3 => {
                seen_mm += 1;
                if w[1] != 0 {
                    err!("addressing model {} is not Logical", w[1]);
                }
                if !matches!(w[2], 1 | 3) {
                    err!("memory model {} is neither GLSL450 nor Vulkan", w[2]);
                }
            }
            15 if w.len() >= 4 => {
                let bytes: Vec<u8> = w[3..].iter().flat_map(|x| x.to_le_bytes()).take_while(|b| *b != 0).collect();
                let name = String::from_utf8_lossy(&bytes).into_owned();
                r.entries.push((w[1], name.clone()));
                entry_fns.push((w[1], w[2], name));
            }
            16 if w.len() >= 3 => modes.entry(w[1]).or_default().push(w[2..].to_vec()),
            // OpExecutionModeId (331): LocalSizeId; sizes are constants, not resolved here
            _ => {}
        }
    }
    if !r.capabilities.contains(&1) {
        err!("Shader capability missing");
    }
    if seen_mm != 1 {
        err!("expected exactly one OpMemoryModel, found {seen_mm}");
    }
    if entry_fns.is_empty() {
        err!("no OpEntryPoint");
    }
    // functions / blocks
    let mut fn_ids: BTreeSet<u32> = BTreeSet::new();
    let mut idx = 0;
    while idx < ins.len() {
        if ins[idx].op != 54 {
            idx += 1;
            continue;
        }
        r.functions += 1;
        let fw = &m[ins[idx].at..ins[idx].at + ins[idx].len];
        let fid = fw.get(2).copied().unwrap_or(0);
        fn_ids.insert(fid);
        let start = idx;
        idx += 1;
        while idx < ins.len() && ins[idx].op == 55 {
            idx += 1;
        }
        let mut labels: BTreeSet<u32> = BTreeSet::new();
        let mut j = idx;
        let mut end = None;
        while j < ins.len() {
            if ins[j].op == 56 {
                end = Some(j);
                break;
            }
            if ins[j].op == 54 {
                break;
            }
            if ins[j].op == 248 {
                labels.insert(m[ins[j].at + 1]);
            }
            j += 1;
        }
        let Some(end) = end else {
            err!("function %{fid} (word {}) has no OpFunctionEnd", ins[start].at);
            break;
        };
        if end == idx {
            // declaration only (import); fine
            idx = end + 1;
            continue;
        }
        let mut in_block = false;
        let mut first_block = true;
        let mut vars_ok = true;
        let mut pending_merge: Option<u16> = None;
        for k in idx..end {
            let (op, w) = (ins[k].op, &m[ins[k].at..ins[k].at + ins[k].len]);
            if op == 248 {
                if in_block {
                    err!("block %{} starts before the previous block (word {}) is terminated", w[1], ins[k].at);
                }
                in_block = true;
                r.blocks += 1;
                vars_ok = first_block;
                first_block = false;
                continue;
            }
            if !in_block {
                err!("op {op} at word {} is outside any block of %{fid}", ins[k].at);
                continue;
            }
            if op == 59 {
                if w.get(3) == Some(&7) && !vars_ok {
                    err!("Function-storage OpVariable at word {} is not at the start of the entry block", ins[k].at);
                }
            } else {
                vars_ok = false;
            }
            if let Some(mop) = pending_merge.take() {
                let allowed = match mop {
                    246 => matches!(op, 249 | 250),
                    _ => matches!(op, 250 | 251),
                };
                if !allowed {
                    err!("merge instruction before word {} is not followed by an allowed branch (op {op})", ins[k].at);
                }
            }
            if matches!(op, 246 | 247) {
                pending_merge = Some(op);
                let tgts: &[usize] = if op == 246 { &[1, 2] } else { &[1] };
                for &t in tgts {
                    if !labels.contains(&w[t]) {
                        err!("merge target %{} (word {}) is not a block of %{fid}", w[t], ins[k].at);
                    }
                }
            }
            match op {
                249 if !labels.contains(&w[1]) => err!("branch target %{} at word {} not in %{fid}", w[1], ins[k].at),
                250 => {
                    for t in [2, 3] {
                        if !labels.contains(&w[t]) {
                            err!("conditional branch target %{} at word {} not in %{fid}", w[t], ins[k].at);
                        }
                    }
                }
                251 => {
                    let mut t = vec![w[2]];
                    t.extend(w[3..].chunks(2).filter_map(|c| c.get(1).copied()));
                    for x in t {
                        if !labels.contains(&x) {
                            err!("switch target %{x} at word {} not in %{fid}", ins[k].at);
                        }
                    }
                }
                _ => {}
            }
            if is_terminator(op) {
                in_block = false;
            }
        }
        if in_block {
            err!("function %{fid}: last block is not terminated");
        }
        if pending_merge.is_some() {
            err!("function %{fid}: dangling merge instruction");
        }
        idx = end + 1;
    }
    for (model, f, name) in &entry_fns {
        if !fn_ids.contains(f) {
            err!("entry point {name:?} names %{f}, which is not a function");
        }
        match model {
            5 => match modes.get(f).and_then(|v| v.iter().find(|x| x[0] == 17)) {
                Some(x) if x.len() >= 4 => {
                    r.local_size = Some([x[1], x[2], x[3]]);
                    if x[1..4].contains(&0) {
                        err!("LocalSize has a zero dimension");
                    }
                }
                _ => {
                    if !ins.iter().any(|i| i.op == 331 && m.get(i.at + 2) == Some(&38)) {
                        err!("GLCompute entry {name:?} has no LocalSize/LocalSizeId");
                    }
                }
            },
            4 => {
                if !modes.get(f).is_some_and(|v| v.iter().any(|x| x[0] == 7 || x[0] == 8)) {
                    err!("Fragment entry {name:?} has no OriginUpperLeft/OriginLowerLeft");
                }
            }
            0 => {}
            other => r.warnings.push(format!("entry {name:?} has execution model {other}")),
        }
    }
    if unknown {
        r.warnings.push(format!("{} opcode(s) outside the checker's table: {:?}", r.unchecked_opcodes.len(), r.unchecked_opcodes));
    }
    r
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtResult {
    Pass,
    Fail(String),
    /// No `spirv-val` binary available; nothing was validated.
    Skipped,
}

pub fn find_spirv_val() -> Option<PathBuf> {
    // Keep an explicit override even if it is missing so lower_all can report a bad configuration.
    if let Some(p) = std::env::var_os("SPIRV_VAL") {
        return Some(PathBuf::from(p));
    }
    let exe = if cfg!(windows) { "spirv-val.exe" } else { "spirv-val" };
    let sdk = std::env::var_os("VULKAN_SDK").map(|sdk| {
        PathBuf::from(sdk).join(if cfg!(windows) { "Bin" } else { "bin" }).join(exe)
    });
    sdk.filter(|p| p.is_file()).or_else(|| {
        std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(exe)).find(|p| p.is_file()))
    }).or_else(|| {
        if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            let relative = Path::new("tools/shader/spirv-tools/windows-x64").join(exe);
            [relative.clone(), Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(relative)]
                .into_iter().find(|p| p.is_file())
        } else {
            None
        }
    })
}

/// Run `spirv-val --target-env <env> <file>` (default `vulkan1.3`).
pub fn run_external(tool: &Path, spv_file: &Path, target_env: &str) -> ExtResult {
    match Command::new(tool).arg("--target-env").arg(target_env).arg(spv_file).output() {
        Ok(o) if o.status.success() => ExtResult::Pass,
        Ok(o) => {
            let mut msg = String::from_utf8_lossy(&o.stderr).into_owned();
            msg.push_str(&String::from_utf8_lossy(&o.stdout));
            let one = msg.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" | ");
            ExtResult::Fail(one.chars().take(300).collect())
        }
        Err(e) => ExtResult::Fail(format!("cannot run {}: {e}", tool.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn result_shape_matches_the_spec_for_resultless_ops() {
        // OpImageWrite(99), OpCopyMemory(63), OpEmitVertex(218), OpTypeForwardPointer(39) define no id;
        // OpUndef(1), OpImageRead(98), OpImage(100), OpTypeEvent(34) do.
        for o in [99u16, 63, 64, 218, 219, 220, 221, 39] {
            assert_eq!(shape(o).map(|s| s.1), Some(false), "op {o}");
        }
        for o in [1u16, 98, 100, 107, 34] {
            assert_eq!(shape(o).map(|s| s.1), Some(true), "op {o}");
        }
    }
    // Hand-assembled minimal compute module (checked by `cargo check` only; the parent runs it):
    fn op(opc: u16, args: &[u32]) -> Vec<u32> {
        let mut v = vec![((args.len() as u32 + 1) << 16) | u32::from(opc)];
        v.extend_from_slice(args);
        v
    }
    pub fn minimal_cs() -> Vec<u32> {
        let mut m = vec![0x0723_0203, 0x0001_0500, 0, 8, 0];
        m.extend(op(17, &[1]));
        m.extend(op(14, &[0, 1]));
        m.extend(op(15, &[5, 4, 0x6e69_616d, 0])); // "main"
        m.extend(op(16, &[4, 17, 8, 8, 1]));
        m.extend(op(19, &[1])); // void
        m.extend(op(33, &[2, 1])); // fn type
        m.extend(op(54, &[1, 4, 0, 2]));
        m.extend(op(248, &[5]));
        m.extend(op(253, &[]));
        m.extend(op(56, &[]));
        m
    }
    #[test]
    fn accepts_minimal_and_rejects_breakage() {
        let good = minimal_cs();
        let rep = check_module(&good);
        assert!(rep.ok(), "{:?}", rep.errors);
        assert_eq!(rep.local_size, Some([8, 8, 1]));
        let mut bad = good.clone();
        let n = bad.len();
        bad.truncate(n - 3); // drop OpReturn/OpFunctionEnd: unterminated block
        assert!(!check_module(&bad).ok());
        let mut dup = good.clone();
        dup[3] = 4; // id 5 now outside bound
        assert!(!check_module(&dup).ok());
    }
}
