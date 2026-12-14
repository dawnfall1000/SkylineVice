//! Dense pixel banks for the verified PS 1-1418 only. Rewrite a private
//! copy of the exact skin upload, never the workspace shared by other passes.
use super::*;
use crate::native_geometry::mesh_route::mesh_samplers;
use sv_prim::startup_reader_draws::copy_transfer::buffer_root;
use sv_shader::{BindingDetail, ImageDim};

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn compact(row: &mut [u8; 0xf00], material: u32) -> (Vec<u32>, Vec<u32>) {
    let mut images = vec![material];
    let mut samplers = Vec::new();
    let mut remap = |at: usize, ids: &mut Vec<u32>| {
        let id = word(row, at);
        let index = ids.iter().position(|&x| x == id).unwrap_or_else(|| {
            ids.push(id);
            ids.len() - 1
        });
        row[at..at + 4].copy_from_slice(&(index as u32).to_le_bytes());
    };
    // +A8, +244 and +1134. +2B8, +2F0..338 select up to eight
    // different layers per wave, each with a four-wide sample path.
    for at in [0, 8, 12] {
        remap(at, &mut images);
    }
    for lane in 0..8 {
        remap(0x790 + 16 * lane, &mut images);
        for channel in 0..4 {
            let at = 16 * lane + 4 * channel;
            remap(0x810 + at, &mut images);
            remap(0x890 + at, &mut samplers);
        }
    }
    (images, samplers)
}

fn upload<const N: usize>(
    ctx: &mut JobCtx<'_>,
    frame: sv_frame::FrameGeneration,
    limits: &vk::PhysicalDeviceLimits,
    b: &PlannedBinding,
    row: [u8; N],
) -> Result<DescriptorWrite> {
    let uploads = job::upload_depth_material_rows(ctx, frame, &[row])?;
    let [receipt] = uploads.as_slice() else {
        bail!("missing pixel row")
    };
    ensure!(
        receipt.generation != 0 && receipt.range == N as u64,
        "invalid pixel row"
    );
    buffer(b, receipt.buffer_slice(), limits)
}

pub(super) fn prepare(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    proxy: usize,
    component: u32,
    packet: &Packet,
    out: &mut Inputs,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    let image = packet.plan.image;
    let mut ped = cascade_ped::capture(m, proxy, component)?;
    let offset = u64::from(word(&ped, 0x1c));
    let object = m.global_ptr(0x0B9A_D9E0)?;
    ensure!(object != 0, "missing skin workspace");
    let root = buffer_root(image, object)?.context("missing skin workspace root")?;
    let mut row = *crate::startup_skin_flush::skin_row(image, &root, offset)
        .with_context(|| format!("A49 offset {offset:#x} generation {}", root.generation))?;
    let mut scalar = *cascade_scalar::parameters(&packet.plan.ops)?;
    let (ids, slots) = compact(&mut row, word(&scalar, 0));
    let workspace = depth_bank::workspace_images(m, image, &ids[1..])?;
    let mut images = Vec::new();
    let mut errors = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        let value = if i == 0 {
            out.images[0]
                .clone()
                .context("missing pixel material image")
        } else {
            workspace(id)
        };
        match value {
            Ok(n) => images.push(n),
            Err(e) => errors.push(format!("image {id:#x}: {e:#}")),
        }
    }
    let device = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("missing cascade device")?
        .device
        .clone();
    let mut samplers = Vec::new();
    for &slot in &slots {
        match mesh_samplers::writes(image, &device, &[(25, slot, false)]) {
            Ok(w) => samplers.push(w[0].sampler),
            Err(e) => errors.push(format!("sampler {slot}: {e:#}")),
        }
    }
    ensure!(errors.is_empty(), "A49 {offset:#x} {errors:?}");
    let flags = vk::ShaderStageFlags::FRAGMENT;
    let mut plan = out.plan.clone();
    let b = &plan.bindings;
    let stage = plan.stage(flags)?;
    for (local, dest) in [(3, 18), (12, 25), (14, 27), (15, 28)] {
        ensure!(
            stage.remap.contains(&(local, dest))
                && b.get(dest as usize).is_some_and(|x| x.binding == dest
                    && x.stages == flags
                    && x.slot.is_none()
                    && x.immutable.is_none()),
            "pixel relocation {local}->{dest}"
        );
    }
    ensure!(
        b[18].detail
            == (BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2
            })
            // The binder relocates GlobalSamplerCount. Owner-provided
            // image counts still reference their stage-local array.
            && b[27].detail == (BindingDetail::RuntimeSampledImageCount { array_binding: 3 })
            && b[25].source == Source::GlobalSamplers
            && b[28].source == Source::GlobalSamplerCount
            && b[25].detail == (BindingDetail::RuntimeSamplerArray { entry_bytes: 16 })
            && b[28].detail == (BindingDetail::RuntimeSamplerCount { array_binding: 25 }),
        "pixel bank layout"
    );
    for (local, dest) in [(3, 18), (14, 27)] {
        let Source::Owner(what) = &b[dest].source else {
            bail!("pixel bank already owned")
        };
        let claim = (flags, format!("binding {local}: {what}"));
        let i = plan
            .owner_claims
            .iter()
            .position(|x| *x == claim)
            .context("missing pixel bank claim")?;
        plan.owner_claims.remove(i);
    }
    for (index, table, slot) in [(2, Table::F, 249), (10, Table::A, 150), (17, Table::A, 49)] {
        ensure!(
            b[index]
                .slot
                .is_some_and(|k| k.table == table && k.slot == slot)
                && out.writes.iter().any(|w| w.binding == index as u32),
            "missing cascade source {index}"
        );
    }
    ensure!(
        out.writes.iter().any(|w| w.binding == 11),
        "missing mesh image"
    );
    let original = out.writes.iter().find(|w| w.binding == 17).unwrap();
    ensure!(
        matches!(&original.resource,DescriptorResource::Buffer(s) if s.buffer==root.buffer && s.offset==root.base && offset+0xf00<=s.range && std::sync::Arc::ptr_eq(&s.lease,&root.lease)),
        "A49 publication changed"
    );
    ped[0x1c..0x20].fill(0);
    scalar[..8].fill(0);
    let frame = out.frame;
    let array = |i: usize, resource| DescriptorWrite {
        set: 0,
        binding: b[i].binding,
        ty: b[i].ty,
        sampler: vk::Sampler::null(),
        resource,
    };
    let writes = [
        upload(ctx, frame, limits, &b[2], ped)?,
        upload(ctx, frame, limits, &b[10], scalar)?,
        upload(ctx, frame, limits, &b[17], row)?,
        array(18, DescriptorResource::ImageArray(images.into())),
        array(25, DescriptorResource::SamplerArray(samplers.into())),
        upload(ctx, frame, limits, &b[27], (ids.len() as u32).to_le_bytes())?,
        upload(
            ctx,
            frame,
            limits,
            &b[28],
            (slots.len() as u32).to_le_bytes(),
        )?,
    ];
    plan.bindings[18].source = Source::CascadePixelImages(ids.len() as u32);
    plan.bindings[25].source = Source::CascadePixelSamplers(slots.len() as u32);
    plan.bindings[28].source = Source::Owner("cascade pixel sampler count".into());
    out.writes.retain(|w| !matches!(w.binding, 2 | 10 | 17));
    out.writes.extend(writes);
    out.plan = plan;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cascade_pixel_banks_preserve_unrelated_words_and_last_lane() {
        let mut row = [0; 0xf00];
        for i in 0..row.len() / 4 {
            row[i * 4..i * 4 + 4].copy_from_slice(&(i as u32).to_le_bytes());
        }
        let before = row;
        let (images, samplers) = compact(&mut row, 9999);
        assert_eq!((images.len(), samplers.len()), (44, 32));
        assert_eq!(images[0], 9999);
        for at in [0, 8, 12, 0x800, 0x88c] {
            assert_eq!(images[word(&row, at) as usize], word(&before, at));
        }
        assert_eq!(samplers[word(&row, 0x90c) as usize], word(&before, 0x90c));
        for range in [4..8, 16..0x790, 0x804..0x810, 0x910..0xf00] {
            assert_eq!(row[range.clone()], before[range]);
        }
    }
}
