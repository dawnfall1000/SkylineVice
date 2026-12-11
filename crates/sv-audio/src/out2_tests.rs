use std::sync::atomic::Ordering;

use super::*;
use crate::backend::Clock;
use crate::layout::OutputType;
use crate::testkit::FakeBackend;

const GRAIN: usize = 256;
const GRAIN_NANOS: u64 = 5_333_333;
const FLOAT_MONO: u32 = 0x0100;
const FLOAT_STEREO: u32 = 0x0200;
const FLOAT_8CH: u32 = 0x0800;

struct Rig {
    backend: Arc<FakeBackend>,
    settings: Arc<Settings>,
    stats: Arc<Stats>,
    audio: AudioOut2,
    user: u64,
}

fn rig(output: OutputType, audio3d: bool) -> Rig {
    let backend = FakeBackend::new(output, audio3d);
    let settings = Arc::new(Settings::default());
    let stats = Arc::new(Stats::default());
    let haptics = Arc::new(Haptics::new(settings.clone()));
    let audio = AudioOut2::new(backend.clone(), settings.clone(), stats.clone(), haptics);
    let user = audio.user_create(1000);
    Rig { backend, settings, stats, audio, user }
}

/// The title's context: 3 channel ports, 36 object ports, depth 2, 256-frame grains.
fn title_params() -> ContextParam {
    ContextParam {
        max_ports: 3,
        max_object_ports: 36,
        queue_depth: 2,
        num_grains: GRAIN as u32,
        flags: 1,
        ..ContextParam::default()
    }
}

impl Rig {
    fn context(&self) -> u64 {
        self.audio.context_create(&title_params()).unwrap()
    }

    fn port(&self, context: u64, port_type: u16, data_format: u32) -> u64 {
        self.try_port(context, port_type, data_format, MIX_RATE).unwrap()
    }

    fn try_port(&self, context: u64, port_type: u16, data_format: u32, rate: u32) -> Result<u64, i32> {
        self.audio.port_create(context, &PortParam {
            port_type,
            data_format,
            sampling_freq: rate,
            user_handle: self.user,
            ..PortParam::default()
        })
    }

    fn set(&self, port: u64, attributes: &[(u32, Option<Vec<u8>>)]) -> i32 {
        let raw: Vec<RawAttr<'_>> =
            attributes.iter().map(|(id, value)| RawAttr { id: *id, value: value.as_deref() }).collect();
        unsafe { self.audio.port_set_attributes(port, &raw) }
    }

    fn set_pcm(&self, port: u64, pcm: &[f32]) -> i32 {
        self.set(port, &[pcm_attr(pcm)])
    }

    /// One title grain: Advance, then a blocking Push.
    fn grain(&self, context: u64) {
        assert_eq!(self.audio.context_advance(context), OK);
        assert_eq!(self.audio.context_push(context, 1), OK);
    }

    fn played(&self) -> Vec<f32> {
        self.backend.main_sink().samples()
    }
}

fn pcm_attr(pcm: &[f32]) -> (u32, Option<Vec<u8>>) {
    (ATTR_PCM, Some((pcm.as_ptr() as u64).to_le_bytes().to_vec()))
}

fn floats(id: u32, values: &[f32]) -> (u32, Option<Vec<u8>>) {
    (id, Some(values.iter().flat_map(|value| value.to_le_bytes()).collect()))
}

fn ambisonic(channel: u32) -> (u32, Option<Vec<u8>>) {
    (ATTR_AMBISONICS, Some(channel.to_le_bytes().to_vec()))
}

#[test]
fn initialize_reports_a_second_call() {
    let rig = rig(OutputType::Tv, false);
    assert_eq!(rig.audio.initialize(), OK);
    assert_eq!(rig.audio.initialize(), out2::ALREADY_INITIALIZED);
}

#[test]
fn context_parameters_are_checked_and_slots_run_out() {
    let rig = rig(OutputType::Tv, false);
    let defaults = AudioOut2::context_reset_param();
    assert_eq!((defaults.max_ports, defaults.queue_depth, defaults.num_grains), (8, 1, 256));
    assert_eq!(AudioOut2::context_query_memory(&title_params()), Ok(0x10000 + 2 * 0x590));
    assert_eq!(AudioOut2::context_query_memory(&ContextParam::default()), Ok(0x10000 + 4 * 0x590));
    for bad in [
        ContextParam { max_ports: 33, ..title_params() },
        ContextParam { max_object_ports: 513, ..title_params() },
        ContextParam { guarantee_object_ports: 37, ..title_params() },
    ] {
        assert_eq!(AudioOut2::context_query_memory(&bad), Err(out2::INVALID_PARAM));
        assert_eq!(rig.audio.context_create(&bad), Err(out2::INVALID_PARAM));
    }
    let contexts: Vec<u64> = (0..MAX_CONTEXTS).map(|_| rig.context()).collect();
    assert_eq!(rig.audio.context_create(&title_params()), Err(out2::OUT_OF_RESOURCE));
    assert_eq!(rig.audio.context_destroy(contexts[3]), OK);
    assert_eq!(rig.audio.context_destroy(contexts[3]), OK);
    let again = rig.context();
    assert!(!contexts.contains(&again));
    assert_eq!(rig.audio.context_advance(contexts[3]), out2::INVALID_PARAM);
    assert_eq!(rig.audio.context_push(contexts[3], 1), out2::INVALID_PARAM);
    assert_eq!(rig.audio.context_push(again, 2), out2::INVALID_PARAM);
    assert_eq!(rig.audio.context_set_attributes(again, true, 2), OK);
    assert_eq!(rig.audio.context_set_attributes(again, false, 2), out2::INVALID_PARAM);
    assert_eq!(rig.audio.context_set_attributes(contexts[3], true, 2), out2::INVALID_PARAM);
}

#[test]
fn ports_fill_their_own_partition_and_users_stay_busy() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let beds: Vec<u64> = (0..3).map(|_| rig.port(context, 0, FLOAT_STEREO)).collect();
    assert_eq!(rig.try_port(context, 0, FLOAT_STEREO, MIX_RATE), Err(out2::PORT_FULL));
    let objects: Vec<u64> = (0..36).map(|_| rig.port(context, 0x100, FLOAT_MONO)).collect();
    assert_eq!(rig.try_port(context, 0x100, FLOAT_MONO, MIX_RATE), Err(out2::PORT_FULL));
    let mut all = beds.clone();
    all.extend(&objects);
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 39);

    // Object ports are mono 48 kHz PCM of type 0x100 exactly.
    assert_eq!(rig.audio.port_destroy(objects[0]), OK);
    assert_eq!(rig.try_port(context, 0x100, FLOAT_STEREO, MIX_RATE), Err(out2::INVALID_PARAM));
    assert_eq!(rig.try_port(context, 0x100, FLOAT_MONO, 44_100), Err(out2::INVALID_PARAM));
    assert_eq!(rig.try_port(context, 0x101, FLOAT_MONO, MIX_RATE), Err(out2::INVALID_PARAM));
    assert_eq!(rig.try_port(context, 0x100, 0x0102, MIX_RATE), Err(out2::INVALID_PARAM));
    let s16_object = rig.try_port(context, 0x100, 0x0101, MIX_RATE).unwrap();
    assert_ne!(s16_object, objects[0], "a reused slot gets a new handle");
    assert_eq!(rig.set_pcm(objects[0], &[0.0; GRAIN]), out2::INVALID_PORT);

    assert_eq!(rig.try_port(context + 100, 0, FLOAT_STEREO, MIX_RATE), Err(out2::INVALID_PARAM));
    let params = PortParam { data_format: FLOAT_STEREO, sampling_freq: MIX_RATE, user_handle: 77, ..PortParam::default() };
    assert_eq!(rig.audio.port_create(context, &params), Err(out2::INVALID_PARAM));

    assert_eq!(rig.audio.user_destroy(rig.user), out2::BUSY);
    assert_eq!(rig.audio.user_destroy(77), out2::INVALID_PARAM);
    assert_eq!(rig.audio.context_destroy(context), OK);
    assert_eq!(rig.audio.user_destroy(rig.user), OK);
    assert_eq!(rig.audio.port_destroy(beds[0]), OK, "destroying a stale port is harmless");
}

#[test]
fn title_cadence_primes_then_runs_one_grain_per_period() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.port(context, 0, FLOAT_8CH);
    let objects: Vec<u64> = (0..36).map(|_| rig.port(context, 0x100, FLOAT_MONO)).collect();
    let pad = rig.port(context, 3, FLOAT_MONO);
    let vibration = rig.port(context, 6, FLOAT_STEREO);
    assert_eq!(rig.audio.port_get_state(bed).num_channels, 2);

    let bed_pcm = vec![0.01_f32; GRAIN * 8];
    let mono = vec![0.01_f32; GRAIN];
    let stereo = vec![0.0_f32; GRAIN * 2];
    for index in 0..1008 {
        assert_eq!(rig.set_pcm(bed, &bed_pcm), OK);
        for (channel, port) in objects.iter().enumerate() {
            let attributes = [pcm_attr(&mono), ambisonic(64 + channel as u32), floats(ATTR_SPREAD, &[0.0])];
            assert_eq!(rig.set(*port, &attributes), OK);
        }
        assert_eq!(rig.set_pcm(pad, &mono), OK);
        assert_eq!(rig.set_pcm(vibration, &stereo), OK);
        rig.grain(context);
        if index == 7 {
            // The first 40 ms fill the device queue without waiting.
            assert_eq!(rig.backend.clock.now_nanos(), 0);
        }
    }
    let elapsed = rig.backend.clock.now_nanos();
    let expected = 1000 * GRAIN_NANOS;
    assert!(elapsed.abs_diff(expected) < 12_000_000, "elapsed {elapsed} expected {expected}");
    let stats = rig.stats.snapshot();
    assert_eq!((stats.grains, stats.underruns, stats.stalls, stats.not_ready), (1008, 0, 0, 0));
    assert_eq!(stats.sinks_opened, 1);
    assert!(stats.peak > 0.0);
    let sink = rig.backend.main_sink();
    assert_eq!((sink.channels, sink.rate), (2, 48_000));
    assert_eq!(sink.total_frames(), 1008 * GRAIN);
    assert!(sink.queued_frames() <= 9 * GRAIN);
}

#[test]
fn advance_reserves_up_to_the_queue_depth() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    assert_eq!(rig.audio.context_queue_level(context), Ok((0, 2, OK)));
    assert_eq!(rig.audio.context_advance(context), OK);
    assert_eq!(rig.audio.context_advance(context), OK);
    assert_eq!(rig.audio.context_advance(context), out2::NOT_READY);
    assert_eq!(rig.audio.context_queue_level(context), Ok((2, 0, out2::NOT_READY)));
    assert_eq!(rig.stats.snapshot().not_ready, 1);
    // A non-blocking push commits both reservations as one grain of audio.
    assert_eq!(rig.audio.context_push(context, 0), OK);
    assert_eq!(rig.backend.clock.now_nanos(), 0);
    assert_eq!(rig.backend.main_sink().total_frames(), GRAIN);
    assert_eq!(rig.audio.context_queue_level(context), Ok((0, 2, OK)));
    assert_eq!(rig.audio.context_queue_level(context + 1), Err(out2::INVALID_PARAM));

    // Non-blocking pushes run the device queue past its target: then the queue is full.
    for _ in 0..9 {
        assert_eq!(rig.audio.context_advance(context), OK);
        assert_eq!(rig.audio.context_push(context, 0), OK);
    }
    assert_eq!(rig.audio.context_queue_level(context), Ok((2, 0, out2::NOT_READY)));
    assert_eq!(rig.audio.context_advance(context), out2::NOT_READY);
    // A blocking push without a reservation waits for room.
    assert_eq!(rig.audio.context_push(context, 1), OK);
    assert!(rig.backend.clock.now_nanos() >= GRAIN_NANOS);
    assert_eq!(rig.audio.context_advance(context), OK);
}

#[test]
fn pcm_is_copied_when_set_and_consumed_by_the_push() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.port(context, 0, FLOAT_STEREO);
    let mut buffer = vec![0.5_f32; GRAIN * 2];
    assert_eq!(rig.set_pcm(bed, &buffer), OK);
    // The title reuses its buffer before the push.
    buffer.fill(-1.0);
    // Without a reservation the push keeps the PCM for the next grain.
    assert_eq!(rig.audio.context_push(context, 0), OK);
    assert_eq!(rig.backend.sinks.lock().unwrap().len(), 1);
    assert_eq!(rig.played().len(), 0);
    rig.grain(context);
    assert_eq!(rig.played(), vec![0.5; GRAIN * 2]);
    // A port that is not fed again falls silent.
    rig.grain(context);
    assert_eq!(rig.played()[GRAIN * 2..], vec![0.0; GRAIN * 2]);
    // A null PCM pointer clears what was set.
    assert_eq!(rig.set_pcm(bed, &buffer), OK);
    assert_eq!(rig.set(bed, &[(ATTR_PCM, Some(0_u64.to_le_bytes().to_vec()))]), OK);
    rig.grain(context);
    assert_eq!(rig.played()[GRAIN * 4..], vec![0.0; GRAIN * 2]);
}

#[test]
fn s16_ports_and_per_channel_gains() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.port(context, 0, 0x0201);
    let pcm: Vec<i16> = (0..GRAIN * 2).map(|i| if i % 2 == 0 { 16384 } else { -8192 }).collect();
    let pointer = (pcm.as_ptr() as u64).to_le_bytes().to_vec();
    assert_eq!(rig.set(bed, &[(ATTR_PCM, Some(pointer.clone())), floats(ATTR_GAIN, &[0.5, 2.0])]), OK);
    rig.grain(context);
    assert_eq!(rig.played()[..4], [0.25, -0.5, 0.25, -0.5]);
    // Gains persist; the master volume scales the bus.
    rig.settings.set_master_volume(0.5);
    assert_eq!(rig.set(bed, &[(ATTR_PCM, Some(pointer))]), OK);
    rig.grain(context);
    assert_eq!(rig.played()[GRAIN * 2..GRAIN * 2 + 2], [0.125, -0.25]);
    assert_eq!(rig.set(bed, &[floats(ATTR_GAIN, &[1.0])]), out2::INVALID_PARAM);
    assert_eq!(rig.set(bed, &[floats(ATTR_GAIN, &[1.0, -1.0])]), out2::INVALID_PARAM);
    assert_eq!(rig.set(bed, &[floats(ATTR_GAIN, &[1.0, f32::NAN])]), out2::INVALID_PARAM);
}

#[test]
fn attribute_errors_leave_the_port_unchanged() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.port(context, 0, FLOAT_STEREO);
    let object = rig.port(context, 0x100, FLOAT_MONO);
    let mono = vec![1.0_f32; GRAIN];
    assert_eq!(rig.set(bed + (1 << 14), &[]), out2::INVALID_PORT);
    // Unknown attributes are skipped, duplicates and null values are errors.
    assert_eq!(rig.set(object, &[(7, None), (99, Some(vec![1]))]), OK);
    assert_eq!(rig.set(object, &[ambisonic(64), ambisonic(65)]), out2::INVALID_PARAM);
    assert_eq!(rig.set(object, &[(ATTR_GAIN, None)]), out2::INVALID_PARAM);
    assert_eq!(rig.set(object, &[(ATTR_PCM, Some(vec![0; 4]))]), out2::INVALID_PARAM);
    // Spatial attributes belong to object ports.
    assert_eq!(rig.set(bed, &[ambisonic(64)]), out2::INVALID_PARAM);
    assert_eq!(rig.set(bed, &[floats(ATTR_SPREAD, &[1.0])]), out2::INVALID_PARAM);
    assert_eq!(rig.set(bed, &[floats(ATTR_POSITION, &[0.0, 0.0, 1.0])]), out2::INVALID_PARAM);
    for bad in [ambisonic(16), ambisonic(100), floats(ATTR_AMBISONICS, &[1.0, 2.0])] {
        assert_eq!(rig.set(object, &[bad]), out2::INVALID_PARAM);
    }
    assert_eq!(rig.set(object, &[floats(ATTR_SPREAD, &[-1.0])]), out2::INVALID_PARAM);
    assert_eq!(rig.set(object, &[floats(ATTR_POSITION, &[0.0, 1.0])]), out2::INVALID_PARAM);
    // A failing call applies nothing, not even its valid PCM.
    assert_eq!(rig.set(object, &[pcm_attr(&mono), ambisonic(200)]), out2::INVALID_PARAM);
    rig.grain(context);
    assert_eq!(rig.played(), vec![0.0; GRAIN * 2]);

    // Once the PCM of a grain is set, the object's other attributes are fixed until Advance.
    assert_eq!(rig.set(object, &[pcm_attr(&mono), ambisonic(64)]), OK);
    assert_eq!(rig.set(object, &[ambisonic(65), floats(ATTR_GAIN, &[0.0])]), OK);
    rig.grain(context);
    let w = AmbiDecoder::stereo().row(0)[0];
    assert_eq!(rig.played()[GRAIN * 2..GRAIN * 2 + 2], [w, w]);
}

#[test]
fn ambisonic_ports_are_decoded_to_the_bus_layout() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let w = rig.port(context, 0x100, FLOAT_MONO);
    let y = rig.port(context, 0x100, FLOAT_MONO);
    let half = vec![0.5_f32; GRAIN];
    // W and Y in phase are a source on the left.
    assert_eq!(rig.set(w, &[pcm_attr(&half), ambisonic(64)]), OK);
    assert_eq!(rig.set(y, &[pcm_attr(&half), ambisonic(65), floats(ATTR_GAIN, &[2.0])]), OK);
    rig.grain(context);
    let decoder = AmbiDecoder::stereo();
    let left = 0.5 * decoder.row(0)[0] + 0.5 * 2.0 * decoder.row(1)[0];
    let right = 0.5 * decoder.row(0)[1] + 0.5 * 2.0 * decoder.row(1)[1];
    let played = rig.played();
    assert!((played[0] - left).abs() < 1e-6 && (played[1] - right).abs() < 1e-6);
    assert!(played[0] > played[1] + 0.1, "left {} right {}", played[0], played[1]);

    // FuMa W (channel 0) is scaled to SN3D.
    assert_eq!(rig.set(w, &[pcm_attr(&half), ambisonic(0)]), OK);
    rig.grain(context);
    let expected = 0.5 * std::f32::consts::SQRT_2 * decoder.row(0)[0];
    assert!((rig.played()[GRAIN * 2] - expected).abs() < 1e-6);

    // On a 7.1 route the same bus is decoded to eight speakers; the LFE stays silent.
    rig.backend.set_route(OutputType::AvReceiver, false);
    assert_eq!(rig.set(w, &[pcm_attr(&half), ambisonic(64)]), OK);
    rig.grain(context);
    let sink = rig.backend.main_sink();
    assert_eq!(sink.channels, 8);
    let frame = &sink.samples()[..8];
    assert!(frame[0] > 0.0 && frame[3] == 0.0 && (frame[0] - frame[1]).abs() < 1e-6);
}

#[test]
fn point_source_objects_are_placed_by_position() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let object = rig.port(context, 0x100, FLOAT_MONO);
    let pcm = vec![0.5_f32; GRAIN];
    // x is right.
    assert_eq!(rig.set(object, &[pcm_attr(&pcm), floats(ATTR_POSITION, &[1.0, 0.0, 0.0])]), OK);
    rig.grain(context);
    let played = rig.played();
    assert!(played[1] > 0.4 && played[0].abs() < 0.1, "{:?}", &played[..2]);
    // Without a position an object sits in front.
    let front = rig.port(context, 0x100, FLOAT_MONO);
    assert_eq!(rig.set_pcm(front, &pcm), OK);
    rig.grain(context);
    let frame = &rig.played()[GRAIN * 2..GRAIN * 2 + 2];
    assert!((frame[0] - frame[1]).abs() < 1e-4 && frame[0] > 0.25, "{frame:?}");
}

#[test]
fn eight_channel_bed_is_downmixed_or_reordered_for_the_route() {
    let mut frame = [0.0_f32; 8];
    frame[4] = 1.0; // side left in the title's order
    let bed_pcm: Vec<f32> = frame.iter().copied().cycle().take(GRAIN * 8).collect();

    let tv = rig(OutputType::Tv, false);
    let context = tv.context();
    let bed = tv.port(context, 0, FLOAT_8CH);
    assert_eq!(tv.set_pcm(bed, &bed_pcm), OK);
    tv.grain(context);
    assert_eq!(tv.played()[..2], [std::f32::consts::FRAC_1_SQRT_2, 0.0]);

    let receiver = rig(OutputType::AvReceiver, false);
    let context = receiver.context();
    let bed = receiver.port(context, 0, FLOAT_8CH);
    assert_eq!(receiver.audio.port_get_state(bed).num_channels, 8);
    assert_eq!(receiver.set_pcm(bed, &bed_pcm), OK);
    receiver.grain(context);
    // Bus order is FL FR FC LFE BL BR SL SR.
    assert_eq!(receiver.played()[..8], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    // The "STD" flag means the bed already has the device order.
    let std_bed = receiver.port(context, 0, FLOAT_8CH | 0x80);
    assert_eq!(receiver.set_pcm(std_bed, &bed_pcm), OK);
    receiver.grain(context);
    assert_eq!(receiver.played()[GRAIN * 8..GRAIN * 8 + 8], [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn pad_speaker_falls_back_to_the_bus_and_vibration_never_plays() {
    let rig = rig(OutputType::SoundBar, false);
    let context = rig.context();
    let pad = rig.port(context, 3, FLOAT_MONO);
    let vibration = rig.port(context, 6, FLOAT_STEREO);
    let state = rig.audio.port_get_state(pad);
    assert_eq!((state.output, state.num_channels, state.volume), (4, 1, 127));
    assert_eq!(rig.audio.port_get_state(vibration).num_channels, 2);

    let mono = vec![0.5_f32; GRAIN];
    let shake = vec![0.9_f32; GRAIN * 2];
    rig.settings.set_pad_speaker_volume(0.5);
    for _ in 0..4 {
        assert_eq!(rig.set_pcm(pad, &mono), OK);
        assert_eq!(rig.set_pcm(vibration, &shake), OK);
        rig.grain(context);
    }
    // No controller: the pad speaker is centred on the 5.1 bus, the vibration PCM is not
    // audible and drives the rumble motors.
    assert_eq!(rig.played()[..6], [0.0, 0.0, 0.25, 0.0, 0.0, 0.0]);
    assert!(rig.backend.rumble.lock().unwrap().iter().any(|(large, _)| *large > 200));

    // With a controller audio device both ports go there instead.
    rig.backend.set_controller(true);
    let before = rig.played().len();
    assert_eq!(rig.set_pcm(pad, &mono), OK);
    assert_eq!(rig.set_pcm(vibration, &shake), OK);
    rig.grain(context);
    assert_eq!(rig.played()[before..before + 6], [0.0; 6]);
    let controller = rig.backend.sinks_of(SinkKind::Controller);
    assert_eq!(controller[0].samples()[..4], [0.25, 0.25, 0.0, 0.0]);
    assert_eq!(controller[1].samples()[..4], [0.0, 0.0, 0.9, 0.9]);
}

#[test]
fn route_change_reopens_the_stream_and_is_reported_to_the_title() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.port(context, 0, FLOAT_8CH);
    let object = rig.port(context, 0x100, FLOAT_MONO);
    rig.grain(context);
    let before = rig.audio.port_get_state(bed);
    assert_eq!((before.num_channels, before.reroute_counter, before.flags), (2, 0, 0));
    assert_eq!(rig.audio.speaker_info(0).unwrap().available_bits, 0b11);

    rig.backend.set_route(OutputType::AvReceiver, true);
    let after = rig.audio.port_get_state(bed);
    assert_eq!((after.num_channels, after.reroute_counter, after.flags), (8, 1, 1));
    assert_eq!(rig.audio.port_get_state(object).num_channels, 8);
    let info = rig.audio.speaker_info(0).unwrap();
    assert_eq!((info.kind, info.available_bits, info.flags), (1, 0xff, 1));
    assert_eq!(rig.audio.speaker_info(2), Err(out2::INVALID_PARAM));

    rig.grain(context);
    let sinks = rig.backend.sinks_of(SinkKind::Main);
    assert_eq!(sinks.iter().map(|sink| sink.channels).collect::<Vec<_>>(), [2, 8]);
    assert_eq!(rig.stats.snapshot().reroutes, 1);
    // Switching only the 3D flag keeps the stream.
    rig.backend.set_route(OutputType::AvReceiver, false);
    rig.grain(context);
    assert_eq!(rig.backend.sinks_of(SinkKind::Main).len(), 2);
    assert_eq!(rig.audio.port_get_state(bed).reroute_counter, 2);
    // An unknown port reports the defaults.
    let unknown = rig.audio.port_get_state(12345);
    assert_eq!((unknown.output, unknown.num_channels, unknown.volume), (1, 2, -1));
}

#[test]
fn without_a_device_the_context_keeps_time_and_picks_one_up_later() {
    let rig = rig(OutputType::Tv, false);
    rig.backend.main_device.store(false, Ordering::Relaxed);
    let context = rig.context();
    for _ in 0..376 {
        rig.grain(context);
    }
    // Depth 2 lets one grain run ahead: 375 grain periods for 376 grains.
    assert!(rig.backend.clock.now_nanos().abs_diff(375 * GRAIN_NANOS) < 1_000);
    assert_eq!(rig.stats.snapshot().sinks_opened, 0);

    rig.backend.main_device.store(true, Ordering::Relaxed);
    rig.grain(context);
    assert_eq!(rig.stats.snapshot().sinks_opened, 0, "no retry until the device set changes");
    rig.backend.set_controller(false);
    rig.grain(context);
    assert_eq!(rig.stats.snapshot().sinks_opened, 1);
    assert_eq!(rig.backend.main_sink().total_frames(), GRAIN);
}

#[test]
fn a_paused_device_takes_nothing_and_the_title_keeps_time() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.port(context, 0, FLOAT_STEREO);
    let pcm = vec![0.5_f32; GRAIN * 2];
    for _ in 0..20 {
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
    }
    let sink = rig.backend.main_sink();
    let frames = sink.total_frames();
    sink.set_paused(true);
    let start = rig.backend.clock.now_nanos();
    for _ in 0..100 {
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
    }
    assert_eq!(sink.total_frames(), frames);
    assert!((rig.backend.clock.now_nanos() - start).abs_diff(100 * GRAIN_NANOS) < 6_000_000);
    sink.set_paused(false);
    for _ in 0..20 {
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
    }
    assert_eq!(sink.total_frames(), frames + 20 * GRAIN);
    assert_eq!(rig.stats.snapshot().underruns, 0, "resuming is not an underrun");
}

#[test]
fn a_port_at_another_rate_plays_on_its_own_stream() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.try_port(context, 1, FLOAT_STEREO, 44_100).unwrap();
    let own = rig.backend.main_sink();
    assert_eq!((own.rate, own.channels), (44_100, 2));
    let pcm = vec![0.25_f32; GRAIN * 2];
    assert_eq!(rig.set(bed, &[pcm_attr(&pcm), floats(ATTR_GAIN, &[2.0, 1.0])]), OK);
    rig.grain(context);
    assert_eq!(own.samples()[..2], [0.5, 0.25]);
    // The context bus got silence, not the off-rate PCM.
    let bus = rig.backend.main_sink();
    assert_eq!(bus.rate, 48_000);
    assert_eq!(bus.samples(), vec![0.0; GRAIN * 2]);
}

#[test]
fn offrate_refused_put_is_counted_and_pause_is_not_a_failure() {
    for (channels, format) in [(1, FLOAT_MONO), (2, FLOAT_STEREO)] {
        let rig = rig(OutputType::Tv, false);
        let context = rig.context();
        let bed = rig.try_port(context, 1, format, 44_100).unwrap();
        let own = rig.backend.main_sink();
        own.set_refuse(true);
        let pcm = vec![0.25_f32; GRAIN * channels];
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
        assert_eq!(
            rig.stats.snapshot().put_failures,
            1,
            "off-rate rejection must not be hidden"
        );
        assert_eq!(own.total_frames(), 0);
        own.set_refuse(false);
        own.set_paused(true);
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
        assert_eq!(
            rig.stats.snapshot().put_failures,
            1,
            "intentional pause is not a failed put"
        );
        own.set_paused(false);
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
        assert_eq!(own.total_frames(), GRAIN);
    }
}

/// Reproduces audio-regression AR-01. The 48 kHz context feeds a full 256-frame
/// grain per tick into its 44.1 kHz side stream without rate-aware backpressure.
/// Keep explicit until that non-title path has a correctly bounded frame contract.
#[test]
#[ignore = "AR-01: off-rate AudioOut2 stream queue grows without a bound"]
fn offrate_stream_queue_stays_bounded_over_one_minute() {
    let rig = rig(OutputType::Tv, false);
    let context = rig.context();
    let bed = rig.try_port(context, 1, FLOAT_STEREO, 44_100).unwrap();
    let own = rig.backend.main_sink();
    let pcm = vec![0.01_f32; GRAIN * 2];
    for _ in 0..11250 {
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        rig.grain(context);
    }
    let queued = own.queued_frames();
    assert_eq!(own.clears(), 0, "clearing is not a rate-conversion fix");
    assert_eq!(own.total_frames(), 11250 * GRAIN, "submitted PCM must not be silently dropped");
    println!(
        "offrate_queue_frames={queued} seconds={} context_seconds={}",
        queued as f64 / 44_100.0,
        rig.backend.clock.now_nanos() as f64 / 1e9
    );
    assert!(
        queued <= 16 * GRAIN,
        "AR-01: off-rate side stream has unbounded latency: {queued} frames"
    );
}

#[test]
fn latency_table_keeps_sixteen_entries() {
    let rig = rig(OutputType::Tv, false);
    assert_eq!(rig.audio.set_3d_latency(1, 3, 100), out2::INVALID_PARAM);
    for user in 0..16 {
        assert_eq!(rig.audio.set_3d_latency(user, 0, 100 + user), OK);
    }
    assert_eq!(rig.audio.set_3d_latency(16, 0, 1), out2::PORT_FULL);
    assert_eq!(rig.audio.set_3d_latency(3, 0, 7), OK);
    assert_eq!(rig.audio.latency_3d(3, 0), Some(7));
    assert_eq!(rig.audio.latency_3d(3, 1), None);
}

#[test]
fn ports_can_be_replaced_while_another_thread_pushes() {
    let rig = Arc::new(rig(OutputType::Tv, false));
    let context = rig.context();
    let pusher = {
        let rig = rig.clone();
        std::thread::spawn(move || {
            for _ in 0..2000 {
                let advanced = rig.audio.context_advance(context);
                assert!(advanced == OK || advanced == out2::NOT_READY);
                assert_eq!(rig.audio.context_push(context, 1), OK);
            }
        })
    };
    // The title's re-route path destroys and re-creates the bed while the audio thread runs.
    let pcm = vec![0.1_f32; GRAIN * 8];
    for _ in 0..300 {
        let bed = rig.port(context, 0, FLOAT_8CH);
        assert_eq!(rig.set_pcm(bed, &pcm), OK);
        assert_eq!(rig.audio.port_destroy(bed), OK);
    }
    pusher.join().unwrap();
    assert_eq!(rig.audio.context_destroy(context), OK);
    assert_eq!(rig.audio.context_push(context, 1), out2::INVALID_PARAM);
}
