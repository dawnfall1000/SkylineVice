//! CS1125. The first emitter walk selects either a CS1124 argument slot at
//! 00B8016D or a direct group count at 00B8035A. Both share the sprite pipeline.
use super::{depth_processing_access, services};
use crate::{
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_reader_chokes::{Lease, NativeBinding},
    startup_reader_draws::BufferSlice,
    startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_shader::{Comp, DescKind, Lowered, Stage};

pub(super) enum Launch {
    Direct(u32),
    Indirect(BufferSlice, vk::BufferUsageFlags, u64),
}

// 025D56A6..CD publishes both views of the same 8-byte structured bank.
fn same_bank(a: vk::DescriptorBufferInfo, b: vk::DescriptorBufferInfo) -> bool {
    a.buffer == b.buffer && a.offset == b.offset && a.range == b.range && a.range % 8 == 0
}

fn check_arguments(
    offset: u64,
    base: u64,
    size: u64,
    writes: &[(NativeBinding, bool)],
    buffer: vk::Buffer,
) -> Result<()> {
    // The slot is 32 bytes, of which Vulkan reads the first three dwords.
    ensure!(
        offset % 32 == 0 && offset.checked_add(12).is_some_and(|end| end <= size),
        "CS1125 invalid CS1124 slot offset {offset} in {size} bytes"
    );
    let start = base
        .checked_add(offset)
        .context("CS1125 argument offset overflow")?;
    let end = start
        .checked_add(12)
        .context("CS1125 argument end overflow")?;
    for (n, write) in writes {
        if let NativeBinding::Buffer {
            buffer: b,
            offset: at,
            range,
            ..
        } = n
        {
            if *write && *b == buffer {
                ensure!(
                    *at >= end || at.checked_add(*range).is_some_and(|e| e <= start),
                    "CS1125 output aliases its indirect arguments"
                );
            }
        }
    }
    Ok(())
}

// Each tracked view must match a descriptor. Only private coherent uploads
// may omit read access tracking. Keep duplicate reads as distinct bindings.
fn validate_access(
    endpoints: &[(NativeBinding, bool)],
    mut buffers: Vec<(vk::DescriptorBufferInfo, bool)>,
    image: (vk::ImageView, vk::Format),
    grid: vk::BufferView,
) -> Result<()> {
    let mut image_seen = false;
    let mut grid_seen = false;
    for (n, write) in endpoints {
        match n {
            NativeBinding::Image { view, format, .. } => {
                ensure!(
                    !*write && !image_seen && (*view, *format) == image,
                    "CS1125 mismatched sample {n:?}"
                );
                image_seen = true;
            }
            NativeBinding::Buffer {
                buffer,
                offset,
                range,
                shader_offset,
                format,
                ..
            } => {
                if *shader_offset == 0
                    && let Some(i) = buffers.iter().position(|(b, w)| {
                        b.buffer == *buffer
                            && b.offset == *offset
                            && b.range == *range
                            && w == write
                    })
                {
                    let _ = buffers.swap_remove(i);
                } else {
                    ensure!(
                        *write && !grid_seen && *format == Some(vk::Format::R8_UINT),
                        "CS1125 unbound endpoint {n:?}"
                    );
                    let v =
                        startup_texel_views::provide(n, vk::DescriptorType::STORAGE_TEXEL_BUFFER)?;
                    ensure!(v.view == grid, "CS1125 temporal grid view changed");
                    grid_seen = true;
                }
            }
        }
    }
    ensure!(
        image_seen && grid_seen && buffers.iter().all(|(_, write)| !*write),
        "CS1125 missing image, temporal grid or storage output access"
    );
    for (b, _) in buffers {
        for (n, write) in endpoints {
            if let NativeBinding::Buffer {
                buffer,
                offset,
                range,
                ..
            } = n
            {
                ensure!(
                    !*write
                        || b.buffer != *buffer
                        || b.offset + b.range <= *offset
                        || offset.checked_add(*range).is_some_and(|e| e <= b.offset),
                    "CS1125 upload overlaps writable buffer"
                );
            }
        }
    }
    Ok(())
}

pub(super) fn record(
    image: usize,
    code: &Lowered,
    pipeline: &Arc<TiledPipeline>,
    mut resources: BTreeMap<String, (Resource, Lease, u32)>,
    endpoints: &[(NativeBinding, bool)],
    launch: Launch,
) -> Result<()> {
    ensure!(
        code.stage == Stage::Compute
            && code.descriptors.len() == 21
            && code.descriptors.iter().filter(|d| d.writable).count() == 6
            && resources.len() == 20,
        "CS1125 expected 20 resources, six writes and one static sampler, supplied {:?}",
        resources.keys()
    );
    let key = crate::startup_output::active_frame_generation()?;
    let mut bindings = Vec::with_capacity(20);
    let mut strides = BTreeMap::new();
    let mut buffers = Vec::with_capacity(18);
    let mut sample = None;
    let mut grid = None;
    let mut bank = [None, None];
    for d in &code.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) && !d.writable
        {
            continue;
        }
        let name = d.source.key();
        let (resource, lease, stride) = resources
            .remove(&name)
            .with_context(|| format!("CS1125 missing or repeated binding {name}"))?;
        ensure!(
            strides.insert(d.binding, stride).is_none(),
            "CS1125 duplicate binding {}",
            d.binding
        );
        match (&d.kind, resource, d.writable) {
            (DescKind::StorageBuffer, Resource::Buffer(b), write) => {
                ensure!(
                    b.buffer != vk::Buffer::null()
                        && b.range != 0
                        && b.range != vk::WHOLE_SIZE
                        && b.offset.checked_add(b.range).is_some(),
                    "CS1125 invalid window {name}"
                );
                for (idx, offset) in [0x20, 0x80].into_iter().enumerate() {
                    if d.source == sv_shader::ResourcePath::user(2, offset) {
                        ensure!(write == (idx == 1), "CS1125 bank role changed");
                        bank[idx] = Some(b);
                    }
                }
                buffers.push((b, write));
            }
            (
                DescKind::SampledImage { .. },
                Resource::Image {
                    info,
                    format,
                    storage: false,
                    ..
                },
                false,
            ) => {
                ensure!(
                    info.image_layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                        && sample.replace((info.image_view, format)).is_none(),
                    "CS1125 invalid sample {name}"
                );
            }
            (
                DescKind::TexelBuffer {
                    storage: true,
                    comp: Comp::Uint,
                },
                Resource::Texel {
                    view,
                    format: vk::Format::R8_UINT,
                    storage: true,
                    comp: Comp::Uint,
                    components: 1,
                },
                true,
            ) => {
                ensure!(
                    view != vk::BufferView::null() && grid.replace(view).is_none(),
                    "CS1125 invalid grid {name}"
                );
            }
            _ => bail!("CS1125 unexpected resource for {d:?}"),
        }
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    ensure!(
        resources.is_empty(),
        "CS1125 unused resources {:?}",
        resources.keys()
    );
    let [Some(read), Some(write)] = bank else {
        bail!("missing CS1125 bank pair")
    };
    ensure!(
        same_bank(read, write),
        "CS1125 read/write bank mismatch {read:?} {write:?}"
    );
    validate_access(
        endpoints,
        buffers,
        sample.context("CS1125 missing sample")?,
        grid.context("CS1125 missing grid")?,
    )?;
    if let Launch::Indirect(args, _, offset) = &launch {
        check_arguments(*offset, args.offset, args.range, endpoints, args.buffer)?;
    }
    let mut push = vec![0; code.push.dwords as usize];
    for f in &code.push.fields {
        if f.name == "user" {
            continue;
        }
        let stride = f
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|i| strides.get(&i))
            .filter(|&&s| s != 0 && f.dwords == 1)
            .with_context(|| format!("CS1125 unresolved scalar {f:?}"))?;
        *push
            .get_mut(f.at as usize)
            .context("CS1125 push offset out of range")? = *stride;
    }
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "CS1125 recording generation changed");
        match &launch {
            Launch::Direct(x) => prepared.validate_dispatch(rec, [*x, 1, 1])?,
            Launch::Indirect(args, usage, offset) => {
                prepared.validate_indirect(rec, args, *usage, *offset)?
            }
        }
        (rec.retain)(prepared.clone())?;
        depth_processing_access::prepare_access(rec, image, endpoints, Some(write))
            .context("CS1125 resource access")?;
        // SAFETY: this job owns the primary outside rendering. Prepared bindings
        // retain their views. The indirect path also retains the GPU argument
        // slice and barriers exactly the selected 12 bytes before dispatch.
        unsafe {
            match &launch {
                Launch::Direct(x) => prepared.dispatch(rec, [*x, 1, 1])?,
                Launch::Indirect(args, usage, offset) => {
                    prepared.dispatch_indirect(rec, args.clone(), *usage, *offset)?
                }
            }
        }
        depth_processing_access::finish(rec);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_place_requires_full_identical_windows() {
        use ash::vk::Handle;
        for bytes in [55808, 409600] {
            let b = vk::DescriptorBufferInfo::default()
                .buffer(vk::Buffer::from_raw(1))
                .offset(128)
                .range(bytes);
            assert!(same_bank(b, b));
            assert!(!same_bank(b, b.offset(136)));
            assert!(!same_bank(b, b.range(bytes - 8)));
            assert!(!same_bank(b, b.buffer(vk::Buffer::from_raw(2))));
            assert!(!same_bank(b.range(bytes - 1), b.range(bytes - 1)));
        }
    }

    #[test]
    fn indirect_offset_selects_one_cs1124_slot() {
        let b = vk::Buffer::null();
        assert!(check_arguments(511 * 32, 64, 16384, &[], b).is_ok());
        assert!(check_arguments(512 * 32, 64, 16384, &[], b).is_err());
        assert!(check_arguments(4, 64, 16384, &[], b).is_err());
        assert!(check_arguments(0, u64::MAX - 8, 16384, &[], b).is_err());
    }
}
