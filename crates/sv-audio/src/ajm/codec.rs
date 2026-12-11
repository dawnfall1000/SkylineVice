//! Codec-independent decode plumbing: the per-job outcome, PCM encoders and the codec enum.

use super::abi::{
    AjmDecodeSideband, AjmSidebandResult, AjmSidebandStream, CODEC_MP3_DEC, CODEC_OPUS_DEC,
    RESULT_CODEC_ERROR, RESULT_FATAL, SampleEncoding,
};
use super::mp3::Mp3Codec;
use super::opus::OpusCodec;

/// What one initialize, clear or decode job did to its instance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DecodeOutcome {
    pub result: i32,
    pub internal_result: i32,
    pub input_consumed: usize,
    pub output_written: usize,
    /// Samples per channel produced since initialize or clear.
    pub total_decoded_samples: u64,
    pub frames: u32,
}

impl DecodeOutcome {
    pub fn status(result: i32) -> Self {
        Self {
            result,
            ..Self::default()
        }
    }

    pub fn sideband_result(&self) -> AjmSidebandResult {
        AjmSidebandResult {
            result: self.result,
            internal_result: self.internal_result,
        }
    }

    pub fn decode_sideband(&self) -> AjmDecodeSideband {
        AjmDecodeSideband {
            result: self.sideband_result(),
            stream: AjmSidebandStream {
                size_consumed: clamp_i32(self.input_consumed),
                size_produced: clamp_i32(self.output_written),
                total_decoded_samples: self.total_decoded_samples,
            },
        }
    }
}

fn clamp_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Write interleaved float PCM in `encoding` (`dst` holds exactly `src.len()` samples).
pub fn encode_f32(dst: &mut [u8], src: &[f32], encoding: SampleEncoding) {
    match encoding {
        SampleEncoding::Float => {
            for (out, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src) {
                *out = s.to_le_bytes();
            }
        }
        SampleEncoding::S32 => {
            for (out, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src) {
                *out = f32_to_i32(*s).to_le_bytes();
            }
        }
        SampleEncoding::S16 => {
            for (out, s) in dst.as_chunks_mut::<2>().0.iter_mut().zip(src) {
                *out = f32_to_i16(*s).to_le_bytes();
            }
        }
    }
}

/// Write interleaved 16-bit PCM (`dst` holds exactly `src.len()` samples).
pub fn encode_i16(dst: &mut [u8], src: &[i16]) {
    for (out, s) in dst.as_chunks_mut::<2>().0.iter_mut().zip(src) {
        *out = s.to_le_bytes();
    }
}

fn f32_to_i16(sample: f32) -> i16 {
    // NaN maps to 0 through the saturating cast.
    (sample * 32768.0).round().clamp(-32768.0, 32767.0) as i16
}

fn f32_to_i32(sample: f32) -> i32 {
    (f64::from(sample) * 2_147_483_648.0)
        .round()
        .clamp(-2_147_483_648.0, 2_147_483_647.0) as i32
}

/// The decoder owned by one AJM instance.
pub enum Codec {
    Opus(Box<OpusCodec>),
    Mp3(Box<Mp3Codec>),
}

impl Codec {
    /// Decoder for a supported codec ID, or `None`.
    pub fn new(codec: u32, max_channels: u32, encoding: SampleEncoding) -> Option<Self> {
        match codec {
            CODEC_OPUS_DEC => Some(Self::Opus(Box::new(OpusCodec::new(max_channels, encoding)))),
            CODEC_MP3_DEC => Some(Self::Mp3(Box::new(Mp3Codec::new(encoding)))),
            _ => None,
        }
    }

    /// `sceAjmBatchJobInitialize`: (re)configure from the codec parameters.
    pub fn initialize(&mut self, params: &[u8]) -> DecodeOutcome {
        guarded(|| match self {
            Self::Opus(codec) => codec.initialize(params),
            Self::Mp3(codec) => codec.initialize(),
        })
    }

    /// `sceAjmBatchJobClearContext`: drop history, pending data and decoded-sample counters.
    pub fn reset(&mut self) -> DecodeOutcome {
        guarded(|| match self {
            Self::Opus(codec) => codec.reset(),
            Self::Mp3(codec) => codec.reset(),
        })
    }

    /// Decode `input` into `output` (one packet, or as many as fit when `multiple_frames`).
    pub fn decode(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        multiple_frames: bool,
    ) -> DecodeOutcome {
        guarded(|| match self {
            Self::Opus(codec) => codec.decode(input, output, multiple_frames),
            Self::Mp3(codec) => codec.decode(input, output, multiple_frames),
        })
    }
}

/// A panic inside a codec must not unwind into the guest; report it as a fatal codec error.
fn guarded(run: impl FnOnce() -> DecodeOutcome) -> DecodeOutcome {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| DecodeOutcome::status(RESULT_CODEC_ERROR | RESULT_FATAL))
}
