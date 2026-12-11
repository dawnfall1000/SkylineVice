//! CPU-only real-source lowering receipt tool. Does not execute a shader or regression tests.
#[cfg(not(all(feature = "fxdb", windows, target_arch = "x86_64")))]
fn main() {
    eprintln!("requires Windows x86_64 and --features fxdb");
    std::process::exit(2);
}
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use std::{fs, io::Write, path::PathBuf, sync::Arc};
    use sv_shader::temporal::*;
    let mut args = std::env::args().skip(1);
    let source = PathBuf::from(args.next().context("SGA directory")?);
    let out = PathBuf::from(args.next().context("output directory")?);
    fs::create_dir_all(&out)?;
    let mut receipt = fs::File::create(out.join("variants.tsv"))?;
    writeln!(
        receipt,
        "ordinal\tbits\tvariant\tsource_sha\tmetadata_sha\ttransform_sha\tmodule_sha\tmanifest_sha\tcache_sha\tstorage\tdescriptors\twave32\tworkgroup"
    )?;
    let mut required = fs::File::create(out.join("required.tsv"))?;
    writeln!(
        required,
        "ordinal\tbits\tset\tbinding\tsource\tkind\tloads\tqueries\treads\twrites\tbuffer_reads\tbuffer_writes\tformat\temitted_image_format\teffective_view\trole"
    )?;
    let mut reloc = fs::File::create(out.join("relocation.tsv"))?;
    writeln!(
        reloc,
        "ordinal\tbits\toriginal_pc\tnative_pc\toriginal_target\tnative_target\tblack_x\ttaken_decision\tmnemonic\tunchanged_bytes"
    )?;
    let mut remaps = fs::File::create(out.join("remap.tsv"))?;
    writeln!(
        remaps,
        "ordinal\tbits\tsource\toriginal_set\toriginal_binding\tnative_set\tnative_binding"
    )?;
    let mut accesses = fs::File::create(out.join("accesses.tsv"))?;
    writeln!(accesses, "ordinal\tbits\tword\topcode\tset\tbinding")?;
    for (ordinal, key, relative, effect) in [
        (2640, "75ecb14bdf0d8f10", 0, "TAA2"),
        (2646, "059d7e7f08b83d32", 0, "TAA2U"),
        (2641, "45ddedddccb53749", 1, "TAA2"),
        (2642, "89ea2e65da829983", 2, "TAA2"),
        (2644, "7266706cd550f665", 6, "TAA2"),
        (2645, "da4a429c9e924503", 8, "TAA2"),
    ] {
        let blob = fs::read(source.join(format!("40000-5-{ordinal}-{key}.sga")))?;
        let sga = sv_shader::harness::sga::Sga::parse(&blob)?;
        let input = sv_shader::fxdb::extracted_stage_input(
            sv_shader::StageKey { family: 5, ordinal },
            sga.header,
            sga.code,
            None,
        )?;
        println!(
            "metadata\t{ordinal}\t{}\t{:?}",
            metadata_sha256(&input),
            input.compute
        );
        // Offline-only retained source blob. Production passes its real mounted readiness owner.
        let readiness = Arc::new(MountedTemporalLease::new(
            MountedTemporalReadiness {
                archive: "reference catalogue at 0x40000, NOT live 1.002".into(),
                member: "selected local SGA".into(),
                effect: effect.into(),
                technique: 0x688111f6,
                relative_recipe: relative,
                mount_generation: 1,
                readiness_publication: 1,
                stage_metadata_sha256: metadata_sha256(&input),
            },
            Arc::new(blob.clone()),
        ));
        let device = DeviceIdentity {
            epoch: 1,
            enabled_features_sha256: "0".repeat(64),
        };
        let mut variants = std::collections::BTreeSet::new();
        for bits in 0u8..if relative == 0 { 32 } else { 1 } {
            let mut a = [0u8; 208];
            // Deliberately nonboolean raw values, including A60's still-live numeric value.
            for (mask, offset, value) in [
                (1, 0x68, 3u32),
                (2, 0xa4, 7),
                (4, 0x48, 9),
                (8, 0x60, 11),
                (16, 0x64, 13),
            ] {
                if bits & mask != 0 {
                    a[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            let variant = TemporalVariant::from_a(&a)?;
            if !variants.insert(format!("{variant:?}")) {
                continue;
            }
            let program = adapt(
                &input,
                readiness.clone(),
                (relative == 0).then_some(&a),
                &Default::default(),
                &device,
            )
            .with_context(|| format!("CS{ordinal} bits={bits}"))?;
            let packed = if !variant.entity_enabled {
                PackedHistoryBinding::Unused
            } else if variant.packed_history_black {
                PackedHistoryBinding::ExistingFloatBlack
            } else {
                PackedHistoryBinding::RealUintPair
            };
            if relative == 0 {
                program.verify_bound_a(&a, &TemporalBindingPublication::new(1, &a, packed)?)?;
            }
            let l = program.lowered();
            let id = program.identity();
            program.verify_context(&readiness, &device)?;
            ensure!(
                sv_shader::harness::spvcheck::check_module(&l.spirv).ok(),
                "structural module failure"
            );
            fs::write(
                out.join(format!("cs{ordinal}-{bits:02x}.spv")),
                sv_shader::harness::spvcheck::bytes_from_words(&l.spirv),
            )?;
            writeln!(
                receipt,
                "{ordinal}\t{bits}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}",
                program.variant(),
                id.source_sha256,
                id.metadata_sha256,
                id.transformed_sha256,
                id.module_sha256,
                id.manifest_sha256,
                id.cache_sha256,
                l.descriptors
                    .iter()
                    .filter(|d| matches!(d.kind, sv_shader::DescKind::StorageImage { .. }))
                    .count(),
                l.descriptors.len(),
                input.wave32,
                l.workgroup
            )?;
            for r in program.required_bindings() {
                let a = &r.access;
                writeln!(
                    required,
                    "{ordinal}\t{bits}\t{}\t{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{:?}\t{}",
                    r.descriptor.set,
                    r.descriptor.binding,
                    r.descriptor.source.key(),
                    r.descriptor.kind,
                    a.descriptor_loads,
                    a.queries,
                    a.texel_reads,
                    a.writes,
                    a.buffer_reads,
                    a.buffer_writes,
                    r.format_proof.as_ref().and_then(|p| p.storage_format),
                    r.format_proof
                        .as_ref()
                        .map(|p| p.emitted_image_format)
                        .unwrap_or(0),
                    r.format_proof.as_ref().map(|p| &p.effective_view),
                    r.format_proof
                        .as_ref()
                        .map(|p| p.role)
                        .unwrap_or("buffer/sampler")
                )?;
            }
            for r in program.pc_relocations() {
                writeln!(
                    reloc,
                    "{ordinal}\t{bits}\t{:x}\t{:x}\t{:x?}\t{:x?}\t{}\t{:?}\t{}\t{}",
                    r.original_pc,
                    r.specialized_pc,
                    r.original_branch_target,
                    r.specialized_branch_target,
                    r.black_x_substitution,
                    r.taken_decision,
                    r.original_mnemonic,
                    r.unchanged_bytes
                )?;
            }
            for r in program.original_to_native() {
                writeln!(
                    remaps,
                    "{ordinal}\t{bits}\t{}\t{}\t{}\t{}\t{}",
                    r.source.key(),
                    r.original_set,
                    r.original_binding,
                    r.native_set,
                    r.native_binding
                )?;
            }
            for r in program.accesses() {
                writeln!(
                    accesses,
                    "{ordinal}\t{bits}\t{}\t{}\t{}\t{}",
                    r.word_offset, r.opcode, r.set, r.binding
                )?;
            }
            println!("lowered\t{ordinal}\t{bits}\t{}", id.module_sha256);
        }
    }
    Ok(())
}
