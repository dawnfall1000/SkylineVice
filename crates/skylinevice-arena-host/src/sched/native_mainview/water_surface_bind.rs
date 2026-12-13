//! ShallowWaterSim side records 35..37. Semantic cells are initialized at
//! 0299A326..0299A4CC and bound by the scene update at 0615C89D..0615CCD8.
use anyhow::{Context, Result, bail, ensure};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, ResourcePath, Stage};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Input {
    WaveConstants,
    SimConstants,
    Buffer(u32),
    Sampled(u32),
    Storage(u32),
    StaticSampler,
}

fn indirect(byte: u32) -> ResourcePath {
    ResourcePath {
        user_sgpr: 0,
        chain: vec![(byte, false)],
        byte: 0,
        dynamic: false,
    }
}

pub(super) fn inputs(variation: u32, shader: &Lowered) -> Result<Vec<Input>> {
    use Input::*;
    let direct = |byte| ResourcePath::user(0, byte);
    let mut fields = match variation {
        41 => vec![
            (indirect(0xe8), WaveConstants),
            (indirect(0xe0), SimConstants),
            (direct(0x30), Buffer(0x0B17_7640)),
            (direct(0x20), Buffer(0x0B17_7648)),
            (direct(0x10), Buffer(0x0B17_7644)),
            (direct(0x60), Sampled(0x0B17_761C)),
            (direct(0x40), Sampled(0x0B17_761E)),
            (direct(0x80), Sampled(0x0B17_7606)),
            (direct(0xa0), Sampled(0x0B17_761A)),
            (direct(0xc0), Storage(0x0B17_7622)),
            (
                ResourcePath {
                    user_sgpr: u16::MAX,
                    ..indirect(u32::MAX)
                },
                StaticSampler,
            ),
        ],
        42 => vec![
            (indirect(0x68), WaveConstants),
            (indirect(0x60), SimConstants),
            (direct(0x20), Sampled(0x0B17_761C)),
            (direct(0), Sampled(0x0B17_761E)),
            (direct(0x40), Storage(0x0B17_7622)),
        ],
        43 => vec![
            (indirect(0x48), WaveConstants),
            (direct(0), Sampled(0x0B17_761C)),
            (direct(0x20), Storage(0x0B17_7622)),
        ],
        _ => bail!("invalid surface wave variation {variation}"),
    };
    let ordinal = 1432 + (variation - 41);
    ensure!(
        shader.stage == Stage::Compute
            && (shader.key.family, shader.key.ordinal) == (5, ordinal)
            && shader.workgroup == Some([16, 16, 1]),
        "surface wave CS{ordinal} unexpected {:?} {:?} group {:?}",
        shader.stage,
        shader.key,
        shader.workgroup
    );
    ensure!(
        shader.descriptors.len() == fields.len(),
        "surface wave CS{ordinal} expected {} descriptors, got {}",
        fields.len(),
        shader.descriptors.len()
    );
    // Reflection order follows shader use. Consume each path exactly once,
    // retaining that order for the Vulkan binding array.
    let mut result = Vec::with_capacity(fields.len());
    for (binding, d) in shader.descriptors.iter().enumerate() {
        let index = fields
            .iter()
            .position(|(source, _)| *source == d.source)
            .with_context(|| {
                format!(
                    "surface wave CS{ordinal} unknown or repeated {}",
                    d.source.key()
                )
            })?;
        let (_, input) = fields.swap_remove(index);
        let kind = match input {
            WaveConstants | SimConstants | Buffer(_) => DescKind::StorageBuffer,
            Sampled(cell) => DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: cell == 0x0B17_761A,
                ms: false,
                comp: if cell == 0x0B17_7606 { Comp::Uint } else { Comp::Float },
            },
            Storage(_) => DescKind::StorageImage {
                dim: ImageDim::D2,
                arrayed: false,
                comp: Comp::Float,
            },
            StaticSampler => DescKind::Sampler {
                static_words: Some([0, 16773120, 105906176, 0]),
            },
        };
        ensure!(
            d.set == 0
                && d.binding as usize == binding
                && d.detail == BindingDetail::Single
                && d.kind == kind
                && d.writable == matches!(input, Storage(_)),
            "surface wave CS{ordinal} {input:?} descriptor mismatch {d:?}"
        );
        result.push(input);
    }
    Ok(result)
}
