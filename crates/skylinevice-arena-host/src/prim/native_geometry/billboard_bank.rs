//! VS17 PC 08DC..0948 follows the ripple row +8C. PS20 PC 0014..0080
//! reads only the first T32 index from the 06349C59 billboard constants.
use super::super::{mesh_shared_texture, model_material, proxy_bank};
use crate::native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory};
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_reader_draws::{DescriptorResource, DescriptorWrite, SlotKey, SlotView, Table};
use crate::startup_sv_pixel_binding::binder::{BindPlan, PlannedBinding, Source};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, ShaderStageFlags as Flags};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim};

struct Bank {
    array: u32,
    count: u32,
    claims: [(Flags, String); 2],
}

fn image_kind() -> DescKind {
    DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed: false,
        ms: false,
        comp: Comp::Float,
    }
}

impl Bank {
    fn select(plan: &BindPlan, flags: Flags, array: u32, count: u32) -> Result<Self> {
        let stage = plan.stage(flags)?;
        let descriptor = |local, ty, kind, detail| -> Result<_> {
            let &(_, mapped) = stage
                .remap
                .iter()
                .find(|&&(id, _)| id == local)
                .with_context(|| format!("missing billboard {flags:?} binding {local}"))?;
            let b = plan
                .bindings
                .get(mapped as usize)
                .context("billboard bank relocation")?;
            ensure!(
                b.binding == mapped
                    && b.stages == flags
                    && b.ty == ty
                    && b.kind == kind
                    && b.detail == detail
                    && b.slot.is_none()
                    && b.immutable.is_none(),
                "billboard bank contract changed at {flags:?} binding {local}"
            );
            let Source::Owner(what) = &b.source else {
                bail!("billboard bank already owned")
            };
            let claim = (flags, format!("binding {local}: {what}"));
            ensure!(
                plan.owner_claims.iter().filter(|v| **v == claim).count() == 1,
                "missing or ambiguous billboard claim {claim:?}"
            );
            Ok((mapped, claim))
        };
        let (images, a) = descriptor(
            array,
            vk::DescriptorType::SAMPLED_IMAGE,
            image_kind(),
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            },
        )?;
        // The metadata references the local binding, even after linking.
        let (size, c) = descriptor(
            count,
            vk::DescriptorType::STORAGE_BUFFER,
            DescKind::StorageBuffer,
            BindingDetail::RuntimeSampledImageCount {
                array_binding: array,
            },
        )?;
        Ok(Self {
            array: images,
            count: size,
            claims: [a, c],
        })
    }

    fn writes(
        &self,
        image: usize,
        limits: &vk::PhysicalDeviceLimits,
        bank: Vec<NativeBinding>,
        output: &mut Vec<DescriptorWrite>,
    ) -> Result<u32> {
        let count = u32::try_from(bank.len())?;
        let size = proxy_bank::metadata(image, &count.to_le_bytes(), limits)?;
        for (binding, ty, resource) in [
            (
                self.array,
                vk::DescriptorType::SAMPLED_IMAGE,
                DescriptorResource::ImageArray(bank.into()),
            ),
            (
                self.count,
                vk::DescriptorType::STORAGE_BUFFER,
                DescriptorResource::Buffer(size),
            ),
        ] {
            output.push(DescriptorWrite {
                set: 0,
                binding,
                ty,
                resource,
                sampler: vk::Sampler::null(),
            });
        }
        Ok(count)
    }

    fn publish(self, plan: &mut BindPlan, source: Source) {
        plan.bindings[self.array as usize].source = source;
        plan.owner_claims.retain(|c| !self.claims.contains(c));
    }
}

fn field(plan: &BindPlan, table: Table, dword: u16) -> Result<(&PlannedBinding, SlotKey)> {
    let mut fields = plan.bindings.iter().filter_map(|b| {
        let key = b.slot?;
        (b.stages.contains(Flags::VERTEX)
            && key.stage == 0
            && key.table == table
            && key.dword == dword)
            .then_some((b, key))
    });
    let field = fields
        .next()
        .with_context(|| format!("missing billboard {table:?} q{dword}"))?;
    ensure!(
        fields.next().is_none(),
        "ambiguous billboard {table:?} q{dword}"
    );
    Ok(field)
}

pub(super) fn prepare(
    m: &dyn TitleMemory,
    image: usize,
    plan: &mut BindPlan,
    limits: &vk::PhysicalDeviceLimits,
    texture: usize,
    constants: &mut [u8; 68],
) -> Result<Vec<DescriptorWrite>> {
    let vertex = Bank::select(plan, Flags::VERTEX, 16, 28)?;
    let pixel = Bank::select(plan, Flags::FRAGMENT, 1, 5)?;
    let row = |q| -> Result<_> {
        let (b, key) = field(plan, Table::A, q)?;
        ensure!(
            b.ty == vk::DescriptorType::STORAGE_BUFFER && b.kind == DescKind::StorageBuffer,
            "billboard ripple row {key:?}"
        );
        Ok((b.binding, key))
    };
    let rows = [row(34)?, row(110)?];
    let (b, key) = field(plan, Table::B, 256)?;
    let id = m.u16_at(m.global(0x0d06_865c))?;
    ensure!(
        id != 0 && id >> 2 == key.slot && b.kind == image_kind(),
        "billboard ripple plane {key:?}"
    );
    let Some(SlotView::Native(seed)) =
        mesh_shared_texture::resolve(m, image, key, &b.kind, &mut None)?
    else {
        bail!("missing billboard ripple plane")
    };
    ensure!(texture != 0, "missing billboard atlas");
    let record = m.u64_at(
        texture
            .checked_add(0x28)
            .context("billboard atlas view overflow")?,
    )? as usize;
    let atlas = fixed_sampled_as(m, image, texture, record, vk::ImageViewType::TYPE_2D)?;
    let mut images = vec![seed];
    let mut writes = model_material::bind_ripples(image, m, limits, &rows, &mut images)?;
    let count = vertex.writes(image, limits, images, &mut writes)?;
    pixel.writes(image, limits, vec![atlas], &mut writes)?;
    // Apply the remap only after both banks and their private rows are complete.
    vertex.publish(plan, Source::CascadeRippleImages(count));
    pixel.publish(plan, Source::CascadePixelImages(1));
    constants[56..60].copy_from_slice(&0u32.to_le_bytes());
    Ok(writes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_sv_pixel_binding::binder::StagePlan;

    fn fixture() -> BindPlan {
        let flags = Flags::FRAGMENT;
        let binding = |binding, ty, kind, detail| PlannedBinding {
            binding,
            ty,
            kind,
            detail,
            stages: flags,
            slot: None,
            immutable: None,
            source: Source::Owner("T32".into()),
        };
        let images = binding(
            0,
            vk::DescriptorType::SAMPLED_IMAGE,
            image_kind(),
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            },
        );
        let count = binding(
            1,
            vk::DescriptorType::STORAGE_BUFFER,
            DescKind::StorageBuffer,
            BindingDetail::RuntimeSampledImageCount { array_binding: 1 },
        );
        let stage = StagePlan {
            flags,
            remap: vec![(1, 0), (5, 1)],
            push_offset: 0,
            push_dwords: 0,
            user: vec![],
            user_at: 0,
            strides: vec![],
            meshlet_base: None,
        };
        BindPlan::fixture(
            vec![images, count],
            vec![],
            vec![stage],
            vec![
                (flags, "binding 1: T32".into()),
                (flags, "binding 5: T32".into()),
                (Flags::VERTEX, "binding 1: T32".into()),
            ],
            vec![],
        )
    }

    #[test]
    fn billboard_bank_relocates_local_pair_and_keeps_other_claims() -> Result<()> {
        let mut plan = fixture();
        let bank = Bank::select(&plan, Flags::FRAGMENT, 1, 5)?;
        assert_eq!((bank.array, bank.count), (0, 1));
        bank.publish(&mut plan, Source::CascadePixelImages(1));
        assert_eq!(plan.bindings[0].source, Source::CascadePixelImages(1));
        assert_eq!(
            plan.owner_claims,
            [(Flags::VERTEX, "binding 1: T32".to_string())]
        );
        Ok(())
    }

    #[test]
    fn billboard_bank_refuses_wrong_count_link_or_duplicate_claim() {
        let mut plan = fixture();
        plan.bindings[1].detail = BindingDetail::RuntimeSampledImageCount { array_binding: 0 };
        assert!(Bank::select(&plan, Flags::FRAGMENT, 1, 5).is_err());
        let mut plan = fixture();
        plan.owner_claims.push(plan.owner_claims[0].clone());
        assert!(Bank::select(&plan, Flags::FRAGMENT, 1, 5).is_err());
    }
}
