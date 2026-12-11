//! Guest-visible AJM layouts, status codes and flags (SysV x86_64).
//!
//! Sources: `third_party/KytyPS5/src/libs/ajm.cpp` and `ajm/decoder.h` (layouts, codec IDs,
//! result bits, instance flags) and the retail contract in `docs/engine/ps5-retail-ajm.md`
//! with its fixture `tools/title-startup/tests/av/ps5-ajm-opus-fixture.cpp` (24-byte batch
//! info, 24-byte decode sideband, deferred publication, one-shot receipts).

use std::ffi::c_void;

/// `SceAjmBatchInfo` as the title's job builders see it. Only these three fields are written;
/// the retail fixture allocates exactly 24 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AjmBatchInfo {
    pub buffer: *mut c_void,
    pub offset: usize,
    pub size: usize,
}

/// `SceAjmBatchError`: written by `BatchStart` and `BatchWait`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AjmBatchError {
    pub error_code: i32,
    pub job_addr: *const c_void,
    pub cmd_offset: u32,
    pub job_ra: *const c_void,
}

impl AjmBatchError {
    pub const ZERO: Self = Self {
        error_code: 0,
        job_addr: std::ptr::null(),
        cmd_offset: 0,
        job_ra: std::ptr::null(),
    };
}

/// One scatter/gather span of `sceAjmBatchJobDecodeSplit`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AjmBuffer {
    pub address: *mut c_void,
    pub size: usize,
}

/// `SceAjmSidebandResult`: the 8-byte result of initialize and clear-context jobs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AjmSidebandResult {
    pub result: i32,
    pub internal_result: i32,
}

/// `SceAjmSidebandStream`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AjmSidebandStream {
    pub size_consumed: i32,
    pub size_produced: i32,
    pub total_decoded_samples: u64,
}

/// Result + stream: the 24-byte sideband of decode and decode-split jobs. The retail helper
/// reserves exactly 24 bytes; no multiple-frame record follows it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AjmDecodeSideband {
    pub result: AjmSidebandResult,
    pub stream: AjmSidebandStream,
}

/// `{channel_num, sample_rate, mapping_family}`: the 12-byte Opus initialize parameters.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AjmDecOpusInitializeParameters {
    pub channel_num: u32,
    pub sample_rate: u32,
    pub mapping_family: u32,
}

const _: () = {
    assert!(size_of::<AjmBatchInfo>() == 24);
    assert!(size_of::<AjmBatchError>() == 32);
    assert!(size_of::<AjmBuffer>() == 16);
    assert!(size_of::<AjmSidebandResult>() == 8);
    assert!(size_of::<AjmDecodeSideband>() == 24);
    assert!(size_of::<AjmDecOpusInitializeParameters>() == 12);
};

// Codec IDs (`SceAjmCodecType`).
pub const CODEC_MP3_DEC: u32 = 0;
pub const CODEC_OPUS_DEC: u32 = 24;

/// Codec IDs the library accepts as arguments at all (Kyty `AjmCodecIsValid`).
pub fn codec_is_valid(codec: u32) -> bool {
    matches!(codec, 0 | 1 | 2 | 3 | 4 | 12 | 13 | 14 | 22 | 23 | 24)
}

/// Codecs with a native decoder here. The title registers exactly these two
/// (`0838596F`, `08385988`).
pub fn codec_is_supported(codec: u32) -> bool {
    matches!(codec, CODEC_MP3_DEC | CODEC_OPUS_DEC)
}

// Function status codes (negative `SCE_AJM_ERROR_*`).
pub const OK: i32 = 0;
pub const ERROR_INVALID_CONTEXT: i32 = 0x8093_0002_u32 as i32;
/// Not in Kyty; libSceAjm numbering, used for a destroyed or foreign instance.
pub const ERROR_INVALID_INSTANCE: i32 = 0x8093_0003_u32 as i32;
/// Not in Kyty; libSceAjm numbering, used for an unknown or already consumed batch receipt.
pub const ERROR_INVALID_BATCH: i32 = 0x8093_0004_u32 as i32;
pub const ERROR_INVALID_PARAMETER: i32 = 0x8093_0005_u32 as i32;
/// Not in Kyty; libSceAjm numbering, used when all 0x3fff instance slots are live.
pub const ERROR_OUT_OF_RESOURCES: i32 = 0x8093_0007_u32 as i32;
pub const ERROR_CODEC_NOT_SUPPORTED: i32 = 0x8093_0008_u32 as i32;
/// Not in Kyty; libSceAjm numbering, used when a started batch does not parse.
pub const ERROR_MALFORMED_BATCH: i32 = 0x8093_0011_u32 as i32;
pub const ERROR_JOB_CREATION: i32 = 0x8093_0012_u32 as i32;

// Per-job sideband result bits (`SCE_AJM_RESULT_*`).
pub const RESULT_NOT_INITIALIZED: i32 = 0x0000_0001;
pub const RESULT_INVALID_DATA: i32 = 0x0000_0002;
pub const RESULT_INVALID_PARAMETER: i32 = 0x0000_0004;
pub const RESULT_PARTIAL_INPUT: i32 = 0x0000_0008;
pub const RESULT_NOT_ENOUGH_ROOM: i32 = 0x0000_0010;
pub const RESULT_TOO_MANY_CHANNELS: i32 = 0x0000_0040;
pub const RESULT_CODEC_ERROR: i32 = 0x4000_0000;
pub const RESULT_FATAL: i32 = 0x8000_0000_u32 as i32;

/// Internal result Kyty reports for undecodable Opus data.
pub const INTERNAL_OPUS_INVALID_DATA: i32 = 0x1043;

// Instance flags (`sceAjmInstanceCreate`).
pub const INSTANCE_FLAG_MAX_CHANNEL_MASK: u64 = 0x7f;
pub const INSTANCE_FLAG_FORMAT_OFFSET: u64 = 7;
pub const INSTANCE_FLAG_FORMAT_MASK: u64 = 0x7;
pub const INSTANCE_FLAG_RESAMPLE: u64 = 1 << 12;

/// Instance IDs carry the codec above a 14-bit slot (`(codec << 14) | slot`).
pub const INSTANCE_SLOT_BITS: u32 = 14;
pub const INSTANCE_SLOT_MASK: u32 = (1 << INSTANCE_SLOT_BITS) - 1;

// Job record sizes the title's batch storage is budgeted for (Kyty `AJM_JOB_*_SIZE`).
pub const JOB_CONTROL_SIZE: usize = 48;
pub const JOB_RUN_SIZE: usize = 64;
pub const JOB_SPLIT_BASE_SIZE: usize = 32;
pub const JOB_SPLIT_SPAN_SIZE: usize = 16;

/// PCM sample encoding selected by instance flags bits 7..9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleEncoding {
    S16,
    S32,
    Float,
}

impl SampleEncoding {
    pub fn from_instance_flags(flags: u64) -> Option<Self> {
        match (flags >> INSTANCE_FLAG_FORMAT_OFFSET) & INSTANCE_FLAG_FORMAT_MASK {
            0 => Some(Self::S16),
            1 => Some(Self::S32),
            2 => Some(Self::Float),
            _ => None,
        }
    }

    pub fn bytes(self) -> usize {
        match self {
            Self::S16 => 2,
            Self::S32 | Self::Float => 4,
        }
    }
}

/// Max channels from instance flags; 0 means the stereo default (Kyty `AjmCreateDecoder`).
pub fn instance_max_channels(flags: u64) -> u32 {
    match (flags & INSTANCE_FLAG_MAX_CHANNEL_MASK) as u32 {
        0 => 2,
        n => n,
    }
}
