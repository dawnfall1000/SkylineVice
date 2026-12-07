//! Dev tool: print the memory reflection of one inventory program (no lowering, no GPU, no title).
//! `reflect_probe <manifest.tsv> <key> [out.spv]` (a single program is lowered when `out.spv` is given)
use anyhow::{Context, Result};
use sv_shader::StageKey;
use sv_shader::decode::decode_program_general;
use sv_shader::harness::sga::Sga;
use sv_shader::reflect::reflect;

fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let manifest = a.next().context("usage: reflect_probe <manifest.tsv> <key>")?;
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
        let family: u8 = f[col("family")].parse()?;
        let ordinal: u32 = f[col("ordinal")].parse()?;
        let blob = std::fs::read(base.join(f[col("blob")]))?;
        let sga = Sga::parse(&blob)?;
        let vb = f[col("vertex_blob")];
        let vblob = if vb.is_empty() { None } else { Some(std::fs::read(base.join(vb))?) };
        let vs = vblob.as_deref().map(Sga::parse).transpose()?;
        let vh = vs.as_ref().map(|v| (f[col("vertex_ordinal")].parse::<u32>().unwrap(), v.header));
        // dev only: SV_CODE=<raw code file> replaces the program's code (header and pairing stay), to validate the
        // memory half of a module past unrelated refusals with a hand-patched stream
        let patched = std::env::var("SV_CODE").ok().map(std::fs::read).transpose()?;
        let code: &[u8] = patched.as_deref().unwrap_or(sga.code);
        let input = sv_shader::fxdb::extracted_stage_input(StageKey { family, ordinal }, sga.header, code, vh)?;
        let prog = decode_program_general(code)?;
        let mut reflect_opts = sv_shader::reflect::ReflectOptions::default();
        if std::env::var("SV_R16UI_T_TABLE").as_deref() == Ok("1") {
            reflect_opts.storage_formats.insert("USER[0]{0x10}+0x0[]".into(), sv_shader::reflect::StorageImageFormat::R16Uint);
        }
        if let Ok(path) = std::env::var("SV_CUBE_FACE_ARRAY") {
            reflect_opts.cube_face_arrays.insert(path);
        }
        // Offline inspection only: these switches supply assumed native views, not runtime proof.
        if let Ok(comp) = std::env::var("SV_INSPECT_TYPED_V_TABLE") {
            let comp = match comp.as_str() {
                "float" => sv_shader::Comp::Float,
                "uint" => sv_shader::Comp::Uint,
                "sint" => sv_shader::Comp::Sint,
                _ => anyhow::bail!("SV_INSPECT_TYPED_V_TABLE must be float, uint or sint"),
            };
            reflect_opts.runtime_typed_vsharp.insert("USER[0]{0x20}+0x0[]".into(), comp);
        }
        if let Ok(raw16) = std::env::var("SV_INSPECT_D16_RAW16") {
            for entry in raw16.split(';') {
                let (path, channels) = entry.rsplit_once('=').context("expected PATH=CHANNELS")?;
                reflect_opts.d16_raw16_buffers.insert(path.into(), channels.parse()?);
            }
        }
        let r = reflect(&prog, &input, &reflect_opts)?;
        for (i, b) in r.bindings.iter().enumerate() {
            println!("{i}: {:?} w={} stride={} fmt={} first_pc={:#x} origin={} dynamic={}", b.kind, b.writable, b.needs_stride, b.format_from_binding, b.first_pc, b.origin.key(), b.origin.to_path().dynamic);
        }
        for (pc, s) in &r.sites {
            println!("site {pc:#x} res={:?} samp={:?}", s.res, s.samp);
        }
        if let Some(out) = a.next() {
            // optional single-program lowering: <out.spv>
            let mut opts = sv_shader::Options::default();
            // Offline SPIR-V inspection only. This flag is not a GPU fidelity check.
            opts.native_image_query_lod = std::env::var("SV_INSPECT_NATIVE_LOD").as_deref() == Ok("1");
            if std::env::var("SV_WAVE").as_deref() == Ok("subgroup") {
                // dev only: look past the Wave64 refusals to validate the memory half of the module
                opts.wave = sv_shader::WaveModel::Subgroup;
            }
            match sv_shader::lower_with_reflection(&input, &opts, &reflect_opts) {
                Ok(l) => {
                    std::fs::write(&out, sv_shader::harness::spvcheck::bytes_from_words(&l.spirv))?;
                    let rep = sv_shader::harness::spvcheck::check_module(&l.spirv);
                    println!("lowered ok; spv_check ok={} {:?}", rep.ok(), rep.errors);
                    for d in &l.descriptors {
                        println!("desc {}:{} {:?} {} {:?}", d.set, d.binding, d.kind, d.source.key(), d.detail);
                    }
                }
                Err(e) => println!("lower FAIL {e:#}"),
            }
        }
    }
    Ok(())
}
