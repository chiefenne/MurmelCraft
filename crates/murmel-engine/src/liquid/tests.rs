use std::collections::HashMap;

use murmel_mesh::field::{Field, Location, Results};

use super::*;

/// `n` cubed cubes of side 1.
fn hexes(n: usize) -> Mesh {
    let id = |i: usize, j: usize, k: usize| (k * (n + 1) + j) * (n + 1) + i;
    let (mut pts, mut conn, mut offs, mut types) =
        (String::new(), String::new(), String::new(), String::new());
    for k in 0..=n {
        for j in 0..=n {
            for i in 0..=n {
                pts.push_str(&format!("{i} {j} {k} "));
            }
        }
    }
    let mut c = 0;
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                for (a, b, d) in [
                    (0, 0, 0),
                    (1, 0, 0),
                    (1, 1, 0),
                    (0, 1, 0),
                    (0, 0, 1),
                    (1, 0, 1),
                    (1, 1, 1),
                    (0, 1, 1),
                ] {
                    conn.push_str(&format!("{} ", id(i + a, j + b, k + d)));
                }
                c += 8;
                offs.push_str(&format!("{c} "));
                types.push_str("12 ");
            }
        }
    }
    let xml = format!(
        r#"<?xml version="1.0"?>
<VTKFile type="UnstructuredGrid" version="1.0" byte_order="LittleEndian">
<UnstructuredGrid><Piece NumberOfPoints="{}" NumberOfCells="{}">
<Points><DataArray type="Float64" NumberOfComponents="3" format="ascii">{pts}</DataArray></Points>
<Cells>
<DataArray type="Int64" Name="connectivity" format="ascii">{conn}</DataArray>
<DataArray type="Int64" Name="offsets" format="ascii">{offs}</DataArray>
<DataArray type="UInt8" Name="types" format="ascii">{types}</DataArray>
</Cells></Piece></UnstructuredGrid></VTKFile>"#,
        (n + 1).pow(3),
        n.pow(3)
    );
    let p = std::env::temp_dir().join(format!(
        "murmel-liquid-{}-{:?}.vtu",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&p, xml).unwrap();
    let m = murmel_mesh::read(&p).unwrap();
    let _ = std::fs::remove_file(p);
    m
}

/// The liquid of a shape in the cells: how many of the points about a
/// cell's middle (the cells fill space as the points nearest to it) lie
/// inside. `h` is the distance of hexahedra's middles.
fn fill(mesh: &Mesh, h: f64, bcc: bool, inside: &dyn Fn([f64; 3]) -> bool) -> Vec<f64> {
    let s = 8;
    (0..mesh.cell_count())
        .map(|c| {
            let m = crate::inspect::cell_centroid(mesh, c);
            let (mut k, mut t) = (0, 0);
            for q in 0..s * s * s {
                let d =
                    [q % s, q / s % s, q / s / s].map(|i| ((i as f64 + 0.5) / s as f64 - 0.5) * h);
                // a truncated octahedron inside its cube
                if bcc && d.iter().map(|x| x.abs()).sum::<f64>() > 0.75 * h {
                    continue;
                }
                t += 1;
                k += usize::from(inside([0, 1, 2].map(|i| m[i] + d[i])));
            }
            k as f64 / t as f64
        })
        .collect()
}

fn capsule(mid: [f64; 3], half: f64, r: f64) -> impl Fn([f64; 3]) -> bool {
    let u = {
        let a = [1.0, 0.45, 0.2];
        let n = f64::sqrt(a.iter().map(|x: &f64| x * x).sum());
        a.map(|x| x / n)
    };
    move |p| {
        let d = [0, 1, 2].map(|i| p[i] - mid[i]);
        let t = (d[0] * u[0] + d[1] * u[1] + d[2] * u[2]).clamp(-half, half);
        [0, 1, 2]
            .map(|i| (d[i] - t * u[i]).powi(2))
            .iter()
            .sum::<f64>()
            < r * r
    }
}

fn smear(mesh: &Mesh, a: &[f64], times: usize) -> Vec<f64> {
    let mut a = a.to_vec();
    for _ in 0..times {
        let b = a.clone();
        for c in 0..a.len() {
            let (mut s, mut k) = (b[c] * 6.0, 6.0);
            for f in mesh.cell(c) {
                let o = mesh.across(f.id as usize, c as u32);
                if o != murmel_mesh::NO_CELL {
                    s += b[o as usize];
                    k += 1.0;
                }
            }
            a[c] = s / k;
        }
    }
    a
}

/// Cubes and the 14-sided cells of a honeycomb, each with the distance of
/// its cells' middles, whether they are 14-sided, and the size of a cell.
fn meshes(n: usize) -> [(&'static str, Mesh, f64, bool, f64); 2] {
    let m = murmel_mesh::synth::honeycomb(n * 3 / 5);
    let h = 1.0 / (n * 3 / 5 - 1) as f64;
    [
        ("cubes", hexes(n), 1.0, false, 1.0),
        ("honeycomb", m, h, true, h / 2f64.cbrt()),
    ]
}

/// Every edge of the surface lies between two triangles that run along
/// it in opposite directions: closed, and one side inside.
fn closed(b: &Body) -> bool {
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for t in b.triangles() {
        let t = t.corners();
        for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((i.min(j), i.max(j))).or_default() += if i < j { 1 } else { -1 };
        }
    }
    edges.values().all(|&n| n == 0)
}

fn ball(p: [f64; 3], c: [f64; 3], r: f64) -> bool {
    (0..3).map(|i| (p[i] - c[i]).powi(2)).sum::<f64>() < r * r
}

/// Invariant: threads, sheets and drops from one cell up keep 95 to 105 %
/// of the volume the cells hold, in one closed piece, on cubes and on
/// polyhedra, sharp as the solver's sub-cells leave them and smeared over
/// a few cells (the plan's "done when"; an iso-surface of one half keeps
/// 10 % of the thinnest thread, in nine pieces). Breaks when the level
/// stops following the liquid, a window no longer weighs what is in it,
/// or the evened shell is not brought back to its volume.
#[test]
fn thin_liquid_keeps_its_volume_in_one_piece() {
    for (name, mesh, h, bcc, w) in meshes(20) {
        let mid = mesh.bounds().center();
        for (kind, d, smeared) in [
            ("thread", 1.0, 0),
            ("thread", 1.5, 2),
            ("thread", 2.0, 0),
            ("thread", 4.0, 0),
            ("sheet", 1.0, 2),
            ("drop", 2.0, 0),
        ] {
            let thread = capsule(mid, 6.0 * w, 0.5 * d * w);
            let inside = |p: [f64; 3]| {
                let q = [0, 1, 2].map(|i| (p[i] - mid[i]) / w);
                match kind {
                    "thread" => thread(p),
                    "sheet" => {
                        let z = 0.2 * q[0] + 0.1 * q[1] + 0.97 * q[2];
                        z.abs() < 0.5 * d && q[0].hypot(q[1]) < 6.0
                    }
                    _ => ball(q, [0.0; 3], 0.5 * d),
                }
            };
            let b = Body::of(&mesh, &smear(&mesh, &fill(&mesh, h, bcc, &inside), smeared));
            let f = b.facts;
            let what = format!("{name}, {kind} of {d} cells, smeared {smeared}: {f:?}");
            assert!((0.95..1.05).contains(&(f.drawn / f.volume)), "{what}");
            assert_eq!((f.pieces, f.bubbles), (1, 0), "{what}");
            assert!(closed(&b), "{what}");
            // (two cells across, no cell of it need be full)
            if d < 1.6 {
                assert!(f.thin > 0.95, "{what}");
            }
            if d > 3.0 {
                assert!(f.thin < 0.2, "{what}");
            }
        }
    }
}

/// Invariant: a pool over the whole floor keeps its level to a hundredth
/// of a cell, up to the walls, and is closed there. Breaks when the
/// evening pulls the rim up or down a wall, or lids are missing where
/// full cells far from the surface touch the boundary.
#[test]
fn a_pool_stays_flat_up_to_its_walls() {
    let mesh = hexes(12);
    let share = fill(&mesh, 1.0, false, &|p| p[2] < 4.625);
    let b = Body::of(&mesh, &share);
    assert!(closed(&b));
    assert!((b.facts.drawn / b.facts.volume - 1.0).abs() < 1e-3);
    assert_eq!((b.facts.pieces, b.facts.bubbles), (1, 0));
    assert!(b.facts.thin < 1e-9, "{:?}", b.facts);
    for (t, lid) in b.shell.tris.iter().zip(&b.shell.lid) {
        for &i in t.iter().filter(|_| !lid) {
            let z = b.shell.points[i as usize][2];
            assert!((z - 4.625).abs() < 0.01, "{z}");
        }
    }
}

/// Invariant: what the result keeps apart stays apart and what it joins
/// stays joined: two drops a cell apart are two pieces, a jet of 1.2
/// cells running into a pool is one with it, and the gas bubbles of a
/// pool stay bubbles, with the volume right each time. Breaks when
/// windows merge what is near (drops), a raised level cuts a thread off
/// at a thick neighbour (jet), or only the sum of the volumes is kept.
#[test]
fn pieces_and_bubbles_are_those_of_the_result() {
    for (name, mesh, h, bcc, w) in meshes(20) {
        let mid = mesh.bounds().center();
        let of = |f: &dyn Fn([f64; 3]) -> bool| {
            let share = fill(
                &mesh,
                h,
                bcc,
                &|p| f([0, 1, 2].map(|i| (p[i] - mid[i]) / w)),
            );
            let b = Body::of(&mesh, &share);
            assert!(closed(&b), "{name}");
            let f = b.facts;
            assert!((f.drawn / f.volume - 1.0).abs() < 0.02, "{name}: {f:?}");
            (f.pieces, f.bubbles)
        };
        let drops = of(&|q| ball(q, [-2.7, 0.1, 0.2], 2.0) || ball(q, [2.5, 0.0, 0.1], 2.0));
        assert_eq!(drops, (2, 0), "{name}: drops");
        let jet =
            of(&|q| q[2] < -4.3 || (q[2] < 6.0 && (q[0] - 0.1 * q[2]).hypot(q[1] - 0.2) < 0.6));
        assert_eq!(jet, (1, 0), "{name}: jet into a pool");
        let bubbles = of(&|q| {
            q[2] < 2.35 && !ball(q, [-0.7, 0.2, -3.0], 1.0) && !ball(q, [4.0, 0.2, -3.0], 2.5)
        });
        assert_eq!(bubbles, (1, 2), "{name}: bubbles in a pool");
    }
}

/// Invariant: the liquid's field is found by its name alone when its
/// values can be shares, and a vector, a pressure or a missing name is
/// told apart. Breaks when the values of some other field are drawn as
/// liquid, or FoehnCraft's or OpenFOAM's name is no longer known.
#[test]
fn the_field_of_the_liquid_is_found_and_checked() {
    let mesh = hexes(3);
    let n = mesh.cell_count();
    let field = |name: &str, components: usize, v: f64| Field {
        name: name.into(),
        unit: None,
        location: Location::Cell,
        components,
        values: vec![v; n * components],
    };
    let set = |fields: Vec<Field>| {
        FieldSet::new(Results {
            fields,
            ..Default::default()
        })
    };
    let s = set(vec![
        field("pressure", 1, 3.0),
        field("velocity", 3, 0.5),
        field("volume_fraction", 1, 1.0),
    ]);
    assert_eq!(find_field(&mesh, &s).as_deref(), Some("volume_fraction"));
    assert_eq!(check(&mesh, &s, "pressure"), Err(Problem::Range));
    assert_eq!(check(&mesh, &s, "velocity"), Err(Problem::Vector));
    assert_eq!(check(&mesh, &s, "nothing"), Err(Problem::None));
    let s = set(vec![field("alpha.water", 1, 0.5)]);
    assert_eq!(find_field(&mesh, &s).as_deref(), Some("alpha.water"));
    // (a name alone is not enough)
    let s = set(vec![field("alpha1", 1, 7.0)]);
    assert_eq!(find_field(&mesh, &s), None);
}
