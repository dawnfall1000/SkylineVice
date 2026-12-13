//! Offline mesh and pixel probes for the tessellated four-layer passes.
//! The pinned opcode sites exercise the hardware format overrides only.
//! This does not claim a material, descriptor bank or mesh producer.
use super::{EffectReadiness, EnabledShaderFeatures, PassStages, mesh_draw, mounted_models};
use crate::native_geometry::terrain_pair::{self, PAIRS, Pair};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::io::Write;
use std::process::{Command, Stdio};
use sv_shader::{Stage, harness::spvcheck};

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
    ensure!(
        terrain_pair::by_pass(pair.effect, ordinal) == Some(pair)
            && terrain_pair::by_stages(&ms, &ps) == Some(pair),
        "direct terrain contract mismatch"
    );
    let mut stale = ps.clone();
    stale.code = &[];
    ensure!(
        terrain_pair::by_stages(&ms, &stale).is_none(),
        "accepted stale PS"
    );
    let mut stale = ms.clone();
    stale.code = &[];
    ensure!(
        terrain_pair::by_stages(&stale, &ps).is_none(),
        "accepted stale mesh"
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
    // Exercise the runtime path, including the paired varying link when needed.
    let direct = mesh_draw::lower_mesh_variant(
        db,
        &pass.stages,
        EnabledShaderFeatures::default(),
        mesh_draw::Selection::Direct,
    )?;
    let [mesh, fragment] = direct.stages.as_slice() else {
        anyhow::bail!("expected exactly two direct terrain stages");
    };
    ensure!(
        mesh.flags == vk::ShaderStageFlags::MESH_EXT
            && mesh.lowered.stage == Stage::Mesh
            && mesh.lowered.key == ms.key
            && fragment.flags == vk::ShaderStageFlags::FRAGMENT
            && fragment.lowered.stage == Stage::Pixel
            && fragment.lowered.key == ps.key,
        "unexpected direct terrain stages"
    );
    let code = &fragment.lowered.spirv;
    if pixel.ordinal == 5116 {
        ensure!(
            has_explicit_grad(code),
            "PS5116 missing OpImageSampleExplicitLod Grad"
        );
    }
    validate(code)?;
    // No model-list specialization. These programs consume the setup
    // table directly and reserve the grid of 96 records below byte 3600h.
    ensure!(
        direct.required_zero_user_bits.is_empty(),
        "unexpected specialization"
    );
    let mesh = &mesh.lowered;
    if matches!((ms.key.ordinal, ps.key.ordinal), (5142, 5116) | (5160, 5138)) {
        for offset in [0x1a0, 0x1160] {
            let path = sv_shader::ResourcePath::user(2, offset);
            let mut matching = mesh.descriptors.iter().filter(|d| d.source == path);
            let d = matching.next().with_context(|| format!("missing {}", path.key()))?;
            ensure!(
                matching.next().is_none()
                    && !d.writable
                    && d.detail == sv_shader::BindingDetail::Single
                    && d.kind == (sv_shader::DescKind::TexelBuffer {
                        storage: false,
                        comp: sv_shader::Comp::Uint,
                    }),
                "expected one read-only UINT descriptor at {}, got {d:?}", path.key()
            );
        }
    }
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
        "{passed}/9 direct terrain passes lowered\n{}",
        errors.join("\n")
    );
    Ok(())
}
