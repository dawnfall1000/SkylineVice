//! Opt-in offline test. Paths must point at locally owned samples; nothing is extracted to disk.
#[allow(dead_code)]
#[path = "../src/container_rpf9.rs"]
mod container_rpf9;

use bvh_convert::raster_geometry::{decode_resource, ResourceKind};
use container_rpf9::{ResourceEntry, SingleResourceCodec, Toc};
use miniz_oxide::inflate::stream::{inflate, InflateState};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use std::{collections::BTreeSet, fs, io, path::PathBuf};

fn unpack(
    file: &mut fs::File,
    entry: ResourceEntry,
    base: u64,
    codec: SingleResourceCodec,
) -> Vec<u8> {
    let raw = entry
        .read(file, base, file.metadata().unwrap().len() - base, 4 << 20)
        .unwrap();
    entry
        .unpack_single(&raw, codec, 4 << 20, |src, len| {
            let mut out = vec![0; len + 1];
            let mut state = InflateState::new_boxed(DataFormat::Raw);
            let r = inflate(&mut state, src, &mut out, MZFlush::Finish);
            if r.status != Ok(MZStatus::StreamEnd) || r.bytes_written != len {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "raw deflate length or end",
                ));
            }
            out.truncate(len);
            Ok((out, r.bytes_consumed))
        })
        .unwrap()
}

#[test]
#[ignore = "requires local retail packs and decrypted TOC headers; see handoff-bvh4-prims.md"]
fn retail_primitive_ids_against_meshlet_ordinals() {
    let packs = PathBuf::from(std::env::var_os("SKYLINE_RASTER_PACK_ROOT").unwrap());
    let tocs = PathBuf::from(std::env::var_os("SKYLINE_RASTER_TOC_DIR").unwrap());
    let open = |name| fs::File::open(packs.join(name).join(format!("{name}_concat.rpf"))).unwrap();
    let mut raster = open("shared_minigame000");
    let mut baked = open("shared_minigame000_bvh4");
    let r = fs::read(tocs.join("child-29.toc")).unwrap();
    let b = fs::read(tocs.join("bvh-child-1.toc")).unwrap();
    let (r, b) = (Toc::parse(&r).unwrap(), Toc::parse(&b).unwrap());
    let rows = [
        ("quad", 7, 6, 0x05356ac4c67f3d5c, 2),
        ("m00", 279, 140, 0xd0555d67ab96d648, 10008),
        ("m01", 96, 51, 0x4acb2e24dcafb31e, 4588),
        ("m02", 165, 80, 0x8120a79454be2347, 19089),
        ("m03", 28, 15, 0x1409454883b37ebf, 13291),
        ("m04", 250, 124, 0xbbf4cbfc1aaa4c63, 13718),
        ("m05", 31, 20, 0x170bfe7e23b91719, 4172),
        ("m06", 242, 120, 0xb96d637d28261d0e, 3894),
        ("m07", 54, 34, 0x2a854cb2d189813a, 3024),
        ("m09", 309, 155, 0xe984b6ea0bbb2f3e, 6296),
        ("m10", 151, 76, 0x73c61654a34e17d3, 2472),
    ];
    println!("sample T raster distinct nondegenerate B bit0 max oob repeat missed oob_half repeat_half missed_half nonzero_398 precedes_tail");
    for (name, rr, br, key, expected) in rows {
        assert_eq!(r.name(rr), Some(key));
        assert_eq!(b.name(br), Some(key));
        let re = r.resource(rr).unwrap();
        let be = b.resource(br).unwrap();
        let rd = unpack(&mut raster, re, 0x18b433d0, SingleResourceCodec::Stored);
        let bd = unpack(&mut baked, be, 0x20000, SingleResourceCodec::RawDeflate);
        let meshes =
            decode_resource(&rd, re.virtual_len() as usize, ResourceKind::Drawable).unwrap();
        let flat: Vec<_> = meshes
            .iter()
            .enumerate()
            .flat_map(|(g, entry)| entry.mesh.triangles.iter().copied().map(move |t| (g, t)))
            .collect();
        assert_eq!(flat.len(), expected, "{name}");
        let d = &bd[be.virtual_len() as usize..];
        assert_eq!(&d[..8], b"PSR_BVHL");
        let w = |off| u32::from_le_bytes(d[off..off + 4].try_into().unwrap()) as usize;
        let (end, ca, cb, t) = (w(0x28), w(0x68), w(0x7c), w(0x90) + w(0x94));
        let tail = end - 8 * (ca + cb);
        let entries: Vec<_> = ((end - cb * 8)..end)
            .step_by(8)
            .map(|p| (w(p), w(p + 4)))
            .collect();
        let bit0 = entries.iter().filter(|(_, y)| y & 1 != 0).count();
        let id398 = entries
            .iter()
            .filter(|(x, y)| x & 7 != 7 && y >> 2 != 0)
            .count();
        let candidate = |shift| {
            let mut ids = BTreeSet::new();
            let (mut oob, mut repeat) = (0, 0);
            for &(x, y) in &entries {
                if y & 1 == 0 {
                    continue;
                }
                let i: usize = x >> shift;
                if flat.get(i).is_none() {
                    oob += 1;
                } else if !ids.insert(i) {
                    repeat += 1;
                }
            }
            (oob, repeat, flat.len() - ids.len())
        };
        let direct = candidate(0);
        let half = candidate(1);
        let max = entries.iter().map(|(x, _)| x).max().unwrap();
        let mut preceding = tail;
        while preceding > 0x100 && w(preceding - 4) < 4 {
            preceding -= 8;
        }
        let unique: BTreeSet<_> = flat
            .iter()
            .map(|&(g, mut v)| {
                v.sort_unstable();
                (g, v)
            })
            .collect();
        let nondegenerate = flat
            .iter()
            .filter(|(_, [a, b, c])| a != b && a != c && b != c)
            .count();
        println!(
            "{name} {t} {} {} {nondegenerate} {cb} {bit0} {max} {} {} {} {} {} {} {id398} {}",
            flat.len(),
            unique.len(),
            direct.0,
            direct.1,
            direct.2,
            half.0,
            half.1,
            half.2,
            (tail - preceding) / 8
        );
        let list = bvh_convert::bvh4_prims::decode(d).unwrap();
        let mut ids = vec![BTreeSet::new(); w(0x6c)];
        let mut attrs = std::collections::BTreeMap::new();
        let mut variant = BTreeSet::new();
        for r in list.references.iter().flatten() {
            ids[r.geometry as usize].insert(r.primitive_id);
            let k = (r.geometry, r.primitive_id);
            if let Some(old) = attrs.insert(k, r.attributes) {
                assert_eq!(old & 1, r.attributes & 1, "{name}: opacity aliases");
                if old != r.attributes {
                    variant.insert(k);
                }
            }
        }
        let raster_counts: Vec<_> = meshes.iter().map(|m| m.mesh.triangles.len()).collect();
        let baked_counts: Vec<_> = ids.iter().map(BTreeSet::len).collect();
        for (i, domain) in ids.iter().enumerate() {
            assert!(
                domain.iter().copied().eq(0..baked_counts[i] as u32),
                "{name}: hole in local geometry {i}"
            );
        }
        let slots = list
            .groups
            .iter()
            .flat_map(|g| g.primitive_ids.into_iter().flatten())
            .count();
        let refs = list.references.iter().flatten().count();
        assert_eq!(
            slots,
            baked_counts.iter().sum::<usize>(),
            "{name}: duplicate leaf slot identity"
        );
        println!(
            "{name} NEW {refs} {slots} {} {} baked {baked_counts:?} raster {raster_counts:?}",
            refs - slots,
            variant.len()
        );
        let mut candidates = Vec::new();
        for (g, &n) in baked_counts.iter().enumerate() {
            let mut found = Vec::new();
            for (j, mesh) in meshes.iter().map(|m| &m.mesh).enumerate() {
                if mesh.triangles.len() != n {
                    continue;
                }
                let mut max_points = 0;
                let mut violations = 0;
                for group in list.groups.iter().filter(|x| x.geometry as usize == g) {
                    let points: BTreeSet<_> = group
                        .primitive_ids
                        .iter()
                        .flatten()
                        .flat_map(|&id| mesh.triangles[id as usize])
                        .map(|vx| mesh.positions[vx as usize].map(f32::to_bits))
                        .collect();
                    max_points = max_points.max(points.len());
                    violations += usize::from(points.len() > 5);
                }
                found.push((j, violations, max_points));
            }
            candidates.push(found);
        }
        // Count all one-to-one assignments, not just the first match; equal-sized
        // geometry rows can be genuinely ambiguous in this offline comparison.
        fn assignments(rows: &[Vec<(usize, usize, usize)>], used: u32) -> usize {
            match rows.split_first() {
                None => 1,
                Some((row, rest)) => row
                    .iter()
                    .filter(|&&(g, bad, _)| bad == 0 && (used & (1 << g)) == 0)
                    .map(|&(g, _, _)| assignments(rest, used | (1 << g)))
                    .sum(),
            }
        }
        let (solution_count, omissions, aliases, differing_bit31) = match name {
            "quad" => (1, 0, 0, 0),
            "m00" => (1, 0, 2858, 1254),
            "m01" => (1, 42, 662, 285),
            "m02" => (1, 348, 8784, 3684),
            "m03" => (1, 117, 4168, 1756),
            "m04" => (1, 523, 3142, 1298),
            "m05" => (1, 116, 1567, 603),
            "m06" => (6, 2, 1613, 436),
            "m07" => (1, 0, 794, 306),
            "m09" => (1, 0, 560, 237),
            "m10" => (2, 0, 789, 326),
            _ => unreachable!(),
        };
        assert_eq!(
            assignments(&candidates, 0),
            solution_count,
            "{name}: raster matches"
        );
        assert_eq!(
            (flat.len() - slots, refs - slots, variant.len()),
            (omissions, aliases, differing_bit31),
            "{name}"
        );
        assert_eq!(refs, list.references.len(), "{name}: unexpected sentinel");
        assert!(list.references.last().unwrap().unwrap().bit31(), "{name}");
        let selected: Vec<_> = candidates
            .iter()
            .map(|row| {
                row.iter()
                    .filter(|(_, bad, _)| *bad == 0)
                    .map(|x| x.0)
                    .collect::<Vec<_>>()
            })
            .collect();
        println!("{name} raster candidates {selected:?}; assignments={solution_count}, omitted={omissions}");
        assert_eq!(id398, 0, "{name}");
        assert!(direct.0 != 0 && direct.2 != 0, "{name}");
        if name != "quad" {
            assert!(direct.1 != 0 && half.1 != 0 && half.2 != 0, "{name}");
            assert!(preceding < tail, "{name}");
        } else {
            assert_eq!(half, (0, 0, 0)); // two examples cannot prove this transform
        }
    }
}
