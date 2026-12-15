//! CS1125 sprites and CS1126 trails. The first emitter walk selects a CS1124 slot at
//! 00B8016D or a direct group count at 00B8035A.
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
use sv_shader::{Comp, DescKind, Descriptor, Lowered, ResourcePath, Stage};

pub(super) enum Launch {
    Direct(u32),
    Indirect(BufferSlice, vk::BufferUsageFlags, u64),
}

// CS1126 drops the definition texture, its immutable sampler and the sprite
// bank output. Both shaders read the independent MAIN_RESOURCES CPU table.
fn emitter_layout(ordinal: u32, descriptors: &[Descriptor], resources: usize) -> Result<()> {
    let (total, writes, samplers) = match ordinal {
        1125 => (21, 6, 1),
        1126 => (18, 5, 0),
        _ => bail!("unexpected first-walk emitter CS{ordinal}"),
    };
    ensure!(
        descriptors.len() == total
            && resources == total - samplers
            && descriptors.iter().filter(|d| d.writable).count() == writes
            && descriptors
                .iter()
                .filter(|d| matches!(
                    d.kind,
                    DescKind::Sampler {
                        static_words: Some(_)
                    }
                ))
                .count()
                == samplers,
        "CS{ordinal} expected {total} descriptors, {writes} writes and {samplers} static samplers, supplied {resources} resources"
    );
    for (offset, write) in [(0x20, false), (0x80, true)] {
        ensure!(
            descriptors
                .iter()
                .any(|d| d.source == ResourcePath::user(2, offset)
                    && d.kind == DescKind::StorageBuffer
                    && d.writable == write),
            "CS{ordinal} missing or reversed USER[2]+{offset:#x} role"
        );
    }
    if ordinal == 1126 {
        // Match every binding against the mounted table before resolving
        // resources. Removal by path in record rejects duplicate sources.
        for d in descriptors {
            let path = &d.source;
            let valid = match (&d.kind, path.user_sgpr, path.chain.as_slice(), path.byte) {
                (DescKind::StorageBuffer, 2, [], 0 | 0x10 | 0x20 | 0x30 | 0x40 | 0x50)
                | (DescKind::StorageBuffer, 2, [(0xa0 | 0xa8 | 0xb0 | 0xb8 | 0xc0, false)], 0)
                | (DescKind::StorageBuffer, 0, [], 0x2c0 | 0x300) => !d.writable,
                (DescKind::StorageBuffer, 2, [], 0x60 | 0x70 | 0x80 | 0x90)
                | (
                    DescKind::TexelBuffer {
                        storage: true,
                        comp: Comp::Uint,
                    },
                    0,
                    [],
                    0x17b0,
                ) => d.writable,
                _ => false,
            };
            ensure!(
                valid && !path.dynamic,
                "CS1126 unexpected trail descriptor {d:?}"
            );
        }
    }
    Ok(())
}

// 01360326 loads F4BEF167. 01360347 selects the manager+29508h
// CPU table with one 128-byte row per entry.
fn check_main_table(stride: u32, bytes: u64) -> Result<()> {
    ensure!(
        stride == 128 && bytes != 0 && bytes % 128 == 0,
        "particle MAIN_RESOURCES expected 128-byte rows, stride={stride} range={bytes}"
    );
    Ok(())
}

fn disjoint(a: vk::DescriptorBufferInfo, buffer: vk::Buffer, offset: u64, range: u64) -> bool {
    a.buffer != buffer
        || a.offset
            .checked_add(a.range)
            .is_some_and(|end| end <= offset)
        || offset.checked_add(range).is_some_and(|end| end <= a.offset)
}

pub(super) fn check_arguments(
    offset: u64,
    base: u64,
    size: u64,
    writes: &[(NativeBinding, bool)],
    buffer: vk::Buffer,
) -> Result<()> {
    // The slot is 32 bytes, of which Vulkan reads the first three dwords.
    ensure!(
        offset % 32 == 0 && offset.checked_add(12).is_some_and(|end| end <= size),
        "particle emitter invalid CS1124 slot offset {offset} in {size} bytes"
    );
    let start = base
        .checked_add(offset)
        .context("particle emitter argument offset overflow")?;
    let end = start
        .checked_add(12)
        .context("particle emitter argument end overflow")?;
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
                    "particle emitter output aliases its indirect arguments"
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
    image: Option<(vk::ImageView, vk::Format)>,
    grid: vk::BufferView,
) -> Result<()> {
    let mut image_seen = false;
    let mut grid_seen = false;
    for (n, write) in endpoints {
        match n {
            NativeBinding::Image { view, format, .. } => {
                ensure!(
                    !*write && !image_seen && Some((*view, *format)) == image,
                    "particle emitter mismatched sample {n:?}"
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
                        "particle emitter unbound endpoint {n:?}"
                    );
                    let v =
                        startup_texel_views::provide(n, vk::DescriptorType::STORAGE_TEXEL_BUFFER)?;
                    ensure!(
                        v.view == grid,
                        "particle emitter temporal grid view changed"
                    );
                    grid_seen = true;
                }
            }
        }
    }
    ensure!(
        image_seen == image.is_some() && grid_seen && buffers.iter().all(|(_, write)| !*write),
        "particle emitter missing image, temporal grid or storage output access"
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
                    !*write || disjoint(b, *buffer, *offset, *range),
                    "particle emitter upload overlaps writable buffer"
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
    let ordinal = code.key.ordinal;
    ensure!(
        code.stage == Stage::Compute && code.key.family == 5,
        "invalid emitter CS{ordinal}"
    );
    emitter_layout(ordinal, &code.descriptors, resources.len())?;
    let key = crate::startup_output::active_frame_generation()?;
    let mut bindings = Vec::with_capacity(resources.len());
    let mut strides = BTreeMap::new();
    let mut buffers = Vec::with_capacity(18);
    let mut sample = None;
    let mut grid = None;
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
            .with_context(|| format!("CS{ordinal} missing or repeated binding {name}"))?;
        ensure!(
            strides.insert(d.binding, stride).is_none(),
            "CS{ordinal} duplicate binding {}",
            d.binding
        );
        match (&d.kind, resource, d.writable) {
            (DescKind::StorageBuffer, Resource::Buffer(b), write) => {
                ensure!(
                    b.buffer != vk::Buffer::null()
                        && b.range != 0
                        && b.range != vk::WHOLE_SIZE
                        && b.offset.checked_add(b.range).is_some(),
                    "CS{ordinal} invalid window {name}"
                );
                if d.source == ResourcePath::user(2, 0x20) {
                    check_main_table(stride, b.range)?;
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
                    "CS{ordinal} invalid sample {name}"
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
                    "CS{ordinal} invalid grid {name}"
                );
            }
            _ => bail!("CS{ordinal} unexpected resource for {d:?}"),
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
        "CS{ordinal} unused resources {:?}",
        resources.keys()
    );
    if ordinal == 1125 {
        ensure!(sample.is_some(), "CS1125 missing sample");
    }
    validate_access(
        endpoints,
        buffers,
        sample,
        grid.with_context(|| format!("CS{ordinal} missing grid"))?,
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
            .with_context(|| format!("CS{ordinal} unresolved scalar {f:?}"))?;
        *push
            .get_mut(f.at as usize)
            .with_context(|| format!("CS{ordinal} push offset out of range"))? = *stride;
    }
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key),
            "CS{ordinal} recording generation changed"
        );
        match &launch {
            Launch::Direct(x) => prepared.validate_dispatch(rec, [*x, 1, 1])?,
            Launch::Indirect(args, usage, offset) => {
                prepared.validate_indirect(rec, args, *usage, *offset)?
            }
        }
        (rec.retain)(prepared.clone())?;
        depth_processing_access::prepare_access(rec, image, endpoints, None)
            .with_context(|| format!("CS{ordinal} resource access"))?;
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

    fn emitter_descriptors(sprite: bool) -> Vec<Descriptor> {
        let mut rows = Vec::new();
        let mut add = |source, kind, writable| {
            rows.push(Descriptor {
                set: 0,
                binding: rows.len() as u32,
                kind,
                source,
                writable,
                detail: sv_shader::BindingDetail::Single,
            });
        };
        for offset in (0..=0x50).step_by(16) {
            add(
                ResourcePath::user(2, offset),
                DescKind::StorageBuffer,
                false,
            );
        }
        let base = if sprite { 0xd0 } else { 0xa0 };
        for offset in (base..=base + 32).step_by(8) {
            let mut path = ResourcePath::user(2, 0);
            path.chain.push((offset, false));
            add(path, DescKind::StorageBuffer, false);
        }
        for offset in [0x2c0, 0x300] {
            add(
                ResourcePath::user(0, offset),
                DescKind::StorageBuffer,
                false,
            );
        }
        let writes = if sprite { 0x80..=0xc0 } else { 0x60..=0x90 };
        for offset in writes.step_by(16) {
            add(ResourcePath::user(2, offset), DescKind::StorageBuffer, true);
        }
        add(
            ResourcePath::user(0, 0x17b0),
            DescKind::TexelBuffer {
                storage: true,
                comp: Comp::Uint,
            },
            true,
        );
        if sprite {
            add(
                ResourcePath::user(2, 0x60),
                DescKind::SampledImage {
                    dim: sv_shader::ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float,
                },
                false,
            );
            add(
                ResourcePath::user(u16::MAX, 0),
                DescKind::Sampler {
                    static_words: Some([0; 4]),
                },
                false,
            );
        }
        rows
    }

    #[test]
    fn first_walk_layouts_are_not_interchangeable() {
        let mut sprite = emitter_descriptors(true);
        let trail = emitter_descriptors(false);
        assert!(emitter_layout(1125, &sprite, 20).is_ok());
        assert!(emitter_layout(1126, &trail, 18).is_ok());
        assert!(emitter_layout(1125, &trail, 18).is_err());
        assert!(emitter_layout(1126, &sprite, 20).is_err());
        assert!(emitter_layout(1127, &trail, 18).is_err());
        assert!(emitter_layout(1126, &trail, 17).is_err());
        sprite.last_mut().unwrap().kind = DescKind::StorageBuffer;
        assert!(emitter_layout(1125, &sprite, 20).is_err());
    }

    #[test]
    fn first_walk_writes_are_distinct_from_the_cpu_table() {
        for (ordinal, count) in [(1125, 20), (1126, 18)] {
            let mut rows = emitter_descriptors(ordinal == 1125);
            for d in &mut rows {
                if d.source == ResourcePath::user(2, 0x20)
                    || d.source == ResourcePath::user(2, 0x80)
                {
                    d.writable = !d.writable;
                }
            }
            // The number of writes still matches even though the roles are reversed.
            assert!(emitter_layout(ordinal, &rows, count).is_err());
        }
        let mut trail = emitter_descriptors(false);
        trail.last_mut().unwrap().kind = DescKind::StorageBuffer;
        assert!(emitter_layout(1126, &trail, 18).is_err());
    }

    #[test]
    fn main_table_needs_complete_rows_and_disjoint_upload_storage() {
        use ash::vk::Handle;
        assert!(check_main_table(128, 256).is_ok());
        assert!(check_main_table(8, 256).is_err());
        assert!(check_main_table(128, 255).is_err());
        assert!(check_main_table(128, 0).is_err());
        let buffer = vk::Buffer::from_raw(1);
        let table = vk::DescriptorBufferInfo::default()
            .buffer(buffer)
            .offset(128)
            .range(256);
        assert!(!disjoint(table, buffer, 128, 256));
        assert!(!disjoint(table, buffer, 0, 129));
        assert!(!disjoint(table, buffer, 383, 256));
        assert!(disjoint(table, buffer, 0, 128));
        assert!(disjoint(table, buffer, 384, 256));
        assert!(disjoint(table, vk::Buffer::from_raw(2), 128, 256));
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
