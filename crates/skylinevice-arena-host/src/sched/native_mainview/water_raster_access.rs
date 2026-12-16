//! WMG raster input dependencies. The caller owns attachment transitions and
//! retains the complete draw (including all views) through submission retirement.
use super::water_raster_resources::Inputs;
use crate::{
    native_lighting::{record::Access as LightAccess, tile_bank},
    startup_reader_chokes::{self as chokes, ImageRole, Lease, NativeBinding, Recording},
    startup_reader_draws::{BufferSlice, MOUNTED_TXD_SAMPLE_OWNER},
    startup_sv_pixel_binding::binder::BindPlan,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, AccessFlags2 as Access, DescriptorType as Ty, PipelineStageFlags2 as Stage};
use std::collections::HashMap;
use sv_frame::resource_access::{AccessState, AspectClass, SubRange, Want};
use sv_prim::startup_prim_texfamily::STREAMED_OWNER;

fn shaders() -> Stage {
    Stage::VERTEX_SHADER | Stage::FRAGMENT_SHADER
}

// View::transition retains the dictionary upload or calls use_image to
// validate and retain a streamed mip suffix after the feedback check.
fn needs_light_producer_check(owner: &str) -> bool {
    !matches!(owner, MOUNTED_TXD_SAMPLE_OWNER | STREAMED_OWNER)
}

fn dependency(
    buffer: vk::Buffer,
    offset: u64,
    size: u64,
    stage: Stage,
    access: Access,
) -> Result<vk::BufferMemoryBarrier2<'static>> {
    ensure!(
        buffer != vk::Buffer::null() && size > 0 && offset.checked_add(size).is_some(),
        "invalid water buffer dependency {buffer:?}+{offset:#x} size {size:#x}"
    );
    Ok(vk::BufferMemoryBarrier2::default()
        .buffer(buffer)
        .offset(offset)
        .size(size)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(Stage::COMPUTE_SHADER | Stage::ALL_TRANSFER | Stage::HOST)
        .src_access_mask(Access::SHADER_STORAGE_WRITE | Access::TRANSFER_WRITE | Access::HOST_WRITE)
        .dst_stage_mask(stage)
        .dst_access_mask(access))
}

struct View<'a> {
    handle: vk::Image,
    format: vk::Format,
    dimensions: Option<(u32, u32)>,
    range: vk::ImageSubresourceRange,
    lease: &'a Lease,
    storage: bool,
    native: Option<&'a NativeBinding>,
}

impl<'a> View<'a> {
    fn native(n: &'a NativeBinding, storage: bool) -> Result<Self> {
        let NativeBinding::Image {
            image,
            format,
            dimensions,
            range,
            lease,
            ..
        } = n
        else {
            bail!("buffer in water image bank")
        };
        let mut range = *range;
        if range.level_count == vk::REMAINING_MIP_LEVELS {
            range.level_count = dimensions
                .0
                .checked_sub(range.base_mip_level)
                .context("invalid water mip base")?;
        }
        if range.layer_count == vk::REMAINING_ARRAY_LAYERS {
            range.layer_count = dimensions
                .1
                .checked_sub(range.base_array_layer)
                .context("invalid water layer base")?;
        }
        ensure!(
            range.level_count > 0
                && range.layer_count > 0
                && range
                    .base_mip_level
                    .checked_add(range.level_count)
                    .is_some_and(|n| n <= dimensions.0)
                && range
                    .base_array_layer
                    .checked_add(range.layer_count)
                    .is_some_and(|n| n <= dimensions.1),
            "water view {range:?} exceeds backing {dimensions:?}"
        );
        Ok(Self {
            handle: *image,
            format: *format,
            dimensions: Some(*dimensions),
            range,
            lease,
            storage,
            native: Some(n),
        })
    }

    fn subrange(&self) -> SubRange {
        let r = self.range;
        SubRange {
            mip0: r.base_mip_level,
            mips: r.level_count,
            layer0: r.base_array_layer,
            layers: r.layer_count,
            aspect: if r.aspect_mask == vk::ImageAspectFlags::COLOR {
                AspectClass::Color
            } else {
                AspectClass::DepthStencil
            },
        }
    }

    fn require_producer(&self, image: usize) -> Result<bool> {
        let handle = self.handle;
        let sub = self.subrange();
        let uniform = chokes::tracked_whole_access(image, handle)?
            .is_some_and(|s| s.layout != vk::ImageLayout::UNDEFINED);
        if !uniform {
            // Neither sampling nor the D375 atomic can discard old contents.
            let runs = chokes::tracked_runs(image, handle)?;
            let mut covered = 0u64;
            for (m, n, l, k, layout) in runs {
                if layout.is_some_and(|s| s != vk::ImageLayout::UNDEFINED) {
                    let mips = (m + n).min(sub.end_mip()).saturating_sub(m.max(sub.mip0));
                    let layers = (l + k)
                        .min(sub.end_layer())
                        .saturating_sub(l.max(sub.layer0));
                    covered += u64::from(mips) * u64::from(layers);
                }
            }
            ensure!(
                covered == u64::from(sub.mips) * u64::from(sub.layers),
                "raster image {handle:?} lacks tracked producer for {sub:?}"
            );
        }
        Ok(uniform)
    }

    fn transition(&self, rec: &mut Recording<'_>, image: usize) -> Result<()> {
        if let Some(
            binding @ NativeBinding::Image {
                owner, role, usage, ..
            },
        ) = self.native
        {
            if *owner == MOUNTED_TXD_SAMPLE_OWNER {
                // As in prepare_reads, the immutable dictionary lease carries
                // the eager upload's final sampled barrier on this queue.
                ensure!(
                    !self.storage
                        && *role == ImageRole::Sampled
                        && *usage == vk::ImageUsageFlags::SAMPLED,
                    "invalid immutable water dictionary view"
                );
                return (rec.retain)(self.lease.clone());
            }
            if *owner == STREAMED_OWNER {
                // Only the upload owner can attest a partially uploaded mip suffix.
                ensure!(!self.storage, "storage use of a streamed texture");
                return chokes::use_image(rec, image, binding, chokes::ImageUse::Sampled);
            }
        }

        let handle = self.handle;
        if !chokes::image_tracked(image, handle)? {
            chokes::drain_first_init_of(rec, image, handle)?;
        }
        // A placed alias carries view dimensions only. A uniform tracker can
        // transition the entire backing without guessing its mip count.
        let uniform = self.require_producer(image)?;
        let state = if self.storage {
            AccessState {
                layout: vk::ImageLayout::GENERAL,
                stage: shaders(),
                access: Access::SHADER_STORAGE_READ | Access::SHADER_STORAGE_WRITE,
            }
        } else {
            AccessState {
                layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                stage: shaders(),
                access: Access::SHADER_SAMPLED_READ,
            }
        };
        chokes::apply_image_access(
            rec,
            image,
            handle,
            self.format,
            self.dimensions,
            (self.dimensions.is_some() || !uniform).then(|| self.subrange()),
            Want::State(state),
            self.lease,
        )?;
        Ok(())
    }
}

pub(crate) fn prepare(
    rec: &mut Recording<'_>,
    image: usize,
    inputs: &Inputs,
    plan: &BindPlan,
    targets: &[NativeBinding],
    args: Option<&BufferSlice>,
) -> Result<()> {
    let args = args.map(|a| vk::DescriptorBufferInfo {
        buffer: a.buffer,
        offset: a.offset,
        range: a.range,
    });
    prepare_inputs(rec, image, inputs, plan, targets, args, &[])
}

pub(super) fn prepare_tiled(
    rec: &mut Recording<'_>,
    image: usize,
    inputs: &Inputs,
    plan: &BindPlan,
    targets: &[NativeBinding],
    args: vk::DescriptorBufferInfo,
    lights: &tile_bank::Inputs,
) -> Result<()> {
    prepare_inputs(
        rec,
        image,
        inputs,
        plan,
        targets,
        Some(args),
        &lights.textures,
    )
}

fn prepare_inputs(
    rec: &mut Recording<'_>,
    image: usize,
    inputs: &Inputs,
    plan: &BindPlan,
    targets: &[NativeBinding],
    args: Option<vk::DescriptorBufferInfo>,
    textures: &[(LightAccess, vk::ImageViewType)],
) -> Result<()> {
    let descriptor = |id| {
        plan.bindings
            .iter()
            .find(|b| b.binding == id)
            .map(|b| b.ty)
            .with_context(|| format!("missing water binding {id}"))
    };
    let storage = |id| match descriptor(id)? {
        Ty::SAMPLED_IMAGE => Ok(false),
        Ty::STORAGE_IMAGE => Ok(true),
        ty => bail!("invalid water image {id} descriptor {ty:?}"),
    };
    let mut buffers = Vec::new();
    if let Some(args) = args {
        buffers.push(dependency(
            args.buffer,
            args.offset,
            args.range,
            Stage::DRAW_INDIRECT,
            Access::INDIRECT_COMMAND_READ,
        )?);
    }
    let mut views = Vec::new();
    for (&id, n) in &inputs.native {
        match n {
            NativeBinding::Image { .. } => views.push(View::native(n, storage(id)?)?),
            NativeBinding::Buffer {
                buffer,
                offset,
                range,
                ..
            } => {
                let access = match descriptor(id)? {
                    Ty::STORAGE_BUFFER => Access::SHADER_STORAGE_READ,
                    Ty::UNIFORM_TEXEL_BUFFER => Access::SHADER_SAMPLED_READ,
                    ty => bail!("invalid raster buffer binding {id} descriptor {ty:?}"),
                };
                buffers.push(dependency(*buffer, *offset, *range, shaders(), access)?);
            }
        }
    }
    if let Some((id, pairs)) = &inputs.pairs {
        ensure!(
            descriptor(*id)? == Ty::UNIFORM_TEXEL_BUFFER,
            "invalid water pair binding {id}"
        );
        let r = pairs.range;
        buffers.push(dependency(
            r.buffer,
            r.offset,
            r.range,
            shaders(),
            Access::SHADER_SAMPLED_READ,
        )?);
    }
    for (&id, v) in &inputs.placed {
        views.push(View {
            handle: v.image,
            format: v.format,
            dimensions: None,
            range: v.range,
            lease: &v.lease,
            storage: storage(id)?,
            native: None,
        });
    }
    if let Some(bank) = &inputs.bank {
        for sample in &bank.samples {
            views.push(View::native(sample, false)?);
        }
    }

    // Mirror record::Access::preflight_read before any generic transition
    // could initialise a missing light producer. The packet owns these views.
    let mut frame = None;
    for (index, (source, _)) in textures.iter().enumerate() {
        let LightAccess::Image {
            publication,
            binding,
            dimensions,
            stage,
            access,
            layout,
            reads_old: true,
        } = source
        else {
            bail!("PS6175 light texture {index} is not an image read")
        };
        let key = rec.key.context("missing light recording generation")?;
        ensure!(
            publication.frame.publication == u64::from(key.epoch())
                && stage.contains(Stage::FRAGMENT_SHADER)
                && *access == Access::SHADER_SAMPLED_READ
                && *layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            "PS6175 stale or incompatible light texture {index}"
        );
        source.validate(*frame.get_or_insert(publication.frame))?;
        let view = View::native(binding, false)?;
        ensure!(
            view.dimensions == Some((dimensions[0], dimensions[1])),
            "PS6175 light texture {index} backing dimensions changed"
        );
        if matches!(binding, NativeBinding::Image { owner, .. } if needs_light_producer_check(owner)) {
            view.require_producer(image)
                .with_context(|| format!("PS6175 light texture {index}"))?;
        }
        views.push(view);
    }

    // Reject feedback before touching any tracker or emitting a barrier.
    let mut roles = HashMap::new();
    for target in targets {
        let NativeBinding::Image { image, .. } = target else {
            bail!("buffer as water target")
        };
        ensure!(
            roles.insert(*image, true).is_none(),
            "aliased water targets {image:?}"
        );
    }
    for v in &views {
        if let Some(written) = roles.insert(v.handle, v.storage) {
            ensure!(
                !written && !v.storage,
                "water descriptor/attachment or storage alias {:?}",
                v.handle
            );
        }
    }
    let mut failures = Vec::new();
    for v in &views {
        if let Err(e) = v.transition(rec, image) {
            failures.push(format!(
                "{:?} {:?} storage={}: {e:#}",
                v.handle, v.format, v.storage
            ));
        }
    }
    ensure!(
        failures.is_empty(),
        "water raster input dependencies {failures:?}"
    );
    // SAFETY: outside rendering on the same primary after the compute cull.
    // The acquired slices and writer-backed pair view remain live until retirement.
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&buffers),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER;

    #[test]
    fn only_dictionary_and_streamed_light_views_defer_to_upload_owners() {
        assert!(!needs_light_producer_check(MOUNTED_TXD_SAMPLE_OWNER));
        assert!(!needs_light_producer_check(STREAMED_OWNER));
        assert!(needs_light_producer_check(PLACEHOLDER_OWNER));
        assert!(needs_light_producer_check("texfamily"));
        assert!(needs_light_producer_check("unknown"));
    }
}
