//! The Bergisel ski jump, the physics without a window. The hill has the
//! measures of the real one in Innsbruck (skisprungschanzen.com: in-run
//! 90.7 m at 35°, table 6.5 m at 10.75° and 3.08 m high, landing slope
//! 34.5°, K 120, HS 128), and the flight is the one simulated for real
//! jumpers: gravity, lift and drag on a body leaning over its skis (e.g.
//! Müller, Platzer and Schmölzer, "Dynamics of human flight on skis",
//! J. Biomechanics 29, 1996). The marmot jumps with the mass of a small
//! athlete, or the air would carry it to Hungary.

const G: f64 = 9.81;
/// Air at Bergisel, about 750 m above the sea, in winter (kg/m³).
const AIR: f64 = 1.16;
/// Jumper with skis (kg).
const MASS: f64 = 62.0;
const INRUN_M: f64 = 90.7;
const INRUN_DEG: f64 = 35.0;
const TABLE_M: f64 = 6.5;
const TABLE_DEG: f64 = 10.75;
pub const TABLE_HIGH_M: f64 = 3.08;
/// Radius of the curve between in-run and table (m).
const CURVE_M: f64 = 100.0;
pub const K_M: f64 = 120.0;
pub const HS_M: f64 = 128.0;
/// The official hill record: Michael Hayböck, 4 January 2015.
pub const RECORD_M: f64 = 138.0;
/// Speed off the table at right angles to it, at best (m/s).
const LEAP: f64 = 2.6;
/// The lean that flies best, and how far from it still flies well.
pub const BEST_LEAN: f64 = 0.66;
pub const GOOD_LEAN: f64 = 0.09;
/// Above this lean the jumper goes over the tips.
const OVER: f64 = 0.985;
/// Up to this lean a landing holds; between the two it is a telemark.
pub const STAND_LEAN: f64 = 0.45;
const TELEMARK: std::ops::Range<f64> = 0.12..0.38;
/// The length of a step of the integration (s).
const STEP: f64 = 1.0 / 240.0;

/// The ground from the foot of the table on, as a table of heights.
pub struct Hill {
    /// Height and length along the ground at each half metre of x.
    ground: Vec<(f64, f64)>,
}

/// The slope of the ground (degrees down) at `x` metres from the edge:
/// the knoll grows steeper, the landing slope holds 34.5°, the curve
/// after it runs out flat.
fn slope_deg(x: f64) -> f64 {
    let ease = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    if x < 100.0 {
        8.0 + 28.0 * ease(x / 62.0) - 1.5 * ease((x - 70.0) / 25.0)
    } else {
        34.5 * (1.0 - ease((x - 100.0) / 95.0))
    }
}

impl Default for Hill {
    fn default() -> Self {
        let mut ground = Vec::with_capacity(1201);
        let (mut z, mut along) = (-TABLE_HIGH_M, 0.0);
        for k in 0..=1200 {
            ground.push((z, along));
            let s = slope_deg(f64::from(k) * 0.5 + 0.25).to_radians();
            z -= 0.5 * s.tan();
            along += 0.5 / s.cos();
        }
        Self { ground }
    }
}

impl Hill {
    fn at(&self, x: f64) -> (f64, f64) {
        let k = (x.max(0.0) * 2.0).min(self.ground.len() as f64 - 1.001);
        let (a, b) = (self.ground[k as usize], self.ground[k as usize + 1]);
        let t = k.fract();
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }

    /// The height of the ground below the edge of the table.
    pub fn z(&self, x: f64) -> f64 {
        self.at(x).0
    }

    /// The length of a jump that lands at `x`, along the slope as the
    /// judges measure it.
    pub fn length(&self, x: f64) -> f64 {
        self.at(x).1
    }

    /// Where the mark of a length stands.
    pub fn mark(&self, length: f64) -> f64 {
        let k = self.ground.partition_point(|g| g.1 < length).max(1);
        let (Some(a), Some(b)) = (self.ground.get(k - 1), self.ground.get(k)) else {
            return 0.0;
        };
        (k as f64 - 1.0 + (length - a.1) / (b.1 - a.1)) * 0.5
    }

    pub fn slope(&self, x: f64) -> f64 {
        slope_deg(x).to_radians()
    }
}

/// The in-run: its slope at `s` metres before the edge (radians down).
fn inrun_slope(s: f64) -> f64 {
    let turn = (INRUN_DEG - TABLE_DEG).to_radians();
    let t = ((s - TABLE_M) / (CURVE_M * turn)).clamp(0.0, 1.0);
    TABLE_DEG.to_radians() + turn * t
}

/// The points of the in-run from the edge back to the gate.
pub fn inrun() -> Vec<(f64, f64)> {
    let mut p = (0.0, 0.0);
    let mut out = vec![p];
    for k in 0..(INRUN_M as usize) {
        let a = inrun_slope(k as f64 + 0.5);
        p = (p.0 - a.cos(), p.1 + a.sin());
        out.push(p);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// On the bar, waiting for you.
    Gate,
    InRun,
    Flight,
    /// On the ground, sliding out.
    Down,
}

/// How the jump ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Landing {
    Telemark,
    /// On both feet: a point or two less from each judge.
    Parallel,
    /// Too far over the skis at the ground, or over the tips in the air.
    Fall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Result {
    pub length: f64,
    pub landing: Landing,
    pub points: f64,
}

pub struct Jump {
    pub hill: Hill,
    pub phase: Phase,
    /// Metres before the edge, on the in-run.
    before: f64,
    pub x: f64,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    /// How far over the skis, 0 (upright) to 1 (over the tips).
    pub lean: f64,
    /// The wind up the slope (m/s): it carries; from behind it presses.
    pub wind: f64,
    /// How good the leap off the table was, 0 to 1; `None` before it.
    pub leap: Option<f64>,
    pub result: Option<Result>,
    /// Over the tips in the air.
    pub tumbling: bool,
    held: bool,
    clock: f64,
    /// Seconds in the air, and the seconds off the best lean.
    air_s: f64,
    off_s: f64,
    /// The gusts' own rhythm.
    gust: f64,
}

impl Jump {
    /// `luck`: any number, it makes the wind.
    pub fn new(luck: u64) -> Self {
        let a = (luck >> 7) as f64 % 997.0 / 997.0;
        let line = inrun();
        let (x, z) = line.last().copied().unwrap_or_default();
        Self {
            hill: Hill::default(),
            phase: Phase::Gate,
            before: INRUN_M,
            x,
            z,
            vx: 0.0,
            vz: 0.0,
            lean: 0.3,
            wind: a * 3.0 - 1.0,
            leap: None,
            result: None,
            tumbling: false,
            held: false,
            clock: 0.0,
            air_s: 0.0,
            off_s: 0.0,
            gust: a * 40.0,
        }
    }

    /// Seconds to the edge of the table at the speed now.
    pub fn to_edge_s(&self) -> f64 {
        self.before / self.speed().max(1.0)
    }

    pub fn speed(&self) -> f64 {
        self.vx.hypot(self.vz)
    }

    /// The direction of flight, or of the ground under the skis (radians,
    /// down is positive).
    pub fn path(&self) -> f64 {
        match self.phase {
            Phase::Gate | Phase::InRun => inrun_slope(self.before),
            Phase::Flight => (-self.vz).atan2(self.vx),
            Phase::Down => self.hill.slope(self.x),
        }
    }

    /// Metres above the ground.
    pub fn height(&self) -> f64 {
        self.z - self.hill.z(self.x)
    }

    /// Go on by `dt` seconds with the key held or not.
    pub fn run(&mut self, dt: f64, held: bool) {
        // the key counts once when it goes down: off the bar, off the table
        if held && !self.held {
            match self.phase {
                Phase::Gate => self.phase = Phase::InRun,
                Phase::InRun if self.leap.is_none() => {
                    let early = self.to_edge_s();
                    // a press long before the table is a nervous finger
                    if early < 0.6 {
                        self.leap = Some((-(early / 0.16).powi(2)).exp());
                    }
                }
                _ => {}
            }
        }
        self.held = held;
        self.clock += dt.clamp(0.0, 0.25);
        while self.clock >= STEP {
            self.clock -= STEP;
            match self.phase {
                Phase::Gate => {}
                Phase::InRun => self.glide(),
                Phase::Flight => self.fly(held),
                Phase::Down => self.slide(),
            }
        }
    }

    fn glide(&mut self) {
        let v = self.speed();
        let a = inrun_slope(self.before);
        // crouched: little drag; the ice track rubs a little
        let slow = 0.015 * G * a.cos() + 0.5 * AIR * 0.15 * v * v / MASS;
        let v = v + (G * a.sin() - slow) * STEP;
        self.before -= v * STEP;
        self.vx = v * a.cos();
        self.vz = -v * a.sin();
        self.x += self.vx * STEP;
        self.z += self.vz * STEP;
        if self.before <= 0.0 {
            // the round-off of the steps ends at the edge
            (self.x, self.z) = (0.0, 0.0);
            let up = LEAP * self.leap.unwrap_or(0.0);
            self.vx += up * a.sin();
            self.vz += up * a.cos();
            self.phase = Phase::Flight;
        }
    }

    fn fly(&mut self, held: bool) {
        self.air_s += STEP;
        let t = self.air_s;
        // the key leans forward, letting go stands up; the air pushes
        // more the faster it goes, and it never blows evenly
        let push = 0.34 * (1.9 * t + self.gust).sin() * (3.1 * t + 0.7 * self.gust).cos();
        let will = if self.tumbling || held { 0.95 } else { -1.05 };
        self.lean = (self.lean + (will + push) * STEP).clamp(0.0, 1.0);
        if self.lean >= OVER {
            self.tumbling = true;
        }
        if t > 0.8 && self.height() > 5.0 {
            self.off_s += STEP * ((self.lean - BEST_LEAN).abs() / 0.3).min(1.0);
        }
        // the wind blows up along the slope
        let (wx, wz) = (-self.wind * 0.82, self.wind * 0.57);
        let (ux, uz) = (self.vx - wx, self.vz - wz);
        let u = ux.hypot(uz);
        let (lift, drag) = areas(if self.tumbling { 0.0 } else { self.lean });
        let q = 0.5 * AIR * u / MASS;
        // drag against the flow, lift at right angles to it, upwards
        self.vx += q * (-drag * ux - lift * uz) * STEP;
        self.vz += (q * (-drag * uz + lift * ux) - G) * STEP;
        self.x += self.vx * STEP;
        self.z += self.vz * STEP;
        if self.height() <= 0.0 {
            self.land();
        }
    }

    fn land(&mut self) {
        let landing = if self.tumbling || self.lean > STAND_LEAN {
            Landing::Fall
        } else if TELEMARK.contains(&self.lean) {
            Landing::Telemark
        } else {
            Landing::Parallel
        };
        // to half a metre, as it is measured
        let length = (self.hill.length(self.x) * 2.0).round() / 2.0;
        // five judges, the best and the worst struck out: three times up
        // to 20 for the flight and the landing
        let calm = 1.0 - (self.off_s / (self.air_s - 0.8).max(0.5)).clamp(0.0, 1.0);
        let style = 14.5 + 5.5 * calm
            - match landing {
                Landing::Telemark => 0.0,
                Landing::Parallel => 2.0,
                Landing::Fall => 7.0,
            };
        let style = 3.0 * (style * 2.0).round() / 2.0;
        self.result = Some(Result {
            length,
            landing,
            points: (60.0 + (length - K_M) * 1.8 + style).max(0.0),
        });
        let s = self.hill.slope(self.x);
        let along = self.vx * s.cos() - self.vz * s.sin();
        self.vx = along * s.cos();
        self.vz = -along * s.sin();
        self.z = self.hill.z(self.x);
        self.phase = Phase::Down;
    }

    fn slide(&mut self) {
        let v = self.speed();
        let s = self.hill.slope(self.x);
        // the run-out is braked, the harder the flatter it gets
        let brake = if self.x > 150.0 { 4.5 } else { 0.4 };
        let v = (v + (G * s.sin() - brake - 0.006 * v * v) * STEP).max(0.0);
        self.vx = v * s.cos();
        self.vz = -v * s.sin();
        self.x += self.vx * STEP;
        self.z = self.hill.z(self.x);
        let rest = match self.result {
            Some(Result {
                landing: Landing::Fall,
                ..
            }) => self.lean,
            _ => 0.1,
        };
        self.lean += (rest - self.lean) * 3.0 * STEP;
    }

    /// Everything stands still again.
    #[cfg(test)]
    fn over(&self) -> bool {
        self.phase == Phase::Down && self.speed() < 0.05
    }
}

/// Lift and drag areas (m²) at a lean: the best posture has the ratio of
/// 1.25 measured in the wind tunnel on jumpers in flight, upright there is
/// mostly drag, and too far over the skis the flow breaks off.
fn areas(lean: f64) -> (f64, f64) {
    let off = lean - BEST_LEAN;
    let lift = 0.845 * (1.0 - 1.2 * off * off - if off > 0.0 { 6.0 * off * off } else { 0.0 });
    let drag = 0.66 + 0.42 * off * off + if off > 0.0 { 1.6 * off * off } else { 0.0 };
    (lift.max(0.1), drag)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A jump by a machine: it leaps `early` seconds before the edge,
    /// holds the lean `at` with the one key, and lets go `stand` metres
    /// above the ground.
    fn robot(luck: u64, wind: f64, early: f64, at: f64, stand: f64) -> Jump {
        let mut j = Jump::new(luck);
        j.wind = wind;
        j.run(0.0, true);
        j.run(0.01, false);
        for _ in 0..6000 {
            let held = match j.phase {
                Phase::InRun => j.before / j.speed().max(1.0) < early,
                Phase::Flight => (j.air_s < 1.2 || j.height() > stand) && j.lean < at,
                _ => false,
            };
            j.run(0.01, held);
            if j.over() {
                break;
            }
        }
        j
    }

    /// Invariant: the hill is Bergisel: the K point lies on the landing
    /// slope about 60 m below the edge and 104 m out, a length finds its
    /// mark again, the in-run gives about the real speed of 92.9 km/h.
    /// Breaks if the ground, the marks and the measured length came
    /// apart; the flights below would then agree with a wrong hill.
    #[test]
    fn the_hill_is_bergisel() {
        let h = Hill::default();
        let k = h.mark(K_M);
        assert!((h.length(k) - K_M).abs() < 1e-6);
        assert!((100.0..106.0).contains(&k), "K at {k}");
        assert!((-62.0..-56.0).contains(&h.z(k)), "K at {}", h.z(k));
        assert!((h.slope(k).to_degrees() - 34.5).abs() < 0.5);
        let mut j = Jump::new(1);
        j.run(0.0, true);
        while j.phase != Phase::Flight {
            j.run(0.01, false);
        }
        let kmh = j.speed() * 3.6;
        assert!((91.0..95.0).contains(&kmh), "{kmh} km/h");
    }

    /// Invariant: a good jump lands between the K point and the record
    /// in still air, and leaping late, leaning wrong or a wind from
    /// behind each cost metres while a headwind gives some. Breaks if
    /// lift, drag or wind had the wrong sign or the game could be won
    /// without the key.
    #[test]
    fn skill_and_wind_decide() {
        let len = |j: &Jump| j.result.unwrap().length;
        let good = robot(3, 0.0, 0.03, BEST_LEAN, 2.5);
        assert!(
            (K_M..RECORD_M).contains(&len(&good)),
            "a good jump: {:?}",
            good.result
        );
        assert_ne!(good.result.unwrap().landing, Landing::Fall);
        for (what, j) in [
            ("no leap", robot(3, 0.0, -1.0, BEST_LEAN, 2.5)),
            ("too upright", robot(3, 0.0, 0.03, 0.2, 2.5)),
            ("a tailwind", robot(3, -1.0, 0.03, BEST_LEAN, 2.5)),
        ] {
            assert!(len(&j) < len(&good) - 3.0, "{what}: {:?}", j.result);
        }
        assert!(len(&robot(3, 2.0, 0.03, BEST_LEAN, 2.5)) > len(&good) + 3.0);
        assert!(len(&robot(3, 0.0, -1.0, 0.0, 0.0)) < 95.0, "no key at all");
    }

    /// Invariant: whoever still leans at the ground falls, holding the
    /// key all the way goes over the tips, and a jump ends standing
    /// still. Breaks if a flight could be held to the last centimetre
    /// for free, which would leave nothing to decide.
    #[test]
    fn standing_up_in_time_matters() {
        let late = robot(5, 0.0, 0.03, BEST_LEAN, 0.0);
        assert_eq!(late.result.unwrap().landing, Landing::Fall);
        let greedy = robot(5, 0.0, 0.03, 2.0, 0.0);
        assert!(greedy.tumbling && greedy.over());
        let good = robot(5, 0.0, 0.03, BEST_LEAN, 2.5);
        assert!(good.over());
        assert!(good.result.unwrap().points > late.result.unwrap().points + 10.0);
    }

    /// The lengths at a glance, to set the numbers by.
    #[test]
    #[ignore = "a table to read, not a check"]
    fn lengths() {
        for wind in [-1.0, 0.0, 1.0, 2.0] {
            for at in [0.0, 0.3, 0.5, BEST_LEAN, 0.8] {
                for stand in [1.5, 2.5] {
                    let j = robot(3, wind, 0.03, at, stand);
                    println!(
                        "{wind:4} {at:4} {stand:4} {:?} air {:.2}",
                        j.result, j.air_s
                    );
                }
            }
        }
    }
}
