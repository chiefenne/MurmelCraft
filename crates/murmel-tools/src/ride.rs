//! The tools of the ride along a streamline ([`murmel_engine::ride`],
//! docs/streamline-ride.md): `ride.set`, `ride.stop`, `ride.keep` and
//! `ride.clear` say how it goes, `ride.go`, `ride.play`, `ride.look` and
//! `ride.end` fly it.

use murmel_engine::Session;
use murmel_engine::defaults::Kind;
use murmel_engine::look::Preset;
use murmel_engine::ride::{
    Glance, Horizon, How, MAX_FOLLOW, MAX_FOV_DEG, MAX_HOLD, MAX_LOOKS, MAX_PITCH_DEG, MAX_SECONDS,
    MAX_STOPS, MIN_FOLLOW, MIN_FOV_DEG, MIN_SECONDS, MIN_TURN, Pace, Ride, Stop, TURN, Track, View,
    Way, longest, view_after,
};
use murmel_engine::rider::{Axis, MAX_SIZE, MIN_SIZE, Rider, Shape};
use murmel_engine::theme::Rgb;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{camera_json, need_fields, object, parse};
use crate::{Diagnostic, Run};

/// How near two stops may stand, as a share of the line: a new one there
/// is the one already there.
const SAME_PLACE: f64 = 1e-4;

fn none() -> Diagnostic {
    Diagnostic::new("RIDE001", "no ride is set")
}

fn bad(m: impl Into<String>) -> Diagnostic {
    Diagnostic::new("RIDE002", m)
}

fn cannot(m: impl Into<String>) -> Diagnostic {
    Diagnostic::new("RIDE003", m)
}

/// The ride set, its line, its stops and where it is.
fn done(s: &mut Session) -> Run {
    let Some(ride) = s.display.ride.clone() else {
        return Ok(json!({"ride": null, "camera": camera_json(s)}));
    };
    let way = s.ride_way().map_err(cannot)?;
    Ok(json!({
        "ride": ride_json(s, &ride, &way),
        "riding": riding_json(s, &way),
        "camera": camera_json(s),
    }))
}

fn ride_json(s: &Session, r: &Ride, w: &Way) -> Value {
    let stops: Vec<Value> = r
        .stops
        .iter()
        .enumerate()
        .map(|(k, st)| {
            json!({
                "stop": k + 1,
                "at": st.at,
                "distance": st.at * w.path.length,
                "time": w.timeline.stop_from(k),
                "seconds": w.timeline.stop_seconds(k),
                "hold": st.hold,
                "circle": st.circle,
                "looks": st.looks,
            })
        })
        .collect();
    json!({
        "track": r.track,
        "line_ridden": w.line.map(|(set, line)| json!({"stream": set + 1, "line": line + 1})),
        "how": r.how,
        "stops": stops,
        "object": object_json(s, &r.object),
        "value": r.value,
        "length": w.path.length,
        "first": w.path.first(),
        "passage_width": w.path.width,
        "speed_known": w.path.timed,
        "seconds_moving": w.timeline.moving,
        "seconds_total": w.timeline.total,
    })
}

/// The object in front: what it is, and why its own file does not show.
fn object_json(s: &Session, o: &Rider) -> Value {
    json!({
        "shown": o.shown,
        "shape": o.shape,
        "own": o.own,
        "size": o.size,
        "color": o.color.map(|c| c.hex()),
        "material": o.material,
        "problem": s.rider_problem(),
    })
}

fn riding_json(s: &Session, w: &Way) -> Value {
    let Some(r) = &s.riding else {
        return Value::Null;
    };
    let m = w.timeline.at(r.time);
    json!({
        "time": r.time,
        "playing": r.playing,
        "share": m.share,
        "distance": m.share * w.path.length,
        "place": w.path.place(m.share),
        "speed": w.path.speed(m.share),
        "stop": m.stop.map(|k| k + 1),
        "looks": r.looks(&m),
        "readout": s.ride_reading().map(|r| json!({
            "speed": r.speed.map(|(v, unit)| json!({"value": v, "unit": unit})),
            "distance": {"value": r.distance, "unit": s.unit().name()},
            "value": r.value.map(|(name, v, unit)| json!({"name": name, "value": v, "unit": unit})),
        })),
        "object": s.rider_drawn().map(|d| json!({
            "at": d.at,
            "nose": d.axes[0],
            "top": d.axes[2],
            "length": d.model.length * d.scale,
        })),
    })
}

/// `x` with three significant digits, its zeros kept, so a value that
/// runs does not change its width all the time.
fn three(x: f64) -> String {
    let a = x.abs();
    if x == 0.0 || !x.is_finite() {
        return "0.00".into();
    }
    if !(1e-3..1e6).contains(&a) {
        return format!("{x:.2e}").replace('-', "\u{2212}");
    }
    let digits = (2 - a.log10().floor() as i32).clamp(0, 5) as usize;
    format!("{x:.digits$}").replace('-', "\u{2212}")
}

/// The readout of the ride where it is now, as the window and the movies
/// show it; `None` when none is under way or it is switched off.
pub fn readout_text(s: &Session, i18n: &murmel_engine::i18n::I18n) -> Option<String> {
    let r = s.ride_reading()?;
    let with = |v: f64, unit: Option<&str>| match unit.filter(|u| !u.is_empty() && *u != "1") {
        Some(u) => format!("{} {u}", three(v)),
        None => three(v),
    };
    let mut parts = Vec::new();
    if let Some((v, unit)) = &r.speed {
        let u = s.units.show("velocity", unit.as_deref());
        let v = with(u.to(*v), u.unit.as_deref());
        parts.push(i18n.tr_args("ride-readout-speed", &[("value", v.into())]));
    }
    let v = with(r.distance, Some(s.unit().name()));
    parts.push(i18n.tr_args("ride-readout-distance", &[("value", v.into())]));
    if let Some((name, v, unit)) = &r.value {
        let u = s.units.show(name, unit.as_deref());
        let v = with(u.to(*v), u.unit.as_deref());
        parts.push(i18n.tr_args(
            "ride-readout-value",
            &[("name", name.clone().into()), ("value", v.into())],
        ));
    }
    Some(parts.join(" \u{b7} "))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInput {
    stream: Option<u32>,
    line: Option<u32>,
    point: Option<[f64; 3]>,
    route: Option<u32>,
    field: Option<String>,
    view: Option<View>,
    horizon: Option<Horizon>,
    pace: Option<Pace>,
    seconds: Option<f64>,
    fov_deg: Option<f64>,
    follow: Option<f64>,
    wait: Option<bool>,
    hold: Option<f64>,
    readout: Option<bool>,
    /// `null`: chosen by itself.
    #[serde(default, deserialize_with = "given")]
    value: Option<Option<String>>,
}

/// The vector field a line through a point follows: the one named, else
/// the field of the streamline set shown, else the file's first.
fn vector(s: &Session, name: Option<String>) -> Result<String, Diagnostic> {
    let set = need_fields(s)?;
    let is = |n: &str| set.get(n).is_some_and(|f| f.is_vector());
    if let Some(n) = name {
        return if is(&n) {
            Ok(n)
        } else {
            Err(cannot(format!("the open mesh has no vector field {n}")))
        };
    }
    s.display
        .current_stream()
        .map(|k| s.display.streams[k].field.clone())
        .or_else(|| s.display.field.as_ref().map(|c| c.name.clone()))
        .filter(|n| is(n))
        .or_else(|| set.names().into_iter().find(|n| is(n)).map(str::to_string))
        .ok_or_else(|| cannot("the open mesh has no vector field to ride along"))
}

/// The longest line of set `stream` (from 1).
fn longest_of(s: &Session, stream: u32) -> Result<Track, Diagnostic> {
    let k = stream as usize;
    let sets = &s.display.streams;
    if k == 0 || k > sets.len() {
        return Err(bad(format!(
            "no streamline set {stream}; there are {}",
            sets.len()
        )));
    }
    let traced = s
        .display
        .stream_traces
        .as_ref()
        .and_then(|t| t.0.get(k - 1).cloned().flatten());
    let line = traced.and_then(|t| longest(&t.lines)).ok_or_else(|| {
        cannot(if s.probe_blocks.stream_job.is_some() {
            "the streamlines are still being traced; try again when they show".to_string()
        } else {
            format!("streamline set {stream} has no traced line")
        })
    })?;
    Ok(Track::Line {
        stream,
        line: line as u32 + 1,
    })
}

pub(crate) fn ride_set(input: Value, s: &mut Session) -> Run {
    let i: SetInput = parse(input)?;
    let of_a_set = i.stream.is_some() || i.line.is_some();
    let ways = [of_a_set, i.point.is_some(), i.route.is_some()];
    if ways.iter().filter(|g| **g).count() > 1 {
        return Err(bad(
            "give one of: a line of a streamline set, a point, a flight path (route)",
        ));
    }
    if i.field.is_some() && i.point.is_none() && i.route.is_none() {
        return Err(bad("field goes with a point or a flight path"));
    }
    // With nothing named and no streamlines, a flight path of your own is
    // what there is to ride along.
    let route = i.route.or_else(|| {
        let own = s.display.ride.is_none() && !of_a_set && i.point.is_none();
        let own = own && s.display.streams.is_empty();
        let k = crate::route::current(s).filter(|_| own)?;
        (s.display.routes[k].points.len() > 1).then_some(k as u32 + 1)
    });
    if route.is_none() && s.display.ride.is_none() {
        need_fields(s)?;
    }
    if let Some(Some(n)) = &i.value
        && !need_fields(s)?
            .get(n)
            .is_some_and(|f| f.location != murmel_engine::field::Location::Boundary)
    {
        return Err(cannot(format!(
            "the open mesh has no field {n} with values inside; field.list names them"
        )));
    }
    let old = s.display.clone();
    let track = if let Some(route) = route {
        let field = match i.field {
            Some(n) => Some(vector(s, Some(n))?),
            None => None,
        };
        Some(Track::Route { route, field })
    } else if let Some(point) = i.point {
        Some(Track::Through {
            field: vector(s, i.field)?,
            point,
        })
    } else if i.stream.is_some() || i.line.is_some() || s.display.ride.is_none() {
        if s.display.streams.is_empty() {
            // As Alt + L does: a seed line across the mesh.
            crate::stream::stream_set(json!({"new": true, "seed": "line"}), s)?;
            // A line that misses the passages: seeds all over a cut.
            if s.probe_blocks.stream_job.is_none() && longest_of(s, 1).is_err() {
                crate::stream::stream_set(json!({"stream": 1, "seed": "plane"}), s)?;
            }
        }
        let stream = i
            .stream
            .unwrap_or_else(|| s.display.current_stream().map_or(1, |k| k as u32 + 1));
        Some(match i.line {
            Some(line) => {
                let n = s
                    .display
                    .stream_traces
                    .as_ref()
                    .and_then(|t| t.0.get(stream.max(1) as usize - 1)?.as_ref())
                    .map_or(0, |t| t.lines.len());
                if line == 0 || line as usize > n {
                    return Err(bad(format!(
                        "streamline set {stream} has no line {line}; it has {n}"
                    )));
                }
                Track::Line { stream, line }
            }
            None => longest_of(s, stream)?,
        })
    } else {
        None
    };
    let mut ride = match (s.display.ride.take(), track) {
        (Some(r), None) => r,
        (Some(r), Some(track)) if r.track == track => r,
        // Another line: the stops were places on the one before.
        (Some(r), Some(track)) => Ride {
            track,
            how: r.how,
            stops: Vec::new(),
            object: r.object,
            value: r.value,
        },
        (None, Some(track)) => Ride {
            track,
            how: crate::defaults::fresh(s, Kind::Ride, How::default()),
            stops: Vec::new(),
            object: crate::defaults::fresh(s, Kind::RideObject, Rider::default()),
            value: None,
        },
        (None, None) => return Err(none()),
    };
    let h = &mut ride.how;
    h.view = i.view.unwrap_or(h.view);
    h.horizon = i.horizon.unwrap_or(h.horizon);
    h.pace = i.pace.unwrap_or(h.pace);
    h.seconds = i.seconds.unwrap_or(h.seconds);
    h.fov_deg = i.fov_deg.unwrap_or(h.fov_deg);
    h.follow = i.follow.unwrap_or(h.follow);
    h.wait = i.wait.unwrap_or(h.wait);
    h.hold = i.hold.unwrap_or(h.hold);
    h.readout = i.readout.unwrap_or(h.readout);
    if let Some(v) = i.value {
        ride.value = v;
    }
    let refused = ride.problem().map(bad);
    s.display.ride = Some(ride);
    let refused = refused.or_else(|| s.ride_way().err().map(cannot));
    if let Some(d) = refused {
        // As it was, a seed line added for it included.
        let redraw = s.display.streams != old.streams;
        s.display = old;
        if redraw {
            s.redraw();
        }
        return Err(d);
    }
    s.ride_follow(false);
    done(s)
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum To {
    Start,
    End,
    Next,
    Previous,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoInput {
    seconds: Option<f64>,
    share: Option<f64>,
    by: Option<f64>,
    stop: Option<u32>,
    to: Option<To>,
}

pub(crate) fn ride_go(input: Value, s: &mut Session) -> Run {
    let i: GoInput = parse(input)?;
    let given = [
        i.seconds.is_some(),
        i.share.is_some(),
        i.by.is_some(),
        i.stop.is_some(),
        i.to.is_some(),
    ];
    if given.iter().filter(|g| **g).count() > 1 {
        return Err(Diagnostic::new(
            "TOOL002",
            "give at most one of seconds, share, by, stop and to",
        ));
    }
    if [i.seconds, i.share, i.by]
        .iter()
        .flatten()
        .any(|x| !x.is_finite())
    {
        return Err(bad("the time or share must be finite"));
    }
    let how = s.display.ride.as_ref().ok_or_else(none)?.how;
    if let Some(n) = i.stop {
        stop_index(s, n)?;
    }
    let way = s.ride_start().map_err(cannot)?;
    let line = &way.timeline;
    if let Some(r) = &mut s.riding {
        if let Some(dt) = i.by {
            r.go_on(dt, line, &how);
        } else {
            let to = if let Some(t) = i.seconds {
                Some(t)
            } else if let Some(x) = i.share {
                Some(line.when(x.clamp(0.0, 1.0)))
            } else if let Some(n) = i.stop {
                line.stop_from(n as usize - 1)
            } else {
                i.to.map(|to| match to {
                    To::Start => 0.0,
                    To::End => line.total,
                    To::Next => line.neighbour(r.time, true),
                    To::Previous => line.neighbour(r.time, false),
                })
            };
            if let Some(t) = to {
                r.time = t.clamp(0.0, line.total);
                r.turn = [0.0, 0.0];
            }
        }
    }
    s.ride_look(&way);
    done(s)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayInput {
    playing: bool,
}

pub(crate) fn ride_play(input: Value, s: &mut Session) -> Run {
    let i: PlayInput = parse(input)?;
    if s.display.ride.is_none() {
        return Err(none());
    }
    let way = s.ride_start().map_err(cannot)?;
    if let Some(r) = &mut s.riding {
        if i.playing && r.time >= way.timeline.total {
            r.time = 0.0;
        }
        r.playing = i.playing;
    }
    s.ride_look(&way);
    done(s)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookInput {
    yaw_deg: Option<f64>,
    pitch_deg: Option<f64>,
    by: Option<[f64; 2]>,
    held: Option<bool>,
}

fn need_riding(s: &Session) -> Result<(), Diagnostic> {
    if s.display.ride.is_none() {
        return Err(none());
    }
    if s.riding.is_none() {
        return Err(Diagnostic::new(
            "RIDE001",
            "the ride is not under way; ride.go or ride.play starts it",
        ));
    }
    Ok(())
}

pub(crate) fn ride_look(input: Value, s: &mut Session) -> Run {
    let i: LookInput = parse(input)?;
    need_riding(s)?;
    let way = s.ride_way().map_err(cannot)?;
    let all = [
        i.yaw_deg,
        i.pitch_deg,
        i.by.map(|b| b[0]),
        i.by.map(|b| b[1]),
    ];
    if all.iter().flatten().any(|x| !x.is_finite()) {
        return Err(bad("the angles must be finite"));
    }
    if let Some(r) = &mut s.riding {
        let m = way.timeline.at(r.time);
        let now = r.looks(&m);
        let by = i.by.unwrap_or([0.0, 0.0]);
        let want = [
            i.yaw_deg.unwrap_or(now[0]) + by[0],
            (i.pitch_deg.unwrap_or(now[1]) + by[1]).clamp(-MAX_PITCH_DEG, MAX_PITCH_DEG),
        ];
        r.turn = [want[0] - m.turn[0], want[1] - m.turn[1]];
        r.held = i.held.unwrap_or(r.held);
    }
    s.ride_look(&way);
    done(s)
}

/// The stop numbered `n` (from 1).
fn stop_index(s: &Session, n: u32) -> Result<usize, Diagnostic> {
    let stops = s.display.ride.as_ref().map_or(0, |r| r.stops.len());
    if n == 0 || n as usize > stops {
        return Err(bad(format!("no stop {n}; the ride has {stops}")));
    }
    Ok(n as usize - 1)
}

/// The share the ride is at, and the stop it stands at.
fn here(s: &mut Session) -> Result<(f64, Option<usize>), Diagnostic> {
    need_riding(s)?;
    let way = s.ride_way().map_err(cannot)?;
    let m = way.timeline.at(s.riding.as_ref().map_or(0.0, |r| r.time));
    Ok((m.share, m.stop))
}

/// Add a stop at `at`, or find the one there; its index.
fn stop_at(s: &mut Session, at: f64) -> Result<usize, Diagnostic> {
    let ride = s.display.ride.as_mut().ok_or_else(none)?;
    if let Some(k) = ride
        .stops
        .iter()
        .position(|x| (x.at - at).abs() < SAME_PLACE)
    {
        return Ok(k);
    }
    if ride.stops.len() >= MAX_STOPS {
        return Err(bad(format!("a ride has at most {MAX_STOPS} stops")));
    }
    let hold = ride.how.hold;
    let k = ride.stops.partition_point(|x| x.at < at);
    ride.stops.insert(
        k,
        Stop {
            at,
            hold,
            looks: Vec::new(),
            circle: false,
        },
    );
    Ok(k)
}

/// Put the ride at stop `k`, `after` seconds into it, standing.
fn stand(s: &mut Session, k: usize, after: f64) -> Result<(), Diagnostic> {
    let way = s.ride_way().map_err(cannot)?;
    if let Some(r) = &mut s.riding {
        r.time = way.timeline.stop_from(k).unwrap_or(r.time) + after;
        r.turn = [0.0, 0.0];
        r.playing = false;
    }
    s.ride_look(&way);
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopInput {
    stop: Option<u32>,
    at: Option<f64>,
    hold: Option<f64>,
    circle: Option<bool>,
    #[serde(default)]
    remove: bool,
    #[serde(default)]
    all: bool,
}

pub(crate) fn ride_stop(input: Value, s: &mut Session) -> Run {
    let i: StopInput = parse(input)?;
    let old = s.display.ride.clone().ok_or_else(none)?;
    if i.all && !i.remove {
        return Err(bad("all goes with remove"));
    }
    let moving = s.riding.is_some();
    let k = match i.stop {
        Some(n) => Some(stop_index(s, n)?),
        None => None,
    };
    if i.remove {
        let k = match k {
            None if !i.all => match here(s)?.1 {
                Some(k) => Some(k),
                None => return Err(bad("the ride stands at no stop; name one")),
            },
            k => k,
        };
        if let Some(r) = &mut s.display.ride {
            match k {
                Some(k) if !i.all => {
                    r.stops.remove(k);
                }
                _ => r.stops.clear(),
            }
        }
        s.ride_follow(false);
        return done(s);
    }
    let new = k.is_none();
    let k = match k {
        Some(k) => k,
        None => {
            let at = match i.at {
                Some(at) => at,
                None => here(s)?.0,
            };
            if !(0.0..=1.0).contains(&at) {
                return Err(bad(format!("a stop at {at} is not a share of 0 to 1")));
            }
            stop_at(s, at)?
        }
    };
    let mut at = 0.0;
    if let Some(r) = &mut s.display.ride {
        let x = &mut r.stops[k];
        x.at = i.at.unwrap_or(x.at);
        x.hold = i.hold.unwrap_or(x.hold);
        x.circle = i.circle.unwrap_or(x.circle);
        at = x.at;
        r.sort();
    }
    if let Some(d) = s.display.ride.as_ref().and_then(Ride::problem).map(bad) {
        s.display.ride = Some(old);
        return Err(d);
    }
    // A stop put here is stood at; one changed from afar leaves the ride
    // where it is.
    let place = s
        .display
        .ride
        .as_ref()
        .and_then(|r| r.stops.iter().position(|x| x.at == at));
    if let (true, true, None, Some(k)) = (moving, new, i.at, place) {
        stand(s, k, 0.0)?;
    }
    s.ride_follow(false);
    let mut out = done(s)?;
    out["stop"] = json!(place.map(|k| k + 1));
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeepInput {
    stop: Option<u32>,
    view: Option<u32>,
    yaw_deg: Option<f64>,
    pitch_deg: Option<f64>,
    seconds: Option<f64>,
    #[serde(default)]
    turn: bool,
    #[serde(default)]
    remove: bool,
}

pub(crate) fn ride_keep(input: Value, s: &mut Session) -> Run {
    let i: KeepInput = parse(input)?;
    let old = s.display.ride.clone().ok_or_else(none)?;
    // Where the head looks, before a new stop shifts the times.
    let looks = match (s.ride_way(), &s.riding) {
        (Ok(w), Some(r)) => r.looks(&w.timeline.at(r.time)),
        _ => [0.0, 0.0],
    };
    let k = match i.stop {
        Some(n) => stop_index(s, n)?,
        None => match here(s)? {
            (_, Some(k)) => k,
            (_, None) if i.remove || i.view.is_some() => {
                return Err(bad("the ride stands at no stop; name one"));
            }
            // Looking at something on the way: a stop here.
            (at, None) => stop_at(s, at)?,
        },
    };
    let known = s
        .display
        .ride
        .as_ref()
        .map_or(0, |r| r.stops[k].looks.len());
    let v = match i.view {
        Some(n) if n == 0 || n as usize > known => {
            s.display.ride = Some(old);
            return Err(bad(format!(
                "stop {} has no view {n}; it has {known}",
                k + 1
            )));
        }
        Some(n) => n as usize - 1,
        None => known,
    };
    let hold = old.how.hold;
    let mut shown = None;
    if let Some(r) = &mut s.display.ride {
        let views = &mut r.stops[k].looks;
        if i.remove {
            if v < known {
                views.remove(v);
            } else {
                views.clear();
            }
        } else {
            let was = views.get(v).copied();
            let (yaw, pitch, held) = match was {
                Some(Glance::View {
                    yaw_deg,
                    pitch_deg,
                    seconds,
                }) => (yaw_deg, pitch_deg, seconds),
                _ => (looks[0], looks[1], hold),
            };
            let turned = i.turn || matches!(was, Some(Glance::Turn { .. }));
            let g = if turned {
                Glance::Turn {
                    seconds: i.seconds.unwrap_or(was.map_or(TURN, |g| g.seconds())),
                }
            } else {
                Glance::View {
                    yaw_deg: i.yaw_deg.unwrap_or(yaw),
                    pitch_deg: i.pitch_deg.unwrap_or(pitch),
                    seconds: i.seconds.unwrap_or(held),
                }
            };
            if v < views.len() {
                views[v] = g;
            } else if views.len() < MAX_LOOKS {
                views.push(g);
            } else {
                s.display.ride = Some(old);
                return Err(bad(format!("a stop has at most {MAX_LOOKS} views")));
            }
            shown = Some(view_after(&r.stops[k], v));
        }
    }
    if let Some(d) = s.display.ride.as_ref().and_then(Ride::problem).map(bad) {
        s.display.ride = Some(old);
        return Err(d);
    }
    // Kept from the ride: it stands where the view has just been turned to,
    // so the picture stays as it is.
    match shown {
        Some(after) if s.riding.is_some() && i.stop.is_none() => stand(s, k, after)?,
        _ => s.ride_follow(false),
    }
    let mut out = done(s)?;
    out["stop"] = json!(k + 1);
    if shown.is_some() {
        out["view"] = json!(v + 1);
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectInput {
    shown: Option<bool>,
    shape: Option<Shape>,
    path: Option<std::path::PathBuf>,
    nose: Option<Axis>,
    top: Option<Axis>,
    size: Option<f64>,
    /// `null`: as the object comes.
    #[serde(default, deserialize_with = "given")]
    color: Option<Option<Rgb>>,
    #[serde(default, deserialize_with = "given")]
    material: Option<Option<Preset>>,
}

/// A value given, `null` too.
pub(crate) fn given<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

pub(crate) fn ride_object(input: Value, s: &mut Session) -> Run {
    let i: ObjectInput = parse(input)?;
    let mut o = s.display.ride.as_ref().ok_or_else(none)?.object.clone();
    if i.shape.is_some() && i.path.is_some() {
        return Err(bad("give a shape or the path of a file, not both"));
    }
    let chosen = i.shape.is_some() || i.path.is_some();
    let mut guessed = false;
    if let Some(shape) = i.shape {
        o.shape = shape;
        o.own = None;
    }
    if let Some(path) = &i.path {
        let (own, guess) = s
            .rider_file(path)
            .map_err(|m| Diagnostic::new("RIDE004", m))?;
        guessed = guess && i.nose.is_none();
        o.own = Some(own);
    }
    if i.nose.is_some() || i.top.is_some() {
        let own = o.own.as_mut().ok_or_else(|| {
            bad("nose and top go with a file of your own; the built-in objects know theirs")
        })?;
        own.nose = i.nose.unwrap_or(own.nose);
        own.top = i.top.unwrap_or(if own.nose.along(own.top) {
            own.nose.up()
        } else {
            own.top
        });
    }
    // Something just chosen is meant to be seen.
    o.shown = i.shown.unwrap_or(o.shown || chosen);
    o.size = i.size.unwrap_or(o.size);
    o.color = i.color.unwrap_or(o.color);
    o.material = i.material.unwrap_or(o.material);
    if let Some(why) = o.problem() {
        return Err(bad(why));
    }
    let said = (i.nose.is_some() || i.top.is_some())
        .then(|| o.own.clone())
        .flatten();
    let old = s
        .display
        .ride
        .as_mut()
        .map(|r| std::mem::replace(&mut r.object, o));
    s.rider_read();
    // A file just chosen that cannot be drawn changes nothing.
    if (chosen || said.is_some())
        && let Some(why) = s.rider_problem().map(str::to_string)
    {
        if let (Some(r), Some(old)) = (&mut s.display.ride, old) {
            r.object = old;
        }
        return Err(Diagnostic::new("RIDE004", why));
    }
    if let Some(own) = said {
        s.note_rider(&own);
    }
    s.ride_follow(false);
    let mut out = done(s)?;
    out["guessed"] = json!(guessed);
    out["files"] = json!(s.rider_files());
    Ok(out)
}

pub(crate) fn ride_end(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        #[serde(default)]
        stay: bool,
    }
    let i: Input = parse(input)?;
    need_riding(s)?;
    s.ride_end(!i.stay);
    done(s)
}

pub(crate) fn ride_clear(input: Value, s: &mut Session) -> Run {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {}
    let _: Input = parse(input)?;
    if s.display.ride.is_none() {
        return Err(none());
    }
    s.ride_end(true);
    s.display.ride = None;
    done(s)
}

// ---- schemas ------------------------------------------------------------

pub(crate) fn ride_set_schema() -> Value {
    object(
        json!({
            "stream": {"type": "integer", "minimum": 1, "description": "The streamline set (stream:1 is the first; default the current one; without any, one is added on a seed line)"},
            "line": {"type": "integer", "minimum": 1, "description": "The line of the set, from 1 (default its longest)"},
            "point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Instead: ride the line through this point, traced both ways"},
            "route": {"type": "integer", "minimum": 1, "description": "Instead: ride along this flight path of your own (route.set, route.point), from 1"},
            "field": {"type": "string", "description": "The vector field of the line through the point (default the current set's, else the field shown, else the file's first), or the one whose speed a flight path has (default the file's first)"},
            "view": {"enum": ["behind", "nose"], "description": "From behind the place the ride has come to (default), or from it looking ahead"},
            "horizon": {"enum": ["level", "bank"], "description": "Keep the horizon level (default), or lean into the bends"},
            "pace": {"enum": ["flow", "constant"], "description": "As fast as the flow, at least 30 % of its mean along the line (default), or even"},
            "seconds": {"type": "number", "minimum": MIN_SECONDS, "maximum": MAX_SECONDS, "description": "How long the ride moves (default 30); stops come on top, tight bends can make it longer"},
            "fov_deg": {"type": "number", "minimum": MIN_FOV_DEG, "maximum": MAX_FOV_DEG, "description": "Vertical field of view (default 65)"},
            "follow": {"type": "number", "minimum": MIN_FOLLOW, "maximum": MAX_FOLLOW, "description": "How far behind the view follows, in passage widths (default 0.75)"},
            "wait": {"type": "boolean", "description": "In the window: stand at every stop until you go on (default false: the stops' seconds)"},
            "hold": {"type": "number", "minimum": 0, "maximum": MAX_HOLD, "description": "Seconds a new stop and a newly kept view are held (default 2)"},
            "readout": {"type": "boolean", "description": "Show the speed, the distance come and a field's value there, in the window and in movies (default true)"},
            "value": {"type": ["string", "null"], "description": "The field of the readout, a vector's magnitude; null (default): the one shown, else the pressure, else the file's first scalar"}
        }),
        &[],
    )
}

pub(crate) fn ride_go_schema() -> Value {
    object(
        json!({
            "seconds": {"type": "number", "description": "Seconds after the start, stops included"},
            "share": {"type": "number", "minimum": 0, "maximum": 1, "description": "A place, as a share of the line's length"},
            "by": {"type": "number", "description": "Seconds on (negative: back)"},
            "stop": {"type": "integer", "minimum": 1, "description": "The begin of this stop"},
            "to": {"enum": ["start", "end", "next", "previous"], "description": "The start, the end, or the next or previous stop"}
        }),
        &[],
    )
}

pub(crate) fn ride_play_schema() -> Value {
    object(
        json!({"playing": {"type": "boolean", "description": "Fly or stand (the window flies; the command line moves with ride.go)"}}),
        &["playing"],
    )
}

pub(crate) fn ride_look_schema() -> Value {
    object(
        json!({
            "yaw_deg": {"type": "number", "description": "Turn from the way ahead, to the left"},
            "pitch_deg": {"type": "number", "minimum": -MAX_PITCH_DEG, "maximum": MAX_PITCH_DEG, "description": "Up from the way ahead"},
            "by": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "Turn on by [yaw, pitch]"},
            "held": {"type": "boolean", "description": "Hold the head there while the ride goes on; false lets it turn back"}
        }),
        &[],
    )
}

pub(crate) fn ride_stop_schema() -> Value {
    object(
        json!({
            "stop": {"type": "integer", "minimum": 1, "description": "The stop to change (default: a new one)"},
            "at": {"type": "number", "minimum": 0, "maximum": 1, "description": "Its place, as a share of the line's length (a new stop: default where the ride is)"},
            "hold": {"type": "number", "minimum": 0, "maximum": MAX_HOLD, "description": "Seconds it stands when it has no views"},
            "circle": {"type": "boolean", "description": "The view goes round the place instead of turning on the spot"},
            "remove": {"type": "boolean", "description": "Remove the stop (default the one the ride stands at)"},
            "all": {"type": "boolean", "description": "With remove: every stop"}
        }),
        &[],
    )
}

pub(crate) fn ride_keep_schema() -> Value {
    object(
        json!({
            "stop": {"type": "integer", "minimum": 1, "description": "The stop (default the one the ride stands at; between stops a new one is made there)"},
            "view": {"type": "integer", "minimum": 1, "description": "The view of the stop to change or remove (default: a new one)"},
            "yaw_deg": {"type": "number", "description": "Turn from the way ahead, to the left (default where the head looks now)"},
            "pitch_deg": {"type": "number", "minimum": -MAX_PITCH_DEG, "maximum": MAX_PITCH_DEG, "description": "Up from the way ahead (default where the head looks now)"},
            "seconds": {"type": "number", "minimum": 0, "maximum": MAX_HOLD, "description": format!("How long the view is held (default the ride's hold), or the turn takes (from {MIN_TURN}, default {TURN})")},
            "turn": {"type": "boolean", "description": "All the way round once instead of a view"},
            "remove": {"type": "boolean", "description": "Remove the view, or every view of the stop"}
        }),
        &[],
    )
}

pub(crate) fn ride_object_schema() -> Value {
    let axes = Axis::ALL.map(Axis::key);
    object(
        json!({
            "shown": {"type": "boolean", "description": "Whether it flies in front (default true; from the nose it is never drawn)"},
            "shape": {"enum": Shape::ALL.map(Shape::key), "description": "One of the objects MurmelCraft brings (default the jet)"},
            "path": {"type": "string", "description": "Instead: an STL or STEP file of your own"},
            "nose": {"enum": axes, "description": "Which way the nose of the file points (default as said before for this file, else along its longest side)"},
            "top": {"enum": axes, "description": "Which way is up in the file (default as said before, else +z)"},
            "size": {"type": "number", "minimum": MIN_SIZE, "maximum": MAX_SIZE, "description": "A factor on the size that suits the passage (default 1)"},
            "color": {"type": ["string", "null"], "description": "#RRGGBB; null: as the object comes"},
            "material": {"enum": Preset::ALL.iter().map(|p| json!(p.key())).chain([Value::Null]).collect::<Vec<_>>(), "description": "As in render.material; null: as the object comes"}
        }),
        &[],
    )
}

pub(crate) fn ride_end_schema() -> Value {
    object(
        json!({"stay": {"type": "boolean", "description": "Keep the view where the ride is (default: back to the view before)"}}),
        &[],
    )
}

pub(crate) fn ride_clear_schema() -> Value {
    object(json!({}), &[])
}

#[cfg(test)]
mod tests {
    use super::{readout_text, three};
    use std::path::Path;

    use murmel_engine::{Session, Tokens};
    use serde_json::{Value, json};

    use crate::{Envelope, call};

    fn channel() -> Session {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/vtkhdf/channel_fields.vtkhdf");
        ok(call("mesh.open", json!({ "path": path }), &mut s));
        s
    }

    fn ok(e: Envelope) -> Value {
        assert!(e.ok(), "{}: {:?}", e.tool, e.diagnostics);
        e.result
    }

    fn code(e: &Envelope) -> String {
        e.diagnostics
            .first()
            .map(|d| d.code.to_string())
            .unwrap_or_default()
    }

    fn inside(s: &Session) -> bool {
        s.mesh
            .as_ref()
            .unwrap()
            .locate(s.camera.eye().into())
            .is_some()
    }

    /// Invariant: a ride is set without any streamline (one is added),
    /// along the longest line, along a line named or through a point; the
    /// view stays inside the mesh all the way; leaving puts the view
    /// before it back; a line or point that is not there is refused and
    /// changes nothing. Breaks when the way and the mesh do not belong
    /// together; the engine's tests know no real mesh.
    #[test]
    fn a_ride_flies_through_the_mesh_and_back() {
        let mut s = channel();
        assert_eq!(code(&call("ride.go", json!({}), &mut s)), "RIDE001");
        let before = s.camera.clone();
        let r = ok(call("ride.set", json!({"seconds": 10}), &mut s));
        assert_eq!(s.display.streams.len(), 1);
        assert_eq!(r["ride"]["speed_known"], true, "{r}");
        let total = r["ride"]["seconds_total"].as_f64().unwrap();
        assert!((total - 10.0).abs() < 0.5, "{total}");
        assert!(r["riding"].is_null());
        assert_eq!(s.camera, before, "setting a ride does not start it");
        for through in [
            json!({}),
            json!({"line": 1}),
            json!({"point": s.mesh.as_ref().unwrap().mesh.bounds().center()}),
        ] {
            let r = ok(call("ride.set", through.clone(), &mut s));
            let total = r["ride"]["seconds_total"].as_f64().unwrap();
            for k in 0..=20 {
                let t = total * k as f64 / 20.0;
                ok(call("ride.go", json!({ "seconds": t }), &mut s));
                assert!(inside(&s), "{through} at {t}: {:?}", s.camera.eye());
            }
        }
        let r = ok(call("ride.end", json!({}), &mut s));
        assert!(r["riding"].is_null());
        assert_eq!(s.camera, before);

        let kept = s.display.clone();
        for (input, want) in [
            (json!({"point": [1e6, 0.0, 0.0]}), "RIDE003"),
            (json!({"line": 5000}), "RIDE002"),
            (json!({"stream": 3}), "RIDE002"),
            (json!({"seconds": 0}), "RIDE002"),
            (json!({"point": [0, 0, 0], "line": 1}), "RIDE002"),
            (json!({"point": [0, 0, 0], "field": "p"}), "RIDE003"),
        ] {
            let e = call("ride.set", input.clone(), &mut s);
            assert_eq!(code(&e), want, "{input}");
            assert_eq!(s.display, kept, "{input}");
        }
    }

    /// Invariant: a stop put where the ride is stands there; a view kept
    /// from there leaves the picture as it is and shows again when the
    /// ride comes by; stops are changed, sorted and removed; each change
    /// is one undo step that leaves the ride under way. Breaks when a kept
    /// view is taken from the wrong moment, the ride jumps when a stop is
    /// added before it, or undo loses the ride.
    #[test]
    fn stops_and_views_are_kept_where_you_are() {
        let mut s = channel();
        ok(call("ride.set", json!({}), &mut s));
        ok(call("ride.go", json!({"share": 0.6}), &mut s));
        let r = ok(call("ride.stop", json!({"circle": false}), &mut s));
        assert_eq!(r["stop"], 1);
        assert_eq!(r["riding"]["stop"], 1);
        assert_eq!(r["riding"]["playing"], false);
        ok(call(
            "ride.look",
            json!({"yaw_deg": 70, "pitch_deg": -15}),
            &mut s,
        ));
        let seen = s.camera.clone();
        let r = ok(call("ride.keep", json!({"seconds": 3}), &mut s));
        assert_eq!(r["view"], 1);
        assert!(
            s.camera.looks_as(&seen) || {
                let d = s.camera.to_eye().distance(seen.to_eye());
                d < 1e-6
            }
        );
        let r = ok(call("ride.keep", json!({"turn": true}), &mut s));
        assert_eq!(r["ride"]["stops"][0]["looks"][1]["turn"]["seconds"], 8.0);

        // A stop before it, set from afar, moves nothing.
        let at = s.camera.clone();
        let r = ok(call("ride.stop", json!({"at": 0.3, "hold": 1.5}), &mut s));
        assert_eq!(r["stop"], 1);
        assert_eq!(r["riding"]["stop"], 2);
        assert!(s.camera.to_eye().distance(at.to_eye()) < 1e-6);
        // It comes by again.
        ok(call("ride.go", json!({"stop": 2}), &mut s));
        let from = r["ride"]["stops"][1]["time"].as_f64().unwrap();
        ok(call("ride.go", json!({"seconds": from + 2.5}), &mut s));
        assert!(s.camera.to_eye().distance(seen.to_eye()) < 1e-6);

        assert_eq!(
            code(&call("ride.stop", json!({"stop": 9}), &mut s)),
            "RIDE002"
        );
        assert_eq!(
            code(&call("ride.keep", json!({"stop": 1, "view": 1}), &mut s)),
            "RIDE002"
        );
        ok(call(
            "ride.stop",
            json!({"stop": 1, "remove": true}),
            &mut s,
        ));
        assert_eq!(s.display.ride.as_ref().unwrap().stops.len(), 1);
        ok(call("journal.undo", json!({}), &mut s));
        assert_eq!(s.display.ride.as_ref().unwrap().stops.len(), 2);
        assert!(s.riding.is_some());
        // The steps of a ride keep your own view, not the ride's.
        let own = s.own_camera().clone();
        ok(call("ride.end", json!({}), &mut s));
        assert_eq!(s.camera, own);
        ok(call("journal.undo", json!({}), &mut s));
        assert_eq!(s.camera, own);
        ok(call("ride.go", json!({}), &mut s));
        // Another line takes the stops with it.
        ok(call("ride.set", json!({"line": 2}), &mut s));
        assert!(s.display.ride.as_ref().unwrap().stops.is_empty());
        ok(call("ride.clear", json!({}), &mut s));
        assert!(s.riding.is_none() && s.display.ride.is_none());
    }

    /// Invariant: a tool that moves the view ends the ride and its own
    /// view stays; one that does not leaves the ride under way; removing
    /// the set ridden ends it; a set removed before it moves its number.
    /// Breaks when the ride takes the view back from the person.
    #[test]
    fn the_ride_gives_way_to_other_views() {
        let mut s = channel();
        for _ in 0..2 {
            ok(call(
                "stream.set",
                json!({"new": true, "seed": "line", "count": 5}),
                &mut s,
            ));
        }
        ok(call("ride.set", json!({"stream": 2}), &mut s));
        ok(call("ride.go", json!({"share": 0.5}), &mut s));
        assert!(s.display.ride_draw.is_some());
        ok(call(
            "display.render_mode",
            json!({"mode": "shaded"}),
            &mut s,
        ));
        ok(call(
            "view.set_camera",
            json!({"projection": "orthographic"}),
            &mut s,
        ));
        assert!(s.riding.is_some() && inside(&s));
        assert!(!s.camera.is_orthographic());
        ok(call("stream.clear", json!({"stream": 1}), &mut s));
        assert!(s.riding.is_some());
        let r = ok(call("ride.go", json!({}), &mut s));
        assert_eq!(r["ride"]["line_ridden"]["stream"], 1);
        ok(call("view.standard", json!({"view": "front"}), &mut s));
        assert!(s.riding.is_none() && s.display.ride_draw.is_none());
        assert_eq!(s.camera.standard().map(|v| v.name()), Some("front".into()));
        ok(call("ride.go", json!({}), &mut s));
        ok(call("stream.clear", json!({}), &mut s));
        assert!(s.riding.is_none() && s.display.ride.is_none());
    }

    /// Invariant: the jet flies in front at the place of the ride, nose
    /// along the way, and never in the view from the nose; a file of your
    /// own is turned as you say, remembered for the next time, comes back
    /// from a session file whose folder moved, and one that is gone leaves
    /// the shape flying and says so; undo brings the object before back.
    /// Breaks when the object follows the view instead of the way, or a
    /// lost file takes the ride with it.
    #[test]
    fn an_object_flies_in_front() {
        let dir = std::env::temp_dir().join(format!("murmel-rider-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("case")).unwrap();
        let stl = dir.join("case/own.stl");
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/stl/cylinder.stl");
        std::fs::copy(fixture, &stl).unwrap();
        let mut s = channel();
        s.config_dir = Some(dir.join("settings"));
        s.remember_recent = true;
        assert_eq!(code(&call("ride.object", json!({}), &mut s)), "RIDE001");
        ok(call("ride.set", json!({}), &mut s));
        let r = ok(call("ride.go", json!({"share": 0.5}), &mut s));
        let (place, o) = (&r["riding"]["place"], &r["riding"]["object"]);
        assert_eq!(&o["at"], place);
        let ahead = -s.camera.to_eye();
        let nose: [f64; 3] = serde_json::from_value(o["nose"].clone()).unwrap();
        assert!(ahead.dot(nose.into()) > 0.9, "{nose:?} {ahead}");
        assert!(o["length"].as_f64().unwrap() > 0.0);
        ok(call("ride.set", json!({"view": "nose"}), &mut s));
        assert!(s.rider_drawn().is_none());
        ok(call("ride.set", json!({"view": "behind"}), &mut s));

        for (input, want) in [
            (json!({"size": 9.0}), "RIDE002"),
            (json!({"nose": "+x"}), "RIDE002"),
            (json!({"shape": "dart", "path": stl}), "RIDE002"),
            (json!({"path": dir.join("none.stl")}), "RIDE004"),
        ] {
            assert_eq!(code(&call("ride.object", input, &mut s)), want);
            assert!(s.display.ride.as_ref().unwrap().object.own.is_none());
        }
        let r = ok(call("ride.object", json!({ "path": stl }), &mut s));
        assert_eq!(r["guessed"], true);
        ok(call(
            "ride.object",
            json!({"nose": "-y", "top": "+x", "size": 1.5}),
            &mut s,
        ));
        ok(call("ride.object", json!({"shape": "dart"}), &mut s));
        let r = ok(call("ride.object", json!({ "path": stl }), &mut s));
        assert_eq!(r["guessed"], false, "said once is remembered");
        assert_eq!(r["ride"]["object"]["own"]["nose"], "-y");
        assert_eq!(r["files"], json!([stl]));
        ok(call("journal.undo", json!({}), &mut s));
        let object = |s: &Session| s.display.ride.as_ref().unwrap().object.clone();
        assert!(object(&s).own.is_none());
        ok(call("journal.redo", json!({}), &mut s));

        let file = dir.join("case/ride.murmel");
        ok(call("session.save", json!({ "path": file }), &mut s));
        std::fs::rename(dir.join("case"), dir.join("moved")).unwrap();
        let load = |file: &Path| {
            let mut t = Session::new(Tokens::builtin().unwrap());
            t.config_dir = None;
            let r = ok(call("session.load", json!({ "path": file }), &mut t));
            ok(call("ride.go", json!({"share": 0.5}), &mut t));
            (t, r)
        };
        let (t, _) = load(&dir.join("moved/ride.murmel"));
        assert_eq!(object(&t).own.unwrap().path, dir.join("moved/own.stl"));
        assert!(t.rider_problem().is_none());
        let drawn = t.rider_drawn().unwrap().model.positions.len();
        std::fs::remove_file(dir.join("moved/own.stl")).unwrap();
        let (t, r) = load(&dir.join("moved/ride.murmel"));
        assert!(r.to_string().contains("ride_object:"), "{r}");
        assert!(t.rider_problem().is_some());
        let instead = t.rider_drawn().unwrap().model.positions.len();
        assert!(instead > drawn, "the dart flies instead");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant: the readout gives the flow's speed, the distance come and
    /// the field at the place of the ride, by itself the pressure when
    /// only the speed is shown, else the field shown or named; it is
    /// switched off by `readout`. Breaks when the values of another line
    /// or place are read, or an old field stays after a change.
    #[test]
    fn the_readout_tells_the_values_at_the_place() {
        let mut s = channel();
        ok(call("ride.set", json!({}), &mut s));
        let r = ok(call("ride.go", json!({"share": 0.6}), &mut s));
        let (now, out) = (&r["riding"], &r["riding"]["readout"]);
        assert_eq!(out["speed"]["value"], now["speed"]);
        assert_eq!(out["distance"]["value"], now["distance"]);
        assert_eq!(out["value"]["name"], "pressure");
        // What a probe reads there; the way is a smoothed line.
        let place: [f64; 3] = serde_json::from_value(now["place"].clone()).unwrap();
        let m = s.mesh.as_ref().unwrap();
        let cell = murmel_engine::measure::locate(&m.mesh, place).unwrap() as usize;
        let of = |s: &Session, name: &str| {
            let m = s.mesh.as_ref().unwrap();
            let c = murmel_engine::field::Component::Magnitude;
            m.fields.probe_value(&m.mesh, name, c, cell, place).unwrap()
        };
        let (lo, hi) = m
            .fields
            .get("pressure")
            .unwrap()
            .range(Default::default())
            .unwrap();
        let near = (out["value"]["value"].as_f64().unwrap() - of(&s, "pressure")).abs();
        assert!(near < 0.05 * (hi - lo), "{near} of {lo} to {hi}");
        let i18n = crate::export::i18n().unwrap();
        let text = readout_text(&s, &i18n).unwrap();
        assert!(
            text.contains("Speed") && text.contains("Distance"),
            "{text}"
        );
        assert!(text.contains("pressure"), "{text}");

        let r = ok(call("ride.set", json!({"value": "velocity"}), &mut s));
        let named = &r["riding"]["readout"]["value"];
        assert_eq!(named["name"], "|velocity|");
        assert_eq!(named["value"], r["riding"]["speed"]);
        assert_eq!(
            code(&call("ride.set", json!({"value": "none"}), &mut s)),
            "RIDE003"
        );
        ok(call(
            "ride.set",
            json!({"value": null, "readout": false}),
            &mut s,
        ));
        assert!(s.ride_reading().is_none() && readout_text(&s, &i18n).is_none());
        assert_eq!(three(0.012345), "0.0123");
        assert_eq!(three(101973.6), "101974");
        assert_eq!(three(-2.0), "\u{2212}2.00");
    }

    /// Invariant: a movie of the ride goes from its start to its end, each
    /// stop for its seconds, looking round there and not moving, also when
    /// the ride waits at its stops in the window; the readout is drawn;
    /// and nothing of the session changes, neither off the ride nor on it.
    /// Breaks when a movie waits, leaves the head turned or the ride
    /// where the movie ended.
    #[test]
    fn a_movie_of_the_ride_stops_and_looks_around() {
        let dir = std::env::temp_dir().join(format!("murmel-ride-movie-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = channel();
        let movie = |name: &str, more: Value| {
            let mut v = json!({"path": dir.join(name), "motion": "ride", "fps": 4,
                               "width": 160, "height": 90, "legend": false, "axes": false});
            for (k, x) in more.as_object().unwrap() {
                v[k] = x.clone();
            }
            v
        };
        let none = call("export.movie", movie("none", json!({})), &mut s);
        assert_eq!(code(&none), "RIDE001");
        ok(call(
            "ride.set",
            json!({"seconds": 2, "wait": true, "pace": "constant"}),
            &mut s,
        ));
        ok(call("ride.stop", json!({"at": 0.5}), &mut s));
        ok(call(
            "ride.keep",
            json!({"stop": 1, "yaw_deg": 90, "seconds": 2}),
            &mut s,
        ));
        let bad = call("export.movie", movie("bad", json!({"seconds": 3})), &mut s);
        assert_eq!(code(&bad), "TOOL002");

        let (camera, display) = (s.camera.clone(), s.display.clone());
        let r = ok(call("export.movie", movie("a", json!({})), &mut s));
        let total = r["motion"]["seconds"].as_f64().unwrap();
        let frames = r["frames"].as_u64().unwrap() as usize;
        assert_eq!(frames, (total * 4.0).round() as usize);
        assert_eq!(r["readout"], true);
        assert!(s.riding.is_none());
        assert_eq!((&s.camera, &s.display.ride), (&camera, &display.ride));
        assert_eq!(s.display.ride_draw, display.ride_draw);
        let png = |name: &str, k: usize| {
            std::fs::read(dir.join(format!("{name}/frame-{:05}.png", k + 1))).unwrap()
        };
        let stop = &r["motion"]["stops"][0];
        let (from, long) = (
            stop["time"].as_f64().unwrap(),
            stop["seconds"].as_f64().unwrap(),
        );
        // In the middle of the view kept: two frames alike, and neither
        // the view on the way in.
        let at = |t: f64| (t / total * (frames - 1) as f64).round() as usize;
        let mid = at(from + 0.5 * long);
        assert_eq!(png("a", mid), png("a", mid + 1), "it stands and looks");
        assert_ne!(png("a", at(from)), png("a", mid), "with the head turned");

        // On the ride: it stays where it is, and without the readout.
        ok(call("ride.go", json!({"share": 0.3}), &mut s));
        let (riding, camera) = (s.riding.clone(), s.camera.clone());
        let r = ok(call(
            "export.movie",
            movie("b", json!({"readout": false})),
            &mut s,
        ));
        assert_eq!(r["readout"], false);
        assert_eq!((&s.riding, &s.camera), (&riding, &camera));
        assert_eq!(s.display.ride, display.ride, "the readout stays on");
        assert_ne!(png("a", mid), png("b", mid), "the readout was drawn");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant (session format 1.49): a ride with its stops comes back
    /// from a session file and gives the same views; new rides start from
    /// your defaults. Breaks when a value is not saved or a default not
    /// taken.
    #[test]
    fn a_ride_is_saved_and_starts_from_your_defaults() {
        let dir = std::env::temp_dir().join(format!("murmel-ride-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = channel();
        s.config_dir = Some(dir.clone());
        ok(call(
            "settings.set_default",
            json!({"kind": "ride", "values": {"horizon": "bank", "seconds": 12.0}}),
            &mut s,
        ));
        assert!(
            !call(
                "settings.set_default",
                json!({"kind": "ride", "values": {"fov_deg": 200.0}}),
                &mut s,
            )
            .ok()
        );
        ok(call("ride.set", json!({"wait": true}), &mut s));
        ok(call(
            "ride.stop",
            json!({"at": 0.5, "circle": true}),
            &mut s,
        ));
        ok(call(
            "ride.keep",
            json!({"stop": 1, "yaw_deg": 120, "pitch_deg": 10}),
            &mut s,
        ));
        let how = s.display.ride.as_ref().unwrap().how;
        assert_eq!(how.seconds, 12.0);
        let file = dir.join("ride.murmel");
        ok(call("session.save", json!({ "path": file }), &mut s));
        let mut t = Session::new(Tokens::builtin().unwrap());
        t.config_dir = None;
        ok(call("session.load", json!({ "path": file }), &mut t));
        assert_eq!(t.display.ride, s.display.ride);
        for x in [1.0, 6.0, 8.5] {
            ok(call("ride.go", json!({ "seconds": x }), &mut s));
            ok(call("ride.go", json!({ "seconds": x }), &mut t));
            assert!(s.camera.eye().distance(t.camera.eye()) < 1e-9);
            assert!(s.camera.to_eye().distance(t.camera.to_eye()) < 1e-9);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
