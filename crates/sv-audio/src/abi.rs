//! Console result codes and guest structure layouts of the two output libraries.
//! Layouts are local to this crate; nothing else in the host sees them.

pub const OK: i32 = 0;

/// libSceAudioOut2 results.
pub mod out2 {
    pub const INVALID_PARAM: i32 = 0x8026_8001_u32 as i32;
    pub const OUT_OF_RESOURCE: i32 = 0x8026_8002_u32 as i32;
    pub const ALREADY_INITIALIZED: i32 = 0x8026_8004_u32 as i32;
    pub const BUSY: i32 = 0x8026_8007_u32 as i32;
    pub const NOT_READY: i32 = 0x8026_8008_u32 as i32;
    pub const INVALID_PORT: i32 = 0x8026_8009_u32 as i32;
    pub const INVALID_POINTER: i32 = 0x8026_800C_u32 as i32;
    pub const INVALID_USER: i32 = 0x8026_8010_u32 as i32;
    pub const PORT_FULL: i32 = 0x8026_8012_u32 as i32;
}

/// Legacy libSceAudioOut results.
pub mod out {
    pub const INVALID_PORT: i32 = 0x8026_0003_u32 as i32;
    pub const INVALID_POINTER: i32 = 0x8026_0004_u32 as i32;
    pub const PORT_FULL: i32 = 0x8026_0005_u32 as i32;
    pub const INVALID_SIZE: i32 = 0x8026_0006_u32 as i32;
    pub const INVALID_FORMAT: i32 = 0x8026_0007_u32 as i32;
    pub const INVALID_SAMPLE_FREQ: i32 = 0x8026_0008_u32 as i32;
    pub const INVALID_PORT_TYPE: i32 = 0x8026_000A_u32 as i32;
    pub const INVALID_MIXLEVEL: i32 = 0x8026_0014_u32 as i32;
    pub const INVALID_PARAM: i32 = 0x8026_0016_u32 as i32;
}

/// AudioOut2 port attribute ids.
pub const ATTR_PCM: u32 = 0;
pub const ATTR_GAIN: u32 = 1;
pub const ATTR_POSITION: u32 = 3;
pub const ATTR_SPREAD: u32 = 4;
pub const ATTR_AMBISONICS: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextParam {
    pub max_ports: u32,
    pub max_object_ports: u32,
    pub guarantee_object_ports: u32,
    pub queue_depth: u32,
    pub num_grains: u32,
    pub flags: u32,
    pub reserved: [u32; 10],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PortParam {
    pub port_type: u16,
    pub pad: u16,
    pub data_format: u32,
    pub sampling_freq: u32,
    pub flags: u32,
    pub user_handle: u64,
    pub reserved: [u32; 10],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Attribute {
    pub attribute_id: u32,
    pub reserved: i32,
    pub value: *const u8,
    pub value_size: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortState {
    pub output: u16,
    pub num_channels: u8,
    pub pad1: u8,
    pub volume: i16,
    pub reroute_counter: u16,
    pub flags: u32,
    pub pad2: u32,
    pub reserved: [u64; 6],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeakerAngle {
    pub azimuth: i16,
    pub elevation: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeakerInfo {
    pub kind: u8,
    pub pad1: u8,
    pub pad2: i16,
    pub available_bits: u32,
    pub flags: u32,
    pub pad3: u32,
    pub speaker_angle: [SpeakerAngle; 16],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpeakerArrayParam {
    pub positions: *const [f32; 3],
    pub count: u32,
    pub is_3d: u8,
    pub buffer: *mut u8,
    pub size: usize,
    pub correction_type: u32,
    pub correction_gain: f32,
    pub reserved: [u32; 6],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AmbisonicsDecodeParam {
    pub ordering: u32,
    pub height_aware: u8,
    pub reserved: [u32; 6],
}

const _: () = {
    assert!(size_of::<ContextParam>() == 64);
    assert!(size_of::<PortParam>() == 64);
    assert!(size_of::<Attribute>() == 24);
    assert!(size_of::<PortState>() == 64);
    assert!(size_of::<SpeakerInfo>() == 80);
    assert!(size_of::<SpeakerArrayParam>() == 64);
    assert!(size_of::<AmbisonicsDecodeParam>() == 32);
};
