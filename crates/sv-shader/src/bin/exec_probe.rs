//! Dev tool: projection/EXEC-proof verdict per raw code blob (no lowering, no GPU). `exec_probe <ps|cs|vs> <code.bin>...`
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
        let p = decode_program_general(&std::fs::read(&f)?)?;
        match sv_shader::wave::prove_why(stage, false, &p) {
            Ok(()) => println!("{f}\tPROVEN"),
            Err(e) => println!("{f}\tREFUSED\t{e}"),
        }
    }
    Ok(())
}
