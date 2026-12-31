//! Flight paths in files (`route.load`, `route.save`,
//! docs/streamline-ride.md): a list of points as CSV, and a curve drawn in
//! a CAD program as STEP ([`murmel_mesh::step_curves`]), so that one path
//! can be flown again, exactly, through one design after another.
//!
//! The CSV is a row of three numbers for each point. Files of other
//! programs differ in the rest, so this is found out: what separates the
//! numbers, a decimal comma, a row of names with x, y and z among them. A
//! file written here says more in a TOML header, as the run tables of
//! FoehnCraft do: `#` lines whose text after `# ` is TOML.
//!
//! ```text
//! # format = "murmelcraft.flight-path"
//! # version = 1
//! # unit = "m"
//! # name = "Through the manifold"
//! x,y,z
//! 0.1,0,0.05
//! ```
//!
//! A CAD curve comes as a line of very many points. Points for the smooth
//! curve of a path are chosen from it: its ends and corners, then the
//! middle of each piece where the two are too far apart, until they are
//! nowhere farther apart than [`OFF`] of its length. This is the top-down
//! refinement of D. H. Douglas and T. K. Peucker, "Algorithms for the
//! reduction of the number of points required to represent a digitized
//! line or its caricature", Cartographica 10(2), 1973, with the curve in
//! place of the chord, and halves in place of the farthest point: even
//! pieces take fewer points of a smooth curve.

use std::path::Path;

use glam::DVec3;
use murmel_mesh::step_curves::read_step_curves;
use murmel_mesh::units::Units;

use crate::route::{Look, MAX_POINTS, Route, length};

/// The `format` of the TOML header.
pub const FORMAT: &str = "murmelcraft.flight-path";
const VERSION: i64 = 1;
/// The largest CSV read, bytes.
const MAX_CSV: u64 = 256 << 20;
/// How far a path may be off the curve it is made from, as a share of the
/// curve's length.
pub const OFF: f64 = 2e-4;
/// A turn of the line from one of its pieces to the next, in degrees, that
/// is a corner.
const CORNER: f64 = 20.0;
/// How far the way you look may be off a recorded one, in degrees.
const AIM_OFF: f64 = 3.0;
/// Places along a line the path is compared with it at, at the least.
const FILL: usize = 2000;

/// What a file holds.
#[derive(Clone, Debug, Default)]
pub struct RouteFile {
    /// Its name, its points as the file has them (a STEP file: in metres),
    /// whether it is closed and where it looks.
    pub route: Route,
    /// The unit the file says its numbers are in.
    pub unit: Option<Units>,
    /// The unit is a STEP file's, whose mesh may be in other numbers.
    pub step: bool,
    /// The lengths of the curves of the file, in metres for a STEP file,
    /// and the one taken (from 0).
    pub curves: Vec<f64>,
    pub curve: usize,
    /// Points the file has for the path, more than were taken of a very
    /// long list or a curve.
    pub read: usize,
    /// Curves of a STEP file that could not be read.
    pub skipped: usize,
}

/// Read the path in the file at `path`; `curve` (from 0) picks one of a
/// STEP file, else the longest.
pub fn read(path: &Path, curve: Option<usize>) -> Result<RouteFile, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let step = crate::geometry::is_step(path);
    if !step && size > MAX_CSV {
        return Err(format!(
            "the file has {size} bytes, more than the {MAX_CSV} read"
        ));
    }
    let mut f = if step {
        // The size is checked again, against that of a STEP file.
        if size > mesh_step::step::MAX_STEP_BYTES as u64 {
            return Err(format!("the STEP file has {size} bytes, too many to read"));
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        from_step(&bytes, curve.unwrap_or(0))?
    } else {
        if curve.is_some_and(|c| c > 0) {
            return Err("only a STEP file has several curves".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        from_csv(&String::from_utf8_lossy(&bytes))?
    };
    if f.route.name.is_none() {
        f.route.name = path.file_stem().map(|n| n.to_string_lossy().into_owned());
    }
    Ok(f)
}

fn from_step(bytes: &[u8], curve: usize) -> Result<RouteFile, String> {
    let all = read_step_curves(bytes).map_err(|e| e.message)?;
    let n = all.curves.len();
    let Some(c) = all.curves.get(curve) else {
        return Err(match (n, all.skipped) {
            (0, 0) => "the STEP file has no curve of its own, only faces: export the sketch or \
                       the wire of the path"
                .into(),
            (0, k) => format!("none of the {k} curves of the STEP file could be read"),
            _ => format!("no curve {}; the STEP file has {n}", curve + 1),
        });
    };
    Ok(RouteFile {
        route: Route {
            points: fit(&c.points, c.closed, OFF * c.length),
            closed: c.closed,
            ..Route::default()
        },
        unit: Some(Units::Metres),
        step: true,
        curves: all.curves.iter().map(|c| c.length).collect(),
        curve,
        read: c.points.len(),
        skipped: all.skipped,
    })
}

/// What separates the numbers of a row, and whether they have a decimal
/// comma.
#[derive(Clone, Copy)]
struct Style {
    cut: Option<char>,
    comma: bool,
}

/// In the order they are tried: the first that gives three numbers.
const STYLES: [Style; 6] = [
    Style {
        cut: Some(';'),
        comma: false,
    },
    Style {
        cut: Some(';'),
        comma: true,
    },
    Style {
        cut: Some('\t'),
        comma: true,
    },
    Style {
        cut: Some(','),
        comma: false,
    },
    Style {
        cut: None,
        comma: false,
    },
    Style {
        cut: None,
        comma: true,
    },
];

impl Style {
    fn cells(self, line: &str) -> Vec<&str> {
        match self.cut {
            Some(c) => line
                .split(c)
                .map(|x| x.trim().trim_matches('"').trim())
                .collect(),
            None => line.split_whitespace().collect(),
        }
    }

    fn number(self, cell: &str) -> Option<f64> {
        let v = if self.comma {
            cell.replace(',', ".").parse::<f64>()
        } else {
            cell.parse::<f64>()
        };
        v.ok().filter(|v| v.is_finite())
    }

    fn numbers(self, line: &str) -> usize {
        let cells = self.cells(line);
        cells.iter().filter(|c| self.number(c).is_some()).count()
    }
}

/// Which axis a column's name means, and the unit it says in brackets:
/// `x`, `X [mm]`, `x-coordinate`, `Points:0`.
fn column(name: &str) -> (Option<usize>, Option<Units>) {
    let low = name.to_lowercase();
    let (word, unit) = match low.split_once(['[', '(']) {
        Some((w, u)) => (w.trim(), Units::of(u.trim_end_matches([']', ')']).trim())),
        None => (low.trim(), None),
    };
    let axis = ["x", "y", "z"].iter().position(|a| {
        word == *a
            || ["-coordinate", "_coordinate", " coordinate"]
                .iter()
                .any(|c| word.strip_suffix(c) == Some(a))
    });
    let axis = axis.or_else(|| {
        let n = word
            .strip_prefix("points")
            .or_else(|| word.strip_prefix("coordinates"))?;
        ["0", "1", "2"]
            .iter()
            .position(|k| n.strip_prefix([':', '_']) == Some(k))
    });
    (axis, unit)
}

fn from_csv(text: &str) -> Result<RouteFile, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut head = String::new();
    let mut rows: Vec<(usize, &str)> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if let Some(t) = line.strip_prefix('#') {
            head.push_str(t.strip_prefix(' ').unwrap_or(t));
            head.push('\n');
        } else if !line.is_empty() {
            rows.push((n + 1, line));
        }
    }
    let mut f = header(&head)?;
    // A row of names may come first; the style is that of the numbers.
    let probe = rows.get(1).or(rows.first());
    let style = probe.and_then(|r| STYLES.into_iter().find(|s| s.numbers(r.1) >= 3));
    let Some(style) = style else {
        return Err(
            "no list of points: each row needs three numbers, x, y and z, \
                    separated by commas, semicolons, tabs or blanks"
                .into(),
        );
    };
    let mut at = [0, 1, 2];
    if rows.first().is_some_and(|r| style.numbers(r.1) < 3) {
        let names = style.cells(rows.remove(0).1);
        let mut found = [None; 3];
        for (k, name) in names.iter().enumerate() {
            let (axis, unit) = column(name);
            if let Some(a) = axis
                && found[a].is_none()
            {
                found[a] = Some(k);
                f.unit = f.unit.or(unit);
            }
        }
        if let [Some(x), Some(y), Some(z)] = found {
            at = [x, y, z];
        }
    }
    let mut points = Vec::with_capacity(rows.len());
    for (n, line) in rows {
        let cells = style.cells(line);
        let mut p = [0.0; 3];
        for (v, k) in p.iter_mut().zip(at) {
            let cell = cells.get(k).copied().unwrap_or_default();
            *v = style
                .number(cell)
                .ok_or_else(|| format!("line {n}: no number where a coordinate must be"))?;
        }
        points.push(p);
    }
    f.read = points.len();
    // A round written out to where it began.
    if points.len() > 3 && points.first() == points.last() {
        points.pop();
        f.route.closed = true;
    }
    if points.len() > MAX_POINTS {
        let line = length(&points);
        points = fit(&points, f.route.closed, OFF * line);
    }
    f.route.points = points;
    f.curves = vec![length(&f.route.curve().0)];
    Ok(f)
}

/// The TOML header; comments of other programs are none.
fn header(text: &str) -> Result<RouteFile, String> {
    let mut f = RouteFile::default();
    let Ok(t) = text.parse::<toml::Table>() else {
        return Ok(f);
    };
    let word = |k: &str| t.get(k).and_then(|v| v.as_str());
    match word("format") {
        Some(FORMAT) => {}
        Some(other) => return Err(format!("it is a {other} file, not a {FORMAT} one")),
        None => return Ok(f),
    }
    match t.get("version").and_then(toml::Value::as_integer) {
        Some(1..=VERSION) => {}
        v => {
            return Err(format!(
                "version {} of the file is not read; {VERSION} is",
                v.map_or("?".into(), |v| v.to_string())
            ));
        }
    }
    if let Some(u) = word("unit") {
        f.unit = Some(Units::of(u).ok_or_else(|| format!("unit {u}: say mm, cm, m or in"))?);
    }
    f.route.name = word("name").map(str::to_string);
    f.route.closed = t.get("closed").and_then(|v| v.as_bool()) == Some(true);
    f.route.look = match t.get("look") {
        None => Look::Ahead,
        Some(v) => match (v.as_str(), v.as_array()) {
            (Some("ahead"), _) => Look::Ahead,
            (Some("center"), _) => Look::Center,
            (_, Some(p)) if p.len() == 3 => {
                let mut at = [0.0; 3];
                for (a, v) in at.iter_mut().zip(p) {
                    let v = v.as_float().or(v.as_integer().map(|i| i as f64));
                    *a = v.ok_or("look needs three numbers")?;
                }
                Look::At(at)
            }
            _ => return Err("look: say ahead, center or a place [x, y, z]".into()),
        },
    };
    Ok(f)
}

/// `r` as a CSV file, its numbers in `unit` (`None`: one that has no name
/// here) and in full precision. A
/// shape is written as the points it has.
pub fn to_csv(r: &Route, unit: Option<Units>) -> String {
    let mut t = toml::Table::new();
    t.insert("format".into(), FORMAT.into());
    t.insert("version".into(), VERSION.into());
    if let Some(u) = unit {
        t.insert("unit".into(), u.name().into());
    }
    if let Some(n) = &r.name {
        t.insert("name".into(), n.as_str().into());
    }
    if r.closed {
        t.insert("closed".into(), true.into());
    }
    let look = match r.look {
        Look::Ahead => None,
        Look::Center if r.shape.is_none() => Some("center".into()),
        _ => r
            .target()
            .map(|p| toml::Value::Array(p.into_iter().map(toml::Value::Float).collect())),
    };
    if let Some(l) = look {
        t.insert("look".into(), l);
    }
    let mut out: String = t.to_string().lines().map(|l| format!("# {l}\n")).collect();
    out.push_str("x,y,z\n");
    for p in &r.points {
        out.push_str(&format!("{},{},{}\n", p[0], p[1], p[2]));
    }
    out
}

/// Points of `line` whose smooth curve ([`Route::curve`]) keeps within
/// `off` of it, at most as many as a path has.
pub fn fit(line: &[[f64; 3]], closed: bool, off: f64) -> Vec<[f64; 3]> {
    choose(line, &[], closed, off).0
}

/// As [`fit`], for a line with the way you look at each of its points
/// (`aims`, or none): the points chosen also carry that way within
/// [`AIM_OFF`] degrees, turning evenly from one to the next.
pub(crate) fn choose(
    line: &[[f64; 3]],
    aims: &[DVec3],
    closed: bool,
    off: f64,
) -> (Vec<[f64; 3]>, Vec<DVec3>) {
    let aimed = aims.len() == line.len();
    let mut ends: Vec<([f64; 3], DVec3)> = line
        .iter()
        .enumerate()
        .map(|(i, p)| (*p, if aimed { aims[i] } else { DVec3::ZERO }))
        .collect();
    // Once more round to the first point, so each piece of a closed one
    // has an end.
    if closed {
        ends.extend(ends.first().copied());
    }
    ends.dedup_by_key(|e| e.0);
    let (ends, ways): (Vec<_>, Vec<_>) = ends.into_iter().unzip();
    if ends.len() < 2 {
        return (ends, if aimed { ways } else { Vec::new() });
    }
    // A long straight piece gets places of its own to compare at.
    let step = length(&ends) / FILL as f64;
    let mut line = vec![ends[0]];
    let mut aims = vec![ways[0]];
    for (w, u) in ends.windows(2).zip(ways.windows(2)) {
        let n = (length(w) / step).round().max(1.0) as usize;
        let [a, b] = [w[0], w[1]].map(DVec3::from);
        line.extend((1..n).map(|i| <[f64; 3]>::from(a.lerp(b, i as f64 / n as f64))));
        aims.extend((1..n).map(|i| turned(u[0], u[1], i as f64 / n as f64)));
        line.push(w[1]);
        aims.push(u[1]);
    }
    let last = line.len() - 1;
    let mut along = vec![0.0];
    for w in line.windows(2) {
        along.push(along[along.len() - 1] + length(w));
    }
    let whole = along[last];
    let at = |s: f64| along.partition_point(|x| *x < s).min(last);
    let corner = |i: &usize| {
        let [a, b, c] = [i - 1, *i, i + 1].map(|k| DVec3::from(line[k]));
        (b - a).angle_between(c - b).to_degrees() > CORNER
    };
    let mut chosen: Vec<usize> = (1..last).filter(corner).collect();
    // A line that is all corners has no smooth pieces to keep whole.
    if chosen.len() > MAX_POINTS / 4 {
        chosen.clear();
    }
    chosen.push(0);
    if closed {
        chosen.extend((1..4).map(|k| at(whole * k as f64 / 4.0)));
    } else {
        chosen.push(last);
    }
    chosen.sort_unstable();
    chosen.dedup();
    loop {
        let points: Vec<[f64; 3]> = chosen.iter().map(|k| line[*k]).collect();
        let r = Route {
            points,
            closed,
            ..Route::default()
        };
        let (curve, of) = r.curve();
        let mut more = Vec::new();
        let mut from = 0;
        let spans = chosen.len() - usize::from(!closed);
        for k in 0..spans {
            let a = chosen[k];
            let b = chosen.get(k + 1).copied().unwrap_or(last);
            let to = from + of[from..].iter().take_while(|o| **o as usize == k).count();
            let piece = &curve[from..=to.min(curve.len() - 1)];
            from = to;
            // Both go the same way, so the nearest place only moves on.
            let mut j = 0;
            let mut near = true;
            for p in line.iter().take(b).skip(a + 1) {
                let far = |j: usize| apart(*p, piece[j], piece[j + 1]);
                let mut d = far(j);
                while j + 2 < piece.len() && far(j + 1) <= d {
                    j += 1;
                    d = far(j);
                }
                if d > off {
                    near = false;
                    break;
                }
            }
            if near && aimed {
                near = (a + 1..b).all(|i| {
                    let t = (along[i] - along[a]) / (along[b] - along[a]);
                    let d = turned(aims[a], aims[b], t);
                    d.angle_between(aims[i]).to_degrees() <= AIM_OFF
                });
            }
            if !near {
                let half = 0.5 * (along[a] + along[b]);
                more.push(at(half).clamp(a + 1, b - 1));
            }
        }
        more.truncate(MAX_POINTS - chosen.len().min(MAX_POINTS));
        if more.is_empty() {
            let ways = chosen.iter().map(|k| aims[*k]);
            return (r.points, ways.filter(|_| aimed).collect());
        }
        chosen.extend(more);
        chosen.sort_unstable();
    }
}

/// The way between `a` and `b` at `t`.
pub(crate) fn turned(a: DVec3, b: DVec3, t: f64) -> DVec3 {
    a.lerp(b, t).try_normalize().unwrap_or(a)
}

/// How far `p` is from the piece `a`–`b`.
fn apart(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let [p, a, b] = [p, a, b].map(DVec3::from);
    let ab = b - a;
    let l = ab.length_squared();
    let t = if l > 0.0 { (p - a).dot(ab) / l } else { 0.0 };
    p.distance(a + ab * t.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: [[f64; 3]; 3] = [[1.5, 2.0, -3.25], [4.0, 5.5, 6.0], [7.0, 8.0, 9e-3]];

    /// Invariant: the same points come out of the ways programs write
    /// them: commas, semicolons with a decimal comma, tabs, blanks, a row
    /// of names in any order, comments, quotes, Windows line ends. Breaks
    /// when a decimal comma parts a number or a column is taken for
    /// another.
    #[test]
    fn lists_of_points_of_other_programs() {
        for (text, unit) in [
            ("1.5,2,-3.25\n4,5.5,6\n7,8,9e-3\n", None),
            ("x;y;z\r\n1,5;2;-3,25\r\n4;5,5;6\r\n7;8;0,009\r\n", None),
            ("1.5;2.0;-3.25\n4.0;5.5;6.0\n7.0;8.0;0.009\n", None),
            (
                "\u{feff}# made elsewhere\n1.5\t2\t-3.25\n\n4\t5.5\t6\n7\t8\t0.009\n",
                None,
            ),
            ("1.5 2 -3.25\n  4   5.5 6\n7 8 0.009", None),
            ("1,5 2,0 -3,25\n4,0 5,5 6,0\n7,0 8,0 0,009", None),
            ("1.5, 2, -3.25, 10\n4, 5.5, 6, 20\n7, 8, 0.009, 30\n", None),
            (
                "\"t\",\"Z [mm]\",\"X [mm]\",\"Y [mm]\"\n0,-3.25,1.5,2\n1,6,4,5.5\n2,0.009,7,8\n",
                Some(Units::Millimetres),
            ),
            (
                "speed,Points:0,Points:1,Points:2\n9,1.5,2,-3.25\n9,4,5.5,6\n9,7,8,0.009\n",
                None,
            ),
        ] {
            let f = from_csv(text).unwrap();
            assert_eq!(f.route.points, P, "{text}");
            assert_eq!((f.unit, f.route.closed), (unit, false), "{text}");
        }
    }

    /// Invariant: what is no list of points is refused with its reason,
    /// and a broken row with its line. Breaks when a cell that is missing
    /// becomes 0, which would send the flight through the origin.
    #[test]
    fn broken_lists_are_refused() {
        for (text, says) in [
            ("", "three numbers"),
            ("a,b\nc,d\n", "three numbers"),
            ("1,2,3\n4,5\n6,7,8\n", "three numbers"),
            ("1,2,3\n4,5,6\n7,,8\n", "line 3"),
            ("1,2,3\n4,5,6\n7,nan,8\n", "line 3"),
            (
                "# format = \"foehncraft.residuals\"\n1,2,3\n4,5,6\n",
                "foehncraft",
            ),
            (
                "# format = \"murmelcraft.flight-path\"\n# version = 9\n1,2,3\n",
                "version 9",
            ),
            (
                "# format = \"murmelcraft.flight-path\"\n# version = 1\n# unit = \"ell\"\n1,2,3\n",
                "ell",
            ),
        ] {
            let e = from_csv(text).unwrap_err();
            assert!(e.contains(says), "{text:?}: {e}");
        }
    }

    /// Invariant: a path written and read again is the same to the last
    /// bit, with its name, its round and where it looks. Breaks when
    /// numbers are rounded; then a flight would not repeat exactly.
    #[test]
    fn a_path_comes_back_exactly() {
        let thirds = [[1.0 / 3.0, -2.0e-7 / 3.0, 1e10 / 7.0], P[0], P[1]];
        for look in [Look::Ahead, Look::Center, Look::At([0.1, 1.0, 1.0 / 3.0])] {
            let r = Route {
                name: Some("Round \"A\" # 1".into()),
                points: thirds.to_vec(),
                closed: true,
                look,
                ..Route::default()
            };
            let f = from_csv(&to_csv(&r, Some(Units::Inches))).unwrap();
            assert_eq!(f.unit, Some(Units::Inches));
            assert_eq!(f.route, r);
        }
        // A list that ends where it began is a round.
        let f = from_csv("0,0,0\n1,0,0\n1,1,0\n0,0,0\n").unwrap();
        assert_eq!((f.route.points.len(), f.route.closed), (3, true));
        // The centre of a shape becomes a place.
        let r = Route {
            look: Look::Center,
            ..Route::of(crate::route::Shape::Circle {
                center: [1.0, 2.0, 3.0],
                axis: [0.0, 0.0, 1.0],
                radius: 2.0,
                start_deg: 0.0,
            })
        };
        let f = from_csv(&to_csv(&r, None)).unwrap();
        assert_eq!(f.route.look, Look::At([1.0, 2.0, 3.0]));
    }

    /// The farthest `line` is from the curve of `points`.
    fn off(line: &[[f64; 3]], points: &[[f64; 3]], closed: bool) -> f64 {
        let r = Route {
            points: points.to_vec(),
            closed,
            ..Route::default()
        };
        let c = r.curve().0;
        let near = |p: &[f64; 3]| {
            c.windows(2)
                .map(|w| apart(*p, w[0], w[1]))
                .fold(f64::INFINITY, f64::min)
        };
        line.iter().map(near).fold(0.0, f64::max)
    }

    /// Invariant: a curve becomes few points, and the path through them
    /// keeps as near to it as asked, also round a corner and for a ring.
    /// Breaks when the smooth curve swings out beside a corner, or a ring
    /// is left open.
    #[test]
    fn few_points_follow_a_curve() {
        let turn = |i: usize| i as f64 / 1000.0 * std::f64::consts::TAU;
        let ring: Vec<[f64; 3]> = (0..1000)
            .map(|i| [turn(i).cos(), turn(i).sin(), 0.0])
            .collect();
        let p = fit(&ring, true, 1e-3);
        assert!(p.len() <= 24, "{}", p.len());
        assert!(off(&ring, &p, true) <= 1.01e-3);
        // A corner between two straight lines.
        let mut bent: Vec<[f64; 3]> = (0..=500).map(|i| [i as f64 / 500.0, 0.0, 0.0]).collect();
        bent.extend((1..=500).map(|i| [1.0, i as f64 / 500.0, 0.0]));
        let p = fit(&bent, false, 1e-3);
        assert!(p.len() <= 30, "{}", p.len());
        assert!(off(&bent, &p, false) <= 1.01e-3);
        assert!(p.contains(&[1.0, 0.0, 0.0]));
        // The same corner, and a square, given by their corners alone.
        let few = [bent[0], [1.0, 0.0, 0.0], bent[1000]];
        assert!(off(&bent, &fit(&few, false, 1e-3), false) <= 1.01e-3);
        let square = [few[0], few[1], few[2], [0.0, 1.0, 0.0]];
        let r = Route {
            points: fit(&square, true, 1e-3),
            closed: true,
            ..Route::default()
        };
        let long = length(&r.curve().0);
        assert!((long - 4.0).abs() < 0.02, "{long}");
        // A straight line keeps its ends alone.
        assert_eq!(fit(&bent[..400], false, 1e-3).len(), 2);
    }

    /// Invariant: the wire of a STEP file is a path along it, in metres,
    /// and a file with several curves gives the one asked for. Breaks
    /// when the shorter one is taken or a file without any is a path.
    #[test]
    fn a_cad_curve_is_a_path() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-fixtures/step/");
        let file = |n: &str, c| read(Path::new(&format!("{dir}{n}")), c);
        let f = file("path_and_box.step", None).unwrap();
        assert_eq!(f.route.name.as_deref(), Some("path_and_box"));
        assert_eq!((f.unit, f.route.closed), (Some(Units::Metres), false));
        let long = 0.18 + 0.05 * std::f64::consts::FRAC_PI_2;
        let mine = length(&f.route.curve().0);
        assert!((mine - long).abs() < 1e-3 * long, "{mine}");
        assert!(f.route.points.len() < 60, "{}", f.route.points.len());
        let f = file("path_rings_inch.step", Some(1)).unwrap();
        assert!(f.route.closed && f.curves.len() == 2 && f.curve == 1);
        let e = file("path_rings_inch.step", Some(2)).unwrap_err();
        assert!(e.contains("has 2"), "{e}");
        let f = file("path_rings_inch.step", None).unwrap();
        let long = length(&f.route.curve().0);
        assert!((long - 0.16).abs() < 1e-3 * 0.16, "{long}");
        let e = file("elbow.step", None).unwrap_err();
        assert!(e.contains("no curve"), "{e}");
    }
}
