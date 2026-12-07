//! CPU-only (r66 mesh): print stage metadata of retail fast-launch NGG stages and run the native MeshEXT lowering.
//! `mesh_probe meta <in.sga>...` or `mesh_probe lower <out-dir> <in.sga>...`.
use anyhow::{Context, Result};
use sv_shader::{StageKey, harness::sga::Sga};

fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let mode = a.next().context("mode")?;
    let out = (mode == "lower").then(|| a.next().context("out dir")).transpose()?;
    for path in a {
        let bytes = std::fs::read(&path)?;
        let name = std::path::Path::new(&path).file_stem().unwrap().to_string_lossy().to_string();
        let mut p = name.split('-').skip(1);
        let family: u8 = p.next().context("family")?.parse()?;
        let ordinal: u32 = p.next().context("ordinal")?.parse()?;
        if family != 0 {
            println!("{name}\tSKIP\tfamily {family}");
            continue;
        }
        let sga = Sga::parse(&bytes)?;
        let input = sv_shader::fxdb::extracted_stage_input(StageKey { family, ordinal }, sga.header, sga.code, None)?;
        if mode == "meta" {
            println!("{name}: stage {:?} wave32={} user_sgprs={} direct={:?} srt={} inputs={:x?} outputs={:x?}", input.stage, input.wave32, input.user_sgprs, input.direct_user_dwords, input.srt_dwords, input.inputs, input.outputs);
            println!("  regs {:x?} PA_CL_VS_OUT_CNTL={:x?}", input.shader_registers, input.register(0x207));
            continue;
        }
        match sv_shader::ngg::lower_mesh(&input, &sv_shader::Options::default()) {
            Ok(l) => {
                let words = &l.lowered.spirv;
                let b: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
                let f = std::path::Path::new(out.as_ref().unwrap()).join(format!("{name}.spv"));
                std::fs::write(&f, b)?;
                println!(
                    "{name}\tlowered\t{} words\tv={} p={}\tpush={:?}\tzero_bits={:x?}\tdesc={}\tout={:?}\tlds={}\t{:?}",
                    words.len(), l.max_vertices, l.max_primitives, l.lowered.push.fields.iter().map(|f| (f.name.as_str(), f.at, f.dwords)).collect::<Vec<_>>(),
                    l.required_zero_user_bits, l.lowered.descriptors.len(),
                    l.lowered.outputs.iter().map(|o| (o.location, o.builtin)).collect::<Vec<_>>(), l.lowered.uses_lds_dwords, l.lowered.notes
                );
            }
            Err(e) => println!("{name}\tREFUSED\t{e:#}"),
        }
    }
    Ok(())
}
