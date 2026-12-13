//! Device-local targets owned by the row 180 deferred-lighting child.
//!
//! ELF 0x03868434 calls the initial producer with three initially null fields.
//! 0x03868567 and 0x03868598 both pass the same descriptor with mip byte
//! +0xA = 6; the second call only changes width, height and format within that
//! descriptor. 0x01BCC453 copies the mip byte to backing +0x42. The third
//! call explicitly sets +0xA = 1. This is not a full chain down to 1x1.
//! 0x0386894B and 0x03868747 produce the first two fresh backings; 0x01BC6FD0
//! creates their per-mip attachment records. The third factory builds a view
//! at 0x0386A99E, then drops its temporary backing ref at 0x0386A9AE.
//!
//! 0x0198571B, 0x01985B46 and 0x019861FE bind the base color targets.
//! 0x0093FBD8–0x0093FC31 and 0x0633BB8E consume the sampled backings.
//! 0x01985A41 / 0x01986435 enter mip generation: 0x01987B6D selects the
//! compute branch, 0x01987F99 / 0x01988000 bind source and destinations,
//! and 0x01988070 dispatches. The other branch calls 0x08540930, which
//! binds per-mip color targets. No transfer or upload is emitted here.
//!
//! Engine destruction at 0x064DD277–0x064DD330 drops the three owning refs
//! (1C, 31, 3D), then frees the child. Recorded native operations keep their
//! own refs. The stock CPU recipe reader at 0x02529A9A–0x02529ABA must use
//! the typed formats below once lowered; there is no guest wrapper or PSO.

use sv_vkcore::vk_targets::{AttachmentBinding, StartupClear};
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::startup_post_services::with_startup_deferred_lighting;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration};
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
use sv_prim::bind_tables::Bound;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DeferredLightingSlot {
    Format31,
    Format1c,
    Format3d,
}

impl DeferredLightingSlot {
    pub(crate) const fn child_offset(self) -> usize {
        match self {
            Self::Format31 => 0x8028,
            Self::Format1c => 0x7fe8,
            Self::Format3d => 0x8030,
        }
    }

    pub(crate) const fn engine_format(self) -> u8 {
        match self {
            Self::Format31 => 0x31,
            Self::Format1c => 0x1c,
            Self::Format3d => 0x3d,
        }
    }

    pub(crate) const fn mip_levels(self) -> u32 {
        match self {
            Self::Format31 | Self::Format1c => 6,
            Self::Format3d => 1,
        }
    }

    fn spec(self) -> AttachmentSpec {
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        let (size, format, clear) = match self {
            // Exact binary32 words in the clear tuple at ELF 0x09AB9640.
            Self::Format31 => {
                let c = f32::from_bits(0x3f008081);
                (1024, vk::Format::R8G8_UNORM, [c, c, 1.0, 0.0])
            }
            Self::Format1c => (512, vk::Format::R8G8B8A8_UNORM, [0.0; 4]),
            Self::Format3d => (1024, vk::Format::R8_UNORM, [0.0; 4]),
        };
        AttachmentSpec {
            extent: vk::Extent2D {
                width: size,
                height: size,
            },
            format,
            usage: if self.mip_levels() > 1 {
                // TRANSFER_*: the native mip-generation owner (prim/startup_mipgen.rs)
                // blits level N-1 -> N for the 01985A41/01986435 callers.
                usage
                    | vk::ImageUsageFlags::STORAGE
                    | vk::ImageUsageFlags::TRANSFER_SRC
                    | vk::ImageUsageFlags::TRANSFER_DST
            } else {
                usage
            },
            samples: vk::SampleCountFlags::TYPE_1,
            range: color_mips(0, 1),
            clear: StartupClear::Color(clear),
        }
    }
}

fn color_mips(base: u32, count: u32) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_mip_level(base)
        .level_count(count)
        .layer_count(1)
}

struct LowerMip {
    color: OwnedImageView,
    sampled: OwnedImageView,
    storage: OwnedImageView,
}

/// One backing per child field. All dependent views drop before the image and
/// its memory. Shader selection, clears and synchronization belong to the pass.
pub(crate) struct DeferredLightingTarget {
    slot: DeferredLightingSlot,
    sampled_chain: OwnedImageView,
    sampled_base: Option<OwnedImageView>,
    lower: Vec<LowerMip>,
    base: OwnedAttachment,
}

impl DeferredLightingTarget {
    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        slot: DeferredLightingSlot,
    ) -> Result<Arc<Self>> {
        let mut spec = slot.spec();
        // r306: the first-init clear at frame begin (`register_fresh_target`) is a transfer
        // clear. TRANSFER_DST is added only where the format supports it for optimal tiling, so
        // the format validation below is unchanged; without it the drain clears through a
        // one-time dynamic rendering instance (COLOR_ATTACHMENT is always present).
        // SAFETY: `physical` is the device's own physical device.
        let features = unsafe { instance.get_physical_device_format_properties(physical, spec.format) }.optimal_tiling_features;
        if features.contains(vk::FormatFeatureFlags::TRANSFER_DST) {
            spec.usage |= vk::ImageUsageFlags::TRANSFER_DST;
        }
        let mips = slot.mip_levels();
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let storage = vk::ImageUsageFlags::STORAGE;
        let info = spec.image_info().mip_levels(mips);
        // SAFETY: this is the physical device from which `device` was created.
        let properties = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                spec.format,
                info.image_type,
                info.tiling,
                info.usage,
                info.flags,
            )
        }
        .with_context(|| format!("query deferred-lighting slot {slot:?}"))?;
        ensure!(
            mips <= properties.max_mip_levels,
            "unsupported deferred-lighting mip count for {slot:?}"
        );
        // SAFETY: the creation contract holds; the base attachment view is one mip.
        let base = unsafe {
            OwnedAttachment::allocate(instance, physical, device, spec, color, &info, properties)
        }
        .with_context(|| format!("allocate deferred-lighting slot {slot:?}"))?;
        let view = |range, usage| -> Result<OwnedImageView> {
            let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
            let info = vk::ImageViewCreateInfo::default()
                .image(base.image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(spec.format)
                .subresource_range(range)
                .push_next(&mut view_usage);
            // SAFETY: the image is live and every requested range/usage is a subset of it.
            let view = unsafe { device.create_image_view(&info, None) }.with_context(|| {
                format!("create deferred-lighting {slot:?} view {usage:?} {range:?}")
            })?;
            Ok(OwnedImageView {
                device: device.clone(),
                view,
            })
        };
        let sampled_chain = view(color_mips(0, mips), sampled)?;
        let sampled_base = (mips > 1)
            .then(|| view(color_mips(0, 1), sampled))
            .transpose()?;
        let mut lower = Vec::with_capacity((mips - 1) as usize);
        for mip in 1..mips {
            let range = color_mips(mip, 1);
            lower.push(LowerMip {
                color: view(range, color)?,
                sampled: view(range, sampled)?,
                storage: view(range, storage)?,
            });
        }
        Ok(Arc::new(Self {
            slot,
            sampled_chain,
            sampled_base,
            lower,
            base,
        }))
    }

    pub(crate) fn engine_format(&self) -> u8 {
        self.slot.engine_format()
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.base.image
    }

    pub(crate) fn color_attachment(&self, mip: u32) -> Option<AttachmentBinding<'_>> {
        let mut spec = self.base.spec;
        if mip == 0 {
            return Some(spec.binding(&self.base.image, &self.base.view));
        }
        let view = &self.lower.get((mip - 1) as usize)?.color.view;
        spec.extent.width >>= mip;
        spec.extent.height >>= mip;
        spec.range = color_mips(mip, 1);
        Some(spec.binding(&self.base.image, view))
    }

    pub(crate) fn sampled_chain(&self) -> vk::ImageView {
        self.sampled_chain.view
    }

    pub(crate) fn sampled_mip(&self, mip: u32) -> Option<vk::ImageView> {
        if mip == 0 {
            return Some(
                self.sampled_base
                    .as_ref()
                    .unwrap_or(&self.sampled_chain)
                    .view,
            );
        }
        self.lower
            .get((mip - 1) as usize)
            .map(|views| views.sampled.view)
    }

    /// A native mip-generation pass must verify the enabled shader features
    /// for its chosen SPIR-V storage format (particularly `Rg8`).
    pub(crate) fn storage_mip(&self, mip: u32) -> Option<vk::ImageView> {
        self.lower
            .get(mip.checked_sub(1)? as usize)
            .map(|views| views.storage.view)
    }

    /// Whole-image colour binding for the native mip-generation owner (r28-u7). The base
    /// attachment's `AttachmentSpec` carries the one-mip extent; the chain length is the slot's.
    pub(crate) fn mip_binding(self: &Arc<Self>) -> NativeBinding {
        NativeBinding::Image {
            owner: "deferred-lighting child", dimensions: (self.slot.mip_levels(), 1),
            role: ImageRole::Color,
            image: self.base.image,
            view: vk::ImageView::null(),
            format: self.base.spec.format,
            extent: vk::Extent3D {
                width: self.base.spec.extent.width,
                height: self.base.spec.extent.height,
                depth: 1,
            },
            usage: self.base.spec.usage,
            range: color_mips(0, self.slot.mip_levels()),
            clear: None,
            lease: self.clone() as Lease,
        }
    }

    fn sampled_binding(self: &Arc<Self>) -> NativeBinding {
        let mut binding = self.mip_binding();
        let NativeBinding::Image { role, view, .. } = &mut binding else {
            unreachable!("deferred-lighting targets are images")
        };
        *role = ImageRole::Sampled;
        *view = self.sampled_chain();
        binding
    }

    fn base_binding(self: &Arc<Self>) -> Result<NativeBinding> {
        let mut binding = self.mip_binding();
        let NativeBinding::Image { view, range, clear, .. } = &mut binding else {
            unreachable!("deferred-lighting targets are images")
        };
        let StartupClear::Color(value) = self.base.spec.clear else {
            anyhow::bail!("expected a color clear for {:?}", self.slot)
        };
        *view = self.base.view;
        *range = self.base.spec.range;
        *clear = Some(value);
        Ok(binding)
    }

    /// r306: the child images receive no initial data; queue the first initialisation to the
    /// slot's clear tuple (ELF 0x09AB9640) for the next frame begin, before any scope reads them.
    fn register_fresh(self: &Arc<Self>, image: usize) -> Result<()> {
        let spec = self.base.spec;
        let clear = match spec.clear {
            StartupClear::Color(c) => Some(c),
            StartupClear::UintColor(_) => None,
            StartupClear::Depth(d) => Some([d, 0.0, 0.0, 0.0]),
        };
        let lease: Lease = self.clone();
        crate::startup_reader_chokes::register_fresh_target(
            crate::startup_reader_chokes::FreshTarget {
                owner: "deferred-lighting child",
                image_base: image,
                image: self.base.image,
                image_type: vk::ImageType::TYPE_2D,
                format: spec.format,
                extent: vk::Extent3D { width: spec.extent.width, height: spec.extent.height, depth: 1 },
                range: color_mips(0, self.slot.mip_levels()),
                usage: spec.usage,
                clear,
            },
            &lease,
        )
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

/// The engine child's three owning references. No guest-pointer identity is
/// registered here; embed this in the corresponding host child generation.
#[derive(Default)]
pub(crate) struct DeferredLightingTargets {
    // Drop admission before releasing the three owners. A recording only
    // retains its image, so it cannot keep this generation open for new reads.
    lifetime: Arc<()>,
    // Rust drops fields in declaration order, matching the engine destructor.
    format_1c: Option<Arc<DeferredLightingTarget>>,
    format_31: Option<Arc<DeferredLightingTarget>>,
    format_3d: Option<Arc<DeferredLightingTarget>>,
}

impl DeferredLightingTargets {
    fn slot(&mut self, slot: DeferredLightingSlot) -> &mut Option<Arc<DeferredLightingTarget>> {
        match slot {
            DeferredLightingSlot::Format31 => &mut self.format_31,
            DeferredLightingSlot::Format1c => &mut self.format_1c,
            DeferredLightingSlot::Format3d => &mut self.format_3d,
        }
    }

    pub(crate) fn publish(&mut self, target: Arc<DeferredLightingTarget>) -> Result<()> {
        let entry = self.slot(target.slot);
        ensure!(
            entry.is_none(),
            "deferred-lighting slot {:?} already owns a target",
            target.slot
        );
        *entry = Some(target);
        Ok(())
    }

    pub(crate) fn acquire(
        &self,
        slot: DeferredLightingSlot,
    ) -> Option<Arc<DeferredLightingTarget>> {
        match slot {
            DeferredLightingSlot::Format31 => &self.format_31,
            DeferredLightingSlot::Format1c => &self.format_1c,
            DeferredLightingSlot::Format3d => &self.format_3d,
        }
        .clone()
    }

    fn render_inputs(&self) -> Result<[(NativeBinding, NativeBinding); 3]> {
        use DeferredLightingSlot::*;
        let pair = |slot| -> Result<_> {
            let target = self.acquire(slot)
                .with_context(|| format!("missing deferred-lighting target {slot:?}"))?;
            Ok((target.base_binding()?, target.sampled_binding()))
        };
        Ok([pair(Format1c)?, pair(Format31)?, pair(Format3d)?])
    }

    fn sampled_inputs(&self) -> Result<[Bound; 3]> {
        use DeferredLightingSlot::*;
        let input = |slot| -> Result<Bound> {
            let target = self.acquire(slot)
                .with_context(|| format!("missing deferred-lighting target {slot:?}"))?;
            let target = Arc::downgrade(&target);
            let lifetime = Arc::downgrade(&self.lifetime);
            Ok(Bound::NativeSampledImage(Arc::new(move || {
                lifetime.upgrade()
                    .with_context(|| format!("retired deferred-lighting generation for {slot:?}"))?;
                let target = target.upgrade()
                    .with_context(|| format!("retired deferred-lighting target {slot:?}"))?;
                Ok(target.sampled_binding())
            })))
        };
        Ok([input(Format1c)?, input(Format31)?, input(Format3d)?])
    }

    /// Close future acquisition before the child is freed. Recording leases
    /// deliberately outlive this CPU retirement until their own fences retire.
    pub(crate) fn retire(self) {
        drop(self);
    }
}

pub(crate) type ChildTargets = BTreeMap<(usize, usize), DeferredLightingTargets>;

/// 0198571B, 01985B46 and 019861FE write the base levels in child field order.
/// Hold one registry lock across all three acquisitions so replacement of the
/// child cannot pair a color write with a different generation's sampled chain.
pub(crate) fn render_inputs(image: usize, child: usize) -> Result<[(NativeBinding, NativeBinding); 3]> {
    with_startup_deferred_lighting(|_, _, _, owners| {
        owners.get(&(image, child))
            .with_context(|| format!("missing deferred-lighting image {image:#x} child {child:#x}"))?
            .render_inputs()
    })?.context("deferred-lighting renderer unavailable")
}

/// 0093FBD8..0093FC31 reads the child in field order 7FE8, 8028, 8030.
/// Capture one generation under the pool lock. Table reads can then acquire
/// their own sampled leases while the renderer is already recording.
pub(crate) fn sampled_inputs(image: usize, child: usize) -> Result<[Bound; 3]> {
    with_startup_deferred_lighting(|_, _, _, owners| {
        owners.get(&(image, child))
            .with_context(|| format!("missing deferred-lighting image {image:#x} child {child:#x}"))?
            .sampled_inputs()
    })?.context("deferred-lighting renderer unavailable")
}

const SLOTS: [DeferredLightingSlot; 3] = [
    DeferredLightingSlot::Format31,
    DeferredLightingSlot::Format1c,
    DeferredLightingSlot::Format3d,
];

/// Own all three image publications or none. The stock slots are deliberately
/// left empty; native consumers acquire the matching child from the renderer.
///
/// # Safety
/// `child` points to the live, initialized stock child at ELF 0x03868434.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_lighting_targets(
    image: usize,
    child: *const u8,
) -> u32 {
    effect_bridge_result("prepare deferred-lighting child images", || {
        ensure!(image != 0 && !child.is_null(), "missing deferred-lighting child");
        let key = (image, child.addr());
        Ok(with_startup_deferred_lighting(|instance, physical, device, owners| {
            if let Some(previous) = owners.remove(&key) {
                // The same child is initialised again: recording leases outlive this retirement.
                sv_core::startup_guard_log::observe_once("deferred-lighting child re-prepared", child.addr() as u64, || {
                    format!("deferred-lighting child {child:p} prepared again; previous native images retired")
                });
                previous.retire();
            }
            for slot in SLOTS {
                let stock = unsafe { child.add(slot.child_offset()).cast::<usize>().read_unaligned() };
                if stock != 0 {
                    sv_core::startup_guard_log::observe_once("deferred-lighting child stock field", slot.child_offset() as u64, || {
                        format!("deferred-lighting child {child:p} field {slot:?} already holds {stock:#x}; native images published")
                    });
                }
            }
            let mut generation = DeferredLightingTargets::default();
            for slot in SLOTS {
                let target = unsafe { DeferredLightingTarget::create(instance, physical, device, slot) }?;
                target.register_fresh(image)?;
                generation.publish(target)?;
            }
            owners.insert(key, generation);
            eprintln!("SkylineVice retained deferred-lighting child images 31/1c/3d (mips {:?})", SLOTS.map(DeferredLightingSlot::mip_levels));
            Ok(1)
        })?.unwrap_or(0))
    }).unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_deferred_lighting_target_formats(image: usize, child: usize) -> u32 {
    effect_bridge_result("read deferred-lighting child image formats", || {
        Ok(with_startup_deferred_lighting(|_, _, _, owners| {
            let Some(generation) = owners.get(&(image, child)) else { return Ok(0) };
            let mut output = [1, 0, 0, 0];
            for (byte, slot) in output[1..].iter_mut().zip([SLOTS[1], SLOTS[0], SLOTS[2]]) {
                *byte = generation.acquire(slot).context("incomplete deferred-lighting child")?.engine_format();
            }
            Ok(u32::from_le_bytes(output))
        })?.unwrap_or(0))
    }).unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_deferred_lighting_targets(image: usize, child: usize) -> u32 {
    effect_bridge_result("retire deferred-lighting child images", || {
        Ok(with_startup_deferred_lighting(|_, _, _, owners| {
            let Some(generation) = owners.remove(&(image, child)) else { return Ok(0) };
            generation.retire();
            Ok(1)
        })?.unwrap_or(0))
    }).unwrap_or(2)
}

/// Job 62, 06F68675..06F686C2: the graphics 0x83 declaration orders the
/// child's 1c image without changing its layout. The stock wrapper is absent,
/// so conservatively order the complete six-mip chain and retain its generation.
fn order_1c(rec: &mut crate::startup_reader_chokes::Recording<'_>, image: usize, target: &Arc<DeferredLightingTarget>) -> Result<usize> {
    let lease: Lease = target.clone();
    crate::startup_reader_chokes::apply_image_access(
        rec,
        image,
        target.base.image,
        target.base.spec.format,
        Some((DeferredLightingSlot::Format1c.mip_levels(), 1)),
        None,
        sv_frame::resource_access::Want::OrderOnly,
        &lease,
    )
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_deferred_lighting_declare_1c(image: usize, child: usize) -> u32 {
    effect_bridge_result("job 62 deferred-lighting 1c declaration", || {
        // Release the registry lock before entering the recording services.
        // A tagged child can never fall back to a console wrapper.
        let target = with_startup_deferred_lighting(|_, _, _, owners| {
            Ok(owners.get(&(image, child)).and_then(|g| g.acquire(DeferredLightingSlot::Format1c)))
        })?
        .flatten()
        .with_context(|| format!("no 1c target for image {image:#x} child {child:#x}"))?;
        if !sv_frame::resource_access::declare_enabled() {
            return Ok(1);
        }
        let mut barriers = 0;
        let recorded = crate::startup_resource_access_bridge::try_record(image, |rec| {
            barriers = order_1c(rec, image, &target)?;
            Ok(())
        })?;
        ensure!(recorded, "06F686BD child {child:#x} has no active native recording");
        sv_core::startup_guard_log::observe_once("job 62 deferred-lighting 1c declaration", child as u64, || {
            format!("06F686BD deferred-lighting child {child:#x} 1c order-only barriers={barriers}")
        });
        Ok(1)
    })
    .unwrap_or(2)
}

/// Native mip generation for the two child mip calls `01985A41` (`rdi = [child+0x7fe8]`, format
/// 0x1c) and `01986435` (`rdi = [child+0x8028]`, format 0x31), both `call 01987B40` with first
/// source mip 0. The native child leaves those fields null, so a null `rdi` at these two calls
/// can only mean "owned by the host child": 0 = not owned (replay the stock call), 1 = recorded
/// natively (skip the call), 2 = focused stop. `field` is the child field offset.
///
/// # Safety
/// `child` is the live engine child at ELF 0x03868434 (r15 at both call sites).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_deferred_lighting_mipgen(image: usize, child: usize, field: u32) -> u32 {
    effect_bridge_result("native deferred-lighting child mip generation", || {
        let slot = SLOTS
            .into_iter()
            .find(|s| s.child_offset() == field as usize && s.mip_levels() > 1)
            .with_context(|| format!("child field {field:#x} is not a mipped deferred-lighting slot"))?;
        let target = with_startup_deferred_lighting(|_, _, _, owners| {
            Ok(owners.get(&(image, child)).and_then(|g| g.acquire(slot)))
        })?
        .flatten();
        let Some(target) = target else { return Ok(0) };
        let stock = unsafe { child_field(child, slot) };
        if stock != 0 {
            sv_core::startup_guard_log::observe_once("deferred-lighting mipgen stock field", u64::from(field), || {
                format!("deferred-lighting child field {slot:?} holds {stock:#x} at mip generation; the native target is generated")
            });
        }
        let binding = target.mip_binding();
        let done = unsafe {
            crate::startup_reader_draws::mipgen::mipgen_native(image, &binding, slot.mip_levels(), 1, 0, None)
        }?;
        ensure!(done == 1, "native child mip generation returned {done}");
        Ok(1)
    })
    .unwrap_or(2)
}

unsafe fn child_field(child: usize, slot: DeferredLightingSlot) -> usize {
    unsafe { (child as *const u8).add(slot.child_offset()).cast::<usize>().read_unaligned() }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_deferred_lighting_runtime_status(image: usize, child: usize) -> u32 {
    effect_bridge_result("guard unlowered deferred-lighting image consumer", || {
        Ok(with_startup_deferred_lighting(|_, _, _, owners| {
            let owned = if child == 0 {
                owners.keys().any(|&(owner_image, _)| owner_image == image)
            } else {
                owners.contains_key(&(image, child))
            };
            Ok(u32::from(owned))
        })?.unwrap_or(0))
    }).unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_lighting_render_requires_whole_child() {
        assert!(DeferredLightingTargets::default().render_inputs().is_err());
    }

    #[test]
    fn deferred_lighting_declaration_refuses_missing_child() {
        for enabled in [false, true] {
            let _gate = sv_frame::resource_access::DeclareScope::new(enabled);
            assert_eq!(skylinevice_deferred_lighting_declare_1c(0, 0), 2);
        }
    }

    struct VulkanInstance(Instance);
    impl Drop for VulkanInstance {
        fn drop(&mut self) {
            unsafe { self.0.destroy_instance(None) };
        }
    }

    struct VulkanDevice(Device);
    impl Drop for VulkanDevice {
        fn drop(&mut self) {
            unsafe { self.0.destroy_device(None) };
        }
    }

    #[test]
    fn deferred_lighting_vulkan_retirement() -> Result<()> {
        // No title, window, shader or external resource is needed for this test.
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let instance = VulkanInstance(entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?);
            let physical = *instance
                .0
                .enumerate_physical_devices()?
                .first()
                .context("missing Vulkan physical device")?;
            let family = instance
                .0
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| {
                    q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                })
                .context("no Vulkan graphics queue")? as u32;
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = VulkanDevice(instance.0.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info),
                None,
            )?);
            let device = &device.0;
            let mut bank = DeferredLightingTargets::default();
            let mut commands =
                FrameCommands::new(device, device.get_device_queue(family, 0), family)?;
            let frame = commands.begin(0)?.context("first recording busy")?;
            let mut retired = Vec::new();
            for slot in [
                DeferredLightingSlot::Format31,
                DeferredLightingSlot::Format1c,
                DeferredLightingSlot::Format3d,
            ] {
                bank.publish(DeferredLightingTarget::create(
                    &instance.0,
                    physical,
                    device,
                    slot,
                )?)?;
                let target = bank.acquire(slot).context("target not published")?;
                assert_eq!(target.engine_format(), slot.engine_format());
                assert!(bank.publish(target.clone()).is_err());
                let last = slot.mip_levels() - 1;
                let color = target.color_attachment(last).context("last mip missing")?;
                assert_eq!(color.range.base_mip_level, last);
                assert_eq!(color.extent.width, slot.spec().extent.width >> last);
                assert_eq!(target.storage_mip(last).is_some(), last != 0);
                assert_ne!(target.sampled_chain(), vk::ImageView::null());
                assert!(target.sampled_mip(last).is_some());
                assert!(target.color_attachment(last + 1).is_none());
                if slot == DeferredLightingSlot::Format1c {
                    // A fresh untracked image has no earlier access to order.
                    // Even then this lease must survive bank retirement below.
                    let key = frame.key();
                    let mut rec = crate::startup_reader_chokes::Recording {
                        device,
                        command: frame.command_buffer(),
                        frame: key.generation(),
                        key: Some(key),
                        dynamic_rendering: false,
                        retain: &mut |lease| commands.retain(key, lease),
                    };
                    assert_eq!(order_1c(&mut rec, 0x1c00, &target)?, 0);
                } else {
                    target.retain_for_recording(&mut commands, frame.key())?;
                }
                let barrier = vk::ImageMemoryBarrier::default()
                    .image(target.image())
                    .subresource_range(color_mips(0, slot.mip_levels()))
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::GENERAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
                device.cmd_pipeline_barrier(
                    frame.command_buffer(),
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[barrier],
                );
                retired.push(Arc::downgrade(&target));
            }
            for ((color, sampled), slot) in bank.render_inputs()?.into_iter().zip([SLOTS[1], SLOTS[0], SLOTS[2]]) {
                let target = bank.acquire(slot).unwrap();
                let NativeBinding::Image {
                    role: ImageRole::Color, view, image, range, clear, lease, dimensions, ..
                } = color else { panic!("expected base color") };
                assert_eq!(view, target.base.view);
                assert_ne!(view, vk::ImageView::null());
                assert_eq!(image, target.image());
                assert_eq!((range.base_mip_level, range.level_count), (0, 1));
                assert_eq!(dimensions, (slot.mip_levels(), 1));
                assert_eq!(StartupClear::Color(clear.unwrap()), slot.spec().clear);
                let NativeBinding::Image {
                    role: ImageRole::Sampled, view, image: alias, range, lease: read, ..
                } = sampled else { panic!("expected sampled chain") };
                assert_eq!(alias, image);
                assert_eq!(view, target.sampled_chain());
                assert_eq!((range.base_mip_level, range.level_count), (0, slot.mip_levels()));
                assert!(Arc::ptr_eq(&lease, &read));
                assert!(Arc::ptr_eq(&lease, &(target as Lease)));
            }
            let inputs = bank.sampled_inputs()?;
            for (bound, slot) in inputs.iter().zip([SLOTS[1], SLOTS[0], SLOTS[2]]) {
                let Bound::NativeSampledImage(resolve) = bound else { panic!("expected sampled input") };
                let target = bank.acquire(slot).unwrap();
                let NativeBinding::Image {
                    role, view, image, format, range, dimensions, usage, lease, ..
                } = resolve()? else { panic!("expected image") };
                assert_eq!(role, ImageRole::Sampled);
                assert_eq!(image, target.image());
                assert_eq!(view, target.sampled_chain());
                assert_eq!(format, target.base.spec.format);
                assert_eq!(usage, target.base.spec.usage);
                assert!(usage.contains(vk::ImageUsageFlags::SAMPLED));
                assert_eq!(dimensions, (slot.mip_levels(), 1));
                assert_eq!((range.base_mip_level, range.level_count), (0, slot.mip_levels()));
                assert_eq!((range.base_array_layer, range.layer_count), (0, 1));
                assert!(Arc::ptr_eq(&lease, &(target as Lease)));
            }
            let submitted = commands.submit(frame.key(), vk::SubmitInfo::default())?;
            bank.retire();
            assert!(retired.iter().all(|target| target.upgrade().is_some()));
            for bound in &inputs {
                let Bound::NativeSampledImage(resolve) = bound else { unreachable!() };
                assert!(resolve().is_err(), "recording lease reopened a retired child");
            }
            ensure!(
                commands.wait_complete(submitted, u64::MAX)?,
                "deferred-lighting fence did not retire"
            );
            assert!(retired.iter().all(|target| target.upgrade().is_none()));
        }
        Ok(())
    }

    #[test]
    fn deferred_lighting_retail_recipes() {
        use DeferredLightingSlot::*;
        let slots = [Format31, Format1c, Format3d];
        assert_eq!(
            slots.map(DeferredLightingSlot::child_offset),
            [0x8028, 0x7fe8, 0x8030]
        );
        assert_eq!(
            slots.map(DeferredLightingSlot::engine_format),
            [0x31, 0x1c, 0x3d]
        );
        assert_eq!(slots.map(DeferredLightingSlot::mip_levels), [6, 6, 1]);
        assert_eq!(
            slots.map(|slot| slot.spec().extent.width),
            [1024, 512, 1024]
        );
        assert_eq!(
            slots.map(|slot| slot.spec().format),
            [
                vk::Format::R8G8_UNORM,
                vk::Format::R8G8B8A8_UNORM,
                vk::Format::R8_UNORM
            ]
        );
        assert_eq!(
            slots.map(|slot| slot.spec().usage.contains(vk::ImageUsageFlags::STORAGE)),
            [true, true, false]
        );
        assert_eq!(
            Format31.spec().clear,
            StartupClear::Color([
                f32::from_bits(0x3f008081),
                f32::from_bits(0x3f008081),
                1.0,
                0.0
            ])
        );
    }
}
