//! CPU-only: emit the MeshEXT output ABI for the scoped FXDB stage files.
//! This tool never supplies a material body or claims a whole stage lowered.
#[cfg(feature = "fxdb")]
use std::{env, fs, path::Path};

use anyhow::Result;
#[cfg(feature = "fxdb")]
use anyhow::{Context, ensure};
#[cfg(feature = "fxdb")]
use sv_shader::{
    StageKey,
    harness::sga::Sga,
    ngg::title_mesh::{MeshletSelection, ShadedVertex, TableMeshlet, TitleMeshOutput},
};

#[cfg(not(feature = "fxdb"))]
fn main() -> Result<()> {
    anyhow::bail!("title_mesh_probe requires --features fxdb")
}

#[cfg(feature = "fxdb")]
fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let m = args.next().context("missing subset manifest")?;
    let out = args.next().context("missing SPIR-V output directory")?;
    ensure!(args.next().is_none(), "unexpected extra arguments");
    let manifest = Path::new(&m);
    let base = manifest.parent().context("manifest has no base")?;
    let out = Path::new(&out);
    fs::create_dir_all(out)?;
    let text = fs::read_to_string(manifest)?;
    let mut lines = text.lines();
    let head: Vec<_> = lines
        .next()
        .context("missing TSV header")?
        .split('\t')
        .collect();
    let col = |name| {
        head.iter()
            .position(|&s| s == name)
            .context("missing TSV column")
    };
    let (family, ordinal, blob, key) = (col("family")?, col("ordinal")?, col("blob")?, col("key")?);
    println!("key\tordinal\toutput_abi\tdata");
    for line in lines {
        let row: Vec<_> = line.split('\t').collect();
        ensure!(row.len() == head.len(), "bad manifest row width");
        let id = StageKey {
            family: row[family].parse()?,
            ordinal: row[ordinal].parse()?,
        };
        let key = row[key];
        ensure!(
            key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()),
            "bad key"
        );
        let payload = fs::read(base.join(row[blob]))?;
        let sga = Sga::parse(&payload)?;
        match sv_shader::fxdb::extracted_stage_input(id, sga.header, sga.code, None)
            .and_then(|input| TitleMeshOutput::from_stage(&input))
        {
            Ok(plan) => match plan.table_spirv(128, 128) {
                Ok(words) => {
                    verify_native_buffers(&plan)?;
                    let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
                    fs::write(out.join(format!("{key}.spv")), bytes)?;
                    let params = plan
                        .parameters()
                        .iter()
                        .map(|p| format!("{}:{}:{:x}", p.parameter, p.location, p.mask))
                        .collect::<Vec<_>>()
                        .join(",");
                    println!("{key}\t{}\toutput-only\t{params}", id.ordinal);
                }
                Err(e) => println!("{key}\t{}\topen\t{e}", id.ordinal),
            },
            Err(e) => println!("{key}\t{}\topen\t{e}", id.ordinal),
        }
    }
    Ok(())
}

#[cfg(feature = "fxdb")]
fn verify_native_buffers(plan: &TitleMeshOutput) -> Result<()> {
    // Synthetic native data to exercise the record ABI only. Real shader boxes/vertex
    // and fragment results are not tested by this probe.
    let source = [
        TableMeshlet {
            vertex_indices: &[11],
            triangles: &[],
        },
        TableMeshlet {
            vertex_indices: &[23, 24, 21],
            triangles: &[[2, 0, 1], [1, 0, 1]],
        },
    ];
    let mut calls = Vec::new();
    let packed = plan.pack_table_meshlets(
        MeshletSelection::Ordered(&[1, 0, 1]),
        &source,
        33,
        65,
        |v| {
            calls.push((v.dispatch_slot, v.meshlet_id, v.local_slot, v.source_vertex));
            Ok(ShadedVertex {
                position: [v.source_vertex as f32, 0., 0., 1.],
                parameters: vec![[0.; 4]; plan.parameters().len()],
            })
        },
    )?;
    ensure!(
        calls
            == [
                (0, 1, 0, 23),
                (0, 1, 1, 24),
                (0, 1, 2, 21),
                (1, 0, 0, 11),
                (2, 1, 0, 23),
                (2, 1, 1, 24),
                (2, 1, 2, 21)
            ]
    );
    ensure!(packed.triangles == [[2, 0, 1, 0], [1, 0, 1, 0], [2, 0, 1, 0], [1, 0, 1, 0]]);
    ensure!(packed.spans[2].first_vertex == 4 && packed.spans[2].first_triangle == 2);
    ensure!(
        plan.pack_table_meshlets(
            MeshletSelection::Contiguous { first: 1, count: 2 },
            &source,
            33,
            65,
            |_| Ok(ShadedVertex {
                position: [0.; 4],
                parameters: vec![[0.; 4]; plan.parameters().len()]
            })
        )
        .is_err()
    );
    Ok(())
}
