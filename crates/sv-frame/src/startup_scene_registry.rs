//! Published scene target registry: one lock per published scene resource and the regular targets.
use sv_vkcore::startup_scene_mips::SceneMipChain;
use crate::startup_regular_targets::RegularTarget;
use sv_vkcore::startup_targets::{
    PackedSceneTarget, SceneAttachment, SceneColorTarget, SceneTargetBatch,
};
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

/// CPU-side shape of the engine texture-view record that stock code reads
/// through `RetailPackedSceneColorPrimary` (ELF 0x0BF1A400).
///
/// Only the fields the verified readers touch are populated; every console
/// slot stays null. Offsets are from the readers (ELF VAs):
/// * `+0x08` backing pointer, read at 931DCD, 36B3F3B, 36B6449/36B648C and
///   64E6D7A. Null takes each reader's stock null-backing branch (931DF3 -> 932406
///   stores a null slot, 36B3F42/36B6450/36B6490 skip the bookkeeping call). The
///   native resource is keyed by the record address in [`PACKED_SCENE`].
/// * `+0x13` format byte in the descriptor enum (2F318EF/2F31983, sub_11EBD40,
///   4237595): `0x56`.
/// * `+0x18/+0x1C` access range, read only behind a non-null backing (36B3F5C).
#[repr(C)]
pub struct PackedSceneRecord {
    vtable: usize,
    backing: usize,
    _pad10: [u8; 3],
    format: u8,
    _pad14: u32,
    range: [u32; 2],
    _tail: [u8; 0x20],
}

impl PackedSceneRecord {
    pub const SIZE: usize = 0x40;
    pub const BACKING: usize = 0x08;
    pub const FORMAT: usize = 0x13;
    pub const RANGE: usize = 0x18;

    pub fn new(format: u8) -> Self {
        Self {
            vtable: 0,
            backing: 0,
            _pad10: [0; 3],
            format,
            _pad14: 0,
            range: [0; 2],
            _tail: [0; 0x20],
        }
    }

    pub fn address(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }
}

/// Native owner behind ELF 0x0BF1A400 / 0x0BF1A408. `publication` is
/// `[primary record, writable companion identity]`; the title's producer thunk
/// reads it as `[rax]` and `[rax+8]`.
pub struct PublishedPackedScene {
    pub output_generation: u64,
    pub inputs: ([u8; 14], u32, [u32; 4], u32),
    pub publication: [usize; 2],
    // Views precede the record: dropped before it, no title cell outlives them.
    pub target: PackedSceneTarget,
    pub record: Box<PackedSceneRecord>,
}

impl PublishedPackedScene {
    pub fn new(
        output_generation: u64,
        inputs: ([u8; 14], u32, [u32; 4], u32),
        target: PackedSceneTarget,
    ) -> Box<Self> {
        let record = Box::new(PackedSceneRecord::new(inputs.0[7]));
        let publication = [record.address(), std::ptr::from_ref(target.storage_identity()).addr()];
        Box::new(Self { output_generation, inputs, publication, target, record })
    }

    pub fn publication_address(&self) -> usize {
        std::ptr::from_ref(&self.publication).addr()
    }
}

/// One lock, leaf-level: never held across an engine call or while taking any
/// other registry lock, and Vulkan objects are created before it is taken.
pub static PACKED_SCENE: Mutex<Option<Box<PublishedPackedScene>>> = Mutex::new(None);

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

#[cfg(test)]
mod packed_tests {
    //! Publishes the packed tinted-shadow target for producer site 0x04247561
    //! (PE RVA, ELF 0x04237561) and replays, over the published bytes only, the
    //! field reads of every stock reader of ELF 0x0BF1A400 (see
    //! `target/handoff-r19-a.md` for the reader table).
    use super::*;
    use crate::startup_scene_retire::retire_startup_scene_group;
    use anyhow::{Context, Result};
    use std::mem::{offset_of, size_of};
    use sv_vkcore::startup_targets::{StartupClear, TitleAttachmentDesc};

    const PRIMARY_CELL: usize = 0x0bf1_a400;
    const COMPANION_CELL: usize = 0x0bf1_a408;

    unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
        unsafe { ((base + offset) as *const T).read_unaligned() }
    }

    #[test]
    fn record_layout_matches_reader_offsets() {
        assert_eq!(size_of::<PackedSceneRecord>(), PackedSceneRecord::SIZE);
        assert_eq!(offset_of!(PackedSceneRecord, backing), PackedSceneRecord::BACKING);
        assert_eq!(offset_of!(PackedSceneRecord, format), PackedSceneRecord::FORMAT);
        assert_eq!(offset_of!(PackedSceneRecord, range), PackedSceneRecord::RANGE);
        let record = PackedSceneRecord::new(0x56);
        let at = record.address();
        unsafe {
            assert_eq!(read::<u8>(at, 0x13), 0x56);
            assert_eq!(read::<u64>(at, 0x08), 0);
        }
    }

    #[test]
    fn packed_scene_publishes_and_serves_stock_readers_rtx() -> Result<()> {
        use ash::vk;
        use std::ffi::CStr;

        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?
        };
        let devices = unsafe { instance.enumerate_physical_devices()? };
        let physical = *devices
            .iter()
            .find(|p| {
                let props = unsafe { instance.get_physical_device_properties(**p) };
                unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                    .to_string_lossy()
                    .contains("RTX 5080")
            })
            .or(devices.first())
            .context("no Vulkan device")?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .context("no graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?
        };

        // The producer's description (ELF 0x04237500..0x0423755C): 2560x1440,
        // one layer, kind 1, format 0x56, layout 0xFF, one mip, usage 0xA8, white.
        let mut fields = [0u8; 14];
        fields[0..2].copy_from_slice(&2560u16.to_le_bytes());
        fields[2..4].copy_from_slice(&1440u16.to_le_bytes());
        fields[4..6].copy_from_slice(&1u16.to_le_bytes());
        fields[6..10].copy_from_slice(&0x00ff_5601u32.to_le_bytes());
        fields[10] = 1;
        let description = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 2560, height: 1440 },
            layers: 1,
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: 0,
            option_byte: 0,
            usage_flags: 0xa8,
            clear: StartupClear::Color([1.0; 4]),
        };
        assert!(PackedSceneTarget::accepts(&description));
        let target = unsafe { PackedSceneTarget::create(&instance, physical, &device, description)? };
        let binding = target.primary();
        assert_eq!(binding.format, vk::Format::A1R5G5B5_UNORM_PACK16);
        assert_eq!(binding.extent, description.extent);
        let inputs = (fields, 0xa8, [1.0f32; 4].map(f32::to_bits), 0);
        let published = PublishedPackedScene::new(1, inputs, target);
        let publication_at = published.publication_address();
        assert_ne!(published.publication[0], 0);
        assert_ne!(published.publication[1], 0);
        assert_ne!(published.publication[0], published.publication[1]);
        *PACKED_SCENE.lock().unwrap() = Some(published);

        // The title thunk at 04247561: `mov r14,[rax]` (stored to 0BF1A400 at
        // 042375FB) and `mov rax,[rax+8]` (stored to 0BF1A408).
        let mut pe = vec![0u8; 0x0d71_0000];
        let image = pe.as_mut_ptr();
        let cell = |elf: usize| unsafe { image.add(elf + 0x10000).cast::<usize>() };
        let primary: usize = unsafe { read(publication_at, 0) };
        let companion: usize = unsafe { read(publication_at, 8) };
        unsafe {
            cell(PRIMARY_CELL).write_unaligned(primary);
            cell(COMPANION_CELL).write_unaligned(companion);
        }

        // Reader replays over the published cell contents. ELF VAs.
        let primary: usize = unsafe { cell(PRIMARY_CELL).read_unaligned() };
        assert_ne!(primary, 0, "stock null branch must not be taken");
        unsafe {
            // 2F318E5/2F31979 (+2F318EF/2F31983): movzx ecx, byte [rcx+13h].
            assert_eq!(read::<u8>(primary, 0x13), 0x56);
            // sub_11EBD40 stores the same byte for each bound attachment (v17).
            assert_eq!(read::<u8>(primary, 19), 0x56);
            // 4237595..42375B7: format 0x56 is outside {0x14, 0x28, 0x37, 0x76}.
            let format = u64::from(read::<u8>(primary, 0x13));
            assert!(!(format <= 0x37 && (0x80010000100000u64 >> format) & 1 == 1) && format != 0x76);
            // 931DCD / 36B3F3B / 36B6449 / 36B648C: [rec+8] is the backing. Null
            // takes the stock null-backing branch (932406 stores a null slot;
            // 36B3F42, 36B6450, 36B6493 skip the bookkeeping call).
            assert_eq!(read::<usize>(primary, 0x08), 0);
            // 644E7A5/644EC91: `cmp rbx,1; sbb esi,0` -> two attachments.
            assert_eq!(2 - u32::from(primary < 1), 2);
        }
        let companion: usize = unsafe { cell(COMPANION_CELL).read_unaligned() };
        assert_ne!(companion, 0);

        // 64E6D05 retirement owner: a mixed publication is refused (UD2 route),
        // the matched pair retires once, a cold call replays stock.
        unsafe { cell(COMPANION_CELL).write_unaligned(0) };
        assert_eq!(unsafe { retire_startup_scene_group(image, 0x064e_6d05) }, 2);
        unsafe { cell(COMPANION_CELL).write_unaligned(companion) };
        assert!(PACKED_SCENE.lock().unwrap().is_some());
        assert_eq!(unsafe { retire_startup_scene_group(image, 0x064e_6d05) }, 1);
        assert!(PACKED_SCENE.lock().unwrap().is_none());
        unsafe {
            assert_eq!(cell(PRIMARY_CELL).read_unaligned(), 0);
            assert_eq!(cell(COMPANION_CELL).read_unaligned(), 0);
        }
        assert_eq!(unsafe { retire_startup_scene_group(image, 0x064e_6d05) }, 0);
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
