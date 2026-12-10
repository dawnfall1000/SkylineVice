//! Dev tool: projection/EXEC-proof verdict per raw code blob (no lowering, no GPU). `exec_probe <ps|cs|vs> <code.bin|blob.sga>...`
use sv_shader::api::Stage;
use sv_shader::decode::decode_program_general;
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let kind = a.next();
    // r388: `ps32` = a Wave32 pixel program (the retail Wave32 register state lower_all derives)
    let wave32 = kind.as_deref() == Some("ps32");
    let stage = match kind.as_deref() {
        Some("ps") | Some("ps32") => Stage::Pixel,
        Some("cs") => Stage::Compute,
        _ => Stage::Vertex,
    };
    for f in a {
        let bytes = std::fs::read(&f)?;
        // r47-n1: extracted `*.sga` blobs (lower_all inputs) carry the code after their header
        let code = if f.ends_with(".sga") { sv_shader::harness::sga::Sga::parse(&bytes)?.code.to_vec() } else { bytes };
        let mut p = decode_program_general(&code)?;
        // r388: WAVE_PERINV=1 probes under the per-invocation scalar model (the lowering's last retry)
        sv_shader::wave::set_per_invocation_scalars(std::env::var_os("WAVE_PERINV").is_some());
        // r388: WAVE_REDUCE=1 probes the program after the Wave64 reduction idiom rewrite (the lowering's retry)
        if std::env::var_os("WAVE_REDUCE").is_some() {
            match sv_shader::wave::reduce_rewrite(&mut p) {
                Ok(notes) => notes.iter().for_each(|n| println!("{f}\tREDUCE\t{n}")),
                Err(e) => println!("{f}\tREDUCE-REFUSED\t{e:#}"),
            }
        }
        match sv_shader::wave::prove_why(stage, wave32, &p) {
            Ok(()) => println!("{f}\tPROVEN"),
            Err(e) => println!("{f}\tREFUSED\t{e}"),
        }
        if let Some(s) = sv_shader::wave::exec_summary(stage, &p) {
            println!("{f}\tPLAN\t{s}");
        }
        for l in sv_shader::wave::spill_refusals(stage, &p) {
            println!("{f}\tSPILL\t{l}");
        }
        if std::env::var_os("EXEC_TRACE").is_some() {
            for l in sv_shader::wave::exec_trace(stage, &p) {
                println!("{f}\tTRACE\t{l}");
            }
        }
    }
    Ok(())
}
