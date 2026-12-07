//! CPU-only NGG evidence and mesh SPIR-V emitter; no device initialization.
use std::{env, fs};
use sv_shader::ngg::{
    mesh_output::{MeshOutput, MeshletSpan},
    meshlet,
};

fn main() -> anyhow::Result<()> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("classify") => {
            for path in args {
                let bytes = fs::read(&path)?;
                let code = if path.ends_with(".sga") {
                    sv_shader::harness::sga::Sga::parse(&bytes)?.code
                } else {
                    &bytes
                };
                let p = sv_shader::decode(code)?;
                match meshlet::classify(&p) {
                    Ok(f) => println!(
                        "{path}\t{:#x}\t{:#x}\t{:#x}\t{:#x}\t{:?}",
                        f.distribution_write_pc,
                        f.distribution_read_pc,
                        f.allocation_pc,
                        f.primitive_export_pc,
                        f.topology
                    ),
                    Err(e) => println!("{path}\tREFUSED {e}"),
                }
            }
        }
        Some("emit") => {
            let path = args
                .next()
                .ok_or_else(|| anyhow::anyhow!("missing SPIR-V path"))?;
            let mut n = || -> anyhow::Result<u32> {
                args.next()
                    .ok_or_else(|| anyhow::anyhow!("missing mesh output limit"))?
                    .parse::<u32>()
                    .map_err(Into::into)
            };
            let plan = MeshOutput {
                max_vertices: n()?,
                max_triangles: n()?,
                parameter_count: n()?,
            };
            let span = MeshletSpan {
                first_vertex: 1,
                first_triangle: 1,
                vertex_count: 2,
                triangle_count: 1,
            };
            let triangles = [[0; 4], [1, 0, 0, 0]];
            let records = 3 * (plan.parameter_count as usize + 1);
            if plan.max_vertices >= 2 && plan.max_triangles >= 1 {
                plan.validate_spans(&[span], records, &triangles)?;
                assert!(
                    plan.validate_spans(&[span], records - 1, &triangles)
                        .is_err()
                );
                assert!(
                    plan.validate_spans(&[span], records, &[[0; 4], [2, 0, 0, 0]])
                        .is_err()
                );
            }
            assert_eq!(
                meshlet::table_triangle_indices(0xffe0_0000 | (5 << 14) | (127 << 7) | 2),
                [2, 127, 5]
            );
            fs::write(
                path,
                plan.spirv()?
                    .into_iter()
                    .flat_map(u32::to_le_bytes)
                    .collect::<Vec<_>>(),
            )?;
        }
        _ => anyhow::bail!(
            "usage: ngg_probe classify <blob.sga|code.bin>... | emit <file.spv> <max-vertices> <max-triangles> <parameters>"
        ),
    }
    Ok(())
}
