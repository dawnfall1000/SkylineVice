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

#[derive(Clone, Default)]
pub(crate) struct Mirrors {
    pub flat: BTreeMap<u32, Mirror>,
    // Override only collisions. Independent lowering retains the original
    // semantic xor 8 rule and must still reject any occupied destination.
    pub half: BTreeMap<u32, u32>,
    pub packed: BTreeMap<u32, Packed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Packed {
    pub source_channel: u32,
    pub location: u32,
    pub channel: u32,
}

pub(crate) fn packed(cx: &Ctx<'_>, semantic: u32) -> Option<Packed> {
    cx.scratch.get("flat_varying_mirrors")?.downcast_ref::<Mirrors>()?.packed.get(&semantic).copied()
}

pub(crate) fn reserved_channels(cx: &Ctx<'_>, location: u32) -> u32 {
    let Some(plan) = cx.scratch.get("flat_varying_mirrors").and_then(|v| v.downcast_ref::<Mirrors>()) else {
        return 0;
    };
    plan.packed.values().filter(|p| p.location == location).fold(0, |mask, p| mask | (1 << p.channel))
}

#[derive(Default)]
struct Channels {
    p1: u32,
    p2: u32,
    flat: u32,
    other: bool,
}

/// Recover a whole vec4 by moving one smooth value out of a mixed PARAM.
/// Only ordinary, uniquely linked f32 exports can share a smooth varying.
/// Its original writer must leave every relocated channel untouched.
pub(crate) fn compact_mesh(
    mesh: &StageInput<'_>, pixel: &StageInput<'_>, plan: &mut Mirrors, needed: u32,
) -> Result<()> {
    let producer = crate::driver::decode(mesh.code)?;
    let consumer = crate::driver::decode(pixel.code)?;
    let mut reads = BTreeMap::<u32, Channels>::new();
    for i in &consumer.ins {
        if let Some(p) = crate::interp16::decode(i) {
            let word = *pixel.inputs.get(p.attr as usize).context("unmapped half input")?;
            reads.entry(location(word)).or_default().other = true;
        } else if i.enc == Enc::VINTRP {
            let p = param(i);
            let word = *pixel.inputs.get(p.attr).context("unmapped varying input")?;
            let mask = reads.entry(location(word)).or_default();
            match i.name {
                "v_interp_p1_f32" if p.src == 0 && word >> 8 == 0 => mask.p1 |= 1 << p.channel,
                "v_interp_p2_f32" if p.src == 1 && word >> 8 == 0 => mask.p2 |= 1 << p.channel,
                "v_interp_mov_f32" if p.src == 2 && word & !(0x0040_00ff) == 0 => mask.flat |= 1 << p.channel,
                _ => mask.other = true,
            }
        } else {
            ensure!(!i.name.starts_with("v_interp"), "cannot prove channel use for {}", i.name);
        }
    }

    let mut free = BTreeMap::new();
    let mut mixed = Vec::new();
    for (semantic, mask) in reads {
        if mask.other || mask.p1 == 0 || mask.p1 != mask.p2 {
            continue;
        }
        let mut words = mesh.outputs.iter().copied().filter(|w| location(*w) == semantic);
        let Some(word) = words.next() else { continue };
        let target = (word >> 8) & 255;
        if words.next().is_some() || word >> 16 != 0 || target >= 32
            || crate::io::param_slot(mesh, target).is_err()
            || !pixel.inputs.iter().filter(|w| location(**w) == semantic).all(|w| {
                let mut links = pixel.interpolants.iter().filter(|(ps, _)| ps == w);
                links.next().is_some_and(|(_, vs)| *vs == Some(word)) && links.next().is_none()
            })
        {
            continue;
        }
        let mut exports = producer.ins.iter().filter(|i| i.enc == Enc::EXP)
            .map(crate::io::export).filter(|e| e.target == 32 + target);
        let Some(e) = exports.next() else { continue };
        if exports.next().is_some() || e.compressed || e.valid_mask || (mask.p1 | mask.flat) & !e.mask != 0 {
            continue;
        }
        if mask.flat == 0 && !plan.flat.contains_key(&semantic) && mask.p1 != 15 {
            free.insert(semantic, 15 & !mask.p1);
        } else if mask.p1.count_ones() == 1 && plan.flat.get(&semantic).is_some_and(|m| m.channels == mask.flat) {
            mixed.push((semantic, mask.p1.trailing_zeros()));
        }
    }
    // Both maps are ordered by semantic. Reserve each component at most once.
    for (source, source_channel) in mixed.into_iter().take(needed as usize) {
        let Some((&dest, available)) = free.iter_mut().find(|(_, mask)| **mask != 0) else { break };
        let channel = available.trailing_zeros();
        *available &= !(1 << channel);
        plan.packed.insert(source, Packed { source_channel, location: dest, channel });
        plan.flat.get_mut(&source).unwrap().location = source;
    }
    ensure!(plan.packed.len() == needed as usize,
        "mesh output budget needs {needed} fewer varyings, only {} proven relocations", plan.packed.len());
    Ok(())
}

impl Mirrors {
    pub fn is_empty(&self) -> bool {
        self.flat.is_empty() && self.half.is_empty()
    }
}

pub const MIXED_VARYING_REFUSAL: &str =
    "attribute is read both flat (P0) and interpolated; lower the matched VS/PS pair";

pub(crate) fn mirror(cx: &Ctx<'_>, semantic: u32) -> Option<Mirror> {
    cx.scratch
        .get("flat_varying_mirrors")?
        .downcast_ref::<Mirrors>()?
        .flat
        .get(&semantic)
        .copied()
}

pub(crate) fn half_location(cx: &Ctx<'_>, semantic: u32) -> Option<u32> {
    cx.scratch.get("flat_varying_mirrors")?.downcast_ref::<Mirrors>()?.half.get(&semantic).copied()
}

fn reserve_halves(
    vertex: &StageInput<'_>, pixel: &StageInput<'_>, used: &mut BTreeSet<u32>,
    decoded: &crate::decode::Program, cfg: &crate::cfg::Cfg,
) -> Result<BTreeMap<u32, u32>> {
    // Reserve all uncontested high halves first. Otherwise a remap could
    // steal a later export's location. Keep unread producer outputs occupied.
    let mut collisions = BTreeSet::new();
    for (attr, &input) in pixel.inputs.iter().enumerate() {
        if input >> 16 == crate::interp16::F16_INPUT_20 {
            let semantic = location(input);
            let mut outputs = vertex.outputs.iter().copied().filter(|w| location(*w) == semantic);
            ensure!(outputs.next().is_some_and(|output| {
                crate::interp16::proven_input_20(pixel, decoded, cfg, attr, output)
            }) && outputs.next().is_none(), "unproven flag 0x20 input for semantic {semantic}");
        }
    }
    for &word in &vertex.outputs {
        ensure!(word >> 16 != crate::interp16::F16_INPUT_20, "unsupported flag 0x20 producer {word:#x}");
        let low_producer = word >> 16 == crate::interp16::F16_LOW_INPUT;
        if word >> 16 != crate::io::F16_PAIR_FLAG && !low_producer {
            continue;
        }
        let semantic = location(word);
        ensure!(vertex.outputs.iter().filter(|w| location(**w) == semantic).count() == 1,
            "ambiguous is_f16 producer semantic {semantic}");
        if low_producer {
            // MS1144 and MS1151 export PARAM8.x as 100808. PS1134 and
            // PS1142 declare 100008 without reading it. There is no high half.
            // MS5623 also exports semantic 9 with no PS5627 declaration
            // or link. Keep its low location occupied even in that case.
            let declared = pixel.inputs.iter().any(|w| location(*w) == semantic);
            let links = pixel.interpolants.iter().filter(|(ps, vs)| {
                location(*ps) == semantic || vs.is_some_and(|output| location(output) == semantic)
            }).count();
            ensure!(links == usize::from(declared),
                "low-only is_f16 linkage mismatch for semantic {semantic}: declared={declared} links={links}");
        }
        for (attr, &input) in pixel.inputs.iter().enumerate().filter(|(_, w)| location(**w) == semantic) {
            if input >> 16 == crate::interp16::F16_INPUT_20 {
                continue; // Already proved against this unique packed output above.
            }
            let mut links = pixel.interpolants.iter().filter(|(ps, _)| *ps == input);
            ensure!(links.next().is_some_and(|(_, vs)| *vs == Some(word)) && links.next().is_none(),
                "ambiguous is_f16 linkage for semantic {semantic}");
            if input >> 16 == crate::interp16::F16_LOW_INPUT {
                ensure!((input >> 8) & 255 == 0
                    && pixel.inputs.iter().filter(|w| location(**w) == semantic).count() == 1
                    && crate::interp16::low_only(decoded, cfg, attr, low_producer),
                    "unproven low-only is_f16 input for semantic {semantic}");
            } else {
                ensure!(!low_producer && input >> 16 == crate::io::F16_PAIR_FLAG,
                    "ambiguous is_f16 linkage for semantic {semantic}");
            }
        }
        let (_, high) = crate::io::f16_locations(semantic)?;
        if low_producer {
            continue;
        }
        if !used.insert(high) {
            collisions.insert(semantic);
        }
    }
    let mut remaps = BTreeMap::new();
    for semantic in collisions {
        let high = (0..16).find(|l| !used.contains(l)).context("no free varying location for is_f16 high half")?;
        used.insert(high);
        remaps.insert(semantic, high);
    }
    Ok(remaps)
}

pub(crate) fn plan(vertex: &StageInput<'_>, pixel: &StageInput<'_>) -> Result<Mirrors> {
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
    let mut mirrors = Mirrors {
        half: reserve_halves(vertex, pixel, &mut used, &decoded, &cfg)?,
        ..Default::default()
    };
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
        mirrors.flat.insert(semantic, Mirror { location, channels });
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
    lower_graphics_pair_with_reflection(vertex, pixel, vertex_opts, pixel_opts, &Default::default(), &Default::default())
}

/// Preserve varying linkage while applying the two owners' resource formats independently.
pub fn lower_graphics_pair_with_reflection(
    vertex: &StageInput<'_>,
    pixel: &StageInput<'_>,
    vertex_opts: &Options,
    pixel_opts: &Options,
    vertex_views: &crate::reflect::ReflectOptions,
    pixel_views: &crate::reflect::ReflectOptions,
) -> Result<(Lowered, Lowered)> {
    let mirrors = plan(vertex, pixel).context("paired varying linkage")?;
    let vs = crate::driver::lower_linked(vertex, vertex_opts, vertex_views, &mirrors)
        .context("paired vertex lowering")?;
    let ps = crate::driver::lower_linked(pixel, pixel_opts, pixel_views, &mirrors)
        .context("paired pixel lowering")?;
    for (&semantic, m) in &mirrors.flat {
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
    fn mesh_packing_follows_shifted_semantics_and_avoids_live_channels() -> Result<()> {
        let exp = |target: u32| [0xf800_020fu32 | target << 4, 0x0302_0100];
        let shader = |words: Vec<u32>| words.into_iter().chain([0xbf81_0000])
            .flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let vertex = shader([exp(2), exp(6), exp(9)].concat());
        let duplicate = shader([exp(2), exp(6), exp(9), exp(6)].concat());
        let vin = |op: u32, attr: u32, channel: u32| 0xc800_0000 | op << 16 | attr << 10 | channel << 8 | op;
        // The smooth receiver uses X and Z. Two mixed attributes need W and Y
        // respectively, leaving their flat components at the original locations.
        let mut words = vec![
            vin(0, 0, 0), vin(1, 0, 0), vin(0, 0, 2), vin(1, 0, 2),
            vin(0, 1, 3), vin(1, 1, 3), vin(2, 2, 0),
            vin(0, 3, 1), vin(1, 3, 1), vin(2, 4, 2),
        ];
        let fragment = shader(words.clone());
        words.extend([vin(0, 0, 1), vin(1, 0, 1)]);
        let full = shader(words);
        let mut vs = StageInput::new(StageKey::default(), Stage::Vertex, &vertex);
        let mut ps = StageInput::new(StageKey::default(), Stage::Pixel, &fragment);
        vs.outputs = vec![0x0203, 0x0607, 0x090b];
        ps.inputs = vec![3, 7, 0x0040_0007, 11, 0x0040_000b];
        ps.interpolants = ps.inputs.iter().copied().zip([0x0203, 0x0607, 0x0607, 0x090b, 0x090b].map(Some)).collect();
        let mut m = plan(&vs, &ps)?;
        compact_mesh(&vs, &ps, &mut m, 2)?;
        assert_eq!(m.packed[&7], Packed { source_channel: 3, location: 3, channel: 1 });
        assert_eq!(m.packed[&11], Packed { source_channel: 1, location: 3, channel: 3 });
        assert_eq!((m.flat[&7].location, m.flat[&11].location), (7, 11));
        vs.code = &duplicate;
        assert!(compact_mesh(&vs, &ps, &mut plan(&vs, &ps)?, 2).is_err());
        vs.code = &vertex;
        ps.code = &full;
        assert!(compact_mesh(&vs, &ps, &mut plan(&vs, &ps)?, 2).is_err());
        Ok(())
    }

    #[test]
    fn undeclared_low_only_export_keeps_its_location_and_refuses_dangling_links() -> Result<()> {
        let code = 0xbf81_0000u32.to_le_bytes();
        let mut vs = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        let mut ps = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        vs.outputs = (0..9).map(|i| i * 0x101).collect();
        vs.outputs[8] = 0x300808;
        vs.outputs.push(0x100909);
        ps.inputs = vec![0];
        ps.interpolants = vec![(0, Some(0))];
        // PARAM8's high half collides at 0. Skip occupied 9 and take 10.
        assert_eq!(plan(&vs, &ps)?.half, BTreeMap::from([(8, 10)]));
        for dangling in [(0x100009, Some(0x100909)), (0x100009, None), (0, Some(0x100909))] {
            ps.interpolants.push(dangling);
            assert!(plan(&vs, &ps).is_err());
            ps.interpolants.pop();
        }
        Ok(())
    }

    #[test]
    fn declared_low_only_export_requires_one_exact_link_and_never_reserves_a_high_half() -> Result<()> {
        let code = |words: &[u32]| words.iter().copied().chain([0xbf81_0000])
            .flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let unread = code(&[]);
        let low = code(&[0xd742_0007, 0x0002_0000, 0xd75a_404f, 0x041e_0200]);
        let high = code(&[0xd742_0007, 0x0002_0100, 0xd75a_404f, 0x041e_0300]);
        let plain = code(&[0xc800_0000, 0xc801_0001]);
        let partial = code(&[0xd742_0007, 0x0002_0000]);
        let mut vs = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        vs.outputs = (0..16).map(|i| i * 0x101).collect();
        vs.outputs[8] = 0x100808;
        let mut ps = StageInput::new(StageKey::default(), Stage::Pixel, &unread);
        ps.inputs = vec![0x100008, 0];
        ps.interpolants = vec![(0x100008, Some(0x100808))];
        assert!(plan(&vs, &ps)?.half.is_empty());
        ps.code = &low;
        assert!(plan(&vs, &ps)?.half.is_empty());
        for invalid in [&high, &plain, &partial] {
            ps.code = invalid;
            assert!(plan(&vs, &ps).is_err());
        }
        ps.code = &unread;
        for wrong in [0x300008, 0x200008, 8] {
            ps.inputs[0] = wrong;
            ps.interpolants[0].0 = wrong;
            assert!(plan(&vs, &ps).is_err());
        }
        ps.inputs[0] = 0x100008;
        ps.interpolants[0] = (0x100008, Some(0x100708));
        assert!(plan(&vs, &ps).is_err());
        ps.interpolants[0].1 = Some(0x100808);
        ps.interpolants.push((0x100008, Some(0x100808)));
        assert!(plan(&vs, &ps).is_err());
        ps.interpolants.clear();
        assert!(plan(&vs, &ps).is_err());
        ps.interpolants.push((0x100008, Some(0x100808)));
        vs.outputs.push(0x100708);
        assert!(plan(&vs, &ps).is_err());
        Ok(())
    }

    #[test]
    fn paired_f16_single_half_requires_low_reads_and_packed_producer() -> Result<()> {
        // PS1396 uses selector 9 twice. P2 writes a high destination half,
        // independent of the low-half selector in both interpolation phases.
        let pair = |selector: u32| {
            [0xd742_0007, 0x0002_0000 | selector, 0xd75a_404f, 0x041e_0200 | selector, 0xbf81_0000]
                .into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>()
        };
        let low = pair(9);
        let high = pair(0x109);
        let absent = pair(8);
        let mut vs = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        vs.outputs = vec![0x300a0a, 0x0202];
        let mut ps = StageInput::new(StageKey::default(), Stage::Pixel, &low);
        ps.inputs = (0..9).chain([0x10000a]).collect();
        ps.interpolants = vec![(0x10000a, Some(0x300a0a))];
        assert_eq!(plan(&vs, &ps)?.half[&10], 9);
        ps.code = &high;
        assert!(plan(&vs, &ps).is_err());
        ps.code = &absent;
        assert!(plan(&vs, &ps).is_err());
        ps.code = &low;
        ps.interpolants.push((0x10000a, Some(0x300a0a)));
        assert!(plan(&vs, &ps).is_err());
        ps.interpolants = vec![(0x10000a, Some(0x100a0a))];
        assert!(plan(&vs, &ps).is_err());
        ps.inputs[9] = 0x20000a;
        ps.interpolants = vec![(0x20000a, Some(0x300a0a))];
        assert_eq!(plan(&vs, &ps)?.half[&10], 9);
        let plain = [0xc800_2400u32, 0xc801_2401, 0xbf81_0000].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        let partial = [0xd742_0007u32, 0x0002_0009, 0xbf81_0000].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        for invalid in [&high, &absent, &plain, &partial] {
            ps.code = invalid;
            assert!(plan(&vs, &ps).is_err());
        }
        ps.code = &low;
        ps.interpolants.push((0x20000a, Some(0x300a0a)));
        assert!(plan(&vs, &ps).is_err());
        ps.interpolants.pop();
        ps.inputs.push(0x20000a);
        assert!(plan(&vs, &ps).is_err());
        ps.inputs.pop();
        for output in [0x100a0a, 0x200a0a, 0x0a0a] {
            vs.outputs[0] = output;
            ps.interpolants[0].1 = Some(output);
            assert!(plan(&vs, &ps).is_err());
        }
        vs.outputs.clear();
        assert!(plan(&vs, &ps).is_err());
        Ok(())
    }

    #[test]
    fn paired_f16_reserves_unread_outputs_and_other_high_halves() -> Result<()> {
        let code = 0xbf81_0000u32.to_le_bytes();
        let mut vs = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        let mut ps = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        vs.outputs = vec![0x300808, 0x300909, 0];
        ps.inputs = vec![0x300008, 2];
        ps.interpolants = vec![(0x300008, Some(0x300808)), (2, None)];
        // PARAM8 aliases unread semantic 0, PARAM9 owns 1, pixel owns 2.
        let maps = plan(&vs, &ps)?;
        assert_eq!(maps.half, BTreeMap::from([(8, 3)]));
        vs.outputs.reverse();
        assert_eq!(plan(&vs, &ps)?.half, maps.half);
        ps.interpolants[0].1 = Some(0x300708);
        assert!(plan(&vs, &ps).is_err());
        ps.interpolants[0].1 = Some(0x300808);
        vs.outputs.push(0x300708);
        assert!(plan(&vs, &ps).is_err());
        Ok(())
    }

    #[test]
    fn paired_f16_refuses_when_all_locations_are_occupied() {
        let code = 0xbf81_0000u32.to_le_bytes();
        let mut vs = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        let ps = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        vs.outputs = (0..16).map(|i| i * 0x101).collect();
        vs.outputs[8] = 0x300808;
        assert!(plan(&vs, &ps).err().unwrap().to_string().contains("no free varying location"));
    }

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
        let m = plan(&vs, &ps)?.flat[&0];
        assert_eq!((m.location, m.channels), (2, 1 << 2));
        ps.interpolants[1].1 = Some(0x101);
        assert!(plan(&vs, &ps).is_err());
        Ok(())
    }
}
