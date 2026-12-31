//! The tools of flight paths of your own ([`murmel_engine::route`],
//! docs/streamline-ride.md): `route.set` makes a path or changes it,
//! `route.point` adds, moves and removes its points, `route.shape` sets
//! them as a line, a circle or a spiral, `route.load` reads them from a
//! file and `route.save` writes one, `route.record` takes over a flight you
//! flew yourself, `route.clear` removes it. `ride.set` with `route` flies
//! along it.

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::defaults::Kind;
use murmel_engine::geometry::{OwnScale, scale_into};
use murmel_engine::ride::Track;
use murmel_engine::route::{Look, MAX_HEIGHT, MAX_POINTS, MAX_ROUTES, Route, Shape, length};
use murmel_engine::route_file;
use murmel_engine::route_record::{MAX_PLACES, MAX_SECONDS, MAX_SMOOTH, Recording, path_of};
use murmel_engine::route_shape::{MAX_TURNS, Sizes, openings, patch_middle};
use murmel_mesh::units::Units;
use murmel_mesh::{Bounds, PatchRole};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ride::given;
use crate::tools::{finite, need_view, object, parse};
use crate::{Diagnostic, Run};

fn bad(m: impl Into<String>) -> Diagnostic {
    Diagnostic::new("ROUTE002", m)
}

/// The path that is meant when none is named: the one the ride goes
/// along, else the last.
pub fn current(s: &Session) -> Option<usize> {
    let n = s.display.routes.len();
    match s.display.ride.as_ref().map(|r| &r.track) {
        Some(Track::Route { route, .. }) if (*route as usize) <= n => Some(*route as usize - 1),
        _ => n.checked_sub(1),
    }
}

/// The path `n` names (from 1), else the current one.
fn index(s: &Session, n: Option<u32>) -> Result<Option<usize>, Diagnostic> {
    let have = s.display.routes.len();
    match n {
        Some(n) if n >= 1 && n as usize <= have => Ok(Some(n as usize - 1)),
        Some(n) => Err(Diagnostic::new(
            "ROUTE001",
            format!("no flight path {n}; there are {have}"),
        )),
        None => Ok(current(s)),
    }
}

/// Path `k` as the results list it.
pub(crate) fn route_json(s: &mut Session, k: usize) -> Value {
    let marks = s.route_marks(k);
    let Some(r) = s.display.routes.get(k) else {
        return Value::Null;
    };
    json!({
        "route": k + 1,
        "name": r.name,
        "points": r.points,
        "closed": r.closed,
        "shown": r.shown,
        "height": r.height,
        "shape": r.shape,
        "look": look_json(r.look),
        "looks_at": r.target(),
        "aims": r.aims,
        "length": length(&r.curve().0),
        "through_walls": marks
            .parts
            .iter()
            .zip(&marks.at)
            .map(|(p, at)| json!({"from": p[0], "to": p[1], "at": at}))
            .collect::<Vec<_>>(),
    })
}

fn look_json(l: Look) -> Value {
    match l {
        Look::Ahead => json!("ahead"),
        Look::Center => json!("center"),
        Look::At(p) => json!(p),
        Look::Flown => json!("flown"),
    }
}

/// `look` as the tools take it: a word or a place.
#[derive(Deserialize)]
#[serde(untagged)]
enum LookInput {
    Word(String),
    At([f64; 3]),
}

impl LookInput {
    fn look(self) -> Result<Look, Diagnostic> {
        match self {
            LookInput::At(p) => Ok(Look::At(p)),
            LookInput::Word(w) => match w.as_str() {
                "ahead" => Ok(Look::Ahead),
                "center" => Ok(Look::Center),
                "flown" => Ok(Look::Flown),
                _ => Err(bad(format!(
                    "look {w}: say ahead, center, flown or a place [x, y, z]"
                ))),
            },
        }
    }
}

fn result(s: &mut Session, k: usize) -> Value {
    json!({"route": route_json(s, k), "routes": s.display.routes.len()})
}

/// A new path of your defaults, without points; refused beyond the most.
fn fresh(s: &Session) -> Result<Route, Diagnostic> {
    if s.display.routes.len() >= MAX_ROUTES {
        return Err(bad(format!("there are {MAX_ROUTES} flight paths already")));
    }
    Ok(crate::defaults::fresh(s, Kind::Route, Route::default()))
}

/// The path that points from elsewhere go into: the one named, else the
/// current one when it is empty, else a new one. Points set by hand and
/// shapes are left alone unless their path is named.
fn own_place(s: &Session, new: bool, route: Option<u32>) -> Result<(usize, Route), Diagnostic> {
    let k = match (new, route) {
        (true, _) => None,
        (_, Some(_)) => index(s, route)?,
        _ => current(s).filter(|k| s.display.routes[*k].points.is_empty()),
    };
    Ok(match k {
        Some(k) => (k, s.display.routes[k].clone()),
        None => (s.display.routes.len(), fresh(s)?),
    })
}

/// Put `r` in place of path `k` (a new one when there is none). A ride
/// under way follows it once the tool is done ([`crate::call`]).
fn put(s: &mut Session, k: usize, r: Route) -> Run {
    if let Some(m) = r.problem() {
        return Err(bad(m));
    }
    match s.display.routes.get_mut(k) {
        Some(x) => *x = r,
        None => s.display.routes.push(r),
    }
    Ok(result(s, k))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInput {
    route: Option<u32>,
    #[serde(default)]
    new: bool,
    /// `null`: none.
    #[serde(default, deserialize_with = "given")]
    name: Option<Option<String>>,
    points: Option<Vec<[f64; 3]>>,
    closed: Option<bool>,
    shown: Option<bool>,
    height: Option<f64>,
    look: Option<LookInput>,
}

pub(crate) fn route_set(input: Value, s: &mut Session) -> Run {
    let i: SetInput = parse(input)?;
    need_view(s)?;
    if i.new && i.route.is_some() {
        return Err(bad("give new, or the path to change, not both"));
    }
    let k = if i.new { None } else { index(s, i.route)? };
    let (k, mut r) = match k {
        Some(k) => (k, s.display.routes[k].clone()),
        None => (s.display.routes.len(), fresh(s)?),
    };
    if let Some(name) = i.name {
        r.name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    }
    if i.points.is_some() {
        r.free();
        r.forget_aims();
    } else if i.closed.is_some_and(|c| c != r.closed)
        && let Some(shape) = &r.shape
    {
        return Err(bad(format!(
            "a {} is closed or open by itself; turn it into points first (route.shape free)",
            shape.key()
        )));
    }
    r.points = i.points.unwrap_or(r.points);
    r.closed = i.closed.unwrap_or(r.closed);
    r.shown = i.shown.unwrap_or(r.shown);
    r.height = i.height.unwrap_or(r.height);
    if let Some(l) = i.look {
        r.look = l.look()?;
    }
    put(s, k, r)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PointInput {
    route: Option<u32>,
    point: Option<u32>,
    at: Option<[f64; 3]>,
    ndc: Option<[f64; 2]>,
    #[serde(default)]
    eye: bool,
    after: Option<u32>,
    #[serde(default)]
    remove: bool,
}

pub(crate) fn route_point(input: Value, s: &mut Session) -> Run {
    let i: PointInput = parse(input)?;
    need_view(s)?;
    let places = [i.at.is_some(), i.ndc.is_some(), i.eye];
    let places = places.iter().filter(|g| **g).count();
    if i.remove {
        if places > 0 || i.after.is_some() {
            return Err(bad("remove takes the point and nothing else"));
        }
    } else if places != 1 {
        return Err(bad("give the place: one of at, ndc and eye"));
    }
    if i.point.is_some() && i.after.is_some() {
        return Err(bad("give point to move one, or after to add one, not both"));
    }
    let (k, mut r) = match index(s, i.route)? {
        Some(k) => (k, s.display.routes[k].clone()),
        None if i.remove || i.point.is_some() => {
            return Err(Diagnostic::new("ROUTE001", "there is no flight path"));
        }
        None => (0, fresh(s)?),
    };
    if let Some(shape) = &r.shape {
        return Err(bad(format!(
            "flight path {} is a {}, its points follow from its values (route.shape); turn it into points first (route.shape free)",
            k + 1,
            shape.key()
        )));
    }
    let have = r.points.len();
    let mine = |n: u32| match n as usize {
        n if n >= 1 && n <= have => Ok(n - 1),
        _ => Err(Diagnostic::new(
            "ROUTE001",
            format!("flight path {} has no point {n}; it has {have}", k + 1),
        )),
    };
    let moved = i.point.map(mine).transpose()?;
    if i.remove {
        // Left out: the last one, as a click too many.
        let n = match moved {
            Some(n) => n,
            None => have
                .checked_sub(1)
                .ok_or_else(|| Diagnostic::new("ROUTE001", "the flight path has no point"))?,
        };
        r.remove(n);
        r.settle();
        return put(s, k, r);
    }
    let at = if let Some(p) = i.at {
        p
    } else if let Some(ndc) = i.ndc {
        for v in ndc {
            finite(v, "ndc")?;
        }
        s.route_place(ndc, r.height)
            .ok_or_else(|| {
                Diagnostic::new(
                    "ROUTE003",
                    "nothing is drawn at that place of the view; give the coordinates (at)",
                )
            })?
            .at
    } else {
        s.camera.eye().into()
    };
    let n = match (moved, i.after) {
        (Some(n), _) => {
            r.points[n] = at;
            n
        }
        (None, after) => {
            if have >= MAX_POINTS {
                return Err(bad(format!("a path has at most {MAX_POINTS} points")));
            }
            let n = match after {
                Some(0) => 0,
                Some(a) => mine(a)? + 1,
                None => have,
            };
            r.insert(n, at);
            // The view's own way, where it is the view's own place.
            if i.eye && !r.aims.is_empty() {
                r.aims[n] = (-s.camera.to_eye()).into();
            }
            n
        }
    };
    let mut v = put(s, k, r)?;
    v["point"] = json!(n + 1);
    Ok(v)
}

/// An end of a line: a place, or an opening or another patch by its name.
#[derive(Deserialize)]
#[serde(untagged)]
enum End {
    At([f64; 3]),
    Patch(String),
}

impl End {
    fn place(self, s: &Session) -> Result<[f64; 3], Diagnostic> {
        let name = match self {
            End::At(p) => return Ok(p),
            End::Patch(name) => name,
        };
        let mesh = s.mesh.as_ref().map(|m| m.domain());
        mesh.and_then(|m| patch_middle(m, &name)).ok_or_else(|| {
            let known = mesh.map_or_else(Vec::new, openings).join(", ");
            bad(format!("no patch {name}; the openings: {known}"))
        })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Axis {
    Name(String),
    Dir([f64; 3]),
}

impl Axis {
    fn dir(self) -> Result<[f64; 3], Diagnostic> {
        let name = match self {
            Axis::Dir(d) => return Ok(d),
            Axis::Name(n) => n,
        };
        let (sign, axis) = match name.strip_prefix('-') {
            Some(axis) => (-1.0, axis),
            None => (1.0, name.as_str()),
        };
        let mut d = [0.0; 3];
        let k = ["x", "y", "z"].iter().position(|a| *a == axis);
        d[k.ok_or_else(|| {
            bad(format!(
                "axis {name}: say x, y, z, -x, -y, -z or a direction"
            ))
        })?] = sign;
        Ok(d)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShapeInput {
    route: Option<u32>,
    #[serde(default)]
    new: bool,
    shape: Option<String>,
    from: Option<End>,
    to: Option<End>,
    axis: Option<Axis>,
    center: Option<[f64; 3]>,
    radius: Option<f64>,
    end_radius: Option<f64>,
    length: Option<f64>,
    turns: Option<f64>,
    start_deg: Option<f64>,
    #[serde(default)]
    free: bool,
}

/// The line left to itself: from the first inlet to the first outlet,
/// else along the longest side.
fn own_line(s: &Session) -> Option<Shape> {
    let ends = s.mesh.as_ref().and_then(|m| {
        let mesh = m.domain();
        let of = |role| mesh.patches.iter().find(|p| p.role == role);
        let from = patch_middle(mesh, &of(PatchRole::Inlet)?.name)?;
        let to = patch_middle(mesh, &of(PatchRole::Outlet)?.name)?;
        (from != to).then_some(Shape::Line { from, to })
    });
    ends.or_else(|| Shape::round("line", &s.scene_bounds(), Sizes::default()))
}

/// The shape `i` asks for, from `was`.
fn shaped(i: ShapeInput, was: Option<Shape>, s: &Session) -> Result<Shape, Diagnostic> {
    let kind = match (&i.shape, &was) {
        (Some(k), _) => k.clone(),
        (None, Some(w)) => w.key().to_string(),
        (None, None) => {
            return Err(bad(format!("give the shape: {}", Shape::KINDS.join(", "))));
        }
    };
    if !Shape::KINDS.contains(&kind.as_str()) {
        return Err(bad(format!(
            "no shape {kind}; there are {}",
            Shape::KINDS.join(", ")
        )));
    }
    let foreign = |names: &[(&str, bool)]| {
        names
            .iter()
            .find(|n| n.1)
            .map_or(Ok(()), |n| Err(bad(format!("a {kind} has no {}", n.0))))
    };
    let b = s.scene_bounds();
    let axis = i.axis.map(Axis::dir).transpose()?;
    if kind == "line" {
        foreign(&[
            ("radius", i.radius.is_some()),
            ("end_radius", i.end_radius.is_some()),
            ("length", i.length.is_some()),
            ("turns", i.turns.is_some()),
            ("start_deg", i.start_deg.is_some()),
        ])?;
        let ends = i.from.is_some() || i.to.is_some();
        if ends && (axis.is_some() || i.center.is_some()) {
            return Err(bad("give a line from and to, or its axis, not both"));
        }
        if axis.is_some() || i.center.is_some() {
            let axis = axis.unwrap_or([1.0, 0.0, 0.0]);
            return Shape::along(axis, i.center.unwrap_or(b.center()), &b)
                .ok_or_else(|| bad("the line along that axis misses the model"));
        }
        let [from, to] = match was {
            Some(w @ Shape::Line { .. }) => w.handles(),
            _ => own_line(s)
                .ok_or_else(|| bad("nothing is there to lay a line through"))?
                .handles(),
        };
        return Ok(Shape::Line {
            from: i.from.map_or(Ok(from), |e| e.place(s))?,
            to: i.to.map_or(Ok(to), |e| e.place(s))?,
        });
    }
    foreign(&[("from", i.from.is_some()), ("to", i.to.is_some())])?;
    let sizes = crate::defaults::fresh(s, Kind::RouteShape, Sizes::default());
    // Every value of a spiral; a circle has the first four of them.
    let Some(Shape::Spiral {
        mut center,
        axis: mut round,
        mut radius,
        mut end_radius,
        mut length,
        mut turns,
        mut start_deg,
    }) = Shape::round("spiral", &b, sizes)
    else {
        return Err(bad("nothing is there to go round"));
    };
    match was {
        Some(Shape::Circle {
            center: c,
            axis: a,
            radius: r,
            start_deg: d,
        }) => (center, round, radius, end_radius, start_deg) = (c, a, r, r, d),
        Some(Shape::Spiral {
            center: c,
            axis: a,
            radius: r,
            end_radius: e,
            length: l,
            turns: t,
            start_deg: d,
        }) => {
            (center, round, radius, end_radius) = (c, a, r, e);
            (length, turns, start_deg) = (l, t, d);
        }
        _ => {}
    }
    center = i.center.unwrap_or(center);
    round = axis.unwrap_or(round);
    // One radius given is the whole spiral's when it was even.
    let even = end_radius == radius;
    radius = i.radius.unwrap_or(radius);
    end_radius = i
        .end_radius
        .unwrap_or(if even { radius } else { end_radius });
    start_deg = i.start_deg.unwrap_or(start_deg);
    if kind == "circle" {
        foreign(&[
            ("end_radius", i.end_radius.is_some()),
            ("length", i.length.is_some()),
            ("turns", i.turns.is_some()),
        ])?;
        return Ok(Shape::Circle {
            center,
            axis: round,
            radius,
            start_deg,
        });
    }
    Ok(Shape::Spiral {
        center,
        axis: round,
        radius,
        end_radius,
        length: i.length.unwrap_or(length),
        turns: i.turns.unwrap_or(turns),
        start_deg,
    })
}

pub(crate) fn route_shape(input: Value, s: &mut Session) -> Run {
    let given = input.as_object().map_or(0, |o| {
        o.keys().filter(|k| *k != "route" && *k != "new").count()
    });
    let i: ShapeInput = parse(input)?;
    need_view(s)?;
    if i.new && i.route.is_some() {
        return Err(bad("give new, or the path to change, not both"));
    }
    if i.free && given > 1 {
        return Err(bad("free takes the path and nothing else"));
    }
    let k = if i.new { None } else { index(s, i.route)? };
    if i.free {
        let k = k.ok_or_else(|| Diagnostic::new("ROUTE001", "there is no flight path"))?;
        let mut r = s.display.routes[k].clone();
        r.free();
        return put(s, k, r);
    }
    // Points set by hand are kept unless their path is named.
    let mine = |k: &usize| {
        let r = &s.display.routes[*k];
        i.route.is_some() || r.shape.is_some() || r.points.is_empty()
    };
    let (k, mut r) = match k.filter(mine) {
        Some(k) => (k, s.display.routes[k].clone()),
        None => (s.display.routes.len(), fresh(s)?),
    };
    let was = r.shape;
    // The same shape named with no value: afresh, for what is there now.
    let afresh = given == 1 && was.is_some_and(|w| i.shape.as_deref() == Some(w.key()));
    let shape = shaped(i, was.filter(|_| !afresh), s)?;
    if let Some(m) = shape.problem() {
        return Err(bad(m));
    }
    // A circle and a spiral look at what they go round, unless you say
    // otherwise once they are there; a line looks ahead.
    let round = |x: &Shape| !matches!(x, Shape::Line { .. });
    if was.is_none_or(|w| round(&w) != round(&shape)) {
        r.look = if round(&shape) {
            Look::Center
        } else {
            Look::Ahead
        };
    }
    r.shape = Some(shape);
    r.settle();
    put(s, k, r)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearInput {
    route: Option<u32>,
    #[serde(default)]
    all: bool,
}

pub(crate) fn route_clear(input: Value, s: &mut Session) -> Run {
    let i: ClearInput = parse(input)?;
    need_view(s)?;
    if i.all && i.route.is_some() {
        return Err(bad("give either all or route, not both"));
    }
    let k = index(s, i.route)?
        .ok_or_else(|| Diagnostic::new("ROUTE001", "there is no flight path to remove"))?;
    if i.all {
        while !s.display.routes.is_empty() {
            s.display.remove_route(s.display.routes.len() - 1);
        }
    } else {
        s.display.remove_route(k);
    }
    // One that was being flown is gone: back to the view before it.
    if s.display.ride.is_none() {
        s.ride_end(true);
    }
    Ok(json!({"routes": s.display.routes.len()}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadInput {
    path: PathBuf,
    route: Option<u32>,
    #[serde(default)]
    new: bool,
    curve: Option<u32>,
    unit: Option<Units>,
}

/// The names of the units.
fn unit_names() -> String {
    Units::ALL.map(Units::name).join(", ")
}

/// What is odd about where a path of these points lies, for `ROUTE005`:
/// far from the model, or of another order of size, as numbers in another
/// unit are.
fn astray(points: &Bounds, model: &Bounds, asked: bool, s: &Session) -> Option<String> {
    let (r, big) = (points.radius(), model.radius());
    if points.is_empty() || big <= 0.0 {
        return None;
    }
    let ratio = r / big;
    // The nearest place of the path's box to the model's centre.
    let c = model.center();
    let away = (0..3)
        .map(|k| (c[k] - c[k].clamp(points.min[k], points.max[k])).powi(2))
        .sum::<f64>()
        .sqrt()
        / big;
    if (1.0 / 20.0..=20.0).contains(&ratio) && away <= 10.0 {
        return None;
    }
    let mut m = if ratio > 20.0 {
        format!("the path is {ratio:.0} times as large as the model")
    } else if ratio < 1.0 / 20.0 {
        format!(
            "the path is {:.0} times smaller than the model",
            1.0 / ratio
        )
    } else {
        format!("the path lies {away:.0} model radii away from the model")
    };
    if !asked {
        let fits = Units::ALL.into_iter().find(|u| {
            let k = u.metres() / s.scene_metres().unwrap_or(1.0);
            (1.0 / 3.0..=3.0).contains(&(ratio * k))
        });
        m += &match fits {
            Some(u) => format!(
                "; its numbers may be in {}: load it with that unit",
                u.name()
            ),
            None => format!("; give the unit of its numbers ({})", unit_names()),
        };
    }
    Some(m)
}

pub(crate) fn route_load(input: Value, s: &mut Session) -> Run {
    let i: LoadInput = parse(input)?;
    need_view(s)?;
    if i.new && i.route.is_some() {
        return Err(bad("give new, or the path to change, not both"));
    }
    let curve = match i.curve {
        Some(0) => return Err(bad("curves count from 1")),
        c => c.map(|c| c as usize - 1),
    };
    let (k, was) = own_place(s, i.new, i.route)?;
    let f = route_file::read(&i.path, curve)
        .map_err(|e| Diagnostic::new("ROUTE004", format!("{}: {e}", i.path.display())))?;
    let model = s.scene_bounds();
    let points = Bounds::of(&f.route.points);
    let metres = s.scene_metres().unwrap_or(1.0);
    // Without a word on it the numbers are the mesh's.
    let own = match (i.unit, f.unit) {
        (Some(_), _) if f.step => {
            return Err(bad("a STEP file says its unit itself; leave unit out"));
        }
        (None, Some(u)) if f.step => scale_into(u, &points, metres, &model),
        (u, v) => OwnScale {
            scale: u.or(v).map_or(1.0, |u| u.metres() / metres),
            as_they_are: false,
        },
    };
    let place = |p: [f64; 3]| p.map(|x| x * own.scale);
    let r = Route {
        name: was.name.or(f.route.name),
        points: f.route.points.iter().map(|p| place(*p)).collect(),
        closed: f.route.closed,
        look: match f.route.look {
            Look::At(p) => Look::At(place(p)),
            l => l,
        },
        shape: None,
        aims: Vec::new(),
        ..was
    };
    let bounds = Bounds::of(&r.points);
    let said = i.unit.is_some() || f.unit.is_some();
    let warnings: Vec<Diagnostic> = astray(&bounds, &model, said, s)
        .map(|m| Diagnostic::new("ROUTE005", m))
        .into_iter()
        .collect();
    let mut v = put(s, k, r)?;
    v["file"] = json!({
        "path": i.path,
        "unit": i.unit.or(f.unit).map(Units::name),
        "scale": own.scale,
        "as_they_are": own.as_they_are,
        "points": f.read,
        "curve": f.curve + 1,
        "curves": f.curves.iter().map(|l| l * own.scale).collect::<Vec<_>>(),
        "skipped": f.skipped,
    });
    v["warnings"] = json!(warnings);
    Ok(v)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordInput {
    places: Vec<[f64; 3]>,
    #[serde(default)]
    aims: Vec<[f64; 3]>,
    #[serde(default)]
    seconds: Vec<f64>,
    smooth_s: Option<f64>,
    route: Option<u32>,
    #[serde(default)]
    new: bool,
}

pub(crate) fn route_record(input: Value, s: &mut Session) -> Run {
    let i: RecordInput = parse(input)?;
    need_view(s)?;
    if i.new && i.route.is_some() {
        return Err(bad("give new, or the path to change, not both"));
    }
    let (k, was) = own_place(s, i.new, i.route)?;
    let mut how = crate::defaults::fresh(s, Kind::RouteRecord, Recording::default());
    how.smooth_s = i.smooth_s.unwrap_or(how.smooth_s);
    let (points, aims) = path_of(&i.places, &i.aims, &i.seconds, how).map_err(bad)?;
    // One recorded before, smoothed otherwise now, goes on looking where
    // it was told to.
    let look = match was.look {
        l if !was.aims.is_empty() && !aims.is_empty() => l,
        _ if aims.is_empty() => Look::Ahead,
        _ => Look::Flown,
    };
    let r = Route {
        points,
        aims,
        look,
        closed: false,
        shape: None,
        ..was
    };
    let mut v = put(s, k, r)?;
    v["recording"] = json!({"places": i.places.len(), "smooth_s": how.smooth_s});
    Ok(v)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveInput {
    path: PathBuf,
    route: Option<u32>,
}

pub(crate) fn route_save(input: Value, s: &mut Session) -> Run {
    let i: SaveInput = parse(input)?;
    let k =
        index(s, i.route)?.ok_or_else(|| Diagnostic::new("ROUTE001", "there is no flight path"))?;
    let r = &s.display.routes[k];
    if r.points.is_empty() {
        return Err(Diagnostic::new(
            "ROUTE001",
            format!("flight path {} has no point to write", k + 1),
        ));
    }
    let metres = s.scene_metres().unwrap_or(1.0);
    let unit = Units::ALL.into_iter().find(|u| u.metres() == metres);
    std::fs::write(&i.path, route_file::to_csv(r, unit))
        .map_err(|e| Diagnostic::new("ROUTE006", format!("{}: {e}", i.path.display())))?;
    Ok(json!({
        "files": [i.path],
        "route": k + 1,
        "points": r.points.len(),
        "unit": unit.map(Units::name),
    }))
}

// ---- schemas ------------------------------------------------------------

fn vec3() -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3})
}

fn with(mut v: Value, what: &str) -> Value {
    v["description"] = json!(what);
    v
}

pub(crate) fn route_set_schema() -> Value {
    object(
        json!({
            "route": {"type": "integer", "minimum": 1, "description": "The path to change, from 1 (default the one the ride goes along, else the last; without any, a new one)"},
            "new": {"type": "boolean", "description": "Add a path"},
            "name": {"type": ["string", "null"], "description": "What the window calls it"},
            "points": {"type": "array", "items": vec3(), "maxItems": MAX_POINTS, "description": "All its points in order, instead of those it has"},
            "closed": {"type": "boolean", "description": "Join the last point to the first (from three points on)"},
            "shown": {"type": "boolean", "description": "Draw it in the window (default true)"},
            "height": {"type": "number", "minimum": 0, "maximum": MAX_HEIGHT, "description": "How far off a wall a click on it puts a point, as a share of the size of the mesh (default 0.03)"},
            "look": {"anyOf": [{"enum": ["ahead", "center", "flown"]}, vec3()], "description": "Where a ride along it looks: ahead (default), center (the centre of its shape, else the middle of its points), flown (a recorded path alone: as you looked when you flew it) or a place [x, y, z]"}
        }),
        &[],
    )
}

pub(crate) fn route_point_schema() -> Value {
    object(
        json!({
            "route": {"type": "integer", "minimum": 1, "description": "The path, from 1 (default the one the ride goes along, else the last; without any, a new one)"},
            "point": {"type": "integer", "minimum": 1, "description": "The point to move or remove (default: add one)"},
            "at": with(vec3(), "The place, in the mesh's coordinates"),
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "Instead: what is drawn at this place of the view (-1..1, y up)"},
            "eye": {"type": "boolean", "description": "Instead: where the view is looked at from now"},
            "after": {"type": "integer", "minimum": 0, "description": "Add it after this point (0: before the first; default: at the end)"},
            "remove": {"type": "boolean", "description": "Remove the point (default the last)"}
        }),
        &[],
    )
}

pub(crate) fn route_shape_schema() -> Value {
    let end = |what: &str| json!({"anyOf": [vec3(), {"type": "string"}], "description": what});
    object(
        json!({
            "route": {"type": "integer", "minimum": 1, "description": "The path to give the shape, from 1; its points go. Left out: the one the ride goes along, else the last, when it is a shape or empty, else a new one"},
            "new": {"type": "boolean", "description": "Add a path"},
            "shape": {"type": "string", "enum": Shape::KINDS, "description": "line, circle or spiral (default: the shape it has, to change its values; the shape it has and nothing else: afresh, for what is there now)"},
            "from": end("line: its start, a place or the name of a patch (its middle)"),
            "to": end("line: its end, likewise"),
            "axis": {"anyOf": [{"enum": ["x", "y", "z", "-x", "-y", "-z"]}, vec3()], "description": "circle, spiral: what they go round, anticlockwise seen against it (default z). line: instead of from and to, right through the model along it"},
            "center": with(vec3(), "circle, spiral: their centre; line with axis: a place it goes through (default: the middle of what is there)"),
            "radius": {"type": "number", "exclusiveMinimum": 0, "description": "circle, spiral: in the mesh's unit (default: far enough off to see all of the model)"},
            "end_radius": {"type": "number", "minimum": 0, "description": "spiral: the radius at its end (default the same)"},
            "length": {"type": "number", "minimum": 0, "description": "spiral: how far it goes along the axis, its centre in the middle (default the model's height)"},
            "turns": {"type": "number", "minimum": -MAX_TURNS, "maximum": MAX_TURNS, "description": "spiral: how often it goes round, 0.25 or more; below 0 the other way (default 3)"},
            "start_deg": {"type": "number", "description": "circle, spiral: where it starts, in degrees from the front (default 0)"},
            "free": {"type": "boolean", "description": "Keep the points and forget the shape, to change them one by one"}
        }),
        &[],
    )
}

pub(crate) fn route_load_schema() -> Value {
    object(
        json!({
            "path": {"type": "string", "description": "The file: a list of points (.csv, .txt, .dat) or a CAD curve (.step, .stp)"},
            "route": {"type": "integer", "minimum": 1, "description": "The path it goes into, from 1, instead of the points there (default: the current one when it has no points, else a new one)"},
            "new": {"type": "boolean", "description": "Add a path"},
            "curve": {"type": "integer", "minimum": 1, "description": "STEP: which of its curves, the longest being 1 (default 1)"},
            "unit": {"enum": Units::ALL.map(Units::name), "description": "List of points: the unit of its numbers (default what the file says, else that of the mesh)"}
        }),
        &["path"],
    )
}

pub(crate) fn route_record_schema() -> Value {
    object(
        json!({
            "places": {"type": "array", "items": vec3(), "minItems": 2, "maxItems": MAX_PLACES, "description": "Where the view was looked at from, one place after another, in the mesh's coordinates"},
            "aims": {"type": "array", "items": vec3(), "maxItems": MAX_PLACES, "description": "The direction looked in at each place (default: not recorded, the ride looks ahead)"},
            "seconds": {"type": "array", "items": {"type": "number"}, "maxItems": MAX_PLACES, "description": format!("When it was at each place, growing, up to {MAX_SECONDS} s after the first (default: 30 places in a second)")},
            "smooth_s": {"type": "number", "minimum": 0, "maximum": MAX_SMOOTH, "description": "How many seconds the smoothing reaches over, 0 for none (default 0.4 or your default)"},
            "route": {"type": "integer", "minimum": 1, "description": "The path it goes into, from 1, instead of the points there (default: the current one when it has no points, else a new one)"},
            "new": {"type": "boolean", "description": "Add a path"}
        }),
        &["places"],
    )
}

pub(crate) fn route_save_schema() -> Value {
    object(
        json!({
            "path": {"type": "string", "description": "The CSV file to write"},
            "route": {"type": "integer", "minimum": 1, "description": "The path, from 1 (default the one the ride goes along, else the last)"}
        }),
        &["path"],
    )
}

pub(crate) fn route_clear_schema() -> Value {
    object(
        json!({
            "route": {"type": "integer", "minimum": 1, "description": "The path to remove (default the one the ride goes along, else the last)"},
            "all": {"type": "boolean", "description": "Remove every path"}
        }),
        &[],
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use murmel_engine::route_shape::{openings, patch_middle};
    use murmel_engine::{Session, Tokens};
    use serde_json::{Value, json};

    use crate::{Envelope, call};

    fn open(tool: &str, file: &str) -> Session {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
        ok(call(tool, json!({"path": root.join(file)}), &mut s));
        s
    }

    fn channel() -> Session {
        open("mesh.open", "vtkhdf/channel_fields.vtkhdf")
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

    fn point(v: &Value) -> [f64; 3] {
        serde_json::from_value(v.clone()).unwrap()
    }

    fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
    }

    /// Invariant: points are added at the end, after another one and
    /// before the first, moved and removed; each is one undo step; what is
    /// not there or contradicts itself is refused with its code and
    /// changes nothing. Breaks when an index is counted from the wrong
    /// end or a refused call leaves a path behind.
    #[test]
    fn points_are_added_moved_and_removed() {
        let mut s = channel();
        for (input, want) in [
            (json!({}), "ROUTE002"),
            (json!({"at": [0, 0, 0], "eye": true}), "ROUTE002"),
            (json!({"at": [0, 0, 0], "point": 1}), "ROUTE001"),
            (json!({"at": [0, 0, 0], "after": 1}), "ROUTE001"),
            (json!({"remove": true}), "ROUTE001"),
            (json!({"ndc": [0.99, 0.99]}), "ROUTE003"),
        ] {
            let e = call("route.point", input.clone(), &mut s);
            assert_eq!(code(&e), want, "{input}");
            assert!(s.display.routes.is_empty(), "{input}");
        }
        for (input, n) in [
            (json!({"at": [1, 0, 0]}), 1),
            (json!({"at": [3, 0, 0]}), 2),
            (json!({"at": [2, 0, 0], "after": 1}), 2),
            (json!({"at": [0, 0, 0], "after": 0}), 1),
            (json!({"at": [4, 0, 0], "point": 4}), 4),
        ] {
            let r = ok(call("route.point", input.clone(), &mut s));
            assert_eq!(r["point"], n, "{input}");
        }
        let xs =
            |s: &Session| -> Vec<f64> { s.display.routes[0].points.iter().map(|p| p[0]).collect() };
        assert_eq!(xs(&s), [0.0, 1.0, 2.0, 4.0]);
        ok(call("journal.undo", json!({}), &mut s));
        assert_eq!(xs(&s), [0.0, 1.0, 2.0, 3.0]);
        ok(call(
            "route.point",
            json!({"point": 2, "remove": true}),
            &mut s,
        ));
        ok(call("route.point", json!({"remove": true}), &mut s));
        assert_eq!(xs(&s), [0.0, 2.0]);
        ok(call("route.point", json!({"eye": true}), &mut s));
        let eye: [f64; 3] = s.camera.eye().into();
        assert_eq!(s.display.routes[0].points[2], eye);

        let long = vec![[0.0; 3]; murmel_engine::route::MAX_POINTS + 1];
        for (input, want) in [
            (json!({"route": 2}), "ROUTE001"),
            (json!({"route": 1, "new": true}), "ROUTE002"),
            (json!({"height": 2}), "ROUTE002"),
            (json!({ "points": long }), "ROUTE002"),
        ] {
            assert_eq!(code(&call("route.set", input, &mut s)), want);
        }
        let named = json!({"new": true, "name": " Round trip ", "closed": true});
        let r = ok(call("route.set", named, &mut s));
        assert_eq!(r["route"]["name"], "Round trip");
        assert_eq!(
            (r["route"]["route"].clone(), r["routes"].clone()),
            (json!(2), json!(2))
        );
        ok(call("route.clear", json!({"all": true}), &mut s));
        assert!(s.display.routes.is_empty());
        assert_eq!(code(&call("route.clear", json!({}), &mut s)), "ROUTE001");
    }

    /// Invariant: a click on a wall puts the point off it towards the
    /// eye by the path's height; from the inside never through the wall
    /// opposite, however large the height; on a slice it lies exactly
    /// where the click landed, also behind a see-through wall, and with
    /// nothing behind that wall just inside it. Breaks when the wall's
    /// direction is taken from its winding, the height is not limited by
    /// the passage, or a slice is taken for a wall.
    #[test]
    fn a_click_lands_off_the_walls_and_on_the_slices() {
        let mut s = channel();
        let size = 2.0 * s.scene_bounds().radius();
        let view = |s: &mut Session, v: &str| ok(call("view.standard", json!({ "view": v }), s));
        let click = |s: &mut Session| {
            let at = json!({"ndc": [0.02, 0.03]});
            let hit = ok(call("inspect.at", at.clone(), s))["hit"].clone();
            let r = ok(call("route.point", at, s));
            let new = r["route"]["points"].as_array().unwrap().last().unwrap();
            (hit.clone(), point(&hit["point"]), point(new))
        };
        let inside = |s: &Session, p: [f64; 3]| s.mesh.as_ref().unwrap().locate(p).is_some();
        ok(call("geometry.set", json!({"look": "faces"}), &mut s));
        view(&mut s, "top");
        let (hit, on, at) = click(&mut s);
        assert_eq!(hit["role"], "wall", "{hit}");
        assert!((apart(on, at) - 0.03 * size).abs() < 1e-5 * size);
        let eye: [f64; 3] = s.camera.eye().into();
        assert!(apart(at, eye) < apart(on, eye));

        // See-through with nothing behind: into the passage.
        ok(call("geometry.set", json!({"look": "see_through"}), &mut s));
        let (_, on, at) = click(&mut s);
        assert!(inside(&s, at) && apart(on, at) > 0.01 * size, "{at:?}");

        // The hollow surface cut open: the wall from its inside.
        ok(call("geometry.set", json!({"look": "faces"}), &mut s));
        ok(call("route.set", json!({"height": 1}), &mut s));
        ok(call("geometry.surface", json!({"shown": true}), &mut s));
        let mut c = s.scene_bounds().center();
        ok(call(
            "clip.set",
            json!({"normal": [0, 0, 1], "origin": c}),
            &mut s,
        ));
        let (mut hit, mut on, mut at) = click(&mut s);
        if on[2] > c[2] {
            ok(call("clip.set", json!({"flip": true}), &mut s));
            (hit, on, at) = click(&mut s);
        }
        assert_eq!(hit["role"], "wall", "{hit}");
        assert!(on[2] < c[2] && inside(&s, at), "{on:?} {at:?}");
        ok(call("clip.clear", json!({"all": true}), &mut s));
        ok(call("geometry.surface", json!({"shown": false}), &mut s));

        // A slice behind the see-through wall.
        ok(call("geometry.set", json!({"look": "see_through"}), &mut s));
        ok(call("slice.set", json!({"axis": "z"}), &mut s));
        c = s.scene_bounds().center();
        let (_, _, at) = click(&mut s);
        assert!((at[2] - c[2]).abs() < 1e-5 * size, "{at:?} {c:?}");
    }

    /// Invariant: a path is ridden from its first point to its last with
    /// the flow's speed where it is inside, its walls are found, and a
    /// change of its points while it is flown changes the ride; removing
    /// it gives the view back. Without streamlines the ride takes the
    /// path by itself. Breaks when the ride keeps the way it had, or the
    /// walls are looked for along the points instead of the curve.
    #[test]
    fn a_path_is_flown() {
        let mut s = channel();
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let c = b.center();
        let size = 2.0 * b.radius();
        let line = [[b.min[0], c[1], c[2]], c, [b.max[0], c[1], c[2]]];
        let before = s.camera.clone();
        let r = ok(call("route.set", json!({ "points": line }), &mut s));
        assert_eq!(r["route"]["through_walls"], json!([]), "{r}");
        let r = ok(call("ride.set", json!({"view": "nose"}), &mut s));
        assert_eq!(r["ride"]["track"]["route"]["route"], 1, "{r}");
        assert!(s.display.streams.is_empty());
        assert_eq!(r["ride"]["speed_known"], true);
        let r = ok(call("ride.go", json!({"to": "end"}), &mut s));
        let there = point(&r["riding"]["place"]);
        assert!(apart(there, line[2]) < 1e-3 * size, "{there:?}");

        // Up and out through the wall: flown all the same, and marked.
        let out = [c[0], c[1] + size, c[2]];
        let r = ok(call("route.point", json!({"point": 3, "at": out}), &mut s));
        let through = r["route"]["through_walls"].as_array().unwrap();
        assert_eq!(through.len(), 1, "{r}");
        let at = point(&through[0]["at"]);
        assert!((at[1] - b.max[1]).abs() < 0.01 * size, "{at:?}");
        let r = ok(call("ride.go", json!({}), &mut s));
        assert!(
            apart(point(&r["riding"]["place"]), out) < 1e-3 * size,
            "{r}"
        );
        assert!(r["riding"]["speed"].is_null(), "outside there is no flow");

        for (input, want) in [
            (json!({"route": 2}), "RIDE003"),
            (json!({"route": 1, "line": 1}), "RIDE002"),
            (json!({"route": 1, "field": "p"}), "RIDE003"),
        ] {
            assert_eq!(code(&call("ride.set", input, &mut s)), want);
        }
        ok(call("route.clear", json!({}), &mut s));
        assert!(s.riding.is_none() && s.display.ride.is_none());
        assert_eq!(s.camera, before);
        let one = json!({"new": true, "points": [c]});
        ok(call("route.set", one, &mut s));
        assert_eq!(
            code(&call("ride.set", json!({"route": 1}), &mut s)),
            "RIDE003"
        );
    }

    /// Invariant: a circle and a spiral go round what is there, look at
    /// its centre, change by single values, and carry their place from
    /// one to the other; a line goes from opening to opening or along an
    /// axis; points set by hand are left alone; a shape's points cannot
    /// be moved until it is turned into points, which keeps the look; and
    /// values it does not have are refused. Breaks when a shape replaces
    /// a path of points or a change of one value resets the others.
    #[test]
    fn shapes_are_made_changed_and_freed() {
        let mut s = channel();
        ok(call("route.point", json!({"at": [0, 0, 0]}), &mut s));
        let r = ok(call("route.shape", json!({"shape": "circle"}), &mut s));
        assert_eq!((&r["route"]["route"], &r["routes"]), (&json!(2), &json!(2)));
        assert_eq!(s.display.routes[0].points.len(), 1);
        let b = s.scene_bounds();
        let c = r["route"]["shape"]["circle"].clone();
        assert_eq!(point(&c["center"]), b.center());
        assert!((c["radius"].as_f64().unwrap() - 1.9 * b.radius()).abs() < 1e-9);
        assert_eq!(r["route"]["look"], "center");
        assert_eq!(point(&r["route"]["looks_at"]), b.center());
        assert_eq!(r["route"]["closed"], true);

        let r = ok(call(
            "route.shape",
            json!({"radius": 9, "axis": "-x"}),
            &mut s,
        ));
        assert_eq!(r["routes"], 2);
        let other = json!({"shape": "spiral", "turns": -2});
        let r = ok(call("route.shape", other, &mut s));
        let c = &r["route"]["shape"]["spiral"];
        assert_eq!((&c["radius"], &c["end_radius"]), (&json!(9.0), &json!(9.0)));
        assert_eq!(
            (&c["turns"], &c["axis"]),
            (&json!(-2.0), &json!([-1.0, 0.0, 0.0]))
        );
        assert_eq!(r["route"]["closed"], false);
        let r = ok(call("route.shape", json!({"shape": "spiral"}), &mut s));
        assert_eq!(r["route"]["shape"]["spiral"]["turns"], 3.0, "afresh");

        for (tool, input) in [
            ("route.point", json!({"eye": true})),
            ("route.set", json!({"closed": true})),
            ("route.shape", json!({"from": [0, 0, 0]})),
            ("route.shape", json!({"shape": "circle", "turns": 2})),
            ("route.shape", json!({"shape": "square"})),
            ("route.shape", json!({"turns": 0.1})),
            ("route.shape", json!({"axis": "up"})),
            ("route.shape", json!({"free": true, "radius": 2})),
            ("route.shape", json!({"shape": "line", "from": "nowhere"})),
            ("route.set", json!({"look": "back"})),
        ] {
            let was = s.display.routes.clone();
            assert_eq!(
                code(&call(tool, input.clone(), &mut s)),
                "ROUTE002",
                "{input}"
            );
            assert_eq!(s.display.routes, was, "{input}");
        }
        let points = s.display.routes[1].points.clone();
        let r = ok(call("route.shape", json!({"free": true}), &mut s));
        assert!(r["route"]["shape"].is_null());
        assert_eq!(point(&r["route"]["look"]), b.center());
        assert_eq!(s.display.routes[1].points, points);
        ok(call("route.point", json!({"remove": true}), &mut s));

        // From the inlet to the outlet by itself, and along an axis.
        let r = ok(call("route.shape", json!({"shape": "line"}), &mut s));
        assert_eq!(r["route"]["look"], "ahead");
        let line = &r["route"]["shape"]["line"];
        let mesh = s.mesh.as_ref().unwrap().mesh.clone();
        let ends = openings(&mesh);
        assert_eq!(ends.len(), 2);
        assert_eq!(Some(point(&line["from"])), patch_middle(&mesh, ends[0]));
        assert_eq!(Some(point(&line["to"])), patch_middle(&mesh, ends[1]));
        let r = ok(call("route.shape", json!({"axis": "y"}), &mut s));
        let y = &r["route"]["shape"]["line"];
        assert_eq!(point(&y["from"])[1], b.min[1]);
        assert_eq!(point(&y["to"])[1], b.max[1]);
        let r = ok(call("route.shape", json!({"to": [1, 2, 3]}), &mut s));
        assert_eq!(point(&r["route"]["shape"]["line"]["to"]), [1.0, 2.0, 3.0]);
    }

    /// Invariant: the ride round a model without a mesh has the model's
    /// centre in the middle of the view at every place, as a new circle
    /// takes your default size; saved and loaded, a shape gives the same
    /// path. Breaks when the ride kept from before is not made anew for
    /// another place to look at.
    #[test]
    fn a_circle_is_flown_looking_at_its_centre() {
        let mut s = open("geometry.add", "stl/box-named.stl");
        let dir = std::env::temp_dir().join(format!("murmel-shape-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        s.config_dir = Some(dir.clone());
        let save = json!({"kind": "route_shape", "values": {"round": 2.5}});
        ok(call("settings.set_default", save, &mut s));
        ok(call("route.shape", json!({"shape": "circle"}), &mut s));
        let b = s.scene_bounds();
        ok(call("ride.set", json!({"view": "nose"}), &mut s));
        let off = |s: &mut Session, at: f64, to: [f64; 3]| {
            ok(call("ride.go", json!({ "share": at }), s));
            let eye = s.camera.eye();
            let eye: [f64; 3] = eye.into();
            let way = |p: [f64; 3]| {
                let l = apart(p, eye);
                [0, 1, 2].map(|k| (p[k] - eye[k]) / l)
            };
            assert!((apart(eye, b.center()) - 2.5 * b.radius()).abs() < 1e-2 * b.radius());
            apart(way(to), way(s.camera.target)).to_degrees()
        };
        for at in [0.0, 0.3, 0.77, 1.0] {
            let away = off(&mut s, at, b.center());
            assert!(away < 0.2, "{at}: {away}");
        }
        ok(call("route.set", json!({"look": b.max}), &mut s));
        assert!(off(&mut s, 0.4, b.max) < 0.2);

        let path = dir.join("shape.murmel");
        ok(call("session.save", json!({ "path": path }), &mut s));
        let routes = s.display.routes.clone();
        ok(call("route.clear", json!({"all": true}), &mut s));
        ok(call("session.load", json!({ "path": path }), &mut s));
        assert_eq!(s.display.routes, routes);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: without a mesh a path leads round an added geometry: it
    /// is clicked off its surface, flown, stopped on, and saved and
    /// loaded with the session. Breaks when any step asks for the mesh.
    #[test]
    fn a_path_needs_no_mesh() {
        let mut s = open("geometry.add", "stl/box-named.stl");
        let size = 2.0 * s.scene_bounds().radius();
        for (x, y) in [(0.0, 0.0), (0.1, 0.0), (0.1, 0.1)] {
            let e = json!({"ndc": [x, y]});
            let hit = ok(call("inspect.at", e.clone(), &mut s));
            let on = point(&hit["hit"]["point"]);
            let r = ok(call("route.point", e, &mut s));
            let at = point(r["route"]["points"].as_array().unwrap().last().unwrap());
            assert!((apart(on, at) - 0.03 * size).abs() < 1e-5 * size);
        }
        ok(call("ride.set", json!({}), &mut s));
        ok(call("ride.go", json!({"share": 0.5}), &mut s));
        ok(call("ride.stop", json!({}), &mut s));
        let read = s.ride_reading().unwrap();
        assert!(read.distance > 0.0 && read.speed.is_none() && read.value.is_none());
        assert_eq!(
            code(&call("ride.set", json!({"line": 1}), &mut s)),
            "VIEW001"
        );

        let dir = std::env::temp_dir().join(format!("murmel-route-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("path.murmel");
        ok(call("session.save", json!({ "path": path }), &mut s));
        let (routes, ride) = (s.display.routes.clone(), s.display.ride.clone());
        ok(call("route.clear", json!({"all": true}), &mut s));
        ok(call("session.load", json!({ "path": path }), &mut s));
        assert_eq!((&s.display.routes, &s.display.ride), (&routes, &ride));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Invariant: a path saved from one model and loaded beside another is
    /// the same to the last bit, whatever unit both have it goes to the
    /// same place, points set by hand stay unless the path is named, and
    /// each load is one undo step. Breaks when the unit is applied twice
    /// or numbers are rounded; then two designs would not be seen on the
    /// same flight.
    #[test]
    fn a_path_goes_from_design_to_design() {
        let dir = std::env::temp_dir().join(format!("murmel-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tour.csv");
        let mut s = channel();
        assert_eq!(
            code(&call("route.save", json!({ "path": path }), &mut s)),
            "ROUTE001"
        );
        ok(call(
            "route.shape",
            json!({"shape": "spiral", "turns": 2.3}),
            &mut s,
        ));
        ok(call("route.set", json!({"name": "Tour"}), &mut s));
        let r = ok(call("route.save", json!({ "path": path }), &mut s));
        assert_eq!((&r["unit"], &r["route"]), (&json!("m"), &json!(1)));
        let was = s.display.routes[0].clone();
        let lost = json!({"path": dir.join("no/such.csv")});
        assert_eq!(code(&call("route.save", lost, &mut s)), "ROUTE006");

        // The same model opened again: bit for bit.
        let mut s = channel();
        ok(call("route.point", json!({"at": [0, 0, 0]}), &mut s));
        let r = ok(call("route.load", json!({ "path": path }), &mut s));
        assert_eq!(
            (&r["routes"], &r["file"]["scale"]),
            (&json!(2), &json!(1.0))
        );
        assert_eq!(r["warnings"], json!([]), "{r}");
        assert_eq!(s.display.routes[0].points.len(), 1);
        assert_eq!(s.display.routes[1].points, was.points);
        assert_eq!(s.display.routes[1].name.as_deref(), Some("Tour"));
        assert_eq!(s.display.routes[1].target(), was.target());
        ok(call("journal.undo", json!({}), &mut s));
        assert_eq!(s.display.routes.len(), 1);
        ok(call(
            "route.load",
            json!({"path": path, "route": 1}),
            &mut s,
        ));
        assert_eq!(s.display.routes.len(), 1);
        assert_eq!(s.display.routes[0].points, was.points);

        // A model in millimetres.
        let mut s = open("geometry.add", "stl/box-named.stl");
        let r = ok(call("route.load", json!({ "path": path }), &mut s));
        assert_eq!(r["file"]["scale"], 1000.0);
        let p = &s.display.routes[0].points[5];
        assert!((p[2] - 1000.0 * was.points[5][2]).abs() < 1e-9 * p[2].abs().max(1.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: numbers in another unit than the model's are told and
    /// the unit that fits is named; with it the path fits. Files that are
    /// no path and inputs that contradict each other change nothing.
    /// Breaks when a path a thousand times too large is loaded without a
    /// word: nothing of it would be in view.
    #[test]
    fn a_path_in_another_unit_is_told() {
        let dir = std::env::temp_dir().join(format!("murmel-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("points.txt");
        let mut s = channel();
        let b = s.scene_bounds();
        let mm = |p: [f64; 3]| p.map(|x| (1000.0 * x).to_string()).join(" ");
        let text = [b.min, b.center(), b.max].map(mm).join("\n");
        std::fs::write(&path, text).unwrap();
        let r = ok(call("route.load", json!({ "path": path }), &mut s));
        assert_eq!(r["warnings"][0]["code"], "ROUTE005", "{r}");
        let says = r["warnings"][0]["message"].as_str().unwrap();
        assert!(says.contains("may be in mm"), "{says}");
        let again = json!({"path": path, "route": 1, "unit": "mm"});
        let r = ok(call("route.load", again, &mut s));
        assert_eq!(r["warnings"], json!([]), "{r}");
        assert_eq!(r["route"]["name"], "points");
        assert!(apart(s.display.routes[0].points[2], b.max) < 1e-12);

        let was = s.display.routes.clone();
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/step/path_and_box.step");
        std::fs::write(dir.join("words.csv"), "one,two\nthree,four\n").unwrap();
        for (input, want) in [
            (json!({"path": dir.join("words.csv")}), "ROUTE004"),
            (json!({"path": dir.join("none.csv")}), "ROUTE004"),
            (json!({"path": path, "curve": 2}), "ROUTE004"),
            (json!({"path": step, "curve": 9}), "ROUTE004"),
            (json!({"path": step, "curve": 0}), "ROUTE002"),
            (json!({"path": step, "unit": "mm"}), "ROUTE002"),
            (json!({"path": path, "new": true, "route": 1}), "ROUTE002"),
            (json!({"path": path, "route": 7}), "ROUTE001"),
        ] {
            assert_eq!(
                code(&call("route.load", input.clone(), &mut s)),
                want,
                "{input}"
            );
            assert_eq!(s.display.routes, was, "{input}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: a wire drawn in CAD beside its solid is flown inside
    /// that solid: both are in the same place and unit. Breaks when the
    /// curve stays in millimetres beside a model in metres.
    #[test]
    fn a_cad_wire_is_flown_through_its_part() {
        let mut s = open("mesh.open", "step/path_and_box.step");
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/step/path_and_box.step");
        let r = ok(call("route.load", json!({ "path": step }), &mut s));
        assert_eq!(r["file"]["unit"], "m");
        assert_eq!(r["file"]["curves"].as_array().unwrap().len(), 1);
        assert_eq!(r["route"]["through_walls"], json!([]), "{r}");
        let b = s.scene_bounds();
        for p in &s.display.routes[0].points {
            assert!((0..3).all(|k| b.min[k] < p[k] && p[k] < b.max[k]), "{p:?}");
        }
        ok(call("ride.set", json!({"route": 1}), &mut s));
    }

    /// Invariant: a recorded flight is a path of its own that the ride
    /// looks along as it was flown, points can still be moved, added and
    /// removed with their aims, a session keeps it, and new points or a
    /// shape look ahead again. Breaks when aims and points part ways or
    /// the ride is not made again for another look.
    #[test]
    fn a_recorded_flight_is_a_path_that_looks_as_it_was_flown() {
        let mut s = channel();
        ok(call(
            "route.set",
            json!({"points": [[0, 0, 0], [1, 0, 0]]}),
            &mut s,
        ));
        let b = s.scene_bounds();
        let c = b.center();
        // Along x and always looking up a little to the side.
        let places: Vec<[f64; 3]> = (0..=90)
            .map(|i| {
                [
                    b.min[0] + (b.max[0] - b.min[0]) * f64::from(i) / 90.0,
                    c[1],
                    c[2],
                ]
            })
            .collect();
        let aims = vec![[0.6, 0.0, 0.8]; 91];
        let input = json!({"places": places, "aims": aims, "smooth_s": 0.2});
        let r = ok(call("route.record", input, &mut s));
        assert_eq!(r["route"]["route"], 2, "points set by hand stay");
        assert_eq!(r["route"]["look"], "flown");
        assert_eq!(r["recording"]["places"], 91);
        let n = r["route"]["points"].as_array().unwrap().len();
        assert_eq!(r["route"]["aims"].as_array().unwrap().len(), n);

        ok(call(
            "ride.set",
            json!({"route": 2, "view": "nose"}),
            &mut s,
        ));
        ok(call("ride.go", json!({"share": 0.5}), &mut s));
        let looks = |s: &Session| -s.camera.to_eye();
        assert!((looks(&s).z - 0.8).abs() < 0.02, "{:?}", looks(&s));
        ok(call(
            "route.set",
            json!({"route": 2, "look": "ahead"}),
            &mut s,
        ));
        assert!(looks(&s).x > 0.99, "{:?}", looks(&s));
        ok(call(
            "route.set",
            json!({"route": 2, "look": "flown"}),
            &mut s,
        ));
        assert!((looks(&s).z - 0.8).abs() < 0.02, "{:?}", looks(&s));
        ok(call("ride.end", json!({}), &mut s));

        let dir = std::env::temp_dir().join(format!("murmel-recorded-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("flown.murmel");
        ok(call("session.save", json!({ "path": path }), &mut s));
        let routes = s.display.routes.clone();
        ok(call("route.clear", json!({"all": true}), &mut s));
        ok(call("session.load", json!({ "path": path }), &mut s));
        assert_eq!(s.display.routes, routes);
        std::fs::remove_dir_all(&dir).unwrap();

        let r = ok(call(
            "route.point",
            json!({"route": 2, "at": c, "after": 1}),
            &mut s,
        ));
        assert_eq!(r["route"]["aims"].as_array().unwrap().len(), n + 1);
        let r = ok(call(
            "route.point",
            json!({"route": 2, "eye": true}),
            &mut s,
        ));
        let last = r["route"]["aims"].as_array().unwrap().last().unwrap();
        assert!((last[0].as_f64().unwrap() - looks(&s).x).abs() < 1e-12);
        ok(call(
            "route.point",
            json!({"route": 2, "remove": true}),
            &mut s,
        ));
        let r = ok(call(
            "route.point",
            json!({"route": 2, "point": 2, "remove": true}),
            &mut s,
        ));
        assert_eq!(r["route"]["aims"].as_array().unwrap().len(), n);

        let r = ok(call(
            "route.set",
            json!({"route": 2, "points": [[0, 0, 0], [1, 0, 0]]}),
            &mut s,
        ));
        assert_eq!(
            (&r["route"]["look"], &r["route"]["aims"]),
            (&json!("ahead"), &json!([]))
        );
        let e = call("route.set", json!({"route": 2, "look": "flown"}), &mut s);
        assert_eq!(e.diagnostics[0].code, "ROUTE002");
        let e = call(
            "route.record",
            json!({"places": [[1, 1, 1], [1, 1, 1]]}),
            &mut s,
        );
        assert_eq!(e.diagnostics[0].code, "ROUTE002");
        assert_eq!(s.display.routes.len(), 2);
    }
}
