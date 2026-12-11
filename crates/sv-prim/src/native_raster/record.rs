//! Record a prepared raster draw against explicitly owned native targets.
//!
//! This service owns one dynamic-rendering scope, not the command buffer, queue
//! submission, or fence. It shares the reader's image tracker and lease sink.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use sv_frame::resource_access::{NativeAccess, Want};

use crate::startup_reader_chokes::{self as chokes, ImageRole, Lease, Recording};
use crate::startup_reader_draws::{MOUNTED_TXD_SAMPLE_OWNER, prepare_reads, record_in_scope};

use super::contract::depth_stencil_aspects;
use super::{DescriptorResource, DescriptorWrite, ImageUse, NativeBinding, NativeDraw};

#[derive(Clone, Copy)]
pub enum Load<T> {
    Load,
    Clear(T),
}

#[derive(Clone)]
pub struct ColorTarget {
    pub binding: NativeBinding,
    /// A clear is expressed in the attachment *view* format, not its backing format.
    pub load: Load<vk::ClearColorValue>,
}

#[derive(Clone)]
pub struct DepthTarget {
    pub binding: NativeBinding,
    /// Applies to all aspects of the view. A combined clear supplies both values.
    pub load: Load<vk::ClearDepthStencilValue>,
}

#[derive(Clone)]
pub struct Scope {
    /// In pipeline slot order; `None` corresponds to `vk::Format::UNDEFINED`.
    pub colors: Vec<Option<ColorTarget>>,
    /// Depth, stencil, or combined depth/stencil, according to the view format.
    pub depth: Option<DepthTarget>,
    /// Full attachment extent; every view must cover this exact area.
    pub extent: vk::Extent2D,
}

struct Attachment<'a> {
    image: vk::Image,
    format: vk::Format,
    aspects: vk::ImageAspectFlags,
    lease: &'a Lease,
    access: NativeAccess,
    info: vk::RenderingAttachmentInfo<'static>,
}

fn attachment<'a, T: Copy>(
    binding: &'a NativeBinding,
    load: Load<T>,
    clear_value: impl FnOnce(T) -> vk::ClearValue,
    expected: vk::Format,
    extent: vk::Extent2D,
    role: ImageRole,
) -> Result<Attachment<'a>> {
    let NativeBinding::Image {
        role: actual_role,
        image,
        view,
        format,
        extent: actual_extent,
        usage,
        range,
        lease,
        ..
    } = binding
    else {
        bail!("native attachment binding is a buffer");
    };
    ensure!(
        *image != vk::Image::null() && *view != vk::ImageView::null(),
        "null attachment image or view"
    );
    ensure!(
        *actual_role == role,
        "expected {role:?} attachment, got {actual_role:?}"
    );
    ensure!(
        expected != vk::Format::UNDEFINED && *format == expected,
        "attachment format {format:?} does not match pipeline format {expected:?}"
    );
    let (required_usage, aspects, access) = if role == ImageRole::Depth {
        let (depth, stencil) =
            depth_stencil_aspects(expected).context("not a depth/stencil format")?;
        let mut aspects = vk::ImageAspectFlags::empty();
        if depth {
            aspects |= vk::ImageAspectFlags::DEPTH;
        }
        if stencil {
            aspects |= vk::ImageAspectFlags::STENCIL;
        }
        (
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            aspects,
            NativeAccess::DepthAttachment,
        )
    } else {
        ensure!(
            depth_stencil_aspects(expected).is_none(),
            "depth/stencil format in a color slot"
        );
        (
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
            vk::ImageAspectFlags::COLOR,
            NativeAccess::ColorAttachment,
        )
    };
    ensure!(
        usage.contains(required_usage),
        "attachment lacks {required_usage:?} usage"
    );
    ensure!(
        range.aspect_mask == aspects,
        "attachment view aspects {:?} do not match {aspects:?}",
        range.aspect_mask
    );
    ensure!(
        range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "attachment must cover mip 0 and layer 0 only"
    );
    ensure!(
        actual_extent.width == extent.width
            && actual_extent.height == extent.height
            && actual_extent.depth == 1,
        "attachment extent {actual_extent:?} does not match scope extent {extent:?}"
    );
    let mut info = vk::RenderingAttachmentInfo::default()
        .image_view(*view)
        .image_layout(access.state().layout)
        .store_op(vk::AttachmentStoreOp::STORE);
    info = match load {
        Load::Load => info.load_op(vk::AttachmentLoadOp::LOAD),
        Load::Clear(value) => info
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(clear_value(value)),
    };
    Ok(Attachment {
        image: *image,
        format: *format,
        aspects,
        lease,
        access,
        info,
    })
}

struct CheckedScope<'a> {
    colors: Vec<Option<Attachment<'a>>>,
    depth: Option<Attachment<'a>>,
    writable: HashSet<vk::Image>,
}

impl Scope {
    /// Check target metadata and slot compatibility without recording or accessing the tracker.
    pub fn validate(
        &self,
        expected_colors: &[vk::Format],
        expected_depth: Option<vk::Format>,
    ) -> Result<()> {
        self.check(expected_colors, expected_depth).map(|_| ())
    }

    fn check(
        &self,
        expected_colors: &[vk::Format],
        expected_depth: Option<vk::Format>,
    ) -> Result<CheckedScope<'_>> {
        ensure!(
            self.extent.width != 0 && self.extent.height != 0,
            "empty raster scope extent"
        );
        ensure!(
            self.colors.len() == expected_colors.len(),
            "color target count does not match pipeline"
        );
        let mut colors = Vec::with_capacity(self.colors.len());
        let mut writable = HashSet::new();
        for (slot, (target, &format)) in self.colors.iter().zip(expected_colors).enumerate() {
            let Some(target) = target else {
                ensure!(
                    format == vk::Format::UNDEFINED,
                    "missing color attachment at slot {slot} ({format:?})"
                );
                colors.push(None);
                continue;
            };
            let target = attachment(
                &target.binding,
                target.load,
                |color| vk::ClearValue { color },
                format,
                self.extent,
                ImageRole::Color,
            )
            .with_context(|| format!("color attachment {slot}"))?;
            ensure!(
                writable.insert(target.image),
                "duplicate writable attachment image {:?}",
                target.image
            );
            colors.push(Some(target));
        }
        let depth = match (&self.depth, expected_depth) {
            (None, None) => None,
            (Some(target), Some(format)) => {
                let binding = attachment(
                    &target.binding,
                    target.load,
                    |depth_stencil| vk::ClearValue { depth_stencil },
                    format,
                    self.extent,
                    ImageRole::Depth,
                )
                .context("depth/stencil attachment")?;
                if let Load::Clear(value) = target.load {
                    ensure!(
                        !binding.aspects.contains(vk::ImageAspectFlags::DEPTH)
                            || (0.0..=1.0).contains(&value.depth),
                        "depth clear {} is outside [0, 1]",
                        value.depth
                    );
                }
                ensure!(
                    writable.insert(binding.image),
                    "duplicate writable attachment image {:?}",
                    binding.image
                );
                Some(binding)
            }
            _ => bail!("depth/stencil target presence does not match pipeline"),
        };
        ensure!(!writable.is_empty(), "no native raster attachments");
        Ok(CheckedScope {
            colors,
            depth,
            writable,
        })
    }
}

/// The existing reader transitions descriptor images as whole images. Refuse
/// feedback by image identity, even through a different view, and refuse
/// descriptors that would require conflicting layouts of the same image.
fn descriptor_images(
    writable: &HashSet<vk::Image>,
    writes: &[DescriptorWrite],
) -> Result<HashMap<vk::Image, (ImageUse, bool)>> {
    let mut images = HashMap::new();
    for write in writes {
        let mut check = |binding: &NativeBinding, usage: ImageUse| -> Result<()> {
            let NativeBinding::Image {
                image,
                owner,
                role,
                usage: image_usage,
                ..
            } = binding
            else {
                bail!("buffer bound as a descriptor image");
            };
            ensure!(
                matches!(usage, ImageUse::Sampled | ImageUse::Storage),
                "non-raster image usage {usage:?} at set {} binding {}",
                write.set,
                write.binding
            );
            ensure!(
                !writable.contains(image),
                "attachment feedback loop: image {image:?} at set {} binding {}",
                write.set,
                write.binding
            );
            let eager = *owner == MOUNTED_TXD_SAMPLE_OWNER
                && usage == ImageUse::Sampled
                && *role == ImageRole::Sampled
                && *image_usage == vk::ImageUsageFlags::SAMPLED;
            if let Some((previous, all_eager)) = images.get_mut(image) {
                ensure!(
                    *previous == usage,
                    "image {image:?} bound for both sampling and storage"
                );
                *all_eager &= eager;
            } else {
                images.insert(*image, (usage, eager));
            }
            Ok(())
        };
        match &write.resource {
            DescriptorResource::Image {
                binding,
                layout_use,
            } => check(binding, *layout_use)?,
            DescriptorResource::ImageArray(bindings) => {
                for binding in bindings.iter() {
                    check(binding, ImageUse::Sampled)?;
                }
            }
            _ => {}
        }
    }
    Ok(images)
}

fn require_tracked_contents(image_key: usize, image: vk::Image, use_name: &str) -> Result<()> {
    let runs = chokes::tracked_runs(image_key, image)?;
    ensure!(
        !runs.is_empty()
            && runs.iter().all(|run| run
                .4
                .is_some_and(|layout| layout != vk::ImageLayout::UNDEFINED)),
        "{use_name}: image {image:?} has no fully tracked contents; its producer must adopt the layout or explicitly clear it"
    );
    Ok(())
}

struct EndRendering<'a>(&'a Device, vk::CommandBuffer);

impl Drop for EndRendering<'_> {
    fn drop(&mut self) {
        // SAFETY: constructed once immediately after begin on this command buffer.
        unsafe { self.0.cmd_end_rendering(self.1) };
    }
}

/// Transition native resources, open a dynamic-rendering scope, record one
/// prepared draw, and close the scope, including on an error from the draw
/// recorder. An error after command emission is not a transactional rollback.
/// `image_key` is only the shared layout-tracker namespace. Use that same key
/// from all producers and consumers of these images on this queue. Descriptor
/// image uploads outside the tracker must call [`chokes::adopt_layout`]; this
/// recorder does not use a binding's legacy creation clear to initialize them.
/// `Load::Load` requires an already initialized target, while `Load::Clear`
/// is an explicit load-op clear in the attachment view's format.
///
/// # Safety
/// `rec` must be recording graphics commands outside an existing render scope,
/// with the Vulkan 1.3 dynamic rendering and synchronization2 features enabled
/// and their core entry points loaded. Its device, pipeline,
/// buffer/image handles, leases and tracker states must describe the same live
/// resources; different handles must not alias a writable image's memory.
/// The attachment views must be identity-swizzled on 2D, single-mip, single-layer,
/// single-sample images. `expected_colors` and `expected_depth` must be the
/// formats of the pipeline that produced `draw`. Use the Vk color clear union
/// member appropriate for the view format. The producer must satisfy all
/// [`super::DrawSpec`] obligations, including the indexed vertex fetch range.
/// Synchronize with any other queues and do not race other tracker mutations.
pub unsafe fn record(
    rec: &mut Recording<'_>,
    image_key: usize,
    draw: &NativeDraw,
    scope: &Scope,
    expected_colors: &[vk::Format],
    expected_depth: Option<vk::Format>,
) -> Result<()> {
    let targets = scope.check(expected_colors, expected_depth)?;
    let attachments = || targets.colors.iter().flatten().chain(targets.depth.iter());
    for (image, (_, immutable_eager)) in descriptor_images(&targets.writable, &draw.descriptors)? {
        // Same immutable mounted-TXD contract as prepare_reads: its lease owns
        // upload visibility and it deliberately never enters the mutable tracker.
        if !immutable_eager {
            require_tracked_contents(image_key, image, "raster descriptor read")?;
        }
    }
    for target in attachments() {
        if target.info.load_op == vk::AttachmentLoadOp::LOAD {
            require_tracked_contents(image_key, target.image, "attachment LOAD")?;
        }
    }

    // The existing flag is also used by legacy readers for "scope open".
    // Reborrow with our known scope state, without changing the owner's flag.
    let mut rec = Recording {
        device: rec.device,
        command: rec.command,
        frame: rec.frame,
        key: rec.key,
        dynamic_rendering: false,
        retain: &mut *rec.retain,
    };
    // SAFETY: scope has not been opened and preflight rejected feedback and missing producers.
    unsafe { prepare_reads(&mut rec, image_key, draw)? };
    for target in attachments() {
        // This tracker retains the lease and emits dependencies for writes even
        // when the layout is unchanged (in particular prior STORE -> LOAD/STORE).
        chokes::apply_image_access(
            &mut rec,
            image_key,
            target.image,
            target.format,
            Some((1, 1)),
            None,
            Want::State(target.access.state()),
            target.lease,
        )?;
    }

    let colors: Vec<_> = targets
        .colors
        .iter()
        .map(|target| {
            target
                .as_ref()
                .map_or_else(vk::RenderingAttachmentInfo::default, |target| target.info)
        })
        .collect();
    let mut info = vk::RenderingInfo::default()
        .render_area(vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: scope.extent,
        })
        .layer_count(1)
        .color_attachments(&colors);
    if let Some(target) = &targets.depth {
        if target.aspects.contains(vk::ImageAspectFlags::DEPTH) {
            info = info.depth_attachment(&target.info);
        }
        if target.aspects.contains(vk::ImageAspectFlags::STENCIL) {
            info = info.stencil_attachment(&target.info);
        }
    }
    // SAFETY: checked target metadata and layouts, caller guarantees Vulkan handles and scope.
    unsafe { rec.device.cmd_begin_rendering(rec.command, &info) };
    let _end = EndRendering(rec.device, rec.command);
    rec.dynamic_rendering = true;
    // SAFETY: the matching native rendering scope is open; all reads were prepared above.
    unsafe { record_in_scope(&mut rec, draw) }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ash::vk::Handle;

    use super::*;

    const COLOR: vk::Format = vk::Format::R8G8B8A8_SRGB;
    const DEPTH: vk::Format = vk::Format::D32_SFLOAT_S8_UINT;
    const EXTENT: vk::Extent2D = vk::Extent2D {
        width: 16,
        height: 8,
    };

    fn image(role: ImageRole, raw: u64) -> NativeBinding {
        let (format, aspect_mask, usage) = match role {
            ImageRole::Depth => (
                DEPTH,
                vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            ),
            ImageRole::Color => (
                COLOR,
                vk::ImageAspectFlags::COLOR,
                vk::ImageUsageFlags::COLOR_ATTACHMENT,
            ),
            ImageRole::Sampled => (
                COLOR,
                vk::ImageAspectFlags::COLOR,
                vk::ImageUsageFlags::SAMPLED,
            ),
        };
        NativeBinding::Image {
            owner: "raster scope metadata test",
            role,
            image: vk::Image::from_raw(raw),
            view: vk::ImageView::from_raw(raw + 10),
            format,
            usage,
            extent: vk::Extent3D {
                width: EXTENT.width,
                height: EXTENT.height,
                depth: 1,
            },
            range: vk::ImageSubresourceRange {
                aspect_mask,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            },
            dimensions: (1, 1),
            clear: Some([1.0; 4]),
            lease: Arc::new(()),
        }
    }

    fn scope() -> Scope {
        Scope {
            colors: vec![
                None,
                Some(ColorTarget {
                    binding: image(ImageRole::Color, 1),
                    load: Load::Load,
                }),
            ],
            depth: Some(DepthTarget {
                binding: image(ImageRole::Depth, 2),
                load: Load::Clear(vk::ClearDepthStencilValue {
                    depth: 0.25,
                    stencil: 7,
                }),
            }),
            extent: EXTENT,
        }
    }

    #[test]
    fn exact_slot_formats_and_combined_depth_stencil() {
        let scope = scope();
        let checked = scope
            .check(&[vk::Format::UNDEFINED, COLOR], Some(DEPTH))
            .unwrap();
        assert!(checked.colors[0].is_none());
        assert_eq!(
            checked.colors[1].as_ref().unwrap().info.load_op,
            vk::AttachmentLoadOp::LOAD
        );
        let depth = checked.depth.unwrap();
        assert_eq!(
            depth.aspects,
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        );
        assert_eq!(depth.info.load_op, vk::AttachmentLoadOp::CLEAR);
        assert_eq!(depth.info.store_op, vk::AttachmentStoreOp::STORE);
        // SAFETY: the checked clear was written through this member.
        let clear = unsafe { depth.info.clear_value.depth_stencil };
        assert_eq!((clear.depth, clear.stencil), (0.25, 7));
        assert!(scope.validate(&[COLOR, COLOR], Some(DEPTH)).is_err());
        assert!(
            scope
                .validate(
                    &[vk::Format::UNDEFINED, vk::Format::R8G8B8A8_UNORM],
                    Some(DEPTH)
                )
                .is_err()
        );
        assert!(
            scope
                .validate(&[vk::Format::UNDEFINED, COLOR], None)
                .is_err()
        );
    }

    #[test]
    fn refuses_wrong_role_usage_shape_and_attachment_alias() {
        let formats = [vk::Format::UNDEFINED, COLOR];
        let mut scope = scope();
        scope.extent.width -= 1;
        assert!(scope.validate(&formats, Some(DEPTH)).is_err());
        scope.extent = EXTENT;
        scope.colors[1].as_mut().unwrap().binding = image(ImageRole::Sampled, 1);
        assert!(scope.validate(&formats, Some(DEPTH)).is_err());
        scope.colors[1].as_mut().unwrap().binding = image(ImageRole::Color, 1);
        let target = scope.depth.as_mut().unwrap();
        let NativeBinding::Image { range, .. } = &mut target.binding else {
            unreachable!()
        };
        range.aspect_mask = vk::ImageAspectFlags::DEPTH;
        assert!(scope.validate(&formats, Some(DEPTH)).is_err());
        let target = scope.depth.as_mut().unwrap();
        target.binding = image(ImageRole::Depth, 2);
        let NativeBinding::Image { usage, .. } = &mut target.binding else {
            unreachable!()
        };
        *usage = vk::ImageUsageFlags::SAMPLED;
        assert!(scope.validate(&formats, Some(DEPTH)).is_err());
        scope.depth.as_mut().unwrap().binding = image(ImageRole::Depth, 1);
        assert!(scope.validate(&formats, Some(DEPTH)).is_err());
    }

    #[test]
    fn rejects_feedback_from_sampled_arrays_and_storage_views() {
        let scope = scope();
        let checked = scope
            .check(&[vk::Format::UNDEFINED, COLOR], Some(DEPTH))
            .unwrap();
        let mut write = DescriptorWrite {
            set: 0,
            binding: 1,
            ty: vk::DescriptorType::SAMPLED_IMAGE,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::ImageArray(Arc::new([image(ImageRole::Sampled, 3)])),
        };
        assert!(descriptor_images(&checked.writable, std::slice::from_ref(&write)).is_ok());
        let mut alias = image(ImageRole::Sampled, 1);
        let NativeBinding::Image { view, .. } = &mut alias else {
            unreachable!()
        };
        *view = vk::ImageView::from_raw(99);
        write.resource =
            DescriptorResource::ImageArray(Arc::new([image(ImageRole::Sampled, 3), alias.clone()]));
        assert!(
            descriptor_images(&checked.writable, std::slice::from_ref(&write))
                .unwrap_err()
                .to_string()
                .contains("feedback loop")
        );
        write.ty = vk::DescriptorType::STORAGE_IMAGE;
        write.resource = DescriptorResource::Image {
            binding: alias,
            layout_use: ImageUse::Storage,
        };
        assert!(
            descriptor_images(&checked.writable, &[write])
                .unwrap_err()
                .to_string()
                .contains("feedback loop")
        );
    }

    #[test]
    fn immutable_mounted_samples_use_the_existing_upload_lease_contract() {
        let mut binding = image(ImageRole::Color, 99);
        if let NativeBinding::Image {
            owner, role, usage, ..
        } = &mut binding
        {
            *owner = MOUNTED_TXD_SAMPLE_OWNER;
            *role = ImageRole::Sampled;
            *usage = vk::ImageUsageFlags::SAMPLED;
        }
        let image_handle = match &binding {
            NativeBinding::Image { image, .. } => *image,
            _ => unreachable!(),
        };
        let write = DescriptorWrite {
            set: 0,
            binding: 0,
            ty: vk::DescriptorType::SAMPLED_IMAGE,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Image {
                binding,
                layout_use: ImageUse::Sampled,
            },
        };
        let map = descriptor_images(&HashSet::new(), &[write]).unwrap();
        assert_eq!(map[&image_handle], (ImageUse::Sampled, true));
    }
}
