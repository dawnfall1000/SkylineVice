use crate::builder::{cap, execution_mode, op};
use crate::{Options, Stage, StageInput, StageKey};

fn instructions(mut words: &[u32]) -> impl Iterator<Item = (u16, &[u32])> {
    words = &words[5..];
    std::iter::from_fn(move || {
        let header = *words.first()?;
        let (inst, rest) = words.split_at((header >> 16) as usize);
        words = rest;
        Some((header as u16, &inst[1..]))
    })
}

fn is_ftz(opcode: u16, operands: &[u32]) -> bool {
    matches!(
        (opcode, operands),
        (op::CAPABILITY, [cap::DENORM_FLUSH_TO_ZERO])
            | (op::EXEC_MODE, [_, execution_mode::DENORM_FLUSH_TO_ZERO, 32])
    )
}

fn ftz_declarations(words: &[u32]) -> usize {
    instructions(words)
        .filter(|&(op, args)| is_ftz(op, args))
        .count()
}

fn assert_only_ftz_removed(stock: &[u32], variant: &[u32]) {
    assert_eq!(ftz_declarations(stock), 2);
    assert_eq!(ftz_declarations(variant), 0);
    assert_eq!(stock[..5], variant[..5]);
    assert!(
        instructions(stock)
            .filter(|&(op, args)| !is_ftz(op, args))
            .eq(instructions(variant))
    );
}

#[test]
fn tiled_ftz_reachable_float_needs_controls_but_unreachable_float_does_not() {
    // v_add_f32 v0, 0x00000001, v0 ; s_endpgm
    let float_words = [0x0600_00ffu32, 1, 0xbf81_0000];
    let float = float_words.map(u32::to_le_bytes).concat();
    let opts = Options::default();
    let mut input = StageInput::new(
        StageKey {
            family: 5,
            ordinal: 278,
        },
        Stage::Compute,
        &float,
    );
    input.compute = Some(crate::ComputeIn {
        workgroup: [64, 1, 1],
        workitem_id_components: 1,
        ..Default::default()
    });
    let lowered = crate::lower(&input, &opts).unwrap();
    assert!(instructions(&lowered.spirv).any(|(op, _)| op == op::F_ADD));
    assert_eq!(ftz_declarations(&lowered.spirv), 2);
    assert!(
        lowered
            .notes
            .iter()
            .any(|note| note.contains("retaining fp32 FTZ"))
    );

    // s_branch +2 jumps over both dwords of v_add_f32 to s_endpgm.
    let dead_words = [
        0xbf82_0002u32,
        float_words[0],
        float_words[1],
        float_words[2],
    ];
    let dead = dead_words.map(u32::to_le_bytes).concat();
    input.code = &dead;
    let lowered = crate::lower(&input, &opts).unwrap();
    input.key.ordinal = 279;
    let stock = crate::lower(&input, &opts).unwrap();
    assert_only_ftz_removed(&stock.spirv, &lowered.spirv);
}

#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
#[test]
#[ignore = "uses local extracted retail sgaProg; see r59 handoff"]
fn tiled_ftz_dump_local_spirv() -> anyhow::Result<()> {
    use crate::harness::{sga::Sga, spvcheck::bytes_from_words};
    use crate::reflect::ReflectOptions;
    use crate::{Comp, DescKind, ResourcePath};
    use std::{fs, path::PathBuf};

    let input_dir = PathBuf::from(std::env::var_os("SV_TILED_SGA_DIR").expect("SV_TILED_SGA_DIR"));
    let output_dir = PathBuf::from(std::env::var_os("SV_TILED_SPV_DIR").expect("SV_TILED_SPV_DIR"));
    fs::create_dir_all(&output_dir)?;
    let opts = Options::default();
    let cases = [
        (
            277,
            "42c489d61abbd6e9",
            0x7920_188f_6084_5bd3,
            &[
                (0x00, "v_lshl_add_u32"),
                (0x08, "v_mov_b32"),
                (0x0c, "s_load_dwordx8"),
                (0x14, "s_load_dwordx4"),
                (0x1c, "s_waitcnt"),
                (0x20, "buffer_store_format_x"),
                (0x28, "buffer_store_format_x"),
                (0x30, "buffer_store_format_x"),
                (0x38, "s_endpgm"),
            ][..],
        ),
        (
            278,
            "e8ff34e145bf156d",
            0x27c4_f680_f292_af8e,
            &[
                (0x00, "v_lshl_add_u32"),
                (0x08, "v_mov_b32"),
                (0x10, "v_mov_b32"),
                (0x14, "s_load_dwordx4"),
                (0x1c, "s_waitcnt"),
                (0x20, "buffer_store_dwordx2"),
                (0x28, "s_endpgm"),
            ][..],
        ),
    ];
    for (ordinal, stage_hash, code_hash, expected) in cases {
        let blob = fs::read(input_dir.join(format!("40000-5-{ordinal}-{stage_hash}.sga")))?;
        let sga = Sga::parse(&blob)?;
        assert_eq!(
            crate::fnv1a64(sga.code),
            code_hash,
            "local retail code identity"
        );
        let key = StageKey { family: 5, ordinal };
        let mut input = crate::fxdb::extracted_stage_input(key, sga.header, sga.code, None)?;
        let p = crate::decode(input.code)?;
        let cfg = crate::cfg::build(&p)?;
        assert!(
            cfg.blocks
                .iter()
                .flat_map(|b| &p.ins[b.first..=b.last])
                .map(|i| (i.pc, i.name))
                .eq(expected.iter().copied())
        );

        let mut hints = ReflectOptions::default();
        if ordinal == 277 {
            // Deliberately test the *wrong* offline default, even with no FP ALU.
            let default = crate::lower(&input, &opts)?;
            assert_eq!(ftz_declarations(&default.spirv), 2);
            assert!(default.notes.iter().any(|note| note.contains("opcode 25;")));
            // Match startup_deferred_tiled_vk::lower_pass_with_features.
            for offset in [0, 0x10, 0x20] {
                hints
                    .comp_hints
                    .insert(ResourcePath::user(0, offset).key(), Comp::Uint);
            }
        }
        let lowered = crate::lower_with_reflection(&input, &opts, &hints)?;
        assert_eq!(lowered.workgroup, Some([64, 1, 1]));
        let kinds: Vec<_> = lowered
            .descriptors
            .iter()
            .map(|d| (&d.kind, &d.source, d.writable))
            .collect();
        if ordinal == 277 {
            let kind = DescKind::TexelBuffer {
                storage: true,
                comp: Comp::Uint,
            };
            assert_eq!(
                kinds,
                vec![
                    (&kind, &ResourcePath::user(0, 0), true),
                    (&kind, &ResourcePath::user(0, 0x10), true),
                    (&kind, &ResourcePath::user(0, 0x20), true)
                ]
            );
            assert_eq!(
                instructions(&lowered.spirv)
                    .filter(|(op, _)| *op == op::IMAGE_WRITE)
                    .count(),
                3
            );
        } else {
            assert_eq!(
                kinds,
                vec![(&DescKind::StorageBuffer, &ResourcePath::user(0, 0), true)]
            );
        }
        // Force the unmodified assembly policy on the same reflected inputs.
        input.key.ordinal = 279;
        let stock = crate::lower_with_reflection(&input, &opts, &hints)?;
        assert_only_ftz_removed(&stock.spirv, &lowered.spirv);
        fs::write(
            output_dir.join(format!("{key}.spv")),
            bytes_from_words(&lowered.spirv),
        )?;
        println!(
            "{key}: exact reachable ISA and reflected descriptor types checked; only FTZ mode/capability differ"
        );
    }
    Ok(())
}
