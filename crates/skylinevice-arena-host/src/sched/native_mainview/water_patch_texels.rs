//! Typed endpoints for WMG_GeneratePatches. Keep the actual transfer
//! destination for work and the engine output allocation for later readers.
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::{self, Lease, NativeBinding},
    startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::{startup_prim_misc as misc, startup_prim_rawview as raw};

pub(super) struct Endpoint {
    pub resource: Resource,
    pub lease: Lease,
    pub range: vk::DescriptorBufferInfo,
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    record: usize,
    count: u32,
    storage: bool,
    pass: u16,
) -> Result<Endpoint> {
    let role = if storage { Role::Write } else { Role::Work };
    endpoint(m, image, record, count, role, pass)
}

/// 062CF502: CS2909 USER2+0 reads the sampled alias at block->root(+8)+28h.
/// The direct writer at block+10h proves the typed allocation and lifetime.
pub(super) fn read_patches(
    m: &dyn TitleMemory,
    image: usize,
    record: usize,
    writer: usize,
    count: u32,
    pass: u16,
) -> Result<Endpoint> {
    endpoint(
        m,
        image,
        writer,
        count,
        Role::Read { sampled: record },
        pass,
    )
}

#[derive(Clone, Copy)]
enum Role {
    Work,
    Write,
    Read { sampled: usize },
}

fn endpoint(
    m: &dyn TitleMemory,
    image: usize,
    record: usize,
    count: u32,
    role: Role,
    pass: u16,
) -> Result<Endpoint> {
    ensure!(record != 0 && count != 0, "missing water texel window");
    let storage = matches!(role, Role::Write);
    let patches = !matches!(role, Role::Work);
    let ty = if storage {
        vk::DescriptorType::STORAGE_TEXEL_BUFFER
    } else {
        vk::DescriptorType::UNIFORM_TEXEL_BUFFER
    };
    let (root, format, stride) = if patches {
        let v = raw::acquire(image, record)?.context("missing water patch raw view")?;
        ensure!(
            matches!(
                v.shape.class,
                raw::ViewClass::Typed {
                    engine_format: 0x11,
                    format: vk::Format::R32G32_UINT,
                    stride: 8
                }
            ) && v.shape.records == count,
            "water patch output shape {:?}",
            v.shape
        );
        (v.root, vk::Format::R32G32_UINT, 8)
    } else {
        // 01345209 copies one dword per group. Read the packed word
        // without converting its two halfwords to floating point.
        let root = m.u64_at(record + 8)? as usize;
        ensure!(
            root != 0
                && m.u64_at(root + 0x28)? as usize == record
                && m.u16_at(root + 12)? & 0xfff == 4,
            "water work root mismatch"
        );
        (root, vk::Format::R32_UINT, 4)
    };
    let mut binding = startup_reader_chokes::resolve_binding(image, record)?
        .context("unresolved water texel alias")?;
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        format: declared,
        element_stride,
        ..
    } = &mut binding
    else {
        bail!("image in water buffer slot")
    };
    let bytes = u64::from(count) * u64::from(stride);
    ensure!(
        *offset == 0
            && *shader_offset == 0
            && *range >= bytes
            && (!patches || *range == bytes)
            && element_stride.is_none_or(|s| s == stride)
            && declared.is_none_or(|f| f == format),
        "water texel window {offset}+{range} bias={shader_offset} declared={declared:?} stride={element_stride:?} expected {count}x{stride}"
    );
    *range = bytes;
    *declared = Some(format);
    let info = vk::DescriptorBufferInfo::default()
        .buffer(*buffer)
        .range(bytes);
    let sampled_lease = if let Role::Read { sampled } = role {
        ensure!(
            sampled != 0
                && root != 0
                && m.u64_at(root.checked_add(0x28).context("patch root overflow")?)? as usize
                    == sampled
                && m.u64_at(
                    sampled
                        .checked_add(8)
                        .context("sampled patch record overflow")?
                )? as usize
                    == root,
            "CS2909 sampled record {sampled:#x} does not match patch root {root:#x}"
        );
        let NativeBinding::Buffer {
            buffer,
            offset,
            range,
            shader_offset,
            element_stride,
            format: declared,
            lease,
            ..
        } = startup_reader_chokes::resolve_binding(image, sampled)?
            .context("unresolved CS2909 sampled patch view")?
        else {
            bail!("image in CS2909 patch buffer slot")
        };
        ensure!(
            buffer == info.buffer
                && offset == info.offset
                && range == info.range
                && shader_offset == 0
                && element_stride.is_none_or(|s| s == stride)
                && declared.is_none_or(|f| f == format),
            "CS2909 sampled patch window {buffer:?} {offset}+{range} bias={shader_offset} stride={element_stride:?} format={declared:?} differs from writer {info:?}"
        );
        Some(lease)
    } else {
        None
    };
    let view = if let Some((id, first, last)) =
        sv_prim::startup_prim_keyedtarget::transient_buffer_interval(image, root)
    {
        let placed = sv_prim::startup_prim_keyedtarget::acquire_transient_buffer(image, root, pass)
            .with_context(|| format!("patch buffer {id} interval {first}..={last} range {pass}"))?;
        let owner = placed.lease();
        let alias = raw::acquire(image, record)?.context("missing keyed patch view")?;
        ensure!(
            patches
                && alias.root == root
                && placed.buffer == info.buffer
                && placed.size == bytes
                && placed.stride == stride
                && placed.engine_format == 0x11
                && placed.usage().contains(
                    vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                        | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                )
                && alias.backing_generation
                    == std::sync::Arc::as_ptr(&owner).cast::<()>().addr() as u64,
            "keyed patch view changed at range {pass} id={id} size={} stride={} format={:#x}",
            placed.size,
            placed.stride,
            placed.engine_format
        );
        startup_texel_views::mark_texel_capable(placed.buffer, std::sync::Arc::downgrade(&owner));
        startup_texel_views::provide(&binding, ty)?
    } else {
        let (allocation, size) = match misc::copy_root(image, root)? {
            Some(found) => found,
            None => sv_prim::startup_rawview_pool::copy_root(image, root)?
                .context("water root has no owned texel allocation")?,
        };
        ensure!(size >= bytes, "short water texel allocation");
        startup_texel_views::provide_owned(&binding, ty, &allocation)?
    };
    Ok(Endpoint {
        resource: Resource::Texel {
            view: view.view,
            format,
            comp: sv_shader::Comp::Uint,
            components: if patches { 2 } else { 1 },
            storage,
        },
        lease: match sampled_lease {
            Some(sampled) => std::sync::Arc::new((view.lease, sampled)),
            None => view.lease,
        },
        range: info,
    })
}
