//! Output types, bus channel layouts, the bed-to-bus matrix and what the title is told
//! about ports and speakers.
//!
//! The mix bus uses SDL's channel order, which is also the console's "STD" order:
//! `FL FR` for 2, `FL FR FC LFE Ls Rs` for 6 and `FL FR FC LFE BL BR SL SR` for 8 channels.
//! The title's 8-channel beds are not "STD": they carry the side pair before the back pair
//! (`FL FR FC LFE SL SR BL BR`), which is also the order of the speaker angles the title
//! reads from `sceAudioOut2GetSpeakerInfo`.

use crate::abi::{PortState, SpeakerAngle, SpeakerInfo};

/// Output device classes. The numeric values are what `GetSpeakerInfo` reports in `type`
/// (same values the executing base reported; not checked against a console).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OutputType {
    Tv = 0,
    AvReceiver = 1,
    SoundBar = 2,
    Headphones = 3,
}

impl OutputType {
    /// Port-state output bit of the main route.
    pub fn output_bits(self) -> u16 {
        if self == OutputType::Headphones { 0x40 } else { 1 }
    }

    pub fn channels(self) -> u32 {
        match self {
            OutputType::Tv | OutputType::Headphones => 2,
            OutputType::SoundBar => 6,
            OutputType::AvReceiver => 8,
        }
    }

    /// The class a playback device with this many channels is presented as.
    pub fn from_device_channels(channels: u32) -> Self {
        match channels {
            8.. => OutputType::AvReceiver,
            6 | 7 => OutputType::SoundBar,
            _ => OutputType::Tv,
        }
    }
}

/// What the owner currently plays on. `generation` changes whenever any other field does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub output: OutputType,
    /// Mix bus channels: 2, 6 or 8.
    pub bus_channels: u32,
    /// 3D audio switch: the title is told the system spatialises (port flag 1) and beds are
    /// reported as 8 channels on speaker and headphone routes.
    pub audio3d: bool,
    pub generation: u32,
}

impl Route {
    pub fn new(output: OutputType, audio3d: bool, generation: u32) -> Self {
        Self { output, bus_channels: output.channels(), audio3d, generation }
    }
}

pub const PORT_MAIN: u8 = 0;
pub const PORT_BGM: u8 = 1;
pub const PORT_VOICE: u8 = 2;
pub const PORT_PADSPK: u8 = 3;
pub const PORT_PERSONAL: u8 = 4;
pub const PORT_AUX: u8 = 5;
pub const PORT_VIBRATION: u8 = 6;

/// Azimuth in degrees, counterclockwise from the front, of each bus channel. `None` is the
/// LFE channel, which takes no part in panning.
pub fn bus_azimuths(output: OutputType, bus_channels: u32) -> &'static [Option<f32>] {
    match bus_channels {
        8 => &[Some(30.0), Some(-30.0), Some(0.0), None, Some(135.0), Some(-135.0), Some(90.0), Some(-90.0)],
        6 => &[Some(30.0), Some(-30.0), Some(0.0), None, Some(110.0), Some(-110.0)],
        _ if output == OutputType::Headphones => &[Some(90.0), Some(-90.0)],
        _ => &[Some(30.0), Some(-30.0)],
    }
}

pub const MAX_BED_CHANNELS: usize = 16;
pub const MAX_BUS_CHANNELS: usize = 8;

/// Linear map from an interleaved bed to the mix bus: `m[bus][bed]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BedMatrix {
    pub ins: usize,
    pub outs: usize,
    pub m: [[f32; MAX_BED_CHANNELS]; MAX_BUS_CHANNELS],
}

const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;
// Canonical 8-channel positions (STD / SDL order).
const FL: usize = 0;
const FR: usize = 1;
const FC: usize = 2;
const LFE: usize = 3;
const BL: usize = 4;
const BR: usize = 5;
const SL: usize = 6;
const SR: usize = 7;

/// Where each bed channel sits in the canonical 8-channel layout.
fn bed_to_canonical(ins: usize, std_order: bool) -> [[f32; 8]; MAX_BED_CHANNELS] {
    let mut map = [[0.0; 8]; MAX_BED_CHANNELS];
    match ins {
        1 => {
            map[0][FL] = HALF_POWER;
            map[0][FR] = HALF_POWER;
        }
        2 => {
            map[0][FL] = 1.0;
            map[1][FR] = 1.0;
        }
        6 => {
            for ch in [FL, FR, FC, LFE] {
                map[ch][ch] = 1.0;
            }
            map[4][SL] = 1.0;
            map[5][SR] = 1.0;
        }
        _ => {
            // 8 channels, or a count this title does not use: the first 8 map straight.
            const NON_STD: [usize; 8] = [FL, FR, FC, LFE, SL, SR, BL, BR];
            for ch in 0..ins.min(8) {
                map[ch][if std_order { ch } else { NON_STD[ch] }] = 1.0;
            }
        }
    }
    map
}

/// Canonical 8 channels to the bus. The LFE is dropped on a 2-channel bus; a centre or
/// surround folded into fewer speakers goes in at half power.
fn canonical_to_bus(outs: usize) -> [[f32; 8]; MAX_BUS_CHANNELS] {
    let mut map = [[0.0; 8]; MAX_BUS_CHANNELS];
    match outs {
        8 => {
            for ch in 0..8 {
                map[ch][ch] = 1.0;
            }
        }
        6 => {
            for ch in [FL, FR, FC, LFE] {
                map[ch][ch] = 1.0;
            }
            map[4][BL] = HALF_POWER;
            map[4][SL] = HALF_POWER;
            map[5][BR] = HALF_POWER;
            map[5][SR] = HALF_POWER;
        }
        _ => {
            map[0][FL] = 1.0;
            map[1][FR] = 1.0;
            for (out, side) in [(0, [SL, BL]), (1, [SR, BR])] {
                map[out][FC] = HALF_POWER;
                for ch in side {
                    map[out][ch] = HALF_POWER;
                }
            }
        }
    }
    map
}

/// Matrix for a bed of `ins` channels (`std_order` only matters for 8) onto a bus of
/// `outs` (2, 6 or 8) channels.
pub fn bed_matrix(ins: usize, std_order: bool, outs: usize) -> BedMatrix {
    let ins = ins.clamp(1, MAX_BED_CHANNELS);
    let outs = match outs {
        8 => 8,
        6 => 6,
        _ => 2,
    };
    let mut matrix = BedMatrix { ins, outs, m: [[0.0; MAX_BED_CHANNELS]; MAX_BUS_CHANNELS] };
    if ins == 6 && outs == 6 {
        // A 5.1 bed on a 5.1 bus is the identity, not a detour through the side pair.
        for ch in 0..6 {
            matrix.m[ch][ch] = 1.0;
        }
        return matrix;
    }
    let from_bed = bed_to_canonical(ins, std_order);
    let to_bus = canonical_to_bus(outs);
    for out in 0..outs {
        for bed in 0..ins {
            matrix.m[out][bed] = (0..8).map(|c| to_bus[out][c] * from_bed[bed][c]).sum();
        }
    }
    matrix
}

/// Route of one port type: output bits, channels and volume as the port state reports them.
pub fn port_route(port_type: u8, route: &Route) -> (u16, u8, i16) {
    let main = (route.output.output_bits(), route.bus_channels as u8, -1);
    match port_type {
        // Personal ports play only on headphones.
        PORT_PERSONAL if route.output != OutputType::Headphones => (0, 0, -1),
        // Only the pad speaker reports a volume.
        PORT_PADSPK => (4, 1, 127),
        PORT_VIBRATION => (4, 2, -1),
        PORT_AUX => (1, main.1, -1),
        _ => main,
    }
}

/// `sceAudioOut2PortGetState` for a port of `port_type` carrying `channels` channels.
/// `None` describes an unknown port: the console defaults, not an error.
pub fn port_state(port: Option<(u8, bool, u8)>, route: &Route) -> PortState {
    let mut state = PortState { output: 1, num_channels: 2, volume: -1, ..PortState::default() };
    let Some((port_type, is_object, channels)) = port else {
        return state;
    };
    let (output, mut route_channels, volume) = port_route(port_type, route);
    state.output = output;
    state.volume = volume;
    state.reroute_counter = route.generation as u16;
    if route.audio3d && output & (1 | 0x40) != 0 {
        if port_type != PORT_VOICE || output != 0x40 {
            state.flags = 1;
        }
        if port_type == PORT_MAIN || port_type == PORT_BGM {
            route_channels = 8;
        }
    }
    // Object ports report the route's channels, channel ports at most their own.
    state.num_channels = if is_object { route_channels } else { channels.min(route_channels) };
    state
}

/// `sceAudioOut2GetSpeakerInfo`. `follow_headphones` is flag bit 0: without it a headphone
/// route reports the television.
pub fn speaker_info(route: &Route, follow_headphones: bool) -> SpeakerInfo {
    // FL, FR, C, LFE, SL, SR, BL, BR; -360 marks a channel without an angle.
    const ANGLES: [(i16, i16); 8] =
        [(30, 0), (-30, 0), (0, 0), (-360, -360), (90, 0), (-90, 0), (135, 0), (-135, 0)];
    let mut info = SpeakerInfo::default();
    let report = route.output != OutputType::Headphones || follow_headphones;
    if report {
        info.kind = route.output as u8;
    }
    let spatial = report && route.audio3d;
    let channels = if spatial { 8 } else { route.bus_channels as usize };
    info.flags = u32::from(spatial);
    info.available_bits = (1u32 << channels) - 1;
    for (index, angle) in info.speaker_angle.iter_mut().enumerate() {
        let (azimuth, elevation) = if index < channels { ANGLES[index] } else { (-360, -360) };
        *angle = SpeakerAngle { azimuth, elevation };
    }
    if info.kind == OutputType::Headphones as u8 && !spatial {
        info.speaker_angle[0] = SpeakerAngle { azimuth: 90, elevation: 0 };
        info.speaker_angle[1] = SpeakerAngle { azimuth: -90, elevation: 0 };
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(matrix: &BedMatrix, frame: &[f32]) -> Vec<f32> {
        (0..matrix.outs)
            .map(|out| (0..matrix.ins).map(|bed| matrix.m[out][bed] * frame[bed]).sum())
            .collect()
    }

    #[test]
    fn non_std_eight_channel_bed_swaps_side_and_back_pairs() {
        let matrix = bed_matrix(8, false, 8);
        let out = apply(&matrix, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        // Bed SL SR BL BR (5 6 7 8) lands as bus BL BR SL SR.
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0, 7.0, 8.0, 5.0, 6.0]);
        let std = bed_matrix(8, true, 8);
        assert_eq!(apply(&std, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    }

    #[test]
    fn stereo_downmix_keeps_sides_apart_and_drops_the_lfe() {
        let matrix = bed_matrix(8, false, 2);
        let left_side = apply(&matrix, &[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(left_side, [HALF_POWER, 0.0]);
        let right_back = apply(&matrix, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(right_back, [0.0, HALF_POWER]);
        let centre = apply(&matrix, &[0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(centre, [HALF_POWER, HALF_POWER]);
        let lfe = apply(&matrix, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(lfe, [0.0, 0.0]);
    }

    #[test]
    fn narrow_beds_reach_wider_buses() {
        let mono = bed_matrix(1, false, 8);
        assert_eq!(apply(&mono, &[1.0])[..3], [HALF_POWER, HALF_POWER, 0.0]);
        let stereo = bed_matrix(2, false, 6);
        assert_eq!(apply(&stereo, &[1.0, 0.5]), [1.0, 0.5, 0.0, 0.0, 0.0, 0.0]);
        let surround = bed_matrix(6, false, 6);
        assert_eq!(apply(&surround, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        // A 5.1 bed puts its surrounds on the side pair of a 7.1 bus.
        let wide = bed_matrix(6, false, 8);
        assert_eq!(apply(&wide, &[0.0, 0.0, 0.0, 0.0, 1.0, 2.0]), [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0]);
        // A 7.1 bed folds both surround pairs into 5.1.
        let fold = bed_matrix(8, false, 6);
        assert_eq!(apply(&fold, &[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0])[4], 2.0 * HALF_POWER);
    }

    #[test]
    fn port_state_follows_route_and_port_type() {
        let tv = Route::new(OutputType::Tv, false, 3);
        let bed = port_state(Some((PORT_MAIN, false, 8)), &tv);
        assert_eq!((bed.output, bed.num_channels, bed.flags, bed.reroute_counter), (1, 2, 0, 3));
        let object = port_state(Some((PORT_MAIN, true, 1)), &tv);
        assert_eq!(object.num_channels, 2);
        let receiver = Route::new(OutputType::AvReceiver, false, 0);
        assert_eq!(port_state(Some((PORT_MAIN, false, 8)), &receiver).num_channels, 8);
        assert_eq!(port_state(Some((PORT_MAIN, false, 2)), &receiver).num_channels, 2);
        let pad = port_state(Some((PORT_PADSPK, false, 1)), &tv);
        assert_eq!((pad.output, pad.num_channels, pad.volume), (4, 1, 127));
        let vibration = port_state(Some((PORT_VIBRATION, false, 2)), &tv);
        assert_eq!((vibration.output, vibration.num_channels, vibration.volume), (4, 2, -1));
        let personal = port_state(Some((PORT_PERSONAL, false, 2)), &tv);
        assert_eq!((personal.output, personal.num_channels), (0, 0));
        let unknown = port_state(None, &tv);
        assert_eq!((unknown.output, unknown.num_channels, unknown.volume), (1, 2, -1));
    }

    #[test]
    fn spatial_route_reports_eight_bed_channels_and_the_flag() {
        let tv3d = Route::new(OutputType::Tv, true, 0);
        let bed = port_state(Some((PORT_MAIN, false, 8)), &tv3d);
        assert_eq!((bed.num_channels, bed.flags), (8, 1));
        let phones3d = Route::new(OutputType::Headphones, true, 0);
        let voice = port_state(Some((PORT_VOICE, false, 2)), &phones3d);
        assert_eq!((voice.output, voice.flags), (0x40, 0));
        let pad = port_state(Some((PORT_PADSPK, false, 1)), &tv3d);
        assert_eq!(pad.flags, 0);
    }

    #[test]
    fn speaker_info_lists_console_order_angles() {
        let receiver = speaker_info(&Route::new(OutputType::AvReceiver, false, 0), false);
        assert_eq!((receiver.kind, receiver.available_bits, receiver.flags), (1, 0xff, 0));
        assert_eq!(receiver.speaker_angle[4], SpeakerAngle { azimuth: 90, elevation: 0 });
        assert_eq!(receiver.speaker_angle[6], SpeakerAngle { azimuth: 135, elevation: 0 });
        assert_eq!(receiver.speaker_angle[3], SpeakerAngle { azimuth: -360, elevation: -360 });
        assert_eq!(receiver.speaker_angle[8], SpeakerAngle { azimuth: -360, elevation: -360 });

        let phones = Route::new(OutputType::Headphones, false, 0);
        let hidden = speaker_info(&phones, false);
        assert_eq!((hidden.kind, hidden.available_bits), (0, 3));
        assert_eq!(hidden.speaker_angle[0].azimuth, 30);
        let shown = speaker_info(&phones, true);
        assert_eq!(shown.kind, 3);
        assert_eq!((shown.speaker_angle[0].azimuth, shown.speaker_angle[1].azimuth), (90, -90));

        let spatial = speaker_info(&Route::new(OutputType::Tv, true, 0), false);
        assert_eq!((spatial.available_bits, spatial.flags), (0xff, 1));
    }

    #[test]
    fn device_channel_counts_pick_an_output_class() {
        assert_eq!(OutputType::from_device_channels(1), OutputType::Tv);
        assert_eq!(OutputType::from_device_channels(2), OutputType::Tv);
        assert_eq!(OutputType::from_device_channels(6), OutputType::SoundBar);
        assert_eq!(OutputType::from_device_channels(8), OutputType::AvReceiver);
        assert_eq!(bus_azimuths(OutputType::Headphones, 2), &[Some(90.0), Some(-90.0)]);
        assert_eq!(bus_azimuths(OutputType::SoundBar, 6).len(), 6);
    }
}
