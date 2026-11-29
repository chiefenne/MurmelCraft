//! The guided probe: it asks for six moves of the cap and the two side
//! buttons, and measures which raw axis each move drives and with which
//! sign. The result is the map from a source's raw axes to the puck
//! frame, compared with the built-in one ([`crate::Map`]), so the first
//! run on real hardware shows whether the defaults are right.
//!
//! Pure: it is fed states and times, and the CLI and the window show its
//! prompts (translation keys `spacemouse-probe-<key>`).

use crate::{Map, Raw, Source};

/// A move is taken once its axis passes this many counts (40 % of full
/// deflection) for [`HOLD_S`] seconds.
pub const PUSH: i16 = 140;
pub const HOLD_S: f64 = 0.3;
/// Released: every axis below this.
pub const REST: i16 = 40;

/// The moves, in the order asked, one per puck axis, each in its
/// positive direction ([`crate::Axes`]).
pub const MOVES: [&str; 6] = [
    "right",
    "up",
    "towards",
    "tilt-towards",
    "twist-anticlockwise",
    "tilt-left",
];
/// The buttons asked for.
pub const BUTTONS: [&str; 2] = ["button-left", "button-right"];

/// Where the probe is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Asking for move `i` of [`MOVES`].
    Move(usize),
    /// Move `i` taken; waiting for the cap to rest.
    Release(usize),
    /// Asking for button `i` of [`BUTTONS`].
    Button(usize),
    /// Button `i` taken; waiting for it to be let go.
    ButtonUp(usize),
    Done,
}

impl Phase {
    /// The translation key of the prompt (`spacemouse-probe-<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Phase::Move(i) => MOVES.get(i).copied().unwrap_or("done"),
            Phase::Release(_) | Phase::ButtonUp(_) => "release",
            Phase::Button(i) => BUTTONS.get(i).copied().unwrap_or("done"),
            Phase::Done => "done",
        }
    }
}

/// What one move drove.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measured {
    pub raw_axis: u8,
    pub sign: i8,
    /// The largest count seen on that axis during the move.
    pub peak: i16,
    /// The largest count on any other axis meanwhile (cross-talk).
    pub other: i16,
}

#[derive(Clone, Debug)]
pub struct Probe {
    pub source: Source,
    pub phase: Phase,
    pub moves: Vec<Measured>,
    /// The bit mask each button set.
    pub buttons: Vec<u32>,
    /// The axis and sign held since `since`, and the peaks so far.
    held: Option<(u8, i8, f64)>,
    peak: i16,
    other: i16,
}

fn dominant(raw: &Raw) -> (u8, i16) {
    let mut best = (0u8, 0i16);
    for (i, &v) in raw.iter().enumerate() {
        if v.unsigned_abs() > best.1.unsigned_abs() {
            best = (i as u8, v);
        }
    }
    best
}

impl Probe {
    pub fn new(source: Source) -> Self {
        Self {
            source,
            phase: Phase::Move(0),
            moves: Vec::new(),
            buttons: Vec::new(),
            held: None,
            peak: 0,
            other: 0,
        }
    }

    /// Feed the state at time `t` (seconds); true if the phase changed.
    pub fn feed(&mut self, raw: &Raw, buttons: u32, t: f64) -> bool {
        let before = self.phase;
        match self.phase {
            Phase::Move(i) => {
                let (axis, v) = dominant(raw);
                let sign: i8 = if v < 0 { -1 } else { 1 };
                if v.unsigned_abs() < PUSH.unsigned_abs() {
                    self.held = None;
                    self.peak = 0;
                    self.other = 0;
                } else {
                    match self.held {
                        Some((a, s, _)) if a == axis && s == sign => {}
                        _ => {
                            self.held = Some((axis, sign, t));
                            self.peak = 0;
                            self.other = 0;
                        }
                    }
                    self.peak = self.peak.max(v.saturating_abs());
                    for (k, &w) in raw.iter().enumerate() {
                        if k != usize::from(axis) {
                            self.other = self.other.max(w.saturating_abs());
                        }
                    }
                    if let Some((a, s, since)) = self.held
                        && t - since >= HOLD_S
                    {
                        self.moves.push(Measured {
                            raw_axis: a,
                            sign: s,
                            peak: self.peak,
                            other: self.other,
                        });
                        self.held = None;
                        self.phase = Phase::Release(i);
                    }
                }
            }
            Phase::Release(i) => {
                if raw.iter().all(|v| v.unsigned_abs() < REST.unsigned_abs()) {
                    self.phase = if i + 1 < MOVES.len() {
                        Phase::Move(i + 1)
                    } else {
                        Phase::Button(0)
                    };
                }
            }
            Phase::Button(i) => {
                if buttons != 0 {
                    self.buttons.push(buttons);
                    self.phase = Phase::ButtonUp(i);
                }
            }
            Phase::ButtonUp(i) => {
                if buttons == 0 {
                    self.phase = if i + 1 < BUTTONS.len() {
                        Phase::Button(i + 1)
                    } else {
                        Phase::Done
                    };
                }
            }
            Phase::Done => {}
        }
        self.phase != before
    }

    /// Skip the current button (a device with fewer buttons).
    pub fn skip(&mut self) {
        self.phase = match self.phase {
            Phase::Button(i) | Phase::ButtonUp(i) if i + 1 < BUTTONS.len() => Phase::Button(i + 1),
            Phase::Button(_) | Phase::ButtonUp(_) => Phase::Done,
            p => p,
        };
    }

    /// The measured map, once all six moves are in and each drove its own
    /// raw axis.
    pub fn map(&self) -> Option<Map> {
        if self.moves.len() < MOVES.len() {
            return None;
        }
        let mut m = [(0u8, 1i8); 6];
        for (slot, mv) in m.iter_mut().zip(self.moves.iter()) {
            *slot = (mv.raw_axis, mv.sign);
        }
        let mut axes: Vec<u8> = m.iter().map(|(a, _)| *a).collect();
        axes.sort_unstable();
        axes.dedup();
        (axes.len() == 6).then_some(Map(m))
    }

    /// The report the probe prints, plain text in English (it is sent
    /// back to the developers as it is).
    pub fn report(&self) -> String {
        let mut out = format!("source: {}\n", self.source.key());
        for (name, mv) in MOVES.iter().zip(self.moves.iter()) {
            out += &format!(
                "  {name:<20} raw axis {} {}  peak {:>4}  cross-talk {:>4}\n",
                mv.raw_axis,
                if mv.sign < 0 { "-" } else { "+" },
                mv.peak,
                mv.other
            );
        }
        for (name, b) in BUTTONS.iter().zip(self.buttons.iter()) {
            out += &format!("  {name:<20} mask {b:#x}\n");
        }
        let built_in = Map::of(self.source);
        match self.map() {
            Some(m) if m == built_in => {
                out += &format!("  map {} matches the built-in map\n", m.describe());
            }
            Some(m) => {
                out += &format!(
                    "  map {} DIFFERS from the built-in {}\n",
                    m.describe(),
                    built_in.describe()
                );
            }
            None if self.moves.len() < MOVES.len() => {
                out += &format!("  only {} of 6 moves measured\n", self.moves.len());
            }
            None => out += "  two moves drove the same raw axis: no map\n",
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drive the probe through the six moves of a device whose raw axes
    /// are the HID ones, then two buttons.
    fn hid_device_run(p: &mut Probe) {
        // The raw count each move gives on a HID device.
        let raw_of = |i: usize| -> Raw {
            let mut r = [0i16; 6];
            let (axis, sign) = Map::HID.0[i];
            r[usize::from(axis)] = 300 * i16::from(sign);
            // A little cross-talk on the next axis.
            r[(usize::from(axis) + 1) % 6] = 25;
            r
        };
        let mut t = 0.0;
        for i in 0..6 {
            assert_eq!(p.phase, Phase::Move(i));
            // Too short a push is not taken.
            p.feed(&raw_of(i), 0, t);
            p.feed(&raw_of(i), 0, t + 0.1);
            p.feed(&[0; 6], 0, t + 0.15);
            assert_eq!(p.phase, Phase::Move(i));
            t += 1.0;
            p.feed(&raw_of(i), 0, t);
            assert!(p.feed(&raw_of(i), 0, t + 0.35));
            assert_eq!(p.phase, Phase::Release(i));
            t += 1.0;
            p.feed(&[0; 6], 0, t);
        }
        assert_eq!(p.phase, Phase::Button(0));
        p.feed(&[0; 6], 1, t);
        p.feed(&[0; 6], 0, t);
        p.feed(&[0; 6], 2, t);
        p.feed(&[0; 6], 0, t);
        assert_eq!(p.phase, Phase::Done);
    }

    /// Invariant: a device that behaves as the HID map says gives back
    /// exactly that map, with its buttons' masks, and the report says it
    /// matches; a push shorter than HOLD_S is not taken. Breaks if the
    /// hold, the release or the map assembly changes; the probe is the
    /// only check of the map on hardware, so it must be right itself.
    #[test]
    fn probe_measures_the_map_it_is_shown() {
        let mut p = Probe::new(Source::Hid);
        hid_device_run(&mut p);
        assert_eq!(p.map(), Some(Map::HID));
        assert_eq!(p.buttons, vec![1, 2]);
        assert_eq!(p.moves[0].peak, 300);
        assert_eq!(p.moves[0].other, 25);
        let r = p.report();
        assert!(r.contains("matches the built-in map"), "{r}");
        assert!(r.contains("button-right"), "{r}");
    }

    /// Invariant: a device whose axes differ from the built-in map is
    /// reported as differing, and skipping the buttons finishes the
    /// probe. Breaks if `report` stops comparing; the user would then
    /// read "matches" for a wrong map.
    #[test]
    fn probe_reports_a_different_map_and_skips_buttons() {
        let mut p = Probe::new(Source::Driver);
        hid_device_run(&mut p);
        // Pretend the up move came out with the other sign.
        p.moves[1].sign = 1;
        let r = p.report();
        assert!(r.contains("DIFFERS"), "{r}");
        let mut q = Probe::new(Source::Hid);
        q.phase = Phase::Button(0);
        q.skip();
        assert_eq!(q.phase, Phase::Button(1));
        q.skip();
        assert_eq!(q.phase, Phase::Done);
        assert!(q.report().contains("only 0 of 6"));
    }
}
