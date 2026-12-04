//! Dev tool (r42-h2): write the raw code blob of an extracted `.sga` stage, for `disasm`/`dump_prog`.
//! `sga_code <in.sga> <out.bin>` (no GPU, no title, no lowering).
use anyhow::{Context, Result};
use sv_shader::harness::sga::Sga;

fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let input = a.next().context("usage: sga_code <in.sga> <out.bin>")?;
    let out = a.next().context("out.bin")?;
    let blob = std::fs::read(&input)?;
    let sga = Sga::parse(&blob)?;
    std::fs::write(out, sga.code)?;
    Ok(())
}
