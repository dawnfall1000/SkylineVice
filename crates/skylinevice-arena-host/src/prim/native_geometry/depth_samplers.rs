//! Job 65 VS 5136 fixed global samplers. The reads at PCs 724/780/798/7D0/BE0/CB0
//! select 16-byte engine slots through USER[0]'s bank pointer.
use super::Packet;
use crate::startup_reader_draws::{DescriptorResource, DescriptorWrite};
use crate::startup_state_registry as state;
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, PassUserData, Source};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_shader::{BindingDetail, DescKind, Descriptor};

fn slot(user: &PassUserData, d: &Descriptor) -> Result<u32> {
    let path = &d.source;
    ensure!(
        d.set == 0
            && d.detail == BindingDetail::Single
            && !d.writable
            && matches!(d.kind, DescKind::Sampler { static_words: None }),
        "VS 5136 binding {} is not a single live sampler",
        d.binding
    );
    ensure!(
        path.user_sgpr == 0
            && user.global == Some(0)
            && user.block_owner(0).is_none()
            && path.chain == [(0, true)]
            && !path.dynamic,
        "VS 5136 binding {} has unproven global sampler path {:?}",
        d.binding,
        path
    );
    ensure!(
        path.byte % 16 == 0 && path.byte / 16 < state::SAMPLER_SLOTS,
        "invalid global sampler offset {:#x}",
        path.byte
    );
    Ok(path.byte / 16)
}

// Match binder::global_sampler_bindings until reflection identifies Dref consumers.
fn non_compare(words: &[u32]) -> Result<()> {
    ensure!(
        words.len() >= 5 && words[0] == 0x07230203,
        "invalid VS 5136 SPIR-V header"
    );
    let mut at = 5;
    while let Some(&word) = words.get(at) {
        let size = (word >> 16) as usize;
        ensure!(
            size != 0 && size <= words.len() - at,
            "malformed VS 5136 SPIR-V"
        );
        ensure!(
            !matches!(
                word & 0xFFFF,
                89 | 90 | 93 | 94 | 97 | 307 | 308 | 311 | 312 | 315
            ),
            "VS 5136 contains depth comparisons"
        );
        at += size;
    }
    Ok(())
}

pub(super) fn writes(packet: &Packet, plan: &BindPlan) -> Result<Vec<(u32, DescriptorWrite)>> {
    let id = packet
        .mesh
        .as_ref()
        .context("missing mesh inputs")?
        .vertex_stage;
    let program = packet.program.as_ref().context("missing depth program")?;
    let stage = &program.pass.mesh().lowered;
    ensure!(
        (id.family, id.ordinal) == (0, 5136) && (stage.key.family, stage.key.ordinal) == (0, 5136),
        "unexpected sampler stage {}",
        stage.key
    );
    let linked = packet
        .linked
        .as_ref()
        .context("missing linked depth pass")?;
    let user = PassUserData::from_link_bytes(linked.link.user)?;
    non_compare(&stage.spirv)?;
    let flags = vk::ShaderStageFlags::MESH_EXT;
    let remap = &plan.stage(flags)?.remap;
    let mut selected = Vec::with_capacity(3);
    for d in stage
        .descriptors
        .iter()
        .filter(|d| matches!(d.kind, DescKind::Sampler { .. }))
    {
        let index = slot(&user, d)?;
        ensure!(
            matches!(index, 67 | 64 | 66),
            "unexpected VS 5136 sampler slot {index}"
        );
        let mut targets = remap.iter().filter(|&&(original, _)| original == d.binding);
        let &(_, binding) = targets.next().context("missing sampler remap")?;
        ensure!(
            targets.next().is_none() && !selected.iter().any(|&(s, b)| s == index || b == binding),
            "duplicate sampler slot or remap at binding {binding}"
        );
        let b = plan
            .bindings
            .iter()
            .find(|b| b.binding == binding)
            .context("missing sampler binding")?;
        ensure!(
            b.ty == vk::DescriptorType::SAMPLER
                && b.stages == flags
                && b.slot.is_none()
                && b.immutable.is_none()
                && b.kind == d.kind
                && b.detail == d.detail
                && matches!(b.source, Source::Owner(_)),
            "unexpected sampler owner at binding {binding}"
        );
        selected.push((index, binding));
    }
    ensure!(
        selected.len() == 3,
        "incomplete VS 5136 sampler bank selection {selected:?}"
    );

    let device = {
        let pool = crate::vk_device::lock_renderer_pool()?;
        pool.as_ref()
            .context("missing depth renderer")?
            .device
            .clone()
    };
    let (_, caps) = binder::sampler_device(&device)?;
    selected
        .into_iter()
        .map(|(index, binding)| {
            let sampler = state::sampler_for_slot(&device, &caps, packet.plan.image, index, false)?
                .with_context(|| format!("unpublished depth sampler {index}"))?;
            ensure!(sampler != vk::Sampler::null(), "null depth sampler {index}");
            Ok((
                index,
                DescriptorWrite {
                    set: 0,
                    binding,
                    ty: vk::DescriptorType::SAMPLER,
                    sampler,
                    // Registry owns the Vulkan object until idle teardown.
                    resource: DescriptorResource::Sampler(Arc::new(sampler)),
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (PassUserData, Descriptor) {
        (
            PassUserData {
                tables: [None; 4],
                global: Some(0),
                inline: [None; 2],
                value_range: None,
            },
            Descriptor {
                set: 0,
                binding: 14,
                kind: DescKind::Sampler { static_words: None },
                source: sv_shader::ResourcePath {
                    user_sgpr: 0,
                    chain: vec![(0, true)],
                    byte: 0x430,
                    dynamic: false,
                },
                writable: false,
                detail: BindingDetail::Single,
            },
        )
    }

    #[test]
    fn depth_sampler_offsets() {
        let (user, mut d) = fixture();
        for (byte, expected) in [(0x430, 67), (0x400, 64), (0x420, 66)] {
            d.source.byte = byte;
            assert_eq!(slot(&user, &d).unwrap(), expected);
        }
        for byte in [0x431, state::SAMPLER_SLOTS * 16] {
            d.source.byte = byte;
            assert!(slot(&user, &d).is_err());
        }
    }

    #[test]
    fn depth_sampler_requires_fixed_global_path() {
        let (mut user, mut d) = fixture();
        user.tables[2] = Some(0);
        assert!(slot(&user, &d).is_err());
        user.tables[2] = None;
        user.global = None;
        assert!(slot(&user, &d).is_err());
        user.global = Some(0);
        d.source.dynamic = true;
        assert!(slot(&user, &d).is_err());
        d.source.dynamic = false;
        d.source.chain[0] = (0, false);
        assert!(slot(&user, &d).is_err());
        d.source.chain[0] = (0, true);
        d.writable = true;
        assert!(slot(&user, &d).is_err());
        d.writable = false;
        d.kind = DescKind::Sampler {
            static_words: Some([0; 4]),
        };
        assert!(slot(&user, &d).is_err());
    }

    #[test]
    fn depth_sampler_rejects_dref_and_bad_word_count() {
        let mut words = [0x07230203, 0, 0, 0, 0, 2 << 16, 89, 1 << 16];
        non_compare(&words).unwrap();
        for invalid in [0, 2 << 16, (1 << 16) | 89, (1 << 16) | 315] {
            words[7] = invalid;
            assert!(non_compare(&words).is_err());
        }
    }
}
