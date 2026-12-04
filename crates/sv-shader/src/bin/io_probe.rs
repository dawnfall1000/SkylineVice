//! Dev tool (r42-h4): static PS-input verdicts (VINTRP pairing, ancillary VGPR readers) per program. No lowering.
//! `io_probe <ena-hex> <code.bin>...` or `io_probe --key <manifest.tsv> <key>` (ENA/ADDR read from the FXDB context).
use anyhow::{Context, Result};
use sv_shader::StageKey;
use sv_shader::decode::decode_program_general;
use sv_shader::harness::sga::Sga;

fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let first = a.next().context("usage")?;
    if first == "--key" {
        let manifest = a.next().context("manifest")?;
        let key = a.next().context("key")?;
        let text = std::fs::read_to_string(&manifest)?;
        let base = std::path::Path::new(&manifest).parent().unwrap();
        let mut lines = text.lines();
        let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
        let col = |n: &str| head.iter().position(|h| *h == n).unwrap();
        for l in lines {
            let f: Vec<&str> = l.split('\t').collect();
            if f[col("key")] != key {
                continue;
            }
            let blob = std::fs::read(base.join(f[col("blob")]))?;
            let sga = Sga::parse(&blob)?;
            let vb = f[col("vertex_blob")];
            let vblob = if vb.is_empty() { None } else { Some(std::fs::read(base.join(vb))?) };
            let vs = vblob.as_deref().map(Sga::parse).transpose()?;
            let vh = vs.as_ref().map(|v| (f[col("vertex_ordinal")].parse::<u32>().unwrap(), v.header));
            let key_ = StageKey { family: f[col("family")].parse()?, ordinal: f[col("ordinal")].parse()? };
            let input = sv_shader::fxdb::extracted_stage_input(key_, sga.header, sga.code, vh)?;
            let ena = input.register(0x1b3);
            println!("SPI_PS_INPUT_ENA={ena:x?} ADDR={:x?} interpolants={} inputs={:x?}", input.register(0x1b4), input.interpolants.len(), input.inputs);
            let p = decode_program_general(sga.code)?;
            for l in sv_shader::io::pixel_static_probe(&p, ena.unwrap_or(0)) {
                println!("{l}");
            }
        }
        return Ok(());
    }
    let ena = u32::from_str_radix(first.trim_start_matches("0x"), 16)?;
    for f in a {
        let p = decode_program_general(&std::fs::read(&f)?)?;
        for l in sv_shader::io::pixel_static_probe(&p, ena) {
            println!("{f}\t{l}");
        }
    }
    Ok(())
}
