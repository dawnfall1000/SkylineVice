use ps5_shader_input::{resolve_clear_to_pixel, resolve_collect_triangles};
use std::ffi::OsStr;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let input = match (args.next(), args.next(), args.next()) {
        (Some(root), None, None) => resolve_collect_triangles(root),
        (Some(root), Some(program), None) if program == OsStr::new("collect-triangles") => {
            resolve_collect_triangles(root)
        }
        (Some(root), Some(program), None) if program == OsStr::new("clear-to-pixel") => {
            resolve_clear_to_pixel(root)
        }
        _ => {
            eprintln!("Usage: ps5-shader-input <dump-root> [collect-triangles|clear-to-pixel]");
            return ExitCode::from(2);
        }
    };
    match input {
        Ok(shader) => {
            let meta = shader.metadata();
            let [x, y, z] = meta.local_size;
            println!(
                "{}: compute, target {}, {} bytes, {}x{}x{}, Wave{}",
                shader.source_name(),
                meta.target,
                shader.payload().len(),
                x,
                y,
                z,
                meta.source_wave_size
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
