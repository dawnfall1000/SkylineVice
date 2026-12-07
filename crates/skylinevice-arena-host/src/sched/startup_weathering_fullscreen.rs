//! Shader-only lowering for the vertex stage shared by Weathering #1 and #2.
//! The fragment stages and their attachment/storage bindings are separate.

use crate::startup_callback_render::{INPUT, OUTPUT, Op, Spirv};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use skylinevice_color_picker::fnv1a64;

pub(super) fn lower(readiness: &EffectReadiness) -> Result<Vec<u32>> {
    let effect = readiness
        .effect("weathering")
        .context("missing weathering effect")?;
    let technique = readiness
        .technique(effect, "Weathering")
        .context("missing Weathering technique")?;
    let id = StageId {
        family: 0,
        ordinal: 303,
    };
    for (variation, pixel) in [(1, 6976), (2, 6977)] {
        let pass = effect
            .pass(technique.ordinal, variation)
            .context("missing Weathering auxiliary pass")?;
        let fragment = StageId {
            family: 1,
            ordinal: pixel,
        };
        ensure!(
            matches!(&pass.stages, PassStages::Graphics { vertex, fragment: Some(fs), interpolants }
                        if *vertex == id && *fs == fragment && interpolants.is_empty()),
            "Weathering auxiliary graphics stage link changed"
        );
    }
    let stage = readiness
        .stage(id)
        .context("missing Weathering VS_Common stage")?;
    let program = stage
        .program
        .as_ref()
        .context("missing Weathering VS_Common payload")?;
    let bytes = readiness.catalog().bytes();
    ensure!(
        stage.key == 0xe355_1e90_bc49_58a3
            && fnv1a64(&bytes[program.header.clone()]) == 0x98d2_c7d4_fae7_ef3c
            && fnv1a64(&bytes[program.code.clone()]) == 0x8ca2_237a_c3cf_1ab1,
        "Weathering VS_Common payload changed"
    );
    Ok(emit())
}

/// Stock VS_Common 0x40..0x74, after the hardware's primitive export:
/// x = 2 * (vertexId & 2) - 1; y = 1 - 2 * ((vertexId << 1) & 2).
/// Native consumer: ordinary triangle list, 3 vertices, firstVertex=0.
/// No resources, attributes, varyings, or subgroup assumptions.
fn emit() -> Vec<u32> {
    let mut spv = Spirv::default();
    let int = spv.global(Op::TypeInt, &[32, 1]);
    let boolean = spv.global(Op::TypeBool, &[]);
    let float = spv.global(Op::TypeFloat, &[32]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let vertex = spv.variable(int, INPUT);
    spv.decorate(&[vertex, 11, 42]); // BuiltIn VertexIndex
    let position = spv.variable(vec4, OUTPUT);
    spv.decorate(&[position, 11, 0]); // BuiltIn Position
    let izero = spv.constant(int, 0);
    let ione = spv.constant(int, 1);
    let itwo = spv.constant(int, 2);
    let zero = spv.constant(float, 0);
    let one = spv.constant(float, 1.0_f32.to_bits());
    let neg_one = spv.constant(float, (-1.0_f32).to_bits());
    let three = spv.constant(float, 3.0_f32.to_bits());
    let neg_three = spv.constant(float, (-3.0_f32).to_bits());
    let main = spv.begin_main();
    let index = spv.value(Op::Load, int, &[vertex]);
    let bit_x = spv.value(Op::BitwiseAnd, int, &[index, itwo]);
    let bit_y = spv.value(Op::BitwiseAnd, int, &[index, ione]);
    // Use unsigned comparisons on uint operands (all inputs here are 0, 1 or 2).
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let uzero = spv.value(Op::Bitcast, uint, &[izero]);
    let ux = spv.value(Op::Bitcast, uint, &[bit_x]);
    let uy = spv.value(Op::Bitcast, uint, &[bit_y]);
    let right = spv.value(Op::ULessThan, boolean, &[uzero, ux]);
    let down = spv.value(Op::ULessThan, boolean, &[uzero, uy]);
    let x = spv.value(Op::Select, float, &[right, three, neg_one]);
    let y = spv.value(Op::Select, float, &[down, neg_three, one]);
    let clip = spv.value(Op::CompositeConstruct, vec4, &[x, y, zero, one]);
    spv.store(position, clip);
    spv.finish(main, false, &[vertex, position])
}
