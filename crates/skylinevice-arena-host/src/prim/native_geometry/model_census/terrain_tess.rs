//! Offline mesh and pixel probes for the tessellated four-layer passes.
//! The pinned opcode sites exercise the hardware format overrides only.
//! This does not claim a material, descriptor bank or mesh producer.
use super::{EffectReadiness, PassStages, mounted_models};
use anyhow::{Context, Result, ensure};
use std::io::Write;
use std::process::{Command, Stdio};
use sv_shader::{Options, harness::spvcheck, reflect::ReflectOptions};

struct Pair {
    effect: &'static str,
    passes: &'static [usize],
    mesh: (u32, u64),
    pixel: (u32, u64),
    sites: [u32; 3],
}

const PAIRS: [Pair; 6] = [
    Pair {
        effect: "standard_uber_4lyr_dfm_dm_hbb",
        passes: &[10, 12],
        mesh: (5122, 0x07be_3b3e_a738_d412),
        pixel: (5101, 0x1abb_31c2_750d_4b56),
        sites: [0x1e1c, 0x1f48, 0x360c],
    },
    Pair {
        effect: "standard_uber_4lyr_dfm_dm_hbb",
        passes: &[14],
        mesh: (5123, 0x738d_157e_bb04_24c4),
        pixel: (5102, 0x6201_2e04_1577_8b8c),
        sites: [0x1528, 0x164c, 0x2ac4],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[9, 11],
        mesh: (5142, 0xbd18_2169_8785_952d),
        pixel: (5116, 0x2ecd_c597_e75d_b897),
        sites: [0x202c, 0x215c, 0x3880],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[13],
        mesh: (5143, 0xcbdd_30a1_6777_2fd8),
        pixel: (5117, 0x3e4f_2702_c8ab_a29c),
        sites: [0x1860, 0x1984, 0x2e24],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[9, 11],
        mesh: (5160, 0x0507_21bf_170d_9cd4),
        pixel: (5138, 0xdecc_e8aa_89c1_c91a),
        sites: [0x1ec8, 0x1ff8, 0x36c4],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[13],
        mesh: (5161, 0x06f4_546c_b5b0_d2ba),
        pixel: (5139, 0x5002_1b4d_f592_fe81),
        sites: [0x15a8, 0x16d0, 0x2b2c],
    },
];

fn has_explicit_grad(code: &[u32]) -> bool {
    let mut pc = 5;
    while let Some(&first) = code.get(pc) {
        let count = (first >> 16) as usize;
        if count == 0 || count > code.len() - pc {
            return false;
        }
        // OpImageSampleExplicitLod has four operands before Image Operands.
        // Grad (0x4) requires both the dX and dY IDs after the mask.
        if first & 0xffff == 88 && count >= 8 && code[pc + 5] & 4 != 0 {
            return true;
        }
        pc += count;
    }
    false
}

fn probe(db: &EffectReadiness, pair: &Pair, ordinal: usize) -> Result<()> {
    let effect = db.effect(pair.effect).context("missing effect")?;
    let pass = effect.passes.get(ordinal).context("missing pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = &pass.stages
    else {
        anyhow::bail!("missing graphics pair");
    };
    ensure!(
        pass.ordinal == ordinal
            && (vertex.family, vertex.ordinal) == (0, pair.mesh.0)
            && (pixel.family, pixel.ordinal) == (1, pair.pixel.0),
        "unexpected pair {vertex:?} {pixel:?}"
    );
    let ms = sv_shader::fxdb::pass_stage_input(db, &pass.stages, *vertex)?;
    let ps = sv_shader::fxdb::pass_stage_input(db, &pass.stages, *pixel)?;
    let hashes = (sv_shader::fnv1a64(ms.code), sv_shader::fnv1a64(ps.code));
    ensure!(
        hashes == (pair.mesh.1, pair.pixel.1),
        "changed code hashes {hashes:x?}"
    );
    let program = sv_shader::decode(ps.code)?;
    let [a, b, store] = pair.sites;
    for (pc, opcode) in [(a, 0xf004_0108), (b, 0xf004_0108), (store, 0xf020_0108)] {
        let word = program.ins.iter().find(|i| i.pc == pc).map(|i| i.w[0]);
        ensure!(
            word == Some(opcode),
            "PC {pc:04x} expected {opcode:08x}, got {word:x?}"
        );
    }
    let mut options = ReflectOptions::default();
    options.runtime_uint_mip_loads.extend([a, b]);
    options.runtime_r32_stores.insert(store);
    let lowered = sv_shader::lower_with_reflection(&ps, &Options::default(), &options)?;
    let code = &lowered.spirv;
    if pixel.ordinal == 5116 {
        ensure!(
            has_explicit_grad(code),
            "PS5116 missing OpImageSampleExplicitLod Grad"
        );
    }
    validate(code)?;
    // No model-list specialization. These programs consume the setup
    // table directly and reserve the grid of 96 records below byte 3600h.
    let mesh = sv_shader::ngg::mesh_lower::lower_mesh_stage(&ms, &Options::default())?;
    ensure!(
        mesh.required_zero_user_bits.is_empty(),
        "unexpected specialization"
    );
    let mesh = mesh.lowered;
    ensure!(
        mesh.uses_lds_dwords == 3584 + 128 + 4 + 1,
        "unexpected mesh shared memory charge {}",
        mesh.uses_lds_dwords
    );
    validate(&mesh.spirv)
}

fn validate(code: &[u32]) -> Result<()> {
    let report = spvcheck::check_module(code);
    ensure!(report.ok(), "SPIR-V structure: {:?}", report.errors);
    if let Some(tool) = std::env::var_os("SV_DIRECT_SPIRV_VAL") {
        let mut child = Command::new(tool)
            .args(["--target-env", "vulkan1.3", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let sent = child
            .stdin
            .take()
            .context("missing validator stdin")?
            .write_all(&spvcheck::bytes_from_words(code));
        let result = child.wait_with_output()?;
        ensure!(
            result.status.success(),
            "spirv-val: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        );
        sent?;
    }
    Ok(())
}

#[test]
#[ignore = "requires local retail shader archive"]
fn mounted_model_family_tessellated_stages() -> Result<()> {
    let db = EffectReadiness::build(mounted_models()?, false)?;
    let mut passed = 0;
    let mut errors = Vec::new();
    for pair in &PAIRS {
        for &ordinal in pair.passes {
            match probe(&db, pair, ordinal) {
                Ok(()) => passed += 1,
                Err(e) => errors.push(format!(
                    "{} pass {ordinal} MS{} PS{}: {e:#}",
                    pair.effect, pair.mesh.0, pair.pixel.0
                )),
            }
        }
    }
    ensure!(
        passed == 9 && errors.is_empty(),
        "{passed}/9 terrain pixels passed\n{}",
        errors.join("\n")
    );
    Ok(())
}
