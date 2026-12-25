//! The busy indicator: a German Maß that fills while work goes on and
//! gets its crown of foam when it is done, or a plain ring for those who
//! switch the beer off (the maintainer's cards of 2026-12-25).
//!
//! [`Busy`] follows the work and says what to show ([`Shown`]); it knows
//! no window and no clock but the time it is given. [`Glass`] paints what
//! it says with egui. The crate holds none of the viewer's crates, so the
//! chat window and the installer can use it too.

mod glass;
mod ring;

pub use glass::{Glass, Look, SMALL_BELOW, Size};
pub use ring::ring;

/// The time between two pictures while something moves.
pub const FRAME_SECONDS: f64 = 0.05;
/// Work shorter than this shows nothing: a glass that flashes tells
/// nobody anything.
pub const APPEAR_SECONDS: f64 = 0.5;
/// One filling when nobody knows how far the work is.
pub const LOOP_SECONDS: f64 = 3.0;
/// The last filling, the crown and the time it stays.
const CROWN_SECONDS: f64 = 0.25;
const STAY_SECONDS: f64 = 0.5;
/// Failed or cancelled: how long the full glass takes to empty.
pub const DRAIN_SECONDS: f64 = 1.0;
const EMPTY_SECONDS: f64 = 0.25;
const FADE_SECONDS: f64 = 0.25;
/// How fast the level follows a jump of the progress, per second.
const FOLLOW: f64 = 6.0;
/// The beer turns red below this level when the glass empties.
const RED_FROM: f32 = 0.42;
const RED_AT: f32 = 0.08;
/// The level of a still indicator whose work has no known progress.
const STILL_LEVEL: f32 = 0.6;

/// The work the window waits for: what it is (work with another key is
/// other work) and how far it is, 0 to 1, when that is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Job {
    pub key: &'static str,
    pub progress: Option<f32>,
}

/// What to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// How full, 0 to 1.
    pub level: f32,
    /// How much foam lies on the beer, 0 to 1; 1 is the crown over the
    /// rim of a full glass.
    pub foam: f32,
    /// How far the beer has turned from amber to red, 0 to 1.
    pub red: f32,
    /// 1, or less while it fades.
    pub alpha: f32,
    /// Whether the level is the real progress; `false` while the glass
    /// only fills again and again.
    pub known: bool,
}

impl Shown {
    /// What an indicator inside a panel shows at `now`, which stands
    /// there as long as its work goes on: no waiting, no end.
    pub fn inline(progress: Option<f32>, now: f64, motion: bool) -> Self {
        let level = match progress {
            Some(p) => p.clamp(0.0, 1.0),
            None if motion => (now / LOOP_SECONDS).fract() as f32,
            None => STILL_LEVEL,
        };
        Self {
            level,
            foam: foam_of(level),
            red: 0.0,
            alpha: 1.0,
            known: progress.is_some(),
        }
    }
}

/// The foam on the beer while work goes on. Never the crown: that one
/// means done.
fn foam_of(level: f32) -> f32 {
    0.15 + 0.6 * level.powf(0.8)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    /// Work went on since `since`; the indicator shows once it is
    /// [`APPEAR_SECONDS`] old.
    Work {
        key: &'static str,
        since: f64,
        level: f32,
        known: bool,
    },
    Done {
        at: f64,
        from: f32,
    },
    Drain {
        at: f64,
        /// The work that failed: it may take a moment to stop, and does
        /// not fill the glass again meanwhile.
        key: &'static str,
        /// It has stopped: the next work with its key is new work.
        stopped: bool,
    },
}

/// The indicator's state over time.
#[derive(Clone, Debug)]
pub struct Busy {
    phase: Phase,
    /// Whether it moves: the loop, the bubbles. The known level moves
    /// anyway.
    pub motion: bool,
    last: f64,
}

impl Default for Busy {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            motion: true,
            last: 0.0,
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Busy {
    /// Follow the work at `now` (seconds): `None` when there is none.
    pub fn follow(&mut self, now: f64, job: Option<Job>) {
        let dt = (now - self.last).clamp(0.0, 0.25);
        self.last = now;
        if let Phase::Drain { at, key, stopped } = self.phase {
            let stopped = stopped || job.is_none_or(|j| j.key != key);
            if !stopped || now - at <= DRAIN_SECONDS + EMPTY_SECONDS + FADE_SECONDS {
                self.phase = Phase::Drain { at, key, stopped };
                return;
            }
            self.phase = Phase::Idle;
        }
        match (job, self.phase) {
            (
                Some(j),
                Phase::Work {
                    key,
                    since,
                    level,
                    known,
                },
            ) if j.key == key => {
                let target = j.progress.unwrap_or(0.0).clamp(0.0, 1.0);
                let level = match j.progress {
                    // From the loop to a level that is true: at once.
                    Some(_) if !known => target,
                    Some(_) => level + (target - level) * (1.0 - (-FOLLOW * dt).exp()) as f32,
                    None => 0.0,
                };
                self.phase = Phase::Work {
                    key,
                    since,
                    level,
                    known: j.progress.is_some(),
                };
            }
            (Some(j), before) => {
                // Work that follows on other work shows at once.
                let since = match before {
                    Phase::Work { since, .. } if now - since >= APPEAR_SECONDS => {
                        now - APPEAR_SECONDS
                    }
                    _ => now,
                };
                self.phase = Phase::Work {
                    key: j.key,
                    since,
                    level: j.progress.unwrap_or(0.0).clamp(0.0, 1.0),
                    known: j.progress.is_some(),
                };
            }
            (None, Phase::Work { .. }) => {
                self.phase = match self.shown(now) {
                    Some(s) => Phase::Done {
                        at: now,
                        from: s.level,
                    },
                    None => Phase::Idle,
                };
            }
            (None, Phase::Done { at, .. })
                if now - at > CROWN_SECONDS + STAY_SECONDS + FADE_SECONDS =>
            {
                self.phase = Phase::Idle;
            }
            (None, _) => {}
        }
    }

    /// The work `key` failed or was cancelled: if the indicator shows
    /// it, a full glass empties and turns red.
    pub fn failed(&mut self, now: f64, key: &'static str) {
        if let Phase::Work { key: k, .. } = self.phase
            && k == key
        {
            self.phase = if self.shown(now).is_some() {
                Phase::Drain {
                    at: now,
                    key,
                    stopped: false,
                }
            } else {
                Phase::Idle
            };
        }
    }

    /// Whether the glass is emptying: the message of what went wrong
    /// comes after it.
    pub fn draining(&self, now: f64) -> bool {
        matches!(self.phase, Phase::Drain { at, .. } if now - at < DRAIN_SECONDS)
    }

    /// The work shown, while it goes on.
    pub fn work(&self) -> Option<&'static str> {
        match self.phase {
            Phase::Work { key, .. } => Some(key),
            _ => None,
        }
    }

    /// What to draw at `now`; `None` while there is nothing to show.
    pub fn shown(&self, now: f64) -> Option<Shown> {
        let fade = |t: f64, hold: f64| (1.0 - ((t - hold) / FADE_SECONDS).max(0.0)) as f32;
        match self.phase {
            Phase::Idle => None,
            Phase::Work {
                since,
                level,
                known,
                ..
            } => {
                let t = now - since - APPEAR_SECONDS;
                if t < 0.0 {
                    return None;
                }
                let level = if known {
                    level
                } else if self.motion {
                    (t / LOOP_SECONDS).fract() as f32
                } else {
                    STILL_LEVEL
                };
                Some(Shown {
                    level,
                    foam: foam_of(level),
                    red: 0.0,
                    alpha: 1.0,
                    known,
                })
            }
            Phase::Done { at, from } => {
                let t = now - at;
                let alpha = fade(t, CROWN_SECONDS + STAY_SECONDS);
                let u = smooth(0.0, 1.0, (t / CROWN_SECONDS) as f32);
                (alpha > 0.0).then_some(Shown {
                    level: from + (1.0 - from) * u,
                    foam: 0.75 + 0.25 * u,
                    red: 0.0,
                    alpha,
                    known: true,
                })
            }
            Phase::Drain { at, .. } => {
                let t = now - at;
                let alpha = fade(t, DRAIN_SECONDS + EMPTY_SECONDS);
                let level = (1.0 - t / DRAIN_SECONDS).clamp(0.0, 1.0) as f32;
                (alpha > 0.0).then_some(Shown {
                    level,
                    foam: 0.2 + 0.6 * level,
                    red: 1.0 - smooth(RED_AT, RED_FROM, level),
                    alpha,
                    known: true,
                })
            }
        }
    }

    /// Seconds until the picture may change, `None` when it does not:
    /// 20 pictures a second while something moves.
    pub fn next(&self, now: f64) -> Option<f64> {
        match self.phase {
            Phase::Idle => None,
            Phase::Work { since, known, .. } => {
                let wait = since + APPEAR_SECONDS - now;
                if wait > 0.0 {
                    Some(wait)
                } else if self.motion || known {
                    Some(FRAME_SECONDS)
                } else {
                    None
                }
            }
            _ => Some(FRAME_SECONDS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(progress: Option<f32>) -> Option<Job> {
        Some(Job {
            key: "opening",
            progress,
        })
    }

    /// Follow `j` from `a` to `b` in steps of 50 ms.
    fn run(b: &mut Busy, from: f64, to: f64, j: Option<Job>) {
        let n = ((to - from) / 0.05).round() as usize;
        for k in 0..=n {
            b.follow(from + k as f64 * 0.05, j);
        }
    }

    /// Invariant: work shorter than half a second never shows, neither
    /// when it ends well nor when it fails. Breaks when the glass appears
    /// with the work, or when the end of unseen work shows a crown.
    #[test]
    fn short_work_shows_nothing() {
        for fails in [false, true] {
            let mut b = Busy::default();
            for k in 0..9 {
                let now = k as f64 * 0.05;
                b.follow(now, job(None));
                assert_eq!(b.shown(now), None, "at {now}");
            }
            if fails {
                b.failed(0.4, "opening");
            }
            run(&mut b, 0.45, 3.0, None);
            assert_eq!(b.shown(0.5), None);
            assert_eq!(b.next(3.0), None, "nothing repaints an idle window");
        }
    }

    /// Invariant: the level is the progress the work reports, and only
    /// done work gets the crown. Breaks when the level runs by the clock,
    /// or when 100 % of a job still running looks finished.
    #[test]
    fn the_level_is_the_progress() {
        let mut b = Busy::default();
        run(&mut b, 0.0, 2.0, job(Some(0.25)));
        let s = b.shown(2.0).unwrap();
        assert!((s.level - 0.25).abs() < 0.01 && s.known, "{s:?}");
        run(&mut b, 2.05, 4.0, job(Some(1.0)));
        let s = b.shown(4.0).unwrap();
        assert!(s.level > 0.99 && s.foam < 0.8, "{s:?}");
        run(&mut b, 4.05, 4.4, None);
        let s = b.shown(4.4).unwrap();
        assert!(s.level > 0.99 && s.foam > 0.99 && s.red == 0.0, "{s:?}");
        run(&mut b, 4.45, 6.0, None);
        assert_eq!(b.shown(6.0), None);
    }

    /// Invariant: unknown progress says so: it fills again and again and
    /// is never called known; held still it stands. Breaks when the loop
    /// is passed on as a percentage.
    #[test]
    fn unknown_progress_loops() {
        let mut b = Busy::default();
        run(&mut b, 0.0, 6.0, job(None));
        let level = |b: &Busy, t: f64| b.shown(APPEAR_SECONDS + t).unwrap().level;
        assert!(level(&b, 1.0) < level(&b, 2.0));
        assert!((level(&b, 1.0) - level(&b, 1.0 + LOOP_SECONDS)).abs() < 1e-4);
        assert!(!b.shown(2.0).unwrap().known);
        b.motion = false;
        assert_eq!(level(&b, 1.0), level(&b, 2.0));
        assert_eq!(b.next(6.0), None, "a still glass costs no frames");
    }

    /// Invariant: work that fails or is cancelled empties a full glass
    /// that turns red, once, even while the work takes time to stop, and
    /// the message waits for it. Breaks when the glass fills again for
    /// work that was cancelled.
    #[test]
    fn failed_work_empties_the_glass() {
        let mut b = Busy::default();
        run(&mut b, 0.0, 2.0, job(Some(0.3)));
        b.failed(2.0, "another");
        assert!(!b.draining(2.0), "other work failed, not this");
        b.failed(2.0, "opening");
        assert!(b.draining(2.1));
        let s = b.shown(2.0).unwrap();
        assert!(s.level == 1.0 && s.red == 0.0, "{s:?}");
        run(&mut b, 2.05, 2.95, job(Some(0.3)));
        let s = b.shown(2.95).unwrap();
        assert!(s.level < 0.1 && s.red > 0.9, "{s:?}");
        assert!(!b.draining(3.1));
        run(&mut b, 3.0, 8.0, job(Some(0.3)));
        assert_eq!(b.shown(8.0), None, "it does not fill again");
        run(&mut b, 8.05, 9.0, None);
        run(&mut b, 9.05, 10.0, job(Some(0.5)));
        assert!(b.shown(10.0).is_some(), "the next work shows");
    }
}
