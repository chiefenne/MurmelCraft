//! `blockproto`: the throwaway prototype of the manual blocking editor,
//! round 1 (2D) and rounds 2 to 4 (3D). See README.md beside Cargo.toml.

mod app;
mod app3;
mod bench4;
mod blocks4;
mod curves;
mod demo;
mod demo3;
mod demo4;
mod model;
mod model3;
mod shapes3;
mod surf;
mod tokens;
#[cfg(test)]
mod window_tests;
#[cfg(test)]
mod window_tests3;
#[cfg(test)]
mod window_tests4;

use std::path::PathBuf;
use std::process::ExitCode;

use curves::{Curve2, Frame3};

const CORNER_DEG: f64 = 30.0;

const USAGE: &str = "\
blockproto [FILE] [--cut x|y|z=VALUE] [--shape airfoil|elbow] [--open TOPOLOGY.json] [--out TOPOLOGY.json]
    Open the window. FILE is a curve or airfoil file (x y per line) or an
    STL: a flat STL gives its outline, any other its cut with a plane (the
    middle along z unless --cut says where). Without FILE the built-in
    airfoil is used. --open continues a saved blocking on the same curves.
blockproto demo airfoil|elbow TOPOLOGY.json
    Build the demo blocking without a window and save it.
blockproto shapes DIR
    Write the made-up test shapes as files.
blockproto 3d [FILE.stl] [--shape duct|pipe|tee|finepipe] [--open TOPOLOGY.json] [--out TOPOLOGY.json]
    Rounds 2 to 4: the 3D window on an STL, or on the built-in square
    duct, round pipe or tee. The STL is copied beside the topology file.
blockproto demo3 duct|pipe|tee TOPOLOGY.json
    Build the 3D demo blocking without a window and save it with its STL.
    Round 4: duct-ogrid, pipe-ogrid, tee-ogrid, tee-mirror, finepipe-ogrid.
blockproto quality REPORT.json [FLOOR]
    Read a report of `kofl mesh`: fails if cells are tangled, the grid's
    smoothing did not settle or the least scaled Jacobian is under FLOOR
    (0.2 unless given).
blockproto bench3 DIR [--shape finepipe]
    Round 4: time every step on a surface of about a million triangles
    (the made-up fine pipe) and save the surface, the blocking and the
    table of times into DIR.";

/// The curves, their plane, and where they came from.
pub struct Domain {
    pub curves: Vec<Curve2>,
    pub frame: Frame3,
    pub source: String,
}

fn parse_cut(s: &str) -> Result<(usize, f64), String> {
    let (axis, value) = s.split_once('=').ok_or("--cut needs AXIS=VALUE, such as z=0.25")?;
    let a = ["x", "y", "z"]
        .iter()
        .position(|n| *n == axis)
        .ok_or("--cut: the axis is x, y or z")?;
    Ok((a, value.parse().map_err(|_| "--cut: the value is not a number")?))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    match args.first().map(String::as_str) {
        Some("shapes") => {
            let dir = args.get(1).ok_or(USAGE)?;
            for f in demo::write_shapes(&PathBuf::from(dir))? {
                println!("wrote {}", f.display());
            }
            return Ok(());
        }
        Some("demo") => {
            let (shape, out) = (args.get(1).ok_or(USAGE)?, args.get(2).ok_or(USAGE)?);
            let (curves, frame, source) = demo::builtin(shape, CORNER_DEG).ok_or("demo: the shape is airfoil or elbow")?;
            let cx = model::Ctx {
                curves: &curves,
                frame: &frame,
                cells: 8,
                smart: true,
            };
            let doc = if shape == "airfoil" {
                demo::demo_airfoil(&cx)?
            } else {
                demo::demo_elbow(&cx)?
            };
            model::save(&doc, &cx, &source, &PathBuf::from(out))?;
            println!("wrote {out}: {} blocks, {} corners", doc.file.blocks.len(), doc.tops().len());
            return Ok(());
        }
        Some("demo3") => {
            let (name, out) = (args.get(1).ok_or(USAGE)?, PathBuf::from(args.get(2).ok_or(USAGE)?));
            // A round 4 demo is named by its shape and what is done to it.
            let shape = demo4::shape_of(name);
            let (surf, stl) = demo3::builtin(shape)?;
            let cx = model3::Ctx3 {
                surf: &surf,
                cells: 6,
                smart: true,
                lenient: false,
            };
            let doc = match demo4::demo4(name, &cx) {
                Some(doc) => doc?,
                None => demo3::demo3(name, &cx)?,
            };
            demo3::write_builtin(shape, out.parent().unwrap_or(std::path::Path::new(".")))?;
            model3::save3(&doc, &cx, &stl, &out)?;
            println!(
                "wrote {}: {} blocks, {} corners, surface {stl}",
                out.display(),
                doc.file.blocks.len(),
                doc.corners().len()
            );
            return Ok(());
        }
        Some("quality") => {
            let path = args.get(1).ok_or(USAGE)?;
            let floor: f64 = match args.get(2) {
                Some(f) => f.parse().map_err(|_| "quality: the floor is not a number")?,
                None => 0.2,
            };
            println!("{}", quality(std::path::Path::new(path), floor)?);
            return Ok(());
        }
        Some("bench3") => {
            let dir = PathBuf::from(args.get(1).ok_or(USAGE)?);
            let shape = match args.get(2).map(String::as_str) {
                Some("--shape") => args.get(3).ok_or("--shape needs a value")?.clone(),
                Some(other) => return Err(format!("unknown option {other}\n{USAGE}")),
                None => "finepipe".into(),
            };
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for row in bench4::bench(&shape, &dir)? {
                println!("{:<48} {:>9.3} s   {}", row.name, row.seconds, row.note);
            }
            println!("files: {}", dir.display());
            return Ok(());
        }
        Some("3d") => return run3(&args[1..]),
        _ => {}
    }
    let mut file = None;
    let mut cut = None;
    let mut shape = "airfoil".to_string();
    let mut open = None;
    let mut out = PathBuf::from("blockproto-out/topo.json");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--cut" => cut = Some(parse_cut(&value("--cut")?)?),
            "--shape" => shape = value("--shape")?,
            "--open" => open = Some(PathBuf::from(value("--open")?)),
            "--out" => out = PathBuf::from(value("--out")?),
            other if other.starts_with("--") => return Err(format!("unknown option {other}\n{USAGE}")),
            other => file = Some(PathBuf::from(other)),
        }
    }
    let (curves, mut frame, source) = match &file {
        Some(f) => curves::load(f, cut, CORNER_DEG)?,
        None => demo::builtin(&shape, CORNER_DEG).ok_or("--shape is airfoil or elbow")?,
    };
    let mut doc = model::Doc::empty();
    if let Some(path) = &open {
        let (d, side) = model::open(path)?;
        doc = d;
        if let Some(s) = side {
            frame = s.frame;
        }
        out = path.clone();
    }
    let domain = Domain { curves, frame, source };
    window(domain, doc, out)
}

/// What KoflCraft's report says of a mesh, in one line. An error if cells
/// are tangled, the grid's smoothing did not settle or the least scaled
/// Jacobian lies under `floor`: KoflCraft writes such a mesh without an
/// error, so the cloud check must read the report (round 4 found a mesh
/// at a thousandth that had "passed").
fn quality(report: &std::path::Path, floor: f64) -> Result<String, String> {
    let text = std::fs::read_to_string(report).map_err(|e| format!("{}: {e}", report.display()))?;
    let r: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", report.display()))?;
    let cells = r["cells"].as_u64().ok_or("the report has no cells")?;
    let least = r["min_scaled_jacobian"].as_f64().ok_or("the report has no min_scaled_jacobian")?;
    let tangled = r["summary"]["tangled_cells"].as_u64().unwrap_or(0);
    let settled = r["smoothing"]["converged"].as_bool().unwrap_or(true);
    let line = format!("{cells} cells, least scaled Jacobian {least:.3}");
    if tangled > 0 {
        return Err(format!("{line}, {tangled} tangled cells"));
    }
    if !settled {
        return Err(format!("{line}, the grid's smoothing did not settle"));
    }
    if least < floor {
        return Err(format!("{line}, under the floor of {floor}"));
    }
    Ok(line)
}

/// The 3D round: the window on a built-in shape or an STL file. The STL
/// is put beside the topology file, where KoflCraft looks for it.
fn run3(args: &[String]) -> Result<(), String> {
    let mut file: Option<PathBuf> = None;
    let mut shape = "duct".to_string();
    let mut open = None;
    let mut out = PathBuf::from("blockproto-out/topo3.json");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--shape" => shape = value("--shape")?,
            "--open" => open = Some(PathBuf::from(value("--open")?)),
            "--out" => out = PathBuf::from(value("--out")?),
            other if other.starts_with("--") => return Err(format!("unknown option {other}\n{USAGE}")),
            other => file = Some(PathBuf::from(other)),
        }
    }
    if let Some(path) = &open {
        out = path.clone();
    }
    let dir = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map_or(PathBuf::from("."), PathBuf::from);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stl = match &file {
        Some(f) => {
            let name = f.file_name().ok_or("the STL has no file name")?;
            let beside = dir.join(name);
            if !beside.exists() {
                std::fs::copy(f, &beside).map_err(|e| format!("{}: {e}", f.display()))?;
            }
            beside
        }
        None => {
            demo3::write_builtin(&shape, &dir)?;
            dir.join(format!("{shape}.stl"))
        }
    };
    let surf = surf::Surf::from_stl(&stl, demo3::CORNER_DEG)?;
    let doc = match &open {
        Some(path) => model3::open3(path)?,
        None => model3::Doc3::empty(),
    };
    let app = app3::App3::new(surf, &stl, doc, out)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Blocking prototype, rounds 2 to 4 (3D)")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blockproto",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            cc.egui_ctx.set_fonts(app::fonts());
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}

fn window(domain: Domain, doc: model::Doc, out: PathBuf) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Blocking prototype, round 1 (2D)")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blockproto",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            cc.egui_ctx.set_fonts(app::fonts());
            Ok(Box::new(app::App::new(domain, doc, out)))
        }),
    )
    .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("blockproto: {e}");
            ExitCode::FAILURE
        }
    }
}
