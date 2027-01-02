//! What a command needs open before it can do anything.
//!
//! A command needs nothing unless it is listed here, so a new one is
//! never greyed out by accident: [`MESH`] names those that read the open
//! mesh itself, each with the reason, and [`SCENE`] those that need
//! something to look at, a mesh or not (a porous structure, particles,
//! an added geometry or a spray file). The menus, the palette and
//! the help panel grey out by this list and nothing else, and the test
//! below runs every command without a mesh, so the list and what the
//! tools do cannot drift apart (the maintainer's ask of 2026-12-23:
//! entries kept being blocked that need no mesh).

use murmel_engine::Session;

use crate::commands::Command;

/// What a command needs open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    /// Something to look at.
    Scene,
    /// The open mesh, and why.
    Mesh(&'static str),
}

/// The commands that need the open mesh, by their id or their tool's, or
/// by an area (`slice.*`), with what they read of it.
pub const MESH: &[(&str, &str)] = &[
    ("display.color_by:field", FIELDS),
    ("display.color_by:category", FIELDS),
    ("field.*", FIELDS),
    ("window.derived", FIELDS),
    ("window.calculator", FIELDS),
    ("slice.*", CUT),
    ("window.slice_export", CUT),
    ("iso.*", CUT),
    ("datum.*", CUT),
    ("arrows.*", FIELDS),
    ("stream.*", FIELDS),
    ("schlieren.*", FIELDS),
    ("liquid.*", FIELDS),
    ("gas.*", FIELDS),
    ("window.gas", FIELDS),
    ("surface.*", FIELDS),
    ("region.*", CELLS),
    ("geometry.surface", FACES),
    ("display.threshold", CELLS),
    ("display.explode", CELLS),
    ("display.color_switch", PATCHES),
    ("patch.*", PATCHES),
    ("window.define_patches", PATCHES),
    ("window.patch_*", PATCHES),
    ("edge.*", PATCHES),
    ("zone.*", PATCHES),
    ("heal.*", PATCHES),
    ("solid.*", PATCHES),
    ("prepare.*", PATCHES),
    ("step.*", CAD),
    ("flow.*", CAD),
    ("window.flow_*", CAD),
    ("window.prepare*", PATCHES),
    ("window.feature_*", PATCHES),
    ("window.block_new", WALL),
    ("measure.*", SNAP),
    ("window.measure_*", SNAP),
    ("window.probe", SNAP),
    ("window.probe_history", FIELDS),
];

const FIELDS: &str = "the fields are values on the mesh's cells";
const CUT: &str = "it is cut through the mesh's cells";
const CELLS: &str = "it picks from the mesh's cells";
const FACES: &str = "it is the faces only one cell of the mesh has";
const PATCHES: &str = "it works on the patches of the open surface or mesh";
const CAD: &str = "it works on the CAD faces of the open STEP file";
const WALL: &str = "a new blocking is built on the open geometry";
const SNAP: &str = "its points snap to the mesh's points, edges and faces";

/// The commands that need something to look at.
pub const SCENE: &[&str] = &[
    "view.fit",
    "clip.set",
    "clip.rotate",
    "cutout.set",
    "window.zoom_box",
    "window.screenshot",
    "window.export_image",
    "window.export_again",
    "window.export_movie",
    "window.copy_image",
    "window.copy_export_look",
    "window.export_pdf",
    "window.print",
    "window.ride",
    "window.route",
    "window.route_load",
    "window.route_record",
    "window.route_save",
];

/// Whether `pattern` names the command: its id, its tool, or the start of
/// either before a `*`.
fn names(pattern: &str, c: &Command) -> bool {
    let is = |id: &str| match pattern.strip_suffix('*') {
        Some(start) => id.starts_with(start),
        None => id == pattern,
    };
    // A window action is told by its own id: several share a tool.
    let tool = c.tool().filter(|_| !c.id.starts_with("window."));
    is(&c.id) || tool.is_some_and(is)
}

/// What `c` needs open.
pub fn need(c: &Command) -> Need {
    if let Some((_, why)) = MESH.iter().find(|(p, _)| names(p, c)) {
        return Need::Mesh(why);
    }
    if SCENE.iter().any(|p| names(p, c)) {
        return Need::Scene;
    }
    Need::Nothing
}

/// Whether `s` has what `c` needs.
pub fn met(c: &Command, s: &Session) -> bool {
    match need(c) {
        Need::Nothing => true,
        Need::Scene => s.has_scene(),
        Need::Mesh(_) => s.mesh.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{Run, commands};
    use serde_json::{Value, json};

    /// Commands that wait for something other than a mesh (a file of
    /// their own, a selection, a step to undo): without it they have no
    /// input in any of the sessions below.
    const WAITS: &[(&str, &str)] = &[
        ("series.*", "a time series"),
        ("charts.*", "chart files"),
        ("runs.plot", "a run in the Run monitor"),
        ("parcels.*", "a parcel file"),
        ("journal.*", "a step to undo or redo"),
        ("settings.set_default:*", "a selected item with settings"),
        ("particles.*", "particles"),
        ("block.*", "an open blocking"),
    ];

    fn call(tool: &str, input: Value, s: &mut Session) {
        let e = crate::call(tool, input, s);
        assert!(e.ok(), "{tool}: {:?}", e.diagnostics);
    }

    fn session() -> Session {
        let mut s = Session::new(murmel_engine::Tokens::builtin().unwrap());
        s.config_dir = None;
        s
    }

    /// Clip planes, cutouts and saved views, the last clip plane
    /// selected, so the commands that change them have what to act on.
    fn worked_on(mut s: Session) -> Session {
        for _ in 0..2 {
            call("clip.set", json!({"new": true}), &mut s);
            call("cutout.set", json!({"new": true}), &mut s);
            call("views.save", json!({}), &mut s);
        }
        // A flight path, a ride along it under way, standing at a stop.
        let line = json!({"points": [[0, 0, 0], [1, 0, 0], [1, 1, 0]]});
        call("route.set", line, &mut s);
        call("ride.set", json!({}), &mut s);
        call("ride.go", json!({"share": 0.5}), &mut s);
        call("ride.stop", json!({}), &mut s);
        call("select.item", json!({"item": "clip:1"}), &mut s);
        s
    }

    /// A session's name and how it is made.
    type Made = (&'static str, fn() -> Session);

    /// The sessions without a mesh a command is tried in: something to
    /// look at each, plain and worked on.
    fn without_a_mesh() -> Vec<Made> {
        fn porous() -> Session {
            let mut s = session();
            call("porous.new", json!({"family": "tpms"}), &mut s);
            s
        }
        fn graded() -> Session {
            let mut s = porous();
            let twice = json!({"thickness": {"z": {"kind": "constant", "value": 2}}});
            call("porous.grade", twice, &mut s);
            s
        }
        fn housed() -> Session {
            use murmel_engine::porous::Porous;
            // Read once: every command starts from this.
            static HOUSED: std::sync::OnceLock<Porous> = std::sync::OnceLock::new();
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
            let path = root.join("porous/can.stl");
            let p = HOUSED.get_or_init(|| {
                let mut s = porous();
                call("porous.house", json!({ "path": path }), &mut s);
                s.porous.unwrap()
            });
            let mut s = session();
            call("geometry.add", json!({ "path": path }), &mut s);
            s.porous = Some(p.clone());
            s
        }
        fn geometry() -> Session {
            let mut s = session();
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
            let path = root.join("stl/box-named.stl");
            call("geometry.add", json!({ "path": path }), &mut s);
            call("select.item", json!({"item": "geometry:1"}), &mut s);
            s
        }
        fn circled() -> Session {
            let mut s = geometry();
            call("route.shape", json!({"shape": "circle"}), &mut s);
            s
        }
        fn devices() -> Session {
            let mut s = session();
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
            let path = root.join("spray-device/devices.vtu");
            call("devices.open", json!({ "path": path }), &mut s);
            s
        }
        vec![
            ("a porous structure", porous),
            ("a porous structure, worked on", || worked_on(porous())),
            ("a graded porous structure", graded),
            ("a porous structure in a housing", housed),
            ("a geometry", geometry),
            ("a geometry, worked on", || worked_on(geometry())),
            ("a geometry with a circle round it", circled),
            ("devices", devices),
        ]
    }

    /// Invariant: without a mesh a command is held back exactly when it
    /// is listed in [`MESH`]. Every command with a tool runs in sessions
    /// that hold a porous structure, an added geometry or a spray's
    /// devices and no mesh: one not listed must not answer VIEW001 ("no
    /// mesh is open") and must have an input in at least one of them,
    /// and one listed must never run. With nothing open at all, the
    /// commands listed in [`SCENE`] do not run and the others do. Breaks
    /// when a tool or a command's input asks for a mesh it does not need
    /// (cutouts, clip planes, saved views and added geometries did, the
    /// Mac test of 2026-12-23), when a new command that reads the mesh is
    /// not listed, and when an entry outlives its reason. No other test
    /// runs the commands without a mesh.
    #[test]
    fn only_the_listed_commands_need_a_mesh() {
        let mut wrong = Vec::new();
        for c in commands() {
            if matches!(c.run, Run::Window(_)) {
                continue;
            }
            // `None`: no input; else what the tool said.
            let run = |mut s: Session| {
                let (tool, input) = c.input(&s)?;
                let e = crate::call(tool, input, &mut s);
                Some(e.diagnostics.iter().any(|d| d.code == "VIEW001"))
            };
            let tried: Vec<_> = without_a_mesh()
                .into_iter()
                .map(|(name, s)| (name, run(s())))
                .collect();
            let nothing = run(session());
            let need = need(&c);
            for (name, said) in &tried {
                match (need, said) {
                    (Need::Mesh(_), Some(false)) => {
                        wrong.push(format!("{} is listed but runs with {name}", c.id))
                    }
                    (Need::Nothing | Need::Scene, Some(true)) => wrong.push(format!(
                        "{} asks for a mesh with {name}: free it, or list it with its reason",
                        c.id
                    )),
                    _ => {}
                }
            }
            if !matches!(need, Need::Mesh(_))
                && tried.iter().all(|(_, said)| said.is_none())
                && !WAITS.iter().any(|(p, _)| names(p, &c))
            {
                wrong.push(format!("{} never has an input without a mesh", c.id));
            }
            match (need, nothing) {
                (Need::Nothing, Some(true)) => {
                    wrong.push(format!("{} needs something open: list it", c.id))
                }
                (Need::Scene, Some(false)) => {
                    wrong.push(format!("{} runs with nothing open: do not list it", c.id))
                }
                _ => {}
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Invariant: every line of the lists names a command, so a renamed
    /// one does not leave its line behind and fall back to "nothing",
    /// and no command is in both. Breaks when a command is renamed or
    /// removed without its line; the test above skips window actions,
    /// which have no tool to run here.
    #[test]
    fn every_line_names_a_command() {
        let all = commands();
        for p in MESH.iter().map(|(p, _)| p).chain(SCENE) {
            assert!(all.iter().any(|c| names(p, c)), "{p} names no command");
        }
        for c in &all {
            let mesh = MESH.iter().any(|(p, _)| names(p, c));
            assert!(
                !(mesh && SCENE.iter().any(|p| names(p, c))),
                "{} is in both",
                c.id
            );
        }
    }
}
