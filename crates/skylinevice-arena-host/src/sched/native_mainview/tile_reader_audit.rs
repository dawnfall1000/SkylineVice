use anyhow::{Context, Result, ensure};
use sv_shader::decode::{Inst, decode_program_general};

fn smem(i: &Inst) -> (u32, u32, u32, u32) {
    (
        (i.w[0] >> 6) & 127,
        (i.w[0] & 63) * 2,
        i.w[1] & 0x1fffff,
        i.w[1] >> 25,
    )
}

fn sop(i: &Inst) -> (u32, u32, u32) {
    ((i.w[0] >> 16) & 127, i.w[0] & 255, (i.w[0] >> 8) & 255)
}

fn last_write(code: &[Inst], reg: u32) -> Result<usize> {
    for (idx, i) in code.iter().enumerate().rev() {
        let a = sv_shader::regs::access(i).context("missing register effects")?;
        // regs::access conservatively includes the Wave64 upper mask word.
        // The mounted Wave32 SDWA compare writes s35 alone.
        if reg == 36 && i.name == "v_cmp_le_u32" && i.w[1] & 0xffff_ff00 == 0x0686_a300 {
            continue;
        }
        if a.swrite & (1u128 << reg) != 0 {
            return Ok(idx);
        }
    }
    anyhow::bail!("no writer for s{reg}")
}

/// Confirm the sorted buffer, both fields and every indexed texture load on
/// the pinned mounted programs. This checks instruction definitions in listing
/// order. It does not infer a new reader from an arbitrary control flow graph.
pub(super) fn audit(bytes: &[u8]) -> Result<()> {
    let prog = decode_program_general(bytes)?;
    let code = &prog.ins;
    let descriptor = |user, offset| -> Result<_> {
        let mut hits = code.iter().enumerate().filter(|(_, i)| {
            let (_, base, off, soff) = smem(i);
            i.name == "s_load_dwordx4" && (base, off, soff) == (user, offset, 125)
        });
        let (index, i) = hits.next().context("missing descriptor")?;
        ensure!(hits.next().is_none(), "ambiguous descriptor");
        Ok((index, smem(i).0))
    };
    let (table_pc, table) = descriptor(0, 0x10)?;
    let (buf_pc, buf) = descriptor(2, 0x1b0)?;
    let mut fields = [None; 2];
    let mut stride = None;
    let mut ordinal = 0;
    for (pc, i) in code.iter().enumerate() {
        let (dst, base, off, soff) = smem(i);
        if i.name == "s_buffer_load_dwordx16" && pc > buf_pc && base == buf {
            ensure!(last_write(&code[..pc], buf)? == buf_pc, "row descriptor");
            let at = last_write(&code[..pc], soff)?;
            let shift = &code[at];
            ensure!(
                shift.name == "s_lshl_b32"
                    && sop(shift).2 == 137
                    && stride.replace(at).is_none_or(|old| old == at),
                "row stride"
            );
            let (index, word) = match off {
                0 => (0, 12),
                64 => (1, 3),
                _ => anyhow::bail!("unknown row load"),
            };
            ensure!(
                fields[index].replace((pc, dst + word)).is_none(),
                "duplicate field"
            );
        }
        if i.name == "s_buffer_load_dwordx8" && pc > table_pc && base == table {
            ensure!(
                off == 0 && last_write(&code[..pc], table)? == table_pc,
                "array descriptor"
            );
            let (load, field) = fields[ordinal % 2].context("missing light field")?;
            let mask = last_write(&code[..pc], soff)?;
            ensure!(
                code[mask].name == "s_and_b32"
                    && sop(&code[mask]) == (soff, soff, 255)
                    && code[mask].lit() == Some(0x1fff_ffe0),
                "texture mask"
            );
            let shift = last_write(&code[..mask], soff)?;
            ensure!(
                code[shift].name == "s_lshl_b32" && sop(&code[shift]) == (soff, field, 133),
                "texture index"
            );
            let actual = last_write(&code[..shift], field)?;
            ensure!(
                actual == load,
                "field s{field} overwritten at {actual} read {shift}"
            );
            ensure!(
                code[load + 1..shift].iter().any(|j| j.name == "s_and_b32"
                    && sop(j).1 == field
                    && j.lit() == Some(0xffffff)),
                "missing presence mask"
            );
            ordinal += 1;
        }
    }
    ensure!(ordinal == 8, "{ordinal} indexed reads");
    Ok(())
}
