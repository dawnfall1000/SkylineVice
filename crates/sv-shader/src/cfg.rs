//! Control-flow graph of a decoded program: basic blocks over the reachable code, branch classes, dominators,
//! post-dominators and natural loops.
//!
//! Every RDNA2 branch is wave-uniform: `s_cbranch_*` tests SCC, VCC or EXEC as whole values and `s_branch` is
//! unconditional. Per-lane divergence never appears as control flow, only as EXEC predication, so the CFG built
//! here is the uniform control flow of the lowered module (see `structurize`).
use crate::decode::{Enc, Inst, Program};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CondKind {
    Scc0,
    Scc1,
    Vccz,
    Vccnz,
    Execz,
    Execnz,
}

impl CondKind {
    pub fn of(name: &str) -> Option<CondKind> {
        Some(match name {
            "s_cbranch_scc0" => CondKind::Scc0,
            "s_cbranch_scc1" => CondKind::Scc1,
            "s_cbranch_vccz" => CondKind::Vccz,
            "s_cbranch_vccnz" => CondKind::Vccnz,
            "s_cbranch_execz" => CondKind::Execz,
            "s_cbranch_execnz" => CondKind::Execnz,
            _ => return None,
        })
    }
    /// `s_cbranch_execz` over a region is the compiler's skip of an all-inactive region: the predicated region is
    /// a no-op for an all-zero EXEC, so the branch only saves time (classified for the notes / statistics).
    pub fn is_exec_skip(self) -> bool {
        self == CondKind::Execz
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    /// Falls through to the next block (block split by a branch target).
    Fall(usize),
    Jump(usize),
    /// Conditional: `taken` when the condition holds, else `fall`.
    Cond { kind: CondKind, taken: usize, fall: usize },
    /// `s_endpgm` or a terminating trap.
    End,
}

#[derive(Clone, Debug)]
pub struct Block {
    /// Instruction index range (inclusive).
    pub first: usize,
    pub last: usize,
    pub term: Term,
    pub succ: Vec<usize>,
    pub pred: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Loop {
    pub header: usize,
    pub body: BTreeSet<usize>,
    pub latches: Vec<usize>,
    /// Distinct targets outside the body.
    pub exits: BTreeSet<usize>,
    /// Innermost enclosing loop (index into `Cfg::loops`).
    pub parent: Option<usize>,
}

pub struct Cfg {
    pub blocks: Vec<Block>,
    /// Reverse post-order of reachable blocks (entry first).
    pub rpo: Vec<usize>,
    pub idom: Vec<Option<usize>>,
    pub loops: Vec<Loop>,
    /// Instruction index of the first instruction at or after the last reachable instruction end.
    pub end_index: usize,
}

/// `s_endpgm`, or `s_trap` (r43 j2): RDNA2 S_TRAP saves the PC and jumps to the trap base address; the title has
/// no control over the handler, so the program does not continue past it (the SR plan and both interpreters
/// already end there). Every title use seen is a scalar-guarded assert (deferred_tiled LaserLightShadowRaytracing
/// 0xcc, ComputeClosestDepth 0x2f0: `s_bitcmp1_b32 [ptr+0x18], 18; s_cbranch_scc0 skip; s_trap 1`).
fn is_end(name: &str) -> bool {
    name == "s_endpgm" || name == "s_trap"
}

/// Terminator-relevant SOPP mnemonics.
fn is_branch(i: &Inst) -> bool {
    i.enc == Enc::SOPP && (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
}

fn ends_block(i: &Inst) -> bool {
    is_branch(i) || (i.enc == Enc::SOPP && is_end(i.name))
}

/// Build the CFG over the code reachable from pc 0.
pub fn build(p: &Program) -> Result<Cfg> {
    ensure!(!p.ins.is_empty(), "empty program");
    // reachability over instructions (also finds the leaders)
    let n = p.ins.len();
    let mut reach = vec![false; n];
    let mut leader = vec![false; n];
    leader[0] = true;
    let mut work = vec![0usize];
    while let Some(i) = work.pop() {
        if i >= n || reach[i] {
            continue;
        }
        reach[i] = true;
        let x = &p.ins[i];
        if x.enc == Enc::SOPP {
            if x.name.starts_with("s_cbranch") && CondKind::of(x.name).is_none() {
                bail!("unsupported conditional branch {} at {:#x} (debugger/fork forms)", x.name, x.pc);
            }
            if is_branch(x) {
                let t = p
                    .index_of(x.branch_target())
                    .with_context(|| {
                        format!(
                            "branch target {:#x} at {:#x} is not an instruction{}",
                            x.branch_target(),
                            x.pc,
                            p.stop_note(x.branch_target())
                        )
                    })?;
                leader[t] = true;
                work.push(t);
                if i + 1 < n {
                    leader[i + 1] = true;
                }
                if x.name == "s_branch" {
                    continue;
                }
            }
            if is_end(x.name) {
                if i + 1 < n {
                    leader[i + 1] = true;
                }
                continue;
            }
        }
        if x.enc == Enc::SOP1 && x.name == "s_swappc_b64" && x.sdst7() == crate::decode::SGPR_NULL {
            // r44 k1: S_SWAPPC_B64 with a null destination saves no return address: it is an indirect jump to the
            // runtime code pointer in s[n:n+1] (bvh_build_callbacks return to their caller; VS_VoxelizeGeneric
            // 0x1fc tail-jumps to s[6:7]). The continuation is not part of this program and the bytes after it are
            // `s_code_end` padding and the stage trailer, so the program cannot be lowered as one entry point.
            let s = x.w[0] & 0xff;
            bail!(
                "indirect jump s_swappc_b64 null, s[{}:{}] at {:#x}: control leaves the program through a runtime code pointer",
                s,
                s + 1,
                x.pc
            );
        }
        if matches!(x.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64" | "s_rfe_b64") {
            bail!("unresolved PC transfer {} at {:#x}: no proven in-stage control-flow target", x.name, x.pc);
        }
        ensure!(
            i + 1 < n,
            "reachable code falls off the decoded span after {:#x} ({}){}",
            x.pc,
            x.name,
            p.stop_note(x.pc + 4 * u32::from(x.nw))
        );
        work.push(i + 1);
    }
    let end_index = (0..n).rev().find(|&i| reach[i]).map(|i| i + 1).unwrap_or(0);
    // blocks
    let mut start_of = vec![usize::MAX; n];
    let mut blocks: Vec<Block> = vec![];
    let mut i = 0;
    while i < end_index {
        if !reach[i] {
            i += 1;
            continue;
        }
        let first = i;
        let mut last = i;
        while last + 1 < end_index && reach[last + 1] && !leader[last + 1] && !ends_block(&p.ins[last]) {
            last += 1;
        }
        start_of[first] = blocks.len();
        blocks.push(Block { first, last, term: Term::End, succ: vec![], pred: vec![] });
        i = last + 1;
    }
    let block_at = |ix: usize| -> Result<usize> {
        let b = start_of.get(ix).copied().unwrap_or(usize::MAX);
        ensure!(b != usize::MAX, "instruction {ix} is not a block start");
        Ok(b)
    };
    for b in 0..blocks.len() {
        let last = blocks[b].last;
        let x = &p.ins[last];
        let term = if x.enc == Enc::SOPP && x.name == "s_branch" {
            Term::Jump(block_at(p.index_of(x.branch_target()).unwrap())?)
        } else if x.enc == Enc::SOPP && x.name.starts_with("s_cbranch") {
            let taken = block_at(p.index_of(x.branch_target()).unwrap())?;
            let fall = block_at(last + 1)?;
            Term::Cond { kind: CondKind::of(x.name).unwrap(), taken, fall }
        } else if x.enc == Enc::SOPP && is_end(x.name) {
            Term::End
        } else {
            Term::Fall(block_at(last + 1)?)
        };
        let succ = match term {
            Term::Fall(t) | Term::Jump(t) => vec![t],
            Term::Cond { taken, fall, .. } if taken == fall => vec![taken],
            Term::Cond { taken, fall, .. } => vec![taken, fall],
            Term::End => vec![],
        };
        blocks[b].term = term;
        blocks[b].succ = succ;
    }
    for b in 0..blocks.len() {
        for s in blocks[b].succ.clone() {
            blocks[s].pred.push(b);
        }
    }
    let rpo = reverse_postorder(&blocks, 0);
    let idom = dominators(&blocks, &rpo);
    let loops = natural_loops(&blocks, &idom)?;
    Ok(Cfg { blocks, rpo, idom, loops, end_index })
}

fn reverse_postorder(blocks: &[Block], entry: usize) -> Vec<usize> {
    let mut seen = vec![false; blocks.len()];
    let mut post = vec![];
    // iterative DFS
    let mut stack: Vec<(usize, usize)> = vec![(entry, 0)];
    seen[entry] = true;
    while let Some(&mut (b, ref mut k)) = stack.last_mut() {
        if *k < blocks[b].succ.len() {
            let s = blocks[b].succ[*k];
            *k += 1;
            if !seen[s] {
                seen[s] = true;
                stack.push((s, 0));
            }
        } else {
            post.push(b);
            stack.pop();
        }
    }
    post.reverse();
    post
}

/// Cooper-Harvey-Kennedy iterative dominators. `idom[entry] = Some(entry)`.
fn dominators(blocks: &[Block], rpo: &[usize]) -> Vec<Option<usize>> {
    let mut order = vec![usize::MAX; blocks.len()];
    for (k, &b) in rpo.iter().enumerate() {
        order[b] = k;
    }
    let mut idom: Vec<Option<usize>> = vec![None; blocks.len()];
    let entry = rpo[0];
    idom[entry] = Some(entry);
    let intersect = |idom: &Vec<Option<usize>>, mut a: usize, mut b: usize| {
        while a != b {
            while order[a] > order[b] {
                a = idom[a].unwrap();
            }
            while order[b] > order[a] {
                b = idom[b].unwrap();
            }
        }
        a
    };
    let mut changed = true;
    while changed {
        changed = false;
        for &b in &rpo[1..] {
            let mut new: Option<usize> = None;
            for &p in &blocks[b].pred {
                if idom[p].is_none() {
                    continue;
                }
                new = Some(match new {
                    None => p,
                    Some(n) => intersect(&idom, p, n),
                });
            }
            if new != idom[b] {
                idom[b] = new;
                changed = true;
            }
        }
    }
    idom
}

pub fn dominates(idom: &[Option<usize>], a: usize, mut b: usize) -> bool {
    loop {
        if a == b {
            return true;
        }
        match idom[b] {
            Some(p) if p != b => b = p,
            _ => return false,
        }
    }
}

/// Natural loops; refuses irreducible control flow (a retreating edge whose target does not dominate its source).
fn natural_loops(blocks: &[Block], idom: &[Option<usize>]) -> Result<Vec<Loop>> {
    let rpo = reverse_postorder(blocks, 0);
    let mut order = vec![usize::MAX; blocks.len()];
    for (k, &b) in rpo.iter().enumerate() {
        order[b] = k;
    }
    let mut by_header: std::collections::BTreeMap<usize, Loop> = Default::default();
    for b in 0..blocks.len() {
        for &s in &blocks[b].succ {
            if order[s] <= order[b] {
                ensure!(dominates(idom, s, b), "irreducible control flow: edge {b} -> {s}");
                let l = by_header.entry(s).or_insert_with(|| Loop {
                    header: s,
                    body: BTreeSet::from([s]),
                    latches: vec![],
                    exits: BTreeSet::new(),
                    parent: None,
                });
                l.latches.push(b);
                let mut work = vec![b];
                while let Some(x) = work.pop() {
                    if l.body.insert(x) {
                        work.extend(blocks[x].pred.iter().copied());
                    }
                }
            }
        }
    }
    let mut loops: Vec<Loop> = by_header.into_values().collect();
    for l in loops.iter_mut() {
        for &b in &l.body {
            for &s in &blocks[b].succ {
                if !l.body.contains(&s) {
                    l.exits.insert(s);
                }
            }
        }
    }
    for k in 0..loops.len() {
        let mut best: Option<usize> = None;
        for j in 0..loops.len() {
            if j != k && loops[j].body.contains(&loops[k].header) && loops[j].body.len() > loops[k].body.len() {
                if best.is_none_or(|b| loops[j].body.len() < loops[b].body.len()) {
                    best = Some(j);
                }
            }
        }
        loops[k].parent = best;
    }
    Ok(loops)
}

impl Cfg {
    pub fn loop_of_header(&self, b: usize) -> Option<usize> {
        self.loops.iter().position(|l| l.header == b)
    }
    /// Innermost loop containing block `b`.
    pub fn innermost(&self, b: usize) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (k, l) in self.loops.iter().enumerate() {
            if l.body.contains(&b) && best.is_none_or(|j| l.body.len() < self.loops[j].body.len()) {
                best = Some(k);
            }
        }
        best
    }
    /// Immediate post-dominators of every block inside `scope` (a loop body, or every block when None). Edges to
    /// the scope's header (continue), out of the scope (break) and `End` terminators go to a virtual sink; a value of
    /// `None` is the sink. Blocks outside the scope are absent from the map.
    pub fn ipdoms_in(&self, scope: Option<usize>) -> std::collections::BTreeMap<usize, Option<usize>> {
        let n = self.blocks.len();
        let inside = |x: usize| scope.is_none_or(|l| self.loops[l].body.contains(&x));
        let header = scope.map(|l| self.loops[l].header);
        let sink = n;
        let succ = |x: usize| -> Vec<usize> {
            let mut v: Vec<usize> = self.blocks[x]
                .succ
                .iter()
                .map(|&s| if Some(s) == header || !inside(s) { sink } else { s })
                .collect();
            if v.is_empty() {
                v.push(sink);
            }
            v.sort();
            v.dedup();
            v
        };
        let nodes: Vec<usize> = (0..n).filter(|&x| inside(x)).collect();
        let all: BTreeSet<usize> = nodes.iter().copied().chain([sink]).collect();
        let mut pd: std::collections::BTreeMap<usize, BTreeSet<usize>> = nodes.iter().map(|&x| (x, all.clone())).collect();
        pd.insert(sink, BTreeSet::from([sink]));
        let mut changed = true;
        while changed {
            changed = false;
            for &x in nodes.iter().rev() {
                let mut acc: Option<BTreeSet<usize>> = None;
                for s in succ(x) {
                    let ps = &pd[&s];
                    acc = Some(match acc {
                        None => ps.clone(),
                        Some(a) => a.intersection(ps).copied().collect(),
                    });
                }
                let mut new = acc.unwrap_or_default();
                new.insert(x);
                if new != pd[&x] {
                    pd.insert(x, new);
                    changed = true;
                }
            }
        }
        // immediate = the strict post-dominator with the largest own set (the closest one on the chain)
        nodes
            .iter()
            .map(|&b| {
                let best = pd[&b].iter().copied().filter(|&x| x != b).max_by_key(|x| pd[x].len());
                (b, best.filter(|&x| x != sink))
            })
            .collect()
    }
}

#[cfg(test)]
mod span_tests {
    use super::{Term, build};
    use crate::decode::{Program, decode_program_general};

    fn decode(words: &[u32]) -> Program {
        let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        decode_program_general(&code).unwrap()
    }

    #[test]
    fn span_reaches_endpgm_after_wide_lds_write() {
        let p = decode(&[
            0xbf80_0000, // s_nop 0
            // ds_write_b128 v1, v[2:5] offset:4 (two dwords)
            0xdb7c_0004,
            0x0000_0201,
            0xbf81_0000, // s_endpgm
            0x0000_0000, // non-instruction trailer; it must not become reachable
        ]);
        let cfg = build(&p).unwrap();
        assert_eq!((p.ins[1].name, p.ins[1].nw), ("ds_write_b128", 2));
        assert_eq!(cfg.end_index, 3);
        assert_eq!(p.ins[cfg.end_index - 1].pc, 12);
        assert_eq!(cfg.blocks[0].term, Term::End);
    }

    #[test]
    fn span_reaches_endpgm_after_mad_u64_with_literal() {
        let p = decode(&[
            0xbf80_0000, // s_nop 0
            // v_mad_u64_u32 v[4:5], vcc, literal, v16, v[6:7]
            0xd576_6a04,
            0x041a_20ff,
            0x5555_5556,
            0xbf81_0000, // s_endpgm
        ]);
        let cfg = build(&p).unwrap();
        let mad = &p.ins[1];
        assert_eq!(mad.name, "v_mad_u64_u32");
        assert_eq!((mad.nw, mad.lit()), (3, Some(0x5555_5556)));
        assert_eq!(cfg.end_index, 3);
        assert_eq!(p.ins[cfg.end_index - 1].pc, 16);
        assert_eq!(cfg.blocks[0].term, Term::End);
    }

    #[test]
    fn span_refuses_raw_fallthrough_without_endpgm() {
        let p = decode(&[0xbf80_0000]); // s_nop 0; physical end without a terminator
        let err = build(&p).err().unwrap().to_string();
        assert!(err.contains("reachable code falls off the decoded span after 0x0"), "{err}");
    }

    #[test]
    fn span_refuses_fallthrough_into_truncated_wide_lds_write() {
        let p = decode(&[0xbf80_0000, 0xdb7c_0004]); // no operand dword for ds_write_b128
        let err = build(&p).err().unwrap().to_string();
        assert!(err.contains("instruction db7c0004 runs past the code"), "{err}");
    }
}
