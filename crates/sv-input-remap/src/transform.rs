//! The remap itself: a pure function from a raw [`PadSample`] and a [`Profile`] to the sample the
//! engine sees, plus the feedback (output) side: rumble, adaptive-trigger strength, lightbar.

use crate::PadSample;
use crate::btn;
use crate::profile::{ButtonMap, Lightbar, Profile, StickConfig, TriggerConfig};

/// Raw byte (0..255, 128 centre) to -1..1; both extremes reach exactly +-1.
pub fn axis_to_f32(value: u8) -> f32 {
    let v = f32::from(value) - 128.0;
    if v >= 0.0 { v / 127.0 } else { v / 128.0 }
}

pub fn axis_from_f32(value: f32) -> u8 {
    let v = value.clamp(-1.0, 1.0);
    let scaled = if v >= 0.0 { v * 127.0 } else { v * 128.0 };
    (128.0 + scaled).round().clamp(0.0, 255.0) as u8
}

/// Radial dead zone and response curve on one stick, then per-axis inversion.
pub fn shape_stick(cfg: &StickConfig, x: u8, y: u8) -> (u8, u8) {
    if cfg.is_identity() {
        return (x, y);
    }
    let (fx, fy) = (axis_to_f32(x), axis_to_f32(y));
    let magnitude = fx.hypot(fy);
    let (mut ox, mut oy) = (0.0, 0.0);
    if magnitude > cfg.dead_inner && magnitude > 0.0 {
        let span = (cfg.dead_outer - cfg.dead_inner).max(1e-3);
        let t = ((magnitude - cfg.dead_inner) / span).clamp(0.0, 1.0);
        let out = t.powf(cfg.curve);
        ox = fx / magnitude * out;
        oy = fy / magnitude * out;
    }
    if cfg.invert_x {
        ox = -ox;
    }
    if cfg.invert_y {
        oy = -oy;
    }
    (axis_from_f32(ox), axis_from_f32(oy))
}

pub fn shape_trigger(cfg: &TriggerConfig, value: u8) -> u8 {
    if cfg.dead_inner == 0.0 && cfg.dead_outer == 1.0 && cfg.curve == 1.0 {
        return value;
    }
    let x = f32::from(value) / 255.0;
    if x <= cfg.dead_inner {
        return 0;
    }
    let span = (cfg.dead_outer - cfg.dead_inner).max(1e-3);
    let t = ((x - cfg.dead_inner) / span).clamp(0.0, 1.0);
    (t.powf(cfg.curve) * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Digital state of the L2/R2 bit for `profile`'s threshold. Digital-only pads (bit set, analog
/// 0) count as pressed.
fn trigger_down(cfg: &TriggerConfig, bit_set: bool, analog: u8) -> bool {
    match cfg.threshold {
        None => bit_set,
        Some(t) => analog >= t || (analog == 0 && bit_set),
    }
}

/// Remap `raw` (a pad in the PS5 layout) with `profile`. The identity profile returns `raw`
/// bit for bit.
pub fn apply(profile: &Profile, raw: &PadSample) -> PadSample {
    if profile.input_is_identity() {
        return *raw;
    }
    let map: &ButtonMap = &profile.buttons;
    let mut down = raw.buttons & btn::ALL_MASK;
    for (bit, analog, cfg) in [
        (btn::L2, raw.l2, &profile.l2),
        (btn::R2, raw.r2, &profile.r2),
    ] {
        let set = trigger_down(cfg, down & bit != 0, analog);
        down = if set { down | bit } else { down & !bit };
    }

    let mut out_buttons = 0;
    let mut consumed = 0;
    let (mut out_l2, mut out_r2) = (0u8, 0u8);
    let mut route = |mask: u32, value: u8| {
        if mask & btn::L2 != 0 {
            out_l2 = out_l2.max(value);
        }
        if mask & btn::R2 != 0 {
            out_r2 = out_r2.max(value);
        }
    };
    for chord in &map.chords {
        if down & chord.inputs == chord.inputs {
            out_buttons |= chord.output;
            consumed |= chord.inputs;
            route(chord.output, 255);
        }
    }
    for (i, &bit) in btn::ALL.iter().enumerate() {
        if consumed & bit != 0 {
            continue;
        }
        let target = map.targets[i];
        if down & bit != 0 {
            out_buttons |= target;
            // A button that lands on a trigger is a full pull.
            if bit != btn::L2 && bit != btn::R2 {
                route(target, 255);
            }
        }
        // Analog triggers follow their input to wherever it is mapped, pressed or not.
        let analog = match bit {
            btn::L2 => Some((raw.l2, &profile.l2)),
            btn::R2 => Some((raw.r2, &profile.r2)),
            _ => None,
        };
        if let Some((value, cfg)) = analog {
            let mut shaped = shape_trigger(cfg, value);
            if value == 0 && down & bit != 0 {
                shaped = 255;
            }
            route(target, shaped);
        }
    }

    let (mut lx, mut ly) = shape_stick(&profile.left, raw.lx, raw.ly);
    let (mut rx, mut ry) = shape_stick(&profile.right, raw.rx, raw.ry);
    if profile.swap_sticks {
        std::mem::swap(&mut lx, &mut rx);
        std::mem::swap(&mut ly, &mut ry);
    }
    PadSample {
        buttons: (raw.buttons & !btn::ALL_MASK) | out_buttons,
        lx,
        ly,
        rx,
        ry,
        l2: out_l2,
        r2: out_r2,
    }
}

// ---- feedback -------------------------------------------------------------------------------

/// Scale the game's rumble motors.
pub fn scale_vibration(profile: &Profile, large: u8, small: u8) -> (u8, u8) {
    let s = profile.vibration;
    let f = |v: u8| (f32::from(v) * s).round().clamp(0.0, 255.0) as u8;
    (f(large), f(small))
}

/// Scale one adaptive-trigger strength value (0..=255 range, the caller passes the field's
/// maximum so 3-bit and 8-bit strength fields both work).
pub fn scale_effect_strength(profile: &Profile, strength: u32, field_max: u32) -> u32 {
    let scaled = (strength as f32 * profile.trigger_effect).round();
    (scaled.max(0.0) as u32).min(field_max)
}

/// True when adaptive-trigger effects are switched off by this profile.
pub fn trigger_effect_disabled(profile: &Profile) -> bool {
    profile.trigger_effect <= 0.0
}

/// Scale the strength bytes of an effect blob in place. `strength_offsets` are the byte offsets
/// of 8-bit strength fields in the caller's layout; at scale 0 the whole blob is zeroed (effect
/// off). sv-input owns the layout: this crate does not guess it.
pub fn scale_effect_bytes(profile: &Profile, effect: &mut [u8], strength_offsets: &[usize]) {
    if trigger_effect_disabled(profile) {
        effect.fill(0);
        return;
    }
    for &offset in strength_offsets {
        if let Some(byte) = effect.get_mut(offset) {
            *byte = scale_effect_strength(profile, u32::from(*byte), 255) as u8;
        }
    }
}

/// Colour to send to the lightbar for the game's request `game`.
pub fn lightbar_color(profile: &Profile, game: [u8; 3]) -> [u8; 3] {
    match profile.lightbar {
        Lightbar::Game => game,
        Lightbar::Off => [0, 0, 0],
        Lightbar::Fixed(color) => color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(buttons: u32) -> PadSample {
        PadSample {
            buttons,
            ..PadSample::NEUTRAL
        }
    }

    #[test]
    fn identity_is_bit_exact() {
        let p = Profile::default();
        for v in [0u8, 1, 64, 127, 128, 129, 200, 255] {
            let raw = PadSample {
                buttons: btn::CROSS | btn::L2 | 0x8000_0000,
                lx: v,
                ly: 255 - v,
                rx: v,
                ry: v,
                l2: v,
                r2: 3,
            };
            assert_eq!(apply(&p, &raw), raw);
        }
    }

    #[test]
    fn axis_round_trip_is_exact() {
        for v in 0..=255u8 {
            assert_eq!(axis_from_f32(axis_to_f32(v)), v);
        }
    }

    #[test]
    fn swap_cross_and_circle() {
        let mut p = Profile::default();
        p.buttons.bind_output(btn::CROSS, btn::CIRCLE, true);
        assert_eq!(apply(&p, &pad(btn::CIRCLE)).buttons, btn::CROSS);
        assert_eq!(apply(&p, &pad(btn::CROSS)).buttons, btn::CIRCLE);
        assert!(p.buttons.conflicts().is_empty());
    }

    #[test]
    fn unbound_button_does_nothing_and_non_buttons_pass() {
        let mut p = Profile::default();
        p.buttons.unbind_output(btn::SQUARE);
        let out = apply(&p, &pad(btn::SQUARE | btn::CROSS | 0x8000_0000));
        assert_eq!(out.buttons, btn::CROSS | 0x8000_0000);
    }

    #[test]
    fn combo_output_one_press_two_buttons() {
        let mut p = Profile::default();
        p.buttons.set_target(btn::R1, btn::R1 | btn::CROSS);
        assert_eq!(apply(&p, &pad(btn::R1)).buttons, btn::R1 | btn::CROSS);
    }

    #[test]
    fn chord_input_combo_consumes_its_inputs() {
        let mut p = Profile::default();
        p.buttons.bind_chord(btn::OPTIONS, btn::L1 | btn::R1);
        assert_eq!(apply(&p, &pad(btn::L1 | btn::R1)).buttons, btn::OPTIONS);
        assert_eq!(apply(&p, &pad(btn::L1)).buttons, btn::L1);
        assert_eq!(
            apply(&p, &pad(btn::L1 | btn::R1 | btn::CROSS)).buttons,
            btn::OPTIONS | btn::CROSS
        );
    }

    #[test]
    fn conflict_is_reported_for_two_sources() {
        let mut p = Profile::default();
        p.buttons.set_target(btn::SQUARE, btn::CROSS);
        let conflicts = p.buttons.conflicts();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].output, btn::CROSS);
        assert_eq!(conflicts[0].sources.len(), 2);
    }

    #[test]
    fn stick_invert_swap_and_dead_zone() {
        let mut p = Profile::default();
        p.left.invert_y = true;
        let raw = PadSample {
            ly: 255,
            lx: 128,
            ..PadSample::NEUTRAL
        };
        assert_eq!(apply(&p, &raw).ly, 0);
        assert_eq!(apply(&p, &raw).lx, 128);

        let mut p = Profile::default();
        p.swap_sticks = true;
        let raw = PadSample {
            lx: 10,
            rx: 240,
            ..PadSample::NEUTRAL
        };
        let out = apply(&p, &raw);
        assert_eq!((out.lx, out.rx), (240, 10));

        let mut p = Profile::default();
        p.left.dead_inner = 0.2;
        let small = PadSample {
            lx: 128 + 20,
            ..PadSample::NEUTRAL
        };
        assert_eq!(
            apply(&p, &small).lx,
            128,
            "15% travel is inside the dead zone"
        );
        let full = PadSample {
            lx: 255,
            ..PadSample::NEUTRAL
        };
        assert_eq!(apply(&p, &full).lx, 255);
        // Rescaled: just past the dead zone starts near the centre, not at 20%.
        let past = PadSample {
            lx: 128 + 27,
            ..PadSample::NEUTRAL
        };
        assert!(apply(&p, &past).lx < 128 + 10);
    }

    #[test]
    fn outer_dead_zone_saturates_and_curve_softens() {
        let mut p = Profile::default();
        p.right.dead_outer = 0.8;
        let near = PadSample {
            ry: 128 + 102,
            ..PadSample::NEUTRAL
        };
        assert_eq!(apply(&p, &near).ry, 255, "80% travel reaches full output");
        let mut p = Profile::default();
        p.right.curve = 2.0;
        let half = PadSample {
            rx: 128 + 64,
            ..PadSample::NEUTRAL
        };
        let out = apply(&p, &half).rx;
        assert!(
            (128 + 30..=128 + 34).contains(&out),
            "0.5^2 = 0.25, got {out}"
        );
    }

    #[test]
    fn diagonal_keeps_its_direction_through_the_curve() {
        let mut p = Profile::default();
        p.left.curve = 1.5;
        let raw = PadSample {
            lx: 128 + 90,
            ly: 128 - 90,
            ..PadSample::NEUTRAL
        };
        let out = apply(&p, &raw);
        assert_eq!(i16::from(out.lx) - 128, 128 - i16::from(out.ly));
    }

    #[test]
    fn trigger_dead_zone_curve_and_threshold() {
        let mut p = Profile::default();
        p.l2.dead_inner = 0.25;
        let raw = PadSample {
            l2: 40,
            r2: 200,
            ..PadSample::NEUTRAL
        };
        let out = apply(&p, &raw);
        assert_eq!(out.l2, 0);
        assert_eq!(out.r2, 200, "other trigger untouched");

        let mut p = Profile::default();
        p.r2.threshold = Some(100);
        let low = PadSample {
            buttons: btn::R2, // device bit set early
            r2: 60,
            ..PadSample::NEUTRAL
        };
        assert_eq!(apply(&p, &low).buttons & btn::R2, 0);
        assert_eq!(apply(&p, &low).r2, 60);
        let high = PadSample { r2: 120, ..low };
        assert_eq!(apply(&p, &high).buttons & btn::R2, btn::R2);
    }

    #[test]
    fn trigger_as_button_and_button_as_trigger() {
        // L2 acts as Cross (threshold 128) and no longer pulls the analog trigger.
        let mut p = Profile::default();
        p.buttons.set_target(btn::L2, btn::CROSS);
        p.l2.threshold = Some(128);
        let out = apply(
            &p,
            &PadSample {
                l2: 200,
                ..PadSample::NEUTRAL
            },
        );
        assert_eq!(out.buttons, btn::CROSS);
        assert_eq!(out.l2, 0);
        // Square becomes a full R2 pull.
        let mut p = Profile::default();
        p.buttons.set_target(btn::SQUARE, btn::R2);
        let out = apply(&p, &pad(btn::SQUARE));
        assert_eq!((out.buttons, out.r2), (btn::R2, 255));
    }

    #[test]
    fn swapped_triggers_route_their_analog() {
        let mut p = Profile::default();
        p.buttons.set_target(btn::L2, btn::R2);
        p.buttons.set_target(btn::R2, btn::L2);
        let out = apply(
            &p,
            &PadSample {
                l2: 77,
                ..PadSample::NEUTRAL
            },
        );
        assert_eq!((out.l2, out.r2), (0, 77));
    }

    #[test]
    fn feedback_scaling() {
        let mut p = Profile::default();
        p.vibration = 0.5;
        assert_eq!(scale_vibration(&p, 200, 3), (100, 2));
        p.vibration = 2.0;
        assert_eq!(scale_vibration(&p, 200, 3), (255, 6));
        p.trigger_effect = 0.5;
        assert_eq!(scale_effect_strength(&p, 7, 7), 4);
        let mut blob = [1, 8, 200, 0];
        scale_effect_bytes(&p, &mut blob, &[2]);
        assert_eq!(blob, [1, 8, 100, 0]);
        p.trigger_effect = 0.0;
        scale_effect_bytes(&p, &mut blob, &[2]);
        assert_eq!(blob, [0; 4]);
        p.lightbar = Lightbar::Fixed([1, 2, 3]);
        assert_eq!(lightbar_color(&p, [9, 9, 9]), [1, 2, 3]);
        p.lightbar = Lightbar::Off;
        assert_eq!(lightbar_color(&p, [9, 9, 9]), [0, 0, 0]);
    }
}
