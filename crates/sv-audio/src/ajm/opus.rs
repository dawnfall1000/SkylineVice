//! Opus decode behind the AJM batch ABI (codec 24), on `opus-pure`.
//!
//! Input framing (retail `0078A97F`..`0078A9D8`, Kyty `AjmOpusDecoder`): each packet is a
//! little-endian 16-bit byte count followed by one Opus packet. Mapping family 0 is plain
//! mono/stereo, family 1 is the Vorbis surround layout, and family 255 codes one uncoupled
//! mono stream per output channel (RFC 7845 §5.1.1.3; earlier streams self-delimited per
//! RFC 6716 Appendix B).

use opus_pure::{OpusDecoder, OpusMSDecoder};

use super::abi::{
    AjmDecOpusInitializeParameters, INTERNAL_OPUS_INVALID_DATA, OK, RESULT_CODEC_ERROR,
    RESULT_FATAL, RESULT_INVALID_DATA, RESULT_INVALID_PARAMETER, RESULT_NOT_ENOUGH_ROOM,
    RESULT_NOT_INITIALIZED, RESULT_PARTIAL_INPUT, RESULT_TOO_MANY_CHANNELS, SampleEncoding,
};
use super::codec::{DecodeOutcome, encode_f32, encode_i16};

/// 120 ms at 48 kHz: the longest an Opus packet may decode to.
const MAX_PACKET_SAMPLES: usize = 5760;
const SAMPLE_RATE: i32 = 48_000;

enum Streams {
    /// Family 0: one mono or stereo stream.
    Single(Box<OpusDecoder>),
    /// Family 1: Vorbis surround layout.
    Surround(OpusMSDecoder),
    /// Family 255: one mono stream per channel, in output order.
    Independent(Vec<OpusDecoder>),
}

impl Streams {
    fn reset(&mut self) -> opus_pure::Result<()> {
        match self {
            Self::Single(decoder) => decoder.reset_state(),
            Self::Surround(decoder) => decoder.reset_state(),
            Self::Independent(decoders) => {
                decoders.iter_mut().try_for_each(OpusDecoder::reset_state)
            }
        }
    }
}

/// Interleaved output of one stream decoder.
trait OpusSample: Copy + Default {
    fn single(
        decoder: &mut OpusDecoder,
        packet: &[u8],
        frame: usize,
        out: &mut [Self],
    ) -> opus_pure::Result<usize>;
    fn surround(
        decoder: &mut OpusMSDecoder,
        packet: &[u8],
        frame: usize,
        out: &mut [Self],
    ) -> opus_pure::Result<usize>;
}

impl OpusSample for f32 {
    fn single(
        decoder: &mut OpusDecoder,
        packet: &[u8],
        frame: usize,
        out: &mut [f32],
    ) -> opus_pure::Result<usize> {
        decoder.decode(packet, frame, out)
    }
    fn surround(
        decoder: &mut OpusMSDecoder,
        packet: &[u8],
        frame: usize,
        out: &mut [f32],
    ) -> opus_pure::Result<usize> {
        decoder.decode(packet, frame, out)
    }
}

impl OpusSample for i16 {
    // The 16-bit entry points soft-clip like libopus `opus_decode`.
    fn single(
        decoder: &mut OpusDecoder,
        packet: &[u8],
        frame: usize,
        out: &mut [i16],
    ) -> opus_pure::Result<usize> {
        decoder.decode_s16(packet, frame, out)
    }
    fn surround(
        decoder: &mut OpusMSDecoder,
        packet: &[u8],
        frame: usize,
        out: &mut [i16],
    ) -> opus_pure::Result<usize> {
        decoder.decode_s16(packet, frame, out)
    }
}

/// Why a packet did not decode.
#[derive(Debug)]
struct BadPacket;

impl From<opus_pure::Error> for BadPacket {
    fn from(_: opus_pure::Error) -> Self {
        Self
    }
}

/// Decode one packet of `samples` samples per channel into `out` (interleaved, resized).
fn decode_packet<S: OpusSample>(
    streams: &mut Streams,
    channels: usize,
    packet: &[u8],
    samples: usize,
    out: &mut Vec<S>,
    mono: &mut Vec<S>,
) -> Result<(), BadPacket> {
    out.clear();
    out.resize(samples * channels, S::default());
    let produced = match streams {
        Streams::Single(decoder) => S::single(decoder, packet, samples, out)?,
        Streams::Surround(decoder) => S::surround(decoder, packet, samples, out)?,
        Streams::Independent(decoders) => {
            mono.clear();
            mono.resize(samples, S::default());
            let last = decoders.len() - 1;
            let mut data = packet;
            for (channel, decoder) in decoders.iter_mut().enumerate() {
                let produced = if channel == last {
                    S::single(decoder, data, samples, mono)?
                } else {
                    let (standard, used) = self_delimited(data).ok_or(BadPacket)?;
                    data = &data[used..];
                    S::single(decoder, &standard, samples, mono)?
                };
                if produced != samples {
                    return Err(BadPacket);
                }
                for (frame, sample) in out.chunks_exact_mut(channels).zip(mono.iter()) {
                    frame[channel] = *sample;
                }
            }
            samples
        }
    };
    if produced == samples {
        Ok(())
    } else {
        Err(BadPacket)
    }
}

/// Opus decoder state of one AJM instance.
pub struct OpusCodec {
    max_channels: u32,
    encoding: SampleEncoding,
    /// `None` until an initialize job configures the stream (`NOT_INITIALIZED` before).
    streams: Option<(Streams, usize)>,
    total_decoded_samples: u64,
    pcm_f32: Vec<f32>,
    pcm_i16: Vec<i16>,
    mono_f32: Vec<f32>,
    mono_i16: Vec<i16>,
}

impl OpusCodec {
    pub fn new(max_channels: u32, encoding: SampleEncoding) -> Self {
        Self {
            max_channels,
            encoding,
            streams: None,
            total_decoded_samples: 0,
            pcm_f32: Vec::new(),
            pcm_i16: Vec::new(),
            mono_f32: Vec::new(),
            mono_i16: Vec::new(),
        }
    }

    fn outcome(&self, result: i32) -> DecodeOutcome {
        DecodeOutcome {
            result,
            total_decoded_samples: self.total_decoded_samples,
            ..DecodeOutcome::default()
        }
    }

    /// 12-byte `{channel_num, sample_rate, mapping_family}`; validation follows Kyty.
    pub fn initialize(&mut self, params: &[u8]) -> DecodeOutcome {
        self.streams = None;
        self.total_decoded_samples = 0;
        let Some(params) = parse_params(params) else {
            return self.outcome(RESULT_INVALID_PARAMETER | RESULT_FATAL);
        };
        let family = params.mapping_family;
        let channels_max = if family == 1 { 8 } else { 2 };
        if params.channel_num == 0
            || params.channel_num > channels_max
            || params.sample_rate != SAMPLE_RATE as u32
            || (family > 1 && family != 255)
        {
            return self.outcome(RESULT_INVALID_PARAMETER | RESULT_FATAL);
        }
        if params.channel_num > self.max_channels {
            return self.outcome(RESULT_TOO_MANY_CHANNELS | RESULT_FATAL);
        }
        let channels = params.channel_num as usize;
        let streams = match family {
            0 => OpusDecoder::new(SAMPLE_RATE, channels)
                .map(|decoder| Streams::Single(Box::new(decoder))),
            1 => OpusMSDecoder::new(SAMPLE_RATE, channels, 1).map(Streams::Surround),
            _ => (0..channels)
                .map(|_| OpusDecoder::new(SAMPLE_RATE, 1))
                .collect::<opus_pure::Result<Vec<_>>>()
                .map(Streams::Independent),
        };
        match streams {
            Ok(streams) => {
                self.streams = Some((streams, channels));
                self.outcome(OK)
            }
            Err(_) => self.outcome(RESULT_CODEC_ERROR | RESULT_FATAL),
        }
    }

    /// Clear context: decoder history and counters go, the configuration stays.
    pub fn reset(&mut self) -> DecodeOutcome {
        self.total_decoded_samples = 0;
        match self.streams.as_mut().map(|(streams, _)| streams.reset()) {
            Some(Err(_)) => self.outcome(RESULT_CODEC_ERROR | RESULT_FATAL),
            _ => self.outcome(OK),
        }
    }

    pub fn decode(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        multiple_frames: bool,
    ) -> DecodeOutcome {
        let mut outcome = self.outcome(OK);
        let encoding = self.encoding;
        let Some((streams, channels)) = self.streams.as_mut() else {
            outcome.result = RESULT_NOT_INITIALIZED;
            return outcome;
        };
        let channels = *channels;
        if input.is_empty() {
            outcome.result = RESULT_PARTIAL_INPUT;
            return outcome;
        }
        let mut decoded_any = false;
        loop {
            let remaining = &input[outcome.input_consumed..];
            if remaining.is_empty() && decoded_any {
                break;
            }
            if remaining.len() < 2 {
                outcome.result = RESULT_PARTIAL_INPUT;
                break;
            }
            let size = usize::from(u16::from_le_bytes([remaining[0], remaining[1]]));
            if size > remaining.len() - 2 {
                outcome.result = RESULT_PARTIAL_INPUT;
                break;
            }
            let packet = &remaining[2..2 + size];
            let shape = opus_pure::packet::samples_48k(packet)
                .and_then(|samples| Ok((samples, opus_pure::packet::frame_count(packet)?)));
            let (samples, frames) = match shape {
                Ok((samples, frames)) if samples != 0 && samples <= MAX_PACKET_SAMPLES => {
                    (samples, frames)
                }
                _ => {
                    outcome.result = RESULT_CODEC_ERROR | RESULT_INVALID_DATA;
                    outcome.internal_result = INTERNAL_OPUS_INVALID_DATA;
                    break;
                }
            };
            let bytes = samples * channels * encoding.bytes();
            if bytes > output.len() - outcome.output_written {
                outcome.result = RESULT_NOT_ENOUGH_ROOM;
                break;
            }
            let dst = &mut output[outcome.output_written..outcome.output_written + bytes];
            let decoded = match encoding {
                SampleEncoding::S16 => decode_packet(
                    streams,
                    channels,
                    packet,
                    samples,
                    &mut self.pcm_i16,
                    &mut self.mono_i16,
                )
                .map(|()| encode_i16(dst, &self.pcm_i16)),
                SampleEncoding::S32 | SampleEncoding::Float => decode_packet(
                    streams,
                    channels,
                    packet,
                    samples,
                    &mut self.pcm_f32,
                    &mut self.mono_f32,
                )
                .map(|()| encode_f32(dst, &self.pcm_f32, encoding)),
            };
            if decoded.is_err() {
                outcome.result = RESULT_CODEC_ERROR | RESULT_INVALID_DATA;
                outcome.internal_result = INTERNAL_OPUS_INVALID_DATA;
                break;
            }
            outcome.input_consumed += 2 + size;
            outcome.output_written += bytes;
            outcome.frames += u32::try_from(frames).unwrap_or(u32::MAX);
            self.total_decoded_samples += samples as u64;
            decoded_any = true;
            if !multiple_frames {
                break;
            }
        }
        outcome.total_decoded_samples = self.total_decoded_samples;
        outcome
    }
}

fn parse_params(params: &[u8]) -> Option<AjmDecOpusInitializeParameters> {
    let word = |index: usize| -> Option<u32> {
        let bytes = params.get(index * 4..index * 4 + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    Some(AjmDecOpusInitializeParameters {
        channel_num: word(0)?,
        sample_rate: word(1)?,
        mapping_family: word(2)?,
    })
}

/// Read an RFC 6716 §3.2.1 length (one byte below 252, else two).
fn read_length(data: &[u8], pos: &mut usize) -> Option<usize> {
    let first = usize::from(*data.get(*pos)?);
    if first < 252 {
        *pos += 1;
        return Some(first);
    }
    let second = usize::from(*data.get(*pos + 1)?);
    *pos += 2;
    Some(first + 4 * second)
}

/// Convert the self-delimited packet at the front of `data` (RFC 6716 Appendix B) to the
/// standard framing. Returns the standard packet and the bytes the self-delimited one used.
pub(crate) fn self_delimited(data: &[u8]) -> Option<(Vec<u8>, usize)> {
    let toc = *data.first()?;
    let mut pos = 1;
    let mut packet = vec![toc];
    let payload = match toc & 3 {
        0 => read_length(data, &mut pos)?,
        1 => read_length(data, &mut pos)?.checked_mul(2)?,
        2 => {
            // Standard code 2 keeps N1 and drops the trailing N2.
            let start = pos;
            let first = read_length(data, &mut pos)?;
            packet.extend_from_slice(&data[start..pos]);
            first + read_length(data, &mut pos)?
        }
        _ => {
            let count = *data.get(pos)?;
            pos += 1;
            packet.push(count);
            let frames = usize::from(count & 0x3f);
            if frames == 0 {
                return None;
            }
            let mut padding = 0usize;
            if count & 0x40 != 0 {
                loop {
                    let byte = *data.get(pos)?;
                    pos += 1;
                    packet.push(byte);
                    if byte == 255 {
                        padding += 254;
                    } else {
                        padding += usize::from(byte);
                        break;
                    }
                }
            }
            let frame_bytes = if count & 0x80 != 0 {
                // VBR: N1..N(M-1) stay, the extra NM is dropped.
                let mut total = 0usize;
                for _ in 1..frames {
                    let start = pos;
                    total += read_length(data, &mut pos)?;
                    packet.extend_from_slice(&data[start..pos]);
                }
                total + read_length(data, &mut pos)?
            } else {
                // CBR: the extra field is the common frame size.
                read_length(data, &mut pos)?.checked_mul(frames)?
            };
            frame_bytes.checked_add(padding)?
        }
    };
    let end = pos.checked_add(payload)?;
    packet.extend_from_slice(data.get(pos..end)?);
    Some((packet, end))
}
