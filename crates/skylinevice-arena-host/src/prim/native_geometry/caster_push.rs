//! Array shadow passes place the selector in USER[8]. The draw owns the
//! meshlet base at word 9 and the typed streams supply the remaining words.
use super::{BindPlan, proxy_primary};
use anyhow::{Context, Result, ensure};
use ash::vk::ShaderStageFlags;
use std::collections::BTreeMap;

const MESH: ShaderStageFlags = ShaderStageFlags::MESH_EXT;
const FIRST_STRIDE: u32 = 10;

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
            && stage.meshlet_base == Some(9)
            && stage
                .push_dwords
                .checked_sub(FIRST_STRIDE)
                .map(|n| n as usize)
                == Some(stage.strides.len()),
        "unexpected caster push {stage:?} values {:?}",
        plan.value_dwords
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
            (FIRST_STRIDE..stage.push_dwords).contains(at) && u16::try_from(*at).is_ok(),
            "caster stride {name} outside push at {at}"
        );
        let index = (*at - FIRST_STRIDE) as usize;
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
        // PS1984 PC10 reads the sole private material at byte offset zero.
        if paired && flags == PIXEL {
            return match dword {
                8 => Some(word),
                9 => Some(0),
                _ => None,
            };
        }
        if flags != MESH {
            None
        } else if dword == 8 {
            Some(word)
        } else {
            let index = u32::from(dword).checked_sub(FIRST_STRIDE)?;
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

    fn fixture() -> BindPlan {
        let mut user = vec![Some("pointer"); 9];
        user[8] = None;
        let stage = StagePlan {
            flags: MESH,
            remap: vec![(5, 15), (7, 17), (8, 18)],
            push_offset: 0,
            push_dwords: 13,
            user,
            user_at: 0,
            strides: vec![
                ("buffer_stride_7".into(), 11),
                ("buffer_stride_8".into(), 12),
                ("buffer_stride_5".into(), 10),
            ],
            meshlet_base: Some(9),
        };
        let claims = stage.strides.iter().map(|(name, at)| {
            (MESH, format!("push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"))
        }).collect();
        BindPlan::fixture(vec![], vec![], vec![stage], claims, vec![(MESH, 8)])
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
