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
    ensure!(record != 0 && count != 0, "missing water texel window");
    let (root, format, stride, ty) = if storage {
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
        (
            v.root,
            vk::Format::R32G32_UINT,
            8,
            vk::DescriptorType::STORAGE_TEXEL_BUFFER,
        )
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
        (
            root,
            vk::Format::R32_UINT,
            4,
            vk::DescriptorType::UNIFORM_TEXEL_BUFFER,
        )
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
            && (!storage || *range == bytes)
            && element_stride.is_none_or(|s| s == stride)
            && declared.is_none_or(|f| f == format),
        "water texel window {offset}+{range} bias={shader_offset} declared={declared:?} stride={element_stride:?} expected {count}x{stride}"
    );
    *range = bytes;
    *declared = Some(format);
    let info = vk::DescriptorBufferInfo::default()
        .buffer(*buffer)
        .range(bytes);
    let view = if let Some((id, first, last)) =
        sv_prim::startup_prim_keyedtarget::transient_buffer_interval(image, root)
    {
        let placed = sv_prim::startup_prim_keyedtarget::acquire_transient_buffer(image, root, pass)
            .with_context(|| format!("patch buffer {id} interval {first}..={last} range {pass}"))?;
        let owner = placed.lease();
        let alias = raw::acquire(image, record)?.context("missing keyed patch view")?;
        ensure!(
            storage && alias.root == root && placed.buffer == info.buffer
                && placed.size == bytes && placed.stride == stride
                && placed.engine_format == 0x11
                && placed.usage().contains(vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER)
                && alias.backing_generation == std::sync::Arc::as_ptr(&owner).cast::<()>().addr() as u64,
            "keyed patch view changed at range {pass} id={id} size={} stride={} format={:#x}",
            placed.size, placed.stride, placed.engine_format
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
            components: if storage { 2 } else { 1 },
            storage,
        },
        lease: view.lease,
        range: info,
    })
}
