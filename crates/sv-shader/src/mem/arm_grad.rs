//! r388 follow-up 4: implicit-LOD samples inside a per-lane predicated arm (per-invocation model only).
//!
//! RDNA hardware takes the quad derivatives of a sample's coordinates from the quad lanes' VGPRs even where those
//! lanes are inactive (EXEC gates writes only). When no instruction between the arm entry (the EXEC narrowing in
//! the converged whole-quad region) and the sample writes a coordinate VGPR (`exec::plan::arm_grad_entry`), the
//! hardware derivative equals the screen derivative of the coordinates at the arm entry. The lowering takes
//! `OpDPdxFine` / `OpDPdyFine` (quad-local differences, like the hardware) of each derivative-relevant coordinate
//! there, keeps them in invocation-private variables and samples inside the arm with explicit gradients.
use super::{AddrComp, ImageKind, MemInst};
use crate::builder::{cap, op};
use crate::ctx::Ctx;
use anyhow::{Context, Result};
use std::collections::HashMap;

const KEY: &str = "mem.arm_grad";

/// Coordinate VGPRs whose derivatives the sample at `sample` uses (Coord(0..grads) of its address layout).
fn coord_vgprs(cx: &Ctx<'_>, sample: usize) -> Result<Vec<u32>> {
    let i = &cx.prog.ins[sample];
    let Some(Ok((MemInst::Image(img), _))) = MemInst::decode_at(&i.w[..usize::from(i.nw)], 0) else {
        anyhow::bail!("arm-entry gradients: MIMG at {:#x} not decoded", i.pc);
    };
    anyhow::ensure!(matches!(img.kind, ImageKind::Sample(_)), "arm-entry gradients: {} is not a sample", i.name);
    let g = img.dim.grads().context("arm-entry gradients: dimension without plain derivatives")?;
    let layout = img.addr_layout().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok(layout
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, AddrComp::Coord(n) if *n < g))
        .map(|(k, _)| img.addr_vgpr(k))
        .collect())
}

/// At instruction `idx` (before it is lowered): capture the arm-entry derivatives of every sample whose arm
/// entry this is.
pub(crate) fn capture(cx: &mut Ctx<'_>, idx: usize) -> Result<()> {
    let samples: Vec<usize> = match cx.exec_plan() {
        Some(p) => p.arm_grads.iter().filter(|&(_, &e)| e == idx).map(|(&s, _)| s).collect(),
        None => return Ok(()),
    };
    for s in samples {
        let regs = coord_vgprs(cx, s)?;
        cx.b.capability(cap::DERIVATIVE_CONTROL);
        let tf = cx.b.t_f32;
        let mut vars = vec![];
        for r in regs {
            let v = cx.v(r);
            let f = cx.b.tf(v);
            let dx = cx.b.emit(op::DPDX_FINE, tf, &[f]);
            let dy = cx.b.emit(op::DPDY_FINE, tf, &[f]);
            let (vx, vy) = (cx.b.func_var(tf, None), cx.b.func_var(tf, None));
            cx.b.store(vx, dx);
            cx.b.store(vy, dy);
            vars.push((vx, vy));
        }
        cx.scratch
            .entry(KEY)
            .or_insert_with(|| Box::new(HashMap::<usize, Vec<(u32, u32)>>::new()))
            .downcast_mut::<HashMap<usize, Vec<(u32, u32)>>>()
            .expect("arm-grad scratch type")
            .insert(s, vars);
    }
    Ok(())
}

/// The captured gradients (dx, dy component ids, loaded here) of the sample at `idx`, if it is an arm sample.
pub(crate) fn take(cx: &mut Ctx<'_>, idx: usize) -> Result<Option<(Vec<u32>, Vec<u32>)>> {
    if !cx.exec_plan().is_some_and(|p| p.arm_grads.contains_key(&idx)) {
        return Ok(None);
    }
    let vars = cx
        .scratch
        .get(KEY)
        .and_then(|m| m.downcast_ref::<HashMap<usize, Vec<(u32, u32)>>>())
        .and_then(|m| m.get(&idx).cloned())
        .context("arm-entry gradients were not captured before the sample (arm entry not lowered first)")?;
    let tf = cx.b.t_f32;
    let (mut dx, mut dy) = (vec![], vec![]);
    for (vx, vy) in vars {
        dx.push(cx.b.load(tf, vx));
        dy.push(cx.b.load(tf, vy));
    }
    Ok(Some((dx, dy)))
}
