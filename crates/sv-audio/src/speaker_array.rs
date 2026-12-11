//! `sceAudioOut2SpeakerArray*`: custom speaker layouts.
//!
//! The title creates and destroys an array but imports neither coefficient getter
//! (`sceAudioOut2GetSpeakerArrayCoefficients`, `...AmbisonicsCoefficients`), so nothing reads
//! coefficients back. The owner validates the layout, keeps it keyed by the title's buffer
//! (the handle) and can build the ambisonic decoder of a horizontal array. No table is
//! written into title memory and 3D arrays get no decoder: there is no reader for either.
//!
//! Positions are `x` right, `y` up, `z` front (the convention the executing base assumed;
//! not checked against a console).

use std::collections::HashMap;
use std::sync::Mutex;

use crate::abi::{OK, out2};
use crate::ambisonic::AmbiDecoder;

pub const MAX_SPEAKERS: u32 = 32;
const EPSILON: f32 = 1e-5;

/// Buffer size the title must provide. Any consistent answer works because the buffer is
/// only used as the handle; this keeps the sizes the executing base reported.
pub fn memory_size(count: u32, is_3d: bool, ambisonics: bool) -> usize {
    0x400
        + count.clamp(1, MAX_SPEAKERS) as usize * if ambisonics { 0x100 } else { 0x40 }
        + if is_3d { 0x200 } else { 0 }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerArray {
    /// Unit vectors.
    pub speakers: Vec<[f32; 3]>,
    pub is_3d: bool,
    pub correction_gain: f32,
    /// `Some(ordering)` when created with an ambisonic decode parameter (0 ACN, 1 FuMa).
    pub ambisonics: Option<u32>,
    pub height_aware: bool,
}

impl SpeakerArray {
    /// Azimuth of each speaker in degrees, counterclockwise from the front.
    pub fn azimuths(&self) -> Vec<f32> {
        self.speakers.iter().map(|p| (-p[0]).atan2(p[2]).to_degrees()).collect()
    }

    /// Ambisonic decoder of a horizontal array.
    pub fn decoder(&self) -> Option<AmbiDecoder> {
        if self.is_3d {
            return None;
        }
        let azimuths: Vec<Option<f32>> = self.azimuths().into_iter().map(Some).collect();
        Some(AmbiDecoder::ring(&azimuths))
    }
}

pub struct CreateParams<'a> {
    pub positions: &'a [[f32; 3]],
    pub is_3d: bool,
    /// Title buffer address; becomes the handle.
    pub buffer: u64,
    pub size: usize,
    pub correction_type: u32,
    pub correction_gain: f32,
    /// `(ordering, height_aware)` of the ambisonic decode parameter, when given.
    pub ambisonics: Option<(u32, bool)>,
}

#[derive(Default)]
pub struct SpeakerArrays {
    arrays: Mutex<HashMap<u64, SpeakerArray>>,
}

fn layout(params: &CreateParams<'_>) -> Option<SpeakerArray> {
    let count = params.positions.len() as u32;
    if count < if params.is_3d { 4 } else { 2 } || count > MAX_SPEAKERS || params.correction_type > 1 {
        return None;
    }
    let mut correction_gain = 0.0;
    if params.correction_type == 1 {
        if !params.correction_gain.is_finite() || params.correction_gain < 0.0 {
            return None;
        }
        correction_gain = params.correction_gain;
    }
    // Two speakers must be at least 5 degrees apart; more only distinct.
    let max_dot = if count == 2 { 5.0_f32.to_radians().cos() } else { 1.0 - EPSILON };
    let mut speakers: Vec<[f32; 3]> = Vec::with_capacity(count as usize);
    for position in params.positions {
        let mut p = *position;
        if p.iter().any(|value| !value.is_finite()) {
            return None;
        }
        if !params.is_3d {
            p[1] = 0.0;
        }
        let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        if length == 0.0 {
            return None;
        }
        let p = p.map(|value| value / length);
        if speakers.iter().any(|s| s[0] * p[0] + s[1] * p[1] + s[2] * p[2] > max_dot) {
            return None;
        }
        speakers.push(p);
    }
    if !params.is_3d {
        // A horizontal array needs a speaker on each side of the listener (or centred).
        let left = speakers.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
        let right = speakers.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        if left > 0.0 || right < 0.0 {
            return None;
        }
    }
    Some(SpeakerArray {
        speakers,
        is_3d: params.is_3d,
        correction_gain,
        ambisonics: params.ambisonics.map(|(ordering, _)| ordering),
        height_aware: params.ambisonics.is_some_and(|(_, height_aware)| height_aware),
    })
}

impl SpeakerArrays {
    /// Returns the handle (the buffer address) through `Ok`.
    pub fn create(&self, params: &CreateParams<'_>) -> Result<u64, i32> {
        if params.buffer == 0
            || params.ambisonics.is_some_and(|(ordering, _)| ordering > 1)
            || params.size
                < memory_size(params.positions.len() as u32, params.is_3d, params.ambisonics.is_some())
        {
            return Err(out2::INVALID_PARAM);
        }
        let array = layout(params).ok_or(out2::INVALID_PARAM)?;
        let mut arrays = self.arrays.lock().expect("speaker arrays");
        if arrays.contains_key(&params.buffer) {
            return Err(out2::INVALID_PARAM);
        }
        arrays.insert(params.buffer, array);
        Ok(params.buffer)
    }

    pub fn destroy(&self, handle: u64) -> i32 {
        match self.arrays.lock().expect("speaker arrays").remove(&handle) {
            Some(_) => OK,
            None => out2::INVALID_PARAM,
        }
    }

    pub fn get(&self, handle: u64) -> Option<SpeakerArray> {
        self.arrays.lock().expect("speaker arrays").get(&handle).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(positions: &[[f32; 3]], is_3d: bool) -> CreateParams<'_> {
        CreateParams {
            positions,
            is_3d,
            buffer: 0x1000,
            size: 0x4000,
            correction_type: 0,
            correction_gain: 0.0,
            ambisonics: None,
        }
    }

    const QUAD: [[f32; 3]; 4] = [[-1.0, 0.0, 1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, -1.0], [1.0, 0.0, -1.0]];

    #[test]
    fn memory_size_grows_with_the_layout() {
        assert_eq!(memory_size(8, false, false), 0x400 + 8 * 0x40);
        assert_eq!(memory_size(8, true, true), 0x400 + 8 * 0x100 + 0x200);
        assert_eq!(memory_size(0, false, false), memory_size(1, false, false));
        assert_eq!(memory_size(500, false, false), memory_size(32, false, false));
    }

    #[test]
    fn create_keys_the_array_by_buffer_and_destroy_releases_it() {
        let arrays = SpeakerArrays::default();
        let handle = arrays.create(&params(&QUAD, false)).unwrap();
        assert_eq!(handle, 0x1000);
        assert_eq!(arrays.create(&params(&QUAD, false)), Err(out2::INVALID_PARAM));
        let array = arrays.get(handle).unwrap();
        let azimuths = array.azimuths();
        assert!((azimuths[0] - 45.0).abs() < 1e-3 && (azimuths[1] + 45.0).abs() < 1e-3);
        assert!((azimuths[2] - 135.0).abs() < 1e-3);
        assert_eq!(arrays.destroy(handle), OK);
        assert_eq!(arrays.destroy(handle), out2::INVALID_PARAM);
        assert!(arrays.create(&params(&QUAD, false)).is_ok());
    }

    #[test]
    fn invalid_layouts_are_refused() {
        let arrays = SpeakerArrays::default();
        let bad = |p: CreateParams<'_>| assert_eq!(arrays.create(&p), Err(out2::INVALID_PARAM));
        bad(CreateParams { buffer: 0, ..params(&QUAD, false) });
        bad(CreateParams { size: 0x100, ..params(&QUAD, false) });
        bad(params(&QUAD[..1], false));
        bad(params(&QUAD[..3], true));
        bad(CreateParams { correction_type: 2, ..params(&QUAD, false) });
        bad(CreateParams { correction_type: 1, correction_gain: -1.0, ..params(&QUAD, false) });
        bad(CreateParams { ambisonics: Some((2, false)), ..params(&QUAD, false) });
        bad(params(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], false));
        bad(params(&[[f32::NAN, 0.0, 1.0], [1.0, 0.0, 0.0]], false));
        // Duplicates, a pair closer than 5 degrees and a one-sided pair.
        bad(params(&[[1.0, 0.0, 1.0], [2.0, 0.0, 2.0], [-1.0, 0.0, 1.0]], false));
        bad(params(&[[0.01, 0.0, 1.0], [-0.01, 0.0, 1.0]], false));
        bad(params(&[[1.0, 0.0, 1.0], [1.0, 0.0, 0.0]], false));
    }

    #[test]
    fn horizontal_array_gets_a_decoder_with_one_column_per_speaker() {
        let arrays = SpeakerArrays::default();
        let handle = arrays
            .create(&CreateParams { ambisonics: Some((0, true)), ..params(&QUAD, false) })
            .unwrap();
        let array = arrays.get(handle).unwrap();
        assert_eq!((array.ambisonics, array.height_aware), (Some(0), true));
        let decoder = array.decoder().unwrap();
        assert_eq!(decoder.outs(), 4);
        // A source at the front-left speaker is loudest there.
        let response = decoder.response(45.0_f64.to_radians(), 0.0);
        assert!(response[0] > 0.75 && response[0] > response[1] && response[0] > response[2]);

        let cube: Vec<[f32; 3]> = QUAD.iter().flat_map(|p| [[p[0], 1.0, p[2]], [p[0], -1.0, p[2]]]).collect();
        let handle = arrays.create(&CreateParams { buffer: 0x2000, ..params(&cube, true) }).unwrap();
        assert!(arrays.get(handle).unwrap().decoder().is_none());
    }
}
