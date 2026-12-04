use std::sync::{Arc, Mutex};

use crate::startup_regular_pass::AttachmentAccess;
use crate::startup_frame_commands::{FrameCommands, SubmittedFrame};
use anyhow::{Error, Result, ensure};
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
    // Both producer recipes have one mip and layer. State follows this
    // immutable image/view range even if a title slot is replaced.
    submitted: Mutex<Option<(SubmittedFrame, AttachmentAccess)>>,
}

/// The image behind a regular selection. The handoff factories own their
/// image; the mode-1 tail (ELF 0x0113CA7F..CAAF, r33-z1) selects the published
/// scene depth `[0BF1A5C8]` or `[0BF1A428]`, whose image the scene registry owns.
enum RegularBacking {
    Owned(OwnedAttachment),
    Scene(Arc<SceneAttachment>),
}

impl RegularTarget {
    /// Lease a published scene attachment as a regular selection. Create it
    /// once per published owner so every recording shares one access record.
    pub fn from_scene(scene: Arc<SceneAttachment>) -> Self {
        Self(Arc::new(RegularTargetBacking {
            attachment: RegularBacking::Scene(scene),
            submitted: Mutex::new(None),
        }))
    }

    pub fn binding(&self) -> AttachmentBinding<'_> {
        match &self.0.attachment {
            RegularBacking::Owned(attachment) => attachment.spec.binding(&attachment.image, &attachment.view),
            RegularBacking::Scene(scene) => scene.binding(),
        }
    }

    pub fn is_scene(&self) -> bool {
        matches!(self.0.attachment, RegularBacking::Scene(_))
    }

    pub fn sampled_color_binding(&self) -> Result<AttachmentBinding<'_>> {
        let (usage, aspect) = match &self.0.attachment {
            RegularBacking::Owned(attachment) => (attachment.spec.usage, attachment.spec.range.aspect_mask),
            // r40-g3: the mode-1 tail renders into the published scene color `[0BF1A5C0]`
            // (producer 04238DFD, format 0x1C usage 0x28 = COLOR_ATTACHMENT | SAMPLED) and the
            // composition 02F5F0C0 samples it exactly like the handoff color.
            RegularBacking::Scene(scene) => (scene.image_usage(), scene.binding().range.aspect_mask),
        };
        ensure!(
            usage.contains(vk::ImageUsageFlags::SAMPLED) && aspect == vk::ImageAspectFlags::COLOR,
            "regular target lacks sampled color usage"
        );
        Ok(self.binding())
    }

    pub fn previous_access(&self, commands: &mut FrameCommands) -> Result<AttachmentAccess> {
        let submitted = *self
            .0
            .submitted
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((receipt, access)) = submitted {
            ensure!(
                commands.is_complete(receipt)?,
                "regular attachment is still in flight"
            );
            Ok(access)
        } else {
            Ok(AttachmentAccess {
                layout: vk::ImageLayout::UNDEFINED,
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
            })
        }
    }

    pub fn commit_access(&self, receipt: SubmittedFrame, access: AttachmentAccess) {
        *self
            .0
            .submitted
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some((receipt, access));
    }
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
    if alternate_renderer != 0
        || (matches!(site, RegularTargetSite::Color) && secondary_enable != 0)
    {
        return Ok(RegularTargetPreparation::Skipped);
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
        RegularTargetSite::Depth => (
            0x14,
            0x48,
            1,
            vk::Format::D32_SFLOAT,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            vk::ImageAspectFlags::DEPTH,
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
    Ok(
        match unsafe { OwnedAttachment::create(instance, physical, device, spec) } {
            Ok(attachment) => {
                RegularTargetPreparation::Prepared(RegularTarget(Arc::new(RegularTargetBacking {
                    attachment: RegularBacking::Owned(attachment),
                    submitted: Mutex::new(None),
                })))
            }
            Err(error) => RegularTargetPreparation::AllocationFailed(error),
        },
    )
}
