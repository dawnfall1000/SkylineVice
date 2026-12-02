use std::{env, path::PathBuf, process::Command};

fn validator() -> PathBuf {
    if let Some(path) = env::var_os("GLSLANG_VALIDATOR") {
        return path.into();
    }
    let exe = format!("glslangValidator{}", env::consts::EXE_SUFFIX);
    let sdk = env::var_os("VULKAN_SDK").map(PathBuf::from);
    let sdk_bins = sdk
        .iter()
        .flat_map(|dir| [dir.join("Bin"), dir.join("bin")]);
    let path = env::var_os("PATH").unwrap_or_default();
    let renderdoc =
        env::var_os("ProgramFiles").map(|dir| PathBuf::from(dir).join("RenderDoc/plugins/spirv"));
    sdk_bins
        .chain(env::split_paths(&path))
        .chain(renderdoc)
        .map(|dir| dir.join(&exe))
        .find(|file| file.is_file())
        .expect("install glslangValidator or set GLSLANG_VALIDATOR to its executable")
}

fn main() {
    for var in ["GLSLANG_VALIDATOR", "VULKAN_SDK", "PATH", "ProgramFiles"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let compiler = validator();
    if compiler.is_file() {
        println!("cargo:rerun-if-changed={}", compiler.display());
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for shader in [
        "collector.comp",
        "ray.rgen",
        "ray.rmiss",
        "ray.rchit",
        "capture_fixture.vert",
        "capture_fixture.frag",
    ] {
        let source = PathBuf::from("shaders").join(shader);
        println!("cargo:rerun-if-changed={}", source.display());
        let status = Command::new(&compiler)
            .args(["-V", "--target-env", "vulkan1.2", "-o"])
            .arg(out.join(format!("{shader}.spv")))
            .arg(source)
            .status()
            .unwrap_or_else(|e| panic!("could not run {} for {shader}: {e}", compiler.display()));
        assert!(
            status.success(),
            "{shader} compilation failed with {status}"
        );
    }
}
