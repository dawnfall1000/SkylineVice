//! Four sampled one-texel defaults from the parallel scene startup job.

use crate::renderer_resources::upload_startup_sampled_batch;
use crate::startup_default_textures::{
    DefaultTexture, SampledDefaultTextureInput, SampledDefaultTextureShape,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const DESCRIPTION: [u8; 14] = [1, 0, 1, 0, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 0];
static ROOTS: std::sync::LazyLock<[usize; 4]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("ArenaAttachGlobal1069") + 0x10000), (sv_core::sym!("ArenaAttachGlobal1203") + 0x10000), (sv_core::sym!("ArenaAttachGlobal1073") + 0x10000), (sv_core::sym!("ArenaAttachGlobal1071") + 0x10000)]);

static SCENE_DEFAULT_COLORS: Mutex<Option<[DefaultTexture; 4]>> = Mutex::new(None);

/// Read by the byte-checked PE guards before replaying a legacy root load.
#[unsafe(no_mangle)]
pub static skylinevice_scene_default_colors_ready: AtomicU32 = AtomicU32::new(0);

/// # Safety
/// The byte-checked engine producer passes its mapped image and the live
/// 14-byte descriptor and 16 bytes of original stack texels at ELF 064EF626.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_scene_default_colors(
    image: *const u8,
    description: *const [u8; 14],
    samples: *const [[u8; 4]; 4],
) -> bool {
    bridge(|| {
        ensure!(
            unsafe { description.read_unaligned() } == DESCRIPTION,
            "unexpected scene one-texel texture description"
        );
        let [white, black, gray, blue] = unsafe { samples.read_unaligned() };
        let texels = [gray, blue, white, black];
        ensure!(
            texels.map(u32::from_le_bytes) == [0xff19_1919, 0xffff_0000, u32::MAX, 0xff00_0000]
                && ROOTS
                    .into_iter()
                    .all(|rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() } == 0),
            "scene one-texel defaults disagree with the stock producer"
        );
        let mut published = SCENE_DEFAULT_COLORS
            .lock()
            .ok()
            .context("scene texture lock poisoned")?;
        ensure!(
            published.is_none(),
            "scene default textures are already published"
        );
        let inputs = texels.each_ref().map(|pixels| SampledDefaultTextureInput {
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D {
                width: 1,
                height: 1,
                depth: 1,
            },
            shape: SampledDefaultTextureShape::D2,
            pixels,
        });
        let textures: [DefaultTexture; 4] = upload_startup_sampled_batch(&inputs)?
            .wait()?
            .try_into()
            .map_err(|_| {
                anyhow::anyhow!("scene default upload returned the wrong texture count")
            })?;
        eprintln!(
            "SkylineVice published four scene RGBA8 defaults: {:?}",
            textures.each_ref().map(DefaultTexture::sampled_view)
        );
        *published = Some(textures);
        skylinevice_scene_default_colors_ready.store(1, Ordering::Release);
        Ok(())
    })
}

/// No draw reader has crossed the native guards yet. The initial transfer
/// fence completed before these images were published.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_scene_default_colors() -> bool {
    bridge(|| {
        let mut published = SCENE_DEFAULT_COLORS
            .lock()
            .ok()
            .context("scene texture lock poisoned")?;
        skylinevice_scene_default_colors_ready.store(0, Ordering::Release);
        published.take();
        Ok(())
    })
}

fn bridge(work: impl FnOnce() -> Result<()> + std::panic::UnwindSafe) -> bool {
    match std::panic::catch_unwind(work) {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice scene default colors refused: {error:#}");
            false
        }
        Err(_) => false,
    }
}
