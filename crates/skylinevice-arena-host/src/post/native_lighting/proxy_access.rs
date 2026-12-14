//! Access ranges for the exact bindings retained by a lighting proxy draw.
use super::{
    proxy_pixel::PixelInputs,
    record::{Access, Publication},
};
use crate::{
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{Comp, DescKind, Descriptor, ResourcePath};

pub(super) fn access(
    publication: Publication,
    stage: usize,
    d: &Descriptor,
    b: &Binding,
    inputs: &PixelInputs<'_>,
    native: Option<NativeBinding>,
) -> Result<Access> {
    let stage = match stage {
        0 => vk::PipelineStageFlags2::VERTEX_SHADER,
        1 => vk::PipelineStageFlags2::FRAGMENT_SHADER,
        _ => bail!("invalid proxy stage {stage}"),
    };
    ensure!(
        b.source == d.source && b.binding == d.binding,
        "proxy binding differs from descriptor {:?}",
        d.source
    );
    let fragment = stage == vk::PipelineStageFlags2::FRAGMENT_SHADER;
    let read = vk::AccessFlags2::SHADER_STORAGE_READ;
    let write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let sampled = vk::AccessFlags2::SHADER_SAMPLED_READ;
    match (b.resource, &d.kind) {
        (Resource::Buffer(info), DescKind::StorageBuffer) => Ok(Access::Buffer {
            publication,
            info,
            usage: vk::BufferUsageFlags::STORAGE_BUFFER,
            texel_view: None,
            stage,
            // Writable proxy buffers include atomic read-modify-write operations.
            access: if d.writable { read | write } else { read },
            lease: b.lease.clone(),
        }),
        (
            Resource::Texel {
                view,
                storage: false,
                comp,
                ..
            },
            DescKind::TexelBuffer {
                storage: false,
                comp: expected,
            },
        ) if fragment && !d.writable && comp == *expected => {
            // The opaque view was created over exactly this ring slice.
            let slice = if d.source == ResourcePath::user(0, 0x20) && comp == Comp::Uint {
                &inputs.uploads.bins
            } else if d.source == ResourcePath::user(2, 0x20) && comp == Comp::Uint {
                &inputs.uploads.flags_a
            } else if d.source == ResourcePath::user(2, 0x10) && comp == Comp::Float {
                &inputs
                    .rows
                    .context("missing proxy vector publication")?
                    .vectors
            } else {
                bail!("unknown proxy texel input {:?}", d.source)
            };
            Ok(Access::Buffer {
                publication,
                info: vk::DescriptorBufferInfo::default()
                    .buffer(slice.buffer)
                    .offset(slice.offset)
                    .range(slice.range),
                usage: vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
                texel_view: Some(view),
                stage,
                access: sampled,
                lease: b.lease.clone(),
            })
        }
        (
            Resource::Image {
                info,
                storage,
                format,
                ..
            },
            kind,
        ) if fragment => {
            let (access, reads_old) = match (kind, storage, d.writable) {
                (DescKind::SampledImage { .. }, false, false)
                    if d.source == ResourcePath::user(0, 0xc0) =>
                {
                    (sampled, true)
                }
                // PS344 PC 1458 performs image_atomic_umax on the existing value.
                (
                    DescKind::StorageImage {
                        comp: Comp::Uint, ..
                    },
                    true,
                    true,
                ) if d.source == ResourcePath::user(2, 0x90) && format == vk::Format::R32_UINT => {
                    (read | write, true)
                }
                // PS344 PC 14D4 only stores to this image.
                (DescKind::StorageImage { .. }, true, true)
                    if d.source == ResourcePath::user(2, 0x70) =>
                {
                    (write, false)
                }
                _ => bail!("unexpected proxy image {:?} at {:?}", kind, d.source),
            };
            let binding = native.context("proxy image has no native owner")?;
            let NativeBinding::Image {
                dimensions: (mips, layers),
                ..
            } = &binding
            else {
                bail!("proxy image has a buffer owner")
            };
            Ok(Access::Image {
                publication,
                dimensions: [*mips, *layers],
                binding,
                stage,
                access,
                layout: info.image_layout,
                reads_old,
            })
        }
        _ => bail!("unexpected proxy resource {:?} at {:?}", d.kind, d.source),
    }
}
