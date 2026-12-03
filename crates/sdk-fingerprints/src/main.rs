mod fingerprint;
mod image;
mod title;

use anyhow::{Context, Result, ensure};
use fingerprint::{catalog, hash};
use image::{Image, MODULE};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

fn address(x: u64) -> String {
    format!("0x{x:x}")
}

fn main() -> Result<()> {
    let paths: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    ensure!(
        paths.len() == 2,
        "usage: sdk-fingerprints <SDK loader DLL> <game_scarlett_master.exe>  (TSV on stdout)"
    );
    let game_module = paths[1].with_file_name(MODULE);
    ensure!(
        paths[0].canonicalize()? != game_module.canonicalize()?,
        "SDK and packaged loader resolve to same file"
    );
    let sdk_bytes = fs::read(&paths[0]).context("reading SDK loader")?;
    let title_bytes = fs::read(&paths[1]).context("reading title executable")?;
    let game_bytes = fs::read(&game_module).context("reading packaged loader alongside title")?;
    let sdk = Image::parse(&sdk_bytes)?;
    let title = Image::parse(&title_bytes)?;
    let game = Image::parse(&game_bytes)?;
    ensure!(!title.pe.is_lib, "expected main title EXE");
    let source = catalog(&sdk).context("SDK catalog")?;
    let packaged = catalog(&game).context("packaged module catalog")?;
    let links = title::links(&title)?;
    let sdk_hash = hash(&sdk_bytes);
    let title_hash = hash(&title_bytes);
    let game_hash = hash(&game_bytes);
    // Build the whole report before writing so parser failures never emit partial rows.
    let mut rows = vec![
        [
            "module",
            "sdk_sha256",
            "title_exe_sha256",
            "game_module_sha256",
            "symbol",
            "sdk_rva",
            "sdk_va",
            "sdk_extent",
            "sdk_size",
            "sdk_instructions",
            "sdk_fixed_bytes",
            "sdk_address_fields",
            "sdk_body_sha256",
            "sdk_normalized_sha256",
            "sdk_class",
            "sdk_pattern_hits",
            "game_pattern_hits",
            "game_export_rva",
            "game_export_va",
            "game_size",
            "game_body_sha256",
            "game_normalized_sha256",
            "match_strength",
            "title_iat_rva",
            "title_iat_va",
            "title_unwind_call_thunk_rvas",
        ]
        .join("\t"),
    ];
    for (name, fp) in source {
        let same = packaged.get(&name);
        let sdk_hits = fp.occurrences(&sdk)?;
        let hits = fp.occurrences(&game)?;
        let strength = match same {
            None => "export-absent",
            Some(body) if fp.normalized != body.normalized => "name-only-different-body",
            Some(body)
                if hits.as_slice() != [body.rva]
                    || sdk_hits.as_slice() != [fp.rva]
                    || packaged.values().filter(|p| p.rva == body.rva).count() > 1
                    || sdk
                        .pe
                        .exports
                        .iter()
                        .filter(|e| e.rva == fp.rva as usize)
                        .count()
                        > 1 =>
            {
                "ambiguous"
            }
            Some(_) if fp.class == "short" => "weak-short",
            Some(_) if fp.class == "common" => "weak-common",
            Some(_) if fp.class == "thunk" => "weak-thunk",
            Some(body) if fp.raw == body.raw => "validated-exact",
            Some(_) => "validated-relocation-aware",
        };
        let link = links.get(&name);
        let references = link
            .map(|s| {
                s.calls
                    .iter()
                    .map(|(f, c, t)| format!("{f:#x}/{c:#x}/{t:#x}"))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();
        let fields = vec![
            MODULE.to_owned(),
            sdk_hash.clone(),
            title_hash.clone(),
            game_hash.clone(),
            name,
            address(fp.rva.into()),
            address(sdk.pe.image_base + u64::from(fp.rva)),
            fp.extent.into(),
            fp.len().to_string(),
            fp.instructions.to_string(),
            fp.fixed.to_string(),
            fp.refs.join(","),
            fp.raw,
            fp.normalized,
            fp.class.into(),
            sdk_hits.len().to_string(),
            hits.len().to_string(),
            same.map(|b| address(b.rva.into())).unwrap_or_default(),
            same.map(|b| address(game.pe.image_base + u64::from(b.rva)))
                .unwrap_or_default(),
            same.map(|b| b.len().to_string()).unwrap_or_default(),
            same.map(|b| b.raw.clone()).unwrap_or_default(),
            same.map(|b| b.normalized.clone()).unwrap_or_default(),
            strength.into(),
            link.map(|l| address(l.iat.into())).unwrap_or_default(),
            link.map(|l| address(title.pe.image_base + u64::from(l.iat)))
                .unwrap_or_default(),
            references,
        ];
        rows.push(fields.join("\t"));
    }
    writeln!(io::stdout().lock(), "{}", rows.join("\n"))?;
    Ok(())
}
