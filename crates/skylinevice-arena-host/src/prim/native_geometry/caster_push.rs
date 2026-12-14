//! Array shadow passes place the selector in USER[8] and the base at word 9.
//! Direct components reserve words 8 and 9 for vertex data and use base 10.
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
        let stage = StagePlan {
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
        let claims = stage.strides.iter().map(|(name, at)| {
            (MESH, format!("push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"))
        }).collect();
        BindPlan::fixture(vec![], vec![], vec![stage], claims, values)
    }

    fn fixture() -> BindPlan {
        layout(9)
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
