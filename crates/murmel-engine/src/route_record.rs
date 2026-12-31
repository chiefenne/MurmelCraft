//! A flight you flew yourself as a path (`route.record`,
//! docs/streamline-ride.md): the places the view was looked at from, one
//! after another as mouse or SpaceMouse moved it, and the way it looked at
//! each. The unsteady hand is taken out of both by a Gaussian over time,
//! and of the many places as many are kept as the path needs
//! ([`crate::route_file`]).
//!
//! What is left is a path like any other: its points can be moved, and the
//! ride flies it at its own pace, not at that of the recording. The ways
//! it looked stay with the points ([`Look::Flown`]).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::ride::smooth;
use crate::route::length;
use crate::route_file::{choose, turned};

/// The most places a recording has, and the longest it lasts.
pub const MAX_PLACES: usize = 36_000;
pub const MAX_SECONDS: f64 = 600.0;
/// Smoothing over more seconds would leave nothing of a flight.
pub const MAX_SMOOTH: f64 = 5.0;
/// Even steps in time the recording is smoothed at, for each second.
const RATE: f64 = 30.0;
/// How far the path may be off the smoothed flight, as a share of its
/// length: less than anyone sees, and few points to change.
const OFF: f64 = 1e-3;
/// Moves shorter than this share of the length are none.
const STILL: f64 = 2e-4;

/// How a flight is taken over; new ones start from your defaults
/// ([`crate::defaults::Kind::RouteRecord`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recording {
    /// The seconds the smoothing reaches over (one standard deviation).
    pub smooth_s: f64,
}

impl Default for Recording {
    fn default() -> Self {
        Recording { smooth_s: 0.4 }
    }
}

pub const KEYS: [&str; 1] = ["smooth_s"];

impl Recording {
    pub fn problem(&self) -> Option<String> {
        (!(0.0..=MAX_SMOOTH).contains(&self.smooth_s)).then(|| {
            format!(
                "smooth_s {} is outside 0 to {MAX_SMOOTH} seconds",
                self.smooth_s
            )
        })
    }
}

/// The points of a path and the way to look at each.
pub type Kept = (Vec<[f64; 3]>, Vec<[f64; 3]>);

/// The path of a flight: `places` one after another, each `seconds` after
/// the start (empty: evenly), with the way looked at each (`aims`; empty:
/// not recorded).
pub fn path_of(
    places: &[[f64; 3]],
    aims: &[[f64; 3]],
    seconds: &[f64],
    how: Recording,
) -> Result<Kept, String> {
    let n = places.len();
    if let Some(m) = how.problem() {
        return Err(m);
    }
    if !(2..=MAX_PLACES).contains(&n) {
        return Err(format!("a recording has 2 to {MAX_PLACES} places, not {n}"));
    }
    for (what, m) in [("aims", aims.len()), ("seconds", seconds.len())] {
        if m != 0 && m != n {
            return Err(format!("{m} {what} for {n} places; give one for each"));
        }
    }
    if places.iter().chain(aims).flatten().any(|x| !x.is_finite()) {
        return Err("the places and the aims must be finite".into());
    }
    let ways: Option<Vec<DVec3>> = aims
        .iter()
        .map(|a| DVec3::from(*a).try_normalize())
        .collect();
    let ways = ways.ok_or("an aim is a direction and cannot be 0")?;
    let when: Vec<f64> = match seconds {
        [] => (0..n).map(|i| i as f64 / RATE).collect(),
        s => s.iter().map(|t| t - s[0]).collect(),
    };
    let lasts = when[n - 1];
    let odd = when.iter().any(|t| !t.is_finite()) || when.windows(2).any(|w| w[0] > w[1]);
    if odd || lasts > MAX_SECONDS {
        return Err(format!(
            "the seconds must grow, up to {MAX_SECONDS} after the first"
        ));
    }

    // Even steps in time, so that a pause weighs what it lasted.
    let steps = ((lasts * RATE).round() as usize).clamp(1, MAX_PLACES) + 1;
    let mut at: Vec<DVec3> = Vec::with_capacity(steps);
    let mut look: Vec<DVec3> = Vec::with_capacity(steps);
    let mut j = 0;
    for i in 0..steps {
        let t = lasts * i as f64 / (steps - 1) as f64;
        while j + 2 < n && when[j + 1] < t {
            j += 1;
        }
        let d = when[j + 1] - when[j];
        let x = if d > 0.0 {
            ((t - when[j]) / d).clamp(0.0, 1.0)
        } else {
            1.0
        };
        at.push(DVec3::from(places[j]).lerp(places[j + 1].into(), x));
        if !ways.is_empty() {
            look.push(turned(ways[j], ways[j + 1], x));
        }
    }
    // Less towards the ends, so that they stay where they were.
    let sigma = how.smooth_s * RATE;
    let soft = |i: usize| sigma.min(i.min(steps - 1 - i) as f64 / 3.0);
    let at = smooth(&at, false, soft);
    let look: Vec<DVec3> = smooth(&look, false, soft)
        .iter()
        .zip(&look)
        .map(|(d, was)| d.try_normalize().unwrap_or(*was))
        .collect();

    let line: Vec<[f64; 3]> = at.iter().map(|p| (*p).into()).collect();
    let whole = length(&line);
    if whole <= 0.0 {
        return Err("the view stayed in one place, so there is no way to fly".into());
    }
    // Standing still gives one place. Where the head turned meanwhile, the
    // last way counts there, and the ride turns to it as it arrives.
    let mut kept: Vec<usize> = Vec::new();
    for i in 0..steps {
        match kept.last_mut() {
            Some(k) if at[*k].distance(at[i]) < STILL * whole => {
                if kept.len() > 1 {
                    let k = kept.len() - 1;
                    kept[k] = i;
                }
            }
            _ => kept.push(i),
        }
    }
    let line: Vec<[f64; 3]> = kept.iter().map(|i| line[*i]).collect();
    let look: Vec<DVec3> = if look.is_empty() {
        look
    } else {
        kept.iter().map(|i| look[*i]).collect()
    };
    let (points, ways) = choose(&line, &look, false, OFF * whole);
    if points.len() < 2 {
        return Err("the view stayed in one place, so there is no way to fly".into());
    }
    Ok((points, ways.into_iter().map(Into::into).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{Look, Route};

    /// A quarter turn round the origin in 10 s that looks at it, with a
    /// hand that shakes by `shake`.
    fn turn(shake: f64) -> (Vec<[f64; 3]>, Vec<[f64; 3]>, Vec<f64>) {
        let n = 300;
        let mut out = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let a = t * std::f64::consts::FRAC_PI_2;
            let r = 10.0 + shake * (i as f64 * 2.1).sin();
            let p = DVec3::new(r * a.cos(), r * a.sin(), 0.0);
            out.0.push(p.into());
            out.1.push((-p).into());
            out.2.push(10.0 * t);
        }
        out
    }

    /// Invariant: a shaking hand is taken out, the ends stay, few points
    /// are left, and the ride looks where the flight did all the way.
    /// Breaks when the smoothing pulls the ends in, shifts the path, or
    /// the aims lose their points.
    #[test]
    fn a_shaky_flight_becomes_a_smooth_path() {
        let (places, aims, seconds) = turn(0.05);
        let (points, ways) = path_of(&places, &aims, &seconds, Recording::default()).unwrap();
        assert_eq!(points[0], places[0]);
        assert_eq!(points[points.len() - 1], places[300]);
        assert!(points.len() < 60, "{} points", points.len());
        assert_eq!(points.len(), ways.len());
        let r = Route {
            points,
            aims: ways,
            look: Look::Flown,
            ..Route::default()
        };
        assert_eq!(r.problem(), None);
        let line = r.curve().0;
        let mut worst: f64 = 0.0;
        for p in &line[line.len() / 10..line.len() * 9 / 10] {
            worst = worst.max((DVec3::from(*p).length() - 10.0).abs());
        }
        assert!(worst < 0.03, "off by {worst}, the hand shook by 0.05");
        let n = 200;
        for (i, w) in r.ways(n).iter().enumerate() {
            let a = i as f64 / (n - 1) as f64 * std::f64::consts::FRAC_PI_2;
            let to = -DVec3::new(a.cos(), a.sin(), 0.0);
            let off = w.angle_between(to).to_degrees();
            assert!(off < 4.0, "step {i} looks {off} degrees away");
        }
    }

    /// Invariant: without smoothing the path keeps to the places within
    /// a thousandth of its length. Breaks when `OFF` is not kept.
    #[test]
    fn no_smoothing_keeps_the_flight() {
        let (places, _, seconds) = turn(0.0);
        let how = Recording { smooth_s: 0.0 };
        let (points, ways) = path_of(&places, &[], &seconds, how).unwrap();
        assert!(ways.is_empty());
        let r = Route {
            points,
            ..Route::default()
        };
        for p in r.curve().0 {
            assert!((DVec3::from(p).length() - 10.0).abs() < 0.016 * 1.01);
        }
    }

    /// Invariant: turning the head on a straight way keeps points where
    /// it turned, and standing still leaves one place. Breaks when only
    /// the places decide which points are kept, or a pause makes a knot.
    #[test]
    fn the_head_turns_and_a_pause_is_one_place() {
        let mut places = Vec::new();
        let mut aims = Vec::new();
        for i in 0..=300 {
            // Forward, two seconds of rest in the middle, forward.
            let x = f64::from(i.min(120)) + f64::from((i - 180).max(0));
            let a = (f64::from(i) / 300.0 * 6.0).sin();
            places.push([x, 0.0, 0.0]);
            aims.push([a.cos(), a.sin(), 0.0]);
        }
        let (points, ways) = path_of(&places, &aims, &[], Recording::default()).unwrap();
        assert!(points.len() > 5, "{points:?}");
        for w in points.windows(2) {
            assert!(w[1][0] > w[0][0], "back and forth: {points:?}");
        }
        assert!(ways.iter().any(|w| w[1] > 0.8) && ways.iter().any(|w| w[1] < -0.8));
    }

    /// Invariant: what is no flight is refused with a reason.
    #[test]
    fn what_is_no_flight_is_refused() {
        let how = Recording::default();
        let two = [[0.0; 3], [1.0, 0.0, 0.0]];
        for (places, aims, seconds, word) in [
            (&two[..1], &[][..], &[][..], "2 to"),
            (&two, &two[..1], &[], "one for each"),
            (&two, &two, &[], "cannot be 0"),
            (&two, &[], &[1.0, 0.0], "must grow"),
            (&two, &[], &[0.0, 1e4], "must grow"),
            (&[[1.0; 3], [1.0; 3]], &[], &[], "one place"),
            (&[[f64::NAN; 3], [1.0; 3]], &[], &[], "finite"),
        ] {
            let m = path_of(places, aims, seconds, how).unwrap_err();
            assert!(m.contains(word), "{m}");
        }
        assert!(path_of(&two, &[], &[], Recording { smooth_s: 9.0 }).is_err());
        assert_eq!(
            path_of(&two, &[], &[0.0, 1.0], how).unwrap().0,
            two.to_vec()
        );
    }
}
