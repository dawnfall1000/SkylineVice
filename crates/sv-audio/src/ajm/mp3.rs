//! MPEG-1/2/2.5 Layer III decode behind the AJM batch ABI (codec 0), on `nanomp3-core`
//! (a bit-exact Rust port of minimp3).
//!
//! The title registers MP3 at `08385988` and has static MP3 instance arms at `00B09DF6` and
//! `08380520`; no MP3 decode was observed in the sampled menu path. Input is a raw frame
//! stream; the frame header parser follows Kyty `AjmParseMp3Header` (Layer III only, no free
//! format).

use nanomp3_core::{DecodeError, Decoder, MAX_SAMPLES_PER_FRAME};

use super::abi::{
    OK, RESULT_CODEC_ERROR, RESULT_INVALID_DATA, RESULT_NOT_ENOUGH_ROOM, RESULT_PARTIAL_INPUT,
    SampleEncoding,
};
use super::codec::{DecodeOutcome, encode_f32, encode_i16};

/// One parsed Layer III frame header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mp3Header {
    pub header: u32,
    pub frame_size: usize,
    pub channels: usize,
    pub samples_per_channel: usize,
    pub bitrate: u32,
    pub sample_rate: u32,
}

/// Parse the header at the front of `data` (Kyty `AjmParseMp3Header`).
pub fn parse_header(data: &[u8]) -> Option<Mp3Header> {
    let header = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    if header & 0xffe0_0000 != 0xffe0_0000 {
        return None;
    }
    let version = (header >> 19) & 3;
    let layer = (header >> 17) & 3;
    let bitrate_index = ((header >> 12) & 0xf) as usize;
    let rate_index = ((header >> 10) & 3) as usize;
    let padding = (header >> 9) & 1;
    let mode = (header >> 6) & 3;
    if version == 1 || layer != 1 || rate_index == 3 || bitrate_index == 0 || bitrate_index == 15 {
        return None;
    }
    const RATES: [[u32; 3]; 4] = [
        [11025, 12000, 8000],
        [0, 0, 0],
        [22050, 24000, 16000],
        [44100, 48000, 32000],
    ];
    const MPEG1: [u32; 16] = [
        0, 32000, 40000, 48000, 56000, 64000, 80000, 96000, 112000, 128000, 160000, 192000, 224000,
        256000, 320000, 0,
    ];
    const MPEG2: [u32; 16] = [
        0, 8000, 16000, 24000, 32000, 40000, 48000, 56000, 64000, 80000, 96000, 112000, 128000,
        144000, 160000, 0,
    ];
    let mpeg1 = version == 3;
    let sample_rate = RATES[version as usize][rate_index];
    let bitrate = if mpeg1 {
        MPEG1[bitrate_index]
    } else {
        MPEG2[bitrate_index]
    };
    if sample_rate == 0 || bitrate == 0 {
        return None;
    }
    let frame_size =
        (if mpeg1 { 144 * bitrate } else { 72 * bitrate } / sample_rate + padding) as usize;
    Some(Mp3Header {
        header,
        frame_size,
        channels: if mode == 3 { 1 } else { 2 },
        samples_per_channel: if mpeg1 { 1152 } else { 576 },
        bitrate,
        sample_rate,
    })
}

/// MP3 decoder state of one AJM instance.
pub struct Mp3Codec {
    encoding: SampleEncoding,
    decoder: Decoder,
    total_decoded_samples: u64,
    /// One frame plus a copy of its header: minimp3 only accepts a frame once it sees the
    /// next sync word, and AJM jobs may carry exactly one frame.
    sync: Vec<u8>,
    pcm_i16: Vec<i16>,
    pcm_f32: Vec<f32>,
}

impl Mp3Codec {
    pub fn new(encoding: SampleEncoding) -> Self {
        Self {
            encoding,
            decoder: Decoder::new(),
            total_decoded_samples: 0,
            sync: Vec::new(),
            pcm_i16: vec![0; MAX_SAMPLES_PER_FRAME],
            pcm_f32: vec![0.0; MAX_SAMPLES_PER_FRAME],
        }
    }

    fn outcome(&self, result: i32) -> DecodeOutcome {
        DecodeOutcome {
            result,
            total_decoded_samples: self.total_decoded_samples,
            ..DecodeOutcome::default()
        }
    }

    /// MP3 takes no initialize parameters; initialize starts a fresh stream.
    pub fn initialize(&mut self) -> DecodeOutcome {
        self.reset()
    }

    pub fn reset(&mut self) -> DecodeOutcome {
        self.decoder = Decoder::new();
        self.total_decoded_samples = 0;
        self.outcome(OK)
    }

    pub fn decode(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        multiple_frames: bool,
    ) -> DecodeOutcome {
        let mut outcome = self.outcome(OK);
        let mut decoded_any = false;
        let mut pos = 0usize;
        loop {
            // Skip tags or junk up to the next Layer III header, as the FFmpeg parser does.
            let Some(skip) = (pos..input.len()).find(|&i| parse_header(&input[i..]).is_some())
            else {
                pos = input.len();
                if !decoded_any {
                    outcome.result = RESULT_PARTIAL_INPUT;
                }
                break;
            };
            pos = skip;
            let Some(header) = parse_header(&input[pos..]) else {
                break;
            };
            if header.frame_size > input.len() - pos {
                outcome.result = RESULT_PARTIAL_INPUT;
                break;
            }
            let sample_bytes = header.channels * self.encoding.bytes();
            let bytes = header.samples_per_channel * sample_bytes;
            if bytes > output.len() - outcome.output_written {
                outcome.result = RESULT_NOT_ENOUGH_ROOM;
                break;
            }
            let frame = &input[pos..pos + header.frame_size];
            self.sync.clear();
            self.sync.extend_from_slice(frame);
            self.sync.extend_from_slice(&frame[..4]);
            let (decoded, info) = match self.encoding {
                SampleEncoding::S16 => {
                    let (used, info) = self.decoder.decode(&self.sync, &mut self.pcm_i16);
                    (used, info)
                }
                SampleEncoding::S32 | SampleEncoding::Float => {
                    let (used, info) = self.decoder.decode(&self.sync, &mut self.pcm_f32);
                    (used, info)
                }
            };
            if decoded != header.frame_size {
                outcome.result = RESULT_CODEC_ERROR | RESULT_INVALID_DATA;
                break;
            }
            pos += header.frame_size;
            outcome.frames += 1;
            match info {
                Ok(info) => {
                    let channels = usize::from(info.channels.num());
                    let samples = info.samples_produced * channels;
                    let written = samples * self.encoding.bytes();
                    if written > output.len() - outcome.output_written {
                        outcome.result = RESULT_NOT_ENOUGH_ROOM;
                        break;
                    }
                    let dst = &mut output[outcome.output_written..outcome.output_written + written];
                    match self.encoding {
                        SampleEncoding::S16 => encode_i16(dst, &self.pcm_i16[..samples]),
                        SampleEncoding::S32 | SampleEncoding::Float => {
                            encode_f32(dst, &self.pcm_f32[..samples], self.encoding)
                        }
                    }
                    outcome.output_written += written;
                    self.total_decoded_samples += info.samples_produced as u64;
                }
                // The bit reservoir of a stream entered mid-way is missing for a frame or two;
                // minimp3 consumes such a frame without producing PCM.
                Err(DecodeError::ReservoirUnavailable(_)) => {}
                Err(_) => {
                    outcome.result = RESULT_CODEC_ERROR | RESULT_INVALID_DATA;
                    break;
                }
            }
            decoded_any = true;
            if !multiple_frames || pos == input.len() {
                break;
            }
        }
        outcome.input_consumed = pos;
        outcome.total_decoded_samples = self.total_decoded_samples;
        outcome
    }
}
