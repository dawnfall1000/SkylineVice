//! Device-local companion for the depth-pyramid startup and resize producer.

use crate::vk_device::with_startup_device;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_scene_mips::SceneMipChain;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_BIAS: usize = 0x10000;
const ROOT: usize = 0x0b3e_fc98;
static WHOLE_VIEW: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DepthPyramidCompanionSelectedWholeViewGlobal20"));
const SAMPLED_VIEWS: usize = 0x0b3e_fcb0;
const STORAGE_VIEWS: usize = 0x0b3e_fd30;
const VIEW_SLOTS: usize = 16;
const NAME: u64 = 0x1a21_f435_2433_74c6;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    extent: vk::Extent2D,
    aliases: usize,
}

impl Shape {
    fn decode(fields: [u8; 14]) -> Result<Self> {
        let extent = vk::Extent2D {
            width: u16::from_le_bytes([fields[0], fields[1]]).into(),
            height: u16::from_le_bytes([fields[2], fields[3]]).into(),
        };
        let max_side = extent.width.max(extent.height);
        ensure!(
            extent.width.is_power_of_two() && extent.height.is_power_of_two(),
            "invalid depth pyramid extent {extent:?}"
        );
        let aliases = max_side.ilog2() as usize;
        ensure!(
            aliases <= VIEW_SLOTS
                && fields[4..] == [1, 0, 1, 0x29, 0xff, 0, aliases as u8, 0, 0, 0],
            "invalid depth pyramid view description {fields:02x?}"
        );
        Ok(Self { extent, aliases })
    }
}

pub(crate) struct DepthPyramidCompanion {
    image: usize,
    device: vk::Device,
    shape: Shape,
    chain: SceneMipChain,
}

#[allow(dead_code)] // Consumed by native depth-pyramid dispatch and its readers.
impl DepthPyramidCompanion {
    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.shape.extent
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.chain.image()
    }

    pub(crate) fn sampled_chain(&self) -> vk::ImageView {
        *self.chain.sampled_chain()
    }

    pub(crate) fn sampled_mip(&self, mip: usize) -> Option<vk::ImageView> {
        Self::alias(&self.chain.sampled_mips()[..self.shape.aliases], mip)
    }

    pub(crate) fn storage_mip(&self, mip: usize) -> Option<vk::ImageView> {
        Self::alias(&self.chain.storage_mips()[..self.shape.aliases], mip)
    }

    fn alias(views: &[vk::ImageView], mip: usize) -> Option<vk::ImageView> {
        views
            .get(mip)
            .copied()
            .filter(|view| *view != vk::ImageView::null())
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

static OWNER: Mutex<Option<Arc<DepthPyramidCompanion>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_depth_pyramid_companion_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // New consumers acquire the current generation before recording.
pub(crate) fn depth_pyramid_companion(image: usize) -> Result<Option<Arc<DepthPyramidCompanion>>> {
    let active = OWNER
        .lock()
        .ok()
        .context("depth pyramid owner lock poisoned")?;
    if let Some(owner) = active.as_ref() {
        ensure!(owner.image == image, "depth pyramid title image changed");
    }
    Ok(active.clone())
}

unsafe fn stock_word(image: *const u8, elf: usize) -> usize {
    unsafe { image.add(PE_BIAS + elf).cast::<usize>().read_unaligned() }
}

/// Replaces the constructor at ELF 01BC7B33. The engine already computed
/// the actual power-of-two extent using its two current dimension getters.
/// 0 runs the warm stock constructor, 1 rejoins the original epilogue,
/// 2 reaches the mandatory root failure.
///
/// # Safety
/// The pinned cut supplies the title mapping and live original arguments.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_depth_pyramid_companion(
    image: *const u8,
    name: u64,
    previous: usize,
    fields: *const [u8; 14],
    usage: u32,
) -> u32 {
    effect_bridge_result("startup depth pyramid companion", || {
        ensure!(!image.is_null() && !fields.is_null() && name == NAME && usage == 0x88,
            "unexpected depth pyramid constructor arguments");
        let mut active = OWNER.lock().ok().context("depth pyramid owner lock poisoned")?;
        ensure!(unsafe { stock_word(image, ROOT) } == previous, "depth pyramid warm owner changed");
        if previous != 0 {
            ensure!(active.is_none(), "conflicting stock and native depth pyramid owners");
            return Ok(0);
        }
        ensure!(unsafe {
            stock_word(image, (*WHOLE_VIEW)) == 0
                && (0..VIEW_SLOTS).all(|mip| {
                    stock_word(image, SAMPLED_VIEWS + mip * 8) == 0
                        && stock_word(image, STORAGE_VIEWS + mip * 8) == 0
                })
        }, "depth pyramid retains foreign stock aliases");
        let shape = Shape::decode(unsafe { fields.read_unaligned() })?;
        let replacement = with_startup_device(|instance, physical, device| {
            if let Some(owner) = active.as_ref() {
                ensure!(owner.image == image.addr() && owner.device == device.handle(),
                    "depth pyramid requires retirement before device replacement");
                if owner.shape == shape {
                    return Ok(None);
                }
            }
            let chain = unsafe {
                SceneMipChain::create_depth_pyramid(instance, physical, device, shape.extent, shape.aliases)?
            };
            Ok(Some(Arc::new(DepthPyramidCompanion {
                image: image.addr(), device: device.handle(), shape, chain,
            })))
        })?;
        if let Some(replacement) = replacement {
            eprintln!("SkylineVice depth pyramid companion {}x{}, {} levels, {} sampled and {} writable mip views",
                shape.extent.width, shape.extent.height, shape.aliases.max(1),
                (0..shape.aliases).filter(|&mip| replacement.sampled_mip(mip).is_some()).count(),
                (0..shape.aliases).filter(|&mip| replacement.storage_mip(mip).is_some()).count());
            let retired = active.replace(replacement);
            skylinevice_depth_pyramid_companion_native.store(1, Ordering::Release);
            drop(active);
            drop(retired);
        }
        Ok(1)
    }).unwrap_or(2)
}

/// Unpublish at the stock backing release. Recorded work retains its Arc
/// until the actual Vulkan submission retires.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_depth_pyramid_companion(image: usize) -> u32 {
    effect_bridge_result("retire depth pyramid companion", || {
        let mut active = OWNER
            .lock()
            .ok()
            .context("depth pyramid owner lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(owner.image == image, "depth pyramid teardown image changed");
        let retired = active.take();
        skylinevice_depth_pyramid_companion_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
