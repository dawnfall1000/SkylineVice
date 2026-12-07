//! Exact fallback for RDNA2's single workgroup-wide barrier object.
//!
//! AMD RDNA2 ISA (70648) §4.3 and LLVM AMDGPU Execution Synchronization (GFX6–11):
//! all source `s_barrier` instructions arrive on the same object. Ended waves
//! drop out. Release a phase only once every live wave has arrived, irrespective
//! of its source PC, loop trip count, or EXEC. The faster static sweep is kept
//! for proven schedules; a static proof miss never hoists a title barrier.
use super::{emit_advance, emit_ops};
use crate::builder::op;
use crate::cfg::{Cfg, CondKind, Term};
use crate::ctx::Ctx;
use anyhow::Result;

struct Segment {
    first: usize,
    end: usize,
    arrives: bool,
    term: Term,
}

fn segments(cx: &Ctx<'_>, cfg: &Cfg) -> Result<Vec<Segment>> {
    let mut entry = Vec::with_capacity(cfg.blocks.len());
    let mut output = Vec::new();
    for block in &cfg.blocks {
        entry.push(output.len());
        let mut first = block.first;
        for idx in block.first..=block.last {
            match cx.prog.ins[idx].name {
                "s_trap" => return Err(cx.unsupported(
                    idx,
                    "barrier-phase schedule cannot model a trapped wave's barrier participation",
                )),
                "s_barrier" => {
                    output.push(Segment {
                        first,
                        end: idx,
                        arrives: true,
                        term: Term::Fall(output.len() + 1),
                    });
                    first = idx + 1;
                }
                _ => {}
            }
        }
        // An empty continuation after a trailing barrier is intentional. Its
        // terminator must not run until the phase including that barrier ends.
        output.push(Segment {
            first,
            end: block.last + 1,
            arrives: false,
            term: block.term,
        });
    }
    for s in &mut output {
        if s.arrives {
            continue;
        } // Already uses segment ordinals.
        s.term = match s.term {
            Term::End => Term::End,
            Term::Fall(x) => Term::Fall(entry[x]),
            Term::Jump(x) => Term::Jump(entry[x]),
            Term::Cond { kind, taken, fall } => Term::Cond {
                kind,
                taken: entry[taken],
                fall: entry[fall],
            },
        };
    }
    Ok(output)
}

pub(super) fn emit(
    cx: &mut Ctx<'_>,
    cfg: &Cfg,
    emit_inst: &impl Fn(&mut Ctx<'_>, usize) -> Result<()>,
    cond_value: &impl Fn(&mut Ctx<'_>, CondKind) -> u32,
) -> Result<()> {
    let segments = segments(cx, cfg)?;
    cx.note("multi-wave compute: dynamic barrier phases; park each logical wave until all live waves arrive");
    let t = cx.b.t_u32;
    let bt = cx.b.t_bool;
    let (zero, one, exit) = (cx.b.ku(0), cx.b.ku(1), cx.b.ku(segments.len() as u32));
    let pcv = cx.b.func_var(t, Some(zero));
    let arrived = cx.b.func_var(t, Some(zero));
    let (header, body, cont, merge) = (cx.b.id(), cx.b.id(), cx.b.id(), cx.b.id());
    cx.b.branch(header);
    cx.b.label(header);
    cx.b.loop_merge(merge, cont);
    cx.b.branch(body);
    cx.b.label(body);
    for (id, s) in segments.iter().enumerate() {
        let pc = cx.b.load(t, pcv);
        let key = cx.b.ku(id as u32);
        let here = cx.b.ucmp(op::I_EQUAL, pc, key);
        let waiting = cx.b.load(t, arrived);
        let ready = cx.b.ucmp(op::I_EQUAL, waiting, zero);
        let entered = cx.b.emit(op::LOGICAL_AND, bt, &[here, ready]);
        emit_ops(cx, s.first..s.end, entered, emit_inst)?;
        emit_advance(cx, s.term, pcv, entered, exit, cond_value);
        if s.arrives {
            // Scalar barrier independent of EXEC, even when EXEC is zero.
            let flag = cx.b.emit(op::SELECT, t, &[entered, one, waiting]);
            cx.b.store(arrived, flag);
        }
    }
    let pc = cx.b.load(t, pcv);
    let live_here = cx.b.ucmp(op::I_NOT_EQUAL, pc, exit);
    let waiting = cx.b.load(t, arrived);
    let ready = cx.b.ucmp(op::I_EQUAL, waiting, zero);
    let runnable = cx.b.emit(op::LOGICAL_AND, bt, &[live_here, ready]);
    let more = cx.wave_any(live_here);
    let running = cx.wave_any(runnable);
    // When no live wave can advance, every live wave has arrived. Finish the
    // WorkgroupMemory rendezvous before releasing their continuations. The
    // same barrier also fences title LDS when the source used waitcnt before
    // s_barrier (including atomic RMWs). Terminated waves never commit again.
    let done = cx.b.not_bool(running);
    let release = cx.b.emit(op::LOGICAL_AND, bt, &[more, done]);
    cx.guarded(release, |cx| {
        cx.barrier();
        cx.b.store(arrived, zero);
        Ok(())
    })?;
    cx.b.branch(cont);
    cx.b.label(cont);
    cx.b.cond_branch(more, header, merge);
    cx.b.label(merge);
    Ok(())
}
