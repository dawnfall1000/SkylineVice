//! Native per-stem decode of a multichannel Opus AWC, checking each packet
//! against the engine voice/AJM contract it will meet at runtime.
//!
//! Engine contract (retail ELF VAs):
//! - 0x00B099EA voice format 0xB; buffers scale per channel (0x3C00 bytes,
//!   fixed 0x7800 ring => at most 2 channels per voice).
//! - 0x00B09BF9 sceAjmInstanceCreate(codec 24, flags = channels & 0x7F) and
//!   0x00B09C8E BatchJobInitialize {channels, rate=[voice+0xDC], family 0}.
//!   The pinned provider refuses family 0 with >2 channels and rates other
//!   than 48000 (Ajm.cpp 526..528).
//! - 0x0078A97F..0x0078A9D8: a group is up to four length-prefixed packets
//!   of one page; 0x0078A9D8..0x0078AA13 admits it only with more than
//!   8 * [voice+0xD4] = 8 * 0x3C0 * channels free ring bytes, i.e. four
//!   960-sample s16 frames. A packet longer than 960 samples per channel
//!   would overrun that reservation.
//! - 0x0078ACB9 sceAjmBatchJobDecodeSplit; 0x0078ACD8 advances the full
//!   group; 0x0078AB28 publishes produced s16 bytes to the voice ring.

use crate::awc::{
    Block, CODEC_OPUS, Multichannel, opus_packet_samples, opus_packet_stereo, page_packets,
};

/// Engine group size (packets per DecodeSplit).
pub const GROUP_PACKETS: usize = 4;
/// Largest packet the engine's four-frame ring reservation admits.
pub const MAX_PACKET_SAMPLES: usize = 960;

#[derive(Debug, Default, Clone)]
pub struct StemReport {
    pub id: u32,
    pub stem_channels: u8,
    pub header_samples: u64,
    pub packets: u64,
    pub groups: u64,
    pub packet_samples: u64,
    pub decoded_samples: u64,
    pub peak: i16,
    pub sum_sq: f64,
    pub nonzero_samples: u64,
    pub value_count: u64,
    pub max_packet_bytes: usize,
    pub contract: Vec<String>,
    pub decode_errors: u64,
    pub block_sample_mismatch: Vec<(usize, u64, u32)>,
    /// Sum over blocks of (block_samples - skip_samples), interleaved count.
    pub play_samples: u64,
    /// Blocks whose play span disagrees with the seek table delta.
    pub seek_mismatch: Vec<(usize, u64, u64)>,
    /// Final-block packet samples beyond `block_samples` (end padding).
    pub tail_padding: u64,
    /// All blocks were walked (no --max-blocks cut).
    pub complete: bool,
}

impl StemReport {
    pub fn rms_dbfs(&self) -> f64 {
        if self.value_count == 0 || self.sum_sq == 0.0 {
            return f64::NEG_INFINITY;
        }
        let r = (self.sum_sq / self.value_count as f64).sqrt() / 32768.0;
        20.0 * r.log10()
    }
    /// Samples the engine trims after the last played frame: the header
    /// length is exact, the block spans round up to whole 20 ms frames.
    /// Accepted when within two frames (interleaved count).
    pub fn end_trim(&self) -> Option<u64> {
        let ch = self.stem_channels.clamp(1, 2) as u64;
        let trim = self.play_samples.checked_sub(self.header_samples)?;
        (trim <= 2 * MAX_PACKET_SAMPLES as u64 * ch).then_some(trim)
    }

    pub fn ok(&self) -> bool {
        self.contract.is_empty()
            && self.decode_errors == 0
            && self.block_sample_mismatch.is_empty()
            && self.seek_mismatch.is_empty()
            && (!self.complete || self.end_trim().is_some())
    }
}

/// Sink for decoded interleaved s16 PCM per stem (e.g. a WAV writer).
pub trait PcmSink {
    fn write(&mut self, stem: usize, pcm: &[i16]);
}

impl PcmSink for () {
    fn write(&mut self, _: usize, _: &[i16]) {}
}

pub fn decode_all(
    awc: &[u8],
    mc: &Multichannel,
    max_blocks: Option<usize>,
    sink: &mut dyn PcmSink,
) -> Vec<StemReport> {
    let chans = &mc.format.channels;
    let mut reports: Vec<StemReport> = chans
        .iter()
        .map(|c| StemReport {
            id: c.id,
            stem_channels: c.stem_channels,
            header_samples: c.samples as u64,
            ..Default::default()
        })
        .collect();
    let mut decoders: Vec<Option<opus_pure::OpusDecoder>> = Vec::with_capacity(chans.len());
    for (i, c) in chans.iter().enumerate() {
        let r = &mut reports[i];
        if c.codec != CODEC_OPUS {
            r.contract.push(format!("codec {} is not AWC Opus (11)", c.codec));
        }
        if c.rate != 48_000 {
            r.contract.push(format!("rate {} refused by provider (48000 only)", c.rate));
        }
        if !(1..=2).contains(&c.stem_channels) {
            r.contract.push(format!(
                "stem channels {} exceed voice ring (2) / family-0 limit",
                c.stem_channels
            ));
        }
        decoders.push(
            opus_pure::OpusDecoder::new(48_000, c.stem_channels.clamp(1, 2) as usize).ok(),
        );
    }
    let blocks = mc.format.block_count as usize;
    let blocks = max_blocks.map_or(blocks, |m| m.min(blocks));
    let complete = blocks == mc.format.block_count as usize;
    for r in &mut reports {
        r.complete = complete;
    }
    let mut pcm = vec![0i16; MAX_PACKET_SAMPLES * 6 * 2];
    for b in 0..blocks {
        let block = match mc.block(awc, b).and_then(|bytes| Block::parse(bytes, chans.len(), b)) {
            Ok(x) => x,
            Err(e) => {
                for r in &mut reports {
                    r.contract.push(e.to_string());
                }
                break;
            }
        };
        for (s, pages) in block.pages.iter().enumerate() {
            let r = &mut reports[s];
            let ch = r.stem_channels.clamp(1, 2) as usize;
            let mut block_samples = 0u64;
            // Pre-roll the engine discards before publishing (interleaved).
            let mut skip = block.channels[s].skip_samples as usize;
            for (pi, page) in pages.iter().enumerate() {
                let packets = match page_packets(page) {
                    Ok(p) => p,
                    Err(at) => {
                        r.contract.push(format!("block {b} page {pi}: bad length at {at:#x}"));
                        continue;
                    }
                };
                r.groups += packets.len().div_ceil(GROUP_PACKETS) as u64;
                for pkt in packets {
                    r.packets += 1;
                    r.max_packet_bytes = r.max_packet_bytes.max(pkt.len());
                    let n = opus_packet_samples(pkt).unwrap_or(0);
                    if (n == 0 || n > MAX_PACKET_SAMPLES) && r.contract.len() < 16 {
                        r.contract.push(format!(
                            "block {b} page {pi}: packet of {n} samples/ch outside 1..=960"
                        ));
                    }
                    if opus_packet_stereo(pkt) != Some(ch == 2) && r.contract.len() < 16 {
                        r.contract.push(format!("block {b} page {pi}: TOC stereo bit != stem channels {ch}"));
                    }
                    r.packet_samples += n as u64;
                    block_samples += (n * ch) as u64;
                    let Some(dec) = decoders[s].as_mut() else { continue };
                    match dec.decode_s16(pkt, MAX_PACKET_SAMPLES * 6, &mut pcm) {
                        Ok(got) => {
                            let out = &pcm[..got * ch];
                            r.decoded_samples += got as u64;
                            r.value_count += out.len() as u64;
                            for &v in out {
                                if v != 0 {
                                    r.nonzero_samples += 1;
                                }
                                r.peak = r.peak.max(v.saturating_abs());
                                r.sum_sq += (v as f64) * (v as f64);
                            }
                            let drop = skip.min(out.len());
                            skip -= drop;
                            sink.write(s, &out[drop..]);
                        }
                        Err(_) => r.decode_errors += 1,
                    }
                }
            }
            let bc = block.channels[s];
            let declared = bc.block_samples as u64;
            let last = b + 1 == mc.format.block_count as usize;
            // The final block carries at most one extra frame of end padding.
            if last && block_samples >= declared && block_samples - declared <= (MAX_PACKET_SAMPLES * ch) as u64 {
                r.tail_padding += block_samples - declared;
            } else if block_samples != declared {
                r.block_sample_mismatch.push((b, block_samples, bc.block_samples));
            }
            let play = declared.saturating_sub(bc.skip_samples as u64);
            r.play_samples += play;
            if let (Some(&a), Some(&n)) = (mc.seek.get(b), mc.seek.get(b + 1)) {
                let delta = (n as u64).saturating_sub(a as u64);
                if delta != play {
                    r.seek_mismatch.push((b, play, delta));
                }
            }
        }
    }
    reports
}
