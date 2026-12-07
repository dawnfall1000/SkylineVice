//! RDNA2 source-relative VGPR move (same invocation, not a lane shuffle).
use crate::api::Stage;
use crate::builder::op;
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, M0};
use crate::handlers::InstLower;
use anyhow::{Result, bail, ensure};

pub(crate) struct Movrels;
pub(crate) static HANDLER: Movrels = Movrels;

fn allocation(cx: &Ctx<'_>) -> Result<u32> {
    // GC 10.3.0 register definitions: SH offsets are relative to 0x2c00.
    // In graphics the shared count is in RSRC2 [31:28], unlike compute.
    let (rsrc1, shared) = match cx.input.stage {
        Stage::Compute if crate::ngg::mesh_lower::is_mesh(cx.input) => (
            crate::ngg::RSRC1_GS,
            cx.input.register(crate::ngg::RSRC2_GS).ok_or_else(|| anyhow::anyhow!("missing GS PGM_RSRC2"))? >> 28,
        ),
        Stage::Compute => (0x212, cx.input.register(0x228).map_or(0, |v| v & 15)),
        Stage::Pixel => (
            0x0a,
            cx.input
                .register(0x0b)
                .ok_or_else(|| anyhow::anyhow!("missing PS PGM_RSRC2"))?
                >> 28,
        ),
        Stage::Vertex | Stage::Primitive if crate::ngg::is_ngg(cx.input) => (
            crate::ngg::RSRC1_GS,
            cx.input
                .register(crate::ngg::RSRC2_GS)
                .ok_or_else(|| anyhow::anyhow!("missing GS PGM_RSRC2"))?
                >> 28,
        ),
        _ => bail!("no verified PGM_RSRC1/2 layout for this stage"),
    };
    ensure!(
        shared == 0,
        "relative VGPR access with shared VGPR allocation"
    );
    let rsrc1 = cx
        .input
        .register(rsrc1)
        .ok_or_else(|| anyhow::anyhow!("missing PGM_RSRC1 for relative VGPR access"))?;
    let granule = if cx.input.wave32 { 8 } else { 4 };
    Ok((((rsrc1 & 63) + 1) * granule).min(256))
}

impl InstLower for Movrels {
    fn name(&self) -> &'static str {
        "movrels"
    }

    fn claims(&self, i: &Inst) -> bool {
        i.name == "v_movrels_b32"
    }

    fn lower(&self, cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
        let Some(base) = (i.w[0] & 511)
            .checked_sub(256)
            .filter(|_| i.enc == Enc::VOP1 && i.nw == 1)
        else {
            return Err(cx.unsupported(idx, "requires unmodified VOP1 VGPR source"));
        };
        let limit = allocation(cx).map_err(|why| cx.unsupported(idx, why.to_string()))?;
        let dst = i.w[0] >> 17 & 255;
        if dst >= limit {
            return Ok(());
        } // out-of-allocation destination does not write
        let offset = cx.s(M0);
        let mut result = cx.v(0); // ISA section 6.2.6: out-of-range source reads v0.
        for r in base..limit {
            // Compare unsigned M0 against each possible delta; no addition
            // overflow can turn an out-of-range index into an admitted input.
            let delta = cx.b.ku(r - base);
            let hit = cx.b.emit(op::I_EQUAL, cx.b.t_bool, &[offset, delta]);
            let value = cx.v(r);
            result = cx.b.emit(op::SELECT, cx.b.t_u32, &[hit, value, result]);
        }
        cx.set_v(dst, result);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn movrels_may_read_the_allocated_suffix_and_v0_fallback() {
        let code = 0x7e1e_8704u32.to_le_bytes(); // v_movrels_b32 v15, v4
        let p = crate::decode::decode_program_general(&code).unwrap();
        let a = crate::regs::access(&p.ins[0]).unwrap();
        assert!(a.reads_s(crate::decode::M0) && a.reads_s(126) && a.reads_s(127));
        assert!(a.writes_v(15));
        assert!(a.reads_v(0) && a.reads_v(4) && a.reads_v(255));
        assert!(!a.reads_v(3) && !a.writes_v(4));
    }
}
