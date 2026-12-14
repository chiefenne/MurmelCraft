//! Round 4, real size: every step of the prototype timed on a surface of
//! about a million triangles (the made-up fine pipe). The steps are the
//! ones a person waits for in the window: opening, pointing, a section, a
//! sweep, an O-grid, the wall's colours, saving.

use std::path::Path;
use std::time::Instant;

use crate::blocks4::{cover, ogrid};
use crate::demo4::{all_blocks, pipe_chain};
use crate::model3::{Ctx3, edge_points3, save3, section_ring};
use crate::shapes3::{BEND_R, PIPE_R};
use crate::surf::{Surf, V3, add3, mul3};

/// One timed step: its name, its seconds, and what it gave.
pub struct Row {
    pub name: String,
    pub seconds: f64,
    pub note: String,
}

struct Clock {
    rows: Vec<Row>,
}

impl Clock {
    fn step<T>(&mut self, name: &str, run: impl FnOnce() -> T, note: impl FnOnce(&T) -> String) -> T {
        let start = Instant::now();
        let value = run();
        let seconds = start.elapsed().as_secs_f64();
        self.rows.push(Row {
            name: name.into(),
            seconds,
            note: note(&value),
        });
        value
    }
}

/// Points in the bend: on its centre line, the way out to the wall (a
/// different way at each) and the way along the pipe.
fn probes(count: usize) -> Vec<(V3, V3, V3)> {
    (0..count)
        .map(|k| {
            let t = std::f64::consts::FRAC_PI_2 * (k as f64 + 0.5) / count as f64;
            let a = 2.399_963 * k as f64 + 0.1;
            let out = [t.sin(), -t.cos(), 0.0];
            (
                [BEND_R * t.sin(), -BEND_R * t.cos(), 0.0],
                add3(mul3(out, a.cos()), [0.0, 0.0, a.sin()]),
                [t.cos(), t.sin(), 0.0],
            )
        })
        .collect()
}

/// Times every step on the built-in shape `shape`, writes the surface,
/// the blocking and the table into `dir`, and returns the rows.
pub fn bench(shape: &str, dir: &Path) -> Result<Vec<Row>, String> {
    let mut clock = Clock { rows: Vec::new() };
    let tris = clock.step(
        "make the triangles",
        || crate::shapes3::builtin(shape),
        |t| t.as_ref().map_or(String::new(), |t| format!("{} triangles", t.len())),
    );
    let tris = tris.ok_or(format!("the shape is {}", crate::shapes3::SHAPES))?;
    let stl = dir.join(format!("{shape}.stl"));
    clock.step(
        "write the STL",
        || crate::shapes3::write_stl_sized(&stl, shape, &tris),
        |_| std::fs::metadata(&stl).map_or(String::new(), |m| format!("{:.0} MB", m.len() as f64 / 1e6)),
    )?;
    drop(tris);
    let surf = clock.step(
        "read the STL, weld, tree, sharp lines",
        || Surf::from_stl(&stl, crate::demo3::CORNER_DEG),
        |s| {
            s.as_ref().map_or(String::new(), |s| {
                format!("{} triangles, {} points, {} sharp lines", s.tris.len(), s.pts.len(), s.lines.len())
            })
        },
    )?;
    let cx = Ctx3 {
        surf: &surf,
        cells: 6,
        smart: true,
        lenient: false,
    };
    let many = probes(10_000);
    clock.step(
        "closest point on the wall, 10 000 times",
        || {
            many.iter()
                .map(|&(c, out, _)| surf.closest(add3(c, mul3(out, 0.8 * PIPE_R))).2)
                .sum::<f64>()
        },
        |sum| format!("mean distance {:.4}", sum / 10_000.0),
    );
    clock.step(
        "ray to the wall, 10 000 times",
        || many.iter().filter(|&&(c, out, _)| surf.ray(c, out).is_some()).count(),
        |hits| format!("{hits} hits"),
    );
    let (centre, out, along) = probes(7)[3];
    clock.step(
        "one cut with a plane",
        || surf.cut(centre, along),
        |loops| format!("{} loop, {} points", loops.len(), loops.iter().map(|l| l.pts.len()).sum::<usize>()),
    );
    let (reach, tri) = surf.ray(centre, out).ok_or("no wall beside the centre line")?;
    let on_wall = add3(centre, mul3(out, reach));
    let normal = clock.step(
        "the duct's section under the pointer",
        || surf.duct_normal(on_wall, tri),
        |n| {
            n.map_or("none".into(), |n| {
                format!(
                    "{:.2} degrees off square",
                    n.iter()
                        .zip(along)
                        .map(|(a, b)| a * b)
                        .sum::<f64>()
                        .abs()
                        .min(1.0)
                        .acos()
                        .to_degrees()
                )
            })
        },
    );
    let normal = normal.ok_or("no section under the point")?;
    clock.step(
        "its four corners",
        || section_ring(&cx, on_wall, normal, on_wall),
        |r| if r.is_some() { "found".into() } else { "none".into() },
    );
    let chain = clock.step(
        "one block per section: a face and four sweeps",
        || pipe_chain(&cx),
        |d| d.as_ref().map_or_else(Clone::clone, |d| format!("{} blocks", d.file.blocks.len())),
    )?;
    let depth = 0.3 * PIPE_R;
    let doc = clock.step(
        "O-grid into all of them",
        || ogrid(&chain, &cx.lenient(), &all_blocks(&chain), depth, 4),
        |d| {
            d.as_ref().map_or_else(Clone::clone, |d| {
                format!("{} blocks, {} corners", d.file.blocks.len(), d.corners().len())
            })
        },
    )?;
    let edges = doc.edges();
    clock.step(
        "every edge's path again (as the view asks)",
        || edges.iter().map(|&(a, b)| edge_points3(&doc, &cx, a, b).len()).sum::<usize>(),
        |n| format!("{} edges, {n} points", edges.len()),
    );
    clock.step(
        "the wall's triangles by the block on them",
        || cover(&doc, &cx),
        |c| format!("{:.1} % under a block", 100.0 * c.share()),
    );
    let topo = dir.join("topo.json");
    clock.step(
        "save, corners put on KoflCraft's curved wall",
        || save3(&doc, &cx, &format!("{shape}.stl"), &topo),
        |r| r.as_ref().map_or_else(Clone::clone, |()| "topo.json".into()),
    )?;
    let mut text = format!("blockproto bench3 {shape}\n");
    for r in &clock.rows {
        text.push_str(&format!("{:<48} {:>9.3} s   {}\n", r.name, r.seconds, r.note));
    }
    std::fs::write(dir.join("timings.txt"), &text).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(clock.rows)
}
