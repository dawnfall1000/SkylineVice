//! AJM service tests through the exported SysV entry points, mirroring the retail fixture
//! (`tools/title-startup/tests/av/ps5-ajm-opus-fixture.cpp`) plus codec edge cases.

use std::ffi::c_void;
use std::ptr;

use opus_pure::{Application, OpusEncoder};

use super::opus::self_delimited;
use super::*;

const OPUS_MONO_S16: u64 = 1;
const OPUS_STEREO_S16: u64 = 2;
const OPUS_STEREO_FLOAT: u64 = 2 | (2 << INSTANCE_FLAG_FORMAT_OFFSET);
const PACKET_SAMPLES: usize = 960;

fn new_context() -> u32 {
    let mut context = 0;
    assert_eq!(
        unsafe { skylinevice_native_ajm_initialize(4, &mut context) },
        OK
    );
    assert_ne!(context, 0);
    assert_eq!(
        skylinevice_native_ajm_module_register(context, CODEC_MP3_DEC, 0),
        OK
    );
    assert_eq!(
        skylinevice_native_ajm_module_register(context, CODEC_OPUS_DEC, 0),
        OK
    );
    context
}

fn new_instance(context: u32, codec: u32, flags: u64) -> u32 {
    let mut instance = 0;
    assert_eq!(
        unsafe { skylinevice_native_ajm_instance_create(context, codec, flags, &mut instance) },
        OK
    );
    assert_eq!(instance >> INSTANCE_SLOT_BITS, codec);
    assert_ne!(instance & INSTANCE_SLOT_MASK, 0);
    instance
}

/// Title-owned batch storage (0x5000 bytes, as the retail slots) and its info record.
struct Batch {
    storage: Vec<u8>,
    info: AjmBatchInfo,
}

impl Batch {
    fn new() -> Box<Self> {
        Self::with_size(0x5000)
    }

    fn with_size(size: usize) -> Box<Self> {
        let mut batch = Box::new(Self {
            storage: vec![0xCD; size],
            info: AjmBatchInfo {
                buffer: ptr::null_mut(),
                offset: 7,
                size: 0,
            },
        });
        let buffer = batch.storage.as_mut_ptr().cast::<c_void>();
        assert_eq!(
            unsafe { skylinevice_native_ajm_batch_initialize(buffer, size, &mut batch.info) },
            OK
        );
        assert_eq!(batch.info.offset, 0);
        assert_eq!(batch.info.size, size);
        batch
    }

    /// Start, wait once, and check the receipt cannot be consumed twice.
    fn submit(&mut self, context: u32) {
        let mut receipt = 0;
        let mut error = AjmBatchError {
            error_code: -1,
            ..AjmBatchError::ZERO
        };
        assert_eq!(
            unsafe {
                skylinevice_native_ajm_batch_start(
                    context,
                    &self.info,
                    0x28,
                    &mut error,
                    &mut receipt,
                )
            },
            OK
        );
        assert_ne!(receipt, 0);
        assert_eq!(error.error_code, 0);
        assert_eq!(
            unsafe { skylinevice_native_ajm_batch_wait(context, receipt, 0, &mut error) },
            OK
        );
        assert_eq!(
            unsafe { skylinevice_native_ajm_batch_wait(context, receipt, 0, ptr::null_mut()) },
            ERROR_INVALID_BATCH
        );
    }
}

fn tone(channels: usize, packets: usize, hz: f32) -> Vec<i16> {
    (0..PACKET_SAMPLES * packets)
        .flat_map(|i| {
            let phase = i as f32 * hz * std::f32::consts::TAU / 48_000.0;
            (0..channels).map(move |c| ((phase + c as f32).sin() * 12_000.0) as i16)
        })
        .collect()
}

/// Encode `packets` 20 ms packets.
fn opus_packets(channels: usize, packets: usize, hz: f32) -> Vec<Vec<u8>> {
    let mut encoder = OpusEncoder::new(48_000, channels, Application::Audio).expect("encoder");
    let pcm = tone(channels, packets, hz);
    pcm.chunks_exact(PACKET_SAMPLES * channels)
        .map(|frame| {
            let mut packet = vec![0u8; 4000];
            let size = encoder
                .encode_s16(frame, PACKET_SAMPLES, &mut packet)
                .expect("encode");
            packet.truncate(size);
            packet
        })
        .collect()
}

/// The retail input framing: little-endian 16-bit size before each packet.
fn framed(packets: &[Vec<u8>]) -> Vec<u8> {
    packets
        .iter()
        .flat_map(|packet| {
            (packet.len() as u16)
                .to_le_bytes()
                .into_iter()
                .chain(packet.iter().copied())
        })
        .collect()
}

fn initialize(context: u32, instance: u32, params: [u32; 3]) -> AjmSidebandResult {
    let mut batch = Batch::new();
    let mut result = AjmSidebandResult {
        result: -1,
        internal_result: -1,
    };
    let status = unsafe {
        skylinevice_native_ajm_batch_job_initialize(
            &mut batch.info,
            instance,
            params.as_ptr().cast(),
            size_of_val(&params),
            (&raw mut result).cast(),
        )
    };
    assert_eq!(status, OK);
    assert_eq!(batch.info.offset, JOB_CONTROL_SIZE);
    assert_eq!(result.result, -1, "queueing does not publish");
    batch.submit(context);
    result
}

fn split(
    context: u32,
    instance: u32,
    input: &[u8],
    outputs: &mut [&mut [i16]],
) -> AjmDecodeSideband {
    let mut batch = Batch::new();
    let inputs = [AjmBuffer {
        address: input.as_ptr().cast_mut().cast(),
        size: input.len(),
    }];
    let spans: Vec<AjmBuffer> = outputs
        .iter_mut()
        .map(|span| AjmBuffer {
            address: span.as_mut_ptr().cast(),
            size: size_of_val(*span),
        })
        .collect();
    let mut publication = (
        AjmDecodeSideband {
            result: AjmSidebandResult {
                result: -1,
                internal_result: -1,
            },
            ..Default::default()
        },
        u64::MAX,
    );
    let status = unsafe {
        skylinevice_native_ajm_batch_job_decode_split(
            &mut batch.info,
            instance,
            inputs.as_ptr(),
            1,
            spans.as_ptr(),
            spans.len(),
            (&raw mut publication.0).cast(),
        )
    };
    assert_eq!(status, OK);
    assert_eq!(
        batch.info.offset,
        JOB_SPLIT_BASE_SIZE + JOB_SPLIT_SPAN_SIZE * (1 + spans.len())
    );
    assert_eq!(
        publication.0.result.result, -1,
        "split does not publish before start"
    );
    drop(spans); // Descriptors were copied into the batch record.
    batch.submit(context);
    assert_eq!(
        publication.1,
        u64::MAX,
        "no multiple-frame record after the 24-byte sideband"
    );
    publication.0
}

#[test]
fn registration_matches_title_codecs() {
    let context = new_context();
    assert_eq!(
        skylinevice_native_ajm_module_register(context, 1, 0),
        ERROR_CODEC_NOT_SUPPORTED
    );
    assert_eq!(
        skylinevice_native_ajm_module_register(context, 99, 0),
        ERROR_INVALID_PARAMETER
    );
    assert_eq!(
        skylinevice_native_ajm_module_register(context, CODEC_OPUS_DEC, 1),
        ERROR_INVALID_PARAMETER
    );
    assert_eq!(
        skylinevice_native_ajm_module_register(0, CODEC_OPUS_DEC, 0),
        ERROR_INVALID_CONTEXT
    );
    assert_eq!(
        skylinevice_native_ajm_module_unregister(context, CODEC_MP3_DEC),
        OK
    );
    assert_eq!(
        skylinevice_native_ajm_module_unregister(context, 99),
        ERROR_INVALID_PARAMETER
    );
    let mut instance = 0;
    assert_eq!(
        unsafe { skylinevice_native_ajm_instance_create(context, 1, 0, &mut instance) },
        ERROR_CODEC_NOT_SUPPORTED
    );
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_instance_create(context, CODEC_OPUS_DEC, 3 << 7, &mut instance)
        },
        ERROR_INVALID_PARAMETER
    );
    assert_eq!(skylinevice_native_ajm_finalize(context), OK);
    assert_eq!(
        skylinevice_native_ajm_finalize(context),
        ERROR_INVALID_CONTEXT
    );
}

#[test]
fn opus_split_group_matches_retail_fixture() {
    let context = new_context();
    let instance = new_instance(context, CODEC_OPUS_DEC, OPUS_MONO_S16);
    assert_eq!(
        initialize(context, instance, [1, 48_000, 0]),
        AjmSidebandResult {
            result: 0,
            internal_result: 0
        }
    );

    let input = framed(&opus_packets(1, 4, 440.0));
    let decode = || {
        let mut first = [0i16; 513];
        let mut second = [0i16; 4 * PACKET_SAMPLES - 513];
        let decoded = split(
            context,
            instance,
            &input,
            &mut [&mut first[..], &mut second[..]],
        );
        assert_eq!(
            decoded.result,
            AjmSidebandResult {
                result: 0,
                internal_result: 0
            }
        );
        assert_eq!(decoded.stream.size_consumed as usize, input.len());
        assert_eq!(
            decoded.stream.size_produced as usize,
            4 * PACKET_SAMPLES * 2
        );
        assert_eq!(
            decoded.stream.total_decoded_samples,
            4 * PACKET_SAMPLES as u64
        );
        assert!(
            first.iter().any(|&s| s != 0) && second.iter().any(|&s| s != 0),
            "PCM in both spans"
        );
    };
    decode();

    // Clear resets history and the decoded-sample counter; the same group decodes again.
    let mut batch = Batch::new();
    let mut cleared = AjmSidebandResult {
        result: -1,
        internal_result: -1,
    };
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_job_clear_context(
                &mut batch.info,
                instance,
                (&raw mut cleared).cast(),
            )
        },
        OK
    );
    assert_eq!(cleared.result, -1);
    batch.submit(context);
    assert_eq!(cleared, AjmSidebandResult::default());
    decode();

    // A truncated record publishes partial input and writes no PCM.
    let mut untouched = [1234i16; PACKET_SAMPLES];
    let rejected = split(context, instance, &[5, 0, 0], &mut [&mut untouched[..]]);
    assert_eq!(rejected.result.result, RESULT_PARTIAL_INPUT);
    assert_eq!(
        (rejected.stream.size_consumed, rejected.stream.size_produced),
        (0, 0)
    );
    assert!(untouched.iter().all(|&s| s == 1234));

    assert_eq!(
        skylinevice_native_ajm_instance_destroy(context, instance),
        OK
    );
    assert_eq!(
        skylinevice_native_ajm_instance_destroy(context, instance),
        ERROR_INVALID_INSTANCE
    );
    assert_eq!(skylinevice_native_ajm_finalize(context), OK);
}

#[test]
fn opus_decode_job_writes_float_stereo() {
    let context = new_context();
    let instance = new_instance(context, CODEC_OPUS_DEC, OPUS_STEREO_FLOAT);
    assert_eq!(initialize(context, instance, [2, 48_000, 0]).result, 0);
    let input = framed(&opus_packets(2, 2, 330.0));
    let mut pcm = vec![f32::NAN; 2 * PACKET_SAMPLES * 2];
    let mut result = AjmDecodeSideband::default();
    let mut batch = Batch::new();
    let status = unsafe {
        skylinevice_native_ajm_batch_job_decode(
            &mut batch.info,
            instance,
            input.as_ptr().cast(),
            input.len(),
            pcm.as_mut_ptr().cast(),
            size_of_val(pcm.as_slice()),
            (&raw mut result).cast(),
        )
    };
    assert_eq!(status, OK);
    assert_eq!(batch.info.offset, JOB_RUN_SIZE);
    batch.submit(context);
    assert_eq!(result.result.result, 0);
    assert_eq!(result.stream.size_consumed as usize, input.len());
    assert_eq!(
        result.stream.size_produced as usize,
        size_of_val(pcm.as_slice())
    );
    assert_eq!(
        result.stream.total_decoded_samples,
        2 * PACKET_SAMPLES as u64
    );
    assert!(pcm.iter().all(|s| s.is_finite()));
    assert!(pcm.iter().any(|&s| s.abs() > 0.01));
    skylinevice_native_ajm_finalize(context);
}

#[test]
fn opus_stops_before_a_packet_that_does_not_fit() {
    let context = new_context();
    let instance = new_instance(context, CODEC_OPUS_DEC, OPUS_MONO_S16);
    assert_eq!(initialize(context, instance, [1, 48_000, 0]).result, 0);
    let packets = opus_packets(1, 2, 440.0);
    let input = framed(&packets);
    let mut pcm = [0i16; PACKET_SAMPLES + PACKET_SAMPLES / 2];
    let decoded = split(context, instance, &input, &mut [&mut pcm[..]]);
    assert_eq!(decoded.result.result, RESULT_NOT_ENOUGH_ROOM);
    assert_eq!(decoded.stream.size_consumed as usize, packets[0].len() + 2);
    assert_eq!(decoded.stream.size_produced as usize, PACKET_SAMPLES * 2);
    assert!(
        pcm[PACKET_SAMPLES..].iter().all(|&s| s == 0),
        "nothing past the produced bytes"
    );
    skylinevice_native_ajm_finalize(context);
}

#[test]
fn opus_reports_initialization_errors() {
    let context = new_context();
    let instance = new_instance(context, CODEC_OPUS_DEC, OPUS_MONO_S16);
    let mut pcm = [7i16; PACKET_SAMPLES];
    let input = framed(&opus_packets(1, 1, 440.0));
    let decoded = split(context, instance, &input, &mut [&mut pcm[..]]);
    assert_eq!(decoded.result.result, RESULT_NOT_INITIALIZED);
    assert!(pcm.iter().all(|&s| s == 7));
    assert_eq!(
        initialize(context, instance, [2, 48_000, 0]).result,
        RESULT_TOO_MANY_CHANNELS | RESULT_FATAL
    );
    assert_eq!(
        initialize(context, instance, [1, 44_100, 0]).result,
        RESULT_INVALID_PARAMETER | RESULT_FATAL
    );
    assert_eq!(
        initialize(context, instance, [1, 48_000, 2]).result,
        RESULT_INVALID_PARAMETER | RESULT_FATAL
    );
    skylinevice_native_ajm_finalize(context);
}

/// RFC 6716 §3.2.1 length field.
fn length_field(size: usize) -> Vec<u8> {
    if size < 252 {
        vec![size as u8]
    } else {
        vec![(252 + (size - 252) % 4) as u8, ((size - 252) / 4) as u8]
    }
}

#[test]
fn opus_family_255_decodes_independent_mono_streams() {
    let left = opus_packets(1, 1, 440.0).remove(0);
    let right = opus_packets(1, 1, 1000.0).remove(0);
    assert_eq!(left[0] & 3, 0, "encoder produced a code 0 packet");
    // First stream self-delimited: TOC, explicit length, frame bytes.
    let mut packet = vec![left[0]];
    packet.extend(length_field(left.len() - 1));
    packet.extend_from_slice(&left[1..]);
    packet.extend_from_slice(&right);

    let context = new_context();
    let instance = new_instance(context, CODEC_OPUS_DEC, OPUS_STEREO_S16);
    assert_eq!(initialize(context, instance, [2, 48_000, 255]).result, 0);
    let mut pcm = [0i16; PACKET_SAMPLES * 2];
    let decoded = split(context, instance, &framed(&[packet]), &mut [&mut pcm[..]]);
    assert_eq!(decoded.result.result, 0);
    assert_eq!(decoded.stream.total_decoded_samples, PACKET_SAMPLES as u64);
    let channel = |c: usize| pcm.iter().skip(c).step_by(2).copied().collect::<Vec<_>>();
    assert!(channel(0).iter().any(|&s| s != 0) && channel(1).iter().any(|&s| s != 0));
    assert_ne!(channel(0), channel(1));
    skylinevice_native_ajm_finalize(context);
}

#[test]
fn self_delimited_framing_converts_to_standard() {
    // Code 0.
    let (standard, used) = self_delimited(&[0x08, 3, 1, 2, 3, 0xEE]).expect("code 0");
    assert_eq!((standard, used), (vec![0x08, 1, 2, 3], 5));
    // Code 2: N1 stays, the extra N2 goes.
    let (standard, used) = self_delimited(&[0x0A, 1, 2, 9, 8, 7, 0xEE]).expect("code 2");
    assert_eq!((standard, used), (vec![0x0A, 1, 9, 8, 7], 6));
    // Code 3 VBR, two frames, one padding byte: the extra last length goes.
    let (standard, used) =
        self_delimited(&[0x0B, 0xC2, 1, 1, 2, 5, 6, 7, 0, 0xEE]).expect("code 3");
    assert_eq!((standard, used), (vec![0x0B, 0xC2, 1, 1, 5, 6, 7, 0], 9));
    // Code 3 CBR, two frames of 2 bytes.
    let (standard, used) = self_delimited(&[0x0B, 0x02, 2, 1, 2, 3, 4]).expect("code 3 cbr");
    assert_eq!((standard, used), (vec![0x0B, 0x02, 1, 2, 3, 4], 7));
    assert!(self_delimited(&[0x08, 9, 1]).is_none(), "truncated");
}

/// One silent MPEG-1 Layer III mono frame at 48 kHz, 128 kbit/s (384 bytes, zero side info).
fn silent_mp3_frame() -> Vec<u8> {
    let mut frame = vec![0u8; 384];
    frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x94, 0xC0]);
    frame
}

#[test]
fn mp3_header_parse_matches_kyty() {
    let header = mp3::parse_header(&silent_mp3_frame()).expect("header");
    assert_eq!(
        (
            header.frame_size,
            header.channels,
            header.samples_per_channel
        ),
        (384, 1, 1152)
    );
    assert_eq!((header.bitrate, header.sample_rate), (128_000, 48_000));
    assert!(
        mp3::parse_header(&[0xFF, 0xFD, 0x94, 0xC0]).is_none(),
        "layer II"
    );
}

#[test]
fn mp3_decodes_frame_by_frame_and_whole_runs() {
    let context = new_context();
    let instance = new_instance(context, CODEC_MP3_DEC, 0);
    let mut batch = Batch::new();
    let mut init = AjmSidebandResult {
        result: -1,
        internal_result: -1,
    };
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_job_initialize(
                &mut batch.info,
                instance,
                ptr::null(),
                0,
                (&raw mut init).cast(),
            )
        },
        OK
    );
    batch.submit(context);
    assert_eq!(init.result, 0);

    // A single frame per job (no following sync word in the input).
    let frame = silent_mp3_frame();
    let mut pcm = [1i16; 1152];
    let decoded = split(context, instance, &frame, &mut [&mut pcm[..]]);
    assert_eq!(decoded.result.result, 0);
    assert_eq!(decoded.stream.size_consumed, 384);
    assert_eq!(decoded.stream.size_produced, 1152 * 2);
    assert!(
        pcm.iter().all(|&s| s == 0),
        "silent frame decodes to silence"
    );

    // Three frames in one job; then a cut-off frame reports partial input.
    let run: Vec<u8> = (0..3).flat_map(|_| silent_mp3_frame()).collect();
    let mut pcm = vec![1i16; 3 * 1152];
    let decoded = split(context, instance, &run, &mut [&mut pcm[..]]);
    assert_eq!(decoded.result.result, 0);
    assert_eq!(decoded.stream.size_consumed as usize, run.len());
    assert_eq!(decoded.stream.size_produced as usize, 3 * 1152 * 2);
    assert_eq!(decoded.stream.total_decoded_samples, 4 * 1152);
    let decoded = split(context, instance, &frame[..200], &mut [&mut pcm[..]]);
    assert_eq!(decoded.result.result, RESULT_PARTIAL_INPUT);
    assert_eq!(decoded.stream.size_produced, 0);
    skylinevice_native_ajm_finalize(context);
}

#[test]
fn batch_space_and_malformed_batches_fail() {
    let context = new_context();
    let instance = new_instance(context, CODEC_OPUS_DEC, OPUS_MONO_S16);
    let mut small = Batch::with_size(JOB_CONTROL_SIZE + 8);
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_job_clear_context(
                &mut small.info,
                instance,
                ptr::null_mut(),
            )
        },
        OK
    );
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_job_clear_context(
                &mut small.info,
                instance,
                ptr::null_mut(),
            )
        },
        ERROR_JOB_CREATION
    );
    assert_eq!(small.info.offset, JOB_CONTROL_SIZE);
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_job_clear_context(
                ptr::null_mut(),
                instance,
                ptr::null_mut(),
            )
        },
        ERROR_INVALID_PARAMETER
    );

    // Corrupt the second record of a two-job batch.
    let mut batch = Batch::new();
    for _ in 0..2 {
        assert_eq!(
            unsafe {
                skylinevice_native_ajm_batch_job_clear_context(
                    &mut batch.info,
                    instance,
                    ptr::null_mut(),
                )
            },
            OK
        );
    }
    batch.storage[JOB_CONTROL_SIZE] ^= 0xFF;
    let mut receipt = 0;
    let mut error = AjmBatchError::ZERO;
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_start(context, &batch.info, 0x28, &mut error, &mut receipt)
        },
        ERROR_MALFORMED_BATCH
    );
    assert_eq!(
        (error.error_code, error.cmd_offset as usize),
        (ERROR_MALFORMED_BATCH, JOB_CONTROL_SIZE)
    );
    assert_eq!(receipt, 0);

    // Receipts belong to their context and start requires a live one.
    let mut empty = Batch::new();
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_start(0, &empty.info, 0, ptr::null_mut(), &mut receipt)
        },
        ERROR_INVALID_CONTEXT
    );
    assert_eq!(
        unsafe {
            skylinevice_native_ajm_batch_start(
                context,
                &empty.info,
                0,
                ptr::null_mut(),
                &mut receipt,
            )
        },
        OK
    );
    let other = new_context();
    assert_eq!(
        unsafe { skylinevice_native_ajm_batch_wait(other, receipt, 0, ptr::null_mut()) },
        ERROR_INVALID_BATCH
    );
    assert_eq!(skylinevice_native_ajm_batch_cancel(context, receipt), OK);
    assert_eq!(
        unsafe { skylinevice_native_ajm_batch_wait(context, receipt, 0, ptr::null_mut()) },
        OK
    );
    empty.submit(context);

    // Finalize drops the context's instances.
    assert_eq!(skylinevice_native_ajm_finalize(context), OK);
    assert_eq!(
        skylinevice_native_ajm_instance_destroy(context, instance),
        ERROR_INVALID_CONTEXT
    );
    skylinevice_native_ajm_finalize(other);
}
