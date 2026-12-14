//! The tools of the Blocking editor, stage M1 "See"
//! ([`murmel_engine::blocking`]): open, save and close a block topology
//! of KoflCraft's block mesher, read its check, pick and select its
//! corners, edges, faces and blocks, and set its look. Ids as
//! KoflCraft's where the action is the same (`block.check`).

use std::path::PathBuf;

use murmel_engine::Session;
use murmel_engine::blocking::{Filter, Hidden, Look, Pick};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tools::{finite, object, parse};
use crate::{Diagnostic, Run};

fn mesh_err(e: murmel_mesh::MeshError) -> Diagnostic {
    Diagnostic::new(e.code, e.message)
}

fn need_blocking(s: &Session) -> Result<&murmel_engine::blocking::Blocking, Diagnostic> {
    s.blocking
        .as_ref()
        .ok_or_else(|| Diagnostic::new("BLOCKING002", "no blocking is open (block.open)"))
}

fn need_blocking_mut(
    s: &mut Session,
) -> Result<&mut murmel_engine::blocking::Blocking, Diagnostic> {
    s.blocking
        .as_mut()
        .ok_or_else(|| Diagnostic::new("BLOCKING002", "no blocking is open (block.open)"))
}

/// What the tools answer: the blocking as it stands.
fn blocking_json(s: &Session) -> Value {
    s.blocking.as_ref().map_or(Value::Null, |b| b.json())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathInput {
    path: PathBuf,
}

pub(crate) fn open_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "A block topology of KoflCraft's block mesher (koflcraft.block-topology 1.0, the topo.json that kofl mesh reads)"}}),
        &["path"],
    )
}

pub(crate) fn block_open(input: Value, s: &mut Session) -> Run {
    let i: PathInput = parse(input)?;
    let notes = s.open_blocking(&i.path).map_err(mesh_err)?;
    let mut out = blocking_json(s);
    out["warnings"] = json!(
        notes
            .iter()
            .map(|n| Diagnostic::new("BLOCKING003", n.clone()))
            .collect::<Vec<_>>()
    );
    out["wall"] = json!(s.mesh.as_ref().map(|m| &m.path));
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveInput {
    #[serde(default)]
    path: Option<PathBuf>,
}

pub(crate) fn save_schema() -> Value {
    object(
        json!({"path": {"type": "string", "description": "Where to write the topology (.json); left out: the file it was opened from or saved to last"}}),
        &[],
    )
}

pub(crate) fn block_save(input: Value, s: &mut Session) -> Run {
    let i: SaveInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let path = i.path.unwrap_or_else(|| b.path.clone());
    b.save(&path).map_err(mesh_err)?;
    let mut out = b.json();
    out["files"] = json!([path]);
    Ok(out)
}

pub(crate) fn no_input() -> Value {
    object(json!({}), &[])
}

pub(crate) fn block_close(_: Value, s: &mut Session) -> Run {
    let was = s.blocking.take().map(|b| b.path);
    Ok(json!({"closed": was}))
}

pub(crate) fn block_info(_: Value, s: &mut Session) -> Run {
    need_blocking(s)?;
    Ok(blocking_json(s))
}

/// The check: KoflCraft's own answer (counts, chains, faces, the class
/// of the surfaces' edges) when it passes, and the list the panel shows.
pub(crate) fn block_check(_: Value, s: &mut Session) -> Run {
    let b = need_blocking(s)?;
    let kofl = b.koflcraft_check();
    Ok(json!({"passed": b.check.passed, "list": b.check, "koflcraft": kofl}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectInput {
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    add: bool,
    #[serde(default)]
    clear: bool,
}

pub(crate) fn select_schema() -> Value {
    object(
        json!({
            "items": {"type": "array", "items": {"type": "string"}, "description": "Ids: corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d> (corners in any order) or block:<n>; numbers as in the file, from 0"},
            "add": {"type": "boolean", "description": "Add to the selection (an item already in it is taken out); else the items replace it"},
            "clear": {"type": "boolean", "description": "Clear the selection first"}
        }),
        &[],
    )
}

pub(crate) fn block_select(input: Value, s: &mut Session) -> Run {
    let i: SelectInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let picks: Vec<Pick> = i
        .items
        .iter()
        .map(|id| {
            Pick::parse(id, b).ok_or_else(|| {
                Diagnostic::new(
                    "BLOCKING004",
                    format!(
                        "{id} is no item of the blocking ({} corners, {} blocks; ids corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d>, block:<n>)",
                        b.file.vertices.len(),
                        b.file.blocks.len()
                    ),
                )
            })
        })
        .collect::<Result<_, _>>()?;
    if i.clear || !i.add {
        b.selection.clear();
    }
    for p in picks {
        b.select(Some(p), true);
    }
    b.touch();
    Ok(blocking_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickInput {
    ndc: [f64; 2],
    #[serde(default)]
    add: bool,
}

pub(crate) fn pick_schema() -> Value {
    object(
        json!({
            "ndc": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "The point in the view, -1..1 each way, y up"},
            "add": {"type": "boolean", "description": "Add to the selection (Shift + click); else the item replaces it, and nothing there clears it"}
        }),
        &["ndc"],
    )
}

/// A click: the item under the point, what is in front first, within
/// the filter (block.filter).
pub(crate) fn block_pick(input: Value, s: &mut Session) -> Run {
    let i: PickInput = parse(input)?;
    for v in i.ndc {
        finite(v, "ndc")?;
    }
    let (origin, radius) = s
        .mesh
        .as_ref()
        .map_or(([0.0; 3], 1.0), |m| (m.surface.origin, m.surface.radius));
    let px = s.viewport;
    let cam = s.camera.clone();
    let b = need_blocking_mut(s)?;
    let p = b.pick(&cam, i.ndc, px, origin, radius);
    b.select(p, i.add);
    let mut out = blocking_json(s);
    out["picked"] = json!(p.map(|p| p.id()));
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilterInput {
    filter: Filter,
}

pub(crate) fn filter_schema() -> Value {
    object(
        json!({"filter": {"type": "string", "enum": Filter::ALL.map(|f| f.key()), "description": "What a click picks: any (corners before edges before faces at one place), corners, edges, faces or blocks (through their faces)"}}),
        &["filter"],
    )
}

pub(crate) fn block_filter(input: Value, s: &mut Session) -> Run {
    let i: FilterInput = parse(input)?;
    need_blocking_mut(s)?.filter = i.filter;
    Ok(blocking_json(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookInput {
    #[serde(default)]
    hidden: Option<Hidden>,
    #[serde(default)]
    dim: Option<f32>,
    #[serde(default)]
    fade: Option<f32>,
    #[serde(default)]
    halos: Option<bool>,
    #[serde(default)]
    rock: Option<bool>,
    #[serde(default)]
    wall_opacity: Option<f32>,
    #[serde(default)]
    line_px: Option<f32>,
    #[serde(default)]
    corner_px: Option<f32>,
}

pub(crate) fn look_schema() -> Value {
    object(
        json!({
            "hidden": {"type": "string", "enum": Hidden::ALL.map(|h| h.key()), "description": "Block edges behind the wall: dimmed (dimmed and dashed), shown (as those in front) or off"},
            "dim": {"type": "number", "minimum": 0, "maximum": 1, "description": "How much of the background a hidden edge takes on"},
            "fade": {"type": "number", "minimum": 0, "maximum": 1, "description": "Depth fade: how much of the background the farthest edges take on (0 off)"},
            "halos": {"type": "boolean", "description": "A gap in the background's colour about each edge, so edges in front break those behind"},
            "rock": {"type": "boolean", "description": "The window rocks the view a few degrees while the pointer rests in it (after 2.5 s)"},
            "wall_opacity": {"type": "number", "minimum": murmel_engine::geometry::MIN_OPACITY, "maximum": 1, "description": "The see-through wall's opacity while the blocking is open"},
            "line_px": {"type": "number", "minimum": murmel_engine::blocking::MIN_LINE_PX, "maximum": murmel_engine::blocking::MAX_LINE_PX, "description": "Width of block edges, pixels"},
            "corner_px": {"type": "number", "minimum": murmel_engine::blocking::MIN_CORNER_PX, "maximum": murmel_engine::blocking::MAX_CORNER_PX, "description": "Size of corner marks, pixels"}
        }),
        &[],
    )
}

pub(crate) fn block_look(input: Value, s: &mut Session) -> Run {
    let i: LookInput = parse(input)?;
    let b = need_blocking_mut(s)?;
    let mut l: Look = b.look;
    if let Some(h) = i.hidden {
        l.hidden = h;
    }
    if let Some(x) = i.dim {
        l.dim = x;
    }
    if let Some(x) = i.fade {
        l.fade = x;
    }
    if let Some(x) = i.halos {
        l.halos = x;
    }
    if let Some(x) = i.rock {
        l.rock = x;
    }
    if let Some(x) = i.wall_opacity {
        l.wall_opacity = x;
    }
    if let Some(x) = i.line_px {
        l.line_px = x;
    }
    if let Some(x) = i.corner_px {
        l.corner_px = x;
    }
    l.check().map_err(|e| Diagnostic::new("TOOL002", e))?;
    let wall = l.wall_opacity != b.look.wall_opacity;
    b.look = l;
    b.touch();
    if wall {
        s.blocking_wall_look();
    }
    Ok(blocking_json(s))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use murmel_engine::{Session, Tokens};
    use serde_json::json;

    use crate::call;

    fn session() -> Session {
        let mut s = Session::new(Tokens::builtin().expect("tokens"));
        s.config_dir = None;
        s
    }

    /// The made-up tee of the prototype rounds (5 blocks, its STL wall),
    /// copied into a folder of its own so saving does not touch the
    /// fixture.
    fn tee(name: &str) -> PathBuf {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures/blocking/tee");
        let dir = std::env::temp_dir().join(format!("murmel-block-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        for f in ["topo.json", "tee.stl"] {
            std::fs::copy(from.join(f), dir.join(f)).expect("copy");
        }
        dir.join("topo.json")
    }

    /// Invariant: block.open reads a topology with its STL wall (opened
    /// as the model, see-through as card 13 has it), block.check passes
    /// with KoflCraft's own answer beside the list, block.select takes
    /// ids and refuses others, block.filter and block.look change only
    /// what they name, bad looks are refused, block.save writes a file
    /// that opens again, block.close forgets it; none is an undo step.
    /// Breaks when a tool skips the wall, the check is not KoflCraft's,
    /// a selection id is parsed wrongly or a save loses the topology.
    /// The engine's tests check the same pieces without the registry.
    #[test]
    fn the_block_tools_open_check_select_and_save() {
        let path = tee("tools");
        let mut s = session();
        let e = call("block.open", json!({"path": path}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["blocks"], 5);
        assert!(
            e.result["wall"]
                .as_str()
                .is_some_and(|w| w.ends_with("tee.stl"))
        );
        assert!(s.mesh.is_some(), "the wall opens as the model");
        assert_eq!(
            s.display.geometry.look,
            murmel_engine::extract::MeshLook::SeeThrough
        );
        let steps = s.journal.undo.len();
        let e = call("block.check", json!({}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["passed"], true);
        assert!(
            e.result["koflcraft"]["cells"]
                .as_u64()
                .is_some_and(|c| c > 0),
            "{}",
            e.result["koflcraft"]
        );
        let e = call(
            "block.select",
            json!({"items": ["block:1", "corner:0", "edge:0-1"]}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["selection"].as_array().map(Vec::len), Some(3));
        let e = call("block.select", json!({"items": ["block:99"]}), &mut s);
        assert_eq!(e.diagnostics[0].code, "BLOCKING004");
        let e = call("block.select", json!({"clear": true}), &mut s);
        assert_eq!(e.result["selection"].as_array().map(Vec::len), Some(0));
        assert!(call("block.filter", json!({"filter": "edges"}), &mut s).ok());
        let e = call(
            "block.look",
            json!({"hidden": "off", "line_px": 3.0}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["look"]["hidden"], "off");
        assert_eq!(e.result["look"]["line_px"], 3.0);
        assert_eq!(e.result["look"]["halos"], true, "the rest stays");
        let e = call("block.look", json!({"dim": 2.0}), &mut s);
        assert_eq!(e.diagnostics[0].code, "TOOL002");
        assert_eq!(s.journal.undo.len(), steps, "no undo steps");
        let out = path.with_file_name("saved.json");
        let e = call("block.save", json!({"path": out}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let e = call("block.open", json!({"path": out}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert_eq!(e.result["blocks"], 5);
        assert!(call("block.close", json!({}), &mut s).ok());
        assert!(s.blocking.is_none());
        assert_eq!(
            call("block.info", json!({}), &mut s).diagnostics[0].code,
            "BLOCKING002"
        );
    }

    /// Invariant: a click in the middle of the tee seen from the front
    /// picks an item of the blocking, and a click far outside it clears
    /// the selection (Shift keeps it). Breaks when block.pick reads the
    /// wrong frame or camera; the engine's test checks which item wins.
    #[test]
    fn a_click_picks_and_empty_space_clears() {
        let mut s = session();
        assert!(call("block.open", json!({"path": tee("pick")}), &mut s).ok());
        s.viewport = [800.0, 600.0];
        assert!(call("view.standard", json!({"view": "front"}), &mut s).ok());
        assert!(call("view.fit", json!({}), &mut s).ok());
        let e = call("block.pick", json!({"ndc": [0.0, 0.0]}), &mut s);
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert!(e.result["picked"].is_string(), "{}", e.result);
        let e = call(
            "block.pick",
            json!({"ndc": [0.99, 0.99], "add": true}),
            &mut s,
        );
        assert_eq!(
            e.result["selection"].as_array().map(Vec::len),
            Some(1),
            "Shift keeps"
        );
        let e = call("block.pick", json!({"ndc": [0.99, 0.99]}), &mut s);
        assert_eq!(e.result["selection"].as_array().map(Vec::len), Some(0));
    }

    /// Invariant: every block command runs with a blocking open, and a
    /// session file keeps the blocking with its look and filter (1.32),
    /// and loading it opens the topology again. Breaks when a command's
    /// input does not fit its tool, or the session forgets the blocking.
    #[test]
    fn block_commands_run_and_sessions_keep_the_blocking() {
        let path = tee("session");
        let mut s = session();
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        // Clear needs something selected.
        assert!(call("block.select", json!({"items": ["block:0"]}), &mut s).ok());
        for c in crate::commands::commands() {
            if !c.id.starts_with("block.") || c.id == "block.close" {
                continue;
            }
            let (tool, input) = c
                .input(&s)
                .unwrap_or_else(|| panic!("{} has no input", c.id));
            let e = call(tool, input, &mut s);
            assert!(e.ok(), "{}: {:?}", c.id, e.diagnostics);
        }
        assert!(call("block.filter", json!({"filter": "faces"}), &mut s).ok());
        assert!(call("block.look", json!({"fade": 0.2}), &mut s).ok());
        let file = path.with_file_name("s.murmel");
        assert!(call("session.save", json!({"path": file}), &mut s).ok());
        let mut t = session();
        let e = call("session.load", json!({"path": file}), &mut t);
        assert!(e.ok(), "{:?}", e.diagnostics);
        let b = t.blocking.as_ref().expect("the blocking comes back");
        assert_eq!(b.filter, murmel_engine::blocking::Filter::Faces);
        assert!((b.look.fade - 0.2).abs() < 1e-6);
        assert_eq!(e.result["blocking"]["blocks"], 5);
    }

    /// Invariant: the look can be kept as your default (kind blocking)
    /// and the next blocking opens with it. Breaks when the kind does
    /// not read the open blocking's look or open ignores the defaults.
    #[test]
    fn the_look_can_be_your_default() {
        let dir =
            std::env::temp_dir().join(format!("murmel-block-defaults-{}", std::process::id()));
        let mut s = session();
        s.config_dir = Some(dir);
        assert!(call("block.open", json!({"path": tee("defaults")}), &mut s).ok());
        assert!(call("block.look", json!({"halos": false}), &mut s).ok());
        let e = call(
            "settings.set_default",
            json!({"kind": "blocking", "keys": ["halos"]}),
            &mut s,
        );
        assert!(e.ok(), "{:?}", e.diagnostics);
        assert!(call("block.close", json!({}), &mut s).ok());
        assert!(call("block.open", json!({"path": tee("defaults2")}), &mut s).ok());
        assert!(!s.blocking.as_ref().expect("open").look.halos);
    }

    /// Invariant (contract with KoflCraft, the plan's M1 row): a
    /// blocking saved by block.save is gridded by `kofl mesh` of the
    /// pinned KoflCraft commit, and its report shows no tangled cells,
    /// settled smoothing and a smallest scaled Jacobian above 0.2. Breaks
    /// when MurmelCraft writes a topology KoflCraft reads differently or
    /// refuses. Needs the kofl program, so it runs in the check script
    /// (tools/checks/blocking_m1.sh), not in CI.
    #[test]
    #[ignore = "contract: needs kofl of the pinned KoflCraft commit; KOFL=/path/to/kofl cargo test -p murmel-tools kofl_grids -- --ignored"]
    fn kofl_grids_a_saved_blocking() {
        let kofl = std::env::var_os("KOFL").expect("KOFL names the kofl program");
        let path = tee("kofl");
        let mut s = session();
        assert!(call("block.open", json!({"path": path}), &mut s).ok());
        assert!(call("block.select", json!({"items": ["block:0"]}), &mut s).ok());
        let saved = path.with_file_name("saved.json");
        assert!(call("block.save", json!({"path": saved}), &mut s).ok());
        let out = path.with_file_name("mesh");
        let run = std::process::Command::new(kofl)
            .arg("mesh")
            .arg(&saved)
            .arg(&out)
            .output()
            .expect("kofl runs");
        assert!(
            run.status.success(),
            "kofl mesh: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let text = std::fs::read_to_string(out.join("report.json")).expect("report.json");
        let r: serde_json::Value = serde_json::from_str(&text).expect("report");
        let least = r["min_scaled_jacobian"]
            .as_f64()
            .expect("min_scaled_jacobian");
        assert!(least > 0.2, "min scaled Jacobian {least}");
        assert_eq!(r["summary"]["tangled_cells"].as_u64(), Some(0), "{text}");
        assert_eq!(r["smoothing"]["converged"].as_bool(), Some(true), "{text}");
    }
}
