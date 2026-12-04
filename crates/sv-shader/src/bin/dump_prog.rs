//! Dev tool: print `pc name words` for a raw RDNA2 code blob (no GPU, no title).
use sv_shader::decode::decode_program_general;
fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: dump_prog <code.bin>"))?;
    let p = decode_program_general(&std::fs::read(path)?)?;
    for i in &p.ins {
        let w: Vec<String> = i.w[..i.nw as usize].iter().map(|w| format!("{w:08x}")).collect();
        let acc = sv_shader::regs::access(i).map(|a| {
            let regs = |m: u128| (0..128).filter(|r| m >> r & 1 == 1).map(|r| r.to_string()).collect::<Vec<_>>().join(",");
            format!("  r[{}] w[{}]{}{}", regs(a.sread), regs(a.swrite), if a.scc_read { " scc_r" } else { "" }, if a.scc_write { " scc_w" } else { "" })
        });
        println!("{:05x} {:<28} {}{}", i.pc, i.name, w.join(" "), acc.unwrap_or_default());
    }
    Ok(())
}
