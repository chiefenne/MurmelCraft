//! `blockproto`: the throwaway prototype of the manual blocking editor,
//! round 1 (2D) and round 2 (3D). See README.md beside Cargo.toml.

mod app;
mod app3;
mod curves;
mod demo;
mod demo3;
mod model;
mod model3;
mod shapes3;
mod surf;
mod tokens;
#[cfg(test)]
mod window_tests;
#[cfg(test)]
mod window_tests3;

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
blockproto 3d [FILE.stl] [--shape duct|pipe|tee] [--open TOPOLOGY.json] [--out TOPOLOGY.json]
    Rounds 2 and 3: the 3D window on an STL, or on the built-in square
    duct, round pipe or tee. The STL is copied beside the topology file.
blockproto demo3 duct|pipe|tee TOPOLOGY.json
    Build the 3D demo blocking without a window and save it with its STL.";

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
            let (shape, out) = (args.get(1).ok_or(USAGE)?, PathBuf::from(args.get(2).ok_or(USAGE)?));
            let (surf, stl) = demo3::builtin(shape)?;
            let cx = model3::Ctx3 {
                surf: &surf,
                cells: 6,
                smart: true,
            };
            let doc = demo3::demo3(shape, &cx)?;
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
            .with_title("Blocking prototype, rounds 2 and 3 (3D)")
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
