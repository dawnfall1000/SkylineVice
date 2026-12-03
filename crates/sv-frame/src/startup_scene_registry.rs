//! Published scene target registry: one lock per published scene resource and the regular targets.
use sv_vkcore::startup_scene_mips::SceneMipChain;
use crate::startup_regular_targets::RegularTarget;
use sv_vkcore::startup_targets::{SceneAttachment, SceneColorTarget, SceneTargetBatch};
use sv_vkcore::vk_buffers::OwnedBuffer;
use ash::vk;
use std::sync::{Arc, Mutex};

pub static SCENE_COLOR: Mutex<Option<Box<PublishedSceneColor>>> = Mutex::new(None);

pub static SCENE_TARGETS: Mutex<[Option<Box<PublishedSceneTarget>>; 27]> =
    Mutex::new([const { None }; 27]);

pub static SCENE_MIPS: Mutex<[Option<Box<SceneMipChain>>; 5]> = Mutex::new([const { None }; 5]);

pub static SCENE_RW_MIPS: Mutex<(Option<Box<SceneMipChain>>, [usize; 3])> =
    Mutex::new((None, [0; 3]));

pub static SCENE_ATTACHMENTS: Mutex<[Option<PublishedSceneAttachment>; 17]> =
    Mutex::new([const { None }; 17]);

pub static SCENE_DEPTH_ALIASES: Mutex<[usize; 4]> = Mutex::new([0; 4]);

/// Format byte of the read-only depth alias for `publication`, if one is published.
pub fn startup_scene_read_only_depth_format(publication: usize) -> anyhow::Result<Option<u8>> {
    use anyhow::{Context, ensure};
    let aliases = SCENE_DEPTH_ALIASES.lock().ok().context("scene depth alias lock poisoned")?;
    if aliases[1] == 0 {
        return Ok(None);
    }
    ensure!(publication == aliases[1], "scene read-only depth alias publication changed");
    // 0423901A sets the descriptor format byte to zero. 01BCA3E0
    // copies that byte to the engine header used by CPU recipe keys.
    Ok(Some(0))
}

pub const SCENE_DIMENSION_BYTES: usize = 6 * 0x20;

pub static SCENE_DIMENSIONS: Mutex<Option<PublishedSceneDimensions>> = Mutex::new(None);

pub static SCENE_STORAGE: Mutex<Option<PublishedSceneStorage>> = Mutex::new(None);

pub static REGULAR_TARGETS: Mutex<[Option<RegularTarget>; 2]> = Mutex::new([None, None]);

pub struct PublishedSceneDimensions {
    pub generation: u64,
    pub bytes: [u8; SCENE_DIMENSION_BYTES],
    pub buffer: OwnedBuffer,
}

pub struct PublishedSceneStorage {
    pub generation: u64,
    pub count: u32,
    pub _buffer: OwnedBuffer,
    pub binding: vk::DescriptorBufferInfo,
    pub publication: [usize; 2],
}

pub struct PublishedSceneAttachment {
    pub generation: u64,
    pub fields: [u8; 14],
    pub target: SceneAttachment,
}

pub struct PublishedSceneTarget {
    pub output_generation: u64,
    pub inputs: ([u8; 14], u32, [u32; 4], u32),
    pub publication: [usize; 3],
    pub target: Arc<SceneTargetBatch>,
}

pub struct PublishedSceneColor {
    pub output_generation: u64,
    pub inputs: ([u8; 14], u32, [u32; 4]),
    pub targets: SceneColorTarget,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SceneColorPublication {
    pub attachment: usize,
    pub companion: usize,
}

impl PublishedSceneColor {
    pub fn publication(&self) -> SceneColorPublication {
        SceneColorPublication {
            attachment: std::ptr::from_ref(self.targets.color().view).addr(),
            companion: std::ptr::from_ref(self.targets.companion().view).addr(),
        }
    }
}

pub fn scene_extent(fields: &[u8; 14]) -> vk::Extent2D {
    vk::Extent2D {
        width: u32::from(u16::from_le_bytes([fields[0], fields[1]])),
        height: u32::from(u16::from_le_bytes([fields[2], fields[3]])),
    }
}
