use std::sync::{Arc, Mutex};

use crate::resource_access::AccessState;
use crate::startup_regular_pass::AttachmentAccess;
use anyhow::{Context, Error, Result, ensure};
use ash::{Device, Instance, vk};

use sv_vkcore::startup_targets::{AttachmentBinding, SceneAttachment, StartupClear, TitleAttachmentDesc};
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment};

/// Zero-key target factories in the retail regular-callback handoff.
#[derive(Clone, Copy, Debug)]
pub enum RegularTargetSite {
    Color, // ELF 0x05307B86
    Depth, // ELF 0x05307ECE
}

pub enum RegularTargetPreparation {
    /// The caller leaves the existing title publication alone.
    Skipped,
    /// The factory returned no image. The title still attempts owner allocation.
    AllocationFailed(Error),
    Prepared(RegularTarget),
}

/// Native image and view lifetime. The separate title wrapper owns its original
/// stamp and retirement decisions. The renderer holds a lease for each recording
/// and keeps it through abort or completion of the actual submitted frame.
#[derive(Clone)]
pub struct RegularTarget(Arc<RegularTargetBacking>);

struct RegularTargetBacking {
    attachment: RegularBacking,
    // Both producer recipes have one mip and layer. Their access state is not kept here: AG
    // makes the reader image tracker (whole-image entry of `(image base, VkImage)`) the one
    // record for this image, read and written at record time through the registered
    // [`AttachmentAccessHooks`] (its per-recording journal restores it on abort).
}

/// AG: whole-image state of `(image base, VkImage)` in the host's reader image tracker.
/// `Ok(None)` = never tracked; an error = no whole-image state (per-subresource runs).
pub type AttachmentAccessRead = fn(usize, vk::Image) -> Result<Option<AccessState>>;
/// AG: record a whole-image state of `(image base, VkImage)` in the reader image tracker, made
/// by the active recording (journaled by the tracker against that recording).
pub type AttachmentAccessWrite = fn(usize, vk::Image, AccessState) -> Result<()>;

#[derive(Clone, Copy)]
struct AttachmentAccessHooks {
    image_base: usize,
    read: AttachmentAccessRead,
    write: AttachmentAccessWrite,
}

static ATTACHMENT_ACCESS: Mutex<Option<AttachmentAccessHooks>> = Mutex::new(None);

/// AG: register the reader image tracker as the access record of every regular / scene
/// attachment image (sv-frame cannot depend on sv-prim). `image_base` is the title image base
/// the tracker keys these images with. A later registration replaces the earlier one.
pub fn register_attachment_access(image_base: usize, read: AttachmentAccessRead, write: AttachmentAccessWrite) {
    *ATTACHMENT_ACCESS.lock().unwrap_or_else(|e| e.into_inner()) = Some(AttachmentAccessHooks { image_base, read, write });
}

fn attachment_access_hooks() -> Result<AttachmentAccessHooks> {
    ATTACHMENT_ACCESS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .context("no attachment access tracker registered (register_attachment_access)")
}

/// The image behind a regular selection. The handoff factories own their
/// image; the mode-1 tail (ELF 0x0113CA7F..CAAF, r33-z1) selects the published
/// scene depth `[0BF1A5C8]` or `[0BF1A428]`, whose image the scene registry owns.
enum RegularBacking {
    Owned(OwnedAttachment),
    Scene(Arc<SceneAttachment>),
    /// r78: the stock regular-callback factory `0386A690` (05307B86 / 05307ECE)
    /// ran and the title holds its engine view record. The image and view are
    /// the texfamily owner's (01BC7E10 + 01BC71C0 / 01BCA250); `keep` holds
    /// that native image alive while recordings lease this target.
    Record(RecordAttachment),
}

struct RecordAttachment {
    record: usize,
    image: vk::Image,
    view: vk::ImageView,
    sample: SampleRole,
    spec: AttachmentSpec,
    _keep: Arc<dyn Send + Sync>,
}

/// r104: which view a descriptor that samples a regular target receives. A
/// regular colour target has two view roles: the attachment view (rendering
/// scopes, clears) and the sample view. A view restricted by
/// `VkImageViewUsageCreateInfo` to an attachment usage must not be sampled
/// (VUID-VkWriteDescriptorSet-descriptorType-00337: the imageView of a
/// COMBINED_IMAGE_SAMPLER "must have been created with the
/// VK_IMAGE_USAGE_SAMPLED_BIT usage flag set"; VkImageViewUsageCreateInfo's usage
/// "overrides the implicit usage parameter inherited from image creation time").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleRole {
    /// The attachment view carries no usage restriction, so it inherits the
    /// image usage (which the caller checked includes SAMPLED). True for the
    /// texfamily record views of the handoff pair (texfamily `target_view`
    /// chains no `VkImageViewUsageCreateInfo`) and for the owned handoff image
    /// (`OwnedAttachment::create` views with the full spec usage).
    AttachmentViewUnrestricted,
    /// A separate SAMPLED view of the same image (keyedtarget `KeyedViews::sampled`).
    Separate(vk::ImageView),
}

impl RegularTarget {
    /// Lease a published scene attachment as a regular selection. Create it
    /// once per published owner so every recording shares one access record.
    pub fn from_scene(scene: Arc<SceneAttachment>) -> Self {
        Self(Arc::new(RegularTargetBacking {
            attachment: RegularBacking::Scene(scene),
        }))
    }

    /// Adopt the engine view record the stock factory produced. `spec` is the
    /// native image's attachment contract (checked by the caller against the
    /// stock description); `keep` owns the native image.
    /// `sample` states how descriptors sample it (texfamily: the unrestricted view).
    pub fn from_engine_record(
        record: usize,
        image: vk::Image,
        view: vk::ImageView,
        sample: SampleRole,
        spec: AttachmentSpec,
        keep: Arc<dyn Send + Sync>,
    ) -> Self {
        Self(Arc::new(RegularTargetBacking {
            attachment: RegularBacking::Record(RecordAttachment { record, image, view, sample, spec, _keep: keep }),
        }))
    }

    /// True when the title's identity is a stock engine view record (adopted from
    /// `0386A690`), whose retain count and destruction stay with the stock owners.
    pub fn is_engine_record(&self) -> bool {
        match &self.0.attachment {
            RegularBacking::Record(_) => true,
            // r84: scene attachments adopted from stock 0386A690 records.
            RegularBacking::Scene(scene) => scene.is_engine_record(),
            RegularBacking::Owned(_) => false,
        }
    }

    /// Identity the title holds for this target (engine record or native token).
    pub fn title_identity(&self) -> usize {
        self.binding().title
    }

    pub fn binding(&self) -> AttachmentBinding<'_> {
        match &self.0.attachment {
            RegularBacking::Owned(attachment) => attachment.spec.binding(&attachment.image, &attachment.view),
            RegularBacking::Scene(scene) => scene.binding(),
            RegularBacking::Record(r) => r.spec.binding_titled(&r.image, &r.view, r.record),
        }
    }

    /// The same adopted target (one owner, one access record), not merely an
    /// equal view handle: Vulkan handles of destroyed views are reused.
    pub fn same_target(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn is_scene(&self) -> bool {
        matches!(self.0.attachment, RegularBacking::Scene(_))
    }

    /// r104: the sample role of this target: same image, range and title
    /// identity as `binding()`, but the view every sampling descriptor must use.
    pub fn sample_binding(&self) -> Result<AttachmentBinding<'_>> {
        match &self.0.attachment {
            RegularBacking::Owned(a) => Ok(a.spec.binding(&a.image, &a.view)),
            RegularBacking::Scene(scene) => scene.sample_binding(),
            RegularBacking::Record(r) => Ok(match &r.sample {
                SampleRole::AttachmentViewUnrestricted => r.spec.binding_titled(&r.image, &r.view, r.record),
                SampleRole::Separate(view) => r.spec.binding_titled(&r.image, view, r.record),
            }),
        }
    }

    /// The sample role used by the composition / finish readers (COLOR aspect,
    /// SAMPLED image usage). Never the attachment-only view.
    pub fn sampled_color_binding(&self) -> Result<AttachmentBinding<'_>> {
        let (usage, aspect) = match &self.0.attachment {
            RegularBacking::Owned(attachment) => (attachment.spec.usage, attachment.spec.range.aspect_mask),
            // r40-g3: the mode-1 tail renders into the published scene color `[0BF1A5C0]`
            // (producer 04238DFD, format 0x1C usage 0x28 = COLOR_ATTACHMENT | SAMPLED) and the
            // composition 02F5F0C0 samples it exactly like the handoff color.
            RegularBacking::Scene(scene) => (scene.image_usage(), scene.binding().range.aspect_mask),
            RegularBacking::Record(r) => (r.spec.usage, r.spec.range.aspect_mask),
        };
        ensure!(
            usage.contains(vk::ImageUsageFlags::SAMPLED) && aspect == vk::ImageAspectFlags::COLOR,
            "regular target lacks sampled color usage"
        );
        self.sample_binding()
    }

    /// AG: the state the reader image tracker holds for this image, in recording order (the
    /// predecessor of the next barrier on the graphics queue). Never tracked = first use
    /// (`UNDEFINED`, no prior access). Per-subresource state without one whole-image access
    /// is refused by name: the regular barriers cover the whole image.
    pub fn previous_access(&self) -> Result<AttachmentAccess> {
        let hooks = attachment_access_hooks()?;
        let image = *self.binding().image;
        Ok(match (hooks.read)(hooks.image_base, image)
            .with_context(|| format!("regular attachment {:#x} ({image:?})", self.title_identity()))?
        {
            Some(state) => AttachmentAccess { layout: state.layout, stage: state.stage, access: state.access },
            None => AttachmentAccess {
                layout: vk::ImageLayout::UNDEFINED,
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
            },
        })
    }

    /// AG: record `access` (the state this image is left in by commands just recorded on the
    /// active recording) in the reader image tracker, at record time.
    pub fn commit_access(&self, access: AttachmentAccess) -> Result<()> {
        let hooks = attachment_access_hooks()?;
        let image = *self.binding().image;
        (hooks.write)(
            hooks.image_base,
            image,
            AccessState { layout: access.layout, stage: access.stage, access: access.access },
        )
        .with_context(|| format!("regular attachment {:#x} ({image:?}): tracker write", self.title_identity()))
    }

    /// AG: refresh a pass's local copy from the tracker before planning a barrier from it
    /// (where another tracker user wrote last, the tracker's recording-order state wins).
    pub fn sync_access(&self, local: &mut AttachmentAccess) -> Result<()> {
        *local = self.previous_access()?;
        Ok(())
    }

    /// AG: [`Self::commit_access`] and update the pass's local copy.
    pub fn record_access(&self, local: &mut AttachmentAccess, access: AttachmentAccess) -> Result<()> {
        self.commit_access(access)?;
        *local = access;
        Ok(())
    }
}

/// The attachment contract of a regular-callback factory site, from the stock
/// 14-byte description and usage the title passes to `0386A690`. `None` when
/// the caller's branch guard skips the factory.
pub fn regular_target_spec(
    site: RegularTargetSite,
    secondary_enable: u8,
    alternate_renderer: u8,
    desc: TitleAttachmentDesc,
) -> Result<Option<AttachmentSpec>> {
    if alternate_renderer != 0
        || (matches!(site, RegularTargetSite::Color) && secondary_enable != 0)
    {
        return Ok(None);
    }

    let (title_format, title_usage, options, format, usage, aspect, clear) = match site {
        RegularTargetSite::Color => (
            0x1c,
            0x28,
            0,
            vk::Format::R8G8B8A8_UNORM,
            // The ordinary post-UI compositor consumes this same view at ELF 0x02F5F6F5.
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            vk::ImageAspectFlags::COLOR,
            StartupClear::Color([0.0; 4]),
        ),
        // r86: engine 0x14 is the D32 + S8 depth class (shared vk_formats table): the
        // regular depth, the keyed scene depth [0BF1A5C8] and their placement views use
        // one image format; barriers and the attachment cover both planes.
        RegularTargetSite::Depth => (
            0x14,
            0x48,
            1,
            vk::Format::D32_SFLOAT_S8_UINT,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
            StartupClear::Depth(0.0),
        ),
    };
    ensure!(
        desc.extent.width != 0
            && desc.extent.height != 0
            && desc.extent.width <= u32::from(u16::MAX)
            && desc.extent.height <= u32::from(u16::MAX)
            && desc.kind == 1
            && desc.layers == 1
            && desc.mip_levels == 1
            && desc.sample_mode == 0
            && desc.layout_request == 0xff
            && desc.options == options
            && desc.option_byte == 0
            && desc.format == title_format
            && desc.usage_flags == title_usage
            && desc.clear == clear,
        "unexpected regular callback {site:?} attachment: {desc:?}"
    );
    // Both factory sites only prepare images. The later binds and clear use
    // their own selection and clear values (ELF 0x0113CC76..0x0113CCD4).
    let spec = AttachmentSpec {
        extent: desc.extent,
        format,
        usage,
        samples: vk::SampleCountFlags::TYPE_1,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(aspect)
            .level_count(1)
            .layer_count(1),
        clear: desc.clear,
    };
    Ok(Some(spec))
}

/// r78: adopt the engine view record the stock factory `0386A690` returned at
/// 05307B86 / 05307ECE. The texfamily owners (01BC7E10 backing, 01BC71C0 colour /
/// 01BCA250 depth view) created the native image; this checks that image against
/// the site's contract and keys the regular target by the record. `keep` must own
/// the image and `view` for at least the target's lifetime.
#[allow(clippy::too_many_arguments)]
pub fn adopt_regular_target_record(
    site: RegularTargetSite,
    secondary_enable: u8,
    alternate_renderer: u8,
    desc: TitleAttachmentDesc,
    record: usize,
    image: vk::Image,
    view: vk::ImageView,
    native: (vk::Format, vk::Extent3D, u32, u32, vk::ImageUsageFlags),
    keep: Arc<dyn Send + Sync>,
) -> Result<RegularTargetPreparation> {
    let Some(spec) = regular_target_spec(site, secondary_enable, alternate_renderer, desc)? else {
        return Ok(RegularTargetPreparation::Skipped);
    };
    ensure!(record != 0 && image != vk::Image::null() && view != vk::ImageView::null(), "regular {site:?} record {record:#x} has no native image");
    let (format, extent, mips, layers, usage) = native;
    ensure!(
        format == spec.format
            && extent.width == spec.extent.width
            && extent.height == spec.extent.height
            && extent.depth == 1
            && mips == 1
            && layers == 1
            && usage.contains(spec.usage),
        "regular {site:?} record {record:#x}: native image {format:?} {extent:?} mips {mips} layers {layers} usage {usage:?} does not serve {:?} {:?} usage {:?}", spec.format, spec.extent, spec.usage
    );
    // texfamily record views chain no VkImageViewUsageCreateInfo: unrestricted.
    Ok(RegularTargetPreparation::Prepared(RegularTarget::from_engine_record(
        record, image, view, SampleRole::AttachmentViewUnrestricted, spec, keep)))
}

/// Prepare the image at one selected factory cut. Supply the live guard bytes
/// and logical description for that cut. The intervening keyed branch may run
/// between color and depth calls, so read the depth guard at its own site.
///
/// The caller performs the original CPU allocation and exchange for a selected
/// path, including a null target if allocation failed and a null publication if
/// the owner allocation failed. A descriptor mismatch is an adapter error.
/// The adapter must translate title consumers of the native target identity.
/// The stock owner destructor at 0x039CED00 forwards owner+8 to a retain-count
/// operation at 0x039CED50, which expects the original title view layout.
///
/// # Safety
/// The Vulkan 1.1+ device must belong to this instance and physical device and
/// outlive all returned leases. The caller synchronizes host access and retains
/// the last lease until every recording and GPU use of the image has retired.
pub unsafe fn prepare_regular_target(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    site: RegularTargetSite,
    secondary_enable: u8,   // ELF 0x0E7BBAAC, read for color
    alternate_renderer: u8, // ELF 0x0E384158
    desc: TitleAttachmentDesc,
) -> Result<RegularTargetPreparation> {
    let Some(spec) = regular_target_spec(site, secondary_enable, alternate_renderer, desc)? else {
        return Ok(RegularTargetPreparation::Skipped);
    };
    Ok(
        match unsafe { OwnedAttachment::create(instance, physical, device, spec) } {
            Ok(attachment) => {
                RegularTargetPreparation::Prepared(RegularTarget(Arc::new(RegularTargetBacking {
                    attachment: RegularBacking::Owned(attachment),
                })))
            }
            Err(error) => RegularTargetPreparation::AllocationFailed(error),
        },
    )
}


#[cfg(test)]
mod r78_record_tests {
    use super::*;
    use ash::vk::Handle;

    fn desc(site: RegularTargetSite) -> TitleAttachmentDesc {
        let color = matches!(site, RegularTargetSite::Color);
        TitleAttachmentDesc {
            extent: vk::Extent2D { width: 1920, height: 1080 },
            layers: 1,
            kind: 1,
            format: if color { 0x1c } else { 0x14 },
            layout_request: 0xff,
            sample_mode: 0,
            mip_levels: 1,
            options: if color { 0 } else { 1 },
            option_byte: 0,
            usage_flags: if color { 0x28 } else { 0x48 },
            clear: if color { StartupClear::Color([0.0; 4]) } else { StartupClear::Depth(0.0) },
        }
    }

    fn native(format: vk::Format, usage: vk::ImageUsageFlags) -> (vk::Format, vk::Extent3D, u32, u32, vk::ImageUsageFlags) {
        (format, vk::Extent3D { width: 1920, height: 1080, depth: 1 }, 1, 1, usage)
    }

    fn adopt(site: RegularTargetSite, record: usize, shape: (vk::Format, vk::Extent3D, u32, u32, vk::ImageUsageFlags)) -> Result<RegularTargetPreparation> {
        adopt_regular_target_record(site, 0, 0, desc(site), record, vk::Image::from_raw(0x11), vk::ImageView::from_raw(0x22), shape, Arc::new(()))
    }

    // texfamily images carry SAMPLED | TRANSFER_* | STORAGE | attachment usage.
    const COLOR_USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(0x1f);
    const DEPTH_USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(0x27);

    #[test]
    fn engine_record_is_the_title_identity() {
        let RegularTargetPreparation::Prepared(target) =
            adopt(RegularTargetSite::Color, 0x10_0000_1000, native(vk::Format::R8G8B8A8_UNORM, COLOR_USAGE)).unwrap()
        else {
            panic!("colour record not adopted")
        };
        let binding = target.binding();
        assert!(target.is_engine_record());
        assert_eq!((binding.title, target.title_identity()), (0x10_0000_1000, 0x10_0000_1000));
        assert_eq!((binding.image.as_raw(), binding.view.as_raw()), (0x11, 0x22));
        assert_eq!((binding.format, binding.samples), (vk::Format::R8G8B8A8_UNORM, vk::SampleCountFlags::TYPE_1));
        assert_eq!(binding.range.aspect_mask, vk::ImageAspectFlags::COLOR);
        assert!(matches!(
            adopt(RegularTargetSite::Depth, 0x10_0000_2000, native(vk::Format::D32_SFLOAT_S8_UINT, DEPTH_USAGE)).unwrap(),
            RegularTargetPreparation::Prepared(t) if t.binding().title == 0x10_0000_2000
                && t.binding().range.aspect_mask == vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        ));
    }

    #[test]
    fn record_over_a_foreign_image_is_refused() {
        let color = RegularTargetSite::Color;
        assert!(adopt(color, 0, native(vk::Format::R8G8B8A8_UNORM, COLOR_USAGE)).is_err());
        assert!(adopt(color, 0x1000, native(vk::Format::B8G8R8A8_UNORM, COLOR_USAGE)).is_err());
        assert!(adopt(color, 0x1000, native(vk::Format::R8G8B8A8_UNORM, vk::ImageUsageFlags::COLOR_ATTACHMENT)).is_err());
        let mut wrong = native(vk::Format::R8G8B8A8_UNORM, COLOR_USAGE);
        wrong.1.width = 3840;
        assert!(adopt(color, 0x1000, wrong).is_err());
        assert!(adopt(RegularTargetSite::Depth, 0x1000, native(vk::Format::R8G8B8A8_UNORM, COLOR_USAGE)).is_err());
    }

    #[test]
    fn branch_guard_still_skips() {
        let r = adopt_regular_target_record(RegularTargetSite::Color, 1, 0, desc(RegularTargetSite::Color), 0x1000,
            vk::Image::from_raw(1), vk::ImageView::from_raw(1), native(vk::Format::R8G8B8A8_UNORM, COLOR_USAGE), Arc::new(()));
        assert!(matches!(r.unwrap(), RegularTargetPreparation::Skipped));
    }
}

#[cfg(test)]
mod ag_tracker_view_tests {
    use super::*;
    use ash::vk::Handle;
    use std::collections::HashMap;

    const BASE: usize = 0x7_a600_0000;
    /// Stand-in for the host's reader image tracker (whole-image entries only).
    static TRACKER: Mutex<Option<HashMap<(usize, u64), AccessState>>> = Mutex::new(None);

    fn read(base: usize, image: vk::Image) -> Result<Option<AccessState>> {
        Ok(TRACKER.lock().unwrap().get_or_insert_with(HashMap::new).get(&(base, image.as_raw())).copied())
    }

    fn write(base: usize, image: vk::Image, state: AccessState) -> Result<()> {
        TRACKER.lock().unwrap().get_or_insert_with(HashMap::new).insert((base, image.as_raw()), state);
        Ok(())
    }

    fn target(image: u64) -> RegularTarget {
        register_attachment_access(BASE, read, write);
        let desc = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 1920, height: 1080 },
            layers: 1,
            kind: 1,
            format: 0x1c,
            layout_request: 0xff,
            sample_mode: 0,
            mip_levels: 1,
            options: 0,
            option_byte: 0,
            usage_flags: 0x28,
            clear: StartupClear::Color([0.0; 4]),
        };
        let native = (vk::Format::R8G8B8A8_UNORM, vk::Extent3D { width: 1920, height: 1080, depth: 1 }, 1, 1,
            vk::ImageUsageFlags::from_raw(0x1f));
        match adopt_regular_target_record(RegularTargetSite::Color, 0, 0, desc, 0x10_0000_1000 + image as usize,
            vk::Image::from_raw(image), vk::ImageView::from_raw(image + 1), native, Arc::new(())).unwrap()
        {
            RegularTargetPreparation::Prepared(target) => target,
            _ => panic!("colour record not adopted"),
        }
    }

    fn state(layout: vk::ImageLayout, stage: vk::PipelineStageFlags2, access: vk::AccessFlags2) -> AttachmentAccess {
        AttachmentAccess { layout, stage, access }
    }

    fn same(a: AttachmentAccess, b: AttachmentAccess) -> bool {
        (a.layout, a.stage, a.access) == (b.layout, b.stage, b.access)
    }

    #[test]
    fn first_use_is_undefined_and_a_commit_is_the_next_predecessor() {
        let target = target(0xa6_0001);
        let first = target.previous_access().unwrap();
        assert!(same(first, state(vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE)));
        // The regular pass's colour state after its clear: the same predecessor the separate
        // record handed the next regular pass (barrier equality where the trackers agreed).
        let cleared = state(
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        );
        target.commit_access(cleared).unwrap();
        assert!(same(target.previous_access().unwrap(), cleared));
        // A second lease of the same image (another RegularTarget wrapper) sees the same entry.
        let sampled = state(
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
        let mut local = cleared;
        target.record_access(&mut local, sampled).unwrap();
        assert!(same(local, sampled));
        assert!(same(super::RegularTarget::previous_access(&target).unwrap(), sampled));
    }

    #[test]
    fn the_tracker_state_wins_over_a_stale_local_copy() {
        let target = target(0xa6_0002);
        let mut local = state(
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
        // A job path (first-init clear) wrote the image through the reader tracker last.
        let cleared = AccessState {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        write(BASE, *target.binding().image, cleared).unwrap();
        target.sync_access(&mut local).unwrap();
        assert!(same(local, state(cleared.layout, cleared.stage, cleared.access)));
    }
}
