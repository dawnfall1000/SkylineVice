use crate::{SvPadState, mask};

const MAX_TIME: u64 = 86_400_000;
const MAX_ENTRIES: usize = 20_000;
const DEFAULT_HOLD: u64 = 150;

#[derive(Clone, Copy)]
enum Input {
    Buttons(u32),
    Stick { right: bool, x: u8, y: u8 },
}

struct Entry {
    start: u64,
    end: u64,
    input: Input,
}

pub(crate) struct Script(Vec<Entry>);

impl Script {
    // AnyPS5 APS5_PAD_SCRIPT text grammar, including limits, BOM, and comments.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut entries = Vec::new();
        for (i, line) in text
            .strip_prefix('\u{feff}')
            .unwrap_or(text)
            .lines()
            .enumerate()
        {
            let fields: Vec<_> = line
                .split('#')
                .next()
                .unwrap_or("")
                .split_ascii_whitespace()
                .collect();
            parse_line(&fields, &mut entries)
                .map_err(|why| format!("line {}: {why}: {line}", i + 1))?;
        }
        Ok(Self(entries))
    }

    pub(crate) fn apply(&self, ms: u64, pad: &mut SvPadState) {
        // File order decides overlapping overrides of the same stick.
        for entry in &self.0 {
            if !(entry.start..entry.end).contains(&ms) {
                continue;
            }
            match entry.input {
                Input::Buttons(mask) => pad.press(mask),
                Input::Stick { right: false, x, y } => {
                    pad.lx = x;
                    pad.ly = y;
                }
                Input::Stick { right: true, x, y } => {
                    pad.rx = x;
                    pad.ry = y;
                }
            }
        }
    }
}

impl SvPadState {
    pub(crate) fn press(&mut self, buttons: u32) {
        self.buttons |= buttons;
        if buttons & mask::L2 != 0 {
            self.l2 = 255;
        }
        if buttons & mask::R2 != 0 {
            self.r2 = 255;
        }
    }
}

fn integer(field: &str, low: u64, high: u64) -> Result<u64, &'static str> {
    if !field.bytes().all(|c| c.is_ascii_digit()) {
        return Err("expected unsigned decimal");
    }
    match field.parse::<u64>() {
        Ok(value) if (low..=high).contains(&value) => Ok(value),
        _ => Err("number out of range"),
    }
}

fn buttons(field: &str) -> Result<u32, &'static str> {
    use mask::*;
    field.split('+').try_fold(0, |bits, name| {
        Ok(bits
            | match name {
                "cross" => CROSS,
                "circle" => CIRCLE,
                "square" => SQUARE,
                "triangle" => TRIANGLE,
                "options" => OPTIONS,
                "touchpad" => TOUCHPAD,
                "l1" => L1,
                "r1" => R1,
                "l2" => L2,
                "r2" => R2,
                "l3" => L3,
                "r3" => R3,
                "up" => UP,
                "down" => DOWN,
                "left" => LEFT,
                "right" => RIGHT,
                _ => return Err("unknown button"),
            })
    })
}

fn parse_line(fields: &[&str], out: &mut Vec<Entry>) -> Result<(), &'static str> {
    let mut add = |start, hold, input| {
        if out.len() == MAX_ENTRIES {
            return Err("too many events");
        }
        if start > MAX_TIME {
            return Err("repeat runs past the supported time range");
        }
        out.push(Entry {
            start,
            end: start + hold,
            input,
        });
        Ok(())
    };
    let time = |field| integer(field, 0, MAX_TIME);
    let duration = |field| integer(field, 1, MAX_TIME);
    let hold = |fields: &[&str]| match fields {
        [] => Ok(DEFAULT_HOLD),
        [value] => integer(value, 1, MAX_TIME),
        _ => Err("expected at most one hold time"),
    };
    let mut repeat = |start, every, count, button, tail: &[&str]| {
        let every = duration(every)?;
        let count = integer(count, 1, MAX_ENTRIES as u64)?;
        let input = Input::Buttons(buttons(button)?);
        let hold = hold(tail)?;
        for i in 0..count {
            add(start + i * every, hold, input)?;
        }
        Ok(())
    };
    match fields {
        [] => Ok(()),
        ["stick", side, x, y, start, duration_ms] => {
            let right = match *side {
                "left" => false,
                "right" => true,
                _ => return Err("invalid stick side"),
            };
            let x = integer(x, 0, 255)? as u8;
            let y = integer(y, 0, 255)? as u8;
            add(
                time(start)?,
                duration(duration_ms)?,
                Input::Stick { right, x, y },
            )
        }
        ["repeat", every, count, button, tail @ ..] => repeat(0, every, count, button, tail),
        [start, "repeat", every, count, button, tail @ ..] => {
            repeat(time(start)?, every, count, button, tail)
        }
        [start, button, tail @ ..] => {
            add(time(start)?, hold(tail)?, Input::Buttons(buttons(button)?))
        }
        _ => Err("expected a timed press, repeat, or stick event"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_merges_overlaps_overrides_only_one_stick_and_respects_boundaries() {
        let script = Script::parse("\u{feff}0 cross+l2 # comment\r\n20 repeat 20 2 square 5\nrepeat 20 2 up 5\nstick left 1 255 20 5\nstick left 2 254 20 5\nstick right 17 42 100 8").unwrap();
        let read = |ms| {
            let mut s = SvPadState::NEUTRAL;
            script.apply(ms, &mut s);
            s
        };
        assert_eq!(read(0).buttons, mask::CROSS | mask::L2 | mask::UP);
        assert_eq!(
            read(20).buttons,
            mask::CROSS | mask::L2 | mask::SQUARE | mask::UP
        );
        assert_eq!(
            (read(20).lx, read(20).ly, read(20).rx, read(20).l2),
            (2, 254, 128, 255)
        );
        assert_eq!(read(25).lx, 128);
        assert_eq!(read(40).buttons, mask::CROSS | mask::L2 | mask::SQUARE);
        assert_eq!((read(100).rx, read(100).ry), (17, 42));
        assert_eq!(read(150), SvPadState::NEUTRAL);
    }

    #[test]
    fn rejects_invalid_rows_with_line_number() {
        for row in [
            "+0 cross",
            "0 Cross",
            "0 cross+",
            "0 cross 0",
            "repeat 0 1 cross",
            "repeat 1 20001 cross",
            "86400000 repeat 1 2 cross",
            "stick both 0 0 0 1",
            "stick left 256 0 0 1",
            "0 cross 1 extra",
        ] {
            match Script::parse(&format!("# intro\n{row}")) {
                Ok(_) => panic!("accepted {row:?}"),
                Err(error) => assert!(error.starts_with("line 2:"), "{error}"),
            }
        }
    }
}
