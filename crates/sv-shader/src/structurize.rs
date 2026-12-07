//! Structurization of the uniform CFG into SPIR-V structured control flow.
//!
//! The plan is computed from the CFG alone (no emission), so a failure falls back cleanly to the uniform `pc`
//! switch-in-loop (`Plan::StateMachine`), which is always valid because every branch condition is wave-uniform.
//!
//! Rules (reducible CFG, see `cfg::build`):
//! * a natural loop with at most one exit target becomes `Loop` (header block, fresh continue block that branches
//!   back to the header, merge = the exit target); edges to the header are `Continue`, edges to the exit `Break`;
//! * a conditional branch becomes `If` whose merge is the immediate post-dominator inside the innermost loop scope
//!   (continue/break/end edges go to a virtual sink); merge labels are always fresh, so two constructs never share
//!   a merge block; arms reaching the enclosing construct's merge fall off to it;
//! * a block reached twice, a multi-level break or a multi-exit loop refuses the plan (fallback, noted).
use crate::cfg::{Cfg, CondKind, Term};
use anyhow::{Result, bail};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Seq(Vec<Node>),
    /// Emit the instructions of a CFG block (its trailing branch instruction is a no-op).
    Block(usize),
    /// Condition evaluated at the end of the preceding block.
    If { kind: CondKind, then: Box<Node>, els: Box<Node> },
    Loop { body: Box<Node> },
    Break,
    Continue,
    Return,
}

pub enum Plan {
    Structured(Node),
    /// Fallback with the reason.
    StateMachine(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Next,
    Continue,
    Break,
    Stop,
}

struct Ctx<'a> {
    cfg: &'a Cfg,
    visited: Vec<bool>,
    opened: Vec<bool>,
    ipdom: BTreeMap<Option<usize>, BTreeMap<usize, Option<usize>>>,
}

pub fn plan(cfg: &Cfg) -> Plan {
    let mut c = Ctx { cfg, visited: vec![false; cfg.blocks.len()], opened: vec![false; cfg.loops.len()], ipdom: BTreeMap::new() };
    for l in &cfg.loops {
        if l.exits.len() > 1 {
            return Plan::StateMachine(format!("loop at block {} has {} exit targets", l.header, l.exits.len()));
        }
    }
    match c.region(0, None, None) {
        Ok(n) => Plan::Structured(n),
        Err(e) => Plan::StateMachine(format!("{e:#}")),
    }
}

impl Ctx<'_> {
    fn ipdom(&mut self, scope: Option<usize>, b: usize) -> Option<usize> {
        let cfg = self.cfg;
        let m = self.ipdom.entry(scope).or_insert_with(|| cfg.ipdoms_in(scope));
        m.get(&b).copied().flatten()
    }

    fn edge(&self, t: usize, lp: Option<usize>, stop: Option<usize>) -> Result<Edge> {
        if let Some(l) = lp {
            let lo = &self.cfg.loops[l];
            if t == lo.header {
                return Ok(Edge::Continue);
            }
            if lo.exits.first() == Some(&t) {
                return Ok(Edge::Break);
            }
            if !lo.body.contains(&t) {
                bail!("multi-level break from loop at block {} to block {t}", lo.header);
            }
        }
        if Some(t) == stop {
            return Ok(Edge::Stop);
        }
        Ok(Edge::Next)
    }

    fn region(&mut self, start: usize, stop: Option<usize>, lp: Option<usize>) -> Result<Node> {
        let mut seq = vec![];
        let mut b = start;
        loop {
            if Some(b) == stop {
                return Ok(Node::Seq(seq));
            }
            if let Some(l) = self.cfg.loop_of_header(b) {
                if !self.opened[l] {
                    self.opened[l] = true;
                    let body = self.region(b, None, Some(l))?;
                    seq.push(Node::Loop { body: Box::new(body) });
                    let Some(&m) = self.cfg.loops[l].exits.first() else { return Ok(Node::Seq(seq)) };
                    match self.edge(m, lp, stop)? {
                        Edge::Next => {
                            b = m;
                            continue;
                        }
                        Edge::Stop => return Ok(Node::Seq(seq)),
                        Edge::Continue => seq.push(Node::Continue),
                        Edge::Break => seq.push(Node::Break),
                    }
                    return Ok(Node::Seq(seq));
                }
            }
            if self.visited[b] {
                bail!("block {b} is reached by two structured paths");
            }
            self.visited[b] = true;
            seq.push(Node::Block(b));
            let term = match self.cfg.blocks[b].term {
                Term::Cond { taken, fall, .. } if taken == fall => Term::Jump(taken),
                t => t,
            };
            match term {
                Term::End => {
                    seq.push(Node::Return);
                    return Ok(Node::Seq(seq));
                }
                Term::Fall(t) | Term::Jump(t) => match self.edge(t, lp, stop)? {
                    Edge::Next => b = t,
                    Edge::Stop => return Ok(Node::Seq(seq)),
                    Edge::Continue => {
                        seq.push(Node::Continue);
                        return Ok(Node::Seq(seq));
                    }
                    Edge::Break => {
                        seq.push(Node::Break);
                        return Ok(Node::Seq(seq));
                    }
                },
                Term::Cond { kind, taken, fall } => {
                    let m = self.ipdom(lp, b).or(stop);
                    let then = self.arm(taken, m, lp, stop)?;
                    let els = self.arm(fall, m, lp, stop)?;
                    seq.push(Node::If { kind, then: Box::new(then), els: Box::new(els) });
                    match m {
                        None => return Ok(Node::Seq(seq)),
                        Some(m) if Some(m) == stop => return Ok(Node::Seq(seq)),
                        Some(m) => match self.edge(m, lp, stop)? {
                            Edge::Next => b = m,
                            Edge::Stop => return Ok(Node::Seq(seq)),
                            Edge::Continue => {
                                seq.push(Node::Continue);
                                return Ok(Node::Seq(seq));
                            }
                            Edge::Break => {
                                seq.push(Node::Break);
                                return Ok(Node::Seq(seq));
                            }
                        },
                    }
                }
            }
        }
    }

    fn arm(&mut self, t: usize, merge: Option<usize>, lp: Option<usize>, stop: Option<usize>) -> Result<Node> {
        if Some(t) == merge {
            return Ok(Node::Seq(vec![]));
        }
        match self.edge(t, lp, stop)? {
            Edge::Continue => Ok(Node::Continue),
            Edge::Break => Ok(Node::Break),
            Edge::Stop => bail!("selection arm jumps to an enclosing merge (block {t})"),
            Edge::Next => self.region(t, merge, lp),
        }
    }
}

/// Count of blocks each structured plan emits (each CFG block exactly once).
pub fn emitted_blocks(n: &Node, out: &mut Vec<usize>) {
    match n {
        Node::Seq(v) => v.iter().for_each(|x| emitted_blocks(x, out)),
        Node::Block(b) => out.push(*b),
        Node::If { then, els, .. } => {
            emitted_blocks(then, out);
            emitted_blocks(els, out);
        }
        Node::Loop { body } => emitted_blocks(body, out),
        _ => {}
    }
}
