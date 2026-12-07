//! Paired pre-raster/fragment lowering when one PARAM is read both through
//! perspective interpolation and directly from P0. Keep the original varying
//! smooth; mirror the same export into a separate location read as Flat.
use crate::api::{Lowered, Options, Stage, StageInput};
use crate::ctx::Ctx;
use crate::decode::Enc;
use crate::io::{location, param};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mirror {
    pub location: u32,
    pub channels: u32,
}

pub(crate) type Mirrors = BTreeMap<u32, Mirror>;

pub const MIXED_VARYING_REFUSAL: &str =
    "attribute is read both flat (P0) and interpolated; lower the matched VS/PS pair";

pub(crate) fn mirror(cx: &Ctx<'_>, semantic: u32) -> Option<Mirror> {
    cx.scratch
        .get("flat_varying_mirrors")?
        .downcast_ref::<Mirrors>()?
        .get(&semantic)
        .copied()
}

fn plan(vertex: &StageInput<'_>, pixel: &StageInput<'_>) -> Result<Mirrors> {
    ensure!(
        vertex.stage == Stage::Vertex && pixel.stage == Stage::Pixel,
        "expected a VS/PS pair"
    );
    let decoded = crate::driver::decode(pixel.code)?;
    let cfg = crate::cfg::build(&decoded)?;
    let mut flat = BTreeMap::new();
    let mut smooth = BTreeSet::new();
    for i in cfg
        .blocks
        .iter()
        .flat_map(|b| &decoded.ins[b.first..=b.last])
    {
        if i.enc != Enc::VINTRP {
            continue;
        }
        let p = param(i);
        let Some(&word) = pixel.inputs.get(p.attr) else {
            continue;
        };
        match i.name {
            "v_interp_mov_f32" if p.src == 2 => {
                *flat.entry(location(word)).or_insert(0) |= 1 << p.channel
            }
            "v_interp_p1_f32" | "v_interp_p2_f32" => {
                smooth.insert(location(word));
            }
            _ => {}
        }
    }
    let mut used: BTreeSet<_> = vertex
        .outputs
        .iter()
        .chain(&pixel.inputs)
        .copied()
        .map(location)
        .collect();
    let mut mirrors = Mirrors::new();
    for (semantic, channels) in flat.into_iter().filter(|(s, _)| smooth.contains(s)) {
        let mut producers = vertex
            .outputs
            .iter()
            .copied()
            .filter(|w| location(*w) == semantic);
        let producer = producers
            .next()
            .context("mixed varying has no output in the paired VS")?;
        ensure!(
            producers.next().is_none() && producer >> 16 == 0,
            "mixed varying has ambiguous/flagged VS outputs"
        );
        ensure!(
            pixel
                .interpolants
                .iter()
                .filter(|(ps, _)| location(*ps) == semantic)
                .all(|(_, vs)| *vs == Some(producer)),
            "mixed varying does not link to the same paired VS export"
        );
        // Stay inside the 16 vec4 locations guaranteed by Vulkan's fragment
        // input limit. Never reuse any location already claimed by either stage.
        let location = (0..16)
            .find(|l| !used.contains(l))
            .context("no free varying location for P0 mirror")?;
        used.insert(location);
        mirrors.insert(semantic, Mirror { location, channels });
    }
    Ok(mirrors)
}

/// Lower a matched graphics VS/PS pair from its actual pass metadata. Use both
/// returned modules together: the vertex variant may export extra varyings for
/// the pixel variant. P0 still requires the provoking vertex agreement recorded
/// in the fragment's `notes`.
pub fn lower_graphics_pair(
    vertex: &StageInput<'_>,
    pixel: &StageInput<'_>,
    vertex_opts: &Options,
    pixel_opts: &Options,
) -> Result<(Lowered, Lowered)> {
    let mirrors = plan(vertex, pixel).context("paired varying linkage")?;
    let vs = crate::driver::lower_linked(vertex, vertex_opts, &Default::default(), &mirrors)
        .context("paired vertex lowering")?;
    let ps = crate::driver::lower_linked(pixel, pixel_opts, &Default::default(), &mirrors)
        .context("paired pixel lowering")?;
    for (&semantic, m) in &mirrors {
        ensure!(
            vs.outputs
                .iter()
                .any(|o| o.builtin.is_none() && o.semantic == semantic && o.location == m.location),
            "paired vertex never exports the P0 mirror for semantic {semantic}"
        );
    }
    Ok((vs, ps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StageKey;

    #[test]
    fn mixed_semantic_reserves_a_distinct_location_for_p0() -> Result<()> {
        // Synthetic VINTRP: P1/P2 of attr0.x, MOV P0 of attr1.z.
        let vintrp = |op: u32, attr: u32, chan: u32, src: u32| {
            (0xc800_0000u32 | op << 16 | attr << 10 | chan << 8 | src).to_le_bytes()
        };
        let code = [
            vintrp(0, 0, 0, 0),
            vintrp(1, 0, 0, 1),
            vintrp(2, 1, 2, 2),
            0xbf81_0000u32.to_le_bytes(),
        ]
        .concat();
        let mut vs = StageInput::new(
            StageKey {
                family: 0,
                ordinal: 1,
            },
            Stage::Vertex,
            &[],
        );
        let mut ps = StageInput::new(
            StageKey {
                family: 1,
                ordinal: 1,
            },
            Stage::Pixel,
            &code,
        );
        vs.outputs = vec![0, 0x101]; // locations 0 and 1 already allocated
        ps.inputs = vec![0, 0x0040_0000]; // both read semantic 0, the second is flat
        ps.interpolants = vec![(0, Some(0)), (0x0040_0000, Some(0))];
        let m = plan(&vs, &ps)?[&0];
        assert_eq!((m.location, m.channels), (2, 1 << 2));
        ps.interpolants[1].1 = Some(0x101);
        assert!(plan(&vs, &ps).is_err());
        Ok(())
    }
}
