//! AudioOut2: contexts, users, ports, the Advance/Push queue and the per-grain mix.
//!
//! One context is one mix bus and one device stream in the output's channel layout. Each
//! grain the title sets a PCM pointer on every port (copied at that call, because the title
//! reuses its buffers), calls `ContextAdvance` to reserve a queue entry and `ContextPush` to
//! commit it. A push mixes what the ports hold:
//!
//! - channel ports of the main, BGM, voice, personal and aux types go through the bed matrix,
//! - object ports tagged as ambisonic channels go through the decoder for the bus layout,
//! - object ports with a position are encoded at that direction and decoded the same way,
//! - the pad-speaker port goes to the controller, or onto the bus when no controller takes it,
//! - the vibration port goes to the controller or the rumble motors and is never audible.
//!
//! Locks: `state` guards the tables and is never held across a device open, a put or a sleep. Each
//! context has a `mixer` lock held for the whole push including its pacing wait; destroying
//! a port or a context takes it once, so an in-flight push finishes first. [`AudioOut2::shutdown`]
//! closes every context the same way and marks its mixer retired, so a push that looked the
//! context up before the shutdown neither mixes nor reopens a stream afterwards.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::abi::{
    ATTR_AMBISONICS, ATTR_GAIN, ATTR_PCM, ATTR_POSITION, ATTR_SPREAD, ContextParam, OK, PortParam,
    PortState, SpeakerInfo, out2,
};
use crate::ambisonic::{AmbiDecoder, CHANNELS, channel_from_attribute, sh_sn3d};
use crate::backend::{Backend, Sink, SinkKind, SinkSpec};
use crate::diag::{Stats, log_once};
use crate::haptics::Haptics;
use crate::layout::{
    PORT_PADSPK, PORT_VIBRATION, Route, bed_matrix, port_state, speaker_info,
};
use crate::mix::{apply_channel_gains, decode_pcm, mix_bed, peak};
use crate::pacing::{PaceParams, Pacer};
use crate::settings::Settings;
use crate::MIX_RATE;

pub const MAX_CONTEXTS: usize = 16;
pub const MAX_CHANNEL_PORTS: u32 = 32;
pub const MAX_OBJECT_PORTS: u32 = 512;
const PORT_SLOT_BITS: u32 = 10;
const CONTEXT_SLOT_BITS: u32 = 4;
const OBJECT_PORT: u16 = 0x100;

/// One attribute of `sceAudioOut2PortSetAttributes`: the id and the bytes of its value
/// (`None` for a null value pointer).
#[derive(Clone, Copy)]
pub struct RawAttr<'a> {
    pub id: u32,
    pub value: Option<&'a [u8]>,
}

struct Port {
    handle: u64,
    user: u64,
    port_type: u16,
    rate: u32,
    channels: u8,
    /// Sample type understood (float or s16); otherwise the port is accepted and silent.
    known_format: bool,
    s16: bool,
    std_order: bool,
    gains: [f32; 16],
    /// One grain, decoded to float; empty when the title set no PCM for this grain.
    pcm: Vec<f32>,
    ambisonic: Option<(usize, f32)>,
    position: Option<[f32; 3]>,
    spread: f32,
    /// Object attributes are fixed for the grain once its PCM is set.
    locked: bool,
    /// Device stream of a channel port that does not run at the mix rate.
    own: Option<Arc<dyn Sink>>,
}

impl Port {
    fn is_object(&self) -> bool {
        self.port_type & 0xff00 == OBJECT_PORT
    }

    fn kind(&self) -> u8 {
        (self.port_type & 0xff) as u8
    }
}

enum FeedKind {
    Bed { channels: usize, std_order: bool },
    PadSpeaker,
    Vibration { channels: usize },
    Ambisonic { acn: usize, scale: f32 },
    Point { position: Option<[f32; 3]> },
    Own { sink: Arc<dyn Sink>, channels: usize, std_order: bool },
}

struct Feed {
    kind: FeedKind,
    gains: [f32; 16],
    pcm: Vec<f32>,
}

#[derive(Default)]
struct Mixer {
    route: Option<Route>,
    device_generation: u32,
    decoder: Option<AmbiDecoder>,
    bus: Vec<f32>,
    scratch: Vec<f32>,
    /// Set by [`AudioOut2::shutdown`]: the context is closed and its stream released.
    retired: bool,
}

struct Shared {
    mixer: Mutex<Mixer>,
    sink: Mutex<Option<Arc<dyn Sink>>>,
    pacer: Pacer,
}

struct Context {
    handle: u64,
    depth: u32,
    grain: u32,
    reserved: u32,
    max_ports: usize,
    /// Channel slots first, then object slots.
    ports: Vec<Option<Port>>,
    shared: Arc<Shared>,
}

struct State {
    contexts: [Option<Context>; MAX_CONTEXTS],
    next_context: u64,
    next_port: u64,
    next_user: u64,
    users: Vec<u64>,
}

pub struct AudioOut2 {
    backend: Arc<dyn Backend>,
    settings: Arc<Settings>,
    stats: Arc<Stats>,
    haptics: Arc<Haptics>,
    initialized: AtomicBool,
    state: Mutex<State>,
    /// `(user id, output, latency in microseconds)` from `Set3DLatency`.
    latencies: Mutex<Vec<(u32, u32, u32)>>,
}

fn data_format(format: u32) -> (u8, bool, bool, bool) {
    let channels = (format >> 8) & 0xff;
    let channels = if channels == 0 { 2 } else { channels.min(16) } as u8;
    let kind = format & 0x7f;
    (channels, kind <= 1, kind == 1, format & 0x80 != 0)
}

fn valid_capacity(params: &ContextParam) -> bool {
    params.max_ports <= MAX_CHANNEL_PORTS
        && params.max_object_ports <= MAX_OBJECT_PORTS
        && params.guarantee_object_ports <= params.max_object_ports
}

fn find_port(state: &mut State, handle: u64) -> Option<(&mut Context, usize)> {
    let context_slot = ((handle >> PORT_SLOT_BITS) & ((1 << CONTEXT_SLOT_BITS) - 1)) as usize;
    let port_slot = (handle & ((1 << PORT_SLOT_BITS) - 1)) as usize;
    let context = state.contexts[context_slot].as_mut()?;
    match context.ports.get(port_slot) {
        Some(Some(port)) if port.handle == handle => Some((context, port_slot)),
        _ => None,
    }
}

impl AudioOut2 {
    pub fn new(
        backend: Arc<dyn Backend>,
        settings: Arc<Settings>,
        stats: Arc<Stats>,
        haptics: Arc<Haptics>,
    ) -> Self {
        Self {
            backend,
            settings,
            stats,
            haptics,
            initialized: AtomicBool::new(false),
            state: Mutex::new(State {
                contexts: [const { None }; MAX_CONTEXTS],
                next_context: 1,
                next_port: 1,
                next_user: 1,
                users: Vec::new(),
            }),
            latencies: Mutex::new(Vec::new()),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("AudioOut2 state")
    }

    fn pace(&self, context: &Context) -> PaceParams {
        PaceParams {
            grain: context.grain as usize,
            rate: MIX_RATE,
            depth: context.depth,
            latency_ms: self.settings.latency_ms(),
        }
    }

    /// `sceAudioOut2Initialize`: a second call reports "already initialised".
    pub fn initialize(&self) -> i32 {
        if self.initialized.swap(true, Ordering::Relaxed) { out2::ALREADY_INITIALIZED } else { OK }
    }

    /// `sceAudioOut2ContextResetParam`.
    pub fn context_reset_param() -> ContextParam {
        ContextParam { max_ports: 8, queue_depth: 1, num_grains: 256, ..ContextParam::default() }
    }

    /// `sceAudioOut2ContextQueryMemory`. The buffer is never used; the size keeps what the
    /// executing base reported.
    pub fn context_query_memory(params: &ContextParam) -> Result<usize, i32> {
        if !valid_capacity(params) {
            return Err(out2::INVALID_PARAM);
        }
        let depth = if params.queue_depth == 0 { 4 } else { params.queue_depth };
        Ok(0x10000 + depth as usize * 0x590)
    }

    /// `sceAudioOut2ContextCreate`.
    pub fn context_create(&self, params: &ContextParam) -> Result<u64, i32> {
        if !valid_capacity(params) {
            return Err(out2::INVALID_PARAM);
        }
        let mut state = self.state();
        let Some(slot) = state.contexts.iter().position(Option::is_none) else {
            return Err(out2::OUT_OF_RESOURCE);
        };
        let handle = state.next_context;
        state.next_context += 1;
        let mut ports = Vec::new();
        ports.resize_with((params.max_ports + params.max_object_ports) as usize, || None);
        state.contexts[slot] = Some(Context {
            handle,
            depth: if params.queue_depth == 0 { 4 } else { params.queue_depth },
            grain: if params.num_grains == 0 { 512 } else { params.num_grains },
            reserved: 0,
            max_ports: params.max_ports as usize,
            ports,
            shared: Arc::new(Shared {
                mixer: Mutex::default(),
                sink: Mutex::new(None),
                pacer: Pacer::default(),
            }),
        });
        Ok(handle)
    }

    /// `sceAudioOut2ContextDestroy`. Waits for a push in flight; an unknown handle is fine.
    pub fn context_destroy(&self, handle: u64) -> i32 {
        let context = {
            let mut state = self.state();
            let slot = state.contexts.iter().position(|c| c.as_ref().is_some_and(|c| c.handle == handle));
            slot.and_then(|slot| state.contexts[slot].take())
        };
        if let Some(context) = context {
            drop(context.shared.mixer.lock());
        }
        OK
    }

    /// Close every context, port and user, as the host's clean shutdown does before SDL audio
    /// is released. Each context's mixer lock is taken once, so a push in flight (including
    /// its pacing wait) finishes first; its device stream and the ports' own streams are
    /// dropped here. Handles stay unique across a shutdown and `sceAudioOut2Initialize`
    /// succeeds again afterwards. Returns the number of contexts closed.
    pub fn shutdown(&self) -> usize {
        let contexts: Vec<Context> = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.users.clear();
            state.contexts.iter_mut().filter_map(Option::take).collect()
        };
        self.latencies.lock().unwrap_or_else(PoisonError::into_inner).clear();
        self.initialized.store(false, Ordering::Relaxed);
        for context in &contexts {
            let mut mixer = context.shared.mixer.lock().unwrap_or_else(PoisonError::into_inner);
            mixer.retired = true;
            mixer.decoder = None;
            drop(context.shared.sink.lock().unwrap_or_else(PoisonError::into_inner).take());
        }
        let closed = contexts.len();
        drop(contexts);
        closed
    }

    /// `sceAudioOut2ContextSetAttributes`: accepted and not interpreted.
    pub fn context_set_attributes(&self, handle: u64, has_attributes: bool, count: u32) -> i32 {
        if !self.state().contexts.iter().flatten().any(|c| c.handle == handle) || !has_attributes {
            return out2::INVALID_PARAM;
        }
        log_once("context-attributes", u64::from(count), || {
            format!("{count} context attribute(s) accepted without effect")
        });
        OK
    }

    /// `sceAudioOut2UserCreate`.
    pub fn user_create(&self, _user_id: u32) -> u64 {
        let mut state = self.state();
        let handle = state.next_user;
        state.next_user += 1;
        state.users.push(handle);
        handle
    }

    /// `sceAudioOut2UserDestroy`: busy while a port still uses the user.
    pub fn user_destroy(&self, handle: u64) -> i32 {
        let mut state = self.state();
        let Some(index) = state.users.iter().position(|user| *user == handle) else {
            return out2::INVALID_PARAM;
        };
        let used = state
            .contexts
            .iter()
            .flatten()
            .any(|context| context.ports.iter().flatten().any(|port| port.user == handle));
        if used {
            return out2::BUSY;
        }
        state.users.remove(index);
        OK
    }

    /// `sceAudioOut2PortCreate`.
    pub fn port_create(&self, context: u64, params: &PortParam) -> Result<u64, i32> {
        let (channels, known_format, s16, std_order) = data_format(params.data_format);
        let is_object = params.port_type & 0xff00 == OBJECT_PORT;
        // The object bus is mixed at 48 kHz from mono ports; anything else cannot be decoded.
        if is_object
            && (params.port_type != OBJECT_PORT
                || params.sampling_freq != MIX_RATE
                || !known_format
                || channels != 1)
        {
            return Err(out2::INVALID_PARAM);
        }
        // A channel port at another rate plays on its own stream; SDL resamples it.
        let kind = (params.port_type & 0xff) as u8;
        let own = (!is_object
            && known_format
            && params.sampling_freq != MIX_RATE
            && params.sampling_freq != 0
            && kind != PORT_VIBRATION)
            .then(|| {
                log_once("port-rate", u64::from(params.sampling_freq), || {
                    format!("channel port at {} Hz gets its own device stream", params.sampling_freq)
                });
                self.backend.open_sink(SinkSpec {
                    kind: SinkKind::Main,
                    rate: params.sampling_freq,
                    channels: match channels {
                        1 => 1,
                        6 => 6,
                        8.. => 8,
                        _ => 2,
                    },
                })
            })
            .flatten();

        let mut state = self.state();
        if !state.users.contains(&params.user_handle) {
            return Err(out2::INVALID_PARAM);
        }
        let serial = state.next_port;
        let Some(context_slot) =
            state.contexts.iter().position(|c| c.as_ref().is_some_and(|c| c.handle == context))
        else {
            return Err(out2::INVALID_PARAM);
        };
        let ctx = state.contexts[context_slot].as_mut().expect("slot checked");
        let range = if is_object { ctx.max_ports..ctx.ports.len() } else { 0..ctx.max_ports };
        let Some(port_slot) = range.clone().find(|slot| ctx.ports[*slot].is_none()) else {
            return Err(out2::PORT_FULL);
        };
        let handle = (serial << (PORT_SLOT_BITS + CONTEXT_SLOT_BITS))
            | ((context_slot as u64) << PORT_SLOT_BITS)
            | port_slot as u64;
        ctx.ports[port_slot] = Some(Port {
            handle,
            user: params.user_handle,
            port_type: params.port_type,
            rate: params.sampling_freq,
            channels,
            known_format,
            s16,
            std_order,
            gains: [1.0; 16],
            pcm: Vec::new(),
            ambisonic: None,
            position: None,
            spread: 0.0,
            locked: false,
            own,
        });
        state.next_port += 1;
        if !known_format {
            log_once("port-format", u64::from(params.data_format), || {
                format!("port data format {:#x} is not PCM; the port stays silent", params.data_format)
            });
        }
        Ok(handle)
    }

    /// `sceAudioOut2PortDestroy`. Waits for a push in flight; an unknown handle is fine.
    pub fn port_destroy(&self, handle: u64) -> i32 {
        let shared = {
            let mut state = self.state();
            find_port(&mut state, handle).map(|(context, slot)| {
                context.ports[slot] = None;
                context.shared.clone()
            })
        };
        if let Some(shared) = shared {
            drop(shared.mixer.lock());
        }
        OK
    }

    /// Bytes of one grain of a port's PCM, for the caller that reads guest memory.
    pub fn port_pcm_bytes(&self, handle: u64) -> Option<usize> {
        let mut state = self.state();
        let (context, slot) = find_port(&mut state, handle)?;
        let port = context.ports[slot].as_ref()?;
        Some(context.grain as usize * port.channels as usize * if port.s16 { 2 } else { 4 })
    }

    /// `sceAudioOut2PortSetAttributes`. All attributes are checked before any is applied.
    ///
    /// # Safety
    /// The value of a PCM attribute holds a pointer; when it is non-null it must be readable
    /// for one grain of the port ([`Self::port_pcm_bytes`]).
    pub unsafe fn port_set_attributes(&self, handle: u64, attributes: &[RawAttr<'_>]) -> i32 {
        let mut state = self.state();
        let Some((context, slot)) = find_port(&mut state, handle) else {
            return out2::INVALID_PORT;
        };
        let grain = context.grain as usize;
        let port = context.ports[slot].as_mut().expect("port found");
        let is_object = port.is_object();

        let mut pcm: Option<*const u8> = None;
        let mut gains = port.gains;
        let (mut ambisonic, mut position, mut spread) = (port.ambisonic, port.position, port.spread);
        let mut seen = 0_u32;
        for attribute in attributes {
            let id = attribute.id;
            if !matches!(id, ATTR_PCM | ATTR_GAIN | ATTR_POSITION | ATTR_SPREAD | ATTR_AMBISONICS) {
                log_once("port-attribute", u64::from(id), || format!("port attribute {id} ignored"));
                continue;
            }
            if seen & (1 << id) != 0 {
                return out2::INVALID_PARAM;
            }
            seen |= 1 << id;
            if id != ATTR_PCM && port.locked {
                continue;
            }
            if id != ATTR_PCM && id != ATTR_GAIN && !is_object {
                return out2::INVALID_PARAM;
            }
            let Some(value) = attribute.value else {
                return out2::INVALID_PARAM;
            };
            let floats = |count: usize| -> Option<Vec<f32>> {
                (value.len() == count * 4).then(|| {
                    value.chunks_exact(4).map(|raw| f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])).collect()
                })
            };
            match id {
                ATTR_PCM => {
                    let Some(raw) = value.get(..8) else {
                        return out2::INVALID_PARAM;
                    };
                    pcm = Some(u64::from_le_bytes(raw.try_into().expect("8 bytes")) as *const u8);
                }
                ATTR_GAIN => {
                    let Some(values) = floats(port.channels as usize) else {
                        return out2::INVALID_PARAM;
                    };
                    if values.iter().any(|gain| !gain.is_finite() || *gain < 0.0) {
                        return out2::INVALID_PARAM;
                    }
                    gains[..values.len()].copy_from_slice(&values);
                }
                ATTR_POSITION => {
                    let Some(values) = floats(3).filter(|v| v.iter().all(|x| x.is_finite())) else {
                        return out2::INVALID_PARAM;
                    };
                    position = Some([values[0], values[1], values[2]]);
                    ambisonic = None;
                    log_once("port-position", 0, || {
                        "object port with a position: encoded as a point source (x right, y up, z front assumed)".into()
                    });
                }
                ATTR_SPREAD => {
                    let Some(values) = floats(1).filter(|v| v[0].is_finite() && v[0] >= 0.0) else {
                        return out2::INVALID_PARAM;
                    };
                    spread = values[0];
                }
                _ => {
                    let channel = value
                        .get(..4)
                        .filter(|_| value.len() == 4)
                        .map(|raw| u32::from_le_bytes(raw.try_into().expect("4 bytes")))
                        .and_then(channel_from_attribute);
                    let Some(channel) = channel else {
                        return out2::INVALID_PARAM;
                    };
                    ambisonic = Some(channel);
                    position = None;
                }
            }
        }

        port.gains = gains;
        port.ambisonic = ambisonic;
        port.position = position;
        port.spread = spread;
        if seen & (1 << ATTR_PCM) != 0 {
            match pcm.filter(|data| !data.is_null() && port.known_format) {
                Some(data) => {
                    let bytes = grain * port.channels as usize * if port.s16 { 2 } else { 4 };
                    // SAFETY: the caller guarantees one readable grain behind a non-null
                    // PCM pointer.
                    let bytes = unsafe { std::slice::from_raw_parts(data, bytes) };
                    decode_pcm(bytes, port.s16, &mut port.pcm);
                }
                None => port.pcm.clear(),
            }
            port.locked = is_object;
        }
        OK
    }

    /// `sceAudioOut2PortGetState`. An unknown port reports the defaults.
    pub fn port_get_state(&self, handle: u64) -> PortState {
        let route = self.backend.route();
        let mut state = self.state();
        let port = find_port(&mut state, handle).and_then(|(context, slot)| {
            context.ports[slot].as_ref().map(|port| (port.kind(), port.is_object(), port.channels))
        });
        port_state(port, &route)
    }

    /// `sceAudioOut2GetSpeakerInfo`.
    pub fn speaker_info(&self, flags: u32) -> Result<SpeakerInfo, i32> {
        if flags > 1 {
            return Err(out2::INVALID_PARAM);
        }
        Ok(speaker_info(&self.backend.route(), flags != 0))
    }

    /// `sceAudioOut2Set3DLatency`: stored per user and output, not applied.
    pub fn set_3d_latency(&self, user_id: u32, output: u32, latency_us: u32) -> i32 {
        if output > 2 {
            return out2::INVALID_PARAM;
        }
        let mut latencies = self.latencies.lock().expect("latency table");
        if let Some(entry) = latencies.iter_mut().find(|entry| entry.0 == user_id && entry.1 == output) {
            entry.2 = latency_us;
            return OK;
        }
        if latencies.len() >= 16 {
            return out2::PORT_FULL;
        }
        latencies.push((user_id, output, latency_us));
        OK
    }

    pub fn latency_3d(&self, user_id: u32, output: u32) -> Option<u32> {
        let latencies = self.latencies.lock().expect("latency table");
        latencies.iter().find(|entry| entry.0 == user_id && entry.1 == output).map(|entry| entry.2)
    }

    fn level(&self, context: &Context) -> u32 {
        let sink = context.shared.sink.lock().expect("context sink").clone();
        let backlog =
            context.shared.pacer.backlog(sink.as_deref(), self.backend.clock(), &self.pace(context));
        backlog.min(context.depth) + context.reserved
    }

    /// `sceAudioOut2ContextAdvance`: reserve a queue entry and open the ports for the next
    /// grain. A full queue changes nothing.
    pub fn context_advance(&self, handle: u64) -> i32 {
        let mut state = self.state();
        let Some(context) = state.contexts.iter_mut().flatten().find(|c| c.handle == handle) else {
            return out2::INVALID_PARAM;
        };
        if self.level(context) >= context.depth {
            Stats::count(&self.stats.not_ready);
            return out2::NOT_READY;
        }
        context.reserved += 1;
        for port in context.ports.iter_mut().flatten() {
            port.locked = false;
        }
        OK
    }

    /// `sceAudioOut2ContextGetQueueLevel`: `(level, available)`; "not ready" when full.
    pub fn context_queue_level(&self, handle: u64) -> Result<(u32, u32, i32), i32> {
        let state = self.state();
        let Some(context) = state.contexts.iter().flatten().find(|c| c.handle == handle) else {
            return Err(out2::INVALID_PARAM);
        };
        let level = self.level(context).min(context.depth);
        let result = if level < context.depth { OK } else { out2::NOT_READY };
        Ok((level, context.depth - level, result))
    }

    /// `sceAudioOut2ContextPush`: commit the reserved grains with the ports' PCM. Without a
    /// reservation the PCM stays for the next grain. A blocking push returns with a free
    /// queue entry.
    pub fn context_push(&self, handle: u64, blocking: u32) -> i32 {
        if blocking > 1 {
            return out2::INVALID_PARAM;
        }
        let (shared, feeds, reserved, params) = {
            let mut state = self.state();
            let Some(context) = state.contexts.iter_mut().flatten().find(|c| c.handle == handle) else {
                return out2::INVALID_PARAM;
            };
            let params = self.pace(context);
            let reserved = std::mem::take(&mut context.reserved);
            let mut feeds = Vec::new();
            if reserved != 0 {
                for port in context.ports.iter_mut().flatten() {
                    // A port's PCM covers one grain: the push consumes it, so a port the
                    // title stops feeding falls silent.
                    let pcm = std::mem::take(&mut port.pcm);
                    if pcm.is_empty() {
                        continue;
                    }
                    let channels = port.channels as usize;
                    let kind = if port.is_object() {
                        match port.ambisonic {
                            Some((acn, scale)) => FeedKind::Ambisonic { acn, scale },
                            None => FeedKind::Point { position: port.position },
                        }
                    } else if let Some(sink) = &port.own {
                        FeedKind::Own { sink: sink.clone(), channels, std_order: port.std_order }
                    } else if port.rate != MIX_RATE && port.kind() != PORT_VIBRATION {
                        // No stream could be opened for this rate.
                        continue;
                    } else {
                        match port.kind() {
                            PORT_PADSPK => FeedKind::PadSpeaker,
                            PORT_VIBRATION => FeedKind::Vibration { channels },
                            _ => FeedKind::Bed { channels, std_order: port.std_order },
                        }
                    };
                    feeds.push(Feed { kind, gains: port.gains, pcm });
                }
            }
            (context.shared.clone(), feeds, reserved, params)
        };

        let mut mixer = shared.mixer.lock().expect("context mixer");
        if mixer.retired {
            // Closed by a shutdown while this push waited for the mixer.
            return out2::INVALID_PARAM;
        }
        let route = self.backend.route();
        let devices = self.backend.device_generation();
        let have_sink = shared.sink.lock().expect("context sink").is_some();
        let relayout = mixer.route.is_none_or(|old| {
            old.bus_channels != route.bus_channels || old.output != route.output
        });
        if relayout || (!have_sink && mixer.device_generation != devices) {
            if relayout {
                mixer.decoder = Some(AmbiDecoder::for_bus(route.output, route.bus_channels));
                if mixer.route.is_some() {
                    Stats::count(&self.stats.reroutes);
                }
            }
            let sink = self.backend.open_sink(SinkSpec {
                kind: SinkKind::Main,
                rate: MIX_RATE,
                channels: route.bus_channels,
            });
            match &sink {
                Some(_) => Stats::count(&self.stats.sinks_opened),
                None => log_once("no-device", 0, || {
                    "no playback device; the context runs silent on the sample clock".into()
                }),
            }
            *shared.sink.lock().expect("context sink") = sink;
        }
        mixer.route = Some(route);
        mixer.device_generation = devices;
        let sink = shared.sink.lock().expect("context sink").clone();
        let clock = self.backend.clock();

        if reserved == 0 {
            if blocking != 0 {
                let device = sink.as_deref().filter(|sink| sink.has_device());
                shared.pacer.wait(device, clock, &params, &self.stats);
            }
            return OK;
        }
        self.render(&mut mixer, feeds, &route, params.grain);
        self.stats.observe_peak(peak(&mixer.bus));
        shared.pacer.submit(
            sink.as_deref(),
            Some(&mixer.bus),
            reserved,
            blocking != 0,
            clock,
            &params,
            &self.stats,
        );
        OK
    }

    /// Side streams bypass the context pacer; keep their refusals visible too.
    /// A deliberately paused/deviceless sink is not a failed submission.
    fn put_own_stream(&self, sink: &dyn Sink, pcm: &[f32]) {
        if sink.has_device() && !sink.put(pcm) {
            Stats::count(&self.stats.put_failures);
            log_once("own-put", 0, || {
                "the off-rate device stream refused PCM".into()
            });
        }
    }

    /// Mix one grain of every fed port onto the bus.
    fn render(&self, mixer: &mut Mixer, feeds: Vec<Feed>, route: &Route, grain: usize) {
        let outs = route.bus_channels as usize;
        let Mixer { decoder, bus, scratch, .. } = mixer;
        let decoder = decoder.as_ref().expect("decoder built with the route");
        bus.clear();
        bus.resize(grain * outs, 0.0);
        for Feed { kind, gains, mut pcm } in feeds {
            match kind {
                FeedKind::Bed { channels, std_order } => {
                    if !matches!(channels, 1 | 2 | 6 | 8) {
                        log_once("bed-channels", channels as u64, || {
                            format!("bed with {channels} channels: the first 8 are mapped straight")
                        });
                    }
                    mix_bed(&pcm, &gains, &bed_matrix(channels, std_order, outs), bus);
                }
                FeedKind::Ambisonic { acn, scale } => {
                    decoder.decode_add(acn, gains[0] * scale, &pcm, bus);
                }
                FeedKind::Point { position } => {
                    // x right, y up, z front; no position means straight ahead.
                    let [x, y, z] = position.unwrap_or([0.0, 0.0, 1.0]);
                    let length = (x * x + y * y + z * z).sqrt();
                    let (azimuth, elevation) = if length > 0.0 {
                        (f64::from(-x).atan2(f64::from(z)), f64::from(y / length).asin())
                    } else {
                        (0.0, 0.0)
                    };
                    let basis = sh_sn3d(azimuth, elevation);
                    for (acn, value) in basis.iter().enumerate().take(CHANNELS) {
                        decoder.decode_add(acn, gains[0] * *value as f32, &pcm, bus);
                    }
                }
                FeedKind::PadSpeaker => {
                    let gain = gains[0] * self.settings.pad_speaker_volume();
                    apply_channel_gains(&mut pcm, 1, &[gain]);
                    if !self.haptics.pad_speaker(&*self.backend, &pcm, MIX_RATE) {
                        // No controller speaker: centre it on the main output.
                        mix_bed(&pcm, &[1.0], &pad_speaker_matrix(outs), bus);
                    }
                }
                FeedKind::Vibration { channels } => {
                    let intensity = self.settings.vibration_intensity();
                    scratch.clear();
                    for frame in pcm.chunks_exact(channels.max(1)) {
                        let left = frame[0] * gains[0] * intensity;
                        let right = if channels > 1 { frame[1] * gains[1] * intensity } else { left };
                        scratch.extend_from_slice(&[left, right]);
                    }
                    self.haptics.vibration(&*self.backend, scratch, MIX_RATE);
                }
                FeedKind::Own { sink, channels, std_order } => {
                    let outs = match channels {
                        1 => 1,
                        6 => 6,
                        8.. => 8,
                        _ => 2,
                    };
                    let master = self.settings.master_volume();
                    if outs == 1 {
                        apply_channel_gains(&mut pcm, 1, &[gains[0] * master]);
                        self.put_own_stream(&*sink, &pcm);
                    } else {
                        scratch.clear();
                        scratch.resize(pcm.len() / channels * outs, 0.0);
                        let mut scaled = gains;
                        for gain in &mut scaled {
                            *gain *= master;
                        }
                        mix_bed(&pcm, &scaled, &bed_matrix(channels, std_order, outs), scratch);
                        self.put_own_stream(&*sink, scratch);
                    }
                }
            }
        }
        let master = self.settings.master_volume();
        if master != 1.0 {
            for sample in bus.iter_mut() {
                *sample *= master;
            }
        }
    }
}

/// A mono pad-speaker signal on the bus: the centre speaker when there is one, otherwise
/// both fronts at half power.
fn pad_speaker_matrix(outs: usize) -> crate::layout::BedMatrix {
    let mut matrix = bed_matrix(1, false, outs);
    if outs >= 6 {
        matrix.m[0][0] = 0.0;
        matrix.m[1][0] = 0.0;
        matrix.m[2][0] = 1.0;
    }
    matrix
}

#[cfg(test)]
#[path = "out2_tests.rs"]
mod tests;

#[cfg(test)]
mod shutdown_tests {
    use super::*;
    use crate::layout::OutputType;
    use crate::testkit::FakeBackend;

    fn audio(backend: &Arc<FakeBackend>) -> AudioOut2 {
        let settings = Arc::new(Settings::default());
        let haptics = Arc::new(Haptics::new(settings.clone()));
        AudioOut2::new(backend.clone(), settings, Arc::new(Stats::default()), haptics)
    }

    #[test]
    fn shutdown_closes_contexts_releases_streams_and_allows_reinitialisation() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let audio = audio(&backend);
        assert_eq!(audio.initialize(), OK);
        let user = audio.user_create(1000);
        let context = audio
            .context_create(&ContextParam { max_ports: 2, queue_depth: 2, num_grains: 256, ..ContextParam::default() })
            .unwrap();
        let port_param = |rate| PortParam {
            data_format: 0x0200,
            sampling_freq: rate,
            user_handle: user,
            ..PortParam::default()
        };
        let bed = audio.port_create(context, &port_param(MIX_RATE)).unwrap();
        // A 44.1 kHz channel port gets its own stream.
        audio.port_create(context, &port_param(44_100)).unwrap();
        assert_eq!(audio.context_advance(context), OK);
        assert_eq!(audio.context_push(context, 0), OK);
        assert_eq!(backend.sinks.lock().unwrap().len(), 2, "own stream and context stream");

        assert_eq!(audio.shutdown(), 1);
        // Only the fake backend's record of each stream is left.
        assert!(backend.sinks.lock().unwrap().iter().all(|sink| Arc::strong_count(sink) == 1));
        assert_eq!(audio.context_push(context, 0), out2::INVALID_PARAM);
        assert_eq!(audio.context_advance(context), out2::INVALID_PARAM);
        assert_eq!(audio.port_destroy(bed), OK, "an unknown port is fine");
        assert_eq!(audio.user_destroy(user), out2::INVALID_PARAM);
        assert_eq!(audio.shutdown(), 0, "a second shutdown has nothing to close");

        // The title can start over; handles do not repeat.
        assert_eq!(audio.initialize(), OK);
        let again = audio.context_create(&AudioOut2::context_reset_param()).unwrap();
        assert_ne!(again, context);
        assert_eq!(audio.context_advance(again), OK);
        assert_eq!(audio.context_push(again, 0), OK);
        assert_eq!(audio.context_destroy(again), OK);
    }

    #[test]
    fn a_push_waiting_on_the_mixer_during_shutdown_does_not_reopen_a_stream() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let audio = audio(&backend);
        let context = audio.context_create(&AudioOut2::context_reset_param()).unwrap();
        let shared = audio.state().contexts.iter().flatten().next().unwrap().shared.clone();
        // Hold the mixer as an in-flight push does; shutdown waits for it, then retires.
        let mixer = shared.mixer.lock().unwrap();
        std::thread::scope(|scope| {
            let closing = scope.spawn(|| audio.shutdown());
            while audio.state().contexts.iter().flatten().next().is_some() {
                std::thread::yield_now();
            }
            assert!(!closing.is_finished());
            drop(mixer);
            assert_eq!(closing.join().unwrap(), 1);
        });
        assert!(shared.mixer.lock().unwrap().retired);
        assert!(shared.sink.lock().unwrap().is_none());
        assert_eq!(audio.context_push(context, 0), out2::INVALID_PARAM);
        assert!(backend.sinks.lock().unwrap().is_empty());
    }
}
