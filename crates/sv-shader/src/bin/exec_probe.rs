//! Dev tool: projection/EXEC-proof verdict per raw code blob (no lowering, no GPU). `exec_probe <ps|cs|vs> <code.bin|blob.sga>...`
use sv_shader::api::Stage;
use sv_shader::decode::decode_program_general;
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let stage = match a.next().as_deref() {
        Some("ps") => Stage::Pixel,
        Some("cs") => Stage::Compute,
        _ => Stage::Vertex,
    };
    for f in a {
        let bytes = std::fs::read(&f)?;
        // r47-n1: extracted `*.sga` blobs (lower_all inputs) carry the code after their header
        let code = if f.ends_with(".sga") { sv_shader::harness::sga::Sga::parse(&bytes)?.code.to_vec() } else { bytes };
        let p = decode_program_general(&code)?;
        match sv_shader::wave::prove_why(stage, false, &p) {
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
