//! CPU-only selected-post metadata/lowering probe. No interpreter or GPU.
use anyhow::{Context, Result};
use sv_shader::{StageKey, harness::sga::Sga};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let quad = args.iter().any(|a| a == "--quad-control");
    let single = args.iter().any(|a| a == "--single-sample");
    args.retain(|a| a != "--quad-control" && a != "--single-sample");
    let vertex = if let Some(at) = args.iter().position(|a| a == "--vertex") {
        anyhow::ensure!(at + 2 < args.len(), "--vertex ORDINAL SOURCE.sga");
        let ordinal: u32 = args[at + 1].parse()?;
        let bytes = std::fs::read(&args[at + 2])?;
        args.drain(at..at + 3);
        Some((ordinal, bytes))
    } else { None };
    anyhow::ensure!((3..=5).contains(&args.len()), "usage: post_probe FAMILY ORDINAL SOURCE.sga [OUTPUT.spv [LEVEL_RECORD.bin]] [--quad-control] [--single-sample]");
    let family: u8 = args[0].parse()?;
    let ordinal: u32 = args[1].parse()?;
    let bytes = std::fs::read(&args[2])?;
    let sga = Sga::parse(&bytes)?;
    let vertex_sga = vertex.as_ref().map(|(ordinal, bytes)| Sga::parse(bytes).map(|sga| (*ordinal, sga))).transpose()?;
    let vertex_header = vertex_sga.as_ref().map(|(ordinal, sga)| (*ordinal, sga.header));
    let input = sv_shader::fxdb::extracted_stage_input(StageKey { family, ordinal }, sga.header, sga.code, vertex_header)?;
    println!("registers={:x?} inputs={:x?} outputs={:x?} wave32={}", input.shader_registers, input.inputs, input.outputs, input.wave32);
    let Some(output) = args.get(3) else { return Ok(()) };
    let opts = sv_shader::Options { fragment_quad_control: quad, single_sample_adjust_ballot: single, ..Default::default() };
    let lowered = if let Some(record) = args.get(4) {
        let record: [u8; 64] = std::fs::read(record)?.try_into().map_err(|_: Vec<u8>| anyhow::anyhow!("level record must be exactly 64 bytes"))?;
        let adapted = sv_shader::post_mask::lower_mask_pyramid(&input, &record, &opts, &Default::default())?;
        adapted.verify_bound_record(&record)?;
        println!("variant={:?}", adapted.identity);
        adapted.lowered
    } else { sv_shader::lower(&input, &opts)? };
    println!("stage={:?} wave={:?} single_sample={} quad_control={}", lowered.stage, lowered.wave, lowered.single_sample_contract, lowered.requires_fragment_quad_control);
    for d in &lowered.descriptors { println!("descriptor\t{}\t{}\t{:?}\t{}\t{:?}\twritable={}", d.set, d.binding, d.kind, d.source.key(), d.detail, d.writable); }
    println!("inputs={:?}\noutputs={:?}\nnotes={:?}", lowered.inputs, lowered.outputs, lowered.notes);
    let bytes = lowered.spirv.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>();
    std::fs::write(output, bytes).context("write SPIR-V")?;
    Ok(())
}
