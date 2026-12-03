//! Row-180 C08 builder (`063263F0`): the extent of the key-`8B006F` transient from the scene depth view.
//!
//! ELF VAs; PE RVA = VA + 0x10000. Mounted as a child of `startup_output` (`#[path]`), so it reads the scene
//! attachment registry exactly like `startup_alpha_resolve`.
//!
//! Stock contract (ELF, private IDA copy, static; `target/handoff-survey-stop-r8-1a.md`):
//! `063288BE  rax = [0BF1A428]`  (scene depth publication, producer `0423866A`; native: the address of the
//! `vk::ImageView` inside the native attachment, not an engine view object)
//! `063288E0  rcx = [rax+8]; eax = byte [rax+0x12]; xmm0 = dword [rcx+0x38]`  (backing +0x38/+0x3A = u16 width,
//! height of the depth backing; view byte +0x12 bits 1..4 = mip)
//! `063288ED  bextr eax,eax,0x401; vpsrlw xmm0,xmm0,eax; vpmaxuw xmm0,xmm0,[rbx+0x80]; [rbx+0xB0] = xmm0`
//! -> the fmt-0x29 description (`0632894D`, key `8B006F`) is the depth extent >> mip, at least `[rbx+0x80]`.
//! The native publication has no `+8` backing and no `+0x12` byte: stock faulted at `+0x38` (survey r8-1a).
//!
//! The thunk (`attach_ps5_row180_c08_lanes.py`) passes the publication here. `0` = not the live native scene
//! depth owner: stock replay, original failure path. `usize::MAX` = bridge refusal: focused `ud2`. Otherwise the
//! result carries the two stock inputs: `NATIVE | mip << 32 | height << 16 | width`.

use crate::startup_guard_log::effect_bridge_result;
use crate::startup_scene_registry::SCENE_ATTACHMENTS;
use anyhow::{Context, Result, ensure};

/// `SCENE_ATTACHMENTS` index of the reconstruction depth attachment (`0424_85FF`, format 0x14, usage 0x148).
const SCENE_DEPTH_INDEX: usize = 5;
const DEPTH_FORMAT: u8 = 0x14;
/// Bit 40 marks a native answer; a zero extent can then never be mistaken for "stock".
pub(crate) const NATIVE: u64 = 1 << 40;

pub(crate) fn encode(width: u32, height: u32, mip: u32) -> Result<u64> {
    ensure!(
        (1..=0xFFFF).contains(&width) && (1..=0xFFFF).contains(&height) && mip <= 0xF,
        "scene depth extent {width}x{height} mip {mip} does not fit the 16-bit engine fields"
    );
    Ok(NATIVE | u64::from(mip) << 32 | u64::from(height) << 16 | u64::from(width))
}

/// Owner qualification. Only the live native scene depth attachment, matched by publication identity and engine
/// format, is answered; everything else (null, a stock view object, no owner) is the stock path.
pub(crate) fn depth_extent(publication: usize) -> Result<u64> {
    if publication == 0 {
        return Ok(0);
    }
    let attachments = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    let Some(owner) = attachments[SCENE_DEPTH_INDEX].as_ref() else {
        return Ok(0);
    };
    let binding = owner.target.binding();
    if publication != std::ptr::from_ref(binding.view).addr() || owner.fields[7] != DEPTH_FORMAT {
        return Ok(0);
    }
    // The published view is mip 0 of a single-mip image (`mip_levels == 1`), so the view header's mip is 0.
    encode(binding.extent.width, binding.extent.height, 0)
}

/// # Safety
/// Called from the byte-checked thunk at ELF `063288E0` with the value of `[0BF1A428]`; the value is only
/// compared, never dereferenced.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c08_depth_extent(publication: usize) -> usize {
    effect_bridge_result("row 180 C08 scene depth extent", || depth_extent(publication))
        .map_or(usize::MAX, |value| value as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_carries_the_stock_inputs_and_refuses_what_does_not_fit() {
        let v = encode(1280, 720, 0).unwrap();
        assert_eq!(v & 0xFFFF_FFFF, 1280 | 720 << 16);
        assert_eq!((v >> 32) & 0xF, 0);
        assert_ne!(v, 0);
        assert_ne!(v as usize, usize::MAX);
        assert_eq!(encode(3, 2, 2).unwrap() >> 32 & 0xF, 2);
        for (w, h, m) in [(0, 720, 0), (1280, 0, 0), (0x1_0000, 1, 0), (1, 0x1_0000, 0), (1, 1, 16)] {
            assert!(encode(w, h, m).is_err(), "{w}x{h} mip {m}");
        }
    }

    #[test]
    fn unclaimed_publications_replay_stock() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        SCENE_ATTACHMENTS.lock().unwrap()[SCENE_DEPTH_INDEX] = None;
        assert_eq!(depth_extent(0).unwrap(), 0);
        assert_eq!(depth_extent(0x1234_5678).unwrap(), 0); // no native owner: a stock view object
        assert_eq!(unsafe { skylinevice_row180_c08_depth_extent(0x1234_5678) }, 0);
    }

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn scene_depth_extent_rtx_5080() -> Result<()> {
        use super::super::{
            PublishedSceneAttachment, SceneAttachment, StartupClear, TitleAttachmentDesc,
        };
        use ash::vk;
        use std::ffi::CStr;
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?
        };
        let (physical, name) = unsafe { instance.enumerate_physical_devices()? }
            .into_iter()
            .find_map(|p| {
                let properties = unsafe { instance.get_physical_device_properties(p) };
                let name = unsafe { CStr::from_ptr(properties.device_name.as_ptr()) }
                    .to_string_lossy()
                    .into_owned();
                name.contains("RTX 5080").then_some((p, name))
            })
            .context("RTX 5080 not found")?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .context("no graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None)?
        };
        // The retail scene depth recipe (`0424_85FF`): 1280x720 D32F, usage 0x148, options 1 / option byte 2.
        let depth = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 1280, height: 720 },
            layers: 1,
            kind: 1,
            format: 0x14,
            layout_request: 0xff,
            sample_mode: 0,
            mip_levels: 1,
            options: 1,
            option_byte: 2,
            usage_flags: 0x148,
            clear: StartupClear::Depth(0.0),
        };
        let mut fields = [0u8; 14];
        fields[7] = DEPTH_FORMAT;
        let target = unsafe { SceneAttachment::create(&instance, physical, &device, depth)? };
        // As in `skylinevice_create_startup_scene_attachment`: the publication is taken from the registered owner
        // (the address of the view handle moves with the struct, so it must not be taken before the insert).
        let publication = {
            let mut owners = SCENE_ATTACHMENTS.lock().unwrap();
            let owner = owners[SCENE_DEPTH_INDEX].insert(PublishedSceneAttachment { generation: 1, fields, target });
            std::ptr::from_ref(owner.target.binding().view).addr()
        };

        let native = unsafe { skylinevice_row180_c08_depth_extent(publication) } as u64;
        assert_eq!(native, NATIVE | 1280 | 720 << 16, "{name}");
        // what the stock instructions would have produced: dims dword, and `bextr` over `mip << 1`
        assert_eq!(native as u32, 1280 | 720 << 16);
        assert_eq!((native >> 32) & 0xF, 0); // mip 0: the depth view header's mip field
        // another address (a stock view object, a stale pointer, a different native view) replays stock
        for other in [publication + 8, publication ^ 0x1000, 8usize, usize::MAX >> 1] {
            assert_eq!(unsafe { skylinevice_row180_c08_depth_extent(other) }, 0, "{other:#x}");
        }
        assert_eq!(unsafe { skylinevice_row180_c08_depth_extent(0) }, 0);
        // the published format must stay the engine's depth format, else the owner does not answer
        SCENE_ATTACHMENTS.lock().unwrap()[SCENE_DEPTH_INDEX].as_mut().unwrap().fields[7] = 0x29;
        assert_eq!(unsafe { skylinevice_row180_c08_depth_extent(publication) }, 0);
        SCENE_ATTACHMENTS.lock().unwrap()[SCENE_DEPTH_INDEX].as_mut().unwrap().fields[7] = DEPTH_FORMAT;
        assert_eq!(unsafe { skylinevice_row180_c08_depth_extent(publication) } as u64, native);

        let taken = SCENE_ATTACHMENTS.lock().unwrap()[SCENE_DEPTH_INDEX].take();
        drop(taken);
        assert_eq!(unsafe { skylinevice_row180_c08_depth_extent(publication) }, 0);
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        eprintln!("{name}: 1280x720 D32F scene depth answered natively, everything else stock");
        Ok(())
    }
}
