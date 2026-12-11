//! CPU-only evidence tool; never creates a device or runs the shader.
//! cargo run -p sv-shader --features fxdb --example typed_image_probe -- MANIFEST KEY OUT [ORIGIN FORMAT COMP]...
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
use anyhow::{Context, Result, bail, ensure};
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
use sv_shader::{Comp, StageKey};
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
use sv_shader::reflect::{ReflectOptions, StorageImageFormat};

#[cfg(not(all(feature = "fxdb", windows, target_arch = "x86_64")))]
fn main() {
    eprintln!("typed_image_probe requires --features fxdb on Windows x86_64");
    std::process::exit(2);
}

#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let manifest = args.next().context("manifest")?;
    let key = args.next().context("key")?;
    let out = args.next().context("output SPIR-V path")?;
    let mut options = ReflectOptions::default();
    while let Some(origin) = args.next() {
        let format = args.next().context("format or sampled")?;
        let comp = match args.next().context("component class")?.as_str() {
            "float" => Comp::Float, "uint" => Comp::Uint, "sint" => Comp::Sint,
            other => bail!("unknown component class {other}"),
        };
        let format = match format.as_str() {
            "R32Float" => Some(StorageImageFormat::R32Float),
            "R32Uint" => Some(StorageImageFormat::R32Uint),
            "R16Uint" => Some(StorageImageFormat::R16Uint),
            "R8Uint" => Some(StorageImageFormat::R8Uint),
            "Rg32Uint" => Some(StorageImageFormat::Rg32Uint),
            "R8Unorm" => Some(StorageImageFormat::R8Unorm),
            "Rg8Unorm" => Some(StorageImageFormat::Rg8Unorm),
            "sampled" => None,
            other => bail!("unknown format {other}"),
        };
        options.comp_hints.insert(origin.clone(), comp);
        if let Some(format) = format { options.storage_formats.insert(origin, format); }
    }
    let text = std::fs::read_to_string(&manifest)?;
    let mut lines = text.lines();
    let head: Vec<_> = lines.next().context("header")?.split('\t').collect();
    let col = |name| head.iter().position(|v| *v == name).context("manifest column");
    let ck = col("key")?;
    let row: Vec<_> = lines.find(|l| l.split('\t').nth(ck) == Some(key.as_str()))
        .context("program key not found")?.split('\t').collect();
    let base = std::path::Path::new(&manifest).parent().context("manifest parent")?;
    let blob = std::fs::read(base.join(row[col("blob")?]))?;
    let sga = sv_shader::harness::sga::Sga::parse(&blob)?;
    let vb = row[col("vertex_blob")?];
    let vertex_blob = if vb.is_empty() { None } else { Some(std::fs::read(base.join(vb))?) };
    let vertex = vertex_blob.as_deref().map(sv_shader::harness::sga::Sga::parse).transpose()?;
    let vh = vertex.as_ref().map(|v| Ok::<_, anyhow::Error>((row[col("vertex_ordinal")?].parse()?, v.header))).transpose()?;
    let input = sv_shader::fxdb::extracted_stage_input(StageKey {
        family: row[col("family")?].parse()?, ordinal: row[col("ordinal")?].parse()?,
    }, sga.header, sga.code, vh)?;
    let program = sv_shader::decode::decode_program_general(sga.code)?;
    for i in &program.ins {
        if i.enc == sv_shader::decode::Enc::MIMG { println!("original\t{:#x}\t{}\t{:08x?}", i.pc, i.name, &i.w[..usize::from(i.nw)]); }
    }
    let reflected = sv_shader::reflect::reflect(&program, &input, &options)?;
    for b in &reflected.bindings {
        println!("reflection\t{}\t{:?}\t{:?}", b.origin.key(), b.kind, b.storage_format);
    }
    let lowered = sv_shader::lower_with_reflection(&input, &sv_shader::Options::default(), &options)?;
    let check = sv_shader::harness::spvcheck::check_module(&lowered.spirv);
    ensure!(check.ok(), "structural check failed: {:?}", check.errors);
    std::fs::write(out, sv_shader::harness::spvcheck::bytes_from_words(&lowered.spirv))?;
    for d in &lowered.descriptors { println!("descriptor\t{}\t{}\t{:?}\t{}", d.set, d.binding, d.kind, d.source.key()); }
    Ok(())
}
