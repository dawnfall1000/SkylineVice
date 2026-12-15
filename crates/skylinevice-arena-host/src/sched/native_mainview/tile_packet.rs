//! One material dispatch. Bind by reflected origin, never by enumeration order.
use super::{tile_image_bind, tile_texels};
use crate::{
    startup_deferred_tiled_vk::{
        Binding, PreparedTiledBindings, Resource, StageBindings, TiledPipeline,
    },
    startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_shader::{DescKind, Lowered, ResourcePath};

pub(super) type Inputs = BTreeMap<ResourcePath, NativeBinding>;

pub(super) struct Packet {
    prepared: Arc<PreparedTiledBindings>,
    groups: [u32; 3],
    images: Vec<(NativeBinding, bool)>,
}
fn bind(
    base: usize,
    path: &ResourcePath,
    item: &NativeBinding,
    kind: &DescKind,
) -> Result<(Resource, Lease)> {
    match kind {
        DescKind::SampledImage { .. } => tile_image_bind::resource(item, false),
        DescKind::StorageImage { .. } => tile_image_bind::resource(item, true),
        DescKind::TexelBuffer { storage, .. } => {
            let pair = *path == ResourcePath::user(0, 0xc0);
            ensure!(
                matches!(item,NativeBinding::Buffer{format:Some(f),..} if (*f==vk::Format::R16G16_UINT)==pair),
                "wrong texel window {item:?}"
            );
            tile_texels::resource(base, item, *storage)
        }
        DescKind::StorageBuffer => {
            let NativeBinding::Buffer {
                buffer,
                offset,
                range,
                shader_offset: 0,
                lease,
                ..
            } = item
            else {
                bail!("unrepresentable tile storage buffer {item:?}")
            };
            Ok((
                Resource::Buffer(
                    vk::DescriptorBufferInfo::default()
                        .buffer(*buffer)
                        .offset(*offset)
                        .range(*range),
                ),
                lease.clone(),
            ))
        }
        _ => bail!("unexpected material descriptor {kind:?}"),
    }
}

pub(super) fn prepare(
    base: usize,
    shader: &Lowered,
    pipeline: &Arc<TiledPipeline>,
    mut inputs: Inputs,
    groups: [u32; 3],
    scratch: Option<vk::Image>,
) -> Result<Packet> {
    let mut bindings = Vec::new();
    let mut images = Vec::new();
    let mut errors = Vec::new();
    let mut strides = BTreeMap::new();
    let mut aliases = BTreeMap::new();
    for d in &shader.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let source = &d.source;
        let result = (|| -> Result<()> {
            let item = inputs.remove(source).context("missing material binding")?;
            let (resource, lease) = bind(base, source, &item, &d.kind)?;
            if let NativeBinding::Buffer {
                element_stride: Some(stride),
                ..
            } = &item
            {
                strides.insert(d.binding, *stride);
            }
            if let NativeBinding::Image { image, .. } = &item {
                let storage = matches!(d.kind, DescKind::StorageImage { .. });
                ensure!(storage == d.writable, "unexpected image access");
                if let Some(previous) = aliases.insert(*image, storage) {
                    ensure!(!previous && !storage, "material write alias {image:?}");
                }
                if Some(*image) != scratch {
                    images.push((item, storage));
                }
            }
            bindings.push(Binding {
                source: source.clone(),
                binding: d.binding,
                resource,
                lease,
            });
            Ok(())
        })();
        if let Err(e) = result {
            errors.push(format!("{}: {e:#}", source.key()))
        }
    }
    ensure!(
        errors.is_empty() && inputs.is_empty(),
        "material inputs {errors:?} unused {:?}",
        inputs.keys()
    );
    let mut push = vec![0; shader.push.dwords as usize];
    for field in &shader.push.fields {
        // Both pinned stages load descriptor pointers from USER0/2. Those
        // addresses do not become native push constants.
        if field.name == "user" {
            continue;
        }
        let id: u32 = field
            .name
            .strip_prefix("buffer_stride_")
            .context("unknown material scalar")?
            .parse()?;
        ensure!(field.dwords == 1, "material scalar size");
        *push
            .get_mut(field.at as usize)
            .context("invalid material push offset")? = *strides
            .get(&id)
            .with_context(|| format!("missing stride for binding {id}"))?;
    }
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    Ok(Packet {
        prepared,
        images,
        groups,
    })
}

impl Packet {
    pub(super) fn validate(&self, rec: &Recording<'_>) -> Result<()> {
        self.prepared.validate_dispatch(rec, self.groups)
    }

    /// Check only the first pass. Reduction sources are proved by matching
    /// the first pass's writes before either dispatch is recorded.
    pub(super) fn ready(&self, rec: &mut Recording<'_>, base: usize) -> Result<()> {
        let mut missing = Vec::new();
        for (item, storage) in &self.images {
            let NativeBinding::Image { image, owner, .. } = item else {
                unreachable!()
            };
            if !storage
                && !chokes::image_tracked(base, *image)?
                && !chokes::drain_first_init_of(rec, base, *image)?
            {
                missing.push(format!("{owner} {image:?}"));
            }
        }
        ensure!(
            missing.is_empty(),
            "uninitialized material reads {missing:?}"
        );
        Ok(())
    }

    /// Caller holds the MV-08 primary outside rendering. Scratch uses
    /// explicit seed and restore barriers outside the shared tracker.
    pub(super) unsafe fn encode(&self, rec: &mut Recording<'_>, base: usize) -> Result<()> {
        for (item, storage) in &self.images {
            tile_image_bind::transition(rec, base, item, *storage)?;
        }
        unsafe { self.prepared.dispatch(rec, self.groups) }
    }
}
