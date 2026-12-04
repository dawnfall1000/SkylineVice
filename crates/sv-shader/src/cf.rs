//! Program-control instructions (SOPP and the `s_waitcnt_*` SOPK forms). Branches are structural: the
//! structurizer already turned them into SPIR-V control flow, so their instructions emit nothing here.
use crate::api::{Stage, StageInput};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst};
use crate::handlers::InstLower;
use anyhow::Result;

pub struct Cf;
pub static HANDLER: Cf = Cf;

/// SOPP forms with no observable effect on the lowered program (scheduling, caches, priorities, clauses).
const NO_EFFECT: &[&str] = &[
    "s_nop",
    "s_waitcnt",
    "s_inst_prefetch",
    "s_setprio",
    "s_sleep",
    "s_clause",
    "s_icache_inv",
    "s_ttracedata",
    "s_code_end",
];

impl InstLower for Cf {
    fn name(&self) -> &'static str {
        "cf"
    }
    fn claims(&self, i: &Inst, input: &StageInput<'_>) -> bool {
        match i.enc {
            Enc::SOPP => {
                i.name == "s_endpgm"
                    || i.name == "s_branch"
                    || i.name.starts_with("s_cbranch")
                    || NO_EFFECT.contains(&i.name)
                    || (i.name == "s_barrier" && input.stage == Stage::Compute)
            }
            Enc::SOPK => i.name.starts_with("s_waitcnt"),
            _ => false,
        }
    }
    fn lower(&self, cx: &mut Ctx<'_>, _idx: usize, i: &Inst) -> Result<()> {
        if i.name == "s_barrier" {
            cx.barrier();
        }
        Ok(())
    }
}
