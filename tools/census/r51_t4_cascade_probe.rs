//! CPU-only evidence for r51-t4. Link local release sv_shader and bvh_convert rlibs.
use bvh_convert::raster_geometry::{
    decode_meshlet_bank, decode_meshlet_page, decode_quant24_cascade_page,
};
use std::{
    env, fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
use sv_shader::{
    StageKey,
    fxdb::extracted_stage_input,
    harness::sga::Sga,
    ngg::{
        cascade::{CascadeMeshStage, CascadeTransform},
        title_mesh::{MeshletSelection, TableMeshlet},
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn at(file: &mut fs::File, offset: u64, size: usize) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut b = vec![0; size];
    file.read_exact(&mut b)?;
    Ok(b)
}

fn uw(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().unwrap())
}
fn uq(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().unwrap())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    assert_eq!(
        args.len(),
        5,
        "usage: cascade_probe shared_minigame000_concat.rpf stage28.sga stage31.sga out_dir"
    );
    let mut file = fs::File::open(&args[1])?;
    let out = Path::new(&args[4]);
    // Resolved retail asset, not a TOC/name assertion. Verify every pointer and size.
    let (meta_base, phys_base) = (0x18b833e0, 0x18b85370);
    let (geometry, ib_wrapper) = (0x18b84ca0, 0x18b84f80);
    let (vb, ib) = (0x18b84cf0, 0x18b84500);
    let geom = at(&mut file, geometry, 0x48)?;
    let wrap = at(&mut file, ib_wrapper, 0x10)?;
    assert_eq!(uq(&geom[8..]), 0x50000000 + vb - meta_base);
    assert_eq!(uq(&geom[0x40..]), 0x50000000 + ib_wrapper - meta_base);
    assert_eq!(uq(&wrap), 0x50000000 + ib - meta_base);
    assert_eq!(uw(&wrap[10..]) & 0x7f_ffff, 8);
    let mut page = |descriptor, raw_offset, raw_size, kind| -> Result<_> {
        let d = at(&mut file, descriptor, 0x20)?;
        assert_eq!(uw(&d[0xc..]) & 0x0fff, 4);
        assert_eq!(uw(&d[0x10..]) & 0xffff & !0x8040, kind);
        assert_eq!(uq(&d[0x18..]), 0x60000000 + raw_offset - phys_base);
        assert_eq!(uw(&d[8..]) as usize * 4, raw_size);
        at(&mut file, raw_offset, raw_size)
    };
    let positions = decode_quant24_cascade_page(&page(vb, 0x18ba88d0, 0x320, 0x1601)?)?;
    let indices = page(ib, 0x18ba8d70, 0x60, 0x1380)?;
    let bank = compare(&indices, positions.len())?;
    assert_eq!(bank.len(), 1);
    assert_eq!(bank[0].triangles.len(), 8);
    assert!(decode_meshlet_bank(&indices[..83], positions.len()).is_err());
    assert!(decode_meshlet_bank(&indices, 0).is_err());
    let mut corrupt = indices.clone();
    corrupt[31] ^= 0x80;
    assert!(decode_meshlet_bank(&corrupt, positions.len()).is_err());
    let typed = bank
        .iter()
        .map(|m| TableMeshlet {
            vertex_indices: &m.vertex_indices,
            triangles: &m.triangles,
        })
        .collect::<Vec<_>>();
    fs::create_dir_all(out)?;
    for (arg, ordinal) in args[2..4].iter().zip([28, 31]) {
        let bytes = fs::read(arg)?;
        let sga = Sga::parse(&bytes)?;
        let mut input =
            extracted_stage_input(StageKey { family: 0, ordinal }, sga.header, sga.code, None)?;
        let stage = CascadeMeshStage::from_stage(&input)?;
        let packed = stage.pack_local_positions(
            MeshletSelection::Contiguous { first: 0, count: 1 },
            &typed,
            &positions,
            128,
            128,
        )?;
        assert_eq!(
            packed.spans[0].vertex_count as usize,
            bank[0].vertex_indices.len()
        );
        assert_eq!(packed.spans[0].triangle_count, 8);
        for (i, &j) in bank[0].vertex_indices.iter().enumerate() {
            assert_eq!(packed.vertex_vec4s[i][..3], positions[j as usize]);
        }
        let words = stage.spirv(128, 128)?;
        assert_eq!(std::mem::size_of::<CascadeTransform>(), 128);
        fs::write(
            out.join(format!("cascade-{ordinal}.spv")),
            words
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<_>>(),
        )?;
        let mut changed = sga.code.to_vec();
        changed[0] ^= 1;
        input.code = &changed;
        assert!(CascadeMeshStage::from_stage(&input).is_err());
    }
    let largest: u64 = 465709664;
    let b = at(&mut file, largest, 12)?;
    let (n, t, r) = (uw(&b) & 0x1ffff, uw(&b[4..]), uw(&b[8..]));
    assert_eq!((n, t, r), (416, 53233, 42236));
    let large = at(&mut file, largest, (12 + 16 * n + 4 * t + 2 * r) as usize)?;
    compare(&large, 65536)?; // u16 source domain only; not a claim about this page's unknown VB.
    println!(
        "pair: {} source positions, one meshlet, 8 triangles; 2 fused cascade modules; large IB: {n} meshlets, {t} ordered triangles",
        positions.len()
    );
    Ok(())
}

fn compare(
    page: &[u8],
    vertex_domain: usize,
) -> Result<Vec<bvh_convert::raster_geometry::AssetMeshlet>> {
    let old = decode_meshlet_page(page, vertex_domain)?;
    let bank = decode_meshlet_bank(page, vertex_domain)?;
    let mut flat = vec![[u32::MAX; 3]; old.len()];
    for m in &bank {
        for (idx, t) in m.triangles.iter().enumerate() {
            flat[m.first_authored_triangle as usize + idx] =
                t.map(|c| m.vertex_indices[c as usize]);
        }
    }
    assert_eq!(flat, old);
    Ok(bank)
}
