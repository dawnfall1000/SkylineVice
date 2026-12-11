//! Checks that the committed SPIR-V of `shaders/rt` still belongs to its GLSL source.
//!
//! The crate embeds the binaries with `include_bytes!`, so a build needs no shader compiler.
//! `shaders/rt/manifest.tsv` (written by `tools/shaders/rt_shaders.py`, which is the step that
//! compiles them with glslangValidator) pins every binary to the source it was built from.
//! This script only compares hashes and prints a cargo warning on a mismatch; it never fails
//! the build and never runs a tool.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn fnv1a64(bytes: impl Iterator<Item = u8>) -> String {
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

fn warn(what: &str) {
    println!("cargo:warning=sv-rt shaders: {what} (check with `python tools/shaders/check_baked_rt.py --manifest-only`)");
}

fn main() {
    let dir = Path::new("shaders/rt");
    let manifest = dir.join("manifest.tsv");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", manifest.display());
    let Ok(text) = fs::read_to_string(&manifest) else {
        warn("manifest.tsv is missing, the binaries are not pinned to their sources");
        return;
    };
    let mut pinned = BTreeSet::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, _target, source_hash, spirv_hash] = fields[..] else {
            warn(&format!("malformed manifest row `{line}`"));
            continue;
        };
        pinned.insert(name.to_owned());
        let source = dir.join(name);
        let binary = source.with_extension("spv");
        println!("cargo:rerun-if-changed={}", source.display());
        println!("cargo:rerun-if-changed={}", binary.display());
        match fs::read(&source) {
            // Line endings differ between checkouts; the pin ignores carriage returns.
            Ok(bytes) if fnv1a64(bytes.iter().copied().filter(|byte| *byte != b'\r')) != source_hash => {
                warn(&format!("{name} changed since its SPIR-V was built; the embedded binary is stale"))
            }
            Ok(_) => {}
            Err(error) => warn(&format!("{name}: {error}")),
        }
        match fs::read(&binary) {
            Ok(bytes) if fnv1a64(bytes.iter().copied()) != spirv_hash => {
                warn(&format!("{} is not the binary the manifest pins", binary.display()))
            }
            Ok(_) => {}
            Err(error) => warn(&format!("{}: {error}", binary.display())),
        }
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".comp") && !pinned.contains(&name) {
                warn(&format!("{name} has no manifest row"));
            }
        }
    }
}
