//! The curves of a STEP file that belong to no face: a sketch, a wire, a
//! wireframe model, as a flight path is drawn in a CAD program
//! (docs/streamline-ride.md). [`crate::step`] reads the faces of the same
//! file; a file may have both, a part with its path in one drawing.
//!
//! The parser is step-io, which mesh-step reads the faces with (ISO
//! 10303-42: `GEOMETRIC_SET`, `GEOMETRIC_CURVE_SET` and the edges of a
//! wireframe). It gives each curve as an exact rational B-spline; here it
//! becomes a fine line, and pieces whose ends meet become one curve.
//!
//! Where an assembly places its parts is not followed: a curve is where
//! its own part has it.

use std::collections::HashSet;

use mesh_step::Vec3;
use mesh_step::cad::NurbsCurve;
use mesh_step::step::{MAX_STEP_BYTES, is_step};
use step_io::scene::{NurbsCurve as Read, SetElement};

use crate::MeshError;

/// How far the fine line is off the curve, as a share of the curve's
/// length; and the most points of all curves of a file.
const OFF: f64 = 2e-6;
const MOST: usize = 2_000_000;
/// Ends nearer than this (metres), or than this share of what the curves
/// span, meet.
const MEET: f64 = 1e-7;
const MEET_SHARE: f64 = 1e-6;

/// A curve of the file, in metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepCurve {
    /// A line so fine that it is the curve; a closed one does not repeat
    /// its first point.
    pub points: Vec<[f64; 3]>,
    pub closed: bool,
    pub length: f64,
}

/// The curves of a STEP file, the longest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepCurves {
    pub curves: Vec<StepCurve>,
    /// The file's length unit.
    pub unit: String,
    /// Curves that could not be read, such as a line without ends.
    pub skipped: usize,
}

/// Read the curves of a STEP file's bytes; none is no error.
pub fn read_step_curves(bytes: &[u8]) -> Result<StepCurves, MeshError> {
    let bad = |m: String| MeshError::new("MESH033", m);
    if bytes.len() > MAX_STEP_BYTES {
        return Err(bad(format!(
            "the STEP file has {} bytes, more than the {MAX_STEP_BYTES} read",
            bytes.len()
        )));
    }
    if !is_step(bytes) {
        return Err(bad("it is no STEP file".into()));
    }
    let start = bytes.windows(3).position(|w| w == b"ISO").unwrap_or(0);
    // The closure owns nothing that outlives a panic in the parser.
    std::panic::catch_unwind(|| read(&bytes[start..])).unwrap_or_else(|_| {
        Err(bad(
            "the STEP file could not be read: a part of it is damaged or not standard".into(),
        ))
    })
}

fn read(bytes: &[u8]) -> Result<StepCurves, MeshError> {
    let bad = |m: String| MeshError::new("MESH033", m);
    let (model, _) =
        step_io::read(bytes).map_err(|e| bad(format!("the STEP file could not be read: {e}")))?;
    let scene = model.scene();
    let (unit, metres) = match scene.units().length {
        Some(u) if u.to_si.is_finite() && u.to_si > 0.0 => (u.name, u.to_si),
        _ => return Err(bad("the STEP file has no length unit".into())),
    };
    let mut skipped = 0;
    let mut pieces: Vec<NurbsCurve> = Vec::new();
    let mut take = |c: Option<Read>| match c.and_then(|c| exact(c, metres)) {
        Some(c) => pieces.push(c),
        None => skipped += 1,
    };
    for set in scene.all_geometric_sets() {
        for e in set.elements() {
            if let SetElement::Curve(c) = e {
                take(c.to_nurbs());
            }
        }
    }
    // The edges of a wireframe; those of the faces are no path.
    let of_faces: HashSet<_> = scene
        .all_faces()
        .flat_map(|f| f.bounds().collect::<Vec<_>>())
        .flat_map(|b| b.edges().collect::<Vec<_>>())
        .map(|e| e.key())
        .collect();
    for e in scene.all_edges().filter(|e| !of_faces.contains(&e.key())) {
        take(e.to_nurbs());
    }
    let mut left = MOST;
    let mut lines = Vec::new();
    for c in &pieces {
        let line = fine(c, &mut left);
        if line.windows(2).any(|w| w[0] != w[1]) {
            lines.push(line);
        }
    }
    let mut curves = joined(lines);
    // The longest first; of the same length in the file's order.
    curves.sort_by(|a, b| b.length.total_cmp(&a.length));
    Ok(StepCurves {
        curves,
        unit,
        skipped,
    })
}

/// The B-spline as mesh-step holds it, in metres.
fn exact(c: Read, metres: f64) -> Option<NurbsCurve> {
    let points = c
        .control_points
        .iter()
        .map(|p| Vec3::new(p[0], p[1], p[2]) * metres)
        .collect();
    NurbsCurve::new(c.degree, points, c.weights, c.knots)
}

/// The curve as a fine line: its joints, and between them halves until
/// each piece is straight within [`OFF`].
fn fine(c: &NurbsCurve, left: &mut usize) -> Vec<Vec3> {
    let (a, b) = c.domain();
    let mut joints: Vec<f64> = c
        .knots
        .iter()
        .copied()
        .filter(|k| *k > a && *k < b)
        .collect();
    joints.dedup();
    joints.insert(0, a);
    joints.push(b);
    // The control polygon is no shorter than the curve.
    let around: f64 = c.points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let mut out = vec![c.point(a)];
    for w in joints.windows(2) {
        // A piece of an even bend can meet its chord half way, so it
        // starts with four.
        let n = if c.degree == 1 { 1 } else { 4 };
        for i in 0..n {
            let at = |i: usize| w[0] + (w[1] - w[0]) * i as f64 / n as f64;
            halve(c, [at(i), at(i + 1)], OFF * around, 16, left, &mut out);
        }
    }
    out
}

fn halve(
    c: &NurbsCurve,
    [a, b]: [f64; 2],
    off: f64,
    deep: usize,
    left: &mut usize,
    out: &mut Vec<Vec3>,
) {
    let (p, q) = (out[out.len() - 1], c.point(b));
    let m = 0.5 * (a + b);
    if c.degree > 1 && deep > 0 && *left > 0 && (c.point(m) - (p + q) * 0.5).length() > off {
        // The middle by the parameter need not lie half way; the pieces
        // then get shorter than they must, never too long.
        halve(c, [a, m], off, deep - 1, left, out);
        halve(c, [m, b], off, deep - 1, left, out);
    } else {
        *left = left.saturating_sub(1);
        out.push(q);
    }
}

/// Lines whose ends meet, two at a place, as one curve each. Where three
/// or more meet, the curves end: which way goes on is not said.
fn joined(mut lines: Vec<Vec<Vec3>>) -> Vec<StepCurve> {
    let at: Vec<Vec3> = lines.iter().flat_map(|l| [l[0], l[l.len() - 1]]).collect();
    let (mut min, mut max) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in lines.iter().flatten() {
        for (k, x) in [p.x, p.y, p.z].into_iter().enumerate() {
            min[k] = min[k].min(x);
            max[k] = max[k].max(x);
        }
    }
    let span = (0..3).map(|k| max[k] - min[k]).fold(0.0, f64::max);
    let tol = MEET.max(MEET_SHARE * span);
    // The place of each end: sorted along x, only near ones are compared.
    let mut order: Vec<usize> = (0..at.len()).collect();
    order.sort_by(|a, b| at[*a].x.total_cmp(&at[*b].x));
    let mut place: Vec<usize> = (0..at.len()).collect();
    for (i, &a) in order.iter().enumerate() {
        for &b in &order[i + 1..] {
            if at[b].x - at[a].x > tol {
                break;
            }
            if (at[b] - at[a]).length() <= tol && place[b] == b {
                place[b] = place[a];
            }
        }
    }
    let mut meet: Vec<Vec<usize>> = vec![Vec::new(); at.len()];
    for (e, p) in place.iter().enumerate() {
        meet[*p].push(e);
    }
    // End `e` goes on at the other end that meets it, if there is just one.
    let next = |e: usize| match meet[place[e]].as_slice() {
        [a, b] => Some(if *a == e { *b } else { *a }),
        _ => None,
    };
    let mut done = vec![false; lines.len()];
    let mut out = Vec::new();
    for first in 0..lines.len() {
        if done[first] {
            continue;
        }
        // Back to where it starts, or once round.
        let mut start = 2 * first;
        let mut closed = false;
        while let Some(e) = next(start) {
            start = e ^ 1;
            if e / 2 == first {
                closed = true;
                start = 2 * first;
                break;
            }
        }
        let mut points: Vec<Vec3> = Vec::new();
        let mut from = start;
        loop {
            let k = from / 2;
            done[k] = true;
            let mut line = std::mem::take(&mut lines[k]);
            if from % 2 == 1 {
                line.reverse();
            }
            let skip = usize::from(!points.is_empty());
            points.extend(line.into_iter().skip(skip));
            match next(from ^ 1) {
                Some(e) if !done[e / 2] => from = e,
                _ => break,
            }
        }
        let length = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let ends = [points[0], points[points.len() - 1]];
        // Also a ring something else touches where it starts.
        let closed = closed || (points.len() > 3 && (ends[1] - ends[0]).length() <= tol);
        if closed {
            points.pop();
        }
        out.push(StepCurve {
            points: points.iter().map(|p| [p.x, p.y, p.z]).collect(),
            closed,
            length,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-fixtures/step/");
        std::fs::read(format!("{dir}{name}")).unwrap()
    }

    fn near(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < tol)
    }

    /// Invariant: a wire of a line, an arc and a line beside a solid is one
    /// open curve in metres, in the order it was drawn and as long as it
    /// is; the edges of the solid are none. Breaks when the pieces are not
    /// joined, an edge of a face counts as a curve, or the unit is lost.
    #[test]
    fn a_wire_beside_a_solid_is_one_curve() {
        let c = read_step_curves(&fixture("path_and_box.step")).unwrap();
        assert_eq!((c.curves.len(), c.skipped), (1, 0));
        let w = &c.curves[0];
        assert!(!w.closed);
        let long = 0.18 + 0.05 * std::f64::consts::FRAC_PI_2;
        assert!((w.length - long).abs() < 1e-5 * long, "{}", w.length);
        assert!(near(w.points[0], [0.0; 3], 1e-9), "{:?}", w.points[0]);
        let last = w.points[w.points.len() - 1];
        assert!(near(last, [0.15, 0.05, 0.08], 1e-8), "{last:?}");
        // The middle of the arc is on it.
        let r = |p: &[f64; 3]| ((p[0] - 0.1).powi(2) + (p[1] - 0.05).powi(2)).sqrt();
        let arc = w.points.iter().filter(|p| p[0] > 0.1001 && p[1] < 0.0499);
        assert!(arc.clone().count() > 20);
        assert!(arc.clone().all(|p| (r(p) - 0.05).abs() < 1e-7));
    }

    /// Invariant: a file in inches gives metres, a full circle is closed
    /// and does not repeat its first point, and a file with solids alone
    /// has no curve. Breaks when the factor is that of millimetres, or a
    /// ring is taken for an open curve.
    #[test]
    fn units_rings_and_solids() {
        let c = read_step_curves(&fixture("path_rings_inch.step")).unwrap();
        assert_eq!(c.curves.len(), 2, "{:?}", c.unit);
        // The longest first: a square of 40 mm drawn as four lines in any
        // direction, then a circle of 20 mm across.
        let [square, circle] = [&c.curves[0], &c.curves[1]];
        assert!(square.closed && circle.closed);
        assert_eq!(square.points.len(), 4);
        assert!((square.length - 0.16).abs() < 1e-9, "{}", square.length);
        let round = std::f64::consts::TAU * 0.01;
        assert!((circle.length - round).abs() < 1e-5 * round);
        assert_ne!(circle.points[0], circle.points[circle.points.len() - 1]);
        let none = read_step_curves(&fixture("elbow.step")).unwrap();
        assert_eq!((none.curves.len(), none.skipped), (0, 0));
        let e = read_step_curves(b"solid x\nendsolid x\n").unwrap_err();
        assert_eq!(e.code, "MESH033");
    }

    /// Invariant: where three lines meet the curves end, so none goes on a
    /// way nobody chose. Breaks when a branch is walked through.
    #[test]
    fn a_branch_ends_the_curves() {
        let v = |x: f64, y: f64| Vec3::new(x, y, 0.0);
        let c = joined(vec![
            vec![v(0.0, 0.0), v(1.0, 0.0)],
            vec![v(2.0, 1.0), v(1.0, 0.0)],
            vec![v(1.0, 0.0), v(2.0, -1.0)],
            vec![v(3.0, 1.0), v(2.0, 1.0)],
        ]);
        let ends: Vec<_> = c.iter().map(|c| c.points.len()).collect();
        assert_eq!(ends, [2, 3, 2]);
    }

    /// Invariant: the edges of a wireframe that no face uses are curves.
    /// Breaks when only the curves of geometric sets are read.
    #[test]
    fn wireframe_edges_are_curves() {
        let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
            FILE_NAME('','',(''),(''),'','','');\n\
            FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n\
            #1=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));\n\
            #2=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));\n\
            #3=(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT());\n\
            #4=(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#1,#2,#3)) \
            REPRESENTATION_CONTEXT('',''));\n\
            #10=CARTESIAN_POINT('',(0.,0.,0.));\n#11=CARTESIAN_POINT('',(30.,40.,0.));\n\
            #12=VERTEX_POINT('',#10);\n#13=VERTEX_POINT('',#11);\n\
            #14=DIRECTION('',(0.6,0.8,0.));\n#15=VECTOR('',#14,1.);\n#16=LINE('',#10,#15);\n\
            #17=EDGE_CURVE('',#12,#13,#16,.T.);\n#18=CONNECTED_EDGE_SET('',(#17));\n\
            #19=EDGE_BASED_WIREFRAME_MODEL('',(#18));\n\
            #20=EDGE_BASED_WIREFRAME_SHAPE_REPRESENTATION('',(#19),#4);\n\
            ENDSEC;\nEND-ISO-10303-21;\n";
        let c = read_step_curves(text.as_bytes()).unwrap();
        assert_eq!(c.curves.len(), 1, "{c:?}");
        assert!((c.curves[0].length - 0.05).abs() < 1e-12);
    }
}
