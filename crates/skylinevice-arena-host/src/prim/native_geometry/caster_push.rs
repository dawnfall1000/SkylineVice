//! Array shadow passes place the selector in USER[8] and the base at word 9.
//! Direct components reserve words 8 and 9 for vertex data and use base 10.
//! VS6682 keeps that vertex pair, then consumes the list selector at USER[10].
use super::{BindPlan, proxy_primary};
use anyhow::{Context, Result, ensure};
use ash::vk::ShaderStageFlags;
use std::collections::BTreeMap;

const MESH: ShaderStageFlags = ShaderStageFlags::MESH_EXT;

pub(in crate::native_geometry) fn pack(
    plan: &mut BindPlan,
    word: u32,
    strides: &BTreeMap<u32, u32>,
) -> Result<Vec<(ShaderStageFlags, u32, Vec<u8>)>> {
    let stage = plan.stage(MESH)?;
    const PIXEL: ShaderStageFlags = ShaderStageFlags::FRAGMENT;
    let paired = plan.value_dwords == [(MESH, 8), (PIXEL, 8), (PIXEL, 9)];
    if paired {
        let ps = plan.stage(PIXEL)?;
        ensure!(
            ps.push_dwords == 10
                && ps.user_at == 0
                && ps.user.len() == 10
                && ps.user[8..].iter().all(Option::is_none)
                && ps.strides.is_empty(),
            "caster pixel push {ps:?}"
        );
    }
    ensure!(
        (paired || plan.value_dwords == [(MESH, 8)])
            && stage.user_at == 0
            && stage.user.len() == 9
            && stage.user[8].is_none()
            && stage.meshlet_base == Some(9),
        "unexpected caster push {stage:?} values {:?}",
        plan.value_dwords
    );
    pack_fields(plan, strides, 10, |flags, dword| {
        // PS1984 PC10 reads the sole private material at byte offset zero.
        if paired && flags == PIXEL {
            return match dword {
                8 => Some(word),
                9 => Some(0),
                _ => None,
            };
        }
        (flags == MESH && dword == 8).then_some(word)
    })
}

pub(in crate::native_geometry) fn wind(
    plan: &mut BindPlan,
    word: u32,
    strides: &BTreeMap<u32, u32>,
) -> Result<Vec<(ShaderStageFlags, u32, Vec<u8>)>> {
    let stage = plan.stage(MESH)?;
    const PIXEL: ShaderStageFlags = ShaderStageFlags::FRAGMENT;
    let paired = plan.value_dwords == [(MESH, 10), (PIXEL, 10), (PIXEL, 11)];
    if paired {
        let ps = plan.stage(PIXEL)?;
        ensure!(
            ps.push_dwords == 12
                && ps.user_at == 0
                && ps.user.len() == 12
                && ps.user[..10].iter().all(Option::is_some)
                && ps.user[10..].iter().all(Option::is_none)
                && ps.strides.is_empty(),
            "unexpected wind pixel push {ps:?}"
        );
    }
    ensure!(
        plan.stages.len() == 1 + usize::from(paired)
            && (paired || plan.value_dwords == [(MESH, 10)])
            && stage.user_at == 0
            && stage.user.len() == 11
            && stage.user[..10].iter().all(Option::is_some)
            && stage.user[10].is_none()
            && stage.meshlet_base == Some(11),
        "unexpected wind caster push {stage:?} values {:?}",
        plan.value_dwords
    );
    pack_fields(plan, strides, 12, |flags, dword| {
        if paired && flags == PIXEL {
            return match dword {
                10 => Some(word),
                // PS6423 PC10 addresses the first word of the private material row.
                11 => Some(0),
                _ => None,
            };
        }
        (flags == MESH && dword == 10).then_some(word)
    })
}

pub(in crate::native_geometry) fn component(
    plan: &mut BindPlan,
    strides: &BTreeMap<u32, u32>,
) -> Result<Vec<(ShaderStageFlags, u32, Vec<u8>)>> {
    let stage = plan.stage(MESH)?;
    ensure!(
        plan.stages.len() == 1
            && plan.value_dwords.is_empty()
            && stage.user_at == 0
            && stage.user.len() == 10
            && stage.user.iter().all(Option::is_some)
            && stage.meshlet_base == Some(10),
        "unexpected component push {stage:?} values {:?}",
        plan.value_dwords
    );
    pack_fields(plan, strides, 11, |_, _| None)
}

/// Pass 54 VS1392 or pass 76 VS879 with PS908. The direct mesh has no list selector.
/// Fragment USER[10] selects direct drawing and USER[11] the material origin.
pub(in crate::native_geometry) fn ped_cutout(
    plan: &mut BindPlan,
    strides: &BTreeMap<u32, u32>,
) -> Result<Vec<(ShaderStageFlags, u32, Vec<u8>)>> {
    const PIXEL: ShaderStageFlags = ShaderStageFlags::FRAGMENT;
    let mesh = plan.stage(MESH)?;
    let ps = plan.stage(PIXEL)?;
    ensure!(
        plan.stages.len() == 2
            && plan.value_dwords == [(PIXEL, 10), (PIXEL, 11)]
            && mesh.push_offset == 0
            && mesh.push_dwords == 14
            && mesh.user_at == 0
            && mesh.user.len() == 10
            && mesh.user.iter().all(Option::is_some)
            && mesh.meshlet_base == Some(10)
            && ps.push_offset == 4 * mesh.push_dwords
            && ps.push_dwords == 12
            && ps.user_at == 0
            && ps.user.len() == 12
            && ps.user[..10].iter().all(Option::is_some)
            && ps.user[10..].iter().all(Option::is_none)
            && ps.meshlet_base.is_none()
            && ps.strides.is_empty(),
        "unexpected ped cutout push {mesh:?} {ps:?} values {:?}",
        plan.value_dwords
    );
    pack_fields(plan, strides, 11, |flags, dword| {
        (flags == PIXEL && matches!(dword, 10 | 11)).then_some(0)
    })
}

fn pack_fields(
    plan: &mut BindPlan,
    strides: &BTreeMap<u32, u32>,
    first_stride: u32,
    scalar: impl Fn(ShaderStageFlags, u16) -> Option<u32>,
) -> Result<Vec<(ShaderStageFlags, u32, Vec<u8>)>> {
    let stage = plan.stage(MESH)?;
    ensure!(
        stage
            .push_dwords
            .checked_sub(first_stride)
            .map(|n| n as usize)
            == Some(stage.strides.len()),
        "unexpected caster stride layout {stage:?}"
    );

    // Field names refer to the unlinked shader. Native buffers are keyed
    // by the relocated binding and reflection order can differ from both.
    let mut fields = vec![None; stage.strides.len()];
    for (name, at) in &stage.strides {
        let original = name
            .strip_prefix("buffer_stride_")
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()) && (*s == "0" || !s.starts_with('0')))
            .and_then(|s| s.parse::<u32>().ok())
            .with_context(|| format!("invalid caster stride field {name}"))?;
        ensure!(
            (first_stride..stage.push_dwords).contains(at) && u16::try_from(*at).is_ok(),
            "caster stride {name} outside push at {at}"
        );
        let index = (*at - first_stride) as usize;
        ensure!(fields[index].is_none(), "duplicate caster stride at {at}");
        ensure!(
            !fields
                .iter()
                .flatten()
                .any(|&(binding, _)| binding == original),
            "duplicate caster stride binding {original}"
        );
        let mut remaps = stage.remap.iter().filter(|(src, _)| *src == original);
        let &(_, mapped) = remaps
            .next()
            .with_context(|| format!("missing caster remap for {name}"))?;
        ensure!(remaps.next().is_none(), "ambiguous caster remap for {name}");
        let stride = *strides
            .get(&mapped)
            .with_context(|| format!("missing caster stride {name} at binding {mapped}"))?;
        ensure!(stride != 0, "zero caster stride for {name}");
        fields[index] = Some((original, stride));
    }

    let push = plan.push(|flags, dword| {
        if flags != MESH || u32::from(dword) < first_stride {
            scalar(flags, dword)
        } else {
            let index = u32::from(dword) - first_stride;
            fields.get(index as usize)?.map(|(_, stride)| stride)
        }
    })?;
    // finish_push consumes claims one at a time. Preserve the plan on failure.
    let claims = plan.owner_claims.clone();
    proxy_primary::finish_push(plan, push).inspect_err(|_| plan.owner_claims = claims)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_sv_pixel_binding::binder::StagePlan;

    fn layout(base: u32) -> BindPlan {
        let mut user = vec![Some("pointer"); base as usize];
        let mut values = Vec::new();
        if base == 9 {
            user[8] = None;
            values.push((MESH, 8));
        }
        let mut stage = StagePlan {
            flags: MESH,
            remap: vec![(5, 15), (7, 17), (8, 18)],
            push_offset: 0,
            push_dwords: base + 4,
            user,
            user_at: 0,
            strides: vec![
                ("buffer_stride_7".into(), base + 2),
                ("buffer_stride_8".into(), base + 3),
                ("buffer_stride_5".into(), base + 1),
            ],
            meshlet_base: Some(base),
        };
        if base == 11 {
            stage.user[10] = None;
            values.push((MESH, 10));
            let slots = [4, 6, 7, 8, 17, 33];
            stage.remap = slots.iter().map(|&i| (i, i)).collect();
            stage.push_dwords = 18;
            stage.strides = slots
                .iter()
                .enumerate()
                .map(|(i, slot)| (format!("buffer_stride_{slot}"), 12 + i as u32))
                .collect();
        }
        let claims = stage.strides.iter().map(|(name, at)| {
            (MESH, format!("push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"))
        }).collect();
        BindPlan::fixture(vec![], vec![], vec![stage], claims, values)
    }

    fn fixture() -> BindPlan {
        layout(9)
    }

    fn paired_wind() -> BindPlan {
        let mut plan = layout(11);
        add_pixel(&mut plan, 72);
        plan
    }

    fn add_pixel(plan: &mut BindPlan, push_offset: u32) {
        let pixel = ShaderStageFlags::FRAGMENT;
        let mut user = vec![Some("pointer"); 10];
        user.extend([None, None]);
        plan.stages.push(StagePlan {
            flags: pixel,
            remap: vec![],
            push_offset,
            push_dwords: 12,
            user,
            user_at: 0,
            strides: vec![],
            meshlet_base: None,
        });
        plan.value_dwords.extend([(pixel, 10), (pixel, 11)]);
    }

    #[test]
    fn ped_cutout_uses_three_mesh_strides_and_zero_pixel_scalars() -> Result<()> {
        let mut plan = layout(10);
        add_pixel(&mut plan, 56);
        let strides = BTreeMap::from([(15, 4), (17, 64), (18, 12)]);
        let push = ped_cutout(&mut plan, &strides)?;
        assert!(plan.owner_claims.is_empty());
        assert_eq!(push.len(), 2);
        let mut words = [0u32; 14];
        words[11..].copy_from_slice(&[4, 64, 12]);
        let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        assert_eq!(push[0], (MESH, 0, bytes));
        assert_eq!(push[1], (ShaderStageFlags::FRAGMENT, 56, vec![0; 48]));
        Ok(())
    }

    #[test]
    fn ped_cutout_refuses_other_stage_layouts_without_consuming_claims() {
        let strides = BTreeMap::from([(15, 4), (17, 64), (18, 12)]);
        for change in 0..8 {
            let mut plan = layout(10);
            add_pixel(&mut plan, 56);
            match change {
                0 => plan.stages[1].flags = ShaderStageFlags::VERTEX,
                1 => plan.stages[0].flags = ShaderStageFlags::VERTEX,
                2 => plan.value_dwords[0].0 = MESH,
                3 => plan.stages[1].user[10] = Some("pointer"),
                4 => plan.stages[1].strides.push(("buffer_stride_0".into(), 12)),
                5 => plan.stages[0].user[9] = None,
                6 => plan.stages[0].meshlet_base = Some(9),
                _ => plan.stages[1].push_offset = 52,
            }
            let before = plan.clone();
            assert!(ped_cutout(&mut plan, &strides).is_err(), "case {change}");
            assert_eq!(plan, before, "case {change}");
        }
    }

    #[test]
    fn wind_shares_selector_with_pixel_and_selects_private_material_start() -> Result<()> {
        let mut plan = paired_wind();
        let strides = BTreeMap::from([(4, 4), (6, 4), (7, 64), (8, 48), (17, 24), (33, 4)]);
        let selector = 0x380016c0;
        let push = wind(&mut plan, selector, &strides)?;
        assert!(plan.owner_claims.is_empty());
        assert_eq!(push.len(), 2);
        assert_eq!(push[1].0, ShaderStageFlags::FRAGMENT);
        assert_eq!(push[1].1, 72);
        assert_eq!(&push[0].2[40..44], &selector.to_le_bytes());
        assert_eq!(&push[1].2[40..44], &selector.to_le_bytes());
        assert_eq!(&push[1].2[44..], &[0; 4]);
        Ok(())
    }

    #[test]
    fn wind_refuses_incomplete_pixel_contract_before_consuming_mesh_claims() {
        let strides = BTreeMap::from([(4, 4), (6, 4), (7, 64), (8, 48), (17, 24), (33, 4)]);
        for change in 0..7 {
            let mut plan = paired_wind();
            match change {
                0 => plan.stages[1].user[10] = Some("pointer"),
                1 => plan.stages[1].user[11] = Some("pointer"),
                2 => plan.stages[1].user_at = 1,
                3 => plan.stages[1].push_dwords = 11,
                4 => plan.stages[1].strides.push(("buffer_stride_0".into(), 12)),
                5 => plan.value_dwords.truncate(1),
                _ => plan.stages.truncate(1),
            }
            let before = plan.clone();
            assert!(wind(&mut plan, 0, &strides).is_err(), "case {change}");
            assert_eq!(plan, before, "case {change}");
        }
    }

    #[test]
    fn wind_keeps_vertex_pair_selector_base_and_six_strides_separate() -> Result<()> {
        let mut plan = layout(11);
        let strides = BTreeMap::from([(4, 4), (6, 4), (7, 64), (8, 48), (17, 24), (33, 4)]);
        let push = wind(&mut plan, 0x380016c0, &strides)?;
        assert!(plan.owner_claims.is_empty());
        assert_eq!(push.len(), 1);
        let words: Vec<_> = push[0]
            .2
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        assert_eq!(&words[8..], &[0, 0, 0x380016c0, 0, 4, 4, 64, 48, 24, 4]);
        Ok(())
    }

    #[test]
    fn wind_rejects_bad_selector_layout_or_stride_without_consuming_claims() {
        let strides = BTreeMap::from([(4, 4), (6, 4), (7, 64), (8, 48), (17, 24), (33, 4)]);
        for change in 0..7 {
            let mut plan = layout(11);
            match change {
                0 => plan.stages[0].user[9] = None,
                1 => plan.stages[0].user[10] = Some("pointer"),
                2 => plan.value_dwords[0].1 = 8,
                3 => plan.stages[0].meshlet_base = Some(10),
                4 => plan.stages[0].strides[0].1 = 11,
                5 => plan.stages[0].remap[4].1 = 99,
                _ => plan.value_dwords.push((ShaderStageFlags::FRAGMENT, 10)),
            }
            let before = plan.clone();
            assert!(wind(&mut plan, 0, &strides).is_err(), "case {change}");
            assert_eq!(plan, before, "case {change}");
        }
    }

    #[test]
    fn direct_component_keeps_zero_base_and_uses_typed_strides() -> Result<()> {
        let mut plan = layout(10);
        let strides = BTreeMap::from([(15, 4), (17, 64), (18, 12)]);
        let push = component(&mut plan, &strides)?;
        assert!(plan.owner_claims.is_empty());
        assert_eq!(push.len(), 1);
        let words: Vec<_> = push[0]
            .2
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        assert_eq!(&words[8..], &[0, 0, 0, 4, 64, 12]);
        Ok(())
    }

    #[test]
    fn direct_component_rejects_unowned_fields_and_invalid_claims() {
        let strides = BTreeMap::from([(15, 4), (17, 64), (18, 12)]);
        for change in 0..6 {
            let mut plan = layout(10);
            match change {
                0 => plan.stages[0].user[8] = None,
                1 => plan.stages[0].meshlet_base = Some(9),
                2 => plan.value_dwords.push((MESH, 8)),
                3 => {
                    plan.owner_claims.pop();
                }
                4 => plan.owner_claims.push((MESH, "unserved".into())),
                _ => plan.stages[0].strides[0].1 = 10,
            }
            let before = plan.clone();
            assert!(component(&mut plan, &strides).is_err(), "case {change}");
            assert_eq!(plan, before, "case {change}");
        }
    }

    #[test]
    fn caster_push_uses_relocated_strides_and_preserves_selector() -> Result<()> {
        let mut plan = fixture();
        let strides = BTreeMap::from([(15, 4), (17, 64), (18, 4)]);
        let push = pack(&mut plan, 0x3800002a, &strides)?;
        assert!(plan.owner_claims.is_empty());
        let words: Vec<_> = push[0]
            .2
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        assert_eq!(&words[8..], &[0x3800002a, 0, 4, 64, 4]);
        Ok(())
    }

    #[test]
    fn caster_push_rejects_missing_sources_and_malformed_fields_atomically() {
        let strides = BTreeMap::from([(15, 4), (17, 64), (18, 4)]);
        for change in 0..9 {
            let mut plan = fixture();
            let mut inputs = strides.clone();
            let stage = &mut plan.stages[0];
            match change {
                0 => {
                    inputs.remove(&17);
                }
                1 => {
                    inputs.insert(15, 0);
                }
                2 => stage.strides[0].1 = 10,
                3 => stage.strides[0].0 = "buffer_stride_5".into(),
                4 => stage.meshlet_base = Some(11),
                5 => stage.remap.push((7, 18)),
                6 => {
                    plan.owner_claims.pop();
                }
                7 => stage.strides[0].1 = 9,
                _ => plan.value_dwords[0].1 = 10,
            }
            let before = plan.clone();
            assert!(pack(&mut plan, 0, &inputs).is_err(), "case {change}");
            assert_eq!(plan, before, "case {change}");
        }
    }
}
