//! The ride along a streamline (`ride.*`, the maintainer's cards of
//! 2026-12-30, docs/streamline-ride.md): the view flies through the mesh
//! along a line the flow takes, or along a path of your own
//! ([`crate::route`], the card of 2026-12-31), from behind the place it
//! has come to or from the nose, stops where you say and looks around
//! there.
//!
//! What is drawn follows from published work only (the patent search is in
//! docs/streamline-ride.md): the eye moves along the streamline itself and
//! looks at a point further on, as MATLAB's "Moving the Camera Through a
//! Scene" does; the frame is carried along by the shortest turn from one
//! direction to the next (rotation minimizing frames, Wang, Jüttler, Zheng
//! and Liu, "Computation of rotation minimizing frames", ACM TOG 27(1),
//! 2008) and pulled level where the way is not steep. Nothing searches the
//! passage for a way: the flow gives it.
//!
//! - **The way** ([`Path`]): the line at [`SAMPLES`] even steps, smoothed
//!   by a Gaussian over part of the passage width. Smoothing and the lift
//!   of the eye never move a point further than [`REACH`] of the way to
//!   the nearest wall, so the eye stays in the ball round the line that
//!   holds no wall: it cannot leave the mesh. A path of your own is taken
//!   as it is, through its points and also through a wall.
//! - **The pace** ([`Timeline`]): the flow's speed with a floor, stretched
//!   to the seconds asked for, held back where the view would turn faster
//!   than [`TURN_LIMIT_DEG`] a second, and easing out of and into every
//!   stop with an even acceleration.
//! - **The stops** ([`Stop`]): the views kept, each held for its seconds,
//!   the head turning between them; full turns; and back to the way.

use std::sync::{Arc, OnceLock};

use glam::{DQuat, DVec3};
use murmel_mesh::{Location, Mesh, PatchRole};
use serde::{Deserialize, Serialize};

use crate::camera::{Camera, Projection};
use crate::display::ColorBy;
use crate::field::{Component, FieldChoice, FieldSet};
use crate::rider::Rider;
use crate::session::Session;
use crate::stream::Traced;
use crate::walls::WallTree;

/// Steps the way is cut into.
pub const SAMPLES: usize = 2000;
/// The share of the room to the nearest wall smoothing may use, and all
/// that smoothing and the lift may use together.
const SMOOTH_REACH: f64 = 0.5;
pub const REACH: f64 = 0.8;
/// The fastest the view turns by itself, in degrees a second.
pub const TURN_LIMIT_DEG: f64 = 90.0;
/// The slowest the ride goes, as a share of the line's mean speed.
pub const FLOOR: f64 = 0.3;
/// The most a bank leans, in degrees.
pub const MAX_BANK_DEG: f64 = 37.0;
/// Seconds the ride moves, stops aside: its default and limits.
pub const SECONDS: f64 = 30.0;
pub const MIN_SECONDS: f64 = 2.0;
pub const MAX_SECONDS: f64 = 1200.0;
/// Vertical field of view in degrees.
pub const FOV_DEG: f64 = 65.0;
pub const MIN_FOV_DEG: f64 = 20.0;
pub const MAX_FOV_DEG: f64 = 110.0;
/// How far behind the eye follows, in passage widths.
pub const FOLLOW: f64 = 0.75;
pub const MIN_FOLLOW: f64 = 0.1;
pub const MAX_FOLLOW: f64 = 4.0;
/// Seconds a stop or a kept view is held unless you say.
pub const HOLD: f64 = 2.0;
pub const MAX_HOLD: f64 = 600.0;
/// Seconds of a full turn unless you say.
pub const TURN: f64 = 8.0;
pub const MIN_TURN: f64 = 1.0;
/// Most stops, and most views of one stop.
pub const MAX_STOPS: usize = 64;
pub const MAX_LOOKS: usize = 32;
/// How far up and down the head turns, in degrees.
pub const MAX_PITCH_DEG: f64 = 85.0;
/// How soon the head is back once let go while the ride goes on, in
/// seconds (the time constant).
const RETURN: f64 = 0.25;

/// Which line the ride takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Track {
    /// A line of a streamline set, both counted from 1. A line the set no
    /// longer has (another time step) gives way to its longest.
    Line { stream: u32, line: u32 },
    /// The line of vector field `field` through `point`, traced both ways.
    Through { field: String, point: [f64; 3] },
    /// A path of your own ([`crate::route`]), counted from 1; `field` is
    /// the vector field whose magnitude is the speed there (`None`: the
    /// file's first).
    Route {
        route: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
    },
}

/// What kind of line a [`Path`] is made along.
#[derive(Clone, Debug, PartialEq)]
pub enum Along {
    /// A line of the flow, smoothed within the room round it.
    Flow,
    /// A path of your own, taken as it is; `closed` goes round for ever,
    /// and the view looks at `target` all the way instead of ahead.
    Own {
        closed: bool,
        target: Option<[f64; 3]>,
        /// Or the way it looks at [`SAMPLES`] even steps; none: ahead.
        ways: Vec<DVec3>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// From behind the place the ride has come to.
    #[default]
    Behind,
    /// From that place, looking ahead.
    Nose,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Horizon {
    #[default]
    Level,
    /// The view leans into the bends.
    Bank,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pace {
    /// As fast as the flow there, never too slow, stretched to the
    /// seconds.
    #[default]
    Flow,
    Constant,
}

/// What a stop looks at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Glance {
    /// A view kept: the head's turn from the way ahead, in degrees (yaw to
    /// the left, pitch up), held for `seconds`.
    View {
        yaw_deg: f64,
        pitch_deg: f64,
        seconds: f64,
    },
    /// All the way round once in `seconds`, from where the head looks.
    Turn { seconds: f64 },
}

impl Glance {
    pub fn seconds(&self) -> f64 {
        match self {
            Glance::View { seconds, .. } | Glance::Turn { seconds } => *seconds,
        }
    }

    fn problem(&self) -> Option<String> {
        match *self {
            Glance::View {
                yaw_deg,
                pitch_deg,
                seconds,
            } => {
                if !yaw_deg.is_finite() || !(-MAX_PITCH_DEG..=MAX_PITCH_DEG).contains(&pitch_deg) {
                    return Some(format!(
                        "a view turns by any yaw and by a pitch of -{MAX_PITCH_DEG} to {MAX_PITCH_DEG} degrees"
                    ));
                }
                (!(0.0..=MAX_HOLD).contains(&seconds))
                    .then(|| format!("a view is held 0 to {MAX_HOLD} seconds, not {seconds}"))
            }
            Glance::Turn { seconds } => (!(MIN_TURN..=MAX_HOLD).contains(&seconds))
                .then(|| format!("a turn takes {MIN_TURN} to {MAX_HOLD} seconds, not {seconds}")),
        }
    }
}

/// A place the ride stops at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    /// Where, as a share of the line's length (0 its start, 1 its end).
    pub at: f64,
    /// How long it stands when it has no views, in seconds.
    #[serde(default = "hold")]
    pub hold: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Glance>,
    /// Go round the place instead of turning the head.
    #[serde(default, skip_serializing_if = "is_false")]
    pub circle: bool,
}

fn hold() -> f64 {
    HOLD
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A ride (`ride.set`), kept in the session file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ride {
    pub track: Track,
    #[serde(default)]
    pub how: How,
    /// In the order of the way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<Stop>,
    /// What flies in front ([`crate::rider`]).
    #[serde(default)]
    pub object: Rider,
    /// The field the readout gives beside the speed (a vector's
    /// magnitude); `None` chooses by itself ([`Session::ride_field`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// How a ride goes; each value can be your default
/// ([`crate::defaults::Kind::Ride`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct How {
    pub view: View,
    pub horizon: Horizon,
    pub pace: Pace,
    /// Seconds the ride moves; the stops come on top.
    pub seconds: f64,
    pub fov_deg: f64,
    /// How far behind the eye follows, in passage widths.
    pub follow: f64,
    /// Stand at every stop until you go on (the window; a movie always
    /// takes the times).
    pub wait: bool,
    /// What a new stop and a new kept view are held for.
    pub hold: f64,
    /// Show the speed, the distance come and a value of the field there.
    pub readout: bool,
}

impl Default for How {
    fn default() -> Self {
        Self {
            view: View::Behind,
            horizon: Horizon::Level,
            pace: Pace::Flow,
            seconds: SECONDS,
            fov_deg: FOV_DEG,
            follow: FOLLOW,
            wait: false,
            hold: HOLD,
            readout: true,
        }
    }
}

/// The values of [`How`] by name.
pub const KEYS: [&str; 9] = [
    "view", "horizon", "pace", "seconds", "fov_deg", "follow", "wait", "hold", "readout",
];

impl How {
    /// Why a value is out of range, or `None`.
    pub fn problem(&self) -> Option<String> {
        let within = |name: &str, x: f64, lo: f64, hi: f64| {
            (!(lo..=hi).contains(&x)).then(|| format!("{name} {x} is outside {lo} to {hi}"))
        };
        within("seconds", self.seconds, MIN_SECONDS, MAX_SECONDS)
            .or_else(|| within("fov_deg", self.fov_deg, MIN_FOV_DEG, MAX_FOV_DEG))
            .or_else(|| within("follow", self.follow, MIN_FOLLOW, MAX_FOLLOW))
            .or_else(|| within("hold", self.hold, 0.0, MAX_HOLD))
    }
}

impl Ride {
    /// Why the ride is out of range on any mesh, or `None`.
    pub fn problem(&self) -> Option<String> {
        if let Some(p) = self.how.problem().or_else(|| self.object.problem()) {
            return Some(p);
        }
        match &self.track {
            Track::Line { stream, line } if *stream == 0 || *line == 0 => {
                return Some("streamline sets and lines count from 1".into());
            }
            Track::Route { route: 0, .. } => return Some("flight paths count from 1".into()),
            Track::Through { field, point }
                if field.is_empty() || point.iter().any(|x| !x.is_finite()) =>
            {
                return Some(
                    "a line through a point needs a vector field and a finite point".into(),
                );
            }
            _ => {}
        }
        if self.stops.len() > MAX_STOPS {
            return Some(format!("a ride has at most {MAX_STOPS} stops"));
        }
        self.stops.iter().find_map(|s| {
            if !(0.0..=1.0).contains(&s.at) {
                return Some(format!("a stop at {} is not a share of 0 to 1", s.at));
            }
            if !(0.0..=MAX_HOLD).contains(&s.hold) {
                return Some(format!(
                    "a stop is held 0 to {MAX_HOLD} seconds, not {}",
                    s.hold
                ));
            }
            if s.looks.len() > MAX_LOOKS {
                return Some(format!("a stop has at most {MAX_LOOKS} views"));
            }
            s.looks.iter().find_map(Glance::problem)
        })
    }

    /// Put the stops in the order of the way.
    pub fn sort(&mut self) {
        self.stops.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
}

/// An eye's frame at one step of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    eye: DVec3,
    ahead: DVec3,
    /// Screen right, before any bank.
    right: DVec3,
}

/// The way of the ride, ready to fly.
#[derive(Clone, Debug)]
pub struct Path {
    /// The line's length.
    pub length: f64,
    /// The passage width the ride takes its measures from: twice the
    /// median room to the nearest wall.
    pub width: f64,
    /// Whether the flow's speed along the line is known.
    pub timed: bool,
    /// The place itself, step by step.
    place: Vec<DVec3>,
    /// The room to the nearest wall round the traced line there, and the
    /// flow's speed (NaN where a path of your own lies outside the mesh).
    room: Vec<f64>,
    speed: Vec<f64>,
    /// The speed as the pace takes it: the mean where it is not known.
    pace: Vec<f64>,
    /// The way goes round: its end is its start.
    closed: bool,
    /// The room round the place itself.
    clear: Vec<f64>,
    behind: Vec<Pose>,
    nose: Vec<Pose>,
    /// The way's own direction and its right, step by step: how the object
    /// in front lies.
    tangent: Vec<DVec3>,
    right: Vec<DVec3>,
    /// The lean into the bend, in radians, to the right positive.
    bank: Vec<f64>,
    /// How far behind the eye follows, in metres.
    back: f64,
}

/// `x` along `v` at a fractional index.
fn at_f(v: &[f64], x: f64) -> f64 {
    let (i, t) = split(v.len(), x);
    v[i] + (v[(i + 1).min(v.len() - 1)] - v[i]) * t
}

fn at_v(v: &[DVec3], x: f64) -> DVec3 {
    let (i, t) = split(v.len(), x);
    v[i].lerp(v[(i + 1).min(v.len() - 1)], t)
}

fn split(n: usize, x: f64) -> (usize, f64) {
    let x = x.clamp(0.0, (n - 1) as f64);
    let i = (x.floor() as usize).min(n.saturating_sub(2));
    (i, x - i as f64)
}

/// A fractional index of `n` steps, taken round when they are a loop (the
/// last step is the first again).
fn round(n: usize, x: f64, closed: bool) -> f64 {
    let last = (n - 1) as f64;
    if closed && !(0.0..=last).contains(&x) {
        x.rem_euclid(last)
    } else {
        x
    }
}

/// The point at a fractional index, going straight on past the end, or on
/// round a loop.
fn beyond(v: &[DVec3], x: f64, closed: bool) -> DVec3 {
    let x = round(v.len(), x, closed);
    let last = (v.len() - 1) as f64;
    if x <= last {
        return at_v(v, x);
    }
    let k = 8.min(v.len() - 1);
    let end = v[v.len() - 1];
    end + (end - v[v.len() - 1 - k]) / k as f64 * (x - last)
}

/// `v` cut to length `most`.
fn capped(v: DVec3, most: f64) -> DVec3 {
    let n = v.length();
    if n > most && n > 0.0 {
        v * (most / n)
    } else {
        v
    }
}

/// `v` smoothed by a Gaussian of `sigma(i)` steps, on round a loop.
pub(crate) fn smooth<T>(v: &[T], closed: bool, sigma: impl Fn(usize) -> f64) -> Vec<T>
where
    T: Copy + std::ops::Mul<f64, Output = T> + std::ops::Add<Output = T>,
{
    (0..v.len())
        .map(|i| {
            let s = sigma(i);
            let w = (3.0 * s).floor() as usize;
            if s < 0.3 || w == 0 {
                return v[i];
            }
            // The same reach both ways, so an even line stays even.
            let last = v.len() - 1;
            let w = if closed {
                w.min(last / 2)
            } else {
                w.min(i).min(last - i)
            };
            let (mut sum, mut total) = (v[i], 1.0);
            for k in 1..=w {
                let g = (-0.5 * (k as f64 / s).powi(2)).exp();
                let (a, b) = if closed {
                    ((i + last - k) % last, (i + k) % last)
                } else {
                    (i - k, i + k)
                };
                sum = sum + v[a] * g + v[b] * g;
                total += 2.0 * g;
            }
            sum * (1.0 / total)
        })
        .collect()
}

/// The turn about `ahead` that brings `right` level (its angle in
/// radians), and how far `ahead` is from steep: 0 within about 8 degrees
/// of straight up or down, 1 from about 24.
fn to_level(ahead: DVec3, right: DVec3) -> (f64, f64) {
    let level = ahead.cross(DVec3::Z);
    let h = level.length();
    let w = ((h - 0.15) / 0.25).clamp(0.0, 1.0);
    let w = w * w * (3.0 - 2.0 * w);
    if w <= 0.0 {
        return (0.0, 0.0);
    }
    let level = level / h;
    (ahead.dot(right.cross(level)).atan2(right.dot(level)), w)
}

/// `right` made square to `ahead`.
fn squared(right: DVec3, ahead: DVec3) -> DVec3 {
    let r = right - ahead * ahead.dot(right);
    r.try_normalize()
        .unwrap_or_else(|| ahead.any_orthonormal_vector())
}

/// Screen right along the directions `ahead`: carried from step to step by
/// the shortest turn, and drawn level over `soon` steps where the way is
/// not steep. Round a loop it goes twice, so its end meets its start.
fn level_frames(ahead: &[DVec3], soon: f64, closed: bool) -> Vec<DVec3> {
    if closed {
        let twice: Vec<DVec3> = ahead[..ahead.len() - 1]
            .iter()
            .chain(ahead)
            .copied()
            .collect();
        return level_frames(&twice, soon, false).split_off(ahead.len() - 1);
    }
    let mut right = {
        // The first direction that is not steep says what level is.
        let d = ahead
            .iter()
            .copied()
            .find(|d| to_level(*d, d.any_orthonormal_vector()).1 > 0.5)
            .unwrap_or(DVec3::X);
        squared(d.cross(DVec3::Z), ahead[0])
    };
    let (turn, w) = to_level(ahead[0], right);
    right = DQuat::from_axis_angle(ahead[0], turn * w) * right;
    let mut out = Vec::with_capacity(ahead.len());
    out.push(right);
    let step = 1.0 - (-1.0 / soon.max(1e-6)).exp();
    for i in 1..ahead.len() {
        right = squared(
            DQuat::from_rotation_arc(ahead[i - 1], ahead[i]) * right,
            ahead[i],
        );
        let (turn, w) = to_level(ahead[i], right);
        right = DQuat::from_axis_angle(ahead[i], turn * w * step) * right;
        out.push(right);
    }
    out
}

impl Path {
    /// The way along the line `points` (upstream first) with the flow's
    /// `speed` at each (empty: not known). `room` gives the distance of a
    /// point to the nearest wall (infinite without walls), `span` is the
    /// size of the mesh and `follow` how far behind the eye goes, in
    /// passage widths. `None` for a line of no length.
    pub fn new(
        kind: Along,
        points: &[[f64; 3]],
        speed: &[f64],
        room: &(dyn Fn([f64; 3]) -> f64 + Sync),
        span: f64,
        follow: f64,
    ) -> Option<Path> {
        let raw: Vec<DVec3> = points.iter().map(|p| DVec3::from(*p)).collect();
        if raw.iter().any(|p| !p.is_finite()) {
            return None;
        }
        let mut along = Vec::with_capacity(raw.len());
        let mut length = 0.0;
        for (i, p) in raw.iter().enumerate() {
            if i > 0 {
                length += p.distance(raw[i - 1]);
            }
            along.push(length);
        }
        if raw.len() < 2 || length.is_nan() || length <= span * 1e-6 {
            return None;
        }
        let (own, closed, target, ways) = match kind {
            Along::Flow => (false, false, None, Vec::new()),
            Along::Own {
                closed,
                target,
                ways,
            } => (true, closed, target.map(DVec3::from), ways),
        };
        let ways = (ways.len() == SAMPLES).then_some(ways);
        let known = |v: &f64| v.is_finite();
        let timed = speed.len() == raw.len()
            && if own {
                speed.iter().any(known)
            } else {
                speed.iter().all(known)
            };
        let n = SAMPLES;
        let ds = length / (n - 1) as f64;
        let mut line = Vec::with_capacity(n);
        let mut flow = Vec::with_capacity(n);
        let mut j = 0;
        for i in 0..n {
            let s = ds * i as f64;
            while j + 2 < along.len() && along[j + 1] < s {
                j += 1;
            }
            let d = along[j + 1] - along[j];
            let t = if d > 0.0 {
                ((s - along[j]) / d).clamp(0.0, 1.0)
            } else {
                0.0
            };
            line.push(raw[j].lerp(raw[j + 1], t));
            flow.push(if timed {
                speed[j] + (speed[j + 1] - speed[j]) * t
            } else {
                1.0
            });
        }
        let pace = {
            let told = || flow.iter().copied().filter(|v| v.is_finite());
            let mean = told().sum::<f64>() / told().count().max(1) as f64;
            flow.iter()
                .map(|v| if v.is_finite() { *v } else { mean })
                .collect()
        };
        let around = |v: &[DVec3]| -> Vec<f64> {
            murmel_mesh::par::map(v.len(), 128, |r| {
                r.map(|i| room(v[i].into())).collect::<Vec<_>>()
            })
            .concat()
        };
        let space = around(&line);
        let mut sorted: Vec<f64> = space.iter().copied().filter(|r| r.is_finite()).collect();
        sorted.sort_by(f64::total_cmp);
        let width = match sorted.get(sorted.len() / 2) {
            Some(r) => 2.0 * r,
            None => 0.1 * span,
        }
        // A path of your own may fly in the open, far from every wall.
        .clamp(1e-3 * length, if own { 0.15 } else { 0.5 } * length);
        // Without walls nothing holds the smoothing back but the width.
        let space: Vec<f64> = space.iter().map(|r| r.min(width)).collect();

        // The way: smoothed over part of the width, less towards the ends.
        let w = width / ds;
        let soft = |most: f64| {
            move |i: usize| {
                if closed {
                    most
                } else {
                    most.min(i.min(n - 1 - i) as f64 / 3.0)
                }
            }
        };
        let on = |v: &[DVec3], x: f64| at_v(v, round(n, x, closed));
        let hold = |v: Vec<DVec3>, share: f64| -> Vec<DVec3> {
            v.iter()
                .enumerate()
                .map(|(i, p)| line[i] + capped(*p - line[i], share * space[i]))
                .collect()
        };
        let place = if own {
            line.clone()
        } else {
            let once = hold(smooth(&line, false, soft(0.5 * w)), SMOOTH_REACH);
            hold(smooth(&once, false, soft(0.12 * w)), SMOOTH_REACH)
        };

        let clear = around(&place).iter().map(|r| r.min(width)).collect();

        let h = (0.1 * w).max(1.0);
        let tangent: Vec<DVec3> = (0..n)
            .map(|i| {
                let x = i as f64;
                (on(&place, x + h) - on(&place, x - h))
                    .try_normalize()
                    .unwrap_or(DVec3::X)
            })
            .collect();
        let right = level_frames(&tangent, 0.5 * w, closed);
        let up: Vec<DVec3> = (0..n).map(|i| right[i].cross(tangent[i])).collect();

        // The lean into the bends: the curve's part across the way.
        let bank: Vec<f64> = (0..n)
            .map(|i| {
                let x = i as f64;
                let (a, b) = if closed {
                    (x - h, x + h)
                } else {
                    ((x - h).max(0.0), (x + h).min((n - 1) as f64))
                };
                let bend = (on(&tangent, b) - on(&tangent, a)) / ((b - a) * ds);
                let most = MAX_BANK_DEG.to_radians();
                (1.2 * width * bend.dot(right[i])).atan().clamp(-most, most)
            })
            .collect();
        let bank = smooth(&bank, closed, soft(0.3 * w));

        // The eye starts at the first point of an open path of yours, so
        // little of it is lost to the way the eye keeps behind.
        let most = if own && !closed { 0.1 } else { 0.25 };
        let back = (follow * width).min(most * length);
        let lift = |x: f64| -> DVec3 {
            on(&up, x)
                * (0.1 * width).min((REACH - SMOOTH_REACH) * at_f(&space, round(n, x, closed)))
        };
        let look = |eye: &dyn Fn(f64) -> DVec3, aim: &dyn Fn(f64) -> DVec3| -> Vec<Pose> {
            let mut last = tangent[0];
            let ahead: Vec<DVec3> = (0..n)
                .map(|i| {
                    let x = i as f64;
                    let d = aim(x) - eye(x);
                    // A line wound tighter than the distance kept says
                    // nothing about where to look.
                    if d.length() > 0.1 * back.min(0.5 * width) {
                        last = d.normalize_or(last);
                    }
                    last
                })
                .collect();
            let ahead: Vec<DVec3> = smooth(&ahead, closed, soft(0.1 * w))
                .iter()
                .zip(&ahead)
                .map(|(d, was)| d.try_normalize().unwrap_or(*was))
                .collect();
            let right = level_frames(&ahead, 0.5 * w, closed);
            (0..n)
                .map(|i| Pose {
                    eye: eye(i as f64),
                    ahead: ahead[i],
                    right: right[i],
                })
                .collect()
        };
        let b = back / ds;
        let half = 0.5 * w;
        let from = |x: f64| if closed { x - b } else { (x - b).max(0.0) };
        // The way you looked from where the eye is, as seen from there.
        let flown = |eye: DVec3, x: f64| ways.as_ref().map(|w| eye + on(w, x) * length);
        let behind = look(&|x| on(&place, from(x)) + lift(from(x)), &|x| {
            let eye = on(&place, from(x)) + lift(from(x));
            target.or_else(|| flown(eye, from(x))).unwrap_or_else(|| {
                at_v(&place, x).lerp(beyond(&place, x + half, closed), 0.35) + lift(x) * 0.45
            })
        });
        let nose = look(&|x| at_v(&place, x), &|x| {
            target
                .or_else(|| flown(at_v(&place, x), x))
                .unwrap_or_else(|| beyond(&place, x + half, closed))
        });
        Some(Path {
            length,
            width,
            timed,
            room: space,
            speed: flow,
            pace,
            closed,
            clear,
            place,
            behind,
            nose,
            tangent,
            right,
            bank,
            back,
        })
    }

    /// The first place of the ride, as a share: the eye needs its room
    /// behind, but on a loop.
    pub fn first(&self) -> f64 {
        if self.closed {
            0.0
        } else {
            self.back / self.length
        }
    }

    fn index(&self, share: f64) -> f64 {
        share.clamp(0.0, 1.0) * (SAMPLES - 1) as f64
    }

    /// The place at `share` of the line.
    pub fn place(&self, share: f64) -> [f64; 3] {
        at_v(&self.place, self.index(share)).into()
    }

    /// The flow's speed there, when it is known.
    pub fn speed(&self, share: f64) -> Option<f64> {
        self.timed
            .then(|| at_f(&self.speed, self.index(share)))
            .filter(|v| v.is_finite())
    }

    /// The room to the nearest wall there, at most the passage width.
    pub fn room(&self, share: f64) -> f64 {
        at_f(&self.room, self.index(share))
    }

    /// The room round the place itself, at most the passage width.
    pub fn clear(&self, share: f64) -> f64 {
        at_f(&self.clear, self.index(share))
    }

    /// The place at `share` and how the object lies there: its nose along
    /// the way, its left and its top, leaning into the bends.
    pub fn object(&self, share: f64) -> (DVec3, [DVec3; 3]) {
        let x = self.index(share);
        let ahead = at_v(&self.tangent, x).normalize_or(DVec3::X);
        let right = squared(at_v(&self.right, x), ahead);
        let right = DQuat::from_axis_angle(ahead, at_f(&self.bank, x)) * right;
        (at_v(&self.place, x), [ahead, -right, right.cross(ahead)])
    }

    fn poses(&self, view: View) -> &[Pose] {
        match view {
            View::Behind => &self.behind,
            View::Nose => &self.nose,
        }
    }

    /// The frame at a fractional index: eye, ahead, right (leaning with
    /// the bank when asked).
    fn pose(&self, x: f64, how: &How) -> Pose {
        let v = self.poses(how.view);
        let (i, t) = split(v.len(), x);
        let (a, b) = (v[i], v[(i + 1).min(v.len() - 1)]);
        let ahead = a.ahead.lerp(b.ahead, t).normalize_or(a.ahead);
        let mut right = squared(a.right.lerp(b.right, t), ahead);
        if how.horizon == Horizon::Bank {
            right = DQuat::from_axis_angle(ahead, at_f(&self.bank, x)) * right;
        }
        Pose {
            eye: a.eye.lerp(b.eye, t),
            ahead,
            right,
        }
    }

    /// The camera at `share` of the line, the head turned by `turn` (yaw
    /// to the left and pitch up, in degrees), or the eye going round the
    /// place by as much (`circle`).
    pub fn camera(&self, share: f64, how: &How, turn: [f64; 2], circle: bool) -> Camera {
        let x = self.index(share);
        let mut p = self.pose(x, how);
        let away = turn[0].abs().max(turn[1].abs());
        if away > 1e-9 {
            let up = p.right.cross(p.ahead);
            let yaw = DQuat::from_axis_angle(up, turn[0].to_radians());
            let side = yaw * p.right;
            let q = DQuat::from_axis_angle(side, turn[1].to_radians()) * yaw;
            if circle && how.view == View::Behind {
                p.eye = self.ring(x, p.eye, q);
            }
            p.ahead = q * p.ahead;
            p.right = squared(side, p.ahead);
            if how.horizon == Horizon::Level {
                // The horizon stays level when the head turns on a slope.
                let (turn, w) = to_level(p.ahead, p.right);
                let much = (away / 30.0).min(1.0);
                p.right = DQuat::from_axis_angle(p.ahead, turn * w * much) * p.right;
            }
        }
        let distance = self.back.max(0.25 * self.width);
        let mut c = Camera {
            target: (p.eye + p.ahead * distance).into(),
            distance,
            projection: Projection::Perspective,
            fov_deg: how.fov_deg,
            snapped: false,
            ..Camera::default()
        };
        c.set_frame_from(p.right, -p.ahead);
        c
    }

    /// Where the eye at `eye` goes when it is turned round the place at
    /// index `x` by `q`. The eye comes nearer along the way first, until
    /// the turn moves it aside by no more than the room on that part of
    /// the way: so it stays off the walls, also round a bend.
    fn ring(&self, x: f64, eye: DVec3, q: DQuat) -> DVec3 {
        let b = self.back / self.length * (SAMPLES - 1) as f64;
        let last = SAMPLES - 1;
        let start = if self.closed { x - b } else { (x - b).max(0.0) };
        let on = |x: f64| at_v(&self.place, round(SAMPLES, x, self.closed));
        let least = (start.floor() as isize..=x.ceil() as isize)
            .map(|i| {
                let i = if self.closed {
                    i.rem_euclid(last as isize)
                } else {
                    i.min(last as isize)
                };
                self.clear[i as usize]
            })
            .fold(f64::INFINITY, f64::min);
        let free = 0.8 * least;
        let pivot = at_v(&self.place, x);
        let aside = 2.0 * (0.5 * q.angle_between(DQuat::IDENTITY)).sin();
        let most = if aside > 1e-9 {
            free / aside
        } else {
            f64::INFINITY
        };
        // Along the way towards the place, as near as it takes.
        let mut from = on(start);
        if from.distance(pivot) > most {
            let (mut near, mut far) = (0.0, b);
            for _ in 0..40 {
                let mid = 0.5 * (near + far);
                if on(x - mid).distance(pivot) > most {
                    far = mid;
                } else {
                    near = mid;
                }
            }
            from = on(x - near);
        }
        // The lift goes as the eye moves aside.
        let lift = eye - on(start);
        let moved = aside * from.distance(pivot);
        let lift = capped(lift, (0.95 * least - moved).max(0.0));
        pivot + q * (from - pivot) + lift
    }

    /// The angle between the frames of steps `i` and `i + 1`, in degrees.
    fn turn_between(&self, i: usize, how: &How) -> f64 {
        let frame = |i: usize| {
            let p = self.pose(i as f64, how);
            DQuat::from_mat3(&glam::DMat3::from_cols(
                p.right,
                p.right.cross(p.ahead),
                -p.ahead,
            ))
        };
        frame(i).angle_between(frame(i + 1)).to_degrees()
    }
}

/// One leg of a stop: the head from one turn to another.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leg {
    from: [f64; 2],
    to: [f64; 2],
    seconds: f64,
}

/// Yaw within -180 to 180.
fn wrapped(yaw: f64) -> f64 {
    let y = (yaw + 180.0).rem_euclid(360.0) - 180.0;
    if y == -180.0 { 180.0 } else { y }
}

/// Seconds the head takes from one turn to another: at most
/// [`TURN_LIMIT_DEG`] a second at its fastest (smoothstep peaks at 1.5
/// times its mean).
fn glide(from: [f64; 2], to: [f64; 2]) -> f64 {
    let a = (to[0] - from[0]).hypot(to[1] - from[1]);
    if a < 1e-9 {
        0.0
    } else {
        (1.5 * a / TURN_LIMIT_DEG).max(0.6)
    }
}

fn legs(stop: &Stop) -> (Vec<Leg>, f64) {
    let mut out = Vec::new();
    let mut at = [0.0, 0.0];
    let mut push = |from: [f64; 2], to: [f64; 2], seconds: f64| {
        if seconds > 0.0 {
            out.push(Leg { from, to, seconds });
        }
    };
    if stop.looks.is_empty() {
        push(at, at, stop.hold);
    }
    for g in &stop.looks {
        match *g {
            Glance::View {
                yaw_deg,
                pitch_deg,
                seconds,
            } => {
                // The short way round.
                let to = [at[0] + wrapped(yaw_deg - at[0]), pitch_deg];
                push(at, to, glide(at, to));
                push(to, to, seconds);
                at = [wrapped(to[0]), to[1]];
            }
            Glance::Turn { seconds } => push(at, [at[0] + 360.0, at[1]], seconds),
        }
    }
    let looked = out.iter().map(|l| l.seconds).sum();
    if at != [0.0, 0.0] {
        out.push(Leg {
            from: at,
            to: [0.0, 0.0],
            seconds: glide(at, [0.0, 0.0]),
        });
    }
    (out, looked)
}

/// Seconds from a stop's begin until its view `k` (from 0) is turned to.
pub fn view_after(stop: &Stop, k: usize) -> f64 {
    let Some(g) = stop.looks.get(k) else {
        return 0.0;
    };
    let until = Stop {
        looks: stop.looks[..=k].to_vec(),
        ..stop.clone()
    };
    legs(&until).1 - g.seconds()
}

/// A knot of the timeline: when, where, how fast.
#[derive(Clone, Copy, Debug)]
struct Knot {
    t: f64,
    s: f64,
    u: f64,
}

/// A stop on the timeline.
#[derive(Clone, Debug)]
struct Halt {
    /// The stop's number in the ride, from 0.
    stop: usize,
    share: f64,
    from: f64,
    /// When the last view ends and the head turns back.
    looked: f64,
    to: f64,
    legs: Vec<Leg>,
    circle: bool,
}

/// When the ride is where: the whole ride with its stops, in seconds.
#[derive(Clone, Debug)]
pub struct Timeline {
    knots: Vec<Knot>,
    halts: Vec<Halt>,
    /// Seconds of the whole ride, stops included.
    pub total: f64,
    /// Seconds it moves (more than asked for when the bends hold it back).
    pub moving: f64,
}

/// Where the ride is at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The share of the line's length come.
    pub share: f64,
    /// The stop it stands at, from 0.
    pub stop: Option<usize>,
    /// The stop's turn of the head, in degrees.
    pub turn: [f64; 2],
    pub circle: bool,
}

impl Timeline {
    pub fn new(path: &Path, ride: &Ride) -> Timeline {
        let how = &ride.how;
        let n = SAMPLES;
        let ds = 1.0 / (n - 1) as f64;
        let first = path.first();
        // The pace wanted, as a shape: speed with a floor.
        let mean = path.pace.iter().sum::<f64>() / n as f64;
        let shape: Vec<f64> = match how.pace {
            Pace::Flow if path.timed && mean > 0.0 => {
                path.pace.iter().map(|v| (v / mean).max(FLOOR)).collect()
            }
            _ => vec![1.0; n],
        };
        // The fastest the bends allow, in shares a second.
        let turns: Vec<f64> = (0..n - 1).map(|i| path.turn_between(i, how)).collect();
        let limit: Vec<f64> = (0..n)
            .map(|i| {
                let a = turns[i.min(n - 2)].max(turns[i.saturating_sub(1)]);
                if a > 1e-9 {
                    TURN_LIMIT_DEG * ds / a
                } else {
                    f64::INFINITY
                }
            })
            .collect();
        // Where it stands still: the ends and the stops.
        let mut still: Vec<(f64, Vec<usize>)> = vec![(first, vec![])];
        let mut order: Vec<usize> = (0..ride.stops.len()).collect();
        order.sort_by(|a, b| ride.stops[*a].at.total_cmp(&ride.stops[*b].at));
        for k in order {
            let at = ride.stops[k].at.clamp(first, 1.0);
            match still.last_mut() {
                Some((x, ks)) if at - *x < 1e-6 => ks.push(k),
                _ => still.push((at, vec![k])),
            }
        }
        match still.last() {
            Some((x, _)) if 1.0 - *x < 1e-6 => {}
            _ => still.push((1.0, vec![])),
        }
        // Eased over most of a passage width.
        let ease = (0.9 * path.width / path.length).min(0.1);
        let mut places: Vec<f64> = (0..n)
            .map(|i| i as f64 * ds)
            .filter(|s| *s > first && still.iter().all(|(x, _)| (x - s).abs() > 1e-9))
            .collect();
        for (i, (x, _)) in still.iter().enumerate() {
            places.push(*x);
            if let Some((y, _)) = still.get(i + 1) {
                // Two stops within one step still have a way between them.
                places.push(0.5 * (x + y));
            }
        }
        places.sort_by(f64::total_cmp);
        places.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        let near = |s: f64| {
            still
                .iter()
                .map(|(x, _)| (x - s).abs())
                .fold(f64::INFINITY, f64::min)
        };
        let dist: Vec<f64> = places.iter().map(|s| near(*s)).collect();
        let speeds = |k: f64| -> Vec<f64> {
            // Never above the limit, and even: the least within a reach,
            // then the mean over the same reach.
            let raw: Vec<f64> = shape
                .iter()
                .zip(&limit)
                .map(|(v, l)| (k * v).min(*l))
                .collect();
            let reach = ((0.25 * path.width / path.length / ds) as usize).clamp(2, n / 20);
            let low = windowed(&raw, reach, f64::INFINITY, f64::min, |x, _| x);
            let even = windowed(&low, reach, 0.0, |a, b| a + b, |x, m| x / m as f64);
            places
                .iter()
                .zip(&dist)
                .map(|(s, d)| at_f(&even, s / ds) * (d / ease).min(1.0).sqrt())
                .collect()
        };
        let time = |u: &[f64]| -> f64 {
            places
                .windows(2)
                .zip(u.windows(2))
                .map(|(s, u)| 2.0 * (s[1] - s[0]) / (u[0] + u[1]).max(1e-12))
                .sum()
        };
        // The stretch that takes the seconds asked for; where the bends
        // hold it back too much, it takes longer instead of racing on the
        // straights (at most twice as fast as without the bends).
        let plain = (1.0 - first) / how.seconds;
        let (mut lo, mut hi) = (0.05 * plain, 4.0 * plain);
        if time(&speeds(hi)) < how.seconds {
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if time(&speeds(mid)) > how.seconds {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
        }
        let u = speeds(hi);
        let mut knots = Vec::with_capacity(places.len());
        let mut halts = Vec::new();
        let mut t = 0.0;
        for (i, &s) in places.iter().enumerate() {
            if i > 0 {
                t += 2.0 * (s - places[i - 1]) / (u[i - 1] + u[i]).max(1e-12);
            }
            knots.push(Knot { t, s, u: u[i] });
            let Some((_, ks)) = still.iter().find(|(x, _)| *x == s) else {
                continue;
            };
            for &k in ks {
                let (legs, looked) = legs(&ride.stops[k]);
                let long: f64 = legs.iter().map(|l| l.seconds).sum();
                halts.push(Halt {
                    stop: k,
                    share: s,
                    from: t,
                    looked: t + looked,
                    to: t + long,
                    legs,
                    circle: ride.stops[k].circle,
                });
                t += long;
                knots.push(Knot { t, s, u: u[i] });
            }
        }
        let stood: f64 = halts.iter().map(|h| h.to - h.from).sum();
        Timeline {
            knots,
            halts,
            total: t,
            moving: t - stood,
        }
    }

    /// Where the ride is `t` seconds after its start.
    pub fn at(&self, t: f64) -> Moment {
        let t = t.clamp(0.0, self.total);
        if let Some(h) = self.halts.iter().find(|h| t >= h.from && t < h.to) {
            let mut left = t - h.from;
            let mut turn = [0.0, 0.0];
            for l in &h.legs {
                if left < l.seconds {
                    let x = left / l.seconds;
                    let x = x * x * (3.0 - 2.0 * x);
                    turn = [
                        l.from[0] + (l.to[0] - l.from[0]) * x,
                        l.from[1] + (l.to[1] - l.from[1]) * x,
                    ];
                    break;
                }
                left -= l.seconds;
            }
            return Moment {
                share: h.share,
                stop: Some(h.stop),
                turn: [wrapped(turn[0]), turn[1]],
                circle: h.circle,
            };
        }
        let i = self.knots.partition_point(|k| k.t <= t);
        let share = match (i.checked_sub(1).map(|j| self.knots[j]), self.knots.get(i)) {
            (Some(a), Some(b)) => {
                // Even acceleration between two knots.
                let (d, x) = (b.t - a.t, t - a.t);
                a.s + a.u * x + 0.5 * (b.u - a.u) / d.max(1e-12) * x * x
            }
            (Some(a), None) => a.s,
            (None, Some(b)) => b.s,
            (None, None) => 0.0,
        };
        Moment {
            share,
            stop: None,
            turn: [0.0, 0.0],
            circle: false,
        }
    }

    /// When the ride first comes to `share` of the line.
    pub fn when(&self, share: f64) -> f64 {
        let i = self.knots.partition_point(|k| k.s < share);
        match (i.checked_sub(1).map(|j| self.knots[j]), self.knots.get(i)) {
            // Exactly there: a stop's own begin, not a rounding before it.
            (_, Some(b)) if b.s == share => b.t,
            (Some(a), Some(b)) => {
                let (d, s) = (b.t - a.t, share - a.s);
                // s = u x + ½ g x², its root that starts at 0.
                let g = (b.u - a.u) / d.max(1e-12);
                let x = 2.0 * s / (a.u + (a.u * a.u + 2.0 * g * s).max(0.0).sqrt()).max(1e-12);
                a.t + x.min(d)
            }
            (Some(_), None) => self.total,
            (None, _) => 0.0,
        }
    }

    /// When stop `k` (from 0) begins.
    pub fn stop_from(&self, k: usize) -> Option<f64> {
        self.halts.iter().find(|h| h.stop == k).map(|h| h.from)
    }

    /// How long stop `k` stands.
    pub fn stop_seconds(&self, k: usize) -> Option<f64> {
        self.halts
            .iter()
            .find(|h| h.stop == k)
            .map(|h| h.to - h.from)
    }

    /// The first moment after `from`, up to `to`, at which a ride that
    /// waits at its stops stands: a stop's last view has been held.
    fn waits(&self, from: f64, to: f64) -> Option<f64> {
        self.halts
            .iter()
            .map(|h| h.looked)
            .find(|w| from < *w && *w <= to)
    }

    /// The begin of the stop before or after time `t`; the ends count.
    pub fn neighbour(&self, t: f64, after: bool) -> f64 {
        let froms = self.halts.iter().map(|h| h.from);
        if after {
            froms.filter(|x| *x > t + 1e-6).fold(self.total, f64::min)
        } else {
            froms.filter(|x| *x < t - 0.5).fold(0.0, f64::max)
        }
    }
}

/// `v` folded over `reach` steps each way.
fn windowed(
    v: &[f64],
    reach: usize,
    start: f64,
    fold: impl Fn(f64, f64) -> f64,
    end: impl Fn(f64, usize) -> f64,
) -> Vec<f64> {
    (0..v.len())
        .map(|i| {
            let w = &v[i.saturating_sub(reach)..(i + reach + 1).min(v.len())];
            end(w.iter().copied().fold(start, &fold), w.len())
        })
        .collect()
}

/// A ride under way: where it is and where the head is turned. The window
/// moves it on frame by frame (`ride.go`); a movie takes its own frames.
#[derive(Clone, Debug, PartialEq)]
pub struct Riding {
    /// Seconds since the start, stops included.
    pub time: f64,
    pub playing: bool,
    /// Your turn of the head on top of the stop's, in degrees.
    pub turn: [f64; 2],
    /// Whether you hold the head there now (a drag); let go, it turns
    /// back while the ride goes on.
    pub held: bool,
    /// The camera the ride took the place of.
    pub before: Camera,
}

impl Riding {
    /// Where the head looks now: the stop's turn and yours.
    pub fn looks(&self, m: &Moment) -> [f64; 2] {
        [
            wrapped(m.turn[0] + self.turn[0]),
            (m.turn[1] + self.turn[1]).clamp(-MAX_PITCH_DEG, MAX_PITCH_DEG),
        ]
    }

    /// The camera now.
    pub fn camera(&self, path: &Path, line: &Timeline, how: &How) -> Camera {
        let m = line.at(self.time);
        path.camera(m.share, how, self.looks(&m), m.circle)
    }

    /// Go on by `dt` seconds. At the end, or at a stop of a ride that
    /// waits there, it stands.
    pub fn go_on(&mut self, dt: f64, line: &Timeline, how: &How) {
        let to = (self.time + dt).clamp(0.0, line.total);
        if how.wait
            && dt > 0.0
            && let Some(w) = line.waits(self.time, to)
        {
            self.time = w;
            self.playing = false;
            return;
        }
        self.time = to;
        if dt > 0.0 && self.time >= line.total {
            self.playing = false;
        }
        if !self.held {
            let f = (-dt.abs() / RETURN).exp();
            self.turn = [wrapped(self.turn[0]) * f, self.turn[1] * f];
            if self.turn[0].hypot(self.turn[1]) < 0.05 {
                self.turn = [0.0, 0.0];
            }
        }
    }
}

/// How the streamlines are drawn while the ride goes on: the line ridden
/// is left out (it would run through the middle of the view), and tubes
/// are thin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RideDraw {
    /// The set and the line left out, both from 0.
    pub hidden: Option<(usize, usize)>,
    /// The thickest a tube is drawn.
    pub radius: f64,
}

/// What a way was made from.
#[derive(Clone, Debug)]
enum Source {
    Trace(Arc<Traced>),
    Fields(Arc<FieldSet>),
    /// A path of your own as it was, on this mesh with these results.
    Own {
        points: Vec<[f64; 3]>,
        closed: bool,
        shape: Option<crate::route::Shape>,
        target: Option<[f64; 3]>,
        /// The ways to look, when it is flown as recorded.
        aims: Vec<[f64; 3]>,
        mesh: Arc<Mesh>,
        fields: Arc<FieldSet>,
    },
}

impl Source {
    fn same(&self, o: &Source) -> bool {
        match (self, o) {
            (Source::Trace(a), Source::Trace(b)) => Arc::ptr_eq(a, b),
            (Source::Fields(a), Source::Fields(b)) => Arc::ptr_eq(a, b),
            (
                Source::Own {
                    points,
                    closed,
                    shape,
                    target,
                    aims,
                    mesh,
                    fields,
                },
                Source::Own {
                    points: p,
                    closed: c,
                    shape: s,
                    target: t,
                    aims: a,
                    mesh: m,
                    fields: f,
                },
            ) => {
                (closed, shape, target) == (c, s, t)
                    && Arc::ptr_eq(mesh, m)
                    && Arc::ptr_eq(fields, f)
                    && points == p
                    && aims == a
            }
            _ => false,
        }
    }
}

/// The way of the ride set and its timeline, made when the ride, the
/// line or the result changes ([`Session::ride_way`]).
#[derive(Clone, Debug)]
pub struct Way {
    ride: Ride,
    source: Source,
    pub path: Arc<Path>,
    pub timeline: Arc<Timeline>,
    /// The set and the line of it that is ridden, both from 0.
    pub line: Option<(usize, usize)>,
    /// What was traced, and which of its lines is ridden.
    traced: (Arc<Traced>, usize),
}

/// What the readout says at one place of the ride.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The flow's speed and its unit, when it is known.
    pub speed: Option<(f64, Option<String>)>,
    /// The distance come from the start of the line, in the mesh's unit.
    pub distance: f64,
    /// The field's title, its value and its unit.
    pub value: Option<(String, f64, Option<String>)>,
}

/// The readout's field along the whole way, made when the way, the
/// results or the field change.
#[derive(Clone, Debug)]
pub(crate) struct Profile {
    path: Arc<Path>,
    fields: Arc<FieldSet>,
    field: Option<FieldChoice>,
    /// At the samples of the path; empty when not known.
    values: Vec<f64>,
}

/// `values` at the points of a line, at [`SAMPLES`] places spread evenly
/// over its length; not a number where one is missing.
fn spread(points: &[[f64; 3]], values: &[f64]) -> Vec<f64> {
    if values.len() != points.len() || points.len() < 2 {
        return Vec::new();
    }
    let mut along = vec![0.0];
    let mut length = 0.0;
    for w in points.windows(2) {
        length += DVec3::from(w[0]).distance(DVec3::from(w[1]));
        along.push(length);
    }
    let mut j = 0;
    (0..SAMPLES)
        .map(|i| {
            let s = length * i as f64 / (SAMPLES - 1) as f64;
            while j + 2 < along.len() && along[j + 1] < s {
                j += 1;
            }
            let d = along[j + 1] - along[j];
            let t = if d > 0.0 { (s - along[j]) / d } else { 0.0 };
            values[j] + (values[j + 1] - values[j]) * t.clamp(0.0, 1.0)
        })
        .collect()
}

/// The walls of the open mesh in a search tree, for the room round the
/// line.
#[derive(Clone)]
pub struct Walls {
    mesh: Arc<Mesh>,
    tree: Option<Arc<WallTree>>,
}

impl std::fmt::Debug for Walls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Walls")
            .field("tree", &self.tree.is_some())
            .finish()
    }
}

impl Walls {
    /// Every boundary patch but the inlets and outlets: the view passes
    /// those, and nothing else.
    fn of(mesh: &Arc<Mesh>, domain: &Mesh) -> Walls {
        let names: Vec<String> = domain
            .patches
            .iter()
            .filter(|p| !matches!(p.role, PatchRole::Inlet | PatchRole::Outlet))
            .map(|p| p.name.clone())
            .collect();
        Walls {
            mesh: mesh.clone(),
            tree: WallTree::new(domain, &names).map(Arc::new),
        }
    }

    /// The distance of `p` to the nearest wall; infinite without walls.
    pub(crate) fn distance(&self, p: [f64; 3]) -> f64 {
        self.tree.as_ref().map_or(f64::INFINITY, |t| t.distance(p))
    }
}

/// A mesh of no cells and no results, always the same one: what a path of
/// your own is flown through while no mesh is open.
fn nothing() -> (Arc<Mesh>, Arc<FieldSet>) {
    static NOTHING: OnceLock<(Arc<Mesh>, Arc<FieldSet>)> = OnceLock::new();
    NOTHING.get_or_init(Default::default).clone()
}

/// The index of the longest line.
pub fn longest(lines: &[crate::stream::Line]) -> Option<usize> {
    let length = |l: &crate::stream::Line| -> f64 {
        l.points
            .windows(2)
            .map(|w| DVec3::from(w[0]).distance(DVec3::from(w[1])))
            .sum()
    };
    let all: Vec<f64> = lines.iter().map(length).collect();
    (0..all.len()).max_by(|a, b| all[*a].total_cmp(&all[*b]).then(b.cmp(a)))
}

impl Session {
    /// The walls of the open mesh, made once.
    pub(crate) fn walls(&mut self) -> Option<Walls> {
        let m = self.mesh.as_ref()?;
        if self
            .ride_walls
            .as_ref()
            .is_none_or(|w| !Arc::ptr_eq(&w.mesh, &m.mesh))
        {
            self.ride_walls = Some(Walls::of(&m.mesh, m.domain()));
        }
        self.ride_walls.clone()
    }

    /// The way of the ride set, made when something it depends on
    /// changed; why there is none otherwise.
    pub fn ride_way(&mut self) -> Result<Way, String> {
        let Some(ride) = self.display.ride.clone() else {
            return Err("no ride is set (ride.set)".into());
        };
        // A path of your own needs no mesh: without one it leads round the
        // geometries that show.
        let own = matches!(ride.track, Track::Route { .. });
        let m = match &self.mesh {
            Some(m) => Some(m),
            None if own && self.has_scene() => None,
            None => return Err("no mesh is open".into()),
        };
        let (mesh, fields) = m.map_or_else(nothing, |m| (m.mesh.clone(), m.fields.clone()));
        let source = match &ride.track {
            Track::Line { stream, .. } => {
                let k = *stream as usize - 1;
                let Some(set) = self.display.streams.get(k) else {
                    return Err(format!(
                        "no streamline set {stream}; there are {}",
                        self.display.streams.len()
                    ));
                };
                let traced = self
                    .display
                    .stream_traces
                    .as_ref()
                    .and_then(|t| t.0.get(k).cloned().flatten())
                    .filter(|t| t.fits(set));
                Source::Trace(traced.ok_or_else(|| {
                    format!("streamline set {stream} is not traced (switched off, or still being traced)")
                })?)
            }
            Track::Through { .. } => Source::Fields(fields.clone()),
            Track::Route { route, .. } => {
                let Some(r) = self.display.routes.get(*route as usize - 1) else {
                    return Err(format!(
                        "no flight path {route}; there are {}",
                        self.display.routes.len()
                    ));
                };
                Source::Own {
                    points: r.points.clone(),
                    closed: r.loops(),
                    shape: r.shape,
                    target: r.target(),
                    aims: match r.look {
                        crate::route::Look::Flown => r.aims.clone(),
                        _ => Vec::new(),
                    },
                    mesh: mesh.clone(),
                    fields: fields.clone(),
                }
            }
        };
        let kept = self.ride_kept.as_ref().filter(|w| {
            w.source.same(&source)
                && w.ride.track == ride.track
                && w.ride.how.follow == ride.how.follow
        });
        let (path, line, traced) = match kept {
            Some(w) if w.ride == ride => return Ok(w.clone()),
            Some(w) => (w.path.clone(), w.line, w.traced.clone()),
            None => {
                let mut kind = Along::Flow;
                let (points, speed, line, traced) = match (&source, &ride.track) {
                    (Source::Trace(t), Track::Line { stream, line }) => {
                        let n = *line as usize - 1;
                        let n = if n < t.lines.len() {
                            n
                        } else {
                            longest(&t.lines).ok_or("the streamline set has no line")?
                        };
                        let speed = crate::stream::speeds(&mesh, &fields, t, n);
                        (
                            t.lines[n].points.clone(),
                            speed,
                            Some((*stream as usize - 1, n)),
                            (t.clone(), n),
                        )
                    }
                    (_, Track::Through { field, point }) => {
                        if m.is_some_and(|m| m.overview.is_some() && m.blocks.is_none()) {
                            return Err("on an overview a ride takes a line of a streamline set; a line through a point needs the cells of a region".into());
                        }
                        let t = crate::stream::through(&mesh, &fields, field, *point)?;
                        let speed = crate::stream::speeds(&mesh, &fields, &t, 0);
                        let points = t.lines.first().map(|l| l.points.clone());
                        (points.unwrap_or_default(), speed, None, (Arc::new(t), 0))
                    }
                    (
                        Source::Own {
                            points,
                            closed,
                            shape,
                            target,
                            aims,
                            ..
                        },
                        Track::Route { route, field },
                    ) => {
                        let own = crate::route::Route {
                            points: points.clone(),
                            closed: *closed,
                            shape: *shape,
                            aims: aims.clone(),
                            look: if aims.is_empty() {
                                crate::route::Look::Ahead
                            } else {
                                crate::route::Look::Flown
                            },
                            ..Default::default()
                        };
                        let line = own.curve().0;
                        if line.len() < 2 {
                            return Err(format!(
                                "flight path {route} needs two points at different places"
                            ));
                        }
                        kind = Along::Own {
                            closed: *closed,
                            target: *target,
                            ways: own.ways(SAMPLES),
                        };
                        let line = crate::route::even(&line, SAMPLES);
                        // An overview has no cells to read values in.
                        let cells = m.is_some_and(|m| m.overview.is_none() || m.blocks.is_some());
                        let t =
                            crate::stream::placed(&mesh, &fields, field.as_deref(), line, cells);
                        let speed = crate::stream::speeds(&mesh, &fields, &t, 0);
                        (t.lines[0].points.clone(), speed, None, (Arc::new(t), 0))
                    }
                    _ => return Err("the line is not traced".into()),
                };
                let span = 2.0
                    * m.map_or_else(|| self.scene_bounds(), |m| m.domain().bounds())
                        .radius();
                let walls = self.walls();
                let room = |p: [f64; 3]| walls.as_ref().map_or(f64::INFINITY, |w| w.distance(p));
                let path = Path::new(kind, &points, &speed, &room, span, ride.how.follow)
                    .ok_or("the line has no length to ride")?;
                (Arc::new(path), line, traced)
            }
        };
        let way = Way {
            timeline: Arc::new(Timeline::new(&path, &ride)),
            ride,
            source,
            path,
            line,
            traced,
        };
        self.ride_kept = Some(way.clone());
        Ok(way)
    }

    /// The view you set yourself: during a ride, the one it comes back to.
    /// The journal and session files keep this one.
    pub fn own_camera(&self) -> &Camera {
        self.riding.as_ref().map_or(&self.camera, |r| &r.before)
    }

    /// Get on the ride (at its start), if not on it yet.
    pub fn ride_start(&mut self) -> Result<Way, String> {
        let way = self.ride_way()?;
        if self.riding.is_none() {
            self.riding = Some(Riding {
                time: 0.0,
                playing: false,
                turn: [0.0, 0.0],
                held: false,
                before: self.camera.clone(),
            });
        }
        self.ride_drawn(&way);
        self.ride_look(&way);
        Ok(way)
    }

    /// Put the camera where the ride is.
    pub fn ride_look(&mut self, way: &Way) {
        self.rider_read();
        self.ride_read(way);
        if let (Some(r), Some(ride)) = (&self.riding, &self.display.ride) {
            self.camera = r.camera(&way.path, &way.timeline, &ride.how);
        }
    }

    /// The field the readout gives beside the speed: the one chosen for
    /// the ride; else the one the mesh or the line ridden is coloured by,
    /// unless that is the speed; else the pressure; else the file's first
    /// scalar that is no label.
    pub fn ride_field(&self, way: &Way) -> Option<FieldChoice> {
        let fields = &self.mesh.as_ref()?.fields;
        let named = |n: &str| FieldChoice {
            name: n.to_string(),
            component: Component::Magnitude,
        };
        let ride = self.display.ride.as_ref()?;
        if let Some(n) = &ride.value {
            return fields.get(n).map(|_| named(n));
        }
        let speed = way.traced.0.speed();
        let shown = (self.display.color_by == ColorBy::Field)
            .then(|| self.display.field.clone())
            .flatten();
        let line = way
            .line
            .and_then(|(k, _)| self.display.streams.get(k)?.color.clone());
        let is = |n: &str| {
            fields
                .get(n)
                .is_some_and(|f| !f.is_vector() && f.location != Location::Boundary)
        };
        let names = fields.names_by_kind().0;
        shown
            .into_iter()
            .chain(line)
            .find(|c| *c != speed && fields.get(&c.name).is_some())
            .or_else(|| {
                let pressure = ["pressure", "p", "static_pressure"];
                let find = |p: &str| names.iter().find(|n| n.eq_ignore_ascii_case(p) && is(n));
                pressure.into_iter().find_map(find).map(|n| named(n))
            })
            .or_else(|| {
                let other = |n: &&&str| is(n) && !n.eq_ignore_ascii_case("speed");
                names.iter().find(other).map(|n| named(n))
            })
    }

    /// Work out the readout's field along the way, when it changed.
    fn ride_read(&mut self, way: &Way) {
        let on = self.display.ride.as_ref().is_some_and(|r| r.how.readout);
        let (true, Some(m)) = (on, &self.mesh) else {
            return;
        };
        let field = self.ride_field(way);
        if self.ride_profile.as_ref().is_some_and(|p| {
            Arc::ptr_eq(&p.path, &way.path) && Arc::ptr_eq(&p.fields, &m.fields) && p.field == field
        }) {
            return;
        }
        let (traced, n) = &way.traced;
        let values = match (&field, traced.lines.get(*n)) {
            (Some(f), Some(l)) => spread(
                &l.points,
                &crate::stream::along(&m.mesh, &m.fields, traced, *n, f),
            ),
            _ => Vec::new(),
        };
        self.ride_profile = Some(Profile {
            path: way.path.clone(),
            fields: m.fields.clone(),
            field,
            values,
        });
    }

    /// What the readout says where the ride is now; `None` when no ride is
    /// under way or its readout is switched off.
    pub fn ride_reading(&self) -> Option<Reading> {
        let (r, way) = (self.riding.as_ref()?, self.ride_kept.as_ref()?);
        if !self.display.ride.as_ref()?.how.readout {
            return None;
        }
        let share = way.timeline.at(r.time).share;
        let fields = self.mesh.as_ref().map(|m| &m.fields);
        let unit = |n: &str| fields?.get(n).and_then(|f| f.unit.clone());
        let value = self
            .ride_profile
            .as_ref()
            .filter(|p| Arc::ptr_eq(&p.path, &way.path) && !p.values.is_empty())
            .and_then(|p| {
                let f = p.field.as_ref()?;
                let vector = fields?.get(&f.name)?.is_vector();
                let v = at_f(&p.values, way.path.index(share));
                v.is_finite().then(|| (f.title(vector), v, unit(&f.name)))
            });
        Some(Reading {
            speed: way
                .path
                .speed(share)
                .map(|v| (v, unit(&way.traced.0.speed().name))),
            distance: share * way.path.length,
            value,
        })
    }

    fn ride_drawn(&mut self, way: &Way) {
        let draw = Some(RideDraw {
            hidden: way.line,
            radius: 0.006 * way.path.width,
        });
        if self.display.ride_draw != draw {
            self.display.ride_draw = draw;
            if !self.display.streams.is_empty() {
                self.redraw();
            }
        }
    }

    /// Leave the ride; `back`: the camera it took the place of returns.
    pub fn ride_end(&mut self, back: bool) -> bool {
        let Some(r) = self.riding.take() else {
            return false;
        };
        if back {
            self.camera = r.before;
        }
        if self.display.ride_draw.take().is_some() && !self.display.streams.is_empty() {
            self.redraw();
        }
        true
    }

    /// After another tool ran while the ride goes on: the ride follows
    /// what changed (another time step, its settings undone), staying at
    /// its place; it ends when the tool took its line away or moved the
    /// view (`moved`), which then stays as the tool left it.
    pub fn ride_follow(&mut self, moved: bool) {
        if self.riding.is_none() {
            return;
        }
        let share = self
            .riding
            .as_ref()
            .zip(self.ride_kept.as_ref())
            .map(|(r, w)| {
                let share = w.timeline.at(r.time).share;
                // How long it has stood at a stop.
                (share, r.time - w.timeline.when(share), w.timeline.clone())
            });
        let way = if moved {
            Err(String::new())
        } else {
            self.ride_way()
        };
        match way {
            Ok(way) => {
                if let (Some(r), Some((share, stood, was))) = (&mut self.riding, share)
                    && !Arc::ptr_eq(&was, &way.timeline)
                {
                    let from = way.timeline.when(share);
                    let long = way
                        .timeline
                        .at(from)
                        .stop
                        .and_then(|k| way.timeline.stop_seconds(k))
                        .unwrap_or(0.0);
                    r.time = from + stood.clamp(0.0, long);
                }
                self.ride_drawn(&way);
                self.ride_look(&way);
            }
            Err(_) => {
                self.ride_end(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pipe of radius 1 along `curve`: up, over a quarter bend of
    /// radius 3 into the horizontal, along, and down again by another
    /// bend. Returns its centre line.
    fn pipe() -> Vec<DVec3> {
        let mut c = Vec::new();
        for i in 0..40 {
            c.push(DVec3::new(0.0, 0.0, i as f64 * 0.25));
        }
        for i in 0..60 {
            let a = i as f64 / 60.0 * std::f64::consts::FRAC_PI_2;
            c.push(DVec3::new(3.0 - 3.0 * a.cos(), 0.0, 10.0 + 3.0 * a.sin()));
        }
        for i in 0..40 {
            c.push(DVec3::new(3.0 + i as f64 * 0.25, 0.0, 13.0));
        }
        for i in 0..=60 {
            let a = i as f64 / 60.0 * std::f64::consts::FRAC_PI_2;
            c.push(DVec3::new(13.0 + 3.0 * a.sin(), 3.0 - 3.0 * a.cos(), 13.0));
        }
        c
    }

    fn to_curve(c: &[DVec3], p: DVec3) -> f64 {
        c.windows(2)
            .map(|w| {
                let d = w[1] - w[0];
                let t = ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                p.distance(w[0] + d * t)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The line `side` off the centre, winding round it once.
    fn wound(c: &[DVec3], side: f64) -> Vec<[f64; 3]> {
        let n = c.len();
        (0..n)
            .map(|i| {
                let t = (c[(i + 1).min(n - 1)] - c[i.saturating_sub(1)]).normalize();
                let a = t.any_orthonormal_vector();
                let a = squared(DVec3::new(0.3, 1.0, 0.2) - t * 0.1, t) * 0.5 + a * 0.0;
                let a = a.normalize();
                let b = t.cross(a);
                let w = i as f64 / n as f64 * std::f64::consts::TAU;
                (c[i] + (a * w.cos() + b * w.sin()) * side).into()
            })
            .collect()
    }

    fn path(side: f64, follow: f64) -> Path {
        let c = pipe();
        let line = wound(&c, side);
        let speed: Vec<f64> = (0..line.len())
            .map(|i| 1.0 + 0.8 * (i as f64 * 0.1).sin())
            .collect();
        Path::new(
            Along::Flow,
            &line,
            &speed,
            &|p| (1.0 - to_curve(&c, p.into())).max(0.0),
            30.0,
            follow,
        )
        .unwrap()
    }

    fn ride(how: How, stops: Vec<Stop>) -> Ride {
        Ride {
            track: Track::Line { stream: 1, line: 1 },
            how,
            stops,
            object: Rider::default(),
            value: None,
        }
    }

    fn view(yaw_deg: f64, pitch_deg: f64, seconds: f64) -> Glance {
        Glance::View {
            yaw_deg,
            pitch_deg,
            seconds,
        }
    }

    fn frame(c: &Camera) -> DQuat {
        let (r, u) = c.basis();
        DQuat::from_mat3(&glam::DMat3::from_cols(r, u, c.to_eye()))
    }

    /// Invariant: the eye stays inside the pipe on every step, also along
    /// a line close to the wall, from both views, at the furthest
    /// distance behind, and going round the place. Breaks when smoothing,
    /// the lift or the ring forget the room to the wall; no other test
    /// knows where the wall is.
    #[test]
    fn the_eye_never_leaves_the_mesh() {
        let c = pipe();
        for side in [0.0, 0.5, 0.9] {
            for follow in [0.3, FOLLOW, MAX_FOLLOW] {
                let p = path(side, follow);
                for view in [View::Behind, View::Nose] {
                    let how = How {
                        view,
                        follow,
                        ..How::default()
                    };
                    for i in 0..600 {
                        let share = p.first() + (1.0 - p.first()) * i as f64 / 599.0;
                        let eye = p.camera(share, &how, [0.0; 2], false).eye();
                        let d = to_curve(&c, eye);
                        assert!(d < 1.0, "side {side} follow {follow} {view:?} {share}: {d}");
                    }
                }
                let how = How {
                    follow,
                    ..How::default()
                };
                for i in 0..20 {
                    let share = p.first() + (0.95 - p.first()) * i as f64 / 19.0;
                    for yaw in (0..360).step_by(5) {
                        for pitch in [-60.0, 0.0, 60.0] {
                            let eye = p.camera(share, &how, [yaw as f64, pitch], true).eye();
                            let d = to_curve(&c, eye);
                            assert!(d < 1.0, "ring {side} {follow} {share} {yaw} {pitch}: {d}");
                        }
                    }
                }
            }
        }
    }

    /// Invariant: no part of the object in front reaches the wall, however
    /// large it is set, on a line in the middle and one close to the wall,
    /// and it leans into a bend to the side of the bend. Breaks when its
    /// size follows the passage's width alone (a wing went through the
    /// wall in the trial) or it banks to the outside.
    #[test]
    fn the_object_reaches_no_wall_and_leans_into_the_bend() {
        let c = pipe();
        for side in [0.0, 0.5, 0.9] {
            let p = path(side, FOLLOW);
            for size in [1.0, crate::rider::MAX_SIZE] {
                let o = Rider {
                    size,
                    ..Rider::default()
                };
                for i in 0..400 {
                    let share = i as f64 / 399.0;
                    let (at, _) = p.object(share);
                    let r = o.radius(p.width, p.clear(share), f64::INFINITY);
                    let d = to_curve(&c, at) + r;
                    assert!(d < 1.0, "side {side} size {size} {share}: {d}");
                }
            }
        }
        // The last bend turns from +x to +y, that is to the left.
        let p = path(0.0, FOLLOW);
        let at = (0..400)
            .map(|i| i as f64 / 399.0)
            .find(|s| p.object(*s).0.distance(DVec3::new(15.1, 0.9, 13.0)) < 0.2)
            .unwrap();
        let (_, [nose, left, top]) = p.object(at);
        assert!(nose.x > 0.3 && nose.y > 0.3, "{nose}");
        assert!(left.z < -0.1, "the left wing is down: {left}");
        assert!(top.dot(left).abs() < 1e-9 && nose.cross(left).distance(top) < 1e-9);
    }

    /// Invariant: between two frames of the ride the eye moves no more
    /// than the pace allows and the view turns no faster than the limit,
    /// through a vertical stretch, bends and stops, with both horizons.
    /// Breaks with a flip of the horizon in the vertical pipe, a jump at
    /// a stop or a brake that is left out.
    #[test]
    fn the_view_never_jumps() {
        let p = path(0.5, FOLLOW);
        for horizon in [Horizon::Level, Horizon::Bank] {
            for view_from in [View::Behind, View::Nose] {
                let how = How {
                    view: view_from,
                    horizon,
                    seconds: 12.0,
                    ..How::default()
                };
                let stop = Stop {
                    at: 0.5,
                    hold: 2.0,
                    looks: vec![view(80.0, 20.0, 1.0), view(-150.0, -30.0, 1.0)],
                    circle: false,
                };
                let r = ride(how, vec![stop]);
                let t = Timeline::new(&p, &r);
                let fps = 120.0;
                let shot = |k: usize| {
                    let m = t.at(k as f64 / fps);
                    p.camera(m.share, &how, m.turn, m.circle)
                };
                let mut last = shot(0);
                for k in 1..(t.total * fps) as usize {
                    let now = shot(k);
                    let turn = frame(&last).angle_between(frame(&now)).to_degrees() * fps;
                    assert!(
                        turn < 1.35 * TURN_LIMIT_DEG,
                        "{horizon:?} {view_from:?} at {}: {turn} degrees a second",
                        k as f64 / fps
                    );
                    let step = last.eye().distance(now.eye()) * fps;
                    assert!(step < 8.0 * p.length / how.seconds, "{step}");
                    last = now;
                }
            }
        }
    }

    /// Invariant: a level ride keeps the horizon level wherever the way
    /// is not steep, and a banking one leans in the bend. Breaks when the
    /// frame is carried along without being drawn level again.
    #[test]
    fn the_horizon_is_level_or_leans() {
        let p = path(0.0, FOLLOW);
        let level = How::default();
        let bank = How {
            horizon: Horizon::Bank,
            ..level
        };
        // The last stretch before the horizontal bend, and in it.
        let straight = p.camera(0.7, &level, [0.0; 2], false);
        assert!(straight.roll_deg.abs() < 1.0, "{straight:?}");
        let bend = |h: &How| p.camera(0.93, h, [0.0; 2], false).roll_deg.abs();
        assert!(bend(&level) < 1.0, "{}", bend(&level));
        assert!(bend(&bank) > 10.0, "{}", bend(&bank));
        assert!(bend(&bank) <= MAX_BANK_DEG + 1.0);
    }

    /// Invariant: the ride moves for the seconds asked for, slows where
    /// the flow is slow, never below the floor, and constant pace is
    /// even. Breaks when the stretch or the floor are lost.
    #[test]
    fn the_pace_takes_the_seconds() {
        let n = 200;
        let line: Vec<[f64; 3]> = (0..n).map(|i| [i as f64 * 0.1, 0.0, 0.0]).collect();
        // Still water over the first half.
        let speed: Vec<f64> = (0..n).map(|i| if i < n / 2 { 0.0 } else { 2.0 }).collect();
        let p = Path::new(Along::Flow, &line, &speed, &|_| 0.5, 20.0, FOLLOW).unwrap();
        let of = |pace| {
            let how = How {
                pace,
                seconds: 20.0,
                ..How::default()
            };
            Timeline::new(&p, &ride(how, vec![]))
        };
        for pace in [Pace::Flow, Pace::Constant] {
            let t = of(pace);
            assert!((t.moving - 20.0).abs() < 0.05, "{pace:?} {}", t.moving);
            assert_eq!(t.moving, t.total);
            assert!((t.at(t.total).share - 1.0).abs() < 1e-9);
            assert!((t.at(0.0).share - p.first()).abs() < 1e-9);
        }
        let speed = |t: &Timeline, share: f64| {
            let at = t.when(share);
            (t.at(at + 0.05).share - t.at(at - 0.05).share) / 0.1
        };
        let flow = of(Pace::Flow);
        let ratio = speed(&flow, 0.3) / speed(&flow, 0.8);
        assert!((ratio - FLOOR / 2.0).abs() < 0.02, "{ratio}");
        let even = of(Pace::Constant);
        assert!((speed(&even, 0.3) / speed(&even, 0.8) - 1.0).abs() < 1e-3);
    }

    /// Invariant: a stop stands exactly its time at its place, shows each
    /// kept view for its seconds, turns all the way round and ends
    /// looking ahead. Breaks when a leg is dropped or the head does not
    /// come back.
    #[test]
    fn a_stop_shows_its_views_and_turns_back() {
        let p = path(0.2, FOLLOW);
        let stops = vec![
            Stop {
                at: 0.4,
                hold: 3.0,
                looks: vec![],
                circle: false,
            },
            Stop {
                at: 0.6,
                hold: 3.0,
                looks: vec![view(90.0, 10.0, 2.0), Glance::Turn { seconds: 8.0 }],
                circle: true,
            },
        ];
        let t = Timeline::new(&p, &ride(How::default(), stops));
        let first = t.stop_from(0).unwrap();
        assert!((t.stop_seconds(0).unwrap() - 3.0).abs() < 1e-9);
        for x in [0.0, 1.5, 2.999] {
            let m = t.at(first + x);
            assert_eq!((m.stop, m.turn), (Some(0), [0.0, 0.0]));
            assert!((m.share - 0.4).abs() < 1e-9);
        }
        assert_eq!(t.at(first + 3.001).stop, None);
        let from = t.stop_from(1).unwrap();
        let there = glide([0.0, 0.0], [90.0, 10.0]);
        for x in [0.01, 1.0, 1.99] {
            let m = t.at(from + there + x);
            assert!((m.turn[0] - 90.0).abs() < 1e-3 && (m.turn[1] - 10.0).abs() < 1e-3);
            assert!(m.circle);
        }
        // Half way through the turn it looks the other way.
        let m = t.at(from + there + 2.0 + 4.0);
        assert!((m.turn[0] + 90.0).abs() < 1e-6, "{m:?}");
        let end = from + t.stop_seconds(1).unwrap();
        let m = t.at(end - 1e-6);
        assert!(m.turn[0].abs() < 1e-3 && m.turn[1].abs() < 1e-3);
        assert!((t.stop_seconds(1).unwrap() - (2.0 * there + 10.0)).abs() < 1e-9);
        // The whole is the way and the stops.
        let stood = t.stop_seconds(0).unwrap() + t.stop_seconds(1).unwrap();
        assert!((t.total - t.moving - stood).abs() < 1e-6);
    }

    /// Invariant: `when` is the inverse of `at`, and the stop before and
    /// after are found. Breaks when a knot's speed and time disagree; the
    /// slider would then jump under the hand.
    #[test]
    fn a_place_and_its_time_agree() {
        let p = path(0.3, FOLLOW);
        let stop = |at| Stop {
            at,
            hold: 2.0,
            looks: vec![],
            circle: false,
        };
        // Two stops closer than a step still both stand.
        let r = ride(How::default(), vec![stop(0.5), stop(0.50001), stop(0.8)]);
        let t = Timeline::new(&p, &r);
        for i in 0..=50 {
            let s = p.first() + (1.0 - p.first()) * i as f64 / 50.0;
            assert!((t.at(t.when(s)).share - s).abs() < 1e-6, "{s}");
        }
        assert!(t.total.is_finite() && t.stop_from(1) > t.stop_from(0));
        let (a, b) = (t.stop_from(1).unwrap(), t.stop_from(2).unwrap());
        assert_eq!(t.neighbour(a + 1.0, true), b);
        assert_eq!(t.neighbour(b - 1.0, false), a);
        assert_eq!(t.neighbour(b + 0.1, true), t.total);
    }

    /// Invariant: a ride that waits stands once its stop's views have been
    /// held and goes on when played again; one that does not goes through;
    /// the head turns back only once let go. Breaks when the wait is
    /// taken twice or never.
    #[test]
    fn a_ride_that_waits_stands_until_played() {
        let p = path(0.0, FOLLOW);
        let stop = Stop {
            at: 0.5,
            hold: 1.0,
            looks: vec![view(40.0, 0.0, 1.0)],
            circle: false,
        };
        let go = |wait| {
            let how = How {
                wait,
                ..How::default()
            };
            let r = ride(how, vec![stop.clone()]);
            let t = Timeline::new(&p, &r);
            let mut now = Riding {
                time: 0.0,
                playing: true,
                turn: [30.0, 0.0],
                held: true,
                before: Camera::default(),
            };
            let mut stood = 0;
            for _ in 0..100_000 {
                now.go_on(0.02, &t, &how);
                if !now.playing {
                    if now.time >= t.total {
                        break;
                    }
                    stood += 1;
                    assert!((t.at(now.time).turn[0] - 40.0).abs() < 1e-3);
                    now.playing = true;
                }
            }
            assert_eq!(now.turn, [30.0, 0.0]);
            now.held = false;
            now.go_on(-3.0, &t, &how);
            assert_eq!(now.turn, [0.0, 0.0]);
            stood
        };
        assert_eq!(go(true), 1);
        assert_eq!(go(false), 0);
    }

    /// Invariant: values out of range are refused, and a ride survives
    /// JSON. Breaks when a new value is not checked.
    #[test]
    fn a_ride_is_checked_and_kept() {
        let mut r = ride(
            How::default(),
            vec![Stop {
                at: 0.5,
                hold: 2.0,
                looks: vec![view(10.0, 5.0, 2.0), Glance::Turn { seconds: 8.0 }],
                circle: true,
            }],
        );
        assert_eq!(r.problem(), None);
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Ride>(&json).unwrap(), r);
        r.stops[0].at = 1.2;
        assert!(r.problem().is_some());
        r.stops[0].at = 0.5;
        r.how.fov_deg = 170.0;
        assert!(r.problem().is_some());
        r.how.fov_deg = 60.0;
        r.stops[0].looks[0] = view(0.0, 120.0, 2.0);
        assert!(r.problem().is_some());
        r.track = Track::Line { stream: 0, line: 1 };
        assert!(r.problem().is_some());
    }

    /// Invariant: a path of your own is flown through its points, not
    /// smoothed like a line of the flow, and an open one starts within a
    /// tenth of its length. Breaks when it is taken for a streamline; the
    /// tests of the curve do not see what the ride makes of it.
    #[test]
    fn a_path_of_your_own_goes_through_its_points() {
        let points = [
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 4.0, 1.0],
            [8.0, 4.0, 1.0],
        ];
        let route = crate::route::Route {
            points: points.to_vec(),
            ..Default::default()
        };
        let line = route.curve().0;
        let kind = Along::Own {
            closed: false,
            target: None,
            ways: Vec::new(),
        };
        let p = Path::new(kind, &line, &[], &|_| 0.4, 10.0, FOLLOW).unwrap();
        assert!(p.first() > 0.0 && p.first() <= 0.1);
        for q in points {
            let near = p
                .place
                .iter()
                .map(|x| x.distance(q.into()))
                .fold(f64::INFINITY, f64::min);
            assert!(near < p.length / SAMPLES as f64, "{q:?}: {near}");
        }
        // The eye starts at the first point.
        let c = p.camera(p.first(), &How::default(), [0.0; 2], false);
        assert!(c.eye().distance(points[0].into()) < 0.2 * p.width);
    }

    /// Invariant: a closed path has no seam: the view at its end is the
    /// view at its start, from behind and from the nose, level and
    /// leaning, and it never jumps between. Breaks when anything along
    /// the way stops at the ends (the look ahead, the eye behind, the
    /// smoothing, the frame carried along).
    #[test]
    fn a_closed_path_has_no_seam() {
        let line: Vec<[f64; 3]> = (0..=400)
            .map(|i| {
                let a = i as f64 / 400.0 * std::f64::consts::TAU;
                [5.0 * a.cos(), 3.0 * a.sin(), 0.8 * (2.0 * a).sin()]
            })
            .collect();
        let kind = Along::Own {
            closed: true,
            target: None,
            ways: Vec::new(),
        };
        let p = Path::new(kind, &line, &[], &|_| 2.0, 10.0, FOLLOW).unwrap();
        assert_eq!(p.first(), 0.0);
        for view in [View::Behind, View::Nose] {
            for horizon in [Horizon::Level, Horizon::Bank] {
                let how = How {
                    view,
                    horizon,
                    ..How::default()
                };
                let at = |s: f64| p.camera(s, &how, [0.0; 2], false);
                let (a, b) = (at(0.0), at(1.0));
                assert!(a.eye().distance(b.eye()) < 1e-6 * p.length);
                let turn = frame(&a).angle_between(frame(&b)).to_degrees();
                assert!(turn < 0.1, "{view:?} {horizon:?}: {turn}");
                let mut last = frame(&a);
                for i in 1..=1000 {
                    let now = frame(&at(i as f64 / 1000.0));
                    let turn = last.angle_between(now).to_degrees();
                    assert!(turn < 2.0, "{view:?} {horizon:?} {i}: {turn}");
                    last = now;
                }
                // Going round the place works across the seam too.
                let c = p.camera(0.001, &how, [180.0, 0.0], true);
                assert!(c.eye().is_finite());
            }
        }
    }

    /// Invariant: with a place to look at, a flight round it keeps it in
    /// the middle of the view all the way, level, from behind and from
    /// the nose, and also across the seam. Breaks when the aim is smoothed
    /// away from it or the way ahead is taken after all.
    #[test]
    fn a_circle_keeps_its_centre_in_view() {
        let route = crate::route::Route::of(crate::route::Shape::Circle {
            center: [1.0, 2.0, 3.0],
            axis: [0.0, 0.0, 1.0],
            radius: 4.0,
            start_deg: 0.0,
        });
        let kind = Along::Own {
            closed: true,
            target: Some([1.0, 2.0, 3.0]),
            ways: Vec::new(),
        };
        let line = crate::route::even(&route.curve().0, SAMPLES);
        let p = Path::new(kind, &line, &[], &|_| f64::INFINITY, 4.0, FOLLOW).unwrap();
        for view in [View::Behind, View::Nose] {
            let how = How {
                view,
                ..How::default()
            };
            for i in 0..=50 {
                let c = p.camera(i as f64 / 50.0, &how, [0.0; 2], false);
                let to = DVec3::new(1.0, 2.0, 3.0) - c.eye();
                let ahead = DVec3::from(c.target) - c.eye();
                let off = to.angle_between(ahead).to_degrees();
                assert!(off < 0.5, "{view:?} {i}: {off}");
                assert!((to.length() - 4.0).abs() < 0.2, "{view:?} {i}");
            }
        }
    }

    /// Invariant: where a path of your own lies outside the mesh its
    /// speed is not told, and the pace takes the mean there; with none
    /// known the pace is even. Breaks when a missing value reaches the
    /// clock (the ride would never end).
    #[test]
    fn a_path_partly_outside_keeps_its_time() {
        let line: Vec<[f64; 3]> = (0..=100).map(|i| [i as f64 * 0.1, 0.0, 0.0]).collect();
        let kind = Along::Own {
            closed: false,
            target: None,
            ways: Vec::new(),
        };
        let speed: Vec<f64> = (0..=100)
            .map(|i| if i < 50 { f64::NAN } else { 2.0 })
            .collect();
        let p = Path::new(kind.clone(), &line, &speed, &|_| 0.5, 10.0, FOLLOW).unwrap();
        assert!(p.timed);
        assert_eq!((p.speed(0.2), p.speed(0.9)), (None, Some(2.0)));
        let t = Timeline::new(&p, &ride(How::default(), vec![]));
        assert!((t.moving - SECONDS).abs() < 0.05, "{}", t.moving);
        let none = vec![f64::NAN; 101];
        let p = Path::new(kind, &line, &none, &|_| 0.5, 10.0, FOLLOW).unwrap();
        assert!(!p.timed && p.speed(0.9).is_none());
    }
}
